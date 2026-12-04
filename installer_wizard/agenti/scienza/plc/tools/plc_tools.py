from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("plc_advise",
      "Prepara la consegna concreta dell'esperto «Automazione industriale e PLC»: progetta logica PLC, quadri, sensori, attuatori e sicurezza macchine citando le norme applicabili; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="plc", effects=("read",))
async def plc_advise(brief: str) -> str:
    return await runner.run("plc", brief)
