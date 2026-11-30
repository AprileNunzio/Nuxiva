import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCAN = ("installer_wizard", "server")
CALL = re.compile(r"python_fallback\(\s*[\"']([^\"']+)[\"']\s*\)")
SENSITIVE = re.compile(r"auth|origin|https|sealed|identity|zerotrust|vault|privacy|attest|enterprise|licens|crypt|seal", re.I)
NATIVE_TEST = re.compile(r"native|parity", re.I)


def source_files() -> list[Path]:
    files = []
    for top in SCAN:
        for path in (ROOT / top).rglob("*.py"):
            parts = set(path.relative_to(ROOT).parts)
            if "tests" in parts or "__pycache__" in parts or path.name.startswith("test_"):
                continue
            files.append(path)
    return sorted(files)


def native_tests() -> dict[str, str]:
    found = {}
    for top in SCAN:
        for path in (ROOT / top).rglob("test_*.py"):
            if NATIVE_TEST.search(path.name):
                found[path.name] = path.read_text(encoding="utf-8", errors="ignore")
    return found


def inventory() -> list[dict]:
    tests = native_tests()
    rows = []
    for path in source_files():
        text = path.read_text(encoding="utf-8", errors="ignore")
        for match in CALL.finditer(text):
            area = match.group(1)
            module = path.stem
            parity = sorted(name for name, body in tests.items() if area in body or f"import {module}" in body
                            or re.search(rf"\b{re.escape(module)}\b", body))
            rows.append({
                "area": area,
                "file": str(path.relative_to(ROOT)),
                "line": text[:match.start()].count("\n") + 1,
                "sensitive": bool(SENSITIVE.search(area) or SENSITIVE.search(path.name)),
                "parity_tests": parity,
            })
    return sorted(rows, key=lambda r: (r["sensitive"], bool(r["parity_tests"]) is False, r["area"]))


def render(rows: list[dict]) -> str:
    lines = [f"{'area':<34}{'sens':>5}{'parity':>8}  file"]
    for r in rows:
        lines.append(f"{r['area']:<34}{'yes' if r['sensitive'] else 'no':>5}{len(r['parity_tests']):>8}  {r['file']}:{r['line']}")
    ready = [r for r in rows if not r["sensitive"] and r["parity_tests"]]
    lines.append(f"\ntotale {len(rows)}, candidati alla rimozione (non sensibili con test di parità) {len(ready)}")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    rows = inventory()
    print(json.dumps(rows, ensure_ascii=False, indent=2) if args.json else render(rows))
    return 0


if __name__ == "__main__":
    sys.exit(main())
