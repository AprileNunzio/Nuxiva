from __future__ import annotations

import ast
import importlib.util
import json
import logging
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor, TimeoutError as FuturesTimeout
from pathlib import Path
from typing import Any, Callable

from anatomy_scanner import AnatomyScanner, scanner as default_scanner
from nxpkg import validate_permissions
from provider_config import provider_secrets
from agenti.store.egress import resolve_allowed

log = logging.getLogger("nuxiva.anatomy_dispatcher")

BANNED_IMPORTS_ALWAYS = {"subprocess", "ctypes", "shutil", "pty", "fcntl", "multiprocessing"}
BANNED_IMPORTS_NO_NET = {"socket", "urllib", "http", "ftplib", "smtplib", "ssl", "requests", "httpx"}
BANNED_CALLS = {"eval", "exec", "compile", "__import__", "open"}

_EXECUTOR = ThreadPoolExecutor(max_workers=4, thread_name_prefix="nx-algo")
_RUNNER = Path(__file__).resolve().with_name("algo_runner.py")
_MAX_ISOLATED_OUTPUT = 1024 * 1024
_ISOLATED_SLOTS = threading.BoundedSemaphore(4)
BREAKER_THRESHOLD = 3
BREAKER_COOLDOWN_S = 30.0


_HOST_CACHE: dict[str, tuple[float, tuple[str, ...], dict[str, list[str]]]] = {}
HOST_CACHE_TTL_S = 60.0


def _allowed_hosts(owner: str, declared: list[str]) -> dict[str, list[str]]:
    key = tuple(declared)
    cached = _HOST_CACHE.get(owner)
    if cached and cached[1] == key and time.monotonic() - cached[0] < HOST_CACHE_TTL_S:
        return cached[2]
    resolved = resolve_allowed(owner, declared)
    _HOST_CACHE[owner] = (time.monotonic(), key, resolved)
    return resolved


def invalidate_hosts(owner: str) -> None:
    _HOST_CACHE.pop(owner, None)


class DispatchError(RuntimeError):
    """Raised when an algorithm cannot be loaded or violates sandbox/contract rules."""


def _default_gesture_handler(payload: dict[str, Any]) -> dict[str, Any]:
    landmarks = payload.get("landmarks") or []
    gesture = "open_palm" if len(landmarks) >= 5 else "none"
    return {"gesture": gesture, "confidence": 0.92 if landmarks else 0.0, "hand_count": 1 if landmarks else 0}


def _default_denoise_handler(payload: dict[str, Any]) -> dict[str, Any]:
    samples = payload.get("samples") or []
    cleaned = [round(float(s) * 0.95, 6) for s in samples]
    return {"samples": cleaned, "sample_rate": int(payload.get("sample_rate", 16000))}


def _default_generic_handler(payload: dict[str, Any]) -> dict[str, Any]:
    return {"ok": True, "echo_keys": sorted(payload.keys()) if isinstance(payload, dict) else []}


BUILTIN_HANDLERS: dict[str, Callable[[dict[str, Any]], dict[str, Any]]] = {
    "senses.vision.gesture": _default_gesture_handler,
    "senses.hearing.denoise": _default_denoise_handler,
}

CONFORMANCE_VECTORS: dict[str, list[dict[str, Any]]] = {
    "senses.vision.gesture": [
        {
            "name": "five_finger_landmarks",
            "input": {"landmarks": [[0.1, 0.2], [0.2, 0.3], [0.3, 0.4], [0.4, 0.5], [0.5, 0.6]], "frame_id": 1},
            "required_keys": ("gesture", "confidence"),
        },
        {
            "name": "empty_frame",
            "input": {"landmarks": [], "frame_id": 2},
            "required_keys": ("gesture", "confidence"),
        },
    ],
    "senses.hearing.denoise": [
        {
            "name": "mono_16k_frame",
            "input": {"samples": [0.01, -0.02, 0.03, -0.01], "sample_rate": 16000},
            "required_keys": ("samples", "sample_rate"),
        },
    ],
}


