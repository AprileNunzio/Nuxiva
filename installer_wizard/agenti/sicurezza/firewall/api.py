import asyncio
import time

from fastapi import APIRouter, Depends, HTTPException, Request
from fastapi.responses import JSONResponse

from access import NO_CACHE, require_admin
from state import store as system_store

from agenti.firewall import model
from agenti.firewall.analyst import analyst
from agenti.firewall.defense import external as defense_external
from agenti.firewall.defense import routes as defense_routes
from agenti.firewall.defense.guardian import guardian
from agenti.firewall.defense.trust import TrustError, apply as apply_trust, trust
from agenti.firewall.applier import FirewallError, applier, render
from agenti.firewall.events import monitor
from agenti.firewall.nft import Block
from agenti.firewall import events as firewall_events
from agenti.firewall.store import store
from agenti.firewall import dns_api, scan_api

admin_routes = APIRouter()
admin_routes.include_router(defense_routes.router)
admin_routes.include_router(defense_external.router)
admin_routes.include_router(dns_api.router)
admin_routes.include_router(scan_api.router)
CONFIRM_SECONDS = 90
_changes = asyncio.Lock()


async def _body(request: Request) -> dict:
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "Richiesta non valida")
    return body


async def _change(user: str, reason: str, mutate, confirm: bool = True) -> dict:
    async with _changes:
        return await _apply_change(user, reason, mutate, confirm)


async def _apply_change(user: str, reason: str, mutate, confirm: bool) -> dict:
    with store.lock:
        store.checkpoint(reason)
        try:
            mutate()
        except (KeyError, TypeError, ValueError) as exc:
            store.rollback()
            raise HTTPException(400, str(exc).strip("'"))
        store.save()
    system_store.event("INFO", f"Firewall · {reason} (da {user})", "firewall")
    try:
        outcome = await applier.apply(reason, CONFIRM_SECONDS if confirm else 0)
    except FirewallError as exc:
        store.rollback()
        try:
            await applier.apply("ripristino dopo errore")
        except FirewallError as again:
            system_store.event("ERROR", f"Firewall: ripristino non riuscito: {again}", "firewall")
        raise HTTPException(400, f"nftables ha rifiutato la modifica: {exc}")
    return {"applied": outcome, **store.snapshot()}


@admin_routes.get("/api/firewall")
async def admin_firewall(request: Request, _: str = Depends(require_admin)):
    defense_routes.remember(request)
    from agenti.network.whois import names
    snap, alerts = store.snapshot(), list(monitor.alerts)[-50:]
    seen = [a["src"] for a in alerts] + [a["dst"] for a in alerts] + [b["address"] for b in snap["blocks"]]
    seen += [t.get("host") for t in (monitor.summary.get("top_talkers") or [])]
    return JSONResponse({**snap, "status": applier.status(), "engine": {"connected": monitor.connected},
                         "summary": monitor.summary, "alerts": alerts, "names": names(seen),
                         "reports": list(analyst.reports)[-10:], "defense": guardian.snapshot()}, headers=NO_CACHE)


@admin_routes.put("/api/firewall/policy")
async def admin_policy(request: Request, user: str = Depends(require_admin)):
    body = await _body(request)

    def mutate():
        store.policy = model.policy(body, store.policy)

    return await _change(user, f"politica aggiornata (modalità {body.get('mode', store.policy.mode)})", mutate)


@admin_routes.post("/api/firewall/rules")
async def admin_rule_create(request: Request, user: str = Depends(require_admin)):
    body = {**await _body(request), "id": ""}

    def mutate():
        rule = model.rule(body)
        store.rules[rule.id] = rule

    return await _change(user, f"nuova regola {body.get('action', '')} {body.get('comment', '')}".strip(), mutate)


@admin_routes.put("/api/firewall/rules/{rid}")
async def admin_rule_update(rid: str, request: Request, user: str = Depends(require_admin)):
    body = {**await _body(request), "id": rid}

    def mutate():
        if rid not in store.rules:
            raise KeyError("regola sconosciuta")
        store.rules[rid] = model.rule(body)

    return await _change(user, f"regola {rid} modificata", mutate)


@admin_routes.delete("/api/firewall/rules/{rid}")
async def admin_rule_delete(rid: str, user: str = Depends(require_admin)):
    def mutate():
        store.rules.pop(rid)

    return await _change(user, f"regola {rid} eliminata", mutate)


@admin_routes.put("/api/firewall/sets/{name}")
async def admin_set_update(name: str, request: Request, user: str = Depends(require_admin)):
    body = await _body(request)

    def mutate():
        store.sets[name] = model.address_set(name, body.get("entries") or [])

    return await _change(user, f"gruppo {name} aggiornato", mutate)


@admin_routes.delete("/api/firewall/sets/{name}")
async def admin_set_delete(name: str, user: str = Depends(require_admin)):
    def mutate():
        if any(a.family == "set" and a.value == name for r in store.rules.values() for a in r.sources + r.destinations):
            raise ValueError("il gruppo è usato da una regola")
        store.sets.pop(name)

    return await _change(user, f"gruppo {name} eliminato", mutate)


