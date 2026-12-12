from state import store


def source() -> dict | None:
    now = store.now_playing or {}
    title = str(now.get("title") or "")[:80]
    if not title:
        return None
    return {"title": title, "artist": str(now.get("artist") or "")[:60]}
