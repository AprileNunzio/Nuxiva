import asyncio
import json
import re

import eng_service
from agenti.sourcing import service

MAX_LINES = 12
NUMBER = re.compile(r"\d[\d.,]*")
COST = frozenset({"cost_rollup"})


def unit_price(text: str) -> float | None:
    found = NUMBER.search(text or "")
    if not found:
        return None
    token = found.group(0).strip(".,")
    if "," in token and "." in token:
        token = token.replace(".", "").replace(",", ".") if token.rfind(",") > token.rfind(".") else token.replace(",", "")
    else:
        token = token.replace(",", ".")
    try:
        value = float(token)
    except ValueError:
        return None
    return value if 0 < value < 1.0e9 else None


def _lines(raw: object) -> list[dict]:
    items = raw if isinstance(raw, list) else json.loads(raw) if isinstance(raw, str) else []
    out = []
    for item in items[:MAX_LINES]:
        if not isinstance(item, dict):
            continue
        name = service.clean(item.get("name"), 80)
        try:
            qty = float(item.get("qty", 1))
        except (TypeError, ValueError):
            continue
        if name and 0 < qty <= 1.0e6:
            out.append({"name": name, "qty": qty, "need": service.clean(item.get("need"), 160)})
    if not out:
        raise service.SourcingError("bom_empty")
    return out


def _best(result: dict) -> dict | None:
    priced = [c for c in result.get("candidates", []) if c["price"] and unit_price(c["price"]) is not None]
    return priced[0] if priced else None


async def quote(raw_lines: object, profile: str, think, budget: float | None = None) -> dict:
    lines = _lines(raw_lines)
    profile = service.profile_of(profile)
    results = await asyncio.gather(*(service.find(line["name"], line["need"], profile, think) for line in lines), return_exceptions=True)
    priced, unpriced, rows = [], [], []
    for line, result in zip(lines, results, strict=True):
        if isinstance(result, BaseException):
            unpriced.append({"name": line["name"], "reason": type(result).__name__})
            continue
        best = _best(result)
        if best is None:
            unpriced.append({"name": line["name"], "reason": result.get("status", "no_price")})
            continue
        price = unit_price(best["price"])
        priced.append({"name": best["name"], "qty": line["qty"], "unit_price": price})
        rows.append({"line": line["name"], "choice": best["name"], "price": best["price"], "currency": best["currency"], "supplier": best["supplier"],
                     "profile": best["profile"], "connection": best["connection"], "source": best["source"]})
    cost = None
    if priced:
        request = {"kind": "cost_rollup", "items": priced, **({"budget": budget} if budget else {})}
        cost = eng_service.check(request, COST)
    return {"profile": profile, "lines": rows, "unpriced": unpriced, "cost": cost, "review_required": True,
            "note": "prezzi presi dalle fonti citate alla data della ricerca, valuta e imposte non uniformate; le voci senza prezzo verificato sono escluse dal totale"}
