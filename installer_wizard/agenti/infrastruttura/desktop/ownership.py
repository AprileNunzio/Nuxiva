from collections import OrderedDict

LENS_CACHE = 256
_numbers: OrderedDict[tuple[int, str], int] = OrderedDict()
_counter = {"next": 1 << 40}


def key(principal: tuple[str, str] | None) -> str | None:
    return f"{principal[0]}:{principal[1]}" if principal else None


def of_request(request) -> str | None:
    from agenti.chat import turns
    return key(turns.request_owner(request))


def current() -> str | None:
    from agenti.chat import turns
    return key(turns.owner.get())


def visible(owner: str | None, viewer: str | None) -> bool:
    return not owner or owner == viewer


def lens(snap: dict, viewer: str | None) -> dict:
    desk = snap.get("desk")
    dialogue = snap.get("live_dialogue")
    agency = snap.get("agency")
    hidden = isinstance(desk, list) and any(isinstance(i, dict) and not visible(i.get("owner"), viewer) for i in desk)
    muted = isinstance(dialogue, dict) and not visible(dialogue.get("owner"), viewer)
    hidden_agency = isinstance(agency, dict) and not visible(agency.get("owner"), viewer)
    if not hidden and not muted and not hidden_agency:
        return snap
    out = dict(snap)
    if hidden:
        out["desk"] = [i for i in desk if not isinstance(i, dict) or visible(i.get("owner"), viewer)]
    if muted:
        out["live_dialogue"] = None
    if hidden_agency:
        out["agency"] = None
    return out


def build_number(shared: int, viewer: str | None) -> int:
    key = (shared, viewer or "")
    if key in _numbers:
        _numbers.move_to_end(key)
        return _numbers[key]
    _counter["next"] += 1
    _numbers[key] = _counter["next"]
    while len(_numbers) > LENS_CACHE:
        _numbers.popitem(last=False)
    return _numbers[key]
