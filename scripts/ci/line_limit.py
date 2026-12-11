import fnmatch
import subprocess
import sys
from pathlib import Path

LIMIT = 500
ROOT = Path(__file__).resolve().parents[2]
EXEMPT_FILE = Path(__file__).with_name("line_limit_exempt.txt")
REASONS = {"generated", "lockfile", "vendored", "single-file-installer", "tool-managed"}
SNIFF_BYTES = 8192


def tracked() -> list[Path]:
    out = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, check=True, capture_output=True).stdout
    return [Path(p) for p in out.decode("utf-8").split("\0") if p]


def is_text(path: Path) -> bool:
    with (ROOT / path).open("rb") as handle:
        head = handle.read(SNIFF_BYTES)
    if b"\0" in head:
        return False
    try:
        head.decode("utf-8")
    except UnicodeDecodeError as exc:
        return exc.start >= len(head) - 3
    return True


def count(path: Path) -> int:
    with (ROOT / path).open("rb") as handle:
        return sum(1 for _ in handle)


def exemptions() -> tuple[dict[str, str], list[str]]:
    rules: dict[str, str] = {}
    problems: list[str] = []
    for number, raw in enumerate(EXEMPT_FILE.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        if not line:
            continue
        pattern, _, reason = line.partition(" ")
        if reason.strip() not in REASONS:
            problems.append(f"{EXEMPT_FILE.name}:{number}: reason must be one of {sorted(REASONS)}")
            continue
        rules[pattern] = reason.strip()
    return rules, problems


def main() -> int:
    rules, problems = exemptions()
    used: set[str] = set()
    for path in tracked():
        if not (ROOT / path).is_file() or (ROOT / path).is_symlink():
            continue
        key = path.as_posix()
        matched = [pattern for pattern in rules if fnmatch.fnmatchcase(key, pattern)]
        if matched:
            used.update(matched)
            continue
        if not is_text(path):
            continue
        lines = count(path)
        if lines > LIMIT:
            problems.append(f"{key}: {lines} lines, limit is {LIMIT}: split it by feature")
    problems.extend(f"{EXEMPT_FILE.name}: '{pattern}' matches no tracked file" for pattern in sorted(set(rules) - used))
    for problem in problems:
        print(problem, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
