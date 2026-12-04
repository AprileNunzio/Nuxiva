import ipaddress
from urllib.parse import urlparse

from agenti.mcpclient import store
from agenti.software_hub import catalog

LOOPBACK_NAMES = frozenset({"localhost"})


def loopback_url(url: str) -> str:
    parsed = urlparse(str(url).strip())
    host = parsed.hostname or ""
    try:
        local = ipaddress.ip_address(host).is_loopback
    except ValueError:
        local = host in LOOPBACK_NAMES
    if parsed.scheme not in ("http", "https") or not local or parsed.username or parsed.password:
        raise ValueError("bridge_must_be_loopback")
    return parsed.geturl()


def connect(app_id: str, url: str, token: str = "") -> dict:
    app = catalog.get(app_id)
    address = loopback_url(url)
    existing = [row for row in store.load().values() if row.get("url") == address]
    if existing:
        return {"status": "already_connected", "app": app["id"]}
    server_id = store.add(f"{app['name']} locale"[:40], address, token, trusted=False, lan=False)
    return {"status": "connected", "app": app["id"], "server": server_id, "trusted": False,
            "note": "gli strumenti del programma chiedono conferma finché non li approvi dal pannello dei server MCP"}
