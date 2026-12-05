import difflib
import re
import time
import unicodedata

from agenti.ear.learner import name_variant
from agenti.people import people

MAX_TEXT = 200
MAX_ITEMS = 40
KINDS = ("wake", "command", "reading", "passage")
FACE_VIEWS = ("front", "three_left", "three_right", "up", "down")
PASSAGE_MATCH = 0.5
MAX_CORRECTIONS = 60
CLOSE_SOUND = 0.7

PLANS = {
    "it": {
        "wake": ["Nuxiva", "Nuxiva", "Nuxiva", "Hey Nuxiva", "Hey Nuxiva", "Ehi Nuxiva"],
        "command": ["Nuxiva, che ore sono?", "Nuxiva, accendi la luce del soggiorno", "Hey Nuxiva, metti un po' di musica",
                    "Nuxiva, ricordami di chiamare la mamma domani alle nove"],
        "reading": ["Buongiorno Nuxiva, oggi è una splendida giornata per imparare qualcosa di nuovo.",
                    "Vorrei sapere che tempo farà domani pomeriggio e se devo portare l'ombrello.",
                    "La mia voce è unica: da oggi mi riconoscerai anche senza guardarmi."],
        "passage": ["Questa è la mia voce mentre leggo con calma un testo di prova, così il sistema impara il mio modo di parlare.",
                    "Ogni mattina preparo il caffè, apro le finestre e controllo il tempo prima di uscire di casa.",
                    "Quando torno la sera mi piace ascoltare musica, cucinare qualcosa di semplice e parlare con la mia famiglia.",
                    "Se un giorno dovessi sbagliare una parola, potrai capire lo stesso cosa intendo e correggerti da solo."],
    },
    "en": {
        "wake": ["Nuxiva", "Nuxiva", "Nuxiva", "Hey Nuxiva", "Hey Nuxiva", "Okay Nuxiva"],
        "command": ["Nuxiva, what time is it?", "Nuxiva, turn on the living room light", "Hey Nuxiva, play some music",
                    "Nuxiva, remind me to call mum tomorrow at nine"],
        "reading": ["Good morning Nuxiva, today is a wonderful day to learn something new.",
                    "I would like to know what the weather will be like tomorrow afternoon.",
                    "My voice is unique: from today you will recognise me even without seeing me."],
        "passage": ["This is my voice while I calmly read a sample text, so the system learns the way I speak.",
                    "Every morning I make coffee, open the windows and check the weather before leaving home.",
                    "When I come back in the evening I like to listen to music, cook something simple and talk with my family.",
                    "If one day I say a word wrongly, you will still understand what I mean and correct yourself."],
    },
    "es": {
        "wake": ["Nuxiva", "Nuxiva", "Nuxiva", "Hey Nuxiva", "Hey Nuxiva", "Oye Nuxiva"],
        "command": ["Nuxiva, ¿qué hora es?", "Nuxiva, enciende la luz del salón", "Hey Nuxiva, pon un poco de música",
                    "Nuxiva, recuérdame llamar a mamá mañana a las nueve"],
        "reading": ["Buenos días Nuxiva, hoy es un día estupendo para aprender algo nuevo.",
                    "Me gustaría saber qué tiempo hará mañana por la tarde.",
                    "Mi voz es única: desde hoy me reconocerás incluso sin verme."],
        "passage": ["Esta es mi voz mientras leo con calma un texto de prueba, así el sistema aprende mi forma de hablar.",
                    "Cada mañana preparo el café, abro las ventanas y miro el tiempo antes de salir de casa.",
                    "Cuando vuelvo por la tarde me gusta escuchar música, cocinar algo sencillo y hablar con mi familia.",
                    "Si algún día me equivoco en una palabra, entenderás igualmente lo que quiero decir y te corregirás solo."],
    },
    "fr": {
        "wake": ["Nuxiva", "Nuxiva", "Nuxiva", "Hey Nuxiva", "Hey Nuxiva", "Dis Nuxiva"],
        "command": ["Nuxiva, quelle heure est-il ?", "Nuxiva, allume la lumière du salon", "Hey Nuxiva, mets un peu de musique",
                    "Nuxiva, rappelle-moi d'appeler maman demain à neuf heures"],
        "reading": ["Bonjour Nuxiva, aujourd'hui est une belle journée pour apprendre quelque chose de nouveau.",
                    "J'aimerais savoir quel temps il fera demain après-midi.",
                    "Ma voix est unique : à partir d'aujourd'hui tu me reconnaîtras même sans me voir."],
        "passage": ["Voici ma voix pendant que je lis calmement un texte d'essai, pour que le système apprenne ma façon de parler.",
                    "Chaque matin je prépare le café, j'ouvre les fenêtres et je regarde la météo avant de sortir.",
                    "Quand je rentre le soir j'aime écouter de la musique, cuisiner quelque chose de simple et parler avec ma famille.",
                    "Si un jour je me trompe sur un mot, tu comprendras quand même ce que je veux dire et tu te corrigeras seul."],
    },
}


