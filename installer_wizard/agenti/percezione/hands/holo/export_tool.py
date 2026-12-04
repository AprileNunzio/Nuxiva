import json

from agenti.agent.registry import tool
from agenti.hands.holo import export3mf
from agenti.hands.holo.session import session


@tool("holo_export_3mf",
      "esporta l'oggetto olografico mostrato in un file 3MF a colori in millimetri, pronto per lo slicer; gli interni solo ipotizzati restano fuori "
      "salvo richiesta. Non stampa nulla: la stampa richiede sempre la conferma della persona",
      {"extent_mm": "dimensione reale in mm del lato più lungo, da 1 a 1000", "include_hypothesis": "true per includere anche le parti solo ipotizzate"},
      agent="hands", effects=("write",))
async def holo_export_3mf(extent_mm: str, include_hypothesis: str = "false") -> str:
    scene = session.snapshot().get("scene")
    if not scene:
        return "ERRORE holo_no_scene"
    try:
        size = float(extent_mm)
    except ValueError:
        return "ERRORE holo_bad_model"
    try:
        data, report = export3mf.build(scene, size, include_hypothesis.strip().lower() == "true")
        ident, _ = export3mf.save(data)
    except (ValueError, RuntimeError, OSError) as exc:
        return f"ERRORE {exc}"
    return json.dumps({**report, "file_id": ident, "print": "needs_human_confirmation"}, ensure_ascii=False)
