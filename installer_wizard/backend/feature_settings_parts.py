import json
import os
from pathlib import Path

SETTINGS_DIR = "settings"
MAX_PARTS = 32
MAX_PART_BYTES = 256 * 1024


def _files(feature_dir: Path) -> list[Path]:
    folder = feature_dir / SETTINGS_DIR
    if folder.is_symlink() or not folder.is_dir():
        return []
    return sorted(p for p in folder.glob("*.json") if p.is_file() and not p.is_symlink())[:MAX_PARTS + 1]


def settings_parts(feature_dir: Path) -> list[Path]:
    parts = _files(feature_dir)
    if len(parts) > MAX_PARTS:
        raise ValueError(f"troppi file di impostazioni in {feature_dir.name}")
    return parts


def stamp(manifest: Path) -> str:
    files = [manifest, *_files(manifest.parent)]
    return ";".join(f"{p}:{os.path.getmtime(p)}" for p in files)


def with_settings_parts(manifest: dict, feature_dir: Path) -> dict:
    parts = settings_parts(feature_dir)
    if not parts:
        return manifest
    inline = manifest.get("settings", [])
    if not isinstance(inline, list):
        raise ValueError("settings deve essere un elenco")
    merged = list(inline)
    for part in parts:
        if part.stat().st_size > MAX_PART_BYTES:
            raise ValueError(f"file di impostazioni troppo grande: {part.name}")
        rows = json.loads(part.read_text(encoding="utf-8"))
        if not isinstance(rows, list):
            raise ValueError(f"{part.name} deve contenere un elenco di impostazioni")
        merged.extend(rows)
    keys = [row.get("key") for row in merged if isinstance(row, dict)]
    if len(keys) != len(set(keys)):
        raise ValueError("chiave di impostazione duplicata")
    return {**manifest, "settings": merged}


def read_manifest(path: Path) -> dict:
    raw = json.loads(path.read_text(encoding="utf-8"))
    return with_settings_parts(raw, path.parent) if isinstance(raw, dict) else raw
