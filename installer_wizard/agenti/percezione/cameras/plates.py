"""Plates are too small in the whole picture: find each vehicle, cut it out of a full size frame and read it there."""
import asyncio
import re
import shutil

from agenti.cameras import detect, live, options

VEHICLE_WORDS = re.compile(r"\b(auto|automobile|autovettura|macchina|veicol\w*|furgone|camion|moto\w*|scooter|suv)\b", re.I)
MAX_VEHICLES = 3
MARGIN = 0.03
FIND = ("Trova i veicoli nell'immagine. Rispondi SOLO con JSON: {\"vehicles\": [{\"box_2d\": [ymin, xmin, ymax, xmax]}]} "
        "con coordinate da 0 a 1000. Senza veicoli la lista e vuota.")
READ = ("Leggi la targa del veicolo (scritta nera su rettangolo bianco, puo essere ruotata). Se non la leggi scrivi null, "
        "non inventare. Rispondi SOLO con JSON: {\"plate\": testo}")


def areas(data: object) -> list[tuple[float, float, float, float]]:
    """(left, top, width, height) as fractions of the picture, from the model's 0..1000 boxes."""
    rows = data.get("vehicles") if isinstance(data, dict) else None
    out = []
    for row in rows if isinstance(rows, list) else []:
        box = row.get("box_2d") if isinstance(row, dict) else None
        if not (isinstance(box, list) and len(box) == 4 and all(isinstance(v, int | float) for v in box)):
            continue
        top, left, bottom, right = (min(1000.0, max(0.0, float(v))) / 1000 for v in box)
        left, top = max(0.0, left - MARGIN), max(0.0, top - MARGIN)
        width, height = min(1.0, right + MARGIN) - left, min(1.0, bottom + MARGIN) - top
        if width > 0.05 and height > 0.05:
            out.append((left, top, width, height))
    return out[:MAX_VEHICLES]


def _full_frame(row: dict) -> bytes:
    exe = shutil.which("ffmpeg")
    if not exe:
        return b""
    chain = options.filters(options.get(row["id"]))
    command = [exe, "-nostdin", "-loglevel", "error", *live.ffmpeg_input(row), *(["-vf", ",".join(chain)] if chain else []),
               "-frames:v", "1", "-q:v", "2", "-f", "image2", "-c:v", "mjpeg", "pipe:1"]
    return live.run_once(command, live.ffmpeg_feed(row))


def _cut(frame: bytes, area: tuple[float, float, float, float]) -> bytes:
    left, top, width, height = area
    command = [shutil.which("ffmpeg") or "ffmpeg", "-loglevel", "error", "-f", "image2pipe", "-i", "pipe:0",
               "-vf", f"crop=iw*{width:.4f}:ih*{height:.4f}:iw*{left:.4f}:ih*{top:.4f}", "-frames:v", "1", "-q:v", "2", "-f", "mjpeg", "pipe:1"]
    return live.run_once(command, frame)


async def read(row: dict) -> list[str]:
    from agenti.brain import sight
    from agenti.brain.llm import BrainUnavailable
    if row.get("kind") != "ip":
        return []
    frame = await asyncio.to_thread(_full_frame, row)
    if not frame:
        return []
    found: list[str] = []
    try:
        vehicles, _ = await sight.look(frame, FIND, as_json=True, max_tokens=1200)
        for area in areas(vehicles):
            piece = await asyncio.to_thread(_cut, frame, area)
            if not piece:
                continue
            data, _ = await sight.look(piece, READ, as_json=True, max_tokens=1200)
            plate = detect.plate(str(data.get("plate") or "")) if isinstance(data, dict) else None
            if plate and plate["text"] not in found:
                found.append(plate["text"])
    except BrainUnavailable:
        return found
    return found
