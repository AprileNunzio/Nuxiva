import re
import xml.etree.ElementTree as ET
from dataclasses import dataclass, field
from urllib.parse import urljoin, urlsplit

from agenti.desktop.media.guard import MediaError
from agenti.desktop.media.reader import read
from agenti.desktop.media.text import clean

TYPES = ("application/rss+xml", "application/atom+xml", "application/xml", "text/xml", "application/rdf+xml", "text/plain")
MAX_ITEMS = 8
_DANGEROUS = re.compile(rb"<!\s*(?:DOCTYPE|ENTITY)", re.I)
_TAG = re.compile(r"<[^>]{0,500}>")


@dataclass(slots=True)
class Entry:
    title: str = ""
    summary: str = ""
    published: str = ""
    image: str = ""
    host: str = ""


@dataclass(slots=True)
class Feed:
    title: str = ""
    entries: list[Entry] = field(default_factory=list)


def _name(tag: str) -> str:
    return tag.rsplit("}", 1)[-1].lower()


def _text(node: ET.Element | None, limit: int) -> str:
    return clean(_TAG.sub(" ", "".join(node.itertext())) if node is not None else "", limit)


def _child(node: ET.Element, *names: str) -> ET.Element | None:
    for child in node:
        if _name(child.tag) in names:
            return child
    return None


def _image(node: ET.Element, base: str) -> str:
    for child in node.iter():
        kind = _name(child.tag)
        url = child.get("url") or (child.get("href") if kind == "link" and (child.get("type") or "").startswith("image/") else "")
        medium = (child.get("type") or child.get("medium") or "")
        if url and kind in ("content", "thumbnail", "enclosure", "link") and (kind == "thumbnail" or medium.startswith("image")):
            full = urljoin(base, url.strip())
            if full.startswith("https://"):
                return full
    return ""


def _link(node: ET.Element, base: str) -> str:
    link = _child(node, "link")
    if link is None:
        return ""
    target = link.get("href") or (link.text or "")
    return urljoin(base, target.strip())


def parse(raw: bytes, base: str) -> Feed:
    if _DANGEROUS.search(raw[:200_000]):
        raise MediaError("bad_feed")
    try:
        root = ET.fromstring(raw)
    except ET.ParseError:
        raise MediaError("bad_feed")
    channel = _child(root, "channel") or root
    feed = Feed(title=_text(_child(channel, "title"), 120))
    for item in channel.iter():
        if _name(item.tag) not in ("item", "entry"):
            continue
        summary = _child(item, "description", "summary", "content", "encoded")
        text = _text(summary, 2000)
        if summary is not None and "<" in (summary.text or ""):
            page = read(summary.text or "", base)
            text = clean(" ".join(b["text"] for b in page.blocks), 2000) or text
        link = _link(item, base)
        feed.entries.append(Entry(title=_text(_child(item, "title"), 200), summary=text[:320],
                                  published=_text(_child(item, "pubdate", "published", "updated", "date"), 40),
                                  image=_image(item, base), host=urlsplit(link).hostname or ""))
        if len(feed.entries) >= MAX_ITEMS:
            break
    if not feed.entries:
        raise MediaError("bad_feed")
    return feed
