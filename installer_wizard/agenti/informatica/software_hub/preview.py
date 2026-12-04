import asyncio
from pathlib import Path

from agenti.software_hub import raster

MAX_BYTES = 8 * 2 ** 20
TYPES = {".png", ".jpg", ".jpeg", ".webp"}


async def show(files: list[dict], caption: str) -> dict | None:
    from agenti.desktop.media import images, service
    from agenti.desktop.media.vault import vault
    for item in files:
        path = Path(item["path"])
        suffix = path.suffix.lower()
        if suffix in raster.suffixes():
            data = await raster.to_png(path)
            if data is None:
                continue
        elif suffix not in TYPES or path.is_symlink() or not path.is_file() or path.stat().st_size > MAX_BYTES:
            continue
        else:
            data = await asyncio.to_thread(path.read_bytes)
        picture = await asyncio.to_thread(images.sanitize, data)
        card = {"kind": "image", "src": vault.url(vault.put(picture.data, picture.mime)), "w": picture.width, "h": picture.height,
                "caption": caption[:240], "source": "Nuxiva", "host": "Nuxiva"}
        service.show(card)
        return {"shown": item["name"], "w": picture.width, "h": picture.height}
    return None
