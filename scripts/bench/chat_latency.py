import argparse
import asyncio
import importlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "installer_wizard"))
importlib.import_module("tests")

from agenti.chat.bench import runner  # noqa: E402


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--live", default="")
    parser.add_argument("--token", default="")
    parser.add_argument("--rounds", type=int, default=1)
    parser.add_argument("--first", type=float, default=0.9)
    parser.add_argument("--total", type=float, default=1.3)
    parser.add_argument("--overhead", type=float, default=0.45)
    parser.add_argument("--json", default="")
    args = parser.parse_args()
    if args.live:
        rows = asyncio.run(runner.run_live(args.live, args.token, args.rounds))
    else:
        rows = asyncio.run(runner.run_offline(args.first, args.total, args.overhead, args.rounds))
    summary = runner.summarize(rows)
    print(runner.render(summary))
    for lang, stat in runner.by_language(rows).items():
        print(f"{lang:<4}{stat['n']:>3}{stat['first_median_s']:>9}{stat['lane_share']:>6}")
    if args.json:
        Path(args.json).write_text(json.dumps({"summary": summary, "rows": rows}, ensure_ascii=False, indent=2), encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
