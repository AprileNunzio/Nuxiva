MAX_ITEMS = 6


def _approvals() -> list[dict]:
    from agenti.autonomy import approvals
    return [{"kind": "plan", "id": str(a.get("id", ""))[:16], "title": str(a.get("title", ""))[:100], "text": str(a.get("summary", ""))[:300],
             "at": a.get("at")} for a in approvals.pending()]


def _consents() -> list[dict]:
    from agenti.capabilities import consent
    return [{"kind": "tool", "id": str(c["id"])[:64], "title": str(c.get("label") or c.get("tool") or "")[:100],
             "text": ", ".join(f"{k}: {v}" for k, v in list((c.get("args") or {}).items())[:4])[:300], "at": c.get("at"),
             "expires_in": c.get("expires_in")} for c in consent.pending()]


def source() -> dict | None:
    items = sorted(_consents() + _approvals(), key=lambda x: -(x.get("at") or 0))[:MAX_ITEMS]
    return {"items": items} if items else None
