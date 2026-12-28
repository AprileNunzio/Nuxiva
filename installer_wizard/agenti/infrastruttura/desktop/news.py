import html
import logging
import re
import time
import xml.etree.ElementTree as ET

import httpx

from config import env_get

log = logging.getLogger("nuxiva.news")

DEFAULT_FEED = "https://www.ansa.it/sito/notizie/topnews/topnews_rss.xml"
ALLOWED_PREFIXES = ("https://www.ansa.it/", "https://www.repubblica.it/", "https://www.ilsole24ore.com/",
                    "https://feeds.bbci.co.uk/", "https://www.rainews.it/")
MAX_BYTES = 512 * 1024
FRESH_FOR = 15 * 60
RETRY_AFTER = 5 * 60
TAG_RE = re.compile(r"<[^>]+>")
MEDIA = "{http://search.yahoo.com/mrss/}"


def plain(raw: str, limit: int) -> str:
    return " ".join(html.unescape(TAG_RE.sub(" ", str(raw or ""))).split())[:limit]


def https(url: str) -> str:
    url = str(url or "").strip()
    return url[:500] if url.startswith("https://") and " " not in url else ""


def image_of(item) -> str:
    for tag in ("enclosure", f"{MEDIA}content", f"{MEDIA}thumbnail"):
        node = item.find(tag)
        if node is not None and https(node.get("url", "")) and node.get("type", "image").startswith("image"):
            return https(node.get("url"))
    return ""


class News:
    def __init__(self) -> None:
        self.cache: dict[str, tuple[float, list[dict]]] = {}
        self.failed: dict[str, float] = {}

    @staticmethod
    def feed() -> str:
        url = str(env_get("NUXIVA_NEWS_FEED", DEFAULT_FEED) or "").strip()
        return url if url.startswith(ALLOWED_PREFIXES) else DEFAULT_FEED

    @staticmethod
    def allowed(urls: list[str]) -> list[str]:
        return [u for u in urls if isinstance(u, str) and u.startswith(ALLOWED_PREFIXES)]

    @staticmethod
    def parse(raw: bytes, limit: int = 8) -> list[dict]:
        if b"<!DOCTYPE" in raw[:2048] or b"<!ENTITY" in raw:
            raise ValueError("feed con DTD non ammesso")
        root = ET.fromstring(raw)
        items, seen = [], set()
        for item in root.iter("item"):
            title = plain(item.findtext("title"), 160)
            if not title or title in seen:
                continue
            seen.add(title)
            items.append({"title": title, "text": plain(item.findtext("description"), 1500),
                          "link": https(item.findtext("link")), "image": image_of(item),
                          "at": plain(item.findtext("pubDate"), 40)})
            if len(items) >= limit:
                break
        return items

    async def fetch(self, url: str) -> list[dict]:
        now = time.time()
        at, items = self.cache.get(url, (0.0, []))
        if now - at < FRESH_FOR or now - self.failed.get(url, 0.0) < RETRY_AFTER:
            return items
        try:
            async with httpx.AsyncClient(timeout=8, follow_redirects=False, headers={"User-Agent": "Nuxiva-OS"}) as client:
                res = await client.get(url)
            res.raise_for_status()
            items = self.parse(res.content[:MAX_BYTES])
            self.cache[url] = (now, items)
        except (httpx.HTTPError, ET.ParseError, ValueError) as exc:
            self.failed[url] = now
            log.warning("Notizie non disponibili: %s", exc)
        return items

    async def headlines(self, feeds: list[str] | None = None) -> list[dict]:
        urls = self.allowed(feeds or []) or [self.feed()]
        batches = [await self.fetch(u) for u in urls]
        merged, seen = [], set()
        for row in zip(*[b for b in batches if b]) if len(batches) > 1 else []:
            for item in row:
                if item["title"] not in seen:
                    seen.add(item["title"])
                    merged.append(item)
        for batch in batches:
            for item in batch:
                if item["title"] not in seen:
                    seen.add(item["title"])
                    merged.append(item)
        return merged


news = News()
