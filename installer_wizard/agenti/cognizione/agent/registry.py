import inspect
import re
import time
from contextvars import ContextVar

TOOLS: dict[str, dict] = {}
REQUEST: ContextVar[str] = ContextVar("agent_request", default="")
USED: ContextVar[list | None] = ContextVar("agent_used_tools", default=None)
PRESENTED: ContextVar[list | None] = ContextVar("agent_presented_ui", default=None)
RECURRING = re.compile(r"\b(automazion\w*|ogni|tutti\s+i|tutte\s+le|quando|appena|se\s+\w+|alle\s+\d|alle\s+ore|"
                       r"domani|stasera|stanotte|più\s+tardi|tra\s+\d+|fra\s+\d+|ricordami|programm\w*|pianific\w*|"
                       r"routine|sempre|ogni\s+volta)\b", re.I)


def present(ui: dict) -> bool:
    slot = PRESENTED.get()
    if slot is None or not isinstance(ui, dict):
        return False
    slot.append(ui)
    return True


def presented() -> dict | None:
    slot = PRESENTED.get()
    return slot[-1] if slot else None


def asked_for_recurring() -> bool:
    request = REQUEST.get()
    return not request or bool(RECURRING.search(request))


def tool(name: str, description: str, args: dict, confirm=False, full_only: bool = False, agent: str = "", verify=None,
         precheck=None, intent: str = "", consent=None, effects: tuple[str, ...] = ()):
    def wrap(fn):
        TOOLS[name] = {"name": name, "description": description, "args": args, "fn": fn, "confirm": confirm,
                       "full_only": full_only, "agent": agent, "verify": verify, "precheck": precheck, "consent": consent,
                       "intent": re.compile(intent, re.I) if intent else None, "effects": tuple(effects)}
        return fn
    return wrap


def _control():
    from agenti.team.control import control
    return control


def enabled(name: str) -> bool:
    return _control().tool_enabled(name)


def refresh() -> None:
    from agenti.agent import tool_scanner
    from agenti.mcpclient import mirror
    tool_scanner.sync()
    mirror.install()


def available(level: str) -> list[dict]:
    refresh()
    return [t for t in TOOLS.values() if (level == "completo" or not t["full_only"]) and enabled(t["name"])]


def describe(level: str) -> str:
    return describe_for_agents(level, None)

def describe_for_agents(level: str, agents: set[str] | None, permitted=None) -> str:
    from agenti.team import roster
    rows = []
    for t in available(level):
        if permitted is not None and not permitted(t["name"]):
            continue
        if agents is not None:
            owner = roster.owner(t["name"])
            if owner not in agents:
                continue
        args = ", ".join(f"{k}: {v}" for k, v in t["args"].items())
        rows.append(f"- {t['name']}({args}): {t['description']}")
    return "\n".join(rows)


def clean_args(name: str, args) -> dict:
    fn = TOOLS[name]["fn"]
    params = inspect.signature(fn).parameters
    args = args if isinstance(args, dict) else {}
    return {k: v for k, v in args.items() if k in params}


def needs_confirm(name: str, args: dict) -> bool:
    hook = TOOLS[name].get("consent")
    consented = bool(hook()) if hook else False
    if consented or _control().tool_forced_confirm(name):
        return True
    from agenti.authz import gate
    if gate.confirm_required(name, args):
        return True
    rule = TOOLS[name]["confirm"]
    if callable(rule):
        try:
            return bool(rule(args))
        except Exception:
            return True
    return bool(rule)


def unrequested(name: str) -> str:
    rule = TOOLS[name].get("intent")
    if rule and not rule.search(REQUEST.get()):
        return f"l'utente non ha chiesto questa azione: «{name}» richiede una richiesta esplicita"
    return ""


def precheck(name: str, args: dict) -> str:
    check = TOOLS[name].get("precheck")
    if not check:
        return ""
    try:
        check(args if isinstance(args, dict) else {})
    except (ValueError, TypeError, PermissionError, KeyError) as exc:
        return str(exc)[:200] or type(exc).__name__
    return ""


class ToolDisabled(PermissionError):
    pass


async def _record(name: str, args: dict, result: str, ok: bool, started: float) -> None:
    from agenti.team.fascicoli.scrivano import scrivano
    await scrivano.record_step(name, str(TOOLS[name].get("agent") or ""), clean_args(name, args), result, ok, started)


async def run(name: str, args: dict) -> str:
    if not enabled(name):
        raise ToolDisabled(f"lo strumento «{name}» è disattivato dalla console")
    started = time.monotonic()
    used = USED.get()
    if used is not None:
        used.append(name)
    try:
        out = TOOLS[name]["fn"](**clean_args(name, args))
        if inspect.isawaitable(out):
            out = await out
    except Exception as exc:
        await _record(name, args, f"ERRORE: {type(exc).__name__}: {exc}", False, started)
        raise
    result = str(out)[:6000]
    await _record(name, args, result, not result.startswith(("ERRORE", "NEGATO")), started)
    return result
