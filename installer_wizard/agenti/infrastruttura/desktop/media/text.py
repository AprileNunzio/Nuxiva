import re
import unicodedata

_INVISIBLE = re.compile(r"[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f​-‏‪-‮⁦-⁩﻿]")
_SPACE = re.compile(r"\s+")


def clean(value, limit: int) -> str:
    if not isinstance(value, str):
        return ""
    text = unicodedata.normalize("NFC", _INVISIBLE.sub("", value))
    return _SPACE.sub(" ", text).strip()[:limit]


def body(value, limit: int) -> str:
    if not isinstance(value, str):
        return ""
    text = unicodedata.normalize("NFC", _INVISIBLE.sub("", value.replace("\r\n", "\n")))
    lines = [_SPACE.sub(" ", line).strip() for line in text.split("\n")]
    joined = re.sub(r"\n{3,}", "\n\n", "\n".join(lines)).strip()
    return joined[:limit]
