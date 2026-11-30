from agenti.voices import languages


def language_name(lang: str | None) -> str:
    code = languages.base(lang or "") or languages.DEFAULT
    return languages.LANGS.get(code, (code, code, ()))[1]


def directive(lang: str | None = None) -> str:
    return f"Write every user-facing text in {language_name(lang)}."


def compose(body: str, lang: str | None = None) -> str:
    return f"{body} {directive(lang)}"
