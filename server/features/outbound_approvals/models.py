import hashlib
import json
from datetime import datetime
from enum import Enum
from typing import Any, Dict, Optional

from pydantic import BaseModel, ConfigDict, Field, field_validator

MAX_PAYLOAD_BYTES = 32 * 1024
MAX_TARGET = 256
MAX_SUMMARY = 512


class Channel(str, Enum):
    TELEGRAM = "telegram"
    EMAIL = "email"
    CALENDAR = "calendar"
    SHEETS = "sheets"
    SOCIAL_POST = "social_post"
    SITE_PUBLISH = "site_publish"


class Status(str, Enum):
    PENDING = "pending"
    APPROVED = "approved"
    REJECTED = "rejected"
    EXECUTING = "executing"
    EXECUTED = "executed"
    FAILED = "failed"
    EXPIRED = "expired"


def canonical(value: Any) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def payload_digest(payload: Dict[str, Any]) -> str:
    return hashlib.sha256(canonical(payload)).hexdigest()


class OutboundRequest(BaseModel):
    model_config = ConfigDict(extra="forbid", frozen=True)

    channel: Channel
    target: str = Field(min_length=1, max_length=MAX_TARGET)
    summary: str = Field(min_length=1, max_length=MAX_SUMMARY)
    payload: Dict[str, Any]
    requested_by: str = Field(default="assistant", max_length=64)

    @field_validator("payload")
    @classmethod
    def _bounded(cls, payload: Dict[str, Any]) -> Dict[str, Any]:
        if len(canonical(payload)) > MAX_PAYLOAD_BYTES:
            raise ValueError("payload_too_large")
        return payload


class OutboundItem(OutboundRequest):
    model_config = ConfigDict(extra="forbid", frozen=True)

    id: str = Field(pattern=r"^[0-9a-f]{32}$")
    payload_sha256: str = Field(pattern=r"^[0-9a-f]{64}$")
    status: Status = Status.PENDING
    created_at: datetime
    expires_at: datetime
    decided_by: Optional[str] = None
    decided_at: Optional[datetime] = None
    executed_at: Optional[datetime] = None
    result: Optional[Dict[str, Any]] = None
    seal: str = Field(default="", pattern=r"^([0-9a-f]{64})?$")

    def body(self) -> bytes:
        return canonical(self.model_dump(mode="json", exclude={"seal"}))


class Decision(BaseModel):
    model_config = ConfigDict(extra="forbid", frozen=True)

    approve: bool
