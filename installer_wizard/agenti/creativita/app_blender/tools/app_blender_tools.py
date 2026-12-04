from agenti.agent.registry import tool
from agenti.software_hub.tools import software_hub_tools


@tool("blender_run",
      "Esegue Blender su un file di ingresso (formato .py) in una cartella isolata e mostra l'anteprima se il risultato è un'immagine; installa prima il programma con software_install se manca. Modellazione, rendering e animazione 3D: lo script Python usa bpy e salva nel percorso della variabile d'ambiente NUXIVA_OUT.",
      {"content": "contenuto del file di ingresso .py", "caption": "didascalia dell'anteprima (facoltativa)"},
      agent="app_blender", effects=("write",))
async def blender_run(content: str, caption: str = "") -> str:
    return await software_hub_tools.software_run("blender", content, caption)
