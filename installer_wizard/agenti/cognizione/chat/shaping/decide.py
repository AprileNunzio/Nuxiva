from dataclasses import dataclass

from config import env_get

from agenti.chat.shaping.measure import Measure

BASE_BUDGET = 320
MIN_BUDGET = 90
BULLET_LIMIT = 3
CHANNEL_FACTOR = {"voice": 1.0, "text": 3.0}
NIGHT_CENTER = 2.0
NIGHT_SPREAD = 4.5
COMPANY_QUIET = 0.7
MAX_CUT = 0.4
MAX_DROP = 0.55
PATIENCE_SPAN = 0.5


@dataclass(frozen=True)
class Context:
    channel: str = "voice"
    hour: float = 12.0
    alone: bool | None = None
    interrupt_rate: float = 0.0
    followup_rate: float = 0.0


@dataclass(frozen=True)
class Shape:
    speak: str
    full: bool
    gain: float
    budget: int
    quiet: float


def _unit(value: float) -> float:
    return min(1.0, max(0.0, float(value)))


def _setting(name: str, default: float) -> float:
    try:
        return float(env_get(name, str(default)))
    except ValueError:
        return default


def night_level(hour: float) -> float:
    distance = abs((float(hour) - NIGHT_CENTER + 12.0) % 24.0 - 12.0)
    return _unit(1.0 - distance / NIGHT_SPREAD)


def quiet_level(ctx: Context) -> float:
    company = COMPANY_QUIET if ctx.alone is False else 0.0
    return max(night_level(ctx.hour), company)


def budget(ctx: Context) -> int:
    patience = (1.0 - PATIENCE_SPAN * _unit(ctx.interrupt_rate)) * (1.0 + PATIENCE_SPAN * _unit(ctx.followup_rate))
    quiet = 1.0 - MAX_CUT * quiet_level(ctx)
    channel = CHANNEL_FACTOR.get(ctx.channel, 1.0)
    base = max(MIN_BUDGET, _setting("NUXIVA_REPLY_BUDGET", BASE_BUDGET))
    return max(int(MIN_BUDGET), round(base * patience * quiet * channel))


def gain(ctx: Context) -> float:
    return round(1.0 - MAX_DROP * quiet_level(ctx), 3)


def spoken_part(parts: tuple[str, ...], limit: int) -> str:
    chosen: list[str] = []
    size = 0
    for sentence in parts:
        if chosen and size + len(sentence) + 1 > limit:
            break
        chosen.append(sentence)
        size += len(sentence) + 1
    text = " ".join(chosen)
    cap = limit * 2
    if len(text) <= cap:
        return text
    cut = text.rfind(" ", 0, cap)
    return text[: cut if cut > limit else cap].rstrip(" ,;:") + "…"


def shape(ctx: Context, measured: Measure, reply: str) -> Shape:
    limit = budget(ctx)
    level, volume = quiet_level(ctx), gain(ctx)
    fits = measured.chars <= limit and measured.bullets < BULLET_LIMIT and measured.code_blocks == 0
    if fits or not measured.sentences:
        return Shape(speak=reply, full=False, gain=volume, budget=limit, quiet=level)
    return Shape(speak=spoken_part(measured.sentences, limit), full=True, gain=volume, budget=limit, quiet=level)
