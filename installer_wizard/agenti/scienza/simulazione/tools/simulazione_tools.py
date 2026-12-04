from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("simulazione_advise",
      "Prepara la consegna concreta dell'esperto «Simulazione e CAE»: imposta simulazioni strutturali, fluidodinamiche, termiche e cinematiche prima del prototipo con strumenti open source; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="simulazione", effects=("read",))
async def simulazione_advise(brief: str) -> str:
    return await runner.run("simulazione", brief)
