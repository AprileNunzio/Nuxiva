from agenti.agent.registry import tool
from agenti.didattica import tutor

RATINGS = {"non ricordo": "again", "again": "again", "difficile": "hard", "hard": "hard", "bene": "good", "good": "good",
           "facile": "easy", "easy": "easy"}


def _failure(exc: Exception) -> str:
    code = str(exc)
    if code == "tutor.binary_missing":
        return "Il docente non è installato su questo server: va eseguito il passo di installazione dei componenti nativi."
    return f"Operazione non riuscita ({code})."


@tool("tutor_add_cards",
      "Aggiunge al quaderno di ripasso della persona schede domanda/risposta su un argomento, una per riga nel formato «domanda :: risposta»; il docente le ripropone con ripetizione dilazionata FSRS",
      {"topic": "argomento, per esempio «Storia romana»", "cards": "righe «domanda :: risposta»"},
      agent="didattica", effects=("write",))
async def tutor_add_cards(topic: str, cards: str) -> str:
    parsed = tutor.parse_cards(topic, cards)
    if not parsed:
        return "Nessuna scheda riconosciuta: scrivi una scheda per riga nel formato «domanda :: risposta»."
    try:
        reply = await tutor.run("add", cards=parsed)
    except (tutor.TutorUnavailable, tutor.TutorRefused) as exc:
        return _failure(exc)
    added = len(reply.get("added", []))
    skipped = len(parsed) - added
    return f"Aggiunte {added} schede su «{topic.strip()}»" + (f", {skipped} già presenti." if skipped else ".")


@tool("tutor_next",
      "Restituisce le prossime domande da ripassare oggi per la persona, con il loro numero; facoltativamente solo di un argomento",
      {"topic": "argomento facoltativo", "limit": "quante domande, massimo 20"},
      agent="didattica", effects=("read",))
async def tutor_next(topic: str = "", limit: int = 5) -> str:
    try:
        size = max(1, min(int(limit or 5), 20))
    except (TypeError, ValueError):
        size = 5
    try:
        reply = await tutor.run("due", topic=topic.strip() or None, limit=size)
    except (tutor.TutorUnavailable, tutor.TutorRefused) as exc:
        return _failure(exc)
    due = reply.get("due", [])
    if not due:
        return "Niente da ripassare oggi."
    lines = [f"#{c['id']} [{c['topic']}]{' (nuova)' if c.get('new') else ''}: {c['front']}" for c in due]
    return "Domande di oggi:\n" + "\n".join(lines)


@tool("tutor_answer",
      "Corregge la risposta della persona alla domanda con il numero indicato, mostra la risposta giusta e programma il prossimo ripasso",
      {"id": "numero della domanda", "answer": "risposta data dalla persona"},
      agent="didattica", effects=("write",))
async def tutor_answer(id: int, answer: str) -> str:
    try:
        reply = await tutor.run("answer", id=int(id), answer=str(answer or "")[:2000])
    except (TypeError, ValueError):
        return "Numero di domanda non valido."
    except (tutor.TutorUnavailable, tutor.TutorRefused) as exc:
        return _failure(exc)
    verdict, review = reply.get("verdict", {}), reply.get("review", {})
    outcome = {"good": "Giusto", "hard": "Quasi giusto", "again": "Non corretto"}.get(verdict.get("rating"), "Valutata")
    return f"{outcome}. Risposta attesa: {reply.get('expected', '')}. Prossimo ripasso tra {review.get('interval_days', 1)} giorni."


@tool("tutor_rate",
      "Registra l'autovalutazione della persona su una domanda (non ricordo, difficile, bene, facile) e programma il prossimo ripasso",
      {"id": "numero della domanda", "rating": "non ricordo | difficile | bene | facile"},
      agent="didattica", effects=("write",))
async def tutor_rate(id: int, rating: str) -> str:
    value = RATINGS.get(str(rating or "").strip().lower())
    if not value:
        return "Valutazione non riconosciuta: usa non ricordo, difficile, bene o facile."
    try:
        reply = await tutor.run("rate", id=int(id), rating=value)
    except (TypeError, ValueError):
        return "Numero di domanda non valido."
    except (tutor.TutorUnavailable, tutor.TutorRefused) as exc:
        return _failure(exc)
    return f"Registrato. Prossimo ripasso tra {reply.get('review', {}).get('interval_days', 1)} giorni."


@tool("tutor_progress",
      "Mostra i progressi di studio della persona per argomento: schede, imparate, da ripassare oggi e probabilità media di ricordo",
      {}, agent="didattica", effects=("read",))
async def tutor_progress() -> str:
    try:
        reply = await tutor.run("progress")
    except (tutor.TutorUnavailable, tutor.TutorRefused) as exc:
        return _failure(exc)
    topics = reply.get("topics", [])
    if not topics:
        return "Il quaderno di ripasso è vuoto."
    return "\n".join(f"{t['topic']}: {t['learned']}/{t['cards']} imparate, {t['due']} da ripassare, ricordo {round(t['recall'] * 100)}%" for t in topics)
