def widget(id, name, desc, emoji, icon, tone, pri, spec, title, one, many, sample, cat="home", intents=(), essential=False, refresh=60):
    return {"id": id, "name": name, "desc": desc, "emoji": emoji, "icon": icon, "tone": tone, "pri": pri, "spec": spec, "title": title,
            "one": one, "many": many, "sample": sample, "cat": cat, "intents": list(intents), "essential": essential, "refresh": refresh}


def rng(id, name, desc, emoji, icon, cls, unit, title, one, many, sample, units=None, low=None, high=None, crit_low=None, crit_high=None, tone="amber", pri=40, cat="home", intents=(), essential=False, refresh=120):
    spec = {"kind": "range", "domain": "sensor", "classes": [cls], "unit": unit}
    for key, value in (("units", units), ("low", low), ("high", high), ("crit_low", crit_low), ("crit_high", crit_high)):
        if value is not None:
            spec[key] = value
    return widget(id, name, desc, emoji, icon, tone, pri, spec, title, one, many, sample, cat, intents, essential, refresh)


def on(id, name, desc, emoji, icon, cls, title, one, many, sample, tone="amber", pri=40, cat="home", critical=False, states=None, domain=None, intents=(), essential=False, grace=0, refresh=30, critical_states=None):
    spec = {"kind": "on" if domain is None else "state"}
    if cls:
        spec["classes"] = [cls]
    if states:
        spec["states"] = list(states)
    if domain:
        spec["domain"] = domain
    if critical:
        spec["critical"] = True
    if grace:
        spec["grace"] = grace
    if critical_states:
        spec["critical_states"] = list(critical_states)
    return widget(id, name, desc, emoji, icon, tone, pri, spec, title, one, many, sample, cat, intents, essential, refresh)
