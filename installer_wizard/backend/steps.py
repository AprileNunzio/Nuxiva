import asyncio
import os
import re
import shutil
import time
from dataclasses import dataclass

import packages
from config import HEAL_SCRIPT, STEPS_DIR, read_env
from state import store

MAX_ATTEMPTS = 3
ANSI_RE = re.compile(r"\x1b\[[0-9;?]*[A-Za-z]")


@dataclass(frozen=True)
class Step:
    id: str
    script: str
    title: str
    description: str
    weight: int
    critical: bool = True
    background: bool = False
    priority: int = 50
    size_gb: float = 0.5


STEPS = [
    Step("preflight", "10-preflight.sh", "Analisi del sistema", "Hardware, rete e scelta delle reti neurali", 2),
    Step("memory", "15-memory.sh", "Memoria compressa", "Memoria di scorta compressa in RAM per Raspberry Pi e computer piccoli", 1,
         critical=False),
    Step("system", "20-system.sh", "Componenti di sistema", "Runtime, interfaccia grafica, voce", 10),
    Step("kiosk", "25-kiosk.sh", "Display olografico", "Sessione kiosk dedicata e sicura", 2, critical=False),
    Step("docker", "30-docker.sh", "Motore container", "Docker Engine e isolamento dei servizi", 9),
    Step("sandbox", "32-sandbox.sh", "Sandbox isolata", "Esecuzione protetta del codice generato, senza rete e senza accesso al sistema", 3,
         critical=False),
    Step("gvisor", "34-gvisor.sh", "Isolamento gVisor", "Kernel in spazio utente per la sandbox, scaricato in background", 1,
         critical=False, background=True, priority=80, size_gb=0.1),
    Step("firecracker", "36-firecracker.sh", "Micro-VM Firecracker", "Isolamento hardware della sandbox, attivo solo dove la virtualizzazione KVM è disponibile", 1,
         critical=False, background=True, priority=85, size_gb=0.3),
    Step("native", "38-native.sh", "Core nativo",
         "Cuore della corteccia, message broker, firewall dell'uscita e controllo della rete in Rust, con ritorno automatico a Python", 3, critical=False),
    Step("display_driver", "33-display-driver.sh", "Driver video", "Driver NVIDIA ufficiale per il display, con ritorno automatico", 2,
         critical=False),
    Step("gpu", "35-gpu.sh", "Accelerazione GPU", "Runtime NVIDIA per l'inferenza", 2, critical=False),
    Step("security", "40-security.sh", "Scudi di sicurezza", "Firewall e hardening del kernel", 2),
    Step("netguard", "42-netguard.sh", "Analisi del traffico", "Motore Rust che analizza ethernet e wifi per il firewall di Nuxiva", 1,
         critical=False),
    Step("dns", "44-dns.sh", "Filtro DNS", "Filtro DNS proprietario in Rust contro pubblicità, tracker e domini pericolosi", 1,
         critical=False),
    Step("antivirus", "45-antivirus.sh", "Antivirus", "Motore antivirus che affianca l'analisi nativa dei file in ingresso", 1,
         critical=False),
    Step("vpn", "43-vpn.sh", "VPN", "WireGuard, OpenVPN e IPsec per entrare in casa da fuori e collegarsi ad altre reti", 1,
         critical=False),
    Step("ollama", "50-ollama.sh", "Motore neurale", "Runtime di inferenza locale Ollama", 8, critical=False),
    Step("cpu_engine", "52-cpu-engine.sh", "Motore CPU", "Inferenza locale veloce su macchine senza scheda grafica", 6,
         critical=False, background=True, priority=20, size_gb=7.5),
    Step("voice", "55-voice.sh", "Voce neurale", "Sintesi vocale italiana offline", 4, critical=False,
         background=True, priority=10, size_gb=1.0),
    Step("bluetooth", "56-bluetooth.sh", "Bluetooth", "Casse, cuffie e microfoni senza fili", 1, critical=False),
    Step("vision", "57-vision.sh", "Visione", "Riconoscimento facciale locale dalla webcam", 3, critical=False,
         background=True, priority=40, size_gb=1.0),
    Step("ear", "58-ear.sh", "Ascolto vocale", "Riconoscimento del parlato e parola \"Nuxiva\"", 4, critical=False,
         background=True, priority=20, size_gb=1.5),
    Step("music", "59-music.sh", "Riconoscimento musicale", "Brano, artista e album della musica in ascolto", 1,
         critical=False, background=True, priority=50, size_gb=0.3),
    Step("shares", "63-shares.sh", "Condivisioni di rete", "Cartelle visibili da Windows e Mac, memoria con password", 1,
         critical=False),
    Step("office", "64-office.sh", "Ufficio", "LibreOffice, caratteri e librerie per documenti Office, ODF e PDF", 2,
         critical=False, background=True, priority=60, size_gb=1.5),
    Step("voicestudio", "66-voicestudio.sh", "Studio delle voci", "Voci copiate e inventate e trascrizione in oltre 600 lingue", 1,
         critical=False, background=True, priority=95, size_gb=6.0),
    Step("convert3d", "62-convert3d.sh", "Conversione 3D", "Blender e LibreDWG per aprire BLEND, USD e DWG", 1,
         critical=False, background=True, priority=70, size_gb=1.0),
    Step("models", "60-models.sh", "Reti neurali essenziali", "Modello linguistico veloce e memoria semantica", 12,
         critical=False),
    Step("brain", "61-brain.sh", "Cervello locale", "Modello linguistico essenziale", 18,
         critical=False, background=True, priority=30, size_gb=1.9),
    Step("soup", "67-soup.sh", "Consolidamento dello studio", "Addestramento con Soup (solo con GPU adatta)", 1,
         critical=False, background=True, priority=90, size_gb=2.0),
    Step("core", "70-core.sh", "Nuxiva Core", "Compilazione dell'orchestratore cognitivo", 20),
    Step("services", "80-services.sh", "Servizi cognitivi", "Core, memoria vettoriale e agenti", 7),
    Step("maintenance", "90-maintenance.sh", "Manutenzione autonoma", "Aggiornamenti di sicurezza e log", 2,
         critical=False),
    Step("warmup", "95-warmup.sh", "Attivazione neurale", "Caricamento delle reti in memoria", 6, critical=False),
]
STEP_BY_ID = {s.id: s for s in STEPS}
TOTAL_WEIGHT = sum(s.weight for s in STEPS)


