import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
AGENTI = ROOT / "installer_wizard" / "agenti"
SAMPLES = ROOT / "scripts" / "dev" / "widget_shots" / "samples" / "family.json"
LANGS = ("it", "en", "fr", "es")
EPOCH = 1763000000
GENERIC = {
    "none": ("Niente da segnalare", "Nothing to report", "Rien à signaler", "Nada que señalar"),
    "more_one": ("e un altro", "and one more", "et un autre", "y uno más"),
    "more_other": ("e altri {{n}}", "and {{n}} more", "et {{n}} autres", "y {{n}} más"),
    "side_low": ("sotto il normale", "below normal", "sous la normale", "por debajo de lo normal"),
    "side_high": ("sopra il normale", "above normal", "au-dessus de la normale", "por encima de lo normal"),
}


def write_json(path: Path, doc) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(doc, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def manifest(w: dict) -> dict:
    levels = {"alert": {"priority": w["pri"] + 22, "tone": "red"}, "watch": {"priority": w["pri"]}}
    if w.get("essential"):
        levels["alert"]["essential"] = True
    return {"id": w["id"], "name": w["name"], "icon": w["emoji"], "priority": w["pri"], "size": "s", "ttl": 0,
            "intents": [w["id"], *w.get("intents", [])], "description": w["desc"], "tone": w["tone"], "refresh": w.get("refresh", 60),
            "category": w["cat"], "sensitivity": "household", "chrome": False, "levels": levels,
            "simple": {"icon": w["icon"], "mode": "collapse"}}


def dictionary(w: dict, lang: int) -> dict:
    words = {"simple_title": w["title"][lang], "say_one": w["one"][lang], "say_other": w["many"][lang]}
    for key, values in GENERIC.items():
        if key.startswith("side_") and w["spec"]["kind"] != "range":
            continue
        words[key] = values[lang]
    return words


def script(w: dict) -> str:
    return ("(() => {\n"
            f"  const f = NuxivaFamily.list({{ icon: \"{w['icon']}\" }});\n"
            f"  NuxivaDesk.register(\"{w['id']}\", {{ headline: f.headline, render: f.render }});\n"
            "})();\n")


def source(w: dict) -> str:
    return f"from agenti.desktop.family import build\n\nsource = build({w['spec']!r})\n"


def sample(w: dict) -> dict:
    spec = w["spec"]
    row = {"name": w["sample"]["name"], "area": w["sample"].get("area", ""), "since": EPOCH - w["sample"].get("ago", 1500), "critical": w["sample"].get("critical", False)}
    if spec["kind"] == "range":
        row.update(value=w["sample"]["value"], unit=spec.get("unit", ""), side=w["sample"].get("side", "high"))
    else:
        row.update(state=w["sample"].get("state", "on"), **{"class": ""})
    return {"level": "alert" if row["critical"] else "watch", "kind": spec["kind"], "items": [row], "more": 0}


def check(w: dict) -> None:
    for lang in range(len(LANGS)):
        assert 0 < len(w["title"][lang]) <= 60, (w["id"], "title", lang)
        for key in ("one", "many"):
            assert 0 < len(w[key][lang]) <= 90, (w["id"], key, lang)
    assert len(w["title"]) == len(w["one"]) == len(w["many"]) == len(LANGS), w["id"]


def emit(module: str, widgets: list[dict]) -> None:
    for w in widgets:
        check(w)
    folder = AGENTI / module
    samples = json.loads(SAMPLES.read_text(encoding="utf-8")) if SAMPLES.exists() else {}
    for w in widgets:
        target = folder / "widget" / w["id"]
        target.mkdir(parents=True, exist_ok=True)
        write_json(target / "widget.json", manifest(w))
        (target / "widget.js").write_text(script(w), encoding="utf-8")
        (target / "source.py").write_text(source(w), encoding="utf-8")
        for index, lang in enumerate(LANGS):
            write_json(target / "language" / f"{lang}.json", {"meta": {"locale": lang, "scope": f"widgets/{w['id']}", "version": "1.0.0"}, "dictionary": dictionary(w, index)})
        samples[w["id"]] = sample(w)
    feature = folder / "feature.json"
    doc = json.loads(feature.read_text(encoding="utf-8"))
    present = list(doc.get("widgets", []))
    doc["widgets"] = present + [w["id"] for w in widgets if w["id"] not in present]
    feature.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    SAMPLES.write_text(json.dumps(samples, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


def main(argv: list[str]) -> int:
    import importlib
    for name in argv:
        module = importlib.import_module(name)
        emit(module.MODULE, module.WIDGETS)
        print(name, len(module.WIDGETS))
    return 0


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).parent))
    raise SystemExit(main(sys.argv[1:]))
