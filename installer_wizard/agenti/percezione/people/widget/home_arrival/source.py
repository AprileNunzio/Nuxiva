def source() -> dict | None:
    from agenti.people import arrivals
    items = arrivals.recent()
    return {"items": items} if items else None
