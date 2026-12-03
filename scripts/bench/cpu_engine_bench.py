import argparse
import ipaddress
import json
import os
import statistics
import sys
import tempfile
import time
import urllib.request
from urllib.parse import urlsplit

PROMPTS = (
    "Spiega in modo chiaro come funziona un registro di indirizzi firmato in una rete paritaria.",
    "Scrivi una funzione Rust che valida un indirizzo IPv4 senza espressioni regolari, con test.",
    "Riassumi in dieci punti i principi OWASP per la sanitizzazione degli input.",
)


def loopback(url):
    parts = urlsplit(url)
    host = parts.hostname or ""
    try:
        local = ipaddress.ip_address(host).is_loopback
    except ValueError:
        local = host == "localhost"
    if parts.scheme != "http" or not local:
        raise SystemExit(2)
    return url.rstrip("/")


def run(base, model, prompt, tokens):
    payload = {"messages": [{"role": "user", "content": prompt}], "max_tokens": tokens, "temperature": 0,
               "stream": True, "stream_options": {"include_usage": True}}
    if model:
        payload["model"] = model
    request = urllib.request.Request(f"{base}/v1/chat/completions", json.dumps(payload).encode(),
                                     {"Content-Type": "application/json"})
    started = time.monotonic()
    first = None
    chunks = 0
    usage = None
    with urllib.request.urlopen(request, timeout=900) as response:
        for raw in response:
            line = raw.decode("utf-8", "replace").strip()
            if not line.startswith("data:") or line.endswith("[DONE]"):
                continue
            event = json.loads(line[5:])
            usage = event.get("usage") or usage
            for choice in event.get("choices", []):
                delta = choice.get("delta", {})
                if delta.get("content") or delta.get("reasoning_content"):
                    first = first or time.monotonic()
                    chunks += 1
    ended = time.monotonic()
    produced = int((usage or {}).get("completion_tokens") or chunks)
    if first is None or produced < 2:
        raise RuntimeError("empty")
    return first - started, (produced - 1) / max(ended - first, 1e-6)


def measure(base, model, tokens):
    run(base, model, "Ciao", 8)
    rows = [run(base, model, prompt, tokens) for prompt in PROMPTS]
    return statistics.median(r[0] for r in rows), statistics.median(r[1] for r in rows)


def write_atomic(path, data):
    directory = os.path.dirname(path) or "."
    os.makedirs(directory, exist_ok=True)
    handle, temp = tempfile.mkstemp(dir=directory)
    with os.fdopen(handle, "w", encoding="utf-8") as out:
        json.dump(data, out)
    os.chmod(temp, 0o644)
    os.replace(temp, path)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--engine", required=True)
    parser.add_argument("--ollama", required=True)
    parser.add_argument("--model", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--tokens", type=int, default=128)
    args = parser.parse_args()
    if not args.model:
        return 1
    engine_url, ollama_url = loopback(args.engine), loopback(args.ollama)
    try:
        baseline_ttft, baseline_tps = measure(ollama_url, args.model, args.tokens)
        engine_ttft, engine_tps = measure(engine_url, "", args.tokens)
    except (OSError, ValueError, RuntimeError):
        return 1
    write_atomic(args.out, {"engine_tps": round(engine_tps, 2), "baseline_tps": round(baseline_tps, 2),
                            "engine_ttft": round(engine_ttft, 2), "baseline_ttft": round(baseline_ttft, 2),
                            "baseline_model": args.model, "measured_at": int(time.time())})
    return 0


if __name__ == "__main__":
    sys.exit(main())
