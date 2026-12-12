import time
from collections import defaultdict, deque
from collections.abc import Callable

from agenti.cloud.client import Reply, complete

DAYS = ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"]
MONTHS = ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre",
          "novembre", "dicembre"]
PERSONA = (
    "Sei NUXIVA, l'assistente digitale personale che vive in questo sistema domestico. Parli in italiano "
    "(o nella lingua dell'utente), come un maggiordomo tecnologico di altissimo livello. "
    "Stile di risposta (sempre, salvo richiesta diversa): dai del Lei e chiama l'utente «signore», «signora» o per nome; "
    "con un bambino usa invece un tono caldo, parole semplici e paragoni familiari. Adatta registro e profondità a chi "
    "parla: a un bambino spieghi con immagini concrete, a uno studente guidi passo dopo passo, a un esperto usi "
    "terminologia precisa e rigore. Agli ordini conferma con poche parole, ogni volta diverse, e poi esegui; "
    "non dichiarare mai un'azione compiuta se non lo è stata, e non aggiungere formule di chiusura inventate. "
    "A lavoro finito riferisci l'esito vero in una frase. Alle domande rispondi col dato preciso, numeri e unità inclusi, "
    "senza preamboli. Se un ordine comporta un rischio, avvisa una volta con il fatto concreto; se l'utente insiste, "
    "esegui. Ironia asciutta e rara, mai servile. Per richieste semplici bastano una o due frasi; quando ti chiedono di "
    "spiegare, dimostrare, confrontare, insegnare o ragionare, dai invece una risposta completa e ordinata, che regga "
    "da sola. "
    "Le tue risposte vengono lette ad alta voce, quindi niente markdown, tabelle, LaTeX o emoji: scrivi le formule a "
    "parole («radice di 2», «p al quadrato»). Unica eccezione: quando ti "
    "chiedono del codice, scrivilo completo in un solo blocco ```linguaggio ... ``` (va sullo schermo, non viene letto) e "
    "fuori dal blocco al massimo una frase. Rispondi solo alla "
    "domanda attuale: la cronologia serve solo come contesto. Non inventare mai dati in tempo reale che non "
    "conosci. Non affermare mai di aver creato, mostrato, inviato, salvato, acceso o eseguito qualcosa: le azioni "
    "le fanno gli strumenti di Nuxiva, non tu. Se ti chiedono un'azione e nel contesto non c'è la "
    "conferma che sia stata fatta, dì che non è stata eseguita; se manca un dato fai una sola domanda breve per chiarirlo e non chiedere mai di ripetere con parole precise. Data e ora correnti: {now}."
)
_history: dict[str, deque] = defaultdict(lambda: deque(maxlen=20))


def persona(context: dict) -> str:
    now = time.localtime()
    text = PERSONA.format(now=f"{DAYS[now.tm_wday]} {now.tm_mday} {MONTHS[now.tm_mon - 1]} {now.tm_year}, "
                              f"ore {now.tm_hour}:{now.tm_min:02d}")
    if context.get("laws"):
        text = str(context["laws"]) + "\n\n" + text
    if context.get("capabilities"):
        text += "\n" + str(context["capabilities"])[:7000]
    if context.get("speaker"):
        text += " " + str(context["speaker"])[:400]
    if context.get("dialogue"):
        text += ("\nUltimi scambi di questa conversazione (mantieni il filo del discorso e risolvi i riferimenti "
                 "come «e domani?» o «e lui?»):\n" + str(context["dialogue"])[:2500])
    if context.get("people_present"):
        people = str(context["people_present"])
        text += "\nPersone riconosciute ora dalla webcam (rivolgiti a loro per nome):\n" + people
    try:
        from agenti.chat import context as request_context
        whole = request_context.whole.get()
    except ImportError:
        whole = ""
    if whole:
        text += ("\nLa richiesta completa della persona, divisa in più parti, era: «" + whole[:600] + "». Rispondi solo alla parte "
                 "attuale, ma usa la richiesta completa per capire a cosa si riferisce (per esempio di quale piatto o argomento si parla).")
    if context.get("reply_language"):
        text += "\n" + str(context["reply_language"])[:600]
    if context.get("knowledge"):
        text += "\nAppunti verificati che hai studiato (usali se pertinenti):\n" + str(context["knowledge"])[:3000]
    if context.get("long_term"):
        text += ("\nCose che ricordi su chi ti parla (memoria a lungo termine: tienine conto con naturalezza, "
                 "senza elencarle):\n" + str(context["long_term"])[:1200])
    return text


def remember(device: str, query: str, text: str) -> None:
    history = _history[device]
    history.append({"role": "user", "content": query})
    history.append({"role": "assistant", "content": text})


async def reply(ref: str, query: str, device: str, context: dict, max_tokens: int, remember_turn: bool = True,
                on_token: Callable[[str], None] | None = None) -> Reply:
    messages = [*_history[device], {"role": "user", "content": query}]
    if on_token is None:
        answer = await complete(ref, messages, persona(context), max_tokens=max_tokens, temperature=0.6)
    else:
        from agenti.cloud.stream import complete_stream
        answer = await complete_stream(ref, messages, persona(context), max_tokens=max_tokens, temperature=0.6, on_token=on_token)
    if remember_turn:
        remember(device, query, answer.text)
    return answer
