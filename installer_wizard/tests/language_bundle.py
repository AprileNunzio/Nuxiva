from pathlib import Path

from agenti.locale.colocated.repository import LanguageFileRepository


def dictionary(path: Path) -> dict[str, str]:
    return dict(LanguageFileRepository().dictionary(path) or {})
