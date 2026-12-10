import json
import re
import sys
from pathlib import Path

MAX_SCORE = 1000
COVERED = ("system_prompt", "memory", "tool_guidance", "skills", "subagents")
PROMPT_BUDGET = 8000
_WORD = re.compile(r"[a-z0-9]{4,}")
_STOP = frozenset({"this", "that", "with", "from", "have", "will", "your", "about", "which", "there"})


def keywords(text: str) -> set[str]:
    return {word for word in _WORD.findall(text.lower()) if word not in _STOP}


def harness_text(harness: dict) -> str:
    entries = harness.get("entries", {})
    parts = []
    for component in COVERED:
        block = entries.get(component, {})
        if isinstance(block, dict):
            parts.extend(str(value) for value in block.values())
    return "\n".join(parts)


def score(harness: dict, task: str) -> int:
    wanted = keywords(task)
    if not wanted:
        return 0
    text = harness_text(harness)
    covered = len(wanted & keywords(text)) * MAX_SCORE // len(wanted)
    penalty = max(0, len(text) - PROMPT_BUDGET) * 100 // PROMPT_BUDGET
    return max(0, min(MAX_SCORE, covered - penalty))


def main(argv: list[str]) -> int:
    base = Path(argv[1]) if len(argv) > 1 else Path("/in")
    harness = json.loads((base / "harness.json").read_text(encoding="utf-8"))
    task = (base / "task.txt").read_text(encoding="utf-8")
    print(f"SCORE {score(harness, task)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
