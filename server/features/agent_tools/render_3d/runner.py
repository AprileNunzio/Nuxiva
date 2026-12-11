import json
import os
import secrets
import time
from typing import Any, Dict, List, Optional

from server.features.agent_tools.native_bin import NativeFailure, run_json_binary
from server.features.sandbox.application.gateway import SandboxGateway
from server.features.sandbox.domain.errors import SandboxError
from server.features.sandbox.domain.report import ExecutionReport
from server.features.sandbox.domain.spec import BLENDER_SCENE, MAX_INPUT_FILES, ExecutionSpec, Language, ResourceLimits

PLAN_TIMEOUT_SECONDS = 10.0
LIMITS = ResourceLimits(memory_mb=1024, cpus=2.0, pids=128, wall_seconds=300, output_bytes=8 * 1024 * 1024)
MIME = {".png": "image/png", ".mp4": "video/mp4"}


class RenderFailure(Exception):
    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


def _media_ok(name: str, content: bytes) -> bool:
    if name.endswith(".png"):
        return content.startswith(b"\x89PNG\r\n\x1a\n")
    if name.endswith(".mp4"):
        return content[4:8] == b"ftyp"
    return False


async def plan_scene(binary: str, scene: Dict[str, Any]) -> Dict[str, Any]:
    try:
        reply = await run_json_binary(binary, json.dumps(scene).encode("utf-8"), PLAN_TIMEOUT_SECONDS)
    except NativeFailure as failure:
        raise RenderFailure(failure.code)
    expected = reply.get("expected")
    if not isinstance(reply.get("script"), str) or not isinstance(reply.get("scene_json"), str):
        raise RenderFailure("render.plan_malformed")
    if not isinstance(expected, list) or not expected or not all(isinstance(n, str) for n in expected):
        raise RenderFailure("render.plan_malformed")
    if len(expected) > MAX_INPUT_FILES:
        raise RenderFailure("render.too_many_frames_use_video")
    return reply


def build_spec(plan: Dict[str, Any]) -> ExecutionSpec:
    return ExecutionSpec(
        language=Language.BLENDER,
        source=plan["script"],
        limits=LIMITS,
        inputs={BLENDER_SCENE: plan["scene_json"].encode("utf-8")},
    )


def check_report(report: ExecutionReport, expected: List[str]) -> Dict[str, bytes]:
    if report.timed_out:
        raise RenderFailure("render.timeout")
    if report.oom_killed:
        raise RenderFailure("render.out_of_memory")
    if not report.succeeded:
        raise RenderFailure("render.blender_failed")
    if report.artifacts_truncated:
        raise RenderFailure("render.output_too_large")
    produced = {a.name: a.content for a in report.artifacts}
    if sorted(produced) != sorted(expected):
        raise RenderFailure("render.unexpected_outputs")
    for name, content in produced.items():
        if not _media_ok(name, content):
            raise RenderFailure("render.bad_media")
    return produced


def store(root: str, produced: Dict[str, bytes]) -> List[Dict[str, Any]]:
    folder = os.path.join(os.path.abspath(root), "renders", f"render_{time.time_ns()}_{secrets.token_hex(4)}")
    os.makedirs(folder, mode=0o700)
    saved = []
    for name in sorted(produced):
        path = os.path.join(folder, name)
        descriptor = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
        with os.fdopen(descriptor, "wb") as handle:
            handle.write(produced[name])
        saved.append({"path": path, "mime": MIME[os.path.splitext(name)[1]], "bytes": len(produced[name])})
    return saved


async def render_scene(
    plan_bin: str,
    gateway: SandboxGateway,
    data_dir: str,
    scene: Dict[str, Any],
) -> Dict[str, Any]:
    plan = await plan_scene(plan_bin, scene)
    try:
        report = await gateway.run(build_spec(plan))
    except SandboxError as error:
        raise RenderFailure(f"render.sandbox_unavailable: {str(error)[:80]}")
    produced = check_report(report, plan["expected"])
    return {"files": store(data_dir, produced), "backend": report.backend, "duration_ms": report.duration_ms}


def failure_result(code: str, scene: Optional[Dict[str, Any]] = None) -> Dict[str, Any]:
    return {"status": "error", "performed": False, "reason": code, "scene_objects": len((scene or {}).get("objects") or [])}
