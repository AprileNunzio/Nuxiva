from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("conformita_advise",
      "Prepara la consegna concreta dell'esperto «Normativa e sicurezza»: verifica standard tecnici, conformità, certificazioni, rischi e procedure di sicurezza citando le fonti; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="conformita", effects=("read",))
async def conformita_advise(brief: str) -> str:
    return await runner.run("conformita", brief)