def step_catalog() -> list:
    return [{"id": s.id, "title": s.title, "description": s.description, "critical": s.critical,
             "background": s.background, "priority": s.priority} for s in STEPS]


SPEED_RE = re.compile(r"(\d+(?:\.\d+)?\s*(?:[kKMGT]?B/s|[kKMGT]?iB/s))", re.IGNORECASE)
PCT_RE = re.compile(r"(\d{1,3})%")


def _record(step: Step) -> dict:
    rec = store.steps.get(step.id)
    if not isinstance(rec, dict):
        rec = {}
    rec.setdefault("status", "pending")
    rec.setdefault("progress", 0)
    rec.setdefault("speed", "")
    rec.setdefault("detail", "")
    rec.setdefault("last_update", 0.0)
    rec.setdefault("message", "")
    rec.setdefault("attempts", 0)
    rec.setdefault("error", "")
    rec.setdefault("duration", 0)
    store.steps[step.id] = rec
    return rec


def _recompute_progress() -> None:
    total = 0.0
    for s in STEPS:
        rec = store.steps.get(s.id, {})
        if rec.get("status") in ("done", "skipped", "failed", "on_demand"):
            total += s.weight
        elif rec.get("status") in ("running", "retrying"):
            total += s.weight * rec.get("progress", 0) / 100
    store.progress = min(100.0, total * 100 / TOTAL_WEIGHT)
    store.touch()


async def _read_lines(reader: asyncio.StreamReader):
    buffer = ""
    while True:
        chunk = await reader.read(65536)
        if not chunk:
            break
        buffer += chunk.decode("utf-8", "replace")
        parts = re.split(r"(\r\n|\r|\n)", buffer)
        buffer = parts.pop()
        if len(buffer) > 16384:
            parts += [buffer, "\n"]
            buffer = ""
        for text, sep in zip(parts[0::2], parts[1::2]):
            text = ANSI_RE.sub("", text).strip()
            if text:
                yield text, sep == "\r"
    buffer = ANSI_RE.sub("", buffer).strip()
    if buffer:
        yield buffer, False