def audit_python_source(source: str, *, allow_network: bool = False) -> list[str]:
    """Static AST security check for third-party Python algorithms."""
    tree = ast.parse(source)
    banned_mods = set(BANNED_IMPORTS_ALWAYS)
    if not allow_network:
        banned_mods |= BANNED_IMPORTS_NO_NET

    issues: list[str] = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            for alias in node.names:
                root = alias.name.split(".", 1)[0]
                if root in banned_mods:
                    issues.append(f"forbidden_import:{root}")
        elif isinstance(node, ast.ImportFrom) and node.module:
            root = node.module.split(".", 1)[0]
            if root in banned_mods:
                issues.append(f"forbidden_import:{root}")
        elif isinstance(node, ast.Call):
            if isinstance(node.func, ast.Name) and node.func.id in BANNED_CALLS:
                issues.append(f"forbidden_call:{node.func.id}")
            elif isinstance(node.func, ast.Attribute) and node.func.attr in ("system", "popen", "spawnv"):
                issues.append(f"forbidden_method:{node.func.attr}")
    return sorted(set(issues))


def _resolve_entrypoint(algo: dict[str, Any]) -> tuple[Path, str] | None:
    manifest_path = Path(algo.get("manifest_path", ""))
    algo_dir = manifest_path.parent
    ep = str(algo.get("entrypoint", "")).strip()
    if ep:
        file_part, _, func_name = ep.partition(":")
        candidate = (algo_dir / file_part).resolve()
        if not candidate.is_relative_to(algo_dir.resolve()):
            raise DispatchError("entrypoint_escapes_algorithm_dir")
        if candidate.is_file():
            return candidate, (func_name or "run")
    for default_rel in ("payload/algo.py", "algo.py", "src/algo.py"):
        candidate = algo_dir / default_rel
        if candidate.is_file():
            return candidate, "run"
    return None


def _run_isolated(
    file_path: Path,
    func_name: str,
    payload: dict[str, Any],
    *,
    allow_network: bool,
    timeout_ms: int,
    allowed_hosts: dict[str, list[str]] | None = None,
) -> dict[str, Any]:
    if not _ISOLATED_SLOTS.acquire(blocking=False):
        raise DispatchError("too_many_isolated_runs")
    try:
        timeout = max(0.05, timeout_ms / 1000.0)
        env = {"PATH": "/usr/bin:/bin", "PYTHONHASHSEED": "0", "PYTHONDONTWRITEBYTECODE": "1", "LC_ALL": "C.UTF-8"}
        with tempfile.TemporaryDirectory(prefix="nx_algo_") as workdir:
            try:
                proc = subprocess.run(
                    [sys.executable, "-I", str(_RUNNER), str(file_path), func_name, "1" if allow_network else "0", str(int(timeout) + 2), json.dumps(allowed_hosts or {})],
                    input=json.dumps(payload),
                    capture_output=True,
                    text=True,
                    timeout=timeout + 1.0,
                    cwd=workdir,
                    env=env,
                    close_fds=True,
                    start_new_session=True,
                )
            except subprocess.TimeoutExpired as exc:
                raise DispatchError(f"timeout_exceeded:{timeout_ms}ms") from exc
        if proc.returncode != 0:
            raise DispatchError(f"isolated_process_failed:{proc.returncode}")
        if len(proc.stdout) > _MAX_ISOLATED_OUTPUT:
            raise DispatchError("output_too_large")
        try:
            reply = json.loads(proc.stdout)
        except ValueError as exc:
            raise DispatchError("invalid_isolated_output") from exc
        if not isinstance(reply, dict) or not reply.get("ok"):
            raise DispatchError(f"sandbox_violation:{str((reply or {}).get('error', 'unknown'))[:200]}")
        result = reply.get("result")
        if not isinstance(result, dict):
            raise DispatchError("invalid_output_type:expected_dict")
        return result
    finally:
        _ISOLATED_SLOTS.release()


