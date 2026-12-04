from agenti.agent.registry import tool
from agenti.software_hub.tools import software_hub_tools


@tool("graphviz_run",
      "Esegue Graphviz su un file di ingresso (formato .dot) in una cartella isolata e mostra l'anteprima se il risultato è un'immagine; installa prima il programma con software_install se manca. Schemi di flusso e diagrammi a grafo: descrivi nodi e archi in un file .dot e ottieni un SVG.",
      {"content": "contenuto del file di ingresso .dot", "caption": "didascalia dell'anteprima (facoltativa)"},
      agent="app_graphviz", effects=("write",))
async def graphviz_run(content: str, caption: str = "") -> str:
    return await software_hub_tools.software_run("graphviz", content, caption)
