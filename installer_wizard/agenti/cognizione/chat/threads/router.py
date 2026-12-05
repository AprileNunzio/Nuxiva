"""Decides which thread a request belongs to.

The order mirrors what a person does: a project named in the request opens that project's
thread; "let's change topic" opens a new one; a follow-up right after the last exchange stays
where it is; otherwise the request goes to the thread it resembles most, or starts a new one.
"""
import re
import time
from dataclasses import dataclass

from agenti.mind import text as T

from .store import Thread, ThreadStore

FOLLOW_SECONDS = 5 * 60
MATCH = 0.34
FOLLOW_MATCH = 0.15
# Stems as mind.text.words makes them (six letters at most): words too common to name a project.
GENERIC = {"proget", "sito", "web", "pagina", "applic", "app", "nuovo", "nuova", "lavoro", "comple", "sistem", "project"}
NEW_TOPIC = re.compile(r"\b(?:cambiamo (?:argomento|discorso)|altra (?:cosa|domanda)|un'altra (?:cosa|domanda)|"
                       r"nuovo argomento|change (?:the )?(?:subject|topic)|another (?:thing|question)|"
                       r"cambiemos de tema|otra (?:cosa|pregunta)|changeons de sujet|autre (?:chose|question))\b", re.I)
RESUME = re.compile(r"\b(?:riprend\w*|torn\w* (?:a|al|alla|sul|sulla)|continu\w*|dove eravamo|a che punto|"
                    r"resume|back to|where were we|retom\w*|volvamos|reprenons|revenons)\b", re.I)
FOLLOW_UP = re.compile(r"^\s*(?:e |ed |ma |però |pero |invece |anche |allora |quindi |ok |sì |si |no |perch[eé] |"
                       r"and |but |so |also |y |pero |et |mais )", re.I)


@dataclass
class Project:
    id: str
    title: str
    status: str = ""
    percent: int = 0
    done: int = 0
    total: int = 0


def distinctive(title: str) -> set[str]:
    return {w for w in T.words(title) if w not in GENERIC}


def named_project(text: str, projects: list[Project]) -> Project | None:
    said = T.words(text)
    best, score = None, 0.0
    for project in projects:
        marks = distinctive(project.title)
        hits = len(marks & said)
        if hits and hits / len(marks) > score:
            best, score = project, hits / len(marks)
    return best


def similarity(text: str, thread: Thread) -> float:
    said = T.words(text)
    if not said or not thread.keywords:
        return 0.0
    marks = set(thread.keywords) | T.words(thread.title)
    return len(said & marks) / len(said)


def title_for(text: str) -> str:
    clean = " ".join(text.split())
    return clean[:60] + ("…" if len(clean) > 60 else "")


def route(store: ThreadStore, owner: str, text: str, projects: list[Project] | None = None,
          now: float | None = None) -> tuple[Thread, bool]:
    """Returns the thread for this request and whether it was just created."""
    now = time.time() if now is None else now
    threads = store.all(owner)
    latest = store.latest(owner)
    project = named_project(text, projects or [])
    if project is not None:
        for thread in threads.values():
            if thread.project == project.id:
                return thread, False
        return store.create(owner, project.title, project.id, now), True
    if NEW_TOPIC.search(text):
        return store.create(owner, title_for(NEW_TOPIC.sub("", text).strip(" ,.:;!?") or text), now=now), True
    recent = latest is not None and now - latest.updated <= FOLLOW_SECONDS
    # A follow-up: it links to what was just said, has no subject of its own ("perché?"), or shares it.
    if recent and (FOLLOW_UP.match(text) or not T.words(text) or similarity(text, latest) >= FOLLOW_MATCH):
        return latest, False
    scored = sorted(((similarity(text, t), t.updated, t) for t in threads.values()), key=lambda s: (s[0], s[1]), reverse=True)
    if scored and scored[0][0] >= MATCH:
        return scored[0][2], False
    if latest is not None and RESUME.search(text) and not T.words(RESUME.sub("", text)):
        return latest, False
    return store.create(owner, title_for(text), now=now), True
