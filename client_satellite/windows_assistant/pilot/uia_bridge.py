from dataclasses import dataclass
from typing import Iterable, Optional

from actions.common import ActionError, Outcome, Request
from permissions.gate import Gate

DENIED_TOKENS = (
    "keepass",
    "1password",
    "bitwarden",
    "lastpass",
    "paypal",
    "revolut",
    "banking",
    "wallet",
)

SECRET_PREFIXES = ("sk-", "nvapi-", "ghp_", "gho_", "AIza", "eyJ")


class PilotSecurityError(ActionError):
    pass


@dataclass(frozen=True)
class UiNodeSnapshot:
    node_id: str
    role: str
    label: str
    clickable: bool
    is_password: bool
    x: int
    y: int
    width: int
    height: int


@dataclass(frozen=True)
class PilotPlanResult:
    kind: str
    node_id: Optional[str]
    label: str


def scrub_text(raw: str) -> str:
    tokens = []
    for part in raw.split(" "):
        clean = part.strip(",.;:\"'()[]")
        if any(clean.startswith(p) for p in SECRET_PREFIXES) and len(clean) >= 16:
            tokens.append("[REDACTED_KEY]")
        elif len(clean) in (6, 8) and clean.isdigit():
            tokens.append("[REDACTED_OTP]")
        else:
            tokens.append(part)
    return " ".join(tokens)


def is_sensitive_context(app_id: str, window_title: str) -> bool:
    app_l = app_id.lower()
    title_l = window_title.lower()
    return any(tok in app_l or tok in title_l for tok in DENIED_TOKENS)


class UiaPilotBridge:
    def __init__(self, gate: Gate, max_actions: int = 16) -> None:
        self._gate = gate
        self._max_actions = max(1, max_actions)
        self._executed = 0
        self._halted = False

    def halt(self) -> None:
        self._halted = True

    def reset(self) -> None:
        self._halted = False
        self._executed = 0

    def plan_click(
        self,
        app_id: str,
        window_title: str,
        nodes: Iterable[UiNodeSnapshot],
        query: str,
        focused_is_password: bool = False,
    ) -> PilotPlanResult:
        if self._halted:
            raise PilotSecurityError("pilot_halted")
        if focused_is_password:
            self._halted = True
            raise PilotSecurityError("password_field_blocked")
        if is_sensitive_context(app_id, window_title):
            self._halted = True
            raise PilotSecurityError("sensitive_app_blocked")
        if self._executed >= self._max_actions:
            raise PilotSecurityError("rate_limit_exceeded")

        needle = query.strip().lower()
        if not needle:
            raise ActionError("empty_target_query")

        unlabeled: Optional[UiNodeSnapshot] = None
        for node in nodes:
            if node.is_password or not node.clickable:
                continue
            clean = scrub_text(node.label)
            if needle in clean.lower():
                self._gate.check(Request("pilot.click", f"{window_title}: {clean}"))
                self._executed += 1
                return PilotPlanResult(kind="click_node", node_id=node.node_id, label=clean)
            if not clean.strip() and unlabeled is None:
                unlabeled = node

        if unlabeled is not None:
            self._gate.check(Request("pilot.vision_crop", window_title))
            self._executed += 1
            return PilotPlanResult(kind="single_window_vision", node_id=unlabeled.node_id, label="")

        raise ActionError("target_node_not_found")
