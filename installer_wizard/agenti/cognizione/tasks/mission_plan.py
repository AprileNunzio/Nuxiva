import json

from agenti.brain import llm

PLAN_TOKENS = 1500
JUDGE_TOKENS = 700
MAX_MILESTONES = 8
MAX_CRITERIA = 4
EVIDENCE_STEPS = 12

PLANNER = ("Sei il pianificatore di missioni lunghe. Dividi l'obiettivo in tappe verificabili, in ordine. "
           "Ogni tappa ha un titolo breve e da uno a quattro criteri di accettazione osservabili e controllabili con prove. "
           "Rispondi solo con JSON {\"milestones\":[{\"title\":\"...\",\"criteria\":[\"...\"]}]}.")
JUDGE = ("Sei un giudice severo e imparziale. Valuti solo le prove fornite, mai le promesse. "
         "Se un criterio non è dimostrato da un risultato concreto, è mancante. "
         "Rispondi solo con JSON {\"score\":0-100,\"missing\":[\"criteri non soddisfatti\"],\"note\":\"sintesi di ciò che è stato fatto\"}.")
RULES = ("Regole: lavora solo con gli strumenti disponibili; non inventare risultati; pubblicazioni, email, inviti e spese "
         "passano sempre dalla coda di approvazione; chiudi indicando le prove concrete (file, link, output).")


def _text(value, limit: int) -> str:
    return " ".join(str(value or "").split())[:limit]


def milestones(raw, goal: str) -> list[dict]:
    rows = raw.get("milestones") if isinstance(raw, dict) else None
    out = []
    for row in rows if isinstance(rows, list) else []:
        if not isinstance(row, dict):
            continue
        title = _text(row.get("title"), 200)
        criteria = [c for c in (_text(c, 400) for c in (row.get("criteria") or [])[:MAX_CRITERIA]) if c]
        if title and criteria:
            out.append({"title": title, "criteria": criteria})
    return out[:MAX_MILESTONES] or [{"title": _text(goal, 200), "criteria": [f"Obiettivo raggiunto con prove: {_text(goal, 360)}"]}]


async def plan(goal: str, hint: str = "") -> list[dict]:
    prompt = f"Obiettivo: {goal}\n" + (f"Indicazioni sulle tappe: {hint}\n" if hint else "") + f"Al massimo {MAX_MILESTONES} tappe."
    try:
        raw = await llm.generate(prompt, as_json=True, max_tokens=PLAN_TOKENS, temperature=0.2, system=PLANNER,
                                 component="mission_planner")
    except (RuntimeError, OSError, ValueError, TimeoutError):
        raw = None
    return milestones(raw, goal)


def brief(goal: str, work: dict) -> str:
    lines = [f"Missione: {goal}", f"Tappa {work['milestone'] + 1} di {work['of']}: {work['title']}", "Criteri di accettazione:"]
    lines += [f"- {c}" for c in work["criteria"]]
    if work["achieved"]:
        lines += ["Già completato:"] + [f"- {a}" for a in work["achieved"][-6:]]
    if work["feedback"]:
        lines += [f"Tentativo {work['attempt'] + 1}. Il giudice ha segnalato:"] + [f"- {f}" for f in work["feedback"][-8:]]
    left = work["remaining"]
    lines.append(f"Budget residuo: {left['runs']} esecuzioni, {left['steps']} passi, {left['seconds'] // 60} minuti.")
    lines.append(RULES)
    return "\n".join(lines)


def evidence(steps: list[dict]) -> str:
    rows = []
    for step in steps[-EVIDENCE_STEPS:]:
        result = step.get("result")
        text = result if isinstance(result, str) else json.dumps(result, ensure_ascii=False, default=str)
        rows.append(f"[{step.get('tool', '?')}] {_text(text, 300)}")
    return "\n".join(rows) or "nessuno strumento usato"


def verdict(raw) -> dict:
    data = raw if isinstance(raw, dict) else {}
    try:
        score = max(0, min(100, int(float(data.get("score", 0)))))
    except (TypeError, ValueError):
        score = 0
    missing = [m for m in (_text(m, 400) for m in (data.get("missing") or [])[:16] if isinstance(m, (str, int, float))) if m]
    return {"score": score, "missing": missing, "note": _text(data.get("note"), 1500)}


async def judge(work: dict, output: str, steps: list[dict]) -> dict:
    criteria = "\n".join(f"- {c}" for c in work["criteria"])
    prompt = (f"Tappa: {work['title']}\nCriteri:\n{criteria}\n\nRisposta dell'esecutore:\n{_text(output, 4000)}\n\n"
              f"Prove dagli strumenti:\n{evidence(steps)}")
    try:
        raw = await llm.generate(prompt, as_json=True, max_tokens=JUDGE_TOKENS, temperature=0.0, system=JUDGE,
                                 component="mission_judge")
    except (RuntimeError, OSError, ValueError, TimeoutError):
        return {"score": 0, "missing": [], "note": "giudice non disponibile"}
    return verdict(raw)


def tokens(*texts: str) -> int:
    return max(1, sum(len(t) for t in texts) // 4)
