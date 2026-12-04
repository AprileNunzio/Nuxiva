from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("didattica_advise",
      "Prepara la consegna concreta dell'esperto «Didattica e instructional design»: costruisce corsi, piani di studio, esercizi e simulazioni formative; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="didattica", effects=("read",))
async def didattica_advise(brief: str) -> str:
    return await runner.run("didattica", brief)