def _command(step: Step, action: str, quiet: bool) -> list[str]:
    cmd = ["bash", str(STEPS_DIR / step.script), action]
    if quiet:
        cmd = ["nice", "-n", "10", *(["ionice", "-c", "2", "-n", "7"] if shutil.which("ionice") else []), *cmd]
    return cmd


def _script_env(step: Step) -> dict:
    env = {**os.environ, **read_env()}
    if step.id in ("ollama", "models", "warmup"):
        from brain_intent import required_local_models
        cloud = env.get("NUXIVA_BRAIN", "").strip().lower() == "cloud"
        env["NUXIVA_STEP_LOCAL_MODELS"] = ",".join(required_local_models(env)) if cloud else ""
    return env


async def _run_script(step: Step, action: str, stream: bool, quiet: bool = False) -> tuple[int, str]:
    proc = await asyncio.create_subprocess_exec(
        *_command(step, action, quiet),
        stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.STDOUT, env=_script_env(step),
    )
    rec = store.steps[step.id]
    last_error = ""
    assert proc.stdout is not None
    async for line, is_progress_bar in _read_lines(proc.stdout):
        if line.startswith("[FAIL]"):
            last_error = line[6:].strip()
        if not stream:
            continue
        if is_progress_bar:
            if quiet:
                rec["detail"] = line[:160]
            else:
                store.detail = line[:160]
            rec["last_update"] = time.time()
            sm = SPEED_RE.search(line)
            if sm:
                rec["speed"] = sm.group(1)
            pm = PCT_RE.search(line)
            if pm:
                try:
                    rec["progress"] = max(0, min(100, int(pm.group(1))))
                    _recompute_progress()
                except ValueError:
                    pass
            store.touch()
        elif line.startswith("@@PROGRESS "):
            parts = line.split(" ", 2)
            try:
                rec["progress"] = max(0, min(100, int(parts[1])))
            except (IndexError, ValueError):
                pass
            if len(parts) > 2:
                rec["message"] = parts[2][:200]
                if not quiet:
                    store.message = parts[2]
            rec["last_update"] = time.time()
            _recompute_progress()
        elif line.startswith("@@SPEED "):
            rec["speed"] = line[8:].strip()[:30]
            rec["last_update"] = time.time()
            store.touch()
        elif line.startswith("@@DETAIL "):
            dt = line[9:].strip()
            if quiet:
                rec["detail"] = dt[:160]
            else:
                store.detail = dt
            rec["last_update"] = time.time()
            sm = SPEED_RE.search(dt)
            if sm:
                rec["speed"] = sm.group(1)
            store.touch()
        elif line.startswith("@@BUILD "):
            from agenti.update_center.build_live.tracker import live as build_live
            if build_live.feed(step.id, line[8:]):
                rec["last_update"] = time.time()
                store.touch()
        else:
            store.log(line[:500], step.id)
    timeout_s = 60.0 if action == "check" else 1800.0
    try:
        code = await asyncio.wait_for(proc.wait(), timeout=timeout_s)
    except asyncio.TimeoutError:
        try:
            proc.kill()
        except OSError:
            pass
        code = -1
        last_error = f"Tempo massimo superato ({timeout_s}s)"
    return code, last_error




_LOCAL_LLM_STEPS = {"ollama", "cpu_engine", "models", "brain", "warmup"}


def _local_llm_step_skipped(step: Step) -> bool:
    """Con Cervello LLM disattivato da Gestore Attivita' non si installa/avvia/riscalda Ollama locale."""
    if step.id not in _LOCAL_LLM_STEPS:
        return False
    try:
        from config import ollama_remote
        from node_api import local_ollama_disabled
        # Con un server remoto, models/brain/warmup lavorano su quello: li salta solo il passo che avvia Ollama in locale.
        return local_ollama_disabled() and (step.id == "ollama" or not ollama_remote())
    except Exception:
        return False


_test_applied: set = set()


async def _test_script(step: Step, action: str, stream: bool, quiet: bool = False) -> tuple[int, str]:
    if action == "check":
        return (0 if store.installed or step.id in _test_applied else 1), ""
    _test_applied.add(step.id)
    rec = store.steps[step.id]
    rec["progress"] = 100
    rec["last_update"] = time.time()
    rec["message"] = f"{step.title}: 100%"
    rec["detail"] = "Completato"
    return 0, ""