def get_assistant_name() -> str:
    from identity import assistant_name
    return assistant_name()


def stale(training: dict | None) -> bool:
    if not isinstance(training, dict) or not training:
        return False
    return str(training.get("assistant", "")).strip().lower() != get_assistant_name().strip().lower()


def language(lang: str | None) -> str:
    return lang if lang in PLANS else "it"


CONDITIONS = (
    ("wake", 0, "soft", "near"),
    ("wake", 3, "raised", "near"),
    ("wake", 0, "normal", "far"),
    ("command", 0, "normal", "far"),
    ("command", 1, "raised", "far"),
    ("command", 2, "soft", "near"),
)
TONES = ("normal", "soft", "raised")
DISTANCES = ("near", "far")


def plan(lang: str | None, custom_name: str | None = None) -> list[dict]:
    name = custom_name or get_assistant_name()
    chosen = PLANS[language(lang)]

    def fill(template: str) -> str:
        return template.replace("Nuxiva", name).replace("nuxiva", name.lower())

    out = [{"kind": kind, "text": fill(template), "tone": "normal", "distance": "near"}
           for kind in KINDS for template in chosen[kind]]
    for kind, index, tone, distance in CONDITIONS:
        out.append({"kind": kind, "text": fill(chosen[kind][index]), "tone": tone, "distance": distance})
    return out


SETUP_SECONDS = 20 * 60
SETUPS: dict[str, float] = {}


def open_setup(slug: str, now: float | None = None) -> None:
    """Marks a guided setup as running: only then may the display capture this person's face."""
    now = now or time.time()
    for key in [k for k, until in SETUPS.items() if until < now]:
        SETUPS.pop(key, None)
    SETUPS[people.slugify(slug)] = now + SETUP_SECONDS


def setup_open(slug: str, now: float | None = None) -> bool:
    return SETUPS.get(people.slugify(slug), 0.0) > (now or time.time())


def close_setup(slug: str) -> None:
    SETUPS.pop(people.slugify(slug), None)


def setup_plan(lang: str | None, custom_name: str | None = None) -> list[dict]:
    """Full user setup: face from several angles first, then the whole voice calibration."""
    faces = [{"kind": "face", "view": view, "text": "", "tone": "normal", "distance": "near"} for view in FACE_VIEWS]
    return faces + plan(lang, custom_name)


def plain(text: str) -> str:
    folded = unicodedata.normalize("NFD", text.lower())
    return "".join(c for c in folded if unicodedata.category(c) != "Mn")


def words(text: str) -> list[str]:
    return re.findall(r"[a-z0-9']+", plain(text))


def similarity(expected: str, heard: str) -> float:
    want, got = set(words(expected)), set(words(heard))
    return len(want & got) / len(want) if want else 0.0


def evaluate(item: dict, heard: str) -> dict:
    kind, said = item["kind"], item["text"]
    heard = " ".join(str(heard or "").split())[:MAX_TEXT]
    variant = name_variant(heard) if kind in ("wake", "command") else None
    if kind == "wake":
        ok = variant is not None
    elif kind == "command":
        ok = variant is not None and similarity(said, heard) >= 0.5
    elif kind == "passage":
        ok = similarity(said, heard) >= PASSAGE_MATCH
    else:
        ok = bool(heard)
    return {"kind": kind, "said": said, "heard": heard, "ok": ok, "variant": variant,
            "tone": item.get("tone", "normal"), "distance": item.get("distance", "near")}


def condition_key(result: dict) -> str:
    return f"{result.get('tone', 'normal')}_{result.get('distance', 'near')}"


def summarize(results: list, levels: list) -> tuple[dict, list]:
    groups: dict[str, dict] = {}
    for result, level in zip(results, levels):
        group = groups.setdefault(condition_key(result), {"ok": 0, "total": 0, "rms": 0.0})
        group["total"] += 1
        group["ok"] += int(result["ok"])
        group["rms"] += level["rms"]
    for group in groups.values():
        group["rms"] = round(group["rms"] / group["total"], 4)
    tips = []
    far = [g for k, g in groups.items() if k.endswith("_far")]
    soft = [g for k, g in groups.items() if k.startswith("soft_")]
    if far and sum(g["ok"] for g in far) < 0.6 * sum(g["total"] for g in far):
        tips.append("far_weak")
    if soft and sum(g["ok"] for g in soft) < 0.6 * sum(g["total"] for g in soft):
        tips.append("soft_weak")
    base = groups.get("normal_near")
    if base and base["rms"] < 0.015:
        tips.append("mic_low")
    if any(lv["clipping"] > 0.02 for lv in levels):
        tips.append("clipping")
    return groups, tips


