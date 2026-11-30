import asyncio
from datetime import datetime

from agenti.desktop.desk import desk
from agenti.desktop.media import feed, fetch, images, reader
from agenti.desktop.media.guard import MediaError
from agenti.desktop.media.text import body, clean
from agenti.desktop.media.vault import vault

WIDGET = "media_view"
PAGE_BYTES = 2 * 2 ** 20
PAGE_TYPES = ("text/html", "application/xhtml")
MAX_GALLERY = 12
MAX_ATTACHMENTS = 12
TTL = 900


async def picture(url: str, resolver=None, transport=None) -> dict:
    got = await fetch.get(url, images.TYPES, images.MAX_BYTES, resolver, transport)
    pic = await asyncio.to_thread(images.sanitize, got.body)
    return {"src": vault.url(vault.put(pic.data, pic.mime)), "w": pic.width, "h": pic.height, "host": got.host}


async def image_card(url: str, caption: str = "", resolver=None, transport=None) -> dict:
    pic = await picture(url, resolver, transport)
    return {"kind": "image", **pic, "caption": clean(caption, 240), "source": pic["host"]}


async def gallery_card(urls: list[str], caption: str = "", resolver=None, transport=None) -> dict:
    wanted = [u for u in urls if isinstance(u, str)][:MAX_GALLERY]
    found = await asyncio.gather(*(picture(u, resolver, transport) for u in wanted), return_exceptions=True)
    items = [f for f in found if isinstance(f, dict)]
    if not items:
        failure = next((f for f in found if isinstance(f, MediaError)), None)
        raise failure or MediaError("empty")
    hosts = sorted({i["host"] for i in items})
    return {"kind": "gallery", "items": items, "caption": clean(caption, 240), "skipped": len(wanted) - len(items),
            "source": hosts[0] if len(hosts) == 1 else ""}


async def web_card(url: str, resolver=None, transport=None) -> dict:
    got = await fetch.get(url, PAGE_TYPES, PAGE_BYTES, resolver, transport)
    markup = reader.decode(got.body, got.charset)
    page = await asyncio.to_thread(reader.read, markup, got.url)
    cover = None
    if page.image:
        try:
            cover = await picture(page.image, resolver, transport)
        except MediaError:
            cover = None
    words = sum(len(b["text"].split()) for b in page.blocks)
    return {"kind": "web", "title": page.title, "description": page.description, "site": page.site or got.host,
            "author": page.author, "published": page.published, "host": got.host, "image": cover,
            "blocks": page.blocks, "words": words, "source": got.host}


async def feed_card(url: str, resolver=None, transport=None) -> dict:
    got = await fetch.get(url, feed.TYPES, PAGE_BYTES, resolver, transport)
    parsed = await asyncio.to_thread(feed.parse, got.body, got.url)
    covers = await asyncio.gather(*(picture(e.image, resolver, transport) if e.image else _none() for e in parsed.entries[:4]),
                                  return_exceptions=True)
    items = []
    for index, entry in enumerate(parsed.entries):
        cover = covers[index] if index < len(covers) and isinstance(covers[index], dict) else None
        items.append({"title": entry.title, "summary": entry.summary, "published": entry.published, "host": entry.host, "image": cover})
    return {"kind": "feed", "title": parsed.title, "items": items, "source": got.host}


async def _none():
    return None


def mail_card(message: dict, text: str, attachments: list[str] | None = None, account: str = "") -> dict:
    at = message.get("at")
    when = datetime.fromtimestamp(at).isoformat(timespec="minutes") if isinstance(at, (int, float)) and at > 0 else ""
    names = [clean(a, 120) for a in (attachments or [])[:MAX_ATTACHMENTS]]
    return {"kind": "mail", "from": clean(message.get("from"), 160), "subject": clean(message.get("subject"), 240),
            "when": when, "body": body(text, 6000), "attachments": [n for n in names if n],
            "account": clean(account, 120), "source": "Gmail"}


def show(data: dict, ttl: float = TTL) -> str:
    key = f"media:{data.get('kind', 'view')}"
    desk.show(WIDGET, data, key=key, ttl=ttl, intent=True)
    return key
