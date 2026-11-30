import re
from dataclasses import dataclass

SPLIT = re.compile(r"(?<=[.!?…])\s+|(?<=[。！？])\s*")
BULLET = re.compile(r"^\s*(?:[-*•]|\d+[.)])\s+")
FENCE = "```"


@dataclass(frozen=True)
class Measure:
    chars: int
    sentences: tuple[str, ...]
    bullets: int
    code_blocks: int


def sentences(text: str) -> tuple[str, ...]:
    return tuple(part.strip() for part in SPLIT.split(str(text or "").strip()) if part.strip())


def measure(reply: str) -> Measure:
    text = str(reply or "")
    lines = text.splitlines()
    return Measure(
        chars=len(text.strip()),
        sentences=sentences(text),
        bullets=sum(1 for line in lines if BULLET.match(line)),
        code_blocks=text.count(FENCE) // 2,
    )