def _clean_level(level) -> dict:
    level = level if isinstance(level, dict) else {}
    out = {}
    for key in ("rms", "peak", "clipping"):
        try:
            out[key] = round(min(1.0, max(0.0, float(level.get(key, 0)))), 4)
        except (TypeError, ValueError):
            out[key] = 0.0
    advice = level.get("advice")
    out["advice"] = advice if advice in ("ok", "lower", "raise") else "ok"
    return out


def corrections(results: list) -> list[dict]:
    """Words the recogniser keeps getting wrong for this voice: heard -> said, only for close-sounding pairs."""
    found: dict[str, str] = {}
    for result in results:
        said, heard = words(result.get("said") or ""), words(result.get("heard") or "")
        if not heard:
            continue
        for op, a0, a1, b0, b1 in difflib.SequenceMatcher(a=heard, b=said, autojunk=False).get_opcodes():
            wrong, right = " ".join(heard[a0:a1]), " ".join(said[b0:b1])
            if op != "replace" or a1 - a0 > 3 or b1 - b0 > 3 or len(wrong) < 4:
                continue
            if difflib.SequenceMatcher(a=wrong, b=right).ratio() >= CLOSE_SOUND:
                found[wrong] = right
    return [{"heard": k, "said": v} for k, v in list(found.items())[:MAX_CORRECTIONS]]


def corrected(slug: str, text: str) -> str:
    """Applies the corrections learned from this person's reading to a new transcript."""
    if not slug or not text:
        return text
    profile = people.load(slug) or {}
    rules = (profile.get("voice_training") or {}).get("corrections") or []
    for rule in rules if isinstance(rules, list) else []:
        wrong, right = words(str(rule.get("heard") or "")), str(rule.get("said") or "").strip()
        if wrong and right:
            text = _replace(text, wrong, right)
    return text


def _replace(text: str, wrong: list[str], right: str) -> str:
    tokens = list(re.finditer(r"[^\W_]+(?:'[^\W_]+)*", text))
    folded = [plain(t.group()) for t in tokens]
    size, i, spans = len(wrong), 0, []
    while i + size <= len(tokens):
        if folded[i:i + size] == wrong:
            spans.append((tokens[i].start(), tokens[i + size - 1].end()))
            i += size
        else:
            i += 1
    for start, end in reversed(spans):
        word = right[:1].upper() + right[1:] if text[start:start + 1].isupper() else right
        text = text[:start] + word + text[end:]
    return text


def record(slug: str, lang: str | None, answers: list, setup: bool = False) -> dict:
    profile = people.load(slug)
    if not profile:
        raise LookupError(slug)
    items = setup_plan(lang) if setup else plan(lang)
    if not isinstance(answers, list) or not answers or len(answers) > MAX_ITEMS:
        raise ValueError("Risultati dell'addestramento non validi")
    results, levels = [], []
    for answer in answers:
        if not isinstance(answer, dict) or not isinstance(answer.get("index"), int) or not 0 <= answer["index"] < len(items) \
                or items[answer["index"]]["kind"] not in KINDS:
            raise ValueError("Risultati dell'addestramento non validi")
        results.append(evaluate(items[answer["index"]], str(answer.get("heard") or "")))
        levels.append(_clean_level(answer.get("level")))
    variants = sorted({r["variant"] for r in results if r["variant"]})
    spoken = [r for r in results if r["kind"] in ("wake", "command")]
    dictionary = [{"said": r["said"], "heard": r["heard"]} for r in spoken if r["heard"] and plain(r["heard"]) != plain(r["said"])]
    conditions, tips = summarize(results, levels)
    profile["voice_training"] = {
        "trained_at": time.time(),
        "language": language(lang),
        "score": round(100 * sum(r["ok"] for r in results) / len(results)),
        "wake_variants": variants,
        "dictionary": dictionary[:MAX_ITEMS],
        "level": {"rms": round(max(lv["rms"] for lv in levels), 4), "peak": round(max(lv["peak"] for lv in levels), 4),
                  "clipping": round(max(lv["clipping"] for lv in levels), 4),
                  "advice": next((lv["advice"] for lv in reversed(levels) if lv["advice"] != "ok"), "ok")},
        "assistant": get_assistant_name(),
        "conditions": conditions,
        "tips": tips,
        "results": results,
        "corrections": corrections(results),
    }
    people.save(profile)
    return profile["voice_training"]
