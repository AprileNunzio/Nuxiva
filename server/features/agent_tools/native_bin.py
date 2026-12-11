import asyncio
import json
import os
from typing import Any, Dict, Mapping, Optional

MAX_REPLY_BYTES = 512 * 1024


class NativeFailure(Exception):
    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


async def run_json_binary(
    binary: str,
    payload: bytes,
    timeout: float,
    env: Optional[Mapping[str, str]] = None,
    max_reply: int = MAX_REPLY_BYTES,
) -> Dict[str, Any]:
    if not os.path.isabs(binary) or not os.access(binary, os.X_OK):
        raise NativeFailure("native.binary_missing")
    process = await asyncio.create_subprocess_exec(
        binary,
        stdin=asyncio.subprocess.PIPE,
        stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.DEVNULL,
        env={"LANG": "C.UTF-8", **dict(env or {})},
        close_fds=True,
    )
    try:
        stdout, _ = await asyncio.wait_for(process.communicate(payload), timeout)
    except asyncio.TimeoutError:
        process.kill()
        await process.wait()
        raise NativeFailure("native.timeout")
    if len(stdout) > max_reply:
        raise NativeFailure("native.reply_too_large")
    try:
        reply = json.loads(stdout.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError):
        raise NativeFailure("native.reply_malformed")
    if not isinstance(reply, dict):
        raise NativeFailure("native.reply_malformed")
    if process.returncode != 0 or reply.get("status") != "success":
        raise NativeFailure(str(reply.get("error", "native.failed"))[:120])
    return reply
