import re

from agenti.authz import gate
from agenti.authz.principal import acting
from agenti.experts import power_chat, routing, service
from agenti.experts.model import Expert, ExpertError, clean
from agenti.experts.store import experts

FACE = {"mode": "face"}
PIVOT = "it"
DEFAULT_TOOLS = ["now", "web_research"]
ROLE_RE = re.compile(
    r"(?:esperto|esperta|specialista|expert|specialist)\s+(?:di|in|del|della|dei|degli|delle|per|of|for)?\s*"
    r"([^,.;:!?]+?)(?=\s+(?:specializzat[oa]|con\s+focus|che\s+si\s+occupa|specialized|focused)\b|[,.;:!?]|$)",
    re.I,
)
SPEC_RE = re.compile(r"(?:specializzat[oa]\s+in|con\s+focus\s+su|che\s+si\s+occupa\s+di|specialized\s+in|focused\s+on)\s+([^.!?\n]+)", re.I)


def _create_spec(text: str) -> tuple[str, str]:
    role_match = ROLE_RE.search(text)
    spec_match = SPEC_RE.search(text)
    topic = clean(role_match.group(1) if role_match else "", 55)
    role = f"Esperto di {topic}" if topic else "Esperto dedicato"
    specialty = clean(spec_match.group(1) if spec_match else topic or text, 220)
    if len(specialty) < 3:
        specialty = role
    return role, specialty


async def _create_from_text(text: str) -> tuple[str, dict]:
    decision = gate.tool("expert_create", {"text": text[:200]})
    if not decision.allowed:
        return gate.refusal(decision), FACE
    role, specialty = _create_spec(text)
    known = service.known_tools()
    tools = [t for t in DEFAULT_TOOLS if t in known]
    try:
        expert = service.create({"role": role, "specialty": specialty, "tools": tools},
                                PIVOT, acting().slug or "chat")
    except ExpertError as exc:
        return f"Non sono riuscito a creare l'esperto: {exc}.", FACE
    return (f"Ho creato il nuovo esperto «{expert.role}» (id: {expert.id}), specializzato in {expert.specialty}. "
            "Puoi fargli domande direttamente o gestirlo dalla sezione Agenti."), FACE


async def run(expert: Expert, text: str) -> tuple[str, dict] | None:
    try:
        out = await service.ask(expert.id, text, PIVOT, origin="ceo")
    except service.ExpertBusy:
        return None
    if out.get("pending"):
        tool = out["pending"]["tool"]
        return (f"«{expert.role}» vuole usare lo strumento «{tool}» e serve la sua conferma: "
                "la trova nella pagina Agenti della console."), FACE
    return out["text"], FACE


async def answer(text: str) -> tuple[str, dict]:
    try:
        return await power_chat.answer(text)
    except LookupError:
        pass
    if routing.CREATE_EXPERT.search(routing.flat(text)):
        return await _create_from_text(text)
    expert = routing.route(experts.all(), text)
    if expert is None:
        raise LookupError("experts")
    found = await run(expert, text)
    if found is None:
        return f"«{expert.role}» sta già lavorando a un'altra richiesta: riprovi tra poco.", FACE
    return found
