from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("architettura_advise",
      "Prepara la consegna concreta dell'esperto «Architettura e BIM»: imposta spazi, distribuzione funzionale, volumi e computo metrico di un edificio con riferimenti normativi citati; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="architettura", effects=("read",))
async def architettura_advise(brief: str) -> str:
    return await runner.run("architettura", brief)
