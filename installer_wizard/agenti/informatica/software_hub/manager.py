import asyncio
import hashlib
import json
import os
import time
from pathlib import Path

from config import STATE_DIR

from agenti.software_hub import catalog, installer

JOB_STALE_S = installer.TIMEOUT + 120
ACTORS = frozenset({"agent", "store", "user"})
LIMIT_MAX = 200
LOCK = asyncio.Lock()
TASKS: set[asyncio.Task] = set()


def folder() -> Path:
    path = Path(STATE_DIR) / "software"
    path.mkdir(parents=True, exist_ok=True, mode=0o700)
    return path


def _atomic(path: Path, text: str) -> None:
    tmp = path.with_suffix(f".{os.getpid()}.tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as handle:
        handle.write(text)
    tmp.replace(path)


def jobs() -> dict[str, dict]:
    try:
        data = json.loads((folder() / "jobs.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    now = time.time()
    rows = {}
    for app_id, job in (data.items() if isinstance(data, dict) else []):
        if isinstance(job, dict) and job.get("status") == "running" and now - float(job.get("started", 0)) > JOB_STALE_S:
            job = {**job, "status": "interrupted"}
        rows[app_id] = job
    return rows


def _save_job(app_id: str, job: dict) -> None:
    rows = jobs()
    rows[app_id] = job
    keep = dict(sorted(rows.items(), key=lambda kv: float(kv[1].get("started", 0)))[-200:])
    _atomic(folder() / "jobs.json", json.dumps(keep, ensure_ascii=False))


def audit(actor: str, op: str, app_id: str, package: str, result: str) -> None:
    path = folder() / "audit.log"
    prev = "0" * 64
    if path.is_file():
        with path.open("rb") as handle:
            handle.seek(max(0, path.stat().st_size - 4096))
            lines = handle.read().decode("utf-8", "replace").splitlines()
        for line in reversed(lines):
            try:
                prev = json.loads(line)["hash"]
                break
            except (ValueError, KeyError):
                continue
    body = {"ts": round(time.time(), 3), "actor": actor, "op": op, "app": app_id, "package": package, "result": result, "prev": prev}
    body["hash"] = hashlib.sha256(json.dumps(body, sort_keys=True).encode()).hexdigest()
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
    with os.fdopen(fd, "a", encoding="utf-8") as handle:
        handle.write(json.dumps(body, ensure_ascii=False) + "\n")


def history(limit: int = 50) -> list[dict]:
    path = folder() / "audit.log"
    if not path.is_file():
        return []
    rows = []
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines()[-max(1, min(limit, LIMIT_MAX)):]:
        try:
            rows.append(json.loads(line))
        except ValueError:
            continue
    return rows


def verify_history() -> bool:
    prev = "0" * 64
    for row in history(10 ** 6):
        body = {k: v for k, v in row.items() if k != "hash"}
        if row.get("prev") != prev or hashlib.sha256(json.dumps(body, sort_keys=True).encode()).hexdigest() != row.get("hash"):
            return False
        prev = row["hash"]
    return True


def _state(app: dict, present: set[str], rows: dict[str, dict]) -> str:
    job = rows.get(app["id"])
    if job and job.get("status") == "running":
        return "installing" if job.get("op") == "install" else "removing"
    return "installed" if app["install"]["package"] in present else "available"


def listing(query: str = "", category: str = "", state: str = "", limit: int = 60, offset: int = 0) -> dict:
    apps = catalog.load_all()
    present = installer.installed_packages(sorted({a["install"]["package"] for a in apps.values()}))
    rows = jobs()
    needle = " ".join(str(query).lower().split())[:80]
    found = []
    for app_id in sorted(apps):
        app = apps[app_id]
        if category and app.get("category") != category:
            continue
        current = _state(app, present, rows)
        if state and current != state:
            continue
        if needle and needle not in f"{app_id} {app['name']} {app.get('summary', '')} {app.get('category', '')}".lower():
            continue
        found.append({"id": app_id, "name": app["name"], "category": app.get("category", ""), "summary": app.get("summary", ""), "license": app["license"],
                      "homepage": app.get("homepage", ""), "disk_mb": app["requires"].get("disk_mb", 0), "ram_mb": app["requires"].get("ram_mb", 0),
                      "state": current, "installed": current == "installed", "scriptable": "drive" in app,
                      "heavy": app["requires"].get("disk_mb", 0) >= installer.HEAVY_DISK_MB or app["requires"].get("ram_mb", 0) >= installer.HEAVY_RAM_MB})
    limit = max(1, min(int(limit), LIMIT_MAX))
    offset = max(0, int(offset))
    counts: dict[str, int] = {}
    for app in apps.values():
        counts[app.get("category", "")] = counts.get(app.get("category", ""), 0) + 1
    return {"total": len(found), "offset": offset, "apps": found[offset:offset + limit], "categories": {k: {"names": v, "count": counts.get(k, 0)} for k, v in catalog.categories().items()},
            "installed_count": sum(1 for app in apps.values() if app["install"]["package"] in present)}


def describe(app_id: str) -> dict:
    report = installer.plan(app_id, check_available=True)
    job = jobs().get(app_id)
    return {**report, "state": _state(catalog.get(app_id), installer.installed_packages([report["package"]]), jobs()), "job": job}


def _actor(actor: str) -> str:
    return actor if actor in ACTORS else "user"


async def _execute(op: str, app_id: str, actor: str, approved: bool) -> dict:
    app = catalog.get(app_id)
    package = app["install"]["package"]
    actor = _actor(actor)
    report = installer.plan(app_id, check_available=op == "install")
    if op == "install" and report["heavy"] and not approved and not report["installed"]:
        return {**report, "status": "needs_confirmation"}
    current = jobs().get(app_id)
    if LOCK.locked() or (current and current.get("status") == "running"):
        return {**report, "status": "busy"}
    async with LOCK:
        started = time.time()
        _save_job(app_id, {"op": op, "status": "running", "actor": actor, "started": started})
        audit(actor, f"{op}_start", app_id, package, "running")
        try:
            result = await (installer.install(app_id) if op == "install" else installer.remove(app_id))
        except (OSError, ValueError) as exc:
            result = {**report, "status": "failed", "log_tail": str(exc)[:300]}
        outcome = str(result.get("status"))
        _save_job(app_id, {"op": op, "status": "done" if outcome in ("installed", "removed", "already_installed", "not_installed") else "failed", "result": outcome,
                           "actor": actor, "started": started, "finished": time.time()})
        audit(actor, f"{op}_end", app_id, package, outcome)
    return result


async def install(app_id: str, actor: str = "agent", approved: bool = False) -> dict:
    return await _execute("install", app_id, actor, approved)


async def remove(app_id: str, actor: str = "agent") -> dict:
    return await _execute("remove", app_id, actor, True)


def start(op: str, app_id: str, actor: str = "store", approved: bool = False) -> dict:
    if op not in ("install", "remove"):
        raise ValueError("op_invalid")
    catalog.get(app_id)
    report = installer.plan(app_id, check_available=op == "install")
    if op == "install" and report["heavy"] and not approved and not report["installed"]:
        return {**report, "status": "needs_confirmation"}
    if op == "install" and not report["installable"] and not report["installed"]:
        return {**report, "status": "blocked"}
    task = asyncio.get_running_loop().create_task(_execute(op, app_id, actor, approved))
    TASKS.add(task)
    task.add_done_callback(TASKS.discard)
    return {**report, "status": "accepted"}
