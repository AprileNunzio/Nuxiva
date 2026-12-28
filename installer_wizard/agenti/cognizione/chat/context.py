import re
from contextvars import ContextVar

device: ContextVar[str] = ContextVar("nuxiva_device", default="kiosk")
voice: ContextVar[str] = ContextVar("nuxiva_voice", default="")
client: ContextVar[str] = ContextVar("nuxiva_client", default="")
whole: ContextVar[str] = ContextVar("nuxiva_whole_request", default="")
specialist: ContextVar[str] = ContextVar("nuxiva_ceo_specialist", default="")
tooling: ContextVar[bool] = ContextVar("nuxiva_ceo_tooling", default=False)
TRUSTED = ("admin", "remote")

PERSONAL_CHANNELS = ("telegram:",)


def spoken(text: str) -> str:
    if "```" in text:
        return text
    text = re.sub(r"\\text\{([^}]*)\}", r"\1", text).replace("$", "").replace("**", "").replace("\\", "")
    return re.sub(r"[ ]{2,}", " ", text).strip()


def trusted() -> bool:
    return device.get() in TRUSTED


def wants_tools(decision) -> bool:
    return decision.primary_agent.id == "agent" and decision.reasoned and not decision.conversational


def session_key() -> str:
    return f"{device.get()}|{voice.get()}"


def personal_channel() -> bool:
    return device.get().startswith(PERSONAL_CHANNELS)
