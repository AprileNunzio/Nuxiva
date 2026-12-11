from agenti.agent.registry import tool
from agenti.marketing import social

WARNINGS = {
    "split_into_thread": "diviso in thread numerato",
    "shortened": "accorciato per stare nel limite",
    "thread_truncated": "thread troppo lungo, tagliato a 25 post",
    "instagram_links_not_clickable": "su Instagram i link nel testo non sono cliccabili",
}
DIRECT = {"mastodon", "bluesky"}


def _failure(exc: Exception) -> str:
    code = str(exc)
    if code == "social.binary_missing":
        return "Il motore social non è installato: va eseguito il passo di installazione dei componenti nativi."
    return f"Operazione non riuscita ({code})."


def _render(variant: dict) -> str:
    notes = ", ".join(WARNINGS.get(w, w) for w in variant.get("warnings", []))
    head = f"[{variant['platform']}] {len(variant['posts'])} post, limite {variant['limit']}" + (f" ({notes})" if notes else "")
    return head + "\n" + "\n---\n".join(variant["posts"])


@tool("social_prepare",
      "Adatta un testo a ogni social scelto (X, Bluesky, Mastodon, Threads, LinkedIn, Instagram, Facebook, Telegram): limiti esatti, thread numerati, hashtag normalizzati",
      {"text": "testo del post", "platforms": "social separati da virgola", "hashtags": "argomenti separati da virgola"},
      agent="marketing", effects=("read",))
async def social_prepare(text: str, platforms: str, hashtags: str = "") -> str:
    chosen = social.platforms(platforms)
    if not chosen:
        return "Indica almeno un social tra: " + ", ".join(social.PLATFORMS) + "."
    try:
        reply = await social.call({"op": "adapt", "text": str(text or ""), "platforms": chosen, "hashtags": social.tags(hashtags)})
    except (social.SocialUnavailable, social.SocialRefused) as exc:
        return _failure(exc)
    return "\n\n".join(_render(v) for v in reply.get("variants", []))


@tool("social_plan",
      "Crea un piano editoriale: distribuisce gli argomenti sui social scelti nei prossimi giorni, negli orari migliori per ciascuno",
      {"start": "primo giorno AAAA-MM-GG", "days": "durata in giorni, da 1 a 90",
       "cadence": "social e post a settimana, per esempio «linkedin:2, bluesky:5»", "items": "argomenti, uno per riga"},
      agent="marketing", effects=("read",))
async def social_plan(start: str, days: int, cadence: str, items: str) -> str:
    rows = []
    for part in str(cadence or "").replace(";", ",").split(","):
        name, _, count = part.partition(":")
        chosen = social.platforms(name)
        if chosen and count.strip().isdigit():
            rows.append({"platform": chosen[0], "per_week": int(count.strip())})
    topics = [line.strip() for line in str(items or "").splitlines() if line.strip()]
    if not rows or not topics:
        return "Servono la cadenza (per esempio «linkedin:2, bluesky:5») e almeno un argomento per riga."
    try:
        reply = await social.call({"op": "plan", "request": {"start": str(start), "days": int(days), "cadence": rows, "items": topics}})
    except (ValueError, TypeError):
        return "Durata non valida."
    except (social.SocialUnavailable, social.SocialRefused) as exc:
        return _failure(exc)
    entries = reply.get("entries", [])
    return f"Piano editoriale ({len(entries)} uscite):\n" + "\n".join(f"{e['when'].replace('T', ' ')} · {e['platform']} · {e['item']}" for e in entries[:120])


@tool("social_publish",
      "Prepara la pubblicazione di un post su un social e la mette nella coda delle approvazioni: esce solo dopo il sì di un amministratore",
      {"text": "testo del post", "platform": "social di destinazione", "hashtags": "argomenti separati da virgola"},
      agent="marketing", effects=("write",))
async def social_publish(text: str, platform: str, hashtags: str = "") -> str:
    chosen = social.platforms(platform)
    if len(chosen) != 1:
        return "Indica un solo social di destinazione."
    try:
        reply = await social.call({"op": "adapt", "text": str(text or ""), "platforms": chosen, "hashtags": social.tags(hashtags)})
    except (social.SocialUnavailable, social.SocialRefused) as exc:
        return _failure(exc)
    variant = reply["variants"][0]
    from agenti.outbound_approvals.api import submit
    from server.features.outbound_approvals.models import Channel

    summary = f"Post su {chosen[0]}: {variant['posts'][0][:120]}"
    queued = submit(Channel.SOCIAL_POST, chosen[0], summary, {"platform": chosen[0], "posts": variant["posts"]})
    if queued.get("status") != "pending_approval":
        return "Non riesco a mettere il post nella coda delle approvazioni."
    how = "verrà pubblicato direttamente" if chosen[0] in DIRECT else "andrà pubblicato a mano: per questo social la pubblicazione automatica non è ancora disponibile"
    return f"Post pronto ({len(variant['posts'])} parti) e in attesa di approvazione nella coda «Approvazioni in uscita». Dopo il sì {how}."
