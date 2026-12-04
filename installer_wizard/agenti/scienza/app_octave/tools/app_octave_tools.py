from agenti.agent.registry import tool
from agenti.software_hub.tools import software_hub_tools


@tool("octave_run",
      "Esegue GNU Octave su un file di ingresso (formato .m) in una cartella isolata e mostra l'anteprima se il risultato è un'immagine; installa prima il programma con software_install se manca. Calcolo numerico e simulazione: esegue script compatibili con MATLAB e scrive i risultati sull'uscita standard o su file.",
      {"content": "contenuto del file di ingresso .m", "caption": "didascalia dell'anteprima (facoltativa)"},
      agent="app_octave", effects=("write",))
async def octave_run(content: str, caption: str = "") -> str:
    return await software_hub_tools.software_run("octave", content, caption)
