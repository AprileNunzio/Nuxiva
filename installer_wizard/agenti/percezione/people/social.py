import asyncio
import json
import logging
import os
import re
import time
from datetime import date, datetime

import httpx

from config import STATE_DIR, env_get
from agenti.people import people
from tasks import background

log = logging.getLogger("nuxiva.social")

STATS_FILE = STATE_DIR / "social_stats.json"
NETWORKS = {
    "github": {"ttl": 300, "token": "NUXIVA_GITHUB_TOKEN", "need_key": False, "target": re.compile(r"^[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})/[A-Za-z0-9._-]{1,100}$")},
    "facebook": {"ttl": 900, "token": "NUXIVA_FACEBOOK_TOKEN", "need_key": True, "target": re.compile(r"^[0-9]{5,25}$")},
    "instagram": {"ttl": 900, "token": "NUXIVA_INSTAGRAM_TOKEN", "need_key": True, "target": re.compile(r"^[0-9]{5,25}$")},
    "x": {"ttl": 900, "token": "NUXIVA_X_TOKEN", "need_key": True, "target": re.compile(r"^[A-Za-z0-9_]{1,15}$")},
}
GRAPH_VERSION = "v21.0"
MAX_ACCOUNTS = 8
MAX_ENTRIES = 256
MAX_BACKOFF = 3600
MILESTONES = (10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10000, 25000, 50000, 100000, 250000, 500000, 1000000)
GAIN_EVERY = 1200
RECAP_EVERY = 4 * 3600
QUIET = re.compile(r"^\s*(\d{1,2}):(\d{2})\s*-\s*(\d{1,2}):(\d{2})\s*$")
TIMEOUT = httpx.Timeout(10.0, connect=5.0)
MAX_BODY = 262144
USER_AGENT = "Nuxiva-Social/1.0"

_entries: dict[str, dict] = {}
_inflight: set[str] = set()
_loaded = False
_lock = asyncio.Lock()


def clean_target(network: str, raw) -> str:
    spec = NETWORKS.get(network)
    value = str(raw or "").strip().removeprefix("https://github.com/").removeprefix("@").strip("/")
    if network == "github":
        value = value.removesuffix(".git")
    return value if spec and spec["target"].fullmatch(value) else ""


def _key(network: str, target: str) -> str:
    return f"{network}:{target.lower()}"


