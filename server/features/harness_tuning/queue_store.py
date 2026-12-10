import json
import os
import tempfile
import threading
import uuid
from datetime import datetime, timezone
from typing import Callable, Optional

from pydantic import ValidationError

from server.features.harness_tuning.models import PendingItem, Status, Submission

MAX_ITEMS = 500
MAX_FILE_BYTES = 8 * 1024 * 1024


class QueueError(Exception):
    pass


class QueueFullError(QueueError):
    pass


class ItemNotFoundError(QueueError):
    pass


class AlreadyDecidedError(QueueError):
    pass


def _now() -> datetime:
    return datetime.now(timezone.utc)


class ApprovalQueue:
    def __init__(self, path: str, clock: Callable[[], datetime] = _now) -> None:
        self._path = path
        self._clock = clock
        self._lock = threading.RLock()

    def _load(self) -> list[PendingItem]:
        try:
            if os.path.getsize(self._path) > MAX_FILE_BYTES:
                raise QueueError("queue file too large")
            with open(self._path, "r", encoding="utf-8") as handle:
                raw = json.load(handle)
        except FileNotFoundError:
            return []
        except (OSError, json.JSONDecodeError) as exc:
            raise QueueError("queue file unreadable") from exc
        if not isinstance(raw, list):
            raise QueueError("queue file malformed")
        try:
            return [PendingItem.model_validate(entry) for entry in raw]
        except ValidationError as exc:
            raise QueueError("queue file malformed") from exc

    def _save(self, items: list[PendingItem]) -> None:
        directory = os.path.dirname(self._path) or "."
        os.makedirs(directory, mode=0o700, exist_ok=True)
        payload = json.dumps([item.model_dump(mode="json") for item in items], ensure_ascii=False)
        descriptor, temporary = tempfile.mkstemp(dir=directory, prefix=".queue-")
        try:
            with os.fdopen(descriptor, "w", encoding="utf-8") as handle:
                handle.write(payload)
                handle.flush()
                os.fsync(handle.fileno())
            os.chmod(temporary, 0o600)
            os.replace(temporary, self._path)
        except BaseException:
            try:
                os.unlink(temporary)
            except OSError:
                pass
            raise

    def submit(self, submissions: list[Submission]) -> list[PendingItem]:
        with self._lock:
            items = self._load()
            overflow = len(items) + len(submissions) - MAX_ITEMS
            if overflow > 0:
                decided = [i for i, item in enumerate(items) if item.status is not Status.PENDING]
                if len(decided) < overflow:
                    raise QueueFullError("approval queue is full")
                drop = set(decided[:overflow])
                items = [item for i, item in enumerate(items) if i not in drop]
            created = [
                PendingItem(
                    **submission.model_dump(),
                    id=uuid.uuid4().hex,
                    created_at=self._clock(),
                )
                for submission in submissions
            ]
            self._save(items + created)
            return created

    def list(self, status: Optional[Status] = None) -> list[PendingItem]:
        with self._lock:
            items = self._load()
        return [item for item in items if status is None or item.status is status]

    def decide(self, item_id: str, approve: bool, user_id: str) -> PendingItem:
        with self._lock:
            items = self._load()
            for index, item in enumerate(items):
                if item.id != item_id:
                    continue
                if item.status is not Status.PENDING:
                    raise AlreadyDecidedError(item_id)
                updated = item.model_copy(
                    update={
                        "status": Status.APPROVED if approve else Status.REJECTED,
                        "decided_by": user_id,
                        "decided_at": self._clock(),
                    }
                )
                items[index] = updated
                self._save(items)
                return updated
        raise ItemNotFoundError(item_id)
