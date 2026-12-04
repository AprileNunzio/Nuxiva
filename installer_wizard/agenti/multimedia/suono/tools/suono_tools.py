from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("suono_advise",
      "Prepara la consegna concreta dell'esperto «Audio, musica e sound design»: compone, arrangia, progetta suoni, podcast ed effetti audio; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="suono", effects=("read",))
async def suono_advise(brief: str) -> str:
    return await runner.run("suono", brief)
