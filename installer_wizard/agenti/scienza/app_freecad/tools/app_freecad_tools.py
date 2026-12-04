from agenti.agent.registry import tool
from agenti.software_hub.tools import software_hub_tools


@tool("freecad_run",
      "Esegue FreeCAD su un file di ingresso (formato .py) in una cartella isolata e mostra l'anteprima se il risultato è un'immagine; installa prima il programma con software_install se manca. CAD parametrico scriptabile: lo script Python usa il modulo FreeCAD, crea le parti e le esporta nel percorso indicato dalla variabile d'ambiente NUXIVA_OUT (STEP, STL o IGES).",
      {"content": "contenuto del file di ingresso .py", "caption": "didascalia dell'anteprima (facoltativa)"},
      agent="app_freecad", effects=("write",))
async def freecad_run(content: str, caption: str = "") -> str:
    return await software_hub_tools.software_run("freecad", content, caption)
