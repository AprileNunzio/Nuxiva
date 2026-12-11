import hashlib
import hmac
import json
import os
import tempfile
import threading
import uuid
from datetime import datetime, timedelta, timezone
from typing import Callable, Dict, List, Optional

from pydantic import ValidationError

from server.features.outbound_approvals.models import (
    OutboundItem,
    OutboundRequest,
    Status,
    payload_digest,
)

MAX_ITEMS = 500
MAX_FILE_BYTES = 24 * 1024 * 1024
DEFAULT_TTL = timedelta(hours=24)
WEAK_KEY = "0" * 64
FINAL = {Status.REJECTED, Status.EXECUTED, Status.FAILED, Status.EXPIRED}


class QueueError(Exception):
    pass


class QueueFullError(QueueError):
    pass


class ItemNotFoundError(QueueError):
    pass


class InvalidTransitionError(QueueError):
    pass


class TamperedError(QueueError):
    pass


def _now() -> datetime:
    return datetime.now(timezone.utc)


class OutboundQueue:
    def __init__(
        self,
        path: str,
        key_provider: Callable[[], str],
        clock: Callable[[], datetime] = _now,
        ttl: timedelta = DEFAULT_TTL,
    ) -> None:
        self._path = path
        self._key_provider = key_provider
        self._clock = clock
        self._ttl = ttl
        self._lock = threading.RLock()

    def _key(self) -> bytes:
        secret = self._key_provider() or ""
        if len(secret) < 32 or secret == WEAK_KEY:
            raise QueueError("server secret is not configured")
        return hmac.new(secret.encode("utf-8"), b"nuxiva-outbound-approvals-v1", hashlib.sha256).digest()

    def _seal(self, item: OutboundItem) -> OutboundItem:
        signature = hmac.new(self._key(), item.body(), hashlib.sha256).hexdigest()
        return item.model_copy(update={"seal": signature})

    def _verify(self, item: OutboundItem) -> None:
        expected = hmac.new(self._key(), item.body(), hashlib.sha256).hexdigest()
        if not hmac.compare_digest(expected, item.seal) or payload_digest(item.payload) != item.payload_sha256:
            raise TamperedError(item.id)

    def _load(self) -> List[OutboundItem]:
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
            items = [OutboundItem.model_validate(entry) for entry in raw]
        except ValidationError as exc:
            raise QueueError("queue file malformed") from exc
        for item in items:
            self._verify(item)
        return items

    def _save(self, items: List[OutboundItem]) -> None:
        directory = os.path.dirname(self._path) or "."
        os.makedirs(directory, mode=0o700, exist_ok=True)
        payload = json.dumps([item.model_dump(mode="json") for item in items], ensure_ascii=False)
        descriptor, temporary = tempfile.mkstemp(dir=directory, prefix=".outbound-")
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

    def _expire(self, items: List[OutboundItem]) -> bool:
        now = self._clock()
        changed = False
        for index, item in enumerate(items):
            if item.status in (Status.PENDING, Status.APPROVED) and item.expires_at <= now:
                items[index] = self._seal(item.model_copy(update={"status": Status.EXPIRED}))
                changed = True
        return changed

    def _update(self, item_id: str, change: Callable[[OutboundItem], Dict]) -> OutboundItem:
        with self._lock:
            items = self._load()
            self._expire(items)
            for index, item in enumerate(items):
                if item.id == item_id:
                    updated = self._seal(item.model_copy(update=change(item)))
                    items[index] = updated
                    self._save(items)
                    return updated
        raise ItemNotFoundError(item_id)

    def submit(self, request: OutboundRequest) -> OutboundItem:
        with self._lock:
            items = self._load()
            self._expire(items)
            if len(items) >= MAX_ITEMS:
                finished = [i for i, item in enumerate(items) if item.status in FINAL]
                if not finished:
                    raise QueueFullError("outbound queue is full")
                items.pop(finished[0])
            now = self._clock()
            item = self._seal(
                OutboundItem(
                    **request.model_dump(),
                    id=uuid.uuid4().hex,
                    payload_sha256=payload_digest(request.payload),
                    created_at=now,
                    expires_at=now + self._ttl,
                )
            )
            self._save(items + [item])
            return item

    def list(self, status: Optional[Status] = None) -> List[OutboundItem]:
        with self._lock:
            items = self._load()
            if self._expire(items):
                self._save(items)
        return [item for item in items if status is None or item.status is status]

    def get(self, item_id: str) -> OutboundItem:
        for item in self.list():
            if item.id == item_id:
                return item
        raise ItemNotFoundError(item_id)

    def decide(self, item_id: str, approve: bool, user_id: str) -> OutboundItem:
        def change(item: OutboundItem) -> Dict:
            if item.status is not Status.PENDING:
                raise InvalidTransitionError(item.status.value)
            status = Status.APPROVED if approve else Status.REJECTED
            return {"status": status, "decided_by": user_id, "decided_at": self._clock()}

        return self._update(item_id, change)

    def claim(self, item_id: str) -> OutboundItem:
        def change(item: OutboundItem) -> Dict:
            if item.status is not Status.APPROVED:
                raise InvalidTransitionError(item.status.value)
            return {"status": Status.EXECUTING}

        return self._update(item_id, change)

    def finish(self, item_id: str, succeeded: bool, result: Dict) -> OutboundItem:
        def change(item: OutboundItem) -> Dict:
            if item.status is not Status.EXECUTING:
                raise InvalidTransitionError(item.status.value)
            status = Status.EXECUTED if succeeded else Status.FAILED
            return {"status": status, "executed_at": self._clock(), "result": result}

        return self._update(item_id, change)
