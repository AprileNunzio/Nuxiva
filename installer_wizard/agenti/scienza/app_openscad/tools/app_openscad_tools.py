from agenti.agent.registry import tool
from agenti.software_hub.tools import software_hub_tools


@tool("openscad_run",
      "Esegue OpenSCAD su un file di ingresso (formato .scad) in una cartella isolata e mostra l'anteprima se il risultato è un'immagine; installa prima il programma con software_install se manca. Modellazione solida parametrica da testo: scrivi un file .scad con forme e variabili e ottieni un STL; ogni quota può essere una variabile.",
      {"content": "contenuto del file di ingresso .scad", "caption": "didascalia dell'anteprima (facoltativa)"},
      agent="app_openscad", effects=("write",))
async def openscad_run(content: str, caption: str = "") -> str:
    return await software_hub_tools.software_run("openscad", content, caption)
