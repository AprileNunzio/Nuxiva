import json
import secrets

from agenti.agent.registry import tool
from agenti.riunione import runtime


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
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
