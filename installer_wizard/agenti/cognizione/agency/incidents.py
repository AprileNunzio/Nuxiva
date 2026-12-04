import hashlib
import json
import re

import native_core

MAX_TEXT = 16384
MAX_GROUPS = 512
STORM = 20


def source_name(raw: str) -> str:
    cleaned = re.sub(r"[^a-z0-9_.:/-]", "_", str(raw).lower())[:64]
    return cleaned or "source"


def _mask_word(word: str) -> str:
    stripped = word.strip("\"'`()[]{}<>,;:!?")
    if not stripped:
        return ""
    if "/" in stripped or "\\" in stripped:
        return "<path>"
    if any(c.isdigit() for c in stripped):
        return "#"
    return stripped.lower()


def mask(text: str) -> str:
    native = native_core.symbol("incident_mask")
    clipped = str(text)[:MAX_TEXT]
    if native is not None:
        return native(clipped)
    native_core.python_fallback("incidents")
    lines = [line for line in clipped.splitlines() if line.strip()][:3]
    parts = []
    for line in lines:
        words = [w for w in (_mask_word(x) for x in line.split()) if w]
        parts.append(" ".join(words))
    return " | ".join(parts)[:240]


class _PyDesk:
    def __init__(self) -> None:
        self.groups: dict[str, dict] = {}

    def record(self, source: str, text: str, day: int) -> str:
        shape = mask(text)
        fingerprint = hashlib.blake2b(f"{source}\0{shape}".encode(), digest_size=16).hexdigest()
        group = self.groups.get(fingerprint)
        if group is not None:
            group["count"] += 1
            group["last_day"] = max(group["last_day"], day)
            group["recovered"] = False
            return json.dumps({"fingerprint": fingerprint, "count": group["count"], "fresh": False})
        if len(self.groups) >= MAX_GROUPS:
            raise ValueError("incident.full")
        self.groups[fingerprint] = {
            "fingerprint": fingerprint,
            "source": source,
            "shape": shape,
            "count": 1,
            "first_day": day,
            "last_day": day,
            "retries": 0,
            "recovered": False,
        }
        return json.dumps({"fingerprint": fingerprint, "count": 1, "fresh": True})

    def decide(self, fingerprint: str, retryable: bool) -> str:
        group = self.groups.get(fingerprint)
        if group is None:
            raise ValueError("incident.unknown")
        if group["recovered"]:
            return "quiet"
        if not retryable or group["count"] >= STORM or group["retries"] >= 1:
            return "person"
        group["retries"] += 1
        return "retry"

    def recovered(self, fingerprint: str) -> None:
        group = self.groups.get(fingerprint)
        if group is None:
            raise ValueError("incident.unknown")
        group["recovered"] = True

    def open(self) -> str:
        open_groups = [g for g in self.groups.values() if not g["recovered"]]
        open_groups.sort(key=lambda g: (-g["count"], g["fingerprint"]))
        return json.dumps(open_groups)

    def snapshot(self) -> str:
        return json.dumps({"groups": list(self.groups.values())})


def new_desk():
    factory = native_core.symbol("RustIncidentDesk")
    if factory is not None:
        return factory()
    native_core.python_fallback("incidents")
    return _PyDesk()
