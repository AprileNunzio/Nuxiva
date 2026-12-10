from datetime import datetime
from enum import Enum
from typing import Annotated, Literal, Optional

from pydantic import BaseModel, ConfigDict, Field, StringConstraints, model_validator

from server.features.harness_tuning.screening import screen_text

Identifier = Annotated[str, StringConstraints(pattern=r"^[a-z0-9][a-z0-9._-]{0,63}$")]

MAX_CONTENT = 16 * 1024
MAX_RATIONALE = 1024
MAX_BATCH = 16


class Component(str, Enum):
    SYSTEM_PROMPT = "system_prompt"
    GUARDRAILS = "guardrails"
    MEMORY = "memory"
    TOOL_GUIDANCE = "tool_guidance"
    SUBAGENTS = "subagents"
    SKILLS = "skills"
    SCRIPTS = "scripts"
    PLUGINS = "plugins"


class Status(str, Enum):
    PENDING = "pending"
    APPROVED = "approved"
    REJECTED = "rejected"


class Submission(BaseModel):
    model_config = ConfigDict(extra="forbid", frozen=True)

    domain: Identifier
    component: Component
    name: Identifier
    op: Literal["set", "remove"]
    content: Optional[str] = Field(default=None, max_length=MAX_CONTENT)
    rationale: str = Field(default="", max_length=MAX_RATIONALE)

    @model_validator(mode="after")
    def _consistent(self) -> "Submission":
        if self.op == "set":
            if self.content is None or not self.content.strip():
                raise ValueError("content_required")
            screen_text(self.content)
        elif self.content is not None:
            raise ValueError("content_forbidden")
        screen_text(self.rationale)
        return self


class SubmissionBatch(BaseModel):
    model_config = ConfigDict(extra="forbid", frozen=True)

    items: list[Submission] = Field(min_length=1, max_length=MAX_BATCH)


class Decision(BaseModel):
    model_config = ConfigDict(extra="forbid", frozen=True)

    approve: bool


class PendingItem(Submission):
    id: str = Field(pattern=r"^[0-9a-f]{32}$")
    status: Status = Status.PENDING
    created_at: datetime
    decided_by: Optional[str] = None
    decided_at: Optional[datetime] = None