def _run_python_entrypoint(
    file_path: Path,
    func_name: str,
    payload: dict[str, Any],
    *,
    allow_network: bool,
    timeout_ms: int,
    isolated: bool = False,
    allowed_hosts: dict[str, list[str]] | None = None,
) -> dict[str, Any]:
    source = file_path.read_text(encoding="utf-8")
    issues = audit_python_source(source, allow_network=allow_network)
    if issues:
        raise DispatchError(f"sandbox_violation:{','.join(issues)}")

    if isolated:
        return _run_isolated(file_path, func_name, payload, allow_network=allow_network and bool(allowed_hosts), timeout_ms=timeout_ms, allowed_hosts=allowed_hosts)

    spec = importlib.util.spec_from_file_location(f"nx_algo_{file_path.stem}", str(file_path))
    if spec is None or spec.loader is None:
        raise DispatchError("module_load_failed")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    fn = getattr(module, func_name, None)
    if not callable(fn):
        raise DispatchError(f"missing_entrypoint:{func_name}")

    future = _EXECUTOR.submit(fn, dict(payload))
    try:
        out = future.result(timeout=max(0.05, timeout_ms / 1000.0))
    except FuturesTimeout as exc:
        raise DispatchError(f"timeout_exceeded:{timeout_ms}ms") from exc
    if not isinstance(out, dict):
        raise DispatchError("invalid_output_type:expected_dict")
    return out


