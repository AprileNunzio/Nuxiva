import json
import os
import tempfile
from pathlib import Path

import eng_service
from agenti.agent.registry import tool

KINDS_PCB_CHECK = frozenset(['trace_width', 'microstrip'])


@tool("pcb_check",
      "Verifica con calcoli veri un circuito stampato: larghezza minima di una pista per corrente e salto termico (curve IPC-2221) oppure impedenza di una linea microstrip; per alta velocità servono la pila di strati del fabbricante e un risolutore di campo",
      {"request": "JSON con kind trace_width (current_a, temp_rise_c, copper_oz, layer, available_width_mm) oppure microstrip (line microstrip, width_mm, height_mm, thickness_mm, er, target_ohm)"},
      agent="pcb", effects=("read",))
async def pcb_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_PCB_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"


def _save(text: str, title: str) -> Path:
    from agenti.shares import archive
    target = archive.unique(archive.folder("progetti"), archive.dated(f"{archive.clean(title, 'scheda')}.kicad_pcb", "scheda"))
    handle, temp = tempfile.mkstemp(dir=target.parent, prefix=".tmp-")
    try:
        with os.fdopen(handle, "w", encoding="utf-8") as out:
            out.write(text)
            out.flush()
            os.fsync(out.fileno())
        os.chmod(temp, 0o644)
        os.replace(temp, target)
    except OSError:
        Path(temp).unlink(missing_ok=True)
        raise
    return target


@tool("pcb_export",
      "Scrive un circuito stampato come file .kicad_pcb apribile in KiCad, con contorno della scheda, componenti con i loro pad, collegamenti tra i pin e piste facoltative; salva il file nella cartella condivisa Progetti. Non instrada da solo e non sostituisce il controllo delle regole di progetto prima della produzione",
      {"request": "JSON con title, board (width_mm, height_mm, thickness_mm), parts (ref, value, at [x,y] in mm, rot, pads con number, at, size, shape rect/circle/oval, drill), nets (name, pins come \"R1.2\") e tracks facoltative (net, layer F.Cu/B.Cu, from, to, width_mm)"},
      agent="pcb", effects=("write",))
async def pcb_export(request: str) -> str:
    try:
        text, report = eng_service.export_kicad(request)
        saved = _save(text, str(report.get("title") or "scheda"))
    except (ValueError, RuntimeError, OSError) as exc:
        return f"ERRORE {exc}"
    return json.dumps({**report, "file": saved.name, "folder": saved.parent.name}, ensure_ascii=False)
