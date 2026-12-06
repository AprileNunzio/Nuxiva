import re
import unicodedata
from functools import lru_cache

from tasks import background

from agenti.agency import board, cad_pipeline, service
from agenti.agency.client import AgencyRejected, AgencyUnavailable
from agenti.agency.presence import intent
from agenti.agency.words import LANGUAGES, word

FACE = {"mode": "face"}
TEXT_LIMIT = 2000
ORDER = (("explain", "open", "show", "close", "status"), ("start", "build"))
ACTIVE = ("planning", "running", "waiting_user", "paused")


@lru_cache(maxsize=len(LANGUAGES) * 8)
def pattern(lang: str, key: str) -> re.Pattern:
    return re.compile(word(lang, "commands", key), re.I)


def recognizes(text: str) -> bool:
    return isinstance(text, str) and len(text) <= TEXT_LIMIT and detect(text) is not None


def detect(text: str) -> tuple[str, str, re.Match] | None:
    for keys in ORDER:
        for lang in LANGUAGES:
            for key in keys:
                match = pattern(lang, key).search(text)
                if match:
                    return lang, key, match
    return None


def _plain(text: str) -> str:
    return unicodedata.normalize("NFKD", text.lower()).encode("ascii", "ignore").decode()


def best(cards: list[dict], name: str) -> dict | None:
    words = [w for w in re.findall(r"[a-z0-9]+", _plain(name)) if len(w) > 2]
    scored = [
        ((sum(w in _plain(c["title"]) for w in words),
          int((c.get("counts") or {}).get("done") or 0),
          int(c.get("percent") or 0),
          int(c.get("created_at_ms") or 0)), c)
        for c in cards
    ]
    top = max(scored, key=lambda pair: pair[0], default=((0, 0, 0, 0), None))
    return top[1] if top[0][0] > 0 else None


async def status(lang: str, cards: list[dict]) -> str:
    active = [c for c in cards if c["status"] in ACTIVE]
    if not active:
        return word(lang, "replies", "none")
    items = "; ".join(word(lang, "replies", "item").format(title=c["title"], percent=c["percent"], done=c["counts"]["done"],
                                                           total=c["counts"]["total"]) for c in active[:6])
    return word(lang, "replies", "list").format(items=items)


def _query_name(match: re.Match) -> str:
    groups = match.groupdict()
    return str(groups.get("name") or groups.get("name2") or groups.get("name3") or "").strip()


async def _open_with_3d(project: dict, lang: str, explain: bool) -> tuple[str, dict | None]:
    intent.push("project", project["id"])
    try:
        detail = await service.detail(project["id"])
    except (AgencyUnavailable, AgencyRejected, KeyError):
        detail = {}
    folder = str((detail.get("project") or {}).get("workspace") or detail.get("folder") or "")
    scene, _ = cad_pipeline.load_project_scene(folder) if folder else (None, None)
    if scene is not None:
        holo = cad_pipeline.project_live(project["title"], scene, mode="anatomy" if explain else "realistic", explode=explain)
        if explain:
            return cad_pipeline.explain_scene(project["title"], scene, lang), holo
        return word(lang, "replies", "opened").format(title=project["title"]), holo
    if explain:
        summary = str((detail.get("blueprint") or {}).get("summary") or "")[:240]
        if folder:
            background(cad_pipeline.build_progressive(folder, project["title"], lang=lang, detail_level=2, live=True))
        return word(lang, "replies", "explaining_cad").format(title=project["title"], summary=summary), None
    return word(lang, "replies", "opened").format(title=project["title"]), None


async def view(lang: str, key: str, match: re.Match) -> tuple[str, dict | None]:
    if key == "close":
        intent.push("close")
        return word(lang, "replies", "closed"), None
    cards = (await board.overview())["projects"]
    if key == "status":
        return await status(lang, cards), None
    if key == "show":
        intent.push("galaxy")
        return word(lang, "replies", "shown"), None
    project = best(cards, _query_name(match))
    if project is None:
        intent.push("galaxy")
        return word(lang, "replies", "not_found"), None
    return await _open_with_3d(project, lang, explain=(key == "explain"))


async def answer(text: str) -> tuple[str, dict]:
    if not isinstance(text, str) or len(text) > TEXT_LIMIT:
        raise LookupError("agency")
    found = detect(text)
    if found is None:
        raise LookupError("agency")
    lang, key, match = found
    if key in ("start", "build"):
        if len(text.strip()) < service.GOAL_MIN:
            return word(lang, "replies", "short"), FACE
        background(service.launch(text.strip(), lang))
        return word(lang, "replies", "started"), {**FACE, "agency": intent.push("galaxy")}
    before = intent.current()
    try:
        speech, holo = await view(lang, key, match)
    except (AgencyUnavailable, AgencyRejected):
        return word(lang, "replies", "offline"), FACE
    after = intent.current()
    ui = dict(FACE)
    if after and after != before:
        ui["agency"] = after
    if holo is not None:
        ui["holo"] = holo
    return speech, ui
