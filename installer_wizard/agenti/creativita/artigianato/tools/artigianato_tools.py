from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("artigianato_advise",
      "Prepara la consegna concreta dell'esperto «Artigianato e lavorazioni speciali»: pianifica lavori di falegnameria fine, ceramica, oreficeria, pelle e vetro con parametri di processo citati; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="artigianato", effects=("read",))
async def artigianato_advise(brief: str) -> str:
    return await runner.run("artigianato", brief)
