from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("qualita_advise",
      "Prepara la consegna concreta dell'esperto «Qualità, collaudo e documentazione»: controlla le incongruenze tra gli esperti e scrive piani di collaudo, manuali d'uso e specifiche tecniche; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="qualita", effects=("read",))
async def qualita_advise(brief: str) -> str:
    return await runner.run("qualita", brief)
