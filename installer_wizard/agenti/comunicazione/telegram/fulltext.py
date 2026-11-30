LIMIT = 3500
TEXT_PANELS = ("text", "list")


def _list_lines(panel: dict) -> list[str]:
    lines = []
    for item in panel.get("items") or []:
        label = str(item.get("label") or "").strip()
        value = str(item.get("value") or "").strip()
        if label:
            lines.append(f"• {label}" + (f": {value}" if value else ""))
    return lines


def panels_text(ui: dict) -> str:
    blocks = []
    for panel in (ui or {}).get("panels") or []:
        kind = panel.get("type")
        if kind not in TEXT_PANELS:
            continue
        body = str(panel.get("body") or "").strip() if kind == "text" else "\n".join(_list_lines(panel))
        if not body:
            continue
        title = str(panel.get("title") or "").strip()
        blocks.append(f"{title}\n{body}" if title else body)
    return "\n\n".join(blocks)


def chunks(text: str, limit: int = LIMIT) -> list[str]:
    parts, current = [], ""
    for paragraph in text.split("\n\n"):
        while len(paragraph) > limit:
            cut = paragraph.rfind(" ", 0, limit)
            cut = cut if cut > 0 else limit
            if current:
                parts.append(current)
                current = ""
            parts.append(paragraph[:cut].strip())
            paragraph = paragraph[cut:].strip()
        candidate = f"{current}\n\n{paragraph}" if current else paragraph
        if len(candidate) > limit:
            parts.append(current)
            current = paragraph
        else:
            current = candidate
    if current:
        parts.append(current)
    return [p for p in parts if p]
