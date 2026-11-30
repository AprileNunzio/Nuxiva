import asyncio
import json
import unittest
from pathlib import Path

import cv2
import httpx
import numpy as np

from agenti import _widget_check
from agenti.desktop.media import feed, fetch, guard, images, reader, service
from agenti.desktop.media.guard import MediaError
from agenti.desktop.media.vault import Vault, vault

WIDGET = Path(__file__).resolve().parents[1] / "agenti/infrastruttura/desktop/widget/media_view"
PUBLIC = "93.184.216.34"


def png(w=40, h=30, exif=False) -> bytes:
    ok, data = cv2.imencode(".png", np.full((h, w, 3), 120, dtype=np.uint8))
    return data.tobytes()


def jpeg_with_exif() -> bytes:
    ok, data = cv2.imencode(".jpg", np.full((20, 20, 3), 90, dtype=np.uint8))
    raw = data.tobytes()
    exif = b"\xff\xe1" + (len(b"Exif\x00\x00GPS-SECRET") + 2).to_bytes(2, "big") + b"Exif\x00\x00GPS-SECRET"
    return raw[:2] + exif + raw[2:]


def resolver_for(mapping):
    return lambda host: mapping.get(host, [PUBLIC])


class GuardTest(unittest.TestCase):
    def test_only_public_https_without_credentials(self):
        for bad in ("http://example.com/a.png", "https://user:pw@example.com/", "https://example.com:8443/", "ftp://x",
                    "javascript:alert(1)", "https://exa mple.com/", "", "https://" + "a" * 3000):
            with self.subTest(bad=bad), self.assertRaises(MediaError):
                guard.parse(bad)
        url, host, path = guard.parse("https://Example.COM/foto.png?x=1#frag")
        self.assertEqual((url, host, path), ("https://example.com/foto.png?x=1", "example.com", "/foto.png?x=1"))

    def test_private_and_special_addresses_are_refused(self):
        for address in ("127.0.0.1", "10.0.0.5", "192.168.1.2", "169.254.169.254", "::1", "fe80::1", "fc00::1",
                        "::ffff:127.0.0.1", "224.0.0.1", "0.0.0.0", "100.64.0.1"):
            with self.subTest(address=address):
                self.assertFalse(guard.public(address))
        self.assertTrue(guard.public(PUBLIC))

    def test_dns_to_private_address_is_blocked(self):
        with self.assertRaises(MediaError):
            asyncio.run(guard.target("https://intranet.example/", resolver_for({"intranet.example": [PUBLIC, "10.0.0.1"]})))
        spot = asyncio.run(guard.target("https://ok.example/a", resolver_for({})))
        self.assertEqual(spot.pinned, f"https://{PUBLIC}/a")


class ImagesTest(unittest.TestCase):
    def test_reencodes_to_webp_and_drops_metadata(self):
        pic = images.sanitize(jpeg_with_exif())
        self.assertEqual(pic.data[:4], b"RIFF")
        self.assertEqual(pic.data[8:12], b"WEBP")
        self.assertNotIn(b"GPS-SECRET", pic.data)

    def test_rejects_non_images_and_bombs(self):
        with self.assertRaises(MediaError):
            images.sanitize(b"<svg onload=alert(1)></svg>")
        bomb = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" + (50000).to_bytes(4, "big") + (50000).to_bytes(4, "big") + b"\x08\x02\x00\x00\x00"
        with self.assertRaises(MediaError) as caught:
            images.sanitize(bomb)
        self.assertEqual(caught.exception.code, "too_large")

    def test_large_images_are_scaled(self):
        ok, data = cv2.imencode(".png", np.zeros((100, 3000, 3), dtype=np.uint8))
        pic = images.sanitize(data.tobytes())
        self.assertEqual(pic.width, images.MAX_SIDE)


