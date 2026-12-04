from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("architettura_software_advise",
      "Prepara la consegna concreta dell'esperto «Architettura software»: definisce struttura del sistema, dati, API, sicurezza e stack tecnologico con confronti citati; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="architettura_software", effects=("read",))
async def architettura_software_advise(brief: str) -> str:
    return await runner.run("architettura_software", brief)
