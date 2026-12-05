"""Conversation threads, kept per person.

A thread is one line of discourse: a project, a topic, a chat about something. Each one keeps
its last exchanges word for word, a short diary written in the background (decisions, what was
done, what is still open) and the words that characterise it, so a request can be matched to
the right thread and answered with that thread's context, however many other topics came between.
"""
import hashlib
import re
import threading
import time
import uuid
from collections import Counter
from dataclasses import asdict, dataclass, field
from pathlib import Path

from config import STATE_DIR
from sealed import SealedFile

from agenti.mind import text as T

KEEP_TURNS = 12
MAX_THREADS = 200
MAX_KEYWORDS = 48
TITLE_MAX = 80
DIARY_MAX = 900
OPEN_MAX = 5
OWNER = re.compile(r"[^a-z0-9_-]+")


@dataclass
class Turn:
    text: str
    reply: str
    at: float


@dataclass
class Thread:
    id: str
    title: str
    created: float
    updated: float
    project: str = ""
    turns: list[Turn] = field(default_factory=list)
    keywords: dict[str, int] = field(default_factory=dict)
    diary: str = ""
    open: list[str] = field(default_factory=list)
    total: int = 0
    summarized: int = 0

    def add(self, text: str, reply: str, at: float) -> None:
        self.turns.append(Turn(text[:400], reply[:600], at))
        del self.turns[:-KEEP_TURNS]
        counts = Counter(self.keywords)
        counts.update(T.words(text))
        self.keywords = dict(counts.most_common(MAX_KEYWORDS))
        self.updated = at
        self.total += 1

    def pending(self) -> list[Turn]:
        fresh = self.total - self.summarized
        return self.turns[-fresh:] if fresh > 0 else []

    @classmethod
    def load(cls, raw: dict) -> "Thread":
        turns = [Turn(str(t[0])[:400], str(t[1])[:600], float(t[2])) for t in raw.get("turns", []) if len(t) == 3]
        return cls(id=str(raw["id"]), title=str(raw.get("title", ""))[:TITLE_MAX], created=float(raw.get("created", 0)),
                   updated=float(raw.get("updated", 0)), project=str(raw.get("project", ""))[:64], turns=turns[-KEEP_TURNS:],
                   keywords={str(k): int(v) for k, v in dict(raw.get("keywords", {})).items()},
                   diary=str(raw.get("diary", ""))[:DIARY_MAX], open=[str(o)[:200] for o in raw.get("open", [])][:OPEN_MAX],
                   total=int(raw.get("total", 0)), summarized=int(raw.get("summarized", 0)))

    def dump(self) -> dict:
        data = asdict(self)
        data["turns"] = [[t.text, t.reply, t.at] for t in self.turns]
        return data


def owner_key(owner: str) -> str:
    clean = OWNER.sub("-", (owner or "").lower()).strip("-")[:40]
    digest = hashlib.sha256((owner or "").encode("utf-8")).hexdigest()[:10]
    return f"{clean or 'anon'}-{digest}"


class ThreadStore:
    def __init__(self, directory: Path | None = None) -> None:
        self.directory = directory or STATE_DIR / "threads"
        self.lock = threading.RLock()
        self.cache: dict[str, dict[str, Thread]] = {}

    def _file(self, owner: str) -> SealedFile:
        self.directory.mkdir(parents=True, exist_ok=True, mode=0o700)
        return SealedFile(self.directory / f"{owner_key(owner)}.sealed", self.directory / "threads.key")

    def all(self, owner: str) -> dict[str, Thread]:
        with self.lock:
            if owner not in self.cache:
                raw = self._file(owner).load() or {}
                self.cache[owner] = {t["id"]: Thread.load(t) for t in raw.get("threads", []) if t.get("id")}
            return self.cache[owner]

    def get(self, owner: str, thread_id: str) -> Thread | None:
        return self.all(owner).get(thread_id)

    def latest(self, owner: str) -> Thread | None:
        threads = self.all(owner)
        return max(threads.values(), key=lambda t: t.updated) if threads else None

    def create(self, owner: str, title: str, project: str = "", now: float | None = None) -> Thread:
        now = time.time() if now is None else now
        thread = Thread(id=uuid.uuid4().hex[:12], title=title[:TITLE_MAX], created=now, updated=now, project=project)
        with self.lock:
            threads = self.all(owner)
            threads[thread.id] = thread
            for old in sorted(threads.values(), key=lambda t: t.updated)[:max(0, len(threads) - MAX_THREADS)]:
                threads.pop(old.id, None)
        return thread

    def save(self, owner: str) -> None:
        with self.lock:
            threads = self.all(owner)
            self._file(owner).save({"threads": [t.dump() for t in threads.values()]})

    def forget_all(self) -> int:
        with self.lock:
            self.cache.clear()
            files = list(self.directory.glob("*.sealed")) if self.directory.exists() else []
            for path in files:
                path.unlink(missing_ok=True)
            return len(files)

    def forget(self, owner: str) -> None:
        with self.lock:
            self.cache.pop(owner, None)
            self._file(owner).data_path.unlink(missing_ok=True)


store = ThreadStore()
