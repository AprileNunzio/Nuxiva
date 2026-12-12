"""The 3D pitch shown beside the match card: same match, same score, a ball that moves with what is happening."""

STATES = {"goal": "goal", "live": "live", "kickoff": "live", "red": "live", "final": "final", "result": "final"}
TTL = {"goal": 60, "live": 90, "final": 600}


def show(desk, kind: str, match: dict) -> None:
    if not isinstance(match, dict) or match.get("sport") != "soccer":
        return
    state = STATES.get(kind, "next")
    desk.show("football_3d", {"state": state, "home": match.get("home") or {}, "away": match.get("away") or {}},
              key=f"football3d:{match.get('id', '')}", ttl=TTL.get(state, 300))
