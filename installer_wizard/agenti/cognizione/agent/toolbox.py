from agenti.agent import lexicon

SEARCH = "trova_strumenti"
CORE = ("web_research", "agent_info", "agent_ask")
PREFETCH = 4
SPECIALIST_TOOLS = 6
SEARCH_RESULTS = 5
MAX_SEARCHES = 3
MAX_LOADED = 14
SELECT = "select:"


def _owner(name: str) -> str:
    from agenti.team import roster
    return roster.owner(name)


def _unique(names) -> list[str]:
    return list(dict.fromkeys(names))


class Toolbox:
    def __init__(self, request: str, rows: list[dict], specialist: str = "") -> None:
        self.rows = {r["name"]: r for r in rows}
        self.owners = {name: _owner(name) for name in self.rows}
        self.entries = [(n, f"{r.get('description', '')} {self.owners[n]} {' '.join(r.get('args') or {})}")
                        for n, r in self.rows.items()]
        own = [n for n, o in self.owners.items() if specialist and o == specialist][:SPECIALIST_TOOLS]
        core = [n for n in CORE if n in self.rows]
        self.base = _unique(core + own + lexicon.rank(request, self.entries, PREFETCH))[:MAX_LOADED]

    def loaded(self, steps: list[dict]) -> list[str]:
        extra = [n for s in steps for n in s.get("loaded", ()) if n in self.rows]
        return _unique(self.base + extra)[:MAX_LOADED]

    def index(self) -> str:
        groups: dict[str, list[str]] = {}
        for name, owner in self.owners.items():
            groups.setdefault(owner, []).append(name)
        return "\n".join(f"- {owner}: {', '.join(sorted(names))}" for owner, names in sorted(groups.items()))

    def schemas(self, names: list[str]) -> str:
        rows = [self.rows[n] for n in names if n in self.rows]
        return "\n".join(f"- {r['name']}({', '.join(f'{k}: {v}' for k, v in (r.get('args') or {}).items())}): "
                         f"{r.get('description', '')}" for r in rows)

    def _step(self, query: str, result: str, loaded: list[str] | None = None) -> dict:
        return {"tool": SEARCH, "args": {"query": query}, "result": result, "loaded": loaded or []}

    def _budget(self, query: str, steps: list[dict]) -> str:
        searches = [s for s in steps if s["tool"] == SEARCH]
        if len(searches) >= MAX_SEARCHES:
            return f"ERRORE: limite di {MAX_SEARCHES} ricerche di strumenti raggiunto: usa quelli caricati o spiega cosa manca"
        if any(str(s["args"].get("query", "")).strip().lower() == query.lower() for s in searches):
            return "ERRORE: ricerca già fatta con le stesse parole: usa i risultati o riformula"
        if len(self.loaded(steps)) >= MAX_LOADED:
            return f"ERRORE: hai già {MAX_LOADED} strumenti caricati, il massimo: usa quelli"
        return ""

    def _matches(self, query: str) -> tuple[list[str], list[str]]:
        if query.lower().startswith(SELECT):
            wanted = [w.strip() for w in query[len(SELECT):].split(",") if w.strip()][:SEARCH_RESULTS]
            return [w for w in wanted if w in self.rows], [w for w in wanted if w not in self.rows]
        return lexicon.rank(query, self.entries, SEARCH_RESULTS), []

    def search(self, query: str, steps: list[dict]) -> dict:
        query = " ".join(str(query).split())[:lexicon.MAX_QUERY]
        if not query:
            return self._step(query, "ERRORE: serve una query, per esempio \"meteo domani\" oppure \"select:nome1,nome2\"")
        problem = self._budget(query, steps)
        if problem:
            return self._step(query, problem)
        found, missing = self._matches(query)
        room = MAX_LOADED - len(self.loaded(steps))
        fresh = [n for n in found if n not in self.loaded(steps)][:room]
        note = f"; inesistenti o non consentiti: {', '.join(missing)}" if missing else ""
        if not found:
            return self._step(query, f"NESSUNO strumento per «{query}»{note}: riformula con altre parole, usa "
                                     "web_research oppure spiega all'utente cosa manca")
        ready = ", ".join(n for n in found if n not in fresh)
        already = f"; già caricati: {ready}" if ready else ""
        return self._step(query, f"Caricati: {', '.join(fresh) or 'nessuno nuovo'}{already}{note}. Gli schemi sono ora "
                                 "nella sezione Strumenti caricati: chiamali al prossimo giro.", fresh)

    def owned_by(self, name: str) -> list[str]:
        return [n for n, owner in self.owners.items() if name in (owner, self.rows[n].get("agent"))]

    def open_agent(self, name: str, steps: list[dict]) -> dict | None:
        owned = self.owned_by(name)
        if not owned:
            return None
        step = self.search(f"{SELECT}{','.join(owned[:SEARCH_RESULTS])}", steps)
        if not step["loaded"]:
            return None
        text = (f"SCHEMA CARICATO: «{name}» è un agente, non uno strumento; ho caricato i suoi strumenti "
                f"({', '.join(step['loaded'])}): scegli quello adatto, controlla gli argomenti e richiamalo")
        return {"tool": name, "args": {}, "result": text, "loaded": step["loaded"]}

    def unloaded(self, name: str, steps: list[dict]) -> dict:
        step = self.search(f"{SELECT}{name}", steps)
        if step["loaded"]:
            text = (f"SCHEMA CARICATO: «{name}» non è stato eseguito perché il suo schema non era caricato; ora lo è: "
                    "controlla gli argomenti e richiamalo")
        else:
            text = f"NON CARICATO: «{name}» non è stato eseguito; {step['result']}"
        return {"tool": name, "args": {}, "result": text, "loaded": step["loaded"]}
