from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("fabbricazione_advise",
      "Prepara la consegna concreta dell'esperto «CAM e fabbricazione digitale»: trasforma modelli in strategie di lavorazione, parametri di stampa 3D, taglio laser o fresatura; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="fabbricazione", effects=("read",))
async def fabbricazione_advise(brief: str) -> str:
    return await runner.run("fabbricazione", brief)
