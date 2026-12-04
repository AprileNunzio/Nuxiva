from agenti.agent.registry import tool
from agenti.software_hub.tools import software_hub_tools


@tool("libreoffice_run",
      "Esegue LibreOffice su un file di ingresso (formato .odt) in una cartella isolata e mostra l'anteprima se il risultato è un'immagine; installa prima il programma con software_install se manca. Documenti, fogli e presentazioni: converte i file in PDF e altri formati senza interfaccia.",
      {"content": "contenuto del file di ingresso .odt", "caption": "didascalia dell'anteprima (facoltativa)"},
      agent="app_libreoffice", effects=("write",))
async def libreoffice_run(content: str, caption: str = "") -> str:
    return await software_hub_tools.software_run("libreoffice", content, caption)
