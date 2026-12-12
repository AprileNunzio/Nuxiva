import json
import os
import subprocess
from pathlib import Path

BIN = Path(os.environ.get("NUXIVA_NATIVE_HOME", "/opt/nuxiva-native")) / "bin" / "nuxiva-cam-detect"
TIMEOUT = 5.0
MAX_BODY = 4_000_000


def available() -> bool:
    return BIN.exists()


def call(request: dict) -> dict:
    body = json.dumps(request)
    if len(body) > MAX_BODY or not available():
        return {"error": "detect.unavailable"}
    try:
        out = subprocess.run([str(BIN)], input=body, capture_output=True, text=True, timeout=TIMEOUT, check=False)
        data = json.loads(out.stdout)
    except (OSError, ValueError, subprocess.SubprocessError):
        return {"error": "detect.failed"}
    return data if isinstance(data, dict) else {"error": "detect.failed"}


def plate(text: str, ocr: float = 0.8) -> dict | None:
    return call({"detector": "plate", "text": str(text)[:16], "ocr": max(0.0, min(1.0, float(ocr)))}).get("plate")


def colors(pixels: list, top: int = 2) -> list[dict]:
    return call({"detector": "colors", "pixels": pixels[:4096], "top": top}).get("colors") or []


def fall(obs: list) -> dict | None:
    return call({"detector": "fall", "obs": obs}).get("fall")


def approach(obs: list, zone: list) -> dict | None:
    return call({"detector": "approach", "obs": obs, "zone": {"points": [{"x": x, "y": y} for x, y in zone]}}).get("approach")


def parked(obs: list, zone: list, dwell_ms: int) -> dict | None:
    return call({"detector": "parked", "obs": obs, "zone": {"points": [{"x": x, "y": y} for x, y in zone]}, "dwell_ms": int(dwell_ms)}).get("parked")


def covered(visibility: dict) -> str | None:
    return call({"detector": "covered", "visibility": visibility}).get("covering")


def cry(samples: list[float], rate: int) -> dict | None:
    return call({"detector": "cry", "samples": samples, "rate": int(rate)}).get("cry")
