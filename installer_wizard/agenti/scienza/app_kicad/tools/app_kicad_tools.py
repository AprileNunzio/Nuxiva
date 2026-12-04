from agenti.agent.registry import tool
from agenti.software_hub.tools import software_hub_tools


@tool("kicad_run",
      "Esegue KiCad su un file di ingresso (formato .kicad_sch) in una cartella isolata e mostra l'anteprima se il risultato è un'immagine; installa prima il programma con software_install se manca. Schede elettroniche: kicad-cli esporta schemi e circuiti in SVG, PDF, Gerber e controlla le regole; il file di ingresso è uno schema o un circuito KiCad.",
      {"content": "contenuto del file di ingresso .kicad_sch", "caption": "didascalia dell'anteprima (facoltativa)"},
      agent="app_kicad", effects=("write",))
async def kicad_run(content: str, caption: str = "") -> str:
    return await software_hub_tools.software_run("kicad", content, caption)
