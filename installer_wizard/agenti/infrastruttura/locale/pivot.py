import logging
from collections import OrderedDict

from agenti.voices import languages
from agenti.locale import policy

CACHE_SIZE = 256
MAX_CHARS = 1200
log = logging.getLogger("nuxiva.locale")

TO_PIVOT = ("Translate the user's request into {name}. Keep names, numbers, times and units unchanged. "
            "Answer only with the translation, no quotes or comments.")
FROM_PIVOT = ("Translate the assistant reply into {name}. Keep names, numbers, units, code blocks and line breaks unchanged. "
              "Answer only with the translation, no quotes or comments.")


class Pivot:
    @property
    def PIVOT(self) -> str:
        return policy.routing_language()

    def __init__(self) -> None:
        self.cache: OrderedDict[tuple[str, str, str], str] = OrderedDict()

    def _remember(self, key: tuple[str, str, str], value: str) -> str:
        self.cache[key] = value
        self.cache.move_to_end(key)
        while len(self.cache) > CACHE_SIZE:
            self.cache.popitem(last=False)
        return value

    async def _translate(self, text: str, system: str, key: tuple[str, str, str]) -> str:
        if key in self.cache:
            self.cache.move_to_end(key)
            return self.cache[key]
        from agenti.brain.llm import BrainUnavailable, generate
        try:
            out = await generate(text[:MAX_CHARS], kind="chat", max_tokens=400, temperature=0.0, system=system,
                                 timeout=20, govern=False)
        except (BrainUnavailable, ValueError) as exc:
            log.warning("Traduzione non disponibile: %s", exc)
            policy.note(key[1], False)
            return text
        out = str(out or "").strip().strip('"«»').strip()
        policy.note(key[1], bool(out))
        return self._remember(key, out) if out else text

    @staticmethod
    def _name(code: str) -> str:
        return languages.LANGS.get(code, (code, code, ()))[1]

    async def to_pivot(self, text: str, lang: str) -> str:
        if not policy.decide(lang).translate_in or not text.strip():
            return text
        return await self._translate(text, TO_PIVOT.format(name=self._name(self.PIVOT)), ("in", lang, text))

    async def from_pivot(self, text: str, lang: str, force: bool = False) -> str:
        target = languages.base(lang)
        if not policy.decide(target).translate_out or not text.strip():
            return text
        if not force and languages.detect(text, target) == target:
            return text
        return await self._translate(text, FROM_PIVOT.format(name=self._name(target)), ("out", target, text))


pivot = Pivot()
