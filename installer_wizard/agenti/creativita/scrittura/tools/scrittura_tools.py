from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("scrittura_advise",
      "Prepara la consegna concreta dell'esperto «Scrittura e storytelling»: scrive sceneggiature, libri, articoli, manuali narrativi, discorsi e testi con voce coerente; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="scrittura", effects=("read",))
async def scrittura_advise(brief: str) -> str:
    return await runner.run("scrittura", brief)
