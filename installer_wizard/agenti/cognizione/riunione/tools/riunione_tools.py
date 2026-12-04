import json
import secrets

from agenti.agent.registry import tool
from agenti.riunione import minutes, runtime


@tool("meeting_run",
      "convoca una riunione fra esperti presieduta dal CEO su un tema: ognuno espone posizione e ragionamento, può calcolare con i propri strumenti, "
      "obiettare e rispondere; il CEO decide citando le prove. Restituisce verbale, decisione e problemi",
      {"topic": "tema della riunione", "experts": "JSON con id esperto e ruolo, per esempio {\"meccanica\":\"struttura\"}", "rounds": "turni massimi, 1-8"},
      agent="riunione", effects=("read",))
async def meeting_run(topic: str, experts: str, rounds: str = "3") -> str:
    try:
        people = json.loads(experts)
        if not isinstance(people, dict) or not people:
            raise ValueError("meeting_bad_experts")
        report = await runtime.convene(f"mt-{secrets.token_hex(6)}", topic, {str(k): str(v) for k, v in people.items()}, int(rounds))
        return json.dumps(report, ensure_ascii=False)
    except (ValueError, RuntimeError, OSError) as exc:
        return f"ERRORE {exc}"


@tool("meeting_hold",
      "il CEO sceglie da solo gli esperti necessari per il tema e li riunisce: ogni esperto ragiona, calcola con i propri strumenti, obietta e risponde; "
      "il verbale resta consultabile. Usalo per progetti che coinvolgono più discipline",
      {"topic": "tema o progetto da discutere", "rounds": "turni massimi, 1-8"},
      agent="riunione", effects=("read",))
async def meeting_hold(topic: str, rounds: str = "3") -> str:
    try:
        report = await runtime.hold(f"mt-{secrets.token_hex(6)}", topic, int(rounds))
        return json.dumps(report, ensure_ascii=False)
    except (ValueError, RuntimeError, OSError) as exc:
        return f"ERRORE {exc}"


@tool("meeting_minutes", "legge il verbale di una riunione già tenuta, oppure elenca le più recenti se l'id è vuoto",
      {"meeting_id": "id restituito dalla riunione, vuoto per l'elenco"}, agent="riunione", effects=("read",))
async def meeting_minutes(meeting_id: str = "") -> str:
    try:
        return json.dumps(minutes.load(meeting_id) if meeting_id else {"recent": minutes.recent()}, ensure_ascii=False)
    except (ValueError, LookupError, OSError) as exc:
        return f"ERRORE {exc}"


@tool("project_build",
      "il CEO scompone un progetto complesso in sottosistemi, per ognuno sceglie gli esperti e tiene una riunione con calcoli e decisione, "
      "poi un revisore indipendente cerca incompatibilità tra i sottosistemi e il riepilogo elenca decisioni, interfacce, questioni aperte, prove da rivedere e competenze che mancano alla squadra. Può richiedere molto tempo e molti token",
      {"topic": "progetto da realizzare, descritto per intero", "rounds": "turni massimi per riunione, 1-8"},
      agent="riunione", effects=("read",))
async def project_build(topic: str, rounds: str = "3") -> str:
    try:
        report = await runtime.build_project(f"pj-{secrets.token_hex(6)}", topic, int(rounds))
        return json.dumps({"summary": report["summary"], "audit": report["audit"], "agent_proposals": report["proposals"], "layout": report["layout"], "meetings": [p["meeting"] for p in report["parts"]]}, ensure_ascii=False)
    except (ValueError, RuntimeError, OSError) as exc:
        return f"ERRORE {exc}"
