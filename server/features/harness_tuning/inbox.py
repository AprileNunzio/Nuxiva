import json
import os
import re
from dataclasses import dataclass

from pydantic import ValidationError

from server.features.harness_tuning.models import SubmissionBatch
from server.features.harness_tuning.queue_store import ApprovalQueue, QueueFullError

MAX_FILES_PER_RUN = 64
MAX_FILE_BYTES = 256 * 1024
_NAME = re.compile(r"^[0-9a-f]{32}\.json$")


@dataclass(frozen=True)
class IngestResult:
    accepted: int
    rejected: int
    deferred: int


def _prepare(root: str) -> tuple[str, str]:
    processed = os.path.join(root, "processed")
    rejected = os.path.join(root, "rejected")
    for directory in (root, processed, rejected):
        os.makedirs(directory, mode=0o700, exist_ok=True)
    return processed, rejected


def _read(path: str) -> bytes | None:
    try:
        descriptor = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
    except OSError:
        return None
    try:
        with os.fdopen(descriptor, "rb") as handle:
            data = handle.read(MAX_FILE_BYTES + 1)
    except OSError:
        return None
    return data if len(data) <= MAX_FILE_BYTES else None


def ingest(queue: ApprovalQueue, root: str) -> IngestResult:
    processed, rejected = _prepare(root)
    accepted = rejected_count = deferred = 0
    with os.scandir(root) as entries:
        names = sorted(
            entry.name
            for entry in entries
            if _NAME.match(entry.name) and entry.is_file(follow_symlinks=False)
        )[:MAX_FILES_PER_RUN]
    for position, name in enumerate(names):
        source = os.path.join(root, name)
        data = _read(source)
        batch = None
        if data is not None:
            try:
                batch = SubmissionBatch.model_validate(json.loads(data))
            except (ValueError, ValidationError):
                batch = None
        if batch is None:
            os.replace(source, os.path.join(rejected, name))
            rejected_count += 1
            continue
        try:
            created = queue.submit(list(batch.items))
        except QueueFullError:
            deferred = len(names) - position
            break
        os.replace(source, os.path.join(processed, name))
        accepted += len(created)
    return IngestResult(accepted=accepted, rejected=rejected_count, deferred=deferred)
