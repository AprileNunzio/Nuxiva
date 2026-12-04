import json

from agenti.agent.registry import tool
from agenti.sourcing import service


async def _think(prompt: str) -> dict:
    from agenti.brain.llm import generate
    reply = await generate(prompt, as_json=True, max_tokens=1400, kind="deep", component="sourcing")
    if not isinstance(reply, dict):
        raise service.SourcingError("sourcing_bad_reply")
    return reply


@tool("part_sourcing",
      "Cerca online il componente, il materiale o la soluzione migliore per un pezzo: candidati economici e professionali con prezzo, fornitore, collegamento e alternativa migliore; "
      "ogni dato cita la fonte e ciò che le fonti non dicono resta vuoto, mai inventato",
      {"part": "il pezzo o la funzione da realizzare (per esempio sensore di corrente, cilindro idraulico, lega per il telaio)",
       "need": "requisiti con numeri e unità (tensione, carico, temperatura, ambiente, dimensioni), facoltativo",
       "profile": "economico, professionale o entrambi (facoltativo, entrambi se vuoto)"},
      agent="sourcing", effects=("read",))
async def part_sourcing(part: str, need: str = "", profile: str = "entrambi") -> str:
    try:
        return json.dumps(await service.find(str(part), str(need or ""), str(profile or "entrambi"), _think), ensure_ascii=False)
    except (service.SourcingError, ValueError) as exc:
        return f"ERRORE {exc}"
