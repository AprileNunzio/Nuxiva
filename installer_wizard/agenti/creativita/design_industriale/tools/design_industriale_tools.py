from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("design_industriale_advise",
      "Prepara la consegna concreta dell'esperto «Industrial design»: cura forma, ergonomia, estetica e fattibilità produttiva di un prodotto; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="design_industriale", effects=("read",))
async def design_industriale_advise(brief: str) -> str:
    return await runner.run("design_industriale", brief)
