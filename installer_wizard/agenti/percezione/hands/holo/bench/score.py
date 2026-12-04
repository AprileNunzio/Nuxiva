SHAPE_TARGET = 5
PART_TARGET = 24
LABEL_WEIGHT = 20
INFO_WEIGHT = 15
GROUP_WEIGHT = 15
DEPTH_WEIGHT = 15
SHAPE_WEIGHT = 10
PART_WEIGHT = 15
BOUNDS_WEIGHT = 10
TOLERANCE = 1.001


def _share(count: int, total: int) -> float:
    return count / total if total else 0.0


def _in_bounds(part: dict) -> bool:
    return all(abs(a) + abs(h) <= 2 * TOLERANCE and a - h >= -TOLERANCE and a + h <= TOLERANCE for a, h in zip(part["at"], part["half"]))


def measure(scene: dict) -> dict:
    parts = scene.get("parts") or []
    total = len(parts)
    labelled = sum(1 for p in parts if p.get("label") and p["label"] != p.get("name"))
    informed = sum(1 for p in parts if p.get("info"))
    grouped = sum(1 for p in parts if p.get("group"))
    groups = {p["group"] for p in parts if p.get("group")}
    return {
        "parts": total,
        "labels": _share(labelled, total),
        "info": _share(informed, total),
        "grouped": _share(grouped, total),
        "groups": len(groups),
        "layers": int(scene.get("layers") or 1),
        "shapes": len({p.get("shape") for p in parts}),
        "in_bounds": _share(sum(1 for p in parts if _in_bounds(p)), total),
    }


def score(metrics: dict) -> float:
    if not metrics["parts"]:
        return 0.0
    groups_ok = 1.0 if 2 <= metrics["groups"] <= 8 else 0.0
    total = (
        LABEL_WEIGHT * metrics["labels"]
        + INFO_WEIGHT * metrics["info"]
        + GROUP_WEIGHT * metrics["grouped"] * (0.5 + 0.5 * groups_ok)
        + DEPTH_WEIGHT * min(1.0, (metrics["layers"] - 1) / 2)
        + SHAPE_WEIGHT * min(1.0, metrics["shapes"] / SHAPE_TARGET)
        + PART_WEIGHT * min(1.0, metrics["parts"] / PART_TARGET)
        + BOUNDS_WEIGHT * metrics["in_bounds"]
    )
    return round(total, 1)


def summarize(rows: list[dict]) -> dict:
    done = [r for r in rows if r.get("ok")]
    scores = sorted(r["score"] for r in done)
    middle = scores[len(scores) // 2] if scores else 0.0
    return {
        "subjects": len(rows),
        "succeeded": len(done),
        "failed": len(rows) - len(done),
        "mean_score": round(sum(scores) / len(scores), 1) if scores else 0.0,
        "median_score": middle,
        "worst": [r["subject"] for r in sorted(done, key=lambda r: r["score"])[:5]],
        "mean_seconds": round(sum(r["seconds"] for r in done) / len(done), 2) if done else 0.0,
    }
