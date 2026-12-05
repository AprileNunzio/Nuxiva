from agenti.agent.registry import present, tool

ZOOM_CITY = 12
ZOOM_STREET = 16


@tool("show_map", "mostra sullo schermo la mappa di un luogo qualsiasi (città, via, monumento, indirizzo) con OpenStreetMap",
      {"place": "il luogo da mostrare, per esempio Roma oppure via Toledo 10, Napoli"})
async def show_map(place: str) -> str:
    from agenti.location.locator import search
    query = " ".join(str(place or "").split())[:160]
    found = await search(query, 1)
    if not found:
        return f"non trovo «{query}» sulla mappa: serve anche la città?"
    hit = found[0]
    detailed = any(c.isdigit() for c in query) or "," in query
    data = {"title": hit["name"], "detail": hit.get("detail", "")[:120], "lat": hit["lat"], "lon": hit["lon"],
            "zoom": ZOOM_STREET if detailed else ZOOM_CITY}
    present({"mode": "focus", "title": hit["name"], "subtitle": data["detail"],
             "panels": [{"type": "placemap", "title": "", "data": data}]})
    where = f"{hit['name']}, {data['detail']}" if data["detail"] else hit["name"]
    return f"mappa di {where} mostrata sullo schermo ({hit['lat']:.4f}, {hit['lon']:.4f})"
