import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SKIP_DIRS = frozenset({".git", "node_modules", "dist", "venv", ".venv", "target", "__pycache__"})
SHIPPED = frozenset({"it", "en", "fr", "es"})
TRACKED_SCOPES = frozenset({"client_web/src/core_apps/people/language"})
MAX_VALUE_LENGTH = 4000
KEY = re.compile(r"^[a-z0-9_]+(?:\.[a-z0-9_]+){0,7}$")
TOKEN = re.compile(r"\{\{\s*([a-zA-Z0-9_]{1,64})\s*\}\}|\{\d+\}|%[sd]")


def display(path: Path) -> str:
    return path.relative_to(ROOT).as_posix()


def read_json(path: Path) -> object:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise ValueError(f"{display(path)}: malformed JSON ({exc})") from exc


def parse_base(path: Path, errors: list[str], files: list[Path]) -> dict[str, object]:
    files.append(path)
    payload = read_json(path)
    if not isinstance(payload, dict):
        errors.append(f"{display(path)}: root must be an object")
        return {}
    meta = payload.get("meta")
    if meta is not None:
        if not isinstance(meta, dict):
            errors.append(f"{display(path)}: meta must be an object")
        elif meta.get("locale") is not None and meta["locale"] != path.stem:
            errors.append(f"{display(path)}: meta.locale does not match the file name")
    dictionary = payload.get("dictionary")
    if dictionary is not None and not isinstance(dictionary, dict):
        errors.append(f"{display(path)}: dictionary must be an object")
        return {}
    merged = dict(dictionary) if isinstance(dictionary, dict) else {}
    folder = path.with_suffix("")
    for part in sorted(folder.glob("*.json")) if folder.is_dir() and not folder.is_symlink() else ():
        files.append(part)
        fragment = read_json(part)
        if not isinstance(fragment, dict) or set(fragment) != {"dictionary"} or not isinstance(fragment["dictionary"], dict):
            errors.append(f"{display(part)}: fragment must hold only a dictionary")
            continue
        for key, value in fragment["dictionary"].items():
            if key in merged:
                errors.append(f"{display(part)}: duplicate key {key}")
            merged[key] = value
    return merged


def compare(dictionaries: dict[str, dict[str, object]], scope: str, errors: list[str]) -> None:
    if scope in TRACKED_SCOPES or not dictionaries:
        return
    reference = "it" if "it" in dictionaries else "en"
    base = dictionaries[reference]
    for code, dictionary in dictionaries.items():
        if code == reference:
            continue
        location = f"{scope}/{code}.json"
        missing = sorted(set(base) - set(dictionary))
        extra = sorted(set(dictionary) - set(base))
        if missing or extra:
            errors.append(f"{location}: key parity with {reference} failed (missing {len(missing)}, extra {len(extra)})")
            continue
        for key, value in dictionary.items():
            expected = base[key]
            if code not in SHIPPED:
                if not KEY.fullmatch(key):
                    errors.append(f"{location}: invalid key {key}")
                    continue
                if not isinstance(value, str) or not value.strip() or len(value) > MAX_VALUE_LENGTH:
                    errors.append(f"{location}: invalid value for {key}")
                    continue
            if isinstance(value, str) and isinstance(expected, str):
                if sorted(TOKEN.findall(value)) != sorted(TOKEN.findall(expected)):
                    errors.append(f"{location}: placeholder mismatch for {key}")
    folder = ROOT / scope
    fragments = {
        code: sorted(part.name for part in (folder / code).glob("*.json"))
        for code in dictionaries
        if (folder / code).is_dir()
    }
    baseline = fragments.get(reference, [])
    for code, names in fragments.items():
        if code != reference and names != baseline:
            errors.append(f"{scope}/{code}: fragments differ from {reference}")


def main() -> int:
    errors: list[str] = []
    files: list[Path] = []
    scopes = 0
    language_dirs = sorted(
        path for path in ROOT.rglob("language")
        if path.is_dir() and not (SKIP_DIRS & set(path.relative_to(ROOT).parts))
    )
    for lang_dir in language_dirs:
        scope = display(lang_dir)
        dictionaries: dict[str, dict[str, object]] = {}
        for path in sorted(lang_dir.glob("*.json")):
            if not path.is_file():
                continue
            try:
                payload = read_json(path)
                has_dictionary = isinstance(payload, dict) and "dictionary" in payload
                merged = parse_base(path, errors, files)
            except ValueError as exc:
                errors.append(str(exc))
                continue
            if has_dictionary:
                dictionaries[path.stem] = merged
        compare(dictionaries, scope, errors)
        if dictionaries:
            scopes += 1
    if errors:
        for error in errors:
            print(f"::error::{error}", file=sys.stderr)
        return 1
    print(f"Colocated translations OK ({scopes} scopes, {len(files)} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
