from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("dati_advise",
      "Prepara la consegna concreta dell'esperto «Dati e simulazione numerica»: costruisce modelli matematici, script di calcolo, analisi dei dati e visualizzazioni; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="dati", effects=("read",))
async def dati_advise(brief: str) -> str:
    return await runner.run("dati", brief)
