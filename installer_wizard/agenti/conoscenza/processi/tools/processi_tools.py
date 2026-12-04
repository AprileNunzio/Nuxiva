from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("processi_advise",
      "Prepara la consegna concreta dell'esperto «Ottimizzazione di processi e operazioni»: disegna flussi di lavoro, procedure operative e catene di fornitura; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="processi", effects=("read",))
async def processi_advise(brief: str) -> str:
    return await runner.run("processi", brief)
