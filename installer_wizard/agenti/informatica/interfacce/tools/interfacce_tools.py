from agenti.agent.registry import tool
from agenti.consulenza import runner


@tool("interfacce_advise",
      "Prepara la consegna concreta dell'esperto «Interfacce, UI e UX»: progetta flussi utente, interfacce accessibili, design system e componenti web e mobile; restituisce testo, formati di file proposti, ipotesi, dati mancanti e cosa richiede persone o verifiche; le affermazioni tecniche sono legate alle fonti trovate e la revisione umana è sempre richiesta",
      {"brief": "richiesta completa con obiettivo, vincoli, misure e dati noti"},
      agent="interfacce", effects=("read",))
async def interfacce_advise(brief: str) -> str:
    return await runner.run("interfacce", brief)
