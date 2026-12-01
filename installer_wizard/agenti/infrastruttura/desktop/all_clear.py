TOPICS = frozenset({"mail", "agenda", "reminders", "timers", "alerts", "updates"})


def confirm(topic: str) -> None:
    if topic not in TOPICS:
        raise ValueError(topic)
    from agenti.desktop.desk import desk
    desk.show("all_clear", {"topic": topic}, key=f"all_clear:{topic}")
