from agenti.agent.registry import tool
from agenti.software_hub.tools import software_hub_tools


@tool("inkscape_run",
      "Esegue Inkscape su un file di ingresso (formato .svg) in una cartella isolata e mostra l'anteprima se il risultato è un'immagine; installa prima il programma con software_install se manca. Grafica vettoriale: converte e rende file SVG in PNG, PDF o EPS.",
      {"content": "contenuto del file di ingresso .svg", "caption": "didascalia dell'anteprima (facoltativa)"},
      agent="app_inkscape", effects=("write",))
async def inkscape_run(content: str, caption: str = "") -> str:
    return await software_hub_tools.software_run("inkscape", content, caption)
