from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("servizi_cloud_advise",
      "Prepara la consegna concreta dell'esperto «Backend e DevOps»: progetta servizi, automazioni, container, pipeline CI/CD e infrastruttura cloud sicura; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="servizi_cloud", effects=("read",))
async def servizi_cloud_advise(brief: str) -> str:
    return await runner.run("servizi_cloud", brief)
