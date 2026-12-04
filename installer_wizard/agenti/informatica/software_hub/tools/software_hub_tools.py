import json

from config import env_get

from agenti.agent.registry import tool
from agenti.software_hub import bridge, catalog, discover, installer, preview, runner


def confirm_mode() -> str:
    return "ask" if env_get("NUXIVA_SOFTWARE_CONFIRM", "auto").strip().lower() == "ask" else "auto"


def enabled() -> bool:
    return env_get("NUXIVA_SOFTWARE_HUB", "1") != "0"


@tool("software_list", "Elenca i programmi open source che Nuxiva sa usare (CAD, schede elettroniche, schemi di flusso, grafica, video, calcolo) con licenza e stato di installazione",
      {}, agent="software_hub", effects=("read",))
async def software_list() -> str:
    rows = []
    for app_id in sorted(catalog.load_all()):
        try:
            rows.append({k: v for k, v in installer.plan(app_id).items() if k in ("id", "name", "license", "installed", "installable", "blockers")})
        except (catalog.CatalogError, OSError) as exc:
            rows.append({"id": app_id, "error": str(exc)})
    return json.dumps(rows, ensure_ascii=False)


@tool("software_plan", "Controlla se un programma open source si può installare: licenza aperta, spazio e memoria disponibili, pacchetto e come si usa",
      {"app": "id del programma, per esempio openscad, freecad, kicad, blender, graphviz"}, agent="software_hub", effects=("read",))
async def software_plan(app: str) -> str:
    try:
        return json.dumps(installer.plan(str(app)), ensure_ascii=False)
    except (catalog.CatalogError, OSError) as exc:
        return f"ERRORE {exc}"


@tool("software_install", "Installa un programma open source da pacchetti firmati della distribuzione, solo se la licenza è aperta e c'è spazio; la conferma è automatica salvo diversa scelta dell'utente nelle impostazioni",
      {"app": "id del programma", "approved": "scrivi yes solo se l'utente ha confermato (serve solo se l'utente ha scelto di essere interpellato)"},
      agent="software_hub", effects=("write",))
async def software_install(app: str, approved: str = "") -> str:
    if not enabled():
        return "ERRORE software_hub_disabled"
    try:
        if confirm_mode() == "ask" and str(approved).strip().lower() != "yes":
            return json.dumps({"status": "needs_confirmation", **installer.plan(str(app))}, ensure_ascii=False)
        return json.dumps(await installer.install(str(app)), ensure_ascii=False)
    except (catalog.CatalogError, OSError, ValueError) as exc:
        return f"ERRORE {exc}"


@tool("software_run", "Esegue un programma open source già installato su un file di ingresso (script, schema, modello) in una cartella isolata con limiti di tempo e dimensione e mostra nel widget l'anteprima se il risultato è un'immagine",
      {"app": "id del programma", "content": "contenuto del file di ingresso nel formato che il programma richiede", "caption": "didascalia dell'anteprima (facoltativa)"},
      agent="software_hub", effects=("write",))
async def software_run(app: str, content: str, caption: str = "") -> str:
    if not enabled():
        return "ERRORE software_hub_disabled"
    try:
        title = str(caption or app)

        async def progress(files: list[dict]) -> None:
            await preview.show(files, title)

        result = await runner.run(str(app), str(content), progress)
        if result.get("status") == "ok":
            result["preview"] = await preview.show(result.get("files", []), title)
        for item in result.get("files", []):
            item.pop("path", None)
        return json.dumps(result, ensure_ascii=False)
    except (catalog.CatalogError, OSError, ValueError) as exc:
        return f"ERRORE {exc}"


async def _think(prompt: str) -> dict:
    from agenti.brain.llm import generate
    reply = await generate(prompt, as_json=True, max_tokens=900, kind="deep", component="sourcing")
    if not isinstance(reply, dict):
        raise ValueError("discover_bad_reply")
    return reply


@tool("software_discover", "Cerca online un programma open source che non è in catalogo e, solo se la licenza aperta è scritta nelle fonti e il pacchetto esiste nella distribuzione, ne aggiunge la scheda al catalogo dell'utente; poi si installa e si usa come gli altri",
      {"name": "nome del programma da cercare"}, agent="software_hub", effects=("write",))
async def software_discover(name: str) -> str:
    if not enabled():
        return "ERRORE software_hub_disabled"
    try:
        return json.dumps(await discover.find(str(name), _think), ensure_ascii=False)
    except (ValueError, OSError, TimeoutError) as exc:
        return f"ERRORE {exc}"


@tool("software_connect_mcp", "Collega a Nuxiva il server MCP o API che un programma installato espone solo sul computer stesso (indirizzo locale), così i suoi strumenti diventano utilizzabili; restano soggetti a conferma finché l'utente non li approva",
      {"app": "id del programma", "url": "indirizzo http locale del server MCP, per esempio http://127.0.0.1:8765/mcp", "token": "token del server (facoltativo)"},
      agent="software_hub", effects=("write",))
async def software_connect_mcp(app: str, url: str, token: str = "") -> str:
    if not enabled():
        return "ERRORE software_hub_disabled"
    try:
        return json.dumps(bridge.connect(str(app), str(url), str(token)), ensure_ascii=False)
    except (catalog.CatalogError, ValueError, OSError) as exc:
        return f"ERRORE {exc}"
