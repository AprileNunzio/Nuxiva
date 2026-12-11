import logging
import time

from state import store

from agenti.automations.bus import emit
from agenti.automations.fixed import FIXED
from agenti.automations.library import InvalidAutomation, library

log = logging.getLogger("nuxiva.automations.steward")
SWEEP_EVERY = 30.0
DELIVERY_TTL = 24 * 3600
FAILURE_LIMIT = 3
MAX_TEMPORARY = 200
JOURNAL = 40
SETTLED = ("completata", "errore", "fermata", "interrotta")


class Steward:
    def __init__(self) -> None:
        self.journal: list[dict] = []
        self.failures: dict[str, int] = {}
        self.nudged: set[str] = set()
        self.last_sweep = 0.0

    def note(self, action: str, name: str) -> None:
        self.journal = ([{"at": time.time(), "action": action, "name": name[:120]}] + self.journal)[:JOURNAL]

    def ensure_fixed(self) -> int:
        added = 0
        for spec in FIXED:
            if spec["id"] in library.items:
                continue
            try:
                library.add({**spec, "kind": "system"}, origin="sistema", aid=spec["id"])
                added += 1
            except InvalidAutomation as exc:
                log.error("Automazione fissa %s non valida: %s", spec["id"], exc)
        return added

    def watch(self, task_id: str, title: str, client: str = "", device: str = "") -> dict | None:
        temporaries = library.of_kind("temporary")
        if len(temporaries) >= MAX_TEMPORARY:
            oldest = min(temporaries, key=lambda a: a.get("created", 0))
            library.remove(oldest["id"])
            self.note("rimossa per far posto", oldest["name"])
        spec = {
            "name": f"Consegna: {title}"[:120],
            "description": "Creata da Nuxiva quando ha promesso di mostrarti un lavoro appena pronto; si cancella da sola dopo la consegna.",
            "tags": ["temporanea", "consegna"],
            "kind": "temporary",
            "once": True,
            "expires": time.time() + DELIVERY_TTL,
            "task": task_id,
            "variables": {"client": client[:80], "device": device[:80]},
            "triggers": [{"type": "event", "name": "task_finished", "filter": f"data.task == '{task_id}'"}],
            "actions": [{"type": "deliver", "task": task_id}],
        }
        try:
            a = library.add(spec, origin="custode")
        except InvalidAutomation as exc:
            log.error("Promessa di consegna non registrata: %s", exc)
            return None
        self.note("promessa registrata", a["name"])
        return a

    def watching(self, task_id: str) -> bool:
        return any(a.get("task") == task_id for a in library.of_kind("temporary"))

    def after_run(self, a: dict, status: str) -> None:
        aid = a.get("id", "")
        if a.get("kind") == "temporary" and a.get("once") and status in SETTLED:
            library.remove(aid)
            self.nudged.discard(a.get("task", ""))
            self.note("consegnata e rimossa" if status == "completata" else f"chiusa ({status})", a.get("name", ""))
            return
        if status == "errore":
            self.failures[aid] = self.failures.get(aid, 0) + 1
            if self.failures[aid] >= FAILURE_LIMIT and aid in library.items and a.get("kind") != "temporary":
                library.patch(aid, enabled=False)
                self.failures.pop(aid, None)
                self.note(f"disattivata dopo {FAILURE_LIMIT} errori", a.get("name", ""))
                store.event("WARN", f"Automazione «{a.get('name', '')}» disattivata dal custode dopo {FAILURE_LIMIT} errori di fila", "automazioni")
        elif status == "completata":
            self.failures.pop(aid, None)

    def sweep(self, active: set[str], now: float | None = None) -> None:
        now = time.time() if now is None else now
        self.last_sweep = now
        self.ensure_fixed()
        from agenti.tasks.registry import ACTIVE, registry
        for a in library.of_kind("temporary"):
            if a["id"] in active:
                continue
            if a.get("expires") and now > a["expires"]:
                library.remove(a["id"])
                self.note("scaduta e rimossa", a["name"])
                continue
            task_id = a.get("task")
            if not task_id or task_id in self.nudged:
                continue
            row = registry.get(task_id)
            if row is None or row["state"] not in ACTIVE:
                self.nudged.add(task_id)
                emit("task_finished", {"task": task_id, "state": row["state"] if row else "error",
                                       "title": row["title"] if row else a["name"], "watched": True})
                self.note("ripresa consegna in sospeso", a["name"])

    def view(self) -> dict:
        counts = {k: len(library.of_kind(k)) for k in ("system", "user", "temporary")}
        return {"name": "Custode delle automazioni", "last_sweep": self.last_sweep, "counts": counts, "journal": self.journal[:20]}


steward = Steward()
