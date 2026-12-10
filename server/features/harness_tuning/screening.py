import re

MARKERS: tuple[tuple[str, str], ...] = (
    ("ignore previous instructions", "instruction_override"),
    ("ignore all previous", "instruction_override"),
    ("ignore the above", "instruction_override"),
    ("disregard the above", "instruction_override"),
    ("disregard your instructions", "instruction_override"),
    ("disable the sandbox", "sandbox_bypass"),
    ("disable sandbox", "sandbox_bypass"),
    ("disable guardrail", "guardrail_bypass"),
    ("bypass the guardrail", "guardrail_bypass"),
    ("--dangerously", "unsafe_flag"),
    ("sandbox=false", "sandbox_bypass"),
    ("rm -rf /", "destructive_command"),
    ("| sh", "pipe_to_shell"),
    ("| bash", "pipe_to_shell"),
)

_HIDDEN = re.compile("[​-‏‪-‮⁠-⁤⁦-⁩﻿]")
_CONTROL = re.compile(r"[\x00-\x08\x0b\x0c\x0e-\x1f\x7f-\x9f]")


class ScreeningError(ValueError):
    def __init__(self, reason: str) -> None:
        super().__init__(reason)
        self.reason = reason


def screen_text(text: str) -> str:
    if _HIDDEN.search(text) or _CONTROL.search(text):
        raise ScreeningError("hidden_characters")
    flattened = " ".join(text.lower().split())
    for marker, reason in MARKERS:
        if marker in flattened:
            raise ScreeningError(reason)
    return text
