import json
import re
import secrets
import time
from pathlib import Path

from config import STATE_DIR
from sealed import write_private

from agenti.serverops import executor, scriptforge, verify
from agenti.serverops.executor import audit_text
from agenti.serverops.keystore import audit

ROOT = Path(STATE_DIR) / "serverops" / "runbooks"
MAX_STEPS = 30
MAX_RUNS = 100
OUT_LIMIT = 2000
STEP_ID = re.compile(r"^[a-z0-9][a-z0-9_-]{0,31}$")
RUN_ID = re.compile(r"^[A-Za-z0-9_-]{16,40}$")
KINDS = ("exec", "verify", "deliver")
FINAL = ("completed", "failed")


def _clip(text: str) -> str:
    return text[-OUT_LIMIT:]


def _validate(steps: list) -> list[dict]:
    if not isinstance(steps, list) or not 1 <= len(steps) <= MAX_STEPS:
        raise ValueError("remote.runbook.invalid")
    seen: set[str] = set()
    clean = []
    for raw in steps:
        if not isinstance(raw, dict):
            raise ValueError("remote.runbook.invalid")
        step_id = str(raw.get("id", ""))
        kind = str(raw.get("kind", "exec"))
        if not STEP_ID.fullmatch(step_id) or step_id in seen or kind not in KINDS:
            raise ValueError("remote.runbook.invalid")
        seen.add(step_id)
        expect = raw.get("expect") or {}
        if not isinstance(expect, dict) or any(k not in ("exit", "contains", "not_contains") for k in expect):
            raise ValueError("remote.runbook.invalid")
        if kind == "verify":
            clean.append({"id": step_id, "kind": kind, "url": str(raw.get("url", "")), "strict_tls": bool(raw.get("strict_tls", True))})
            continue
        required = ("credential", "host", "user", "project", "script_kind", "filename") if kind == "deliver" else ("credential", "host", "user", "command")
        for key in required:
            if not str(raw.get(key, "")).strip():
                raise ValueError("remote.runbook.invalid")
        if kind == "deliver":
            clean.append({
                "id": step_id, "kind": kind, "credential": str(raw["credential"]), "host": str(raw["host"]), "user": str(raw["user"]), "project": str(raw["project"]),
                "script_kind": str(raw["script_kind"]), "filename": str(raw["filename"]), "remote_dir": str(raw.get("remote_dir", "/tmp")), "port": int(raw.get("port", 22)),
                "channel": str(raw.get("channel", "ssh")), "command": f"deliver {raw['filename']}",
                "expect": {"exit": int(expect.get("exit", 0)), **{k: str(expect[k]) for k in ("contains", "not_contains") if k in expect}},
            })
            continue
        for key in ("command", "body"):
            text = str(raw.get(key, ""))
            if audit_text(text) != text:
                raise ValueError("remote.runbook.secret")
        clean.append({
            "id": step_id, "kind": kind, "credential": str(raw["credential"]), "host": str(raw["host"]), "user": str(raw["user"]), "command": str(raw["command"]),
            "port": int(raw.get("port", 22)), "channel": str(raw.get("channel", "ssh")), "body": str(raw.get("body", "")), "min_effect": str(raw.get("min_effect", "read")),
            "timeout": int(raw.get("timeout", executor.DEFAULT_TIMEOUT)), "expect": {"exit": int(expect.get("exit", 0)), **{k: str(expect[k]) for k in ("contains", "not_contains") if k in expect}},
        })
    return clean


def _path(run_id: str) -> Path:
    if not RUN_ID.fullmatch(run_id or ""):
        raise ValueError("remote.runbook.unknown")
    return ROOT / f"{run_id}.json"


def _save(run: dict) -> None:
    run["updated"] = int(time.time())
    ROOT.mkdir(parents=True, exist_ok=True)
    write_private(_path(run["id"]), json.dumps(run, ensure_ascii=False).encode("utf-8"))