@admin_routes.post("/api/firewall/blocks")
async def admin_block(request: Request, user: str = Depends(require_admin)):
    body = await _body(request)
    minutes = max(0, min(int(body.get("minutes") or 0), 525_600))

    def mutate():
        address = model.address(str(body.get("address") or ""))
        if address.family == "set":
            raise ValueError("si può bloccare un indirizzo o un MAC, non un gruppo")
        if address.value in firewall_events.protected():
            raise ValueError("questo indirizzo è il server o il router: bloccarlo ti taglierebbe fuori")
        if store.trusted(address):
            raise ValueError("questo dispositivo è attendibile: toglilo dagli attendibili prima di bloccarlo")
        expires = time.time() + minutes * 60 if minutes else 0.0
        store.blocks[address.value] = Block(address, expires, model.comment(body.get("reason") or "manuale"))

    return await _change(user, f"blocco di {body.get('address')}", mutate, confirm=False)


@admin_routes.get("/api/firewall/trusted")
async def admin_trusted(_: str = Depends(require_admin)):
    return JSONResponse({"devices": trust.listing()}, headers=NO_CACHE)


@admin_routes.post("/api/firewall/trusted/requests")
async def admin_trust_request(request: Request, user: str = Depends(require_admin)):
    body = await _body(request)
    try:
        return trust.request(str(body.get("address") or ""), str(body.get("label") or ""), user)
    except ValueError as exc:
        raise HTTPException(400, str(exc))


@admin_routes.post("/api/firewall/trusted/requests/{rid}/confirm")
async def admin_trust_confirm(rid: str, request: Request, user: str = Depends(require_admin)):
    body = await _body(request)
    try:
        entry = trust.confirm(rid[:32], str(body.get("code") or ""), body.get("accept_risks") is True)
    except TrustError as exc:
        raise HTTPException(409, str(exc))
    async with _changes:
        try:
            await apply_trust(entry["addresses"], True, user, entry["label"])
        except FirewallError as exc:
            raise HTTPException(400, f"nftables ha rifiutato la modifica: {exc}")
    return {"devices": trust.listing(), **store.snapshot()}


@admin_routes.put("/api/firewall/trusted")
async def admin_trust(request: Request, user: str = Depends(require_admin)):
    body = await _body(request)
    if body.get("trusted"):
        raise HTTPException(428, "Serve una conferma esplicita: usa /api/firewall/trusted/requests")
    return await admin_untrust(str(body.get("address") or ""), user)


@admin_routes.delete("/api/firewall/trusted/{address:path}")
async def admin_untrust(address: str, user: str = Depends(require_admin)):
    try:
        target = model.text_of(model.address(address))
    except ValueError as exc:
        raise HTTPException(400, str(exc))
    async with _changes:
        try:
            await apply_trust([target], False, user)
        except FirewallError as exc:
            raise HTTPException(400, f"nftables ha rifiutato la modifica: {exc}")
    return {"devices": trust.listing(), **store.snapshot()}


@admin_routes.delete("/api/firewall/blocks/{address:path}")
async def admin_unblock(address: str, user: str = Depends(require_admin)):
    def mutate():
        store.blocks.pop(model.address(address).value)

    return await _change(user, f"sblocco di {address}", mutate, confirm=False)


@admin_routes.post("/api/firewall/geo/refresh")
async def admin_geo_refresh(user: str = Depends(require_admin)):
    from agenti.firewall.defense.geo import GeoError, refresh
    try:
        outcome = await refresh()
    except (GeoError, OSError) as exc:
        raise HTTPException(502, f"aggiornamento non riuscito: {exc}")
    system_store.event("INFO", f"Firewall · database dei paesi aggiornato da {user}: {outcome}", "firewall")
    return outcome


@admin_routes.get("/api/firewall/preview")
async def admin_preview(_: str = Depends(require_admin)):
    return {"script": render()}


@admin_routes.post("/api/firewall/confirm")
async def admin_confirm(user: str = Depends(require_admin)):
    confirmed = applier.confirm()
    if confirmed:
        system_store.event("INFO", f"Firewall: modifica confermata da {user}", "firewall")
    return {"confirmed": confirmed}


@admin_routes.post("/api/firewall/rollback")
async def admin_rollback(user: str = Depends(require_admin)):
    entry = store.rollback()
    if entry is None:
        raise HTTPException(404, "Nessuna configurazione precedente")
    applier.confirm()
    try:
        await applier.apply(f"ripristino richiesto da {user}")
    except FirewallError as exc:
        raise HTTPException(400, f"nftables ha rifiutato il ripristino: {exc}")
    return {"restored": entry["reason"], **store.snapshot()}


@admin_routes.post("/api/firewall/analyze")
async def admin_analyze(user: str = Depends(require_admin)):
    report = await analyst.analyse(f"richiesta di {user}")
    if report is None:
        raise HTTPException(409, "Analisi non disponibile: nessun dato recente, analisi già in corso o nessun modello")
    return report


@admin_routes.post("/api/firewall/reports/{rid}")
async def admin_report_decision(rid: str, request: Request, user: str = Depends(require_admin)):
    report = analyst.find(rid)
    if report is None:
        raise HTTPException(404, "Analisi sconosciuta")
    if report["status"] != "pending":
        raise HTTPException(409, "Analisi già gestita")
    body = await _body(request)
    if not body.get("approve"):
        report["status"] = f"rifiutato da {user}"
        return report
    chosen = body.get("actions")
    actions = [a for i, a in enumerate(report["actions"]) if not isinstance(chosen, list) or i in chosen]
    try:
        done = await analyst.apply(report, actions, user)
    except FirewallError as exc:
        raise HTTPException(400, f"nftables ha rifiutato la modifica: {exc}")
    return {**report, "done": done}
