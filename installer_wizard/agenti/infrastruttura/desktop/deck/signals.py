import hashlib
import re
import unicodedata

IDENTITY_KEYS = frozenset({
    "location", "place", "city", "location_name", "name", "subject", "topic", "entity",
    "destination", "to", "from", "artist", "team", "person", "room", "device",
})
MAX_DEPTH = 3
MAX_ENTITIES = 24
MAX_VALUE = 80
_SPACE = re.compile(r"[^\w]+", re.UNICODE)


def normalize(value: str) -> str:
    folded = unicodedata.normalize("NFKC", value).casefold()
    return _SPACE.sub(" ", folded).strip()


def fingerprint(norm: str) -> str:
    return hashlib.blake2b(norm.encode("utf-8"), digest_size=8).hexdigest()


def _walk(node, depth: int, out: dict[str, str]) -> None:
    if depth > MAX_DEPTH or len(out) >= MAX_ENTITIES:
        return
    if isinstance(node, dict):
        for key, value in node.items():
            if isinstance(value, str) and key in IDENTITY_KEYS:
                norm = normalize(value[:MAX_VALUE])
                if len(norm) >= 2:
                    out.setdefault(fingerprint(norm), norm)
            elif isinstance(value, (dict, list)):
                _walk(value, depth + 1, out)
    elif isinstance(node, list):
        for item in node[:16]:
            _walk(item, depth + 1, out)


def entities(*nodes) -> dict[str, str]:
    out: dict[str, str] = {}
    for node in nodes:
        _walk(node, 0, out)
    return out


def mentioned(known: dict[str, str], text: str) -> list[str]:
    haystack = f" {normalize(text)} "
    return [fp for fp, norm in known.items() if f" {norm} " in haystack]
