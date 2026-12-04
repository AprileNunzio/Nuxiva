from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("finanza_advise",
      "Prepara la consegna concreta dell'esperto «Finanza e fisco»: imposta flussi di cassa, prezzi, margini e budget con regole fiscali citate; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="finanza", effects=("read",))
async def finanza_advise(brief: str) -> str:
    return await runner.run("finanza", brief)
