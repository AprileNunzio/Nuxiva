from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("interni_advise",
      "Prepara la consegna concreta dell'esperto «Interior design e arredo»: definisce layout, materiali, palette, illuminazione degli interni e distinta degli arredi; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="interni", effects=("read",))
async def interni_advise(brief: str) -> str:
    return await runner.run("interni", brief)
