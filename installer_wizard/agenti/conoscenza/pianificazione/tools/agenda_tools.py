import re
from datetime import datetime

from agenti.agent.registry import tool
from agenti.pianificazione import agenda

EMAIL = re.compile(r"^[A-Za-z0-9._+-]{1,64}@[A-Za-z0-9.-]{1,190}\.[A-Za-z]{2,}$")
MESSAGES = {
    "agenda.binary_missing": "Il motore dell'agenda non è installato: va eseguito il passo di installazione dei componenti nativi.",
    "agenda.no_sources": "Non c'è ancora nessun calendario collegato: aggiungi l'indirizzo iCal privato con agenda_add_calendar.",
    "agenda.source_invalid": "Serve un indirizzo https (o webcal) e un nome breve per il calendario.",
    "agenda.source_blocked": "Questo indirizzo non è raggiungibile in modo sicuro e non lo uso.",
    "agenda.source_unreachable": "Non riesco a scaricare il calendario in questo momento.",
    "agenda.too_many_sources": "Sono già collegati otto calendari: rimuovine uno prima.",
}


def _failure(exc: Exception) -> str:
    code = str(exc)
    return MESSAGES.get(code, f"Operazione non riuscita ({code}).")


def _when(iso: str) -> str:
    try:
        return datetime.fromisoformat(iso).strftime("%a %d/%m %H:%M")
    except ValueError:
        return iso


@tool("agenda_add_calendar",
      "Collega un calendario della persona tramite il suo indirizzo iCal privato (Google, Outlook, Apple, Nextcloud): https o webcal",
      {"name": "nome breve, per esempio «Lavoro»", "url": "indirizzo iCal privato"},
      agent="pianificazione", effects=("write",))
async def agenda_add_calendar(name: str, url: str) -> str:
    try:
        total = await agenda.add_source(str(name or ""), str(url or ""))
    except (agenda.AgendaRefused, agenda.AgendaUnavailable) as exc:
        return _failure(exc)
    return f"Calendario «{str(name).strip()}» collegato ({agenda.masked(url.replace('webcal://', 'https://', 1))}). Calendari collegati: {total}."


@tool("agenda_list",
      "Elenca gli impegni della persona nei prossimi giorni da tutti i suoi calendari collegati, segnalando le sovrapposizioni",
      {"days": "quanti giorni, da 1 a 60"},
      agent="pianificazione", effects=("read",))
async def agenda_list(days: int = 7) -> str:
    try:
        reply = await agenda.call({"op": "agenda", "window": {**agenda.window(days), "calendars": await agenda.calendars()}})
    except (agenda.AgendaRefused, agenda.AgendaUnavailable, ValueError, TypeError) as exc:
        return _failure(exc)
    events = reply.get("events", [])
    if not events:
        return "Nessun impegno nel periodo."
    lines = [f"{'tutto il giorno ' + e['start'][:10] if e.get('all_day') else _when(e['start'])}: {e['summary'] or 'impegno'}"
             + (f" ({e['location']})" if e.get("location") else "") for e in events[:60]]
    clashes = reply.get("conflicts", [])
    if clashes:
        lines.append("Sovrapposizioni: " + "; ".join(f"«{c['first']}» e «{c['second']}» alle {_when(c['start'])}" for c in clashes[:10]))
    return "\n".join(lines)


@tool("agenda_free_slots",
      "Trova le fasce libere della persona nei prossimi giorni, dentro l'orario di lavoro, per fissare un appuntamento",
      {"days": "quanti giorni, da 1 a 60", "start": "inizio orario, per esempio 09:00", "end": "fine orario, per esempio 18:00",
       "min_minutes": "durata minima in minuti"},
      agent="pianificazione", effects=("read",))
async def agenda_free_slots(days: int = 7, start: str = "09:00", end: str = "18:00", min_minutes: int = 30) -> str:
    try:
        hours = {"start": str(start), "end": str(end), "min_minutes": max(5, min(int(min_minutes or 30), 1440))}
        reply = await agenda.call({"op": "free", "window": {**agenda.window(days), "calendars": await agenda.calendars()}, "hours": hours})
    except (agenda.AgendaRefused, agenda.AgendaUnavailable, ValueError, TypeError) as exc:
        return _failure(exc)
    slots = reply.get("slots", [])
    if not slots:
        return "Nessuna fascia libera adatta nel periodo."
    return "Fasce libere:\n" + "\n".join(f"{_when(s['start'])} – {s['end'][11:]} ({s['minutes']} min)" for s in slots[:30])


@tool("agenda_invite",
      "Prepara un invito di calendario (.ics) e lo mette nella coda delle approvazioni: parte per email solo dopo il sì di un amministratore",
      {"title": "titolo", "start": "inizio AAAA-MM-GGTHH:MM", "end": "fine AAAA-MM-GGTHH:MM",
       "attendees": "email degli invitati separate da virgola", "location": "luogo facoltativo", "description": "note facoltative"},
      agent="pianificazione", effects=("write",))
async def agenda_invite(title: str, start: str, end: str, attendees: str, location: str = "", description: str = "") -> str:
    people = [a.strip() for a in re.split(r"[,;\s]+", str(attendees or "")) if a.strip()]
    if not people or len(people) > 20 or not all(EMAIL.match(p) for p in people):
        return "Servono da 1 a 20 indirizzi email validi per gli invitati."
    invite = {"uid": agenda.new_uid(), "stamp": datetime.now().strftime("%Y-%m-%dT%H:%M"), "start": str(start), "end": str(end),
              "summary": str(title or "")[:200], "location": str(location or "")[:200], "description": str(description or "")[:2000],
              "attendees": people}
    try:
        reply = await agenda.call({"op": "invite", "invite": invite})
    except (agenda.AgendaRefused, agenda.AgendaUnavailable) as exc:
        return _failure(exc)
    from agenti.outbound_approvals.api import submit
    from server.features.outbound_approvals.models import Channel

    body = f"Invito: {invite['summary']}\nQuando: {_when(invite['start'])} – {invite['end'][11:]}" + (f"\nDove: {invite['location']}" if invite["location"] else "")
    queued = [submit(Channel.EMAIL, person_mail, f"Invito «{invite['summary'][:80]}» a {person_mail}",
                     {"subject": f"Invito: {invite['summary'][:150]}", "body_text": body, "ics": reply.get("ics", "")})
              for person_mail in people]
    waiting = sum(1 for q in queued if q.get("status") == "pending_approval")
    if not waiting:
        return "Non riesco a mettere l'invito nella coda delle approvazioni."
    return f"Invito pronto: {waiting} email in attesa di approvazione nella coda «Approvazioni in uscita». Nessuna email è ancora partita."
