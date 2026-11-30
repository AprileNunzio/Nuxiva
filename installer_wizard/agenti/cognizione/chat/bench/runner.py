import asyncio
import json
import time
from contextlib import ExitStack
from pathlib import Path
from statistics import median
from unittest import mock

QUESTIONS = Path(__file__).with_name("questions.json")
GENERATE_TARGETS = (
    "agenti.brain.llm.generate",
    "agenti.agent.grounding.generate",
    "agenti.team.reasoning.generate",
    "agenti.chat.assistant.generate",
    "agenti.chat.fastlane.lane.generate",
)
CLASSES = ("simple", "tools", "complex", "global")


def load_questions() -> list[dict]:
    return json.loads(QUESTIONS.read_text(encoding="utf-8"))


class Meter:
    def __init__(self, first_token_s: float, total_s: float, overhead_s: float) -> None:
        self.first_token_s = first_token_s
        self.total_s = total_s
        self.overhead_s = overhead_s
        self.pre_model_calls = 0
        self.model_calls = 0

    async def generate(self, *args, **kwargs):
        from agenti.brain.llm import BrainUnavailable
        on_token = kwargs.get("on_token")
        if on_token is None:
            self.pre_model_calls += 1
            await asyncio.sleep(self.overhead_s)
            raise BrainUnavailable("bench")
        self.model_calls += 1
        await asyncio.sleep(self.first_token_s)
        on_token("risposta")
        await asyncio.sleep(max(0.0, self.total_s - self.first_token_s))
        return "risposta di prova"

    async def core(self, _query: str) -> dict:
        from agenti.chat import streaming
        self.model_calls += 1
        await asyncio.sleep(self.first_token_s)
        streaming.token("risposta")
        await asyncio.sleep(max(0.0, self.total_s - self.first_token_s))
        return {"speech_output": "risposta di prova", "agent_id": "bench"}


async def measure(question: dict, meter: Meter) -> dict:
    from agenti.chat import assistant, streaming
    meter.pre_model_calls = 0
    meter.model_calls = 0
    queue: asyncio.Queue = asyncio.Queue()
    marker = streaming.sink.set(queue)
    started = time.perf_counter()
    first = None
    error = ""
    agent = ""
    try:
        task = asyncio.create_task(assistant.handle(question["text"], meter.core, {"lang": question.get("lang", "it")}))
        while not task.done():
            getter = asyncio.create_task(queue.get())
            done, _ = await asyncio.wait({getter, task}, return_when=asyncio.FIRST_COMPLETED)
            if getter in done:
                event = getter.result()
                if first is None and event.get("type") == "token":
                    first = time.perf_counter() - started
            else:
                getter.cancel()
        while first is None and not queue.empty():
            event = queue.get_nowait()
            if event.get("type") == "token":
                first = time.perf_counter() - started
        result = task.result()
        agent = str(result.get("agent") or "")
    except Exception as exc:
        error = type(exc).__name__
    finally:
        streaming.sink.reset(marker)
    total = time.perf_counter() - started
    return {"class": question["class"], "lang": question.get("lang", "it"), "text": question["text"], "first_s": first if first is not None else total,
            "total_s": total, "pre_model_calls": meter.pre_model_calls, "agent": agent, "error": error}


async def run_offline(first_token_s: float = 0.9, total_s: float = 1.3, overhead_s: float = 0.45, rounds: int = 1) -> list[dict]:
    from agenti.chat.fastlane import track
    from agenti.locale import policy
    track.reset()
    policy.reset()
    meter = Meter(first_token_s, total_s, overhead_s)
    rows: list[dict] = []
    with ExitStack() as stack:
        for target in GENERATE_TARGETS:
            stack.enter_context(mock.patch(target, meter.generate))
        warm = await measure({"class": "warmup", "text": "ciao"}, meter)
        del warm
        for _ in range(rounds):
            for question in load_questions():
                rows.append(await measure(question, meter))
    return rows


async def run_live(url: str, token: str = "", rounds: int = 1) -> list[dict]:
    import httpx
    headers = {"Authorization": f"Bearer {token}"} if token else {}
    rows: list[dict] = []
    async with httpx.AsyncClient(timeout=httpx.Timeout(120.0, connect=10.0), headers=headers) as client:
        for _ in range(rounds):
            for question in load_questions():
                started = time.perf_counter()
                first = None
                error = ""
                try:
                    async with client.stream("POST", url.rstrip("/") + "/api/assistant/chat/stream",
                                             json={"text": question["text"], "device": "bench", "lang": question.get("lang", "it")}) as response:
                        response.raise_for_status()
                        async for line in response.aiter_lines():
                            if first is None and line.startswith("data:") and '"token"' in line:
                                first = time.perf_counter() - started
                except httpx.HTTPError as exc:
                    error = type(exc).__name__
                total = time.perf_counter() - started
                rows.append({"class": question["class"], "text": question["text"],
                             "first_s": first if first is not None else total, "total_s": total,
                             "pre_model_calls": 0, "agent": "", "error": error})
    return rows


def summarize(rows: list[dict]) -> dict:
    out = {}
    for name in CLASSES:
        group = [r for r in rows if r["class"] == name and not r["error"]]
        if not group:
            continue
        firsts = sorted(r["first_s"] for r in group)
        totals = sorted(r["total_s"] for r in group)
        out[name] = {
            "n": len(group),
            "errors": sum(1 for r in rows if r["class"] == name and r["error"]),
            "first_median_s": round(median(firsts), 3),
            "first_max_s": round(firsts[-1], 3),
            "total_median_s": round(median(totals), 3),
            "pre_model_calls_median": median(r["pre_model_calls"] for r in group),
            "lane_share": round(sum(1 for r in group if r["agent"] == "fast_lane") / len(group), 2),
        }
    return out


def by_language(rows: list[dict]) -> dict:
    out = {}
    for row in rows:
        if row["class"] not in ("simple", "global") or row["error"]:
            continue
        slot = out.setdefault(row.get("lang", "it"), [])
        slot.append(row)
    return {lang: {"n": len(group), "first_median_s": round(median(r["first_s"] for r in group), 3),
                   "lane_share": round(sum(1 for r in group if r["agent"] == "fast_lane") / len(group), 2)}
            for lang, group in sorted(out.items())}


def render(summary: dict) -> str:
    header = f"{'class':<9}{'n':>3}{'err':>4}{'first_med':>11}{'first_max':>11}{'total_med':>11}{'llm_pre':>9}{'lane':>6}"
    lines = [header]
    for name, s in summary.items():
        lines.append(f"{name:<9}{s['n']:>3}{s['errors']:>4}{s['first_median_s']:>11}{s['first_max_s']:>11}"
                     f"{s['total_median_s']:>11}{s['pre_model_calls_median']:>9}{s['lane_share']:>6}")
    return "\n".join(lines)
