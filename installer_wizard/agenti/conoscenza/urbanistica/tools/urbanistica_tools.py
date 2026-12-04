from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("urbanistica_advise",
      "Prepara la consegna concreta dell'esperto «Urbanistica e paesaggio»: analizza indici edificatori, vincoli, viabilità e aree verdi di un'area citando le norme locali trovate; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="urbanistica", effects=("read",))
async def urbanistica_advise(brief: str) -> str:
    return await runner.run("urbanistica", brief)
