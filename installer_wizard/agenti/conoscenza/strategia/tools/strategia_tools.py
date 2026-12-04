from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("strategia_advise",
      "Prepara la consegna concreta dell'esperto «Business model e strategia»: costruisce analisi di mercato, proposta di valore e business plan con dati citati; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="strategia", effects=("read",))
async def strategia_advise(brief: str) -> str:
    return await runner.run("strategia", brief)