class AnatomyDispatcher:
    """Executes the active algorithm for any anatomical slot with sandbox checks and automatic fallback."""

    def __init__(self, scanner: AnatomyScanner | None = None, default_timeout_ms: int = 250):
        self.scanner = scanner or default_scanner
        self.default_timeout_ms = default_timeout_ms
        self.stats: dict[str, dict[str, int]] = {}
        self._breaker: dict[str, tuple[int, float]] = {}

    def _record(self, key: str, *, ok: bool, fallback: bool = False) -> None:
        row = self.stats.setdefault(key, {"calls": 0, "errors": 0, "fallbacks": 0})
        row["calls"] += 1
        if not ok:
            row["errors"] += 1
        if fallback:
            row["fallbacks"] += 1

    def _execute_one(self, algo: dict[str, Any], payload: dict[str, Any], timeout_ms: int) -> dict[str, Any]:
        slot = algo["slot"]
        perms = validate_permissions(slot, algo.get("permissions"))
        lang = str(algo.get("language", "python")).lower()

        if lang == "wasm":
            raise DispatchError("wasm_runtime_not_installed")
        if lang == "onnx":
            raise DispatchError("onnx_runtime_not_installed")

        ep = _resolve_entrypoint(algo)
        if ep is not None:
            file_path, func_name = ep
            isolated = algo.get("source") != "system"
            allowed_hosts = None
            if isolated and perms["network"]:
                allowed_hosts = _allowed_hosts(f"{slot}/{algo['id']}", perms["hosts"])
            return _run_python_entrypoint(
                file_path,
                func_name,
                payload,
                allow_network=perms["network"],
                timeout_ms=timeout_ms,
                isolated=isolated,
                allowed_hosts=allowed_hosts,
            )

        if algo.get("source") == "system":
            handler = BUILTIN_HANDLERS.get(slot, _default_generic_handler)
            return handler(payload)

        raise DispatchError("missing_executable_payload")

    @staticmethod
    def _provider_payload(slot: str, algo: dict[str, Any], slot_obj: dict[str, Any], payload: dict[str, Any]) -> dict[str, Any]:
        config = algo.get("config") or {}
        if not config.get("params") and not config.get("secrets"):
            return payload
        secrets = provider_secrets.get(slot, algo["id"], config.get("secrets", [])) if config.get("secrets") else {}
        return {**payload, "_provider": {"params": dict((slot_obj.get("params") or {}).get(algo["id"], {})), "secrets": secrets}}

    def _tripped(self, key: str) -> bool:
        row = self._breaker.get(key)
        if not row or row[0] < BREAKER_THRESHOLD:
            return False
        return (time.monotonic() - row[1]) < BREAKER_COOLDOWN_S

    def _breaker_record(self, key: str, ok: bool) -> None:
        if ok:
            self._breaker.pop(key, None)
            return
        count = self._breaker.get(key, (0, 0.0))[0] + 1
        self._breaker[key] = (count, time.monotonic())

    def dispatch(self, slot: str, payload: dict[str, Any], *, timeout_ms: int | None = None) -> dict[str, Any]:
        snap = self.scanner.scan()
        slot_obj = next((s for s in snap["slots"] if s["slot"] == slot), None)
        if slot_obj is None:
            raise KeyError(f"unknown_slot:{slot}")

        active_id = slot_obj["active_algorithm"]
        by_id = {a["id"]: a for a in slot_obj["algorithms"]}
        chain = [i for i in slot_obj.get("effective_chain") or [active_id, slot_obj["default_algorithm"]] if i in by_id]
        ready = [i for i in chain if not self._tripped(f"{slot}:{i}")]
        candidates = ready or chain[-1:]
        budget = timeout_ms or self.default_timeout_ms

        attempts: list[dict[str, Any]] = []
        last_exc: Exception | None = None
        for position, algo_id in enumerate(candidates):
            key = f"{slot}:{algo_id}"
            t0 = time.perf_counter()
            try:
                result = self._execute_one(by_id[algo_id], self._provider_payload(slot, by_id[algo_id], slot_obj, payload), budget)
            except Exception as exc:
                last_exc = exc
                log.warning("Algoritmo %s per %s fallito (%s)", algo_id, slot, exc)
                self._record(key, ok=False, fallback=position < len(candidates) - 1)
                self._breaker_record(key, False)
                attempts.append({"algorithm_id": algo_id, "ok": False, "error": str(exc)})
                continue
            elapsed = round((time.perf_counter() - t0) * 1000.0, 2)
            self._record(key, ok=True)
            self._breaker_record(key, True)
            attempts.append({"algorithm_id": algo_id, "ok": True, "error": ""})
            used_fallback = algo_id != active_id
            reply = {
                "ok": True,
                "slot": slot,
                "algorithm_id": algo_id,
                "fallback_used": used_fallback,
                "fallback_reason": next((a["error"] for a in attempts if not a["ok"]), "") if used_fallback else "",
                "latency_ms": elapsed,
                "attempts": attempts,
                "result": result,
            }
            if used_fallback:
                reply["requested_algorithm_id"] = active_id
            return reply
        if last_exc is None:
            raise DispatchError("no_provider_available")
        raise last_exc

    def run_conformance(self, slot: str, algorithm_id: str | None = None) -> dict[str, Any]:
        snap = self.scanner.scan()
        slot_obj = next((s for s in snap["slots"] if s["slot"] == slot), None)
        if slot_obj is None:
            raise KeyError(f"unknown_slot:{slot}")
        target_id = algorithm_id or slot_obj["active_algorithm"]
        algo = next((a for a in slot_obj["algorithms"] if a["id"] == target_id), None)
        if algo is None:
            raise ValueError(f"unknown_algorithm:{target_id}")

        vectors = CONFORMANCE_VECTORS.get(
            slot,
            [{"name": "generic_contract_probe", "input": {"probe": True}, "required_keys": ()}],
        )
        checks: list[dict[str, Any]] = []
        latencies: list[float] = []
        all_passed = True

        for vec in vectors:
            t0 = time.perf_counter()
            try:
                out = self._execute_one(algo, vec["input"], self.default_timeout_ms)
                elapsed = round((time.perf_counter() - t0) * 1000.0, 2)
                missing = [k for k in vec["required_keys"] if k not in out]
                passed = not missing
                if not passed:
                    all_passed = False
                latencies.append(elapsed)
                checks.append({
                    "name": vec["name"],
                    "passed": passed,
                    "latency_ms": elapsed,
                    "missing_keys": missing,
                    "output": out,
                })
            except Exception as exc:
                all_passed = False
                checks.append({
                    "name": vec["name"],
                    "passed": False,
                    "latency_ms": round((time.perf_counter() - t0) * 1000.0, 2),
                    "error": str(exc),
                })

        avg_ms = round(sum(latencies) / len(latencies), 2) if latencies else 0.0
        return {
            "passed": all_passed,
            "slot": slot,
            "algorithm_id": target_id,
            "avg_latency_ms": avg_ms,
            "checks": checks,
        }


dispatcher = AnatomyDispatcher()
