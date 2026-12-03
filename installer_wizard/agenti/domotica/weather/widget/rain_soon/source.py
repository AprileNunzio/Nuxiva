from datetime import datetime

WET = 0.2
DRY = 0.1
HORIZON = 4
SLOT_MINUTES = 15
STALE = 1800


def _slots(nowcast: list) -> list[float | None]:
    out = []
    for slot in nowcast[: HORIZON + 4]:
        rain = slot.get("rain") if isinstance(slot, dict) else None
        out.append(float(rain) if isinstance(rain, (int, float)) and not isinstance(rain, bool) and rain >= 0 else None)
    return out


def change(slots: list[float | None]) -> tuple[str, int] | None:
    if not slots or slots[0] is None:
        return None
    if slots[0] < DRY:
        hit = next((i for i, r in enumerate(slots[1: HORIZON + 1], 1) if r is not None and r >= WET), None)
        return ("starts", hit * SLOT_MINUTES) if hit else None
    if slots[0] >= WET:
        hit = next((i for i, r in enumerate(slots[1: HORIZON + 1], 1) if r is not None and r < DRY and all(x is not None and x < DRY for x in slots[i: HORIZON + 1])), None)
        return ("stops", hit * SLOT_MINUTES) if hit else None
    return None


def source() -> dict | None:
    from agenti.weather.latest import payload
    data = payload(STALE)
    slots = _slots((data or {}).get("nowcast") or [])
    found = change(slots)
    if not found:
        return None
    kind, minutes = found
    peak = max((r for r in slots if r is not None), default=0.0)
    return {"level": kind, "minutes": minutes, "peak": round(peak, 1), "slots": [None if r is None else round(r, 2) for r in slots],
            "place": str(data.get("location") or "")[:60], "at": datetime.now().timestamp()}
