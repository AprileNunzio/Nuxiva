import json
import os
import re
import shutil
from pathlib import Path

ALLOWED = frozenset(json.loads(Path(__file__).with_name("licenses.json").read_text(encoding="utf-8"))["allowed"])
TOKEN = re.compile(r"\(|\)|[A-Za-z0-9.+-]+")
MAX_EXPR = 120


def _parse(tokens: list[str], at: int) -> tuple[bool, int]:
    value, at = _term(tokens, at)
    while at < len(tokens) and tokens[at] in ("OR", "AND"):
        op = tokens[at]
        right, at = _term(tokens, at + 1)
        value = (value or right) if op == "OR" else (value and right)
    return value, at


def _term(tokens: list[str], at: int) -> tuple[bool, int]:
    if at >= len(tokens):
        raise ValueError("license_syntax")
    if tokens[at] == "(":
        value, at = _parse(tokens, at + 1)
        if at >= len(tokens) or tokens[at] != ")":
            raise ValueError("license_syntax")
        return value, at + 1
    if tokens[at] in ("OR", "AND", ")"):
        raise ValueError("license_syntax")
    return tokens[at] in ALLOWED, at + 1


def open_license(expression: str) -> bool:
    text = str(expression or "").strip()
    if not text or len(text) > MAX_EXPR or TOKEN.sub("", text).strip():
        return False
    tokens = TOKEN.findall(text)
    try:
        value, end = _parse(tokens, 0)
    except ValueError:
        return False
    return value and end == len(tokens)


def resources(requires: dict, where: Path | str = "/") -> dict:
    disk_free = shutil.disk_usage(where).free // 2 ** 20
    try:
        ram = os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES") // 2 ** 20
    except (ValueError, OSError):
        ram = 0
    need_disk = int(requires.get("disk_mb", 0))
    need_ram = int(requires.get("ram_mb", 0))
    return {"disk_free_mb": disk_free, "disk_needed_mb": need_disk, "ram_total_mb": ram, "ram_needed_mb": need_ram,
            "enough_disk": disk_free >= need_disk * 2, "enough_ram": ram >= need_ram}


def provided_by(binary_path: str, package: str) -> bool:
    import subprocess
    tool = shutil.which("dpkg-query")
    if tool is None:
        return False
    try:
        done = subprocess.run([tool, "-L", package], capture_output=True, text=True, timeout=20, env={"PATH": "/usr/bin:/bin", "LANG": "C"}, check=False)
    except (OSError, subprocess.TimeoutExpired):
        return False
    real = os.path.realpath(binary_path)
    listed = {os.path.realpath(line.strip()) for line in done.stdout.splitlines() if line.startswith("/")}
    return done.returncode == 0 and real in listed
