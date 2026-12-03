import logging
import threading
import time

from agenti.desktop.deck import engine, signals

log = logging.getLogger("nuxiva.desktop.deck")
STAGE = "stage"
STAGE_TTL = 15 * 60
UNTOUCHED_MS = 3_600_000
_lock = threading.Lock()
_stage: dict[str, dict] = {}


def _ms(seconds: float) -> int:
    return max(0, int(seconds * 1000))


def forget_stage(client: str | None = None) -> None:
    with _lock:
        if client is None:
            _stage.clear()
        else:
            _stage.pop(client, None)


def _stage_of(client: str, now: float) -> dict | None:
    with _lock:
        entry = _stage.get(client)
        if entry and now - entry["at"] > STAGE_TTL:
            _stage.pop(client, None)
            return None
        return dict(entry) if entry else None


def _panel_kinds(ui: dict) -> str:
    kinds = sorted({str(p.get("type") or "") for p in ui.get("panels") or [] if isinstance(p, dict)})
    return "stage:" + "+".join(k for k in kinds if k)


def _category_of(widgets: list[dict]) -> str | None:
    counts: dict[str, int] = {}
    for m in widgets:
        if m.get("category"):
            counts[m["category"]] = counts.get(m["category"], 0) + 1
    return max(counts, key=counts.get) if counts else None


def _surfaces(desk, learner, now: float) -> tuple[list[dict], dict[str, str]]:
    known: dict[str, str] = {}
    out = []
    for item in desk.active():
        if not (item.get("intent") or item.get("fullscreen")):
            continue
        m = desk.widgets.get(item["id"], {})
        found = signals.entities(item.get("data"))
        known.update(found)
        touched = learner.interaction_ms(item["key"], now)
        age = _ms(now - float(item.get("opened_at") or item.get("shown_at") or now))
        quiet = max(age, UNTOUCHED_MS) if touched is None else touched
        out.append({
            "key": item["key"], "widget": item["id"], "category": m.get("category") or None,
            "entities": sorted(found), "age_ms": age, "idle_ms": quiet,
            "fullscreen": bool(item.get("fullscreen")), "pinned": bool(item.get("pos")),
            "essential": bool(item.get("essential") or m.get("essential")),
            "holds": bool(m.get("exclusive") or m.get("sticky") or m.get("standalone")),
        })
    return out, known


def _incoming(wanted: list[dict], ui: dict, text: str, known: dict[str, str]) -> tuple[dict, dict[str, str]]:
    panels = [p for p in ui.get("panels") or [] if isinstance(p, dict)]
    own = signals.entities(ui, *[p.get("data") for p in panels])
    known = {**known, **own}
    shared = sorted(set(own) | set(signals.mentioned(known, text)))
    arrivals = [{"widget": m["id"], "category": m.get("category") or None, "entities": shared} for m in wanted]
    visual = bool(wanted) or (ui.get("mode") == "focus" and bool(panels))
    if ui.get("mode") == "focus" and panels:
        arrivals.append({"widget": _panel_kinds(ui), "category": _category_of(wanted), "entities": shared})
    return {"arrivals": arrivals, "category": _category_of(wanted), "entities": shared, "visual": visual}, known


def _apply(desk, outcome: dict) -> None:
    changed = False
    for key in outcome["close"]:
        if key != STAGE and desk.instances.pop(key, None):
            changed = True
    for key in outcome["release"]:
        inst = desk.instances.get(key)
        if inst and inst.get("fullscreen"):
            inst["fullscreen"] = False
            changed = True
    if changed:
        desk.publish()


def _classic(desk, wanted: list[dict], ui: dict, client: str | None) -> None:
    desk.dismiss_intents(keep={m["id"] for m in wanted})
    _show(desk, wanted, ui, client)


def _show(desk, wanted: list[dict], ui: dict, client: str | None) -> None:
    for m in wanted:
        panel = next((p for p in ui.get("panels", []) if p.get("type") == m.get("panel_type")), None)
        desk.show(m["id"], (panel or {}).get("data") or {"title": ui.get("title", "")}, intent=True, client_id=client)


def arrive(desk, intent: str, ui: dict, client: str | None = None, text: str = "") -> dict | None:
    desk.request_started()
    wanted = [m for m in desk.widgets.values() if intent in m["intents"] and not m.get("standalone")]
    if not engine.available():
        _classic(desk, wanted, ui, client)
        return None
    from agenti.desktop.learner_bridge import bridge as learner
    now = time.time()
    who = client or ""
    surfaces, known = _surfaces(desk, learner, now)
    previous = _stage_of(who, now)
    if previous:
        known.update(previous["known"])
        surfaces.append({"key": STAGE, "widget": previous["widget"], "category": previous["category"],
                         "entities": sorted(previous["known"]), "age_ms": _ms(now - previous["at"]),
                         "idle_ms": UNTOUCHED_MS, "fullscreen": True, "stage": True})
    incoming, known = _incoming(wanted, ui, text, known)
    try:
        outcome = engine.decide({"surfaces": surfaces, "incoming": incoming})
    except ValueError as exc:
        log.error("Regia dei widget non calcolata, uso la chiusura classica: %s", exc)
        _classic(desk, wanted, ui, client)
        return None
    _apply(desk, outcome)
    verdicts = {d["key"]: d["verdict"] for d in outcome["decisions"]}
    keep_ids = {desk.instances[k]["id"] for k in outcome["keep"] if k in desk.instances}
    desk.dismiss_intents(keep={m["id"] for m in wanted} | keep_ids)
    _show(desk, wanted, ui, client)
    stage_verdict = verdicts.get(STAGE)
    with _lock:
        if ui.get("mode") == "focus" and ui.get("panels"):
            _stage[who] = {"at": now, "widget": _panel_kinds(ui), "category": _category_of(wanted),
                           "known": signals.entities(ui, *[p.get("data") for p in ui["panels"] if isinstance(p, dict)])}
        elif stage_verdict in (None, "close"):
            _stage.pop(who, None)
    staging = {"layout": outcome["layout"], "answer": outcome["answer"], "stage": stage_verdict,
               "closed": [k for k in outcome["close"] if k != STAGE]}
    if ui:
        ui["deck"] = staging
    return staging
