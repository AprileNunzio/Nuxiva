import time

STALE = 6 * 3600


def payload(stale: float = STALE) -> dict | None:
    from agenti.weather import provider
    hits = [hit for hit in list(provider.cache.values()) if isinstance(hit, tuple) and len(hit) == 2 and isinstance(hit[1], dict)]
    if not hits:
        return None
    at, data = max(hits, key=lambda h: h[0])
    return data if time.time() - at < stale else None
