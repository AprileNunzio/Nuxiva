from agenti.agent.registry import tool
from agenti.software_hub.tools import software_hub_tools


@tool("calculix_run",
      "Esegue CalculiX su un file di ingresso (formato .inp) in una cartella isolata e mostra l'anteprima se il risultato è un'immagine; installa prima il programma con software_install se manca. Analisi agli elementi finiti: il file .inp descrive mesh, materiali e carichi; i risultati sono scritti accanto al file di ingresso.",
      {"content": "contenuto del file di ingresso .inp", "caption": "didascalia dell'anteprima (facoltativa)"},
      agent="app_calculix", effects=("write",))
async def calculix_run(content: str, caption: str = "") -> str:
    return await software_hub_tools.software_run("calculix", content, caption)
