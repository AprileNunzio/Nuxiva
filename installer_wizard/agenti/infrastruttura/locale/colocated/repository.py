import json
import logging
from pathlib import Path
from threading import Lock
from types import MappingProxyType
from typing import Mapping, Optional

from agenti.locale.colocated.domain import MAX_ENTRIES, parse_dictionary, parse_meta
from agenti.locale.colocated.errors import BundleCorrupted, BundleUnreadable
from agenti.locale.colocated.fragments import MAX_FRAGMENTS, fragment_files, stamps

MAX_FILE_BYTES = 512 * 1024
Stamp = tuple[tuple[int, int], ...]
log = logging.getLogger("nuxiva.i18n")


class LanguageFileRepository:
    def __init__(self, max_bytes: int = MAX_FILE_BYTES) -> None:
        self._max_bytes = max_bytes
        self._cache: dict[Path, tuple[Stamp, Optional[Mapping[str, str]]]] = {}
        self._lock = Lock()

    def dictionary(self, path: Path) -> Optional[Mapping[str, str]]:
        if not path.is_file():
            return None
        parts = fragment_files(path)
        stamp = stamps(path, parts)
        with self._lock:
            cached = self._cache.get(path)
        if cached is not None and cached[0] == stamp:
            return cached[1]
        parsed = self._parse(path, stamp[0][1])
        if parsed is not None and parts:
            parsed = self._merge(path, parsed, parts)
        with self._lock:
            self._cache[path] = (stamp, parsed)
        return parsed

    def _parse(self, path: Path, size: int) -> Optional[Mapping[str, str]]:
        origin = f"{path.parent.parent.name}/{path.name}"
        if size > self._max_bytes:
            log.error("i18n file too large: %s (%d bytes)", path, size)
            raise BundleCorrupted(f"{origin}: file too large")
        payload = self._decode(path, origin)
        if not isinstance(payload, dict):
            raise BundleCorrupted(f"{origin}: root must be an object")
        if "dictionary" not in payload:
            return None
        parse_meta(payload.get("meta"), path.stem, origin)
        return parse_dictionary(payload["dictionary"], origin)

    def _merge(self, path: Path, base: Mapping[str, str], parts: tuple[Path, ...]) -> Mapping[str, str]:
        origin = f"{path.parent.parent.name}/{path.name}"
        if len(parts) > MAX_FRAGMENTS:
            raise BundleCorrupted(f"{origin}: too many fragments")
        merged = dict(base)
        for part in parts:
            part_origin = f"{origin}/{part.name}"
            if part.stat().st_size > self._max_bytes:
                raise BundleCorrupted(f"{part_origin}: file too large")
            payload = self._decode(part, part_origin)
            if not isinstance(payload, dict) or set(payload) != {"dictionary"}:
                raise BundleCorrupted(f"{part_origin}: fragment must hold only a dictionary")
            for key, value in parse_dictionary(payload["dictionary"], part_origin).items():
                if key in merged:
                    raise BundleCorrupted(f"{part_origin}: duplicate key {key}")
                merged[key] = value
        if len(merged) > MAX_ENTRIES:
            raise BundleCorrupted(f"{origin}: dictionary exceeds {MAX_ENTRIES} entries")
        return MappingProxyType(merged)

    @staticmethod
    def _decode(path: Path, origin: str) -> object:
        try:
            raw = path.read_bytes()
        except OSError as exc:
            log.error("i18n file unreadable: %s", path, exc_info=exc)
            raise BundleUnreadable(f"{origin}: unreadable") from exc
        try:
            return json.loads(raw.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            log.error("i18n file malformed: %s", path, exc_info=exc)
            raise BundleCorrupted(f"{origin}: malformed JSON") from exc
