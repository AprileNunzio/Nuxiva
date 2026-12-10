import json

from config import env_get

from agenti.agent.registry import tool
from agenti.software_hub import bridge, catalog, discover, installer, manager, preview, runner


def confirm_mode() -> str:
    return "ask" if env_get("NUXIVA_SOFTWARE_CONFIRM", "auto").strip().lower() == "ask" else "auto"


def enabled() -> bool:
    return env_get("NUXIVA_SOFTWARE_HUB", "1") != "0"


@tool("software_list", "Cerca nel catalogo dei programmi open source (centinaia: CAD, grafica, video, audio, ufficio, sviluppo, scienza, matematica, didattica, sistema, rete, sicurezza e altro). Senza filtri mostra le categorie; con query o categoria elenca i programmi con licenza, peso e stato (available o installed). Non sono installati di default",
      {"query": "parole da cercare nel nome o nella descrizione (facoltativo)", "category": "id categoria, per esempio cad_3d, grafica, video, scienza (facoltativo)", "state": "installed oppure available (facoltativo)"},
      agent="software_hub", effects=("read",))
async def software_list(query: str = "", category: str = "", state: str = "") -> str:
    try:
        data = manager.listing(str(query), str(category), str(state), limit=40)
        if not (query or category or state):
            return json.dumps({"total_apps": sum(c["count"] for c in data["categories"].values()), "installed": data["installed_count"],
                               "categories": {k: {"name": v["names"].get("it", k), "count": v["count"]} for k, v in data["categories"].items()},
                               "next": "richiama software_list con category o query per vedere i programmi"}, ensure_ascii=False)
        return json.dumps({"total": data["total"], "apps": [{k: a[k] for k in ("id", "name", "category", "summary", "license", "disk_mb", "state", "heavy")} for a in data["apps"]]}, ensure_ascii=False)
    except (ValueError, OSError) as exc:
        return f"ERRORE {exc}"


@tool("software_plan", "Controlla se un programma open source si può installare: licenza aperta, disponibilità del pacchetto, spazio e memoria, e mostra la guida d'uso per gli agenti",
      {"app": "id del programma, per esempio openscad, freecad, kicad, blender, graphviz"}, agent="software_hub", effects=("read",))
async def software_plan(app: str) -> str:
    try:
        return json.dumps(manager.describe(str(app)), ensure_ascii=False)
    except (catalog.CatalogError, OSError) as exc:
        return f"ERRORE {exc}"


@tool("software_guide", "Legge la guida d'uso di un programma del catalogo: come si lancia da riga di comando, formati supportati e un esempio, anche se il programma non è ancora installato",
      {"app": "id del programma"}, agent="software_hub", effects=("read",))
async def software_guide(app: str) -> str:
    try:
        row = catalog.get(str(app))
        return json.dumps({"id": row["id"], "name": row["name"], "summary": row.get("summary", ""), "guide": row.get("guide") or row.get("usage", ""), "example": row.get("example", ""),
                           "binary": row["binary"], "scriptable_with_software_run": "drive" in row, "homepage": row.get("homepage", ""), "license": row["license"]}, ensure_ascii=False)
    except (catalog.CatalogError, OSError) as exc:
        return f"ERRORE {exc}"


@tool("software_install", "Installa un programma open source da pacchetti firmati della distribuzione, solo se la licenza è aperta e c'è spazio. I programmi pesanti (oltre 1 GB o 4 GB di RAM) richiedono sempre la conferma esplicita dell'utente; lo stato è condiviso con il Nuxiva Store",
      {"app": "id del programma", "approved": "scrivi yes solo se l'utente ha confermato (obbligatorio per i programmi pesanti, e per tutti se l'utente ha scelto di essere interpellato)"},
      agent="software_hub", effects=("write",))
async def software_install(app: str, approved: str = "") -> str:
    if not enabled():
        return "ERRORE software_hub_disabled"
    try:
        yes = str(approved).strip().lower() == "yes"
        if confirm_mode() == "ask" and not yes:
            return json.dumps({"status": "needs_confirmation", **installer.plan(str(app), check_available=True)}, ensure_ascii=False)
        result = await manager.install(str(app), "agent", yes)
        return json.dumps({k: v for k, v in result.items() if k != "example"}, ensure_ascii=False)
    except (catalog.CatalogError, OSError, ValueError) as exc:
        return f"ERRORE {exc}"


@tool("software_remove", "Disinstalla un programma open source del catalogo che non serve più, liberando spazio; i dati dell'utente non vengono toccati. Lo stato è condiviso con il Nuxiva Store",
      {"app": "id del programma", "approved": "scrivi yes solo se l'utente ha confermato la rimozione"}, agent="software_hub", effects=("write",), confirm=True)
async def software_remove(app: str, approved: str = "") -> str:
    if not enabled():
        return "ERRORE software_hub_disabled"
    if str(approved).strip().lower() != "yes":
        return json.dumps({"status": "needs_confirmation", "app": str(app)}, ensure_ascii=False)
    try:
        result = await manager.remove(str(app), "agent")
        return json.dumps({k: v for k, v in result.items() if k != "example"}, ensure_ascii=False)
    except (catalog.CatalogError, OSError, ValueError) as exc:
        return f"ERRORE {exc}"


@tool("software_history", "Mostra il registro delle installazioni e rimozioni eseguite da agenti e dallo Store, con verifica della catena di integrità",
      {"limit": "quante voci, da 1 a 100"}, agent="software_hub", effects=("read",))
async def software_history(limit: str = "20") -> str:
    try:
        return json.dumps({"intact": manager.verify_history(), "entries": manager.history(int(limit))}, ensure_ascii=False)
    except (ValueError, OSError) as exc:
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
