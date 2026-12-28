from __future__ import annotations

import asyncio
import json
import re
import threading
import time
from pathlib import Path
from typing import Any
from urllib.parse import quote, urlsplit

from agenti.store import egress
from agenti.store.netguard import Resolver, UnsafeUrl, validate_public_https_url
from agenti.store.safe_fetch import FetchError, fetch_bytes

SPEC_FILE = "source.json"
MAX_SPEC_BYTES = 16 * 1024
MAX_RESPONSE_BYTES = 256 * 1024
MAX_MAP_ENTRIES = 16
MAX_PATH_DEPTH = 8
MIN_TTL_S = 30
MAX_TTL_S = 86400
PLACEHOLDER_RE = re.compile(r"\{([a-z][a-z0-9_]{1,31})\}")
PATH_RE = re.compile(r"^[A-Za-z0-9_]+(\.[A-Za-z0-9_]+)*$")
OUT_RE = re.compile(r"^[a-z][a-z0-9_]{0,31}$")


class SpecError(ValueError):
    pass


def load_spec(path: Path, params_schema: dict[str, dict[str, Any]] | None = None) -> dict[str, Any]:
    if path.is_symlink() or not path.is_file() or path.stat().st_size > MAX_SPEC_BYTES:
        raise SpecError("spec_unreadable")
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise SpecError("spec_not_json") from exc
    return validate_spec(raw, params_schema or {})


def validate_spec(raw: Any, params_schema: dict[str, dict[str, Any]]) -> dict[str, Any]:
    if not isinstance(raw, dict) or raw.get("schema") != 1:
        raise SpecError("spec_schema_unsupported")
    template = str(raw.get("url", ""))
    probe = PLACEHOLDER_RE.sub("x", template)
    try:
        validate_public_https_url(probe, lambda h, p: ["93.184.216.34"])
    except UnsafeUrl as exc:
        raise SpecError(f"spec_url_invalid:{exc}") from exc
    parts = urlsplit(probe)
    if "{" in parts.netloc or "{" in template.split("//", 1)[-1].split("/", 1)[0]:
        raise SpecError("placeholder_not_allowed_in_host")
    names = set(PLACEHOLDER_RE.findall(template))
    unknown = names - set(params_schema)
    if unknown:
        raise SpecError(f"unknown_placeholder:{sorted(unknown)[0]}")
    ttl = raw.get("ttl", 300)
    if isinstance(ttl, bool) or not isinstance(ttl, int) or not MIN_TTL_S <= ttl <= MAX_TTL_S:
        raise SpecError("ttl_out_of_range")
    mapping = raw.get("map")
    if not isinstance(mapping, dict) or not mapping or len(mapping) > MAX_MAP_ENTRIES:
        raise SpecError("map_invalid")
    cleaned_map: dict[str, str] = {}
    for out, source_path in mapping.items():
        if not OUT_RE.match(str(out)) or not isinstance(source_path, str) or not PATH_RE.match(source_path) or source_path.count(".") >= MAX_PATH_DEPTH:
            raise SpecError("map_entry_invalid")
        cleaned_map[str(out)] = source_path
    return {"url": template, "host": (parts.hostname or "").lower(), "ttl": ttl, "map": cleaned_map, "placeholders": sorted(names)}


def render_url(spec: dict[str, Any], values: dict[str, Any]) -> str:
    return PLACEHOLDER_RE.sub(lambda m: quote(str(values.get(m.group(1), "")), safe=""), spec["url"])


def extract(document: Any, dotted: str) -> Any:
    current = document
    for part in dotted.split("."):
        if isinstance(current, dict):
            if part not in current:
                return None
            current = current[part]
        elif isinstance(current, list) and part.isdigit() and int(part) < len(current):
            current = current[int(part)]
        else:
            return None
    return current if isinstance(current, (str, int, float, bool)) or current is None else None


def shape(document: Any, spec: dict[str, Any]) -> dict[str, Any]:
    return {out: extract(document, source_path) for out, source_path in spec["map"].items()}


class DeclarativeSource:
    def __init__(self, owner: str, spec: dict[str, Any], values: dict[str, Any] | None = None, *, resolver: Resolver | None = None, transport: Any = None) -> None:
        self.owner = owner
        self.spec = spec
        self.values = dict(values or {})
        self._resolver = resolver
        self._transport = transport
        self._lock = threading.Lock()
        self._inflight = False
        self._stamp = 0.0
        self._data: dict[str, Any] | None = None
        egress.register_declared(owner, [spec["host"]])

    def allowed(self) -> bool:
        return self.spec["host"] in egress.approved_hosts(self.owner, [self.spec["host"]])

    async def refresh(self) -> dict[str, Any] | None:
        if not self.allowed():
            return None
        try:
            raw = await fetch_bytes(render_url(self.spec, self.values), MAX_RESPONSE_BYTES, resolver=self._resolver, transport=self._transport, accept="application/json")
            document = json.loads(raw.decode("utf-8"))
        except (FetchError, ValueError):
            return None
        data = shape(document, self.spec)
        with self._lock:
            self._data = data
            self._stamp = time.monotonic()
        return data

    def _background(self) -> None:
        try:
            asyncio.run(self.refresh())
        finally:
            with self._lock:
                self._inflight = False

    def __call__(self) -> dict[str, Any] | None:
        if not self.allowed():
            return None
        with self._lock:
            fresh = self._data is not None and time.monotonic() - self._stamp < self.spec["ttl"]
            if not fresh and not self._inflight:
                self._inflight = True
                threading.Thread(target=self._background, name=f"nx-source-{self.owner}", daemon=True).start()
            return self._data
