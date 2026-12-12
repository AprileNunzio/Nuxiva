from contextvars import ContextVar

device: ContextVar[str] = ContextVar("nuxiva_device", default="kiosk")
voice: ContextVar[str] = ContextVar("nuxiva_voice", default="")
client: ContextVar[str] = ContextVar("nuxiva_client", default="")
whole: ContextVar[str] = ContextVar("nuxiva_whole_request", default="")
specialist: ContextVar[str] = ContextVar("nuxiva_ceo_specialist", default="")
TRUSTED = ("admin", "remote")
PERSONAL_CHANNELS = ("telegram:",)


def trusted() -> bool:
    return device.get() in TRUSTED


def session_key() -> str:
    return f"{device.get()}|{voice.get()}"


def personal_channel() -> bool:
    return device.get().startswith(PERSONAL_CHANNELS)
