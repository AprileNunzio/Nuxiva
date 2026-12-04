from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("agronomia_advise",
      "Prepara la consegna concreta dell'esperto «Biotecnologia e agronomia»: progetta colture, serre, idroponica e irrigazione di precisione citando dati agronomici; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="agronomia", effects=("read",))
async def agronomia_advise(brief: str) -> str:
    return await runner.run("agronomia", brief)
