import re
import secrets
import time
from collections import OrderedDict
from dataclasses import dataclass

TTL = 1800.0
MAX_ITEMS = 64
MAX_TOTAL = 96 * 2 ** 20
TOKEN = re.compile(r"^[A-Za-z0-9_-]{22,64}$")
PREFIX = "/api/media/blob/"


@dataclass(frozen=True, slots=True)
class Item:
    data: bytes
    mime: str
    expires: float


class Vault:
    def __init__(self, ttl: float = TTL, max_items: int = MAX_ITEMS, max_total: int = MAX_TOTAL, clock=time.monotonic) -> None:
        self.ttl, self.max_items, self.max_total, self.clock = ttl, max_items, max_total, clock
        self.items: OrderedDict[str, Item] = OrderedDict()

    def _sweep(self) -> None:
        now = self.clock()
        for key in [k for k, v in self.items.items() if v.expires <= now]:
            del self.items[key]
        while self.items and (len(self.items) > self.max_items or sum(len(v.data) for v in self.items.values()) > self.max_total):
            self.items.popitem(last=False)

    def put(self, data: bytes, mime: str) -> str:
        key = secrets.token_urlsafe(16)
        self.items[key] = Item(bytes(data), mime, self.clock() + self.ttl)
        self._sweep()
        return key

    def get(self, key: str) -> Item | None:
        if not isinstance(key, str) or not TOKEN.match(key):
            return None
        self._sweep()
        return self.items.get(key)

    @staticmethod
    def url(key: str) -> str:
        return PREFIX + key


vault = Vault()
