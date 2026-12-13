import asyncio
import logging
import re
import time

from agenti.cameras import detect, live, options, plates

log = logging.getLogger("nuxiva.cameras.diary")
SKIP = {"caption", "offline", "online"}
MIN_GAP_S = 30.0
MAX_TEXT = 400
PROMPT = ("Descrivi in italiano, in una o due frasi concrete, tutto ciò che si vede ora in questa immagine di telecamera: persone (numero, cosa fanno, "
          "colore dei vestiti, volto coperto o no, senza indovinare identità), veicoli (tipo, colore) e le targhe leggibili, pacchi, animali, "
          "cadute o situazioni insolite. Rispondi SOLO con JSON: {\"description\": testo, \"plates\": [targhe lette], \"flags\": "
          "[\"fall\" se qualcuno è caduto a terra, \"covered\" se un volto è coperto, \"package\" se c'è un pacco, \"cry\" non applicabile]}.")
_last: dict[str, float] = {}
FLAG_KINDS = {"fall": "fall", "covered": "covered", "package": "package"}


def clean(text: object, limit: int = MAX_TEXT) -> str:
    return re.sub(r"[\x00-\x1f\x7f]", " ", " ".join(str(text or "").split()))[:limit]


def plates_of(raw: object) -> list[str]:
    out = []
    for item in (raw if isinstance(raw, list) else [])[:4]:
        found = detect.plate(str(item))
        if found and found["text"] not in out:
            out.append(found["text"])
    return out


def compose(data: dict) -> tuple[str, list[str], list[str]]:
    text = clean(data.get("description"))
    plates = plates_of(data.get("plates"))
    flags = [f for f in (data.get("flags") if isinstance(data.get("flags"), list) else []) if f in FLAG_KINDS][:3]
    if plates:
        text = clean(f"{text} Targhe: {', '.join(plates)}.")
    return text, plates, flags


def store(row: dict, text: str, at: float) -> None:
    from agenti.sentinel import record
    record.record("camera.scene", record.NUXIVA, "sentinel.camera.scene", {"camera": row["name"][:60], "text": text},
                  "household", "cameras", place=options.get(row["id"]).get("room") or None, at=at)


async def describe(row: dict) -> dict | None:
    from agenti.brain import sight
    from agenti.brain.llm import BrainUnavailable
    frame = await live.snapshot_bytes(row)
    if not frame:
        return None
    try:
        data, _ = await sight.look(frame, PROMPT, as_json=True, max_tokens=400)
    except BrainUnavailable:
        return None
    return data if isinstance(data, dict) else None


async def transcribe(entry: dict) -> str:
    row = next((r for r in live.all_rows() if r["id"] == entry.get("source")), None)
    if row is None or not options.get(row["id"]).get("diary", True):
        return ""
    now = time.time()
    if now - _last.get(row["id"], 0.0) < MIN_GAP_S:
        return ""
    _last[row["id"]] = now
    data = await describe(row)
    if data is None:
        return ""
    if "plate" in options.get(row["id"]).get("detectors", []) and plates.VEHICLE_WORDS.search(str(data.get("description") or "")):
        data["plates"] = await plates.read(row)
    text, _, flags = compose(data)
    if not text:
        return ""
    store(row, text, now)
    from agenti.cameras import events
    for flag in flags:
        events.add(FLAG_KINDS[flag], row["id"], row["name"], clean(text))
    return text


def schedule(entry: dict) -> None:
    if entry.get("kind") in SKIP or entry.get("origin") == "diary":
        return
    try:
        loop = asyncio.get_running_loop()
    except RuntimeError:
        return
    loop.create_task(_guarded(entry))


async def _guarded(entry: dict) -> None:
    try:
        await transcribe(entry)
    except Exception:
        log.exception("Trascrizione dell'evento non riuscita")


def search(words: str, hours: float = 24.0, camera: str = "", limit: int = 12) -> list[dict]:
    from agenti.sentinel.journal import journal, SentinelUnavailable
    now = int(time.time() * 1000)
    query = {"from_ms": now - int(max(0.1, min(720.0, hours)) * 3_600_000), "to_ms": now, "groups": ["appearance"], "limit": 500}
    try:
        page = journal.query(query)
    except (SentinelUnavailable, ValueError):
        return []
    terms = [t for t in re.split(r"\W+", words.lower()) if len(t) > 2]
    rows = []
    for event in page.get("events", []):
        if event.get("kind") != "camera.scene":
            continue
        params = event.get("narrative", {}).get("params", {})
        blob = f"{params.get('camera', '')} {params.get('text', '')}".lower()
        if camera and camera.lower() not in params.get("camera", "").lower():
            continue
        score = sum(1 for t in terms if t in blob)
        if terms and not score:
            continue
        rows.append({"at": event["at_ms"] / 1000, "camera": params.get("camera", ""), "text": params.get("text", ""), "score": score})
    rows.sort(key=lambda r: (-r["score"], -r["at"]))
    return rows[:limit]
