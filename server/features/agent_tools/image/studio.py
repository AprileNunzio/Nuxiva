import asyncio
import json
import os
from pathlib import Path
from typing import Any, Dict, Optional

MAX_REPLY_BYTES = 64 * 1024
MAGIC = {
    "image/png": (b"\x89PNG\r\n\x1a\n",),
    "image/jpeg": (b"\xff\xd8\xff",),
    "image/webp": (b"RIFF",),
    "audio/wav": (b"RIFF",),
    "audio/mpeg": (b"ID3", b"\xff\xfb", b"\xff\xf3", b"\xff\xf2"),
    "audio/flac": (b"fLaC",),
    "audio/ogg": (b"OggS",),
}


class StudioFailure(Exception):
    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


def _verified(entry: Any, out_dir: Path) -> Dict[str, Any]:
    if not isinstance(entry, dict):
        raise StudioFailure("studio.reply.malformed")
    path = Path(str(entry.get("path", "")))
    mime = str(entry.get("mime", ""))
    if mime not in MAGIC or path.parent.resolve() != out_dir.resolve() or path.is_symlink():
        raise StudioFailure("studio.reply.untrusted_path")
    with path.open("rb") as handle:
        head = handle.read(16)
    if not any(head.startswith(sig) for sig in MAGIC[mime]):
        raise StudioFailure("studio.reply.bad_media")
    if mime == "image/webp" and head[8:12] != b"WEBP":
        raise StudioFailure("studio.reply.bad_media")
    if mime == "audio/wav" and head[8:12] != b"WAVE":
        raise StudioFailure("studio.reply.bad_media")
    return {"path": str(path), "mime": mime, "bytes": path.stat().st_size}


async def run_studio(
    binary: str,
    endpoint: str,
    key: str,
    job: Dict[str, Any],
    timeout: float,
) -> list[Dict[str, Any]]:
    if not os.path.isabs(binary) or not os.access(binary, os.X_OK):
        raise StudioFailure("studio.binary_missing")
    env = {"NUXIVA_STUDIO_ENDPOINT": endpoint, "NUXIVA_STUDIO_KEY": key, "LANG": "C.UTF-8"}
    process = await asyncio.create_subprocess_exec(
        binary,
        stdin=asyncio.subprocess.PIPE,
        stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.DEVNULL,
        env=env,
        close_fds=True,
    )
    try:
        stdout, _ = await asyncio.wait_for(process.communicate(json.dumps(job).encode()), timeout)
    except asyncio.TimeoutError:
        process.kill()
        await process.wait()
        raise StudioFailure("studio.timeout")
    if len(stdout) > MAX_REPLY_BYTES:
        raise StudioFailure("studio.reply.too_large")
    try:
        reply = json.loads(stdout.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError):
        raise StudioFailure("studio.reply.malformed")
    if not isinstance(reply, dict):
        raise StudioFailure("studio.reply.malformed")
    if process.returncode != 0 or reply.get("status") != "success":
        raise StudioFailure(str(reply.get("error", "studio.failed"))[:120])
    files = reply.get("files")
    if not isinstance(files, list) or not files:
        raise StudioFailure("studio.reply.malformed")
    out_dir = Path(job["out_dir"])
    return [_verified(entry, out_dir) for entry in files]


def studio_ready(endpoint: Optional[str], key: Optional[str], model: Optional[str]) -> bool:
    return bool((endpoint or "").strip() and (key or "").strip() and (model or "").strip())