class ReaderTest(unittest.TestCase):
    PAGE = """<html><head><title>T</title><meta property="og:title" content="Titolo vero">
      <meta name="description" content="Descrizione"><meta property="og:image" content="/cover.jpg">
      <script>alert(1)</script><style>p{}</style></head><body><nav><p>Menu menu menu menu menu menu menu menu</p></nav>
      <article><h2>Capitolo</h2><p>Primo paragrafo abbastanza lungo da essere tenuto nel testo.</p>
      <p>Secondo paragrafo <b>con grassetto</b> e <img src=x onerror=alert(1)> immagine finta.</p>
      <iframe src="https://evil"></iframe></article></body></html>"""

    def test_extracts_text_only(self):
        page = reader.read(self.PAGE, "https://site.example/a/b")
        self.assertEqual(page.title, "Titolo vero")
        self.assertEqual(page.image, "https://site.example/cover.jpg")
        texts = [b["text"] for b in page.blocks]
        self.assertEqual(texts[0], "Capitolo")
        self.assertTrue(page.blocks[0]["h"])
        self.assertIn("Secondo paragrafo con grassetto e immagine finta.", texts)
        joined = " ".join(texts)
        for bad in ("alert", "Menu", "onerror", "evil"):
            self.assertNotIn(bad, joined)

    def test_bidi_and_control_characters_are_removed(self):
        page = reader.read("<p>Testo con ‮ inversione e \u0007 controllo abbastanza lungo davvero</p>", "https://x.example/")
        self.assertNotIn("‮", page.blocks[0]["text"])
        self.assertNotIn("\u0007", page.blocks[0]["text"])

    def test_decode_uses_declared_charset(self):
        self.assertEqual(reader.decode("perché".encode("latin-1"), "iso-8859-1"), "perché")


class VaultTest(unittest.TestCase):
    def test_expiry_eviction_and_token_shape(self):
        now = [0.0]
        box = Vault(ttl=10, max_items=2, clock=lambda: now[0])
        a, b, c = box.put(b"a", "image/webp"), box.put(b"b", "image/webp"), box.put(b"c", "image/webp")
        self.assertIsNone(box.get(a))
        self.assertEqual(box.get(c).data, b"c")
        self.assertIsNone(box.get("../../etc/passwd"))
        now[0] = 11
        self.assertIsNone(box.get(b))


class FetchTest(unittest.TestCase):
    def run_get(self, handler, url="https://site.example/x.png", accept=images.TYPES, mapping=None):
        transport = httpx.MockTransport(handler)
        return asyncio.run(fetch.get(url, accept, 1 << 20, resolver_for(mapping or {}), transport))

    def test_connects_to_pinned_address_with_host_header(self):
        seen = {}

        def handler(request):
            seen["url"], seen["host"] = str(request.url), request.headers["host"]
            return httpx.Response(200, headers={"content-type": "image/png"}, content=png())
        got = self.run_get(handler)
        self.assertEqual(seen, {"url": f"https://{PUBLIC}/x.png", "host": "site.example"})
        self.assertEqual(got.host, "site.example")

    def test_redirect_to_private_network_is_blocked(self):
        def handler(request):
            return httpx.Response(302, headers={"location": "https://internal.example/admin"})
        with self.assertRaises(MediaError) as caught:
            self.run_get(handler, mapping={"internal.example": ["192.168.1.1"]})
        self.assertEqual(caught.exception.code, "blocked_url")

    def test_wrong_type_and_oversize_are_refused(self):
        with self.assertRaises(MediaError):
            self.run_get(lambda r: httpx.Response(200, headers={"content-type": "text/html"}, content=b"<p>"))
        with self.assertRaises(MediaError) as caught:
            self.run_get(lambda r: httpx.Response(200, headers={"content-type": "image/png"}, content=b"x" * (2 << 20)))
        self.assertEqual(caught.exception.code, "too_large")


