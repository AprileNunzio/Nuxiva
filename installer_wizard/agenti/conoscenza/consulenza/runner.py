import json

from agenti.consulenza import service


async def think(prompt: str) -> dict:
    from agenti.brain.llm import generate
    reply = await generate(prompt, as_json=True, max_tokens=3500, kind="deep", component="consulenza")
    if not isinstance(reply, dict):
        raise service.AdviceError("advice_bad_reply")
    return reply


async def run(profile_id: str, brief: str) -> str:
    try:
        return json.dumps(await service.advise(profile_id, str(brief), think), ensure_ascii=False)
    except (service.AdviceError, ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
