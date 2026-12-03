import functools
import re
import shutil
import subprocess
from urllib.parse import urlsplit

NETWORK_PROTOCOLS = "pipe,http,https,httpproxy,tcp,tls,udp,rtp,srtp,crypto"
_UNSAFE = re.compile(r"[\x00-\x1f\x7f]")


def rtsp(url: str) -> bool:
    return url.lower().startswith(("rtsp://", "rtsps://"))


def has_credentials(url: str) -> bool:
    try:
        parts = urlsplit(url)
    except ValueError:
        return False
    return bool(parts.username or parts.password)


@functools.cache
def concat_supported() -> bool:
    exe = shutil.which("ffmpeg")
    if not exe:
        return False
    try:
        out = subprocess.run([exe, "-hide_banner", "-version"], capture_output=True, timeout=10, check=False).stdout
    except (OSError, subprocess.SubprocessError):
        return False
    match = re.search(rb"ffmpeg version n?(\d+)\.", out)
    return bool(match) and int(match.group(1)) >= 5


def hidden(url: str) -> bool:
    return has_credentials(url) and not _UNSAFE.search(url) and concat_supported()


def feed(url: str) -> bytes | None:
    if not hidden(url):
        return None
    quoted = url.replace("'", "'\\''")
    lines = ["ffconcat version 1.0", f"file '{quoted}'"]
    if rtsp(url):
        lines.append("option rtsp_transport tcp")
    return ("\n".join(lines) + "\n").encode("utf-8")


def input_args(url: str) -> list[str]:
    if hidden(url):
        return ["-protocol_whitelist", NETWORK_PROTOCOLS, "-f", "concat", "-safe", "0", "-i", "pipe:0"]
    if rtsp(url):
        return ["-rtsp_transport", "tcp", "-i", url]
    return ["-i", url]
