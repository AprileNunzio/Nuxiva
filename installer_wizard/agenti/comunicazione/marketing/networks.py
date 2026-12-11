import re
import uuid
from datetime import datetime, timezone

import httpx

from config import env_get

from agenti.research.safeweb import WebError, check

TIMEOUT = 20.0
LINK = re.compile(r"https?://[^\s<>\"]+")
TAG = re.compile(r"(?<![\w#])#([^\s#.,;:!?()\[\]{}<>\"']{1,64})")


class NotConfigured(Exception):
    pass


def _secret(name: str) -> str:
    value = env_get(name, "").strip()
    if not value:
        raise NotConfigured(name)
    return value


async def _base(url: str) -> str:
    clean = url.rstrip("/")
    if not clean.startswith("https://"):
        raise WebError("blocked_url")
    await check(clean)
    return clean


async def post_mastodon(posts: list[str]) -> list[str]:
    base = await _base(_secret("NUXIVA_MASTODON_URL"))
    headers = {"Authorization": f"Bearer {_secret('NUXIVA_MASTODON_TOKEN')}"}
    links: list[str] = []
    reply_to = None
    async with httpx.AsyncClient(timeout=TIMEOUT, follow_redirects=False) as client:
        for text in posts:
            body = {"status": text, "visibility": "public", **({"in_reply_to_id": reply_to} if reply_to else {})}
            response = await client.post(f"{base}/api/v1/statuses", json=body, headers={**headers, "Idempotency-Key": uuid.uuid4().hex})
            response.raise_for_status()
            data = response.json()
            reply_to = str(data["id"])
            links.append(str(data.get("url") or ""))
    return links


def facets(text: str) -> list[dict]:
    raw = text.encode("utf-8")
    out = []
    for match in LINK.finditer(text):
        uri = match.group(0).rstrip(".,;:!?)")
        start = len(text[: match.start()].encode("utf-8"))
        out.append({"index": {"byteStart": start, "byteEnd": start + len(uri.encode("utf-8"))},
                    "features": [{"$type": "app.bsky.richtext.facet#link", "uri": uri}]})
    spans = [(f["index"]["byteStart"], f["index"]["byteEnd"]) for f in out]
    for match in TAG.finditer(text):
        start = len(text[: match.start()].encode("utf-8"))
        end = start + len(match.group(0).encode("utf-8"))
        if end <= len(raw) and not any(a <= start < b for a, b in spans):
            out.append({"index": {"byteStart": start, "byteEnd": end},
                        "features": [{"$type": "app.bsky.richtext.facet#tag", "tag": match.group(1)}]})
    return out


async def post_bluesky(posts: list[str]) -> list[str]:
    base = await _base(env_get("NUXIVA_BLUESKY_PDS", "https://bsky.social"))
    async with httpx.AsyncClient(timeout=TIMEOUT, follow_redirects=False) as client:
        session = await client.post(f"{base}/xrpc/com.atproto.server.createSession",
                                    json={"identifier": _secret("NUXIVA_BLUESKY_HANDLE"), "password": _secret("NUXIVA_BLUESKY_APP_PASSWORD")})
        session.raise_for_status()
        auth = session.json()
        headers = {"Authorization": f"Bearer {auth['accessJwt']}"}
        root = parent = None
        links: list[str] = []
        for text in posts:
            record = {"$type": "app.bsky.feed.post", "text": text, "createdAt": datetime.now(timezone.utc).isoformat().replace("+00:00", "Z"),
                      "facets": facets(text)}
            if root and parent:
                record["reply"] = {"root": root, "parent": parent}
            response = await client.post(f"{base}/xrpc/com.atproto.repo.createRecord", headers=headers,
                                         json={"repo": auth["did"], "collection": "app.bsky.feed.post", "record": record})
            response.raise_for_status()
            ref = {"uri": response.json()["uri"], "cid": response.json()["cid"]}
            root = root or ref
            parent = ref
            links.append(f"https://bsky.app/profile/{auth['handle']}/post/{ref['uri'].rsplit('/', 1)[-1]}")
    return links


PUBLISHERS = {"mastodon": post_mastodon, "bluesky": post_bluesky}