class ServiceTest(unittest.TestCase):
    def test_web_card_carries_sanitized_cover_through_vault(self):
        def handler(request):
            if request.url.path == "/cover.jpg":
                return httpx.Response(200, headers={"content-type": "image/jpeg"}, content=jpeg_with_exif())
            return httpx.Response(200, headers={"content-type": "text/html; charset=utf-8"}, content=ReaderTest.PAGE.encode())
        card = asyncio.run(service.web_card("https://site.example/a", resolver_for({}), httpx.MockTransport(handler)))
        self.assertEqual(card["kind"], "web")
        self.assertEqual(card["source"], "site.example")
        self.assertTrue(card["image"]["src"].startswith("/api/media/blob/"))
        token = card["image"]["src"].rsplit("/", 1)[1]
        self.assertNotIn(b"GPS-SECRET", vault.get(token).data)
        json.dumps(card)

    def test_mail_card_is_plain_text(self):
        card = service.mail_card({"from": "Anna <a@b.it>", "subject": "Ciao‮", "at": 1764500000}, "Riga 1\r\n\r\n\r\nRiga 2")
        self.assertEqual(card["subject"], "Ciao")
        self.assertEqual(card["body"], "Riga 1\n\nRiga 2")
        self.assertEqual(card["kind"], "mail")


RSS = b"""<?xml version="1.0"?><rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/"><channel><title>Notizie</title>
<item><title>Primo titolo</title><link>https://news.example/a</link><pubDate>Mon, 30 Nov 2026 10:00:00 GMT</pubDate>
<description>&lt;p&gt;Riassunto con &lt;script&gt;alert(1)&lt;/script&gt;&lt;b&gt;testo&lt;/b&gt; abbastanza lungo da essere tenuto nel riepilogo.&lt;/p&gt;</description>
<media:content url="https://news.example/i.jpg" type="image/jpeg"/></item>
<item><title>Secondo</title><link>https://news.example/b</link></item></channel></rss>"""


class FeedTest(unittest.TestCase):
    def test_parses_text_only_entries(self):
        parsed = feed.parse(RSS, "https://news.example/feed")
        self.assertEqual(parsed.title, "Notizie")
        self.assertEqual([e.title for e in parsed.entries], ["Primo titolo", "Secondo"])
        first = parsed.entries[0]
        self.assertEqual(first.image, "https://news.example/i.jpg")
        self.assertEqual(first.host, "news.example")
        self.assertNotIn("alert", first.summary)
        self.assertIn("testo", first.summary)

    def test_entities_and_garbage_are_refused(self):
        bomb = b'<?xml version="1.0"?><!DOCTYPE x [<!ENTITY a "aaaa">]><rss><channel><item><title>&a;</title></item></channel></rss>'
        for raw in (bomb, b"not xml", b"<rss><channel></channel></rss>"):
            with self.subTest(raw=raw[:20]), self.assertRaises(MediaError):
                feed.parse(raw, "https://x.example/")

    def test_feed_card_goes_through_the_vault(self):
        def handler(request):
            if request.url.path == "/i.jpg":
                return httpx.Response(200, headers={"content-type": "image/jpeg"}, content=jpeg_with_exif())
            return httpx.Response(200, headers={"content-type": "application/rss+xml"}, content=RSS)
        card = asyncio.run(service.feed_card("https://news.example/feed", resolver_for({}), httpx.MockTransport(handler)))
        self.assertEqual(card["kind"], "feed")
        self.assertTrue(card["items"][0]["image"]["src"].startswith("/api/media/blob/"))
        self.assertIsNone(card["items"][1]["image"])


class WidgetTest(unittest.TestCase):
    def test_widget_is_conformant(self):
        self.assertEqual(_widget_check.inspect(WIDGET), [])

    def test_widget_accepts_only_vault_images(self):
        script = (WIDGET / "widget.js").read_text(encoding="utf-8")
        self.assertIn("/^\\/api\\/media\\/blob\\/[A-Za-z0-9_-]{22,64}$/", script)
        self.assertNotIn("iframe", script)


if __name__ == "__main__":
    unittest.main()
