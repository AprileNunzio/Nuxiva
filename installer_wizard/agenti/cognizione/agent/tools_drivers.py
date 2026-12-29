import platform

from backend import driver_plan, gpu_pci

from agenti.actions.common import llm, sh
from agenti.agent.registry import tool
from state import store

def _changes(args: dict) -> bool:
    return args.get("action") == "install"


async def _sources() -> str:
    _, text = await sh("sh", "-c", "cat /etc/apt/sources.list /etc/apt/sources.list.d/* 2>/dev/null")
    return text


async def _ask(gpu: dict, options: list[str]) -> str:
    answer = await llm(f'Per la scheda {gpu.get("name")} su Debian, quale pacchetto driver è il più adatto tra {options}? '
                       'Rispondi SOLO con JSON {"package": "nome"}', as_json=True, max_tokens=40)
    return str(answer.get("package", "")).strip()


async def _plan() -> dict:
    gpu = gpu_pci.discrete_without_driver()
    if gpu is None:
        return {"status": "ready", "gpu": "", "packages": [], "steps": [], "needs_reboot": False,
                "notes": ["Nessuna scheda che richieda un driver aggiuntivo"]}
    return await driver_plan.make_plan(gpu, sh, await _sources(), platform.release(), _ask)


@tool("gpu_drivers", "controlla la scheda video e propone o installa il driver giusto; l'installazione chiede sempre conferma e non riavvia da sola",
      {"action": "plan oppure install"}, confirm=_changes, full_only=True)
async def manage(action: str = "plan") -> str:
    if action not in ("plan", "install"):
        raise ValueError("azione non valida: plan o install")
    plan = await _plan()
    notes = "; ".join(plan["notes"])
    if action == "plan" or plan["status"] != "installable":
        return f"{plan['status']}: {plan['gpu'] or 'nessuna GPU'}. {notes}"
    if not driver_plan.validate(plan):
        raise PermissionError("pacchetto non ammesso: non installo")
    for step in plan["steps"]:
        code, out = await sh("env", "DEBIAN_FRONTEND=noninteractive", *step, timeout=1800)
        if code != 0:
            store.event("ERROR", f"Installazione driver interrotta: {' '.join(step)}", "drivers")
            return f"Installazione interrotta a «{' '.join(step)}»: {out.splitlines()[-1][:160] if out else 'errore sconosciuto'}"
    store.event("INFO", f"Driver installato: {', '.join(plan['packages'])}", "drivers")
    return f"Installato {', '.join(plan['packages'])}. Serve un riavvio per attivarlo: non l'ho fatto io."
