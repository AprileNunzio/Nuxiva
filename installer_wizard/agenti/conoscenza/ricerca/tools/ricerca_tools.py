from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("ricerca_advise",
      "Prepara la consegna concreta dell'esperto «Ricerca scientifica e bibliografia»: sintetizza articoli, mappa lo stato dell'arte e progetta esperimenti citando le fonti; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="ricerca", effects=("read",))
async def ricerca_advise(brief: str) -> str:
    return await runner.run("ricerca", brief)
