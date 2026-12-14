from __future__ import annotations

from typing import Any

from state import store

from agenti.chat import context as request_context
from agenti.people import identity, onboarding_engine, onboarding_extract

TOPIC_PROMPTS: dict[str, dict[str, str]] = {
    "mood": {
        "it": "Come stai oggi, {name}?",
        "en": "How are you doing today, {name}?",
        "es": "¿Cómo estás hoy, {name}?",
        "fr": "Comment vas-tu aujourd'hui, {name} ?",
    },
    "age_birthday": {
        "it": "Se ti va di dirmelo, quanti anni hai o quando compi gli anni?",
        "en": "If you'd like to share, how old are you or when is your birthday?",
        "es": "Si te apetece contármelo, ¿cuántos años tienes o cuándo es tu cumpleaños?",
        "fr": "Si tu veux bien me le dire, quel âge as-tu ou quand est ton anniversaire ?",
    },
    "food_taste": {
        "it": "Cosa ti piace mangiare di solito?",
        "en": "What kind of food do you enjoy eating?",
        "es": "¿Qué te gusta comer normalmente?",
        "fr": "Qu'est-ce que tu aimes manger d'habitude ?",
    },
    "music_taste": {
        "it": "Che genere di musica ascolti? Se vuoi posso mettere qualcosa subito.",
        "en": "What kind of music do you like? I can play something right now if you want.",
        "es": "¿Qué género de música te gusta? Si quieres puedo poner algo ahora mismo.",
        "fr": "Quel genre de musique écoutes-tu ? Si tu veux, je peux lancer quelque chose tout de suite.",
    },
    "hobbies_drinks": {
        "it": "Hai qualche passione particolare o una bevanda preferita?",
        "en": "Do you have a favourite hobby or drink?",
        "es": "¿Tienes algún pasatiempo o bebida favorita?",
        "fr": "As-tu une passion particulière ou une boisson préférée ?",
    },
}


def _lang(profile: dict | None) -> str:
    raw = str((profile or {}).get("voice_language") or (profile or {}).get("ui_language") or "it").strip().lower()[:2]
    return raw if raw in ("it", "en", "es", "fr") else "it"


def _unknown_track_ids() -> list[int]:
    tracks = []
    for p in store.presence.get("people", []):
        if not p.get("known") and (p.get("liveness") or {}).get("state") != "spoof":
            tracks.append(int(p.get("track_id") or p.get("id") or len(tracks) + 1))
    return tracks


def _render_decision(decision: dict[str, Any], name: str, lang: str) -> str:
    action = str(decision.get("action") or "")
    if action == "disambiguate_target":
        return f"Vedo più persone nuove davanti alla telecamera: quale di voi è {name}? Guardami o fammi un cenno."
    if action == "ask_consent":
        return (
            f"Piacere di conoscerti, {name}! Posso memorizzare il tuo volto, la tua voce e qualche tua preferenza "
            "nel Gestore Identità così da riconoscerti la prossima volta? Se ti va possiamo anche fare due chiacchiere."
        )
    if action == "ask_last_name":
        return f"Ho già un profilo simile al nome {name} in anagrafe: mi dici il tuo cognome così non vi confondo?"
    if action == "ask_spelling":
        cands = list(decision.get("candidates") or [])
        if len(cands) >= 2:
            return f"Una curiosità per scriverlo giusto nel tuo profilo: si scrive {cands[0]} o {cands[1]}?"
        return f"Come si scrive esattamente {name}?"
    if action == "ask_topic":
        topic = str(decision.get("topic") or "mood")
        tmpl = TOPIC_PROMPTS.get(topic, TOPIC_PROMPTS["mood"]).get(lang, TOPIC_PROMPTS["mood"]["it"])
        return tmpl.format(name=name)
    if action == "silent_observe":
        return f"Nessun problema, {name}, non ti disturbo oltre: continuo in silenzio ad aggiornare il tuo profilo."
    return f"Perfetto, {name}! Ho salvato tutto nel Gestore Identità, è stato un piacere conoscerti."


def handle(text: str) -> tuple[str, dict[str, Any]] | None:
    snap = onboarding_engine.orchestrator.snapshot()
    if snap.get("active"):
        phase = str(snap.get("phase") or "")
        name = str(snap.get("target_name") or "")
        presenter = identity.current(request_context.voice.get())
        lang = _lang(presenter)
        if phase in ("pending_consent", "disambiguate_target"):
            verdict = onboarding_extract.classify_consent(text)
            if verdict is None:
                return None
            updated = onboarding_engine.orchestrator.set_consent(verdict)
            if not verdict:
                return f"Va bene, {name}, non memorizzo nulla. Piacere di averti conosciuta!", {"mode": "face", "app": "people", "onboarding": updated}
            reply = _render_decision(updated.get("reasoning") or {}, str(updated.get("target_name") or name), lang)
            return f"Perfetto, {name}! {reply}", {"mode": "face", "app": "people", "onboarding": updated}
        if phase == "active":
            res = onboarding_engine.orchestrator.process_reply(text)
            updated = res["snapshot"]
            reply = _render_decision(res["decision"], str(updated.get("target_name") or name), lang)
            ui: dict[str, Any] = {"mode": "face", "app": "people", "onboarding": updated}
            if res.get("play_music"):
                ui["play_music"] = res["play_music"]
            return reply, ui

    intro = onboarding_extract.parse_introduction(text)
    if not intro:
        return None
    presenter = identity.current(request_context.voice.get())
    presenter_slug = str((presenter or {}).get("slug") or "")
    if not presenter_slug:
        return None
    lang = _lang(presenter)
    started = onboarding_engine.orchestrator.start(
        presenter_slug=presenter_slug,
        target_name=intro["name"],
        relation_hint=intro["relation"],
        unknown_tracks=_unknown_track_ids(),
    )
    reply = _render_decision(started.get("reasoning") or {}, started["target_name"], lang)
    return reply, {"mode": "face", "app": "people", "onboarding": started}