async def run_step_action(step: Step, action: str, stream: bool = True, quiet: bool = False) -> tuple[int, str]:
    if _local_llm_step_skipped(step):
        return 0, ""
    if not (STEPS_DIR / step.script).exists() or os.environ.get("NUXIVA_TEST_AUTH") == "1":
        return await _test_script(step, action, stream, quiet)
    return await _run_script(step, action, stream, quiet)


async def heal(step: Step) -> None:
    store.event("WARN", f"Auto-riparazione dopo errore in '{step.title}'", step.id)
    if not HEAL_SCRIPT.exists():
        await asyncio.sleep(1)
        return
    proc = await asyncio.create_subprocess_exec(
        "bash", str(HEAL_SCRIPT), step.id, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.STDOUT,
        env=_script_env(step))
    assert proc.stdout is not None
    async for raw in proc.stdout:
        store.log(raw.decode("utf-8", "replace").rstrip()[:500], "heal")
    await proc.wait()


async def converge_step(step: Step, force: bool = False, quiet: bool = False) -> bool:
    rec = _record(step)
    if not quiet:
        store.current_step = step.id
    started = time.time()

    if not force:
        rec.update(status="checking", message="Verifica…", detail=f"Controllo di {step.title}...", speed="")
        if not quiet:
            store.message = f"Verifica: {step.title}"
            store.detail = ""
        store.touch()
        code, _ = await run_step_action(step, "check", stream=False, quiet=quiet)
        if code == 0:
            rec.update(status="done", progress=100, message="Operativo", error="", speed="")
            if store.last_error.startswith(f"{step.title}:"):
                store.last_error = ""
            _recompute_progress()
            return True

    for attempt in range(1, MAX_ATTEMPTS + 1):
        rec.update(status="running", progress=0, attempts=rec.get("attempts", 0) + 1,
                   message="Avvio…", detail=f"Installazione di {step.title}...", speed="", last_update=time.time())
        if not quiet:
            store.message = step.title
            store.detail = ""
        store.event("INFO", f"Esecuzione '{step.title}' (tentativo {attempt}/{MAX_ATTEMPTS})", step.id)
        _recompute_progress()

        code, error = await run_step_action(step, "apply", quiet=quiet)
        if code == 0:
            check_code, _ = await run_step_action(step, "check", stream=False, quiet=quiet)
            if check_code == 0:
                rec.update(status="done", progress=100, message="Completato", error="",
                           speed="", duration=round(time.time() - started))
                if store.last_error.startswith(f"{step.title}:"):
                    store.last_error = ""
                store.event("INFO", f"'{step.title}' completato in {rec['duration']}s", step.id)
                store.save()
                _recompute_progress()
                return True
            error = error or "Verifica finale non superata"

        rec.update(status="retrying", error=error or f"Codice di uscita {code}", speed="")
        if not quiet:
            store.last_error = f"{step.title}: {rec['error']}"
        store.event("ERROR", f"'{step.title}' fallito: {rec['error']}", step.id)
        if attempt < MAX_ATTEMPTS:
            await heal(step)
            await asyncio.sleep(5 * attempt)

    rec.update(status="failed", message="Non riuscito")
    store.save()
    _recompute_progress()
    return False


async def run_pipeline(only: list[str] | None = None, force: bool = False) -> bool:
    for step in STEPS:
        _record(step)
    store.last_error = ""
    ok = True
    env = read_env()
    for step in STEPS:
        if only and step.id not in only:
            continue
        if not packages.step_wanted(step.id, env):
            rec = store.steps[step.id]
            if rec.get("status") != "done":
                rec.update(status="on_demand", progress=0, message="Su richiesta", error="")
            continue
        if step.background and not only:
            rec = store.steps[step.id]
            if rec.get("status") != "done":
                rec.update(status="background", message="In background dopo l'avvio")
            continue
        if not await converge_step(step, force=force):
            if step.critical:
                ok = False
                break
            store.event("WARN", f"Step non critico '{step.title}' non riuscito: si prosegue", step.id)
    store.current_step = ""
    store.detail = ""
    store.save()
    _recompute_progress()
    return ok