def _load() -> None:
    global _loaded
    if _loaded:
        return
    _loaded = True
    try:
        data = json.loads(STATS_FILE.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return
    if not isinstance(data, dict):
        return
    for key, item in list(data.items())[:MAX_ENTRIES]:
        net, _, target = str(key).partition(":")
        if net in NETWORKS and isinstance(item, dict) and clean_target(net, target):
            _entries[key] = {"value": _int(item.get("value")), "extra": _extra(item.get("extra")), "label": str(item.get("label") or "")[:80],
                             "at": _num(item.get("at")), "day": str(item.get("day") or "")[:10], "base": _int(item.get("base")), "told": _int(item.get("told")),
                             "state": "ok" if item.get("value") is not None else "loading", "next": 0.0, "fails": 0, "etag": ""}


def _save() -> None:
    payload = {k: {f: v[f] for f in ("value", "extra", "label", "at", "day", "base", "told")} for k, v in _entries.items() if v.get("value") is not None}
    tmp = STATS_FILE.with_suffix(".tmp")
    try:
        STATS_FILE.parent.mkdir(parents=True, exist_ok=True)
        fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump(payload, handle, ensure_ascii=False)
        tmp.replace(STATS_FILE)
    except OSError:
        log.warning("Statistiche social non salvate")


def _int(value) -> int | None:
    return value if isinstance(value, int) and not isinstance(value, bool) and 0 <= value < 10**12 else None


def _num(value) -> float:
    return float(value) if isinstance(value, (int, float)) and not isinstance(value, bool) and value > 0 else 0.0


def _extra(value) -> dict:
    if not isinstance(value, dict):
        return {}
    return {k: _int(value.get(k)) for k in ("forks", "watchers", "issues", "following", "posts") if _int(value.get(k)) is not None}


def _entry(key: str) -> dict:
    if key not in _entries:
        if len(_entries) >= MAX_ENTRIES:
            oldest = min(_entries, key=lambda k: _entries[k]["at"])
            _entries.pop(oldest, None)
        _entries[key] = {"value": None, "extra": {}, "label": "", "at": 0.0, "day": "", "base": None, "told": None, "state": "loading", "next": 0.0, "fails": 0, "etag": ""}
    return _entries[key]


def _request(network: str, target: str, token: str, etag: str) -> tuple[str, dict | None]:
    headers = {"User-Agent": USER_AGENT, "Accept": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    if network == "github":
        url = f"https://api.github.com/repos/{target}"
        headers["Accept"] = "application/vnd.github+json"
        headers["X-GitHub-Api-Version"] = "2022-11-28"
        if etag:
            headers["If-None-Match"] = etag
        return url, headers
    if network == "facebook":
        return f"https://graph.facebook.com/{GRAPH_VERSION}/{target}?fields=name,followers_count,fan_count", headers
    if network == "instagram":
        return f"https://graph.facebook.com/{GRAPH_VERSION}/{target}?fields=username,followers_count,follows_count,media_count", headers
    return f"https://api.x.com/2/users/by/username/{target}?user.fields=public_metrics", headers


def _parse(network: str, body: dict) -> tuple[int | None, str, dict]:
    if network == "github":
        return _int(body.get("stargazers_count")), str(body.get("full_name") or "")[:80], _extra({"forks": body.get("forks_count"), "watchers": body.get("subscribers_count"), "issues": body.get("open_issues_count")})
    if network == "facebook":
        count = _int(body.get("followers_count"))
        return (count if count is not None else _int(body.get("fan_count"))), str(body.get("name") or "")[:80], {}
    if network == "instagram":
        return _int(body.get("followers_count")), str(body.get("username") or "")[:80], _extra({"following": body.get("follows_count"), "posts": body.get("media_count")})
    data = body.get("data") if isinstance(body.get("data"), dict) else {}
    metrics = data.get("public_metrics") if isinstance(data.get("public_metrics"), dict) else {}
    return _int(metrics.get("followers_count")), str(data.get("username") or "")[:80], _extra({"following": metrics.get("following_count"), "posts": metrics.get("tweet_count")})


def _backoff(entry: dict, now: float, wait: float = 0.0) -> None:
    entry["fails"] = min(entry["fails"] + 1, 10)
    entry["next"] = now + max(wait, min(MAX_BACKOFF, 60 * 2 ** entry["fails"]))


def _rate_wait(response: httpx.Response, now: float) -> float:
    retry = response.headers.get("retry-after", "")
    if retry.isdigit():
        return min(float(retry), MAX_BACKOFF)
    reset = response.headers.get("x-ratelimit-reset", "")
    if reset.isdigit():
        return min(max(float(reset) - now, 60.0), MAX_BACKOFF)
    return 900.0


async def _fetch(key: str, network: str, target: str) -> None:
    entry = _entry(key)
    now = time.time()
    token = env_get(NETWORKS[network]["token"]).strip()
    if NETWORKS[network]["need_key"] and not token:
        entry.update(state="needs_key", next=now + 60)
        return
    url, headers = _request(network, target, token, entry["etag"] if entry["value"] is not None else "")
    try:
        async with httpx.AsyncClient(timeout=TIMEOUT, follow_redirects=False) as client:
            response = await client.get(url, headers=headers)
    except httpx.HTTPError:
        entry.update(state="error" if entry["value"] is None else "stale")
        _backoff(entry, now)
        return
    if response.status_code == 304:
        entry.update(state="ok", at=now, next=now + NETWORKS[network]["ttl"], fails=0)
        return
    if response.status_code in (401, 403, 429):
        limited = response.status_code == 429 or response.headers.get("x-ratelimit-remaining") == "0"
        entry.update(state="limited" if limited else "denied")
        _backoff(entry, now, _rate_wait(response, now) if limited else 600.0)
        return
    if response.status_code == 404:
        entry.update(state="missing")
        _backoff(entry, now, 1800.0)
        return
    if response.status_code != 200 or len(response.content) > MAX_BODY:
        entry.update(state="error" if entry["value"] is None else "stale")
        _backoff(entry, now)
        return
    try:
        value, label, extra = _parse(network, response.json())
    except ValueError:
        value, label, extra = None, "", {}
    if value is None:
        entry.update(state="denied" if network != "github" else "error")
        _backoff(entry, now)
        return
    today = date.today().isoformat()
    if entry["day"] != today:
        entry.update(day=today, base=entry["value"] if entry["value"] is not None else value)
    entry.update(value=value, label=label or entry["label"], extra=extra, at=now, state="ok", fails=0,
                 next=now + NETWORKS[network]["ttl"], etag=response.headers.get("etag", "") if network == "github" else "")
    _save()


async def _refresh(key: str, network: str, target: str) -> None:
    try:
        async with _lock:
            await _fetch(key, network, target)
    except Exception:
        log.exception("Aggiornamento social %s", network)
    finally:
        _inflight.discard(key)


def accounts(profile: dict) -> list[dict]:
    out, seen = [], set()
    for row in (profile.get("social_accounts") or [])[:MAX_ACCOUNTS * 2]:
        if not isinstance(row, dict) or row.get("paused") is True:
            continue
        network = str(row.get("network") or "")
        target = clean_target(network, row.get("target"))
        key = _key(network, target) if target else ""
        if key and key not in seen:
            seen.add(key)
            out.append({"network": network, "target": target, "key": key})
    return out[:MAX_ACCOUNTS]


def snapshot(slug: str, now: float | None = None) -> list[dict]:
    now = time.time() if now is None else now
    profile = people.load(slug) if slug else None
    if not profile or not profile.get("social_enabled"):
        return []
    _load()
    rows = []
    for acc in accounts(profile):
        entry = _entry(acc["key"])
        if now >= entry["next"] and acc["key"] not in _inflight:
            _inflight.add(acc["key"])
            background(_refresh(acc["key"], acc["network"], acc["target"]))
        gain = entry["value"] - entry["base"] if entry["value"] is not None and entry["base"] is not None and entry["day"] == date.today().isoformat() else None
        rows.append({"network": acc["network"], "target": acc["target"], "label": entry["label"] or acc["target"], "value": entry["value"],
                     "gain": gain, "extra": entry["extra"], "state": entry["state"], "at": entry["at"] or None})
    return rows


_talk_at: dict[str, float] = {}
_serial = 0


def _quiet(spec, now: float) -> bool:
    match = QUIET.match(str(spec or ""))
    if not match:
        return False
    a, b, c, d = (int(x) for x in match.groups())
    if a > 23 or c > 23 or b > 59 or d > 59:
        return False
    start, end, cur = a * 60 + b, c * 60 + d, datetime.fromtimestamp(now).hour * 60 + datetime.fromtimestamp(now).minute
    if start == end:
        return False
    return start <= cur < end if start < end else cur >= start or cur < end


def _event(kind: str, row: dict, n: int, gain: int | None, now: float) -> dict:
    global _serial
    _serial += 1
    return {"id": f"{int(now)}-{_serial}", "kind": kind, "network": row["network"], "label": row["label"][:60], "n": n, "gain": gain}


def talk(slug: str, rows: list[dict], now: float | None = None) -> dict | None:
    now = time.time() if now is None else now
    profile = people.load(slug) if slug else None
    if not profile or profile.get("social_quiet") or _quiet(profile.get("quiet_hours"), now):
        for row in rows:
            entry = _entries.get(_key(row["network"], row["target"]))
            if entry and entry["value"] is not None:
                entry["told"] = entry["value"]
        return None
    live = [r for r in rows if r["value"] is not None and r["state"] in ("ok", "stale")]
    milestones, gains = [], []
    for row in live:
        entry = _entries[_key(row["network"], row["target"])]
        told, value = entry["told"], row["value"]
        if told is None or value < told:
            entry["told"] = value
            continue
        crossed = [m for m in MILESTONES if told < m <= value]
        if crossed:
            milestones.append((max(crossed), row, entry, value - told))
        elif value > told and now - _talk_at.get(slug, 0.0) >= GAIN_EVERY:
            gains.append((value - told, row, entry))
    if milestones:
        n, row, entry, gain = max(milestones, key=lambda m: m[0])
        entry["told"] = row["value"]
        _talk_at[slug] = now
        return _event("milestone", row, n, gain, now)
    if gains:
        gain, row, entry = max(gains, key=lambda g: g[0])
        entry["told"] = row["value"]
        _talk_at[slug] = now
        return _event("gain", row, row["value"], gain, now)
    if live and now - _talk_at.get(slug, 0.0) >= RECAP_EVERY:
        row = max(live, key=lambda r: r["gain"] or 0)
        _talk_at[slug] = now
        return _event("recap_gain" if (row["gain"] or 0) > 0 else "recap_flat", row, row["value"], row["gain"], now)
    return None
