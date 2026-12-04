from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("moda_advise",
      "Prepara la consegna concreta dell'esperto «Moda e modellistica tessile»: prepara cartamodelli, tagli, scelta di filati e tessuti e fasi di confezione; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="moda", effects=("read",))
async def moda_advise(brief: str) -> str:
    return await runner.run("moda", brief)
