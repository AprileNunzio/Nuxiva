import re
from dataclasses import dataclass, field
from html.parser import HTMLParser
from urllib.parse import urljoin

from agenti.desktop.media.text import clean

SKIP = {"script", "style", "noscript", "nav", "header", "footer", "aside", "form", "svg", "iframe", "template",
        "button", "select", "textarea", "object", "embed", "canvas", "dialog", "menu"}
HEADINGS = {"h1", "h2", "h3"}
TEXT = HEADINGS | {"p", "li", "blockquote", "figcaption", "dd", "pre"}
MAIN = {"article", "main"}
META = {"og:title": "title", "twitter:title": "title", "og:description": "description", "description": "description",
        "twitter:description": "description", "og:site_name": "site", "og:image": "image", "og:image:secure_url": "image",
        "twitter:image": "image", "author": "author", "article:published_time": "published"}
MAX_BLOCKS = 40
MAX_BLOCK = 600
MAX_TOTAL = 9000
MIN_PARAGRAPH = 30
CHARSET = re.compile(rb"<meta[^>]+charset=[\"']?([A-Za-z0-9_-]{2,30})", re.I)


@dataclass(slots=True)
class Page:
    title: str = ""
    description: str = ""
    site: str = ""
    author: str = ""
    published: str = ""
    image: str = ""
    blocks: list[dict] = field(default_factory=list)


class _Reader(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.meta: dict[str, str] = {}
        self.title: list[str] = []
        self.skip = 0
        self.main = 0
        self.in_title = False
        self.tag = ""
        self.buffer: list[str] = []
        self.inside: list[dict] = []
        self.outside: list[dict] = []

    def handle_starttag(self, tag, attrs):
        if tag == "meta":
            values = {k.lower(): (v or "") for k, v in attrs if k}
            name = (values.get("property") or values.get("name") or "").lower()
            if name in META and META[name] not in self.meta and values.get("content"):
                self.meta[META[name]] = values["content"]
            return
        if tag in SKIP:
            self.skip += 1
        elif tag in MAIN:
            self.main += 1
        elif tag == "title":
            self.in_title = True
        elif tag in TEXT and not self.skip:
            self._flush()
            self.tag = tag

    def handle_endtag(self, tag):
        if tag in SKIP and self.skip:
            self.skip -= 1
        elif tag in MAIN and self.main:
            self._flush()
            self.main -= 1
        elif tag == "title":
            self.in_title = False
        elif tag == self.tag:
            self._flush()

    def handle_data(self, data):
        if self.in_title:
            self.title.append(data)
        elif self.tag and not self.skip:
            self.buffer.append(data)

    def _flush(self) -> None:
        if self.tag:
            text = clean("".join(self.buffer), MAX_BLOCK)
            heading = self.tag in HEADINGS
            if text and (heading or len(text) >= MIN_PARAGRAPH):
                (self.inside if self.main else self.outside).append({"h": heading, "text": text})
        self.tag, self.buffer = "", []


def decode(raw: bytes, charset: str = "") -> str:
    found = CHARSET.search(raw[:4096])
    for name in (charset, found.group(1).decode("ascii") if found else "", "utf-8"):
        if not name:
            continue
        try:
            return raw.decode(name, errors="replace")
        except LookupError:
            continue
    return raw.decode("utf-8", errors="replace")


def _trim(blocks: list[dict]) -> list[dict]:
    out, total, seen = [], 0, set()
    for block in blocks:
        if block["text"] in seen:
            continue
        seen.add(block["text"])
        total += len(block["text"])
        if len(out) >= MAX_BLOCKS or total > MAX_TOTAL:
            break
        out.append(block)
    while out and out[-1]["h"]:
        out.pop()
    return out


def read(markup: str, base: str) -> Page:
    parser = _Reader()
    try:
        parser.feed(markup)
        parser.close()
    except (AssertionError, ValueError):
        pass
    parser._flush()
    paragraphs = sum(1 for b in parser.inside if not b["h"])
    blocks = parser.inside if paragraphs >= 2 else parser.outside + parser.inside
    meta = parser.meta
    image = urljoin(base, meta.get("image", "").strip()) if meta.get("image") else ""
    return Page(title=clean(meta.get("title") or "".join(parser.title), 200), description=clean(meta.get("description"), 400),
                site=clean(meta.get("site"), 80), author=clean(meta.get("author"), 80), published=clean(meta.get("published"), 40),
                image=image if image.startswith("https://") else "", blocks=_trim(blocks))
