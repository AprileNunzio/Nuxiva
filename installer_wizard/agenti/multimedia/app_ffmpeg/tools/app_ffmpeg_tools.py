from agenti.agent.registry import tool
from agenti.software_hub.tools import software_hub_tools


@tool("ffmpeg_run",
      "Esegue FFmpeg su un file di ingresso (formato .mp4) in una cartella isolata e mostra l'anteprima se il risultato è un'immagine; installa prima il programma con software_install se manca. Video e audio: converte, taglia, monta e analizza file multimediali.",
      {"content": "contenuto del file di ingresso .mp4", "caption": "didascalia dell'anteprima (facoltativa)"},
      agent="app_ffmpeg", effects=("write",))
async def ffmpeg_run(content: str, caption: str = "") -> str:
    return await software_hub_tools.software_run("ffmpeg", content, caption)
