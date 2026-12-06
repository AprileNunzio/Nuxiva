import asyncio
import logging
import re
import time

from agenti.agency import autonomy, critic, worker, workspace
from agenti.agency.client import AgencyRejected, AgencyUnavailable, client
from agenti.agency.feature import enabled
from agenti.agency.memory import memory
from agenti.agency.tuning import tuner
from agenti.agency.words import word
from agenti.brain.llm import BrainUnavailable
from agenti.brain.priority import BACKGROUND, scheduler

log = logging.getLogger("nuxiva.agency.runner")
TICK_SECONDS = 4.0
IDLE_SECONDS = 20.0
TUNE_SECONDS = 60.0
HOST_DESTRUCTIVE_RE = re.compile(
    r"\b(?:rm\s+-rf\s+/|mkfs\b|fdisk\b|dd\s+if=|chmod\s+777\b|format\s+[a-z]:|sudo\s+rm\b)",
    re.I,
)


def _is_host_destructive(task: dict, proof: str = "") -> bool:
    hay = f"{task.get('title', '')} {proof[:4000]}"
    return bool(HOST_DESTRUCTIVE_RE.search(hay))


class Runner:
    def __init__(self) -> None:
        self.inflight: dict[tuple[str, str], asyncio.Task] = {}
        self.reconciled = False
        self.tuned_at = float("-inf")

    async def reconcile(self) -> None:
        projects = await client.call("project_list")
        for summary in projects:
            project_id = summary["project"]["id"]
            prog = summary["progress"]
            status = summary["project"].get("status", "")
            if prog.get("running", 0) == 0 and (status != "running" or prog.get("review", 0) == 0):
                continue
            data = await client.call("project_get", id=project_id)
            for task in data["tasks"]:
                key = (project_id, task["id"])
                if task["status"] == "running" and (status in ("paused", "cancelled") or key not in self.inflight):
                    job = self.inflight.pop(key, None)
                    if job is not None and not job.done():
                        job.cancel()
                    await client.call("task_update", project=project_id, task=task["id"], action="interrupt")
                elif status == "running" and task["status"] == "review" and not _is_host_destructive(task):
                    await self._safe(project_id, task["id"], "approve")
        self.reconciled = True

    async def release_project(self, project_id: str) -> int:
        released = 0
        for key in [k for k in self.inflight if k[0] == project_id]:
            job = self.inflight.pop(key, None)
            if job is not None and not job.done():
                job.cancel()
        try:
            data = await client.call("project_get", id=project_id)
        except (AgencyUnavailable, AgencyRejected):
            return released
        for task in data.get("tasks") or []:
            if task.get("status") == "running":
                await self._safe(project_id, task["id"], "interrupt")
                released += 1
        return released

    async def tune(self) -> None:
        now = time.monotonic()
        if now - self.tuned_at < TUNE_SECONDS:
            return
        self.tuned_at = now
        await self.reconcile()
        try:
            await tuner.sync()
        except AgencyRejected as exc:
            log.warning("Agency settings refused: %s", exc.code)

    async def tick(self) -> int:
        if not self.reconciled:
            await self.reconcile()
        await self.tune()
        # Projects pause while the person is talking and resume once the brain is quiet.
        if not scheduler.free(BACKGROUND):
            return 0
        started = (await client.call("dispatch"))["started"]
        for item in started:
            key = (item["project"], item["task"])
            job = asyncio.create_task(self.work(*key))
            self.inflight[key] = job
            job.add_done_callback(lambda done, k=key: self.finished(k, done))
        return len(started)

    def finished(self, key: tuple[str, str], job: asyncio.Task) -> None:
        self.inflight.pop(key, None)
        if not job.cancelled() and job.exception() is not None:
            log.error("Agency task %s/%s crashed", *key, exc_info=job.exception())

    async def work(self, project_id: str, task_id: str) -> None:
        try:
            with scheduler.background(BACKGROUND):
                await self._work(project_id, task_id)
        except BrainUnavailable:
            await self._safe(project_id, task_id, "interrupt")
        except (workspace.WorkspaceError, OSError, KeyError, TypeError, ValueError) as exc:
            log.error("Agency task %s/%s failed: %s", project_id, task_id, type(exc).__name__, exc_info=exc)
            # Rework keeps the attempt budget: the task is retried with the error as
            # feedback and fails for good only once its attempts are exhausted.
            await self._safe(project_id, task_id, "rework", feedback=f"{type(exc).__name__}: {exc}"[:400])
        except (AgencyUnavailable, AgencyRejected) as exc:
            log.warning("Agency task %s/%s not updated: %s", project_id, task_id, type(exc).__name__)

    async def _safe(self, project_id: str, task_id: str, action: str, **fields) -> None:
        try:
            await client.call("task_update", project=project_id, task=task_id, action=action, **fields)
        except (AgencyUnavailable, AgencyRejected) as exc:
            log.warning("Agency task %s/%s %s refused: %s", project_id, task_id, action, type(exc).__name__)

    async def _work(self, project_id: str, task_id: str) -> None:
        context = memory.load(project_id)
        data = await client.call("project_get", id=project_id)
        raw = next(t for t in data["tasks"] if t["id"] == task_id)
        task = worker.task_view(raw)
        started = time.monotonic()
        _, proof, tokens, proofs = await worker.execute(context, project_id, task)
        seconds = max(1, int(time.monotonic() - started))
        await client.call("task_update", project=project_id, task=task_id, action="submit", tokens=tokens,
                          seconds=seconds, checkpoint=proof, proofs=proofs)
        verdict = await critic.review(task, proof, context["language_name"])
        decision = autonomy.evaluate(task, proof, proofs, verdict.approved)
        if _is_host_destructive(task, proof):
            log.warning("Agency task %s/%s held for destructive host action", project_id, task_id)
            return
        if verdict.approved or decision.approved:
            await client.call("task_update", project=project_id, task=task_id, action="approve",
                              tokens=verdict.tokens, proofs=proofs)
            return
        feedback = verdict.feedback or word(context["lang"], "files", "review_unclear")
        await client.call("task_update", project=project_id, task=task_id, action="rework",
                          feedback=feedback, tokens=verdict.tokens)


runner = Runner()


async def run() -> None:
    while True:
        pause = TICK_SECONDS
        if enabled():
            try:
                await runner.tick()
            except AgencyUnavailable:
                pause = IDLE_SECONDS
            except AgencyRejected as exc:
                log.warning("Agency dispatch refused: %s", exc.code)
        await asyncio.sleep(pause)
