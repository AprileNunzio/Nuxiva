import json
import os
import subprocess
import threading
from pathlib import Path

BIN = Path(os.environ.get("NUXIVA_NATIVE_HOME", "/opt/nuxiva-native")) / "bin" / "nuxiva-cam-discover"
TIMEOUT = 75.0
MAX_LINES = 256


def available() -> bool:
    return BIN.exists()


def _finish(proc: subprocess.Popen) -> None:
    if proc.poll() is None:
        proc.kill()


def run(payload: dict, on_event, binary: Path | None = None) -> dict:
    exe = binary or BIN
    try:
        proc = subprocess.Popen([str(exe)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    except OSError:
        return {"error": "cam.engine.missing"}
    timer = threading.Timer(TIMEOUT, _finish, args=(proc,))
    timer.start()
    final: dict = {}
    try:
        proc.stdin.write(json.dumps(payload))
        proc.stdin.close()
        for count, line in enumerate(proc.stdout):
            if count >= MAX_LINES:
                break
            try:
                message = json.loads(line)
            except ValueError:
                continue
            if "event" in message:
                on_event(message["event"])
            elif "result" in message or "error" in message:
                final = message
    except (OSError, ValueError):
        final = {}
    finally:
        timer.cancel()
        _finish(proc)
        proc.wait()
        for pipe in (proc.stdin, proc.stdout):
            if pipe is not None and not pipe.closed:
                pipe.close()
    return final or {"error": "cam.response.invalid"}
