from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("video_advise",
      "Prepara la consegna concreta dell'esperto «Video, animazione e motion graphics»: prepara storyboard, montaggio, animazione 3D, motion graphics ed effetti; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="video", effects=("read",))
async def video_advise(brief: str) -> str:
    return await runner.run("video", brief)