def _load(run_id: str) -> dict:
    try:
        return json.loads(_path(run_id).read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ValueError("remote.runbook.unknown") from exc


def _meets(expect: dict, outcome: dict) -> bool:
    if outcome.get("status") not in ("ok", "failed"):
        return False
    text = str(outcome.get("stdout", ""))
    return (outcome.get("exit_code") == expect.get("exit", 0)
            and expect.get("contains", "") in text
            and (not expect.get("not_contains") or expect["not_contains"] not in text))


def _verify_host(url: str) -> str:
    try:
        return verify._target(url)[1]
    except verify.VerifyError:
        return "invalid"


def _record(run: dict, step: dict, passed: bool, outcome: dict) -> None:
    detail = {"status": outcome.get("status"), "exit_code": outcome.get("exit_code"), "stdout": _clip(str(outcome.get("stdout", ""))), "code": outcome.get("code", "")}
    if step["kind"] == "verify":
        detail = {"status": "verified" if outcome.get("verified") else "not_verified", "summary": outcome.get("summary", {}), "checks": [c for c in outcome.get("checks", []) if c.get("status") in ("fail", "not_run")]}
    run["results"].append({"step": step["id"], "passed": passed, **detail})
    host = step.get("host") or _verify_host(step.get("url", ""))
    audit.record(host, step.get("user", "nuxiva"), step.get("channel", "https"), "read", "ok" if passed else "failed", f"runbook {run['name']} step {step['id']}")


def _exec_args(step: dict) -> dict:
    return {"credential": step["credential"], "host": step["host"], "user": step["user"], "command": step["command"], "port": step["port"], "timeout": step["timeout"], "channel": step["channel"], "min_effect": step["min_effect"], "body": step["body"]}


async def _launch(step: dict, dry_run: bool = False) -> dict:
    if step["kind"] == "deliver":
        return await scriptforge.deliver(step["project"], step["script_kind"], step["filename"], step["credential"], step["host"], step["user"], step["remote_dir"], step["port"], step["channel"], dry_run)
    return await executor.execute(**_exec_args(step), dry_run=dry_run)


async def _run_step(run: dict, step: dict) -> bool:
    if step["kind"] == "verify":
        try:
            outcome = await verify.verify_site(step["url"], step["strict_tls"])
        except verify.VerifyError as exc:
            outcome = {"verified": False, "summary": {}, "checks": [{"id": "target", "status": "fail", "reason": str(exc)}]}
        passed = bool(outcome.get("verified"))
        _record(run, step, passed, outcome)
        return passed
    try:
        outcome = await _launch(step)
    except (ValueError, scriptforge.DevError) as exc:
        outcome = {"status": "error", "code": str(exc)}
    if outcome.get("status") == "need_confirm":
        run["status"] = "awaiting_confirmation"
        run["token"] = outcome["token"]
        run["plan"] = outcome["plan"]
        return False
    passed = _meets(step["expect"], outcome)
    _record(run, step, passed, outcome)
    return passed


async def _advance(run: dict) -> dict:
    run["status"], run["token"], run["plan"] = "running", "", {}
    while run["cursor"] < len(run["steps"]):
        step = run["steps"][run["cursor"]]
        passed = await _run_step(run, step)
        if run["status"] == "awaiting_confirmation":
            _save(run)
            return run
        if not passed:
            run["status"] = "failed"
            run["failed_step"] = step["id"]
            _save(run)
            return run
        run["cursor"] += 1
        _save(run)
    run["status"] = "completed"
    _save(run)
    return run


def public(run: dict) -> dict:
    view = {k: run[k] for k in ("id", "name", "status", "cursor", "results", "plan", "updated") if k in run}
    view["total"] = len(run["steps"])
    view["failed_step"] = run.get("failed_step", "")
    view["verified"] = run["status"] == "completed" and all(r["passed"] for r in run["results"])
    return view


def _prune() -> None:
    files = sorted(ROOT.glob("*.json"), key=lambda p: p.stat().st_mtime) if ROOT.exists() else []
    for old in files[: max(0, len(files) - MAX_RUNS + 1)]:
        old.unlink(missing_ok=True)


async def start(name: str, steps: list, dry_run: bool = False) -> dict:
    clean = _validate(steps)
    label = re.sub(r"[^\w .-]", " ", str(name))[:60].strip() or "runbook"
    if dry_run:
        plans = []
        for step in clean:
            if step["kind"] == "verify":
                plans.append({"step": step["id"], "kind": "verify", "url": step["url"]})
                continue
            plan = await _launch(step, True)
            if plan.get("status") != "dry_run":
                plans.append({"step": step["id"], "kind": step["kind"], "blocked": plan.get("code", plan.get("status", ""))})
                continue
            plans.append({"step": step["id"], "kind": step["kind"], "plan": plan["plan"]})
        needs = [p["step"] for p in plans if "plan" in p and p["plan"]["decision"] == "need_confirm"]
        blocked = [p["step"] for p in plans if "blocked" in p]
        return {"status": "dry_run", "name": label, "steps": plans, "confirmations": needs, "blocked": blocked}
    _prune()
    run = {"id": secrets.token_urlsafe(18), "name": label, "steps": clean, "cursor": 0, "results": [], "status": "running", "token": "", "plan": {}}
    return public(await _advance(run))


async def resume(run_id: str) -> dict:
    run = _load(run_id)
    if run["status"] != "awaiting_confirmation" or not run.get("token"):
        raise ValueError("remote.runbook.state")
    step = run["steps"][run["cursor"]]
    try:
        outcome = await executor.confirm(run["token"])
    except ValueError:
        await _advance(run)
        return public(run)
    passed = _meets(step["expect"], outcome)
    _record(run, step, passed, outcome)
    if not passed:
        run.update(status="failed", failed_step=step["id"], token="", plan={})
        _save(run)
        return public(run)
    run["cursor"] += 1
    return public(await _advance(run))


async def retry(run_id: str) -> dict:
    run = _load(run_id)
    if run["status"] != "failed":
        raise ValueError("remote.runbook.state")
    run["failed_step"] = ""
    return public(await _advance(run))


def get(run_id: str) -> dict:
    return public(_load(run_id))


def runs() -> list[dict]:
    out = []
    for path in sorted(ROOT.glob("*.json"), key=lambda p: p.stat().st_mtime, reverse=True) if ROOT.exists() else []:
        try:
            run = json.loads(path.read_text(encoding="utf-8"))
            out.append({"id": run["id"], "name": run["name"], "status": run["status"], "cursor": run["cursor"], "total": len(run["steps"])})
        except (OSError, ValueError, KeyError):
            continue
    return out
