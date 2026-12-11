import time

RECENT = 600
LIMIT = 8
STATE = {"queued": "queued", "running": "running", "done": "done", "error": "failed", "cancelled": "done"}


def _row(r: dict) -> dict:
    failed = r["state"] == "error"
    return {"title": r["title"], "state": STATE.get(r["state"], "queued"),
            "progress": None if failed or r["state"] == "cancelled" else round(float(r.get("progress") or 0) * 100),
            "detail": (r.get("error") if failed else r.get("stage") or r.get("summary") or "")[:120],
            "started_at": r.get("created")}


def source() -> dict | None:
    from agenti.tasks.registry import ACTIVE, registry
    now = time.time()
    rows = [r for r in registry.rows() if r["state"] in ACTIVE or now - float(r.get("finished") or 0) < RECENT]
    if not rows:
        return None
    rows.sort(key=lambda r: (r["state"] not in ACTIVE, -r["updated"]))
    return {"tasks": [_row(r) for r in rows[:LIMIT]]}
