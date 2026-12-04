import json

from agenti.agent.registry import tool
from agenti.consulenza import service


@tool("consulenza_profili", "Elenca le discipline specialistiche disponibili con il loro profilo a sei blocchi (perimetro, competenze, consegne, verifiche, interfacce)", {}, agent="consulenza", effects=("read",))
async def consulenza_profili() -> str:
    rows = []
    for path in sorted(service.PROFILES.glob("*.json")):
        try:
            profile = service.load(path.stem)
        except service.AdviceError:
            continue
        rows.append({"id": path.stem, "name": profile["name"], "mode": profile["mode"]})
    return json.dumps(rows, ensure_ascii=False)
