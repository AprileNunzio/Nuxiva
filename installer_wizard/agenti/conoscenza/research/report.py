from datetime import datetime

NO_GUESS = ("Usa queste fonti per i fatti e citale con il loro numero tra parentesi quadre, per esempio [1]; metti tra virgolette solo frasi copiate "
            "parola per parola dagli estratti, perché ogni citazione viene controllata. Se gli estratti non bastano, rispondi comunque con la "
            "conoscenza consolidata che hai con certezza (definizioni, principi, metodi, calcoli), dicendo in una frase quale parte viene dalle "
            "fonti e quale è conoscenza generale; non inventare mai dati recenti, numeri, nomi, date o fonti, e non rifiutare di rispondere "
            "solo perché gli estratti sono incompleti.")


def stamp(value: float | None) -> str:
    return datetime.fromtimestamp(value).astimezone().strftime("%d/%m/%Y") if value else "data non indicata"


def render(result: dict) -> str:
    status = result["status"]
    asked = datetime.fromtimestamp(result["at"]).astimezone().strftime("%d/%m/%Y %H:%M")
    if status == "disabled":
        return "La ricerca online è disattivata: non posso verificare questa informazione, quindi non la fornisco."
    if status == "empty":
        return "La domanda per la ricerca è vuota."
    if status == "unavailable":
        return (f"Ricerca online non raggiungibile alle {asked} ({', '.join(sorted(set(result['errors']))) or 'nessuna risposta'}): "
                "non posso verificare questa informazione, quindi non la fornisco. Dillo alla persona senza inventare.")
    if status == "no_results":
        return f"Ricerca online del {asked} per «{result['query']}»: nessuna fonte affidabile trovata. Dillo alla persona senza inventare."
    lines = [f"RICERCA ONLINE del {asked} per «{result['query']}»: {len(result['sources'])} fonti. {NO_GUESS}"]
    for index, source in enumerate(result["sources"], 1):
        lines.append(f"{index}. [{source['reliability']} · {stamp(source['published'])}] {source['title']} — {source['domain']}")
        if source["excerpt"]:
            lines.append(f"   {source['excerpt']}")
        lines.append(f"   {source['url']}")
    return "\n".join(lines)
