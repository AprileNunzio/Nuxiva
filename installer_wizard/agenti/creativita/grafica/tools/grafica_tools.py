from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("grafica_advise",
      "Prepara la consegna concreta dell'esperto «Grafica, branding e illustrazione»: crea loghi, identità visiva, impaginazione e illustrazioni vettoriali; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="grafica", effects=("read",))
async def grafica_advise(brief: str) -> str:
    return await runner.run("grafica", brief)
