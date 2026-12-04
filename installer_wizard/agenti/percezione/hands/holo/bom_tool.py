import json

from agenti.agent.registry import tool
from agenti.hands.holo import bom
from agenti.hands.holo.session import session


@tool("holo_bom",
      "elenca i pezzi dell'oggetto olografico mostrato come distinta base: gruppo, forma, quantità, ingombro stimato in mm; "
      "i valori sono stime visive del modello, mai dati di progetto",
      {"extent_mm": "dimensione reale in mm del lato più lungo dell'oggetto, da 1 a 1000000"},
      agent="hands", effects=("read",))
async def holo_bom(extent_mm: str) -> str:
    scene = session.snapshot().get("scene")
    if not scene:
        return "ERRORE holo_no_scene"
    try:
        size = float(extent_mm)
    except ValueError:
        return "ERRORE holo_bad_model"
    try:
        return json.dumps(bom.build(scene, size), ensure_ascii=False)
    except ValueError as exc:
        return f"ERRORE {exc}"
