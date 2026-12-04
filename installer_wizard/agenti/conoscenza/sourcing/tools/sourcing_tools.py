import json

from agenti.agent.registry import tool
from agenti.sourcing import quote, service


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


KINDS_COST_CHECK = frozenset(['cost_rollup'])


@tool("cost_check",
      "Somma una distinta di componenti in un preventivo: totale di riga, quota di ogni voce, margine di imprevisti, confronto con il budget e tempo di consegna più lungo; i prezzi vanno citati da fonti con data; il risultato dichiara ipotesi e limiti",
      {"request": "JSON con kind cost_rollup, items lista di {name, qty, unit_price, lead_days} e facoltativi budget e contingency_pct"},
      agent="sourcing", effects=("read",))
async def cost_check(request: str) -> str:
    import eng_service
    try:
        return json.dumps(eng_service.check(request, KINDS_COST_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"


@tool("bom_quote",
      "Quota una distinta base: per ogni voce cerca online il componente migliore nel profilo scelto, prende solo prezzi presenti nelle fonti e calcola preventivo, imprevisti, budget e tempi; le voci senza prezzo verificato restano escluse e segnalate",
      {"items": "JSON: lista di {name, qty, need} (al massimo 12 voci)", "profile": "economico, professionale o entrambi (facoltativo)",
       "budget": "budget massimo come numero (facoltativo)"},
      agent="sourcing", effects=("read",))
async def bom_quote(items: str, profile: str = "entrambi", budget: str = "") -> str:
    try:
        limit = float(budget) if str(budget).strip() else None
        return json.dumps(await quote.quote(items, str(profile or "entrambi"), _think, limit), ensure_ascii=False)
    except (service.SourcingError, ValueError, RuntimeError, TypeError) as exc:
        return f"ERRORE {exc}"
