from agenti.engines.contract import Manifest
from agenti.engines.scoring import Environment, blockers, rank_one


def rank(engines: dict[str, Manifest], env: Environment, success: dict[str, float], proposed: list[str] | None = None) -> list[dict]:
    pool = [engines[i] for i in proposed if i in engines] if proposed else list(engines.values())
    seen: set[str] = set()
    rows = []
    for manifest in pool:
        if manifest.id in seen:
            continue
        seen.add(manifest.id)
        missing = blockers(manifest, env)
        rows.append({"id": manifest.id, "score": rank_one(manifest, env, success.get(manifest.id)), "blocked_by": missing})
    return sorted(rows, key=lambda row: (-row["score"], row["id"]))


def pick(engines: dict[str, Manifest], env: Environment, success: dict[str, float], proposed: list[str] | None = None) -> str | None:
    rows = rank(engines, env, success, proposed)
    if rows and rows[0]["score"] > 0:
        return rows[0]["id"]
    if proposed:
        return pick(engines, env, success)
    return None
