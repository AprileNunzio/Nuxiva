from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DOCS = ROOT / "docs"
LANGS = ("en", "it", "fr", "es")
LINK_RE = re.compile(r"\[[^\]]+\]\(([^)]+\.md)\)")


def _lang_files(lang: str) -> set[str]:
    base = DOCS / lang
    if not base.is_dir():
        return set()
    return {p.relative_to(base).as_posix() for p in base.rglob("*.md")}


def main() -> int:
    errors: list[str] = []
    if not (DOCS / "README.md").is_file():
        errors.append("missing docs/README.md")

    sets = {lang: _lang_files(lang) for lang in LANGS}
    baseline = sets["en"]
    if not baseline:
        errors.append("docs/en has no markdown files")
    for lang in LANGS[1:]:
        missing = sorted(baseline - sets[lang])
        extra = sorted(sets[lang] - baseline)
        if missing:
            errors.append(f"docs/{lang} missing files: {missing}")
        if extra:
            errors.append(f"docs/{lang} extra files not in en: {extra}")

    for md in sorted(DOCS.rglob("*.md")):
        text = md.read_text(encoding="utf-8")
        first_line = text.splitlines()[0] if text.splitlines() else ""
        if md != DOCS / "README.md":
            for flag in ("🇬🇧", "🇮🇹", "🇫🇷", "🇪🇸"):
                if flag not in first_line:
                    errors.append(f"{md.relative_to(ROOT)} missing language switcher flag {flag} on line 1")
        for target in LINK_RE.findall(text):
            if target.startswith(("http://", "https://")):
                continue
            resolved = (md.parent / target).resolve()
            if not resolved.is_file():
                errors.append(f"{md.relative_to(ROOT)} has broken link -> {target}")

    if errors:
        for err in errors:
            print(f"::error::{err}")
        return 1
    print(f"Docs 4-language symmetry OK ({len(baseline)} pages x 4 languages + root portal, 0 broken links)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
