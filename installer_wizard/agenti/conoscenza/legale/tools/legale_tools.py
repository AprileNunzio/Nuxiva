from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("legale_advise",
      "Prepara la consegna concreta dell'esperto «Legale e contrattualistica»: prepara bozze di contratti, termini, privacy e analisi di proprietà intellettuale con fonti citate; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="legale", effects=("read",))
async def legale_advise(brief: str) -> str:
    return await runner.run("legale", brief)
