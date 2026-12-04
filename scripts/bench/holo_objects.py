import argparse
import asyncio
import importlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "installer_wizard"))
importlib.import_module("tests")

from agenti.hands.holo.bench import runner  # noqa: E402


async def _report(args) -> dict:
    subjects = runner.from_file(args.subjects) if args.subjects else await runner.invent(args.count, args.lang)
    return await runner.run(subjects, args.lang)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--lang", default="it")
    parser.add_argument("--count", type=int, default=30)
    parser.add_argument("--subjects", default="")
    parser.add_argument("--json", default="")
    args = parser.parse_args()
    report = asyncio.run(_report(args))
    text = json.dumps(report, ensure_ascii=False, indent=1)
    if args.json:
        Path(args.json).write_text(text, encoding="utf-8")
    print(json.dumps(report["summary"], ensure_ascii=False, indent=1))
    return 0 if report["summary"]["failed"] == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
