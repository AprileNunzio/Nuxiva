import json
import re
import time
import unicodedata
from pathlib import Path

from config import STATE_DIR
from sealed import write_private

from agenti.serverops.keystore import keystore

ROOT = Path(STATE_DIR) / "serverops" / "playbooks"
PROFILES = ("server_linux", "server_windows", "trasporti_remoti", "web_deploy", "dns_tls", "database", "sicurezza_backup", "rete_router", "verifica_postdeploy")
MAX_PLAYBOOKS = 200
MAX_TOPIC = 400
MATCH_THRESHOLD = 0.34
TOKEN = re.compile(r"[a-z0-9]{3,}")


def _tokens(text: str) -> set[str]:
    flat = unicodedata.normalize("NFKD", text).encode("ascii", "ignore").decode().lower()
    return set(TOKEN.findall(flat))


def _slug(topic: str) -> str:
    return "-".join(sorted(_tokens(topic))[:6])[:60] or "playbook"


def similarity(a: str, b: str) -> float:
    left, right = _tokens(a), _tokens(b)
    return len(left & right) / len(left | right) if left and right else 0.0


def clean_topic(topic: str) -> str:
    text = keystore.redact(str(topic or ""))
    return re.sub(r"\s+", " ", re.sub(r"[\x00-\x1f\x7f]", " ", text)).strip()[:MAX_TOPIC]


def _load() -> list[dict]:
    rows = []
    for path in sorted(ROOT.glob("*.json")) if ROOT.exists() else []:
        try:
            rows.append(json.loads(path.read_text(encoding="utf-8")))
        except (OSError, ValueError):
            continue
    return rows


def playbooks() -> list[dict]:
    return [{"id": r["id"], "topic": r["topic"], "profile": r["profile"], "status": r["status"], "learned_at": r["learned_at"], "uses": r.get("uses", 0)} for r in _load()]


def find(topic: str) -> dict | None:
    best, score = None, 0.0
    for row in _load():
        found = similarity(clean_topic(topic), row["topic"])
        if found > score:
            best, score = row, found
    return best if best is not None and score >= MATCH_THRESHOLD else None


def _save(row: dict) -> None:
    ROOT.mkdir(parents=True, exist_ok=True)
    if len(list(ROOT.glob("*.json"))) >= MAX_PLAYBOOKS and not (ROOT / f"{row['id']}.json").exists():
        oldest = min(ROOT.glob("*.json"), key=lambda p: p.stat().st_mtime)
        oldest.unlink()
    write_private(ROOT / f"{row['id']}.json", json.dumps(row, ensure_ascii=False).encode("utf-8"))


async def study(topic: str, profile: str = "server_linux", think=None, force: bool = False) -> dict:
    from agenti.consulenza import runner, service

    cleaned = clean_topic(topic)
    if len(cleaned) < 4:
        raise ValueError("remote.invalid.topic")
    if profile not in PROFILES:
        raise ValueError("remote.invalid.profile")
    known = None if force else find(cleaned)
    if known is not None:
        known["uses"] = known.get("uses", 0) + 1
        _save(known)
        return {"origin": "known", **known}
    advice = await service.advise(profile, cleaned, think or runner.think)
    row = {"id": _slug(cleaned), "topic": cleaned, "profile": profile, "status": advice["status"], "learned_at": time.time(), "uses": 0,
           "deliverable": advice["deliverable"], "claims": advice["claims"], "sources": advice["sources"], "assumptions": advice["assumptions"],
           "missing_data": advice["missing_data"], "needs_human": advice["needs_human"], "files": advice["files"], "review_required": True}
    _save(row)
    return {"origin": "studied", **row}


def ask_team(question: str, sender: str = "serverops") -> dict:
    from agenti.team.board import board

    text = clean_topic(question)
    if len(text) < 4:
        raise ValueError("remote.invalid.topic")
    board.post(sender, "ceo", text, "richiesta")
    return {"status": "asked", "to": "ceo"}
