import json
import logging
import socket
import threading
import time

from connection.client import endpoint

log = logging.getLogger("nuxiva.peer")

DISCOVER_PORT = 50505
LISTEN_SECONDS = 2.0
EVERY_SECONDS = 60.0
FIRST_WAIT_SECONDS = 45.0
MAX_REPLIES = 16
MAX_DATAGRAM = 1024


def masters(timeout: float = LISTEN_SECONDS, target: str = "255.255.255.255") -> list[str]:
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    found: list[str] = []
    try:
        sock.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
        sock.settimeout(timeout)
        sock.sendto(json.dumps({"nuxiva": "discover", "v": 1}).encode(), (target, DISCOVER_PORT))
        deadline = time.monotonic() + timeout
        while len(found) < MAX_REPLIES:
            left = deadline - time.monotonic()
            if left <= 0:
                break
            sock.settimeout(left)
            try:
                raw, addr = sock.recvfrom(MAX_DATAGRAM)
            except socket.timeout:
                break
            try:
                msg = json.loads(raw.decode("utf-8"))
            except (ValueError, UnicodeDecodeError):
                continue
            if isinstance(msg, dict) and msg.get("nuxiva") == "master" and addr[0] not in found:
                found.append(addr[0])
    except OSError as exc:
        log.info("Ricerca del server sulla rete locale non riuscita: %s", exc)
    finally:
        sock.close()
    return found


def candidates(ips: list[str], server: str) -> list[str]:
    _, port = endpoint(server)
    return [f"{ip}:{port}" for ip in ips]


class Rediscovery(threading.Thread):
    def __init__(self, client, is_online, offer, finder=masters, every: float = EVERY_SECONDS,
                 first_wait: float = FIRST_WAIT_SECONDS) -> None:
        super().__init__(daemon=True, name="rediscovery")
        self.client, self.is_online, self.offer, self.finder = client, is_online, offer, finder
        self.every, self.first_wait = every, first_wait
        self.stop_flag = threading.Event()

    def attempt(self) -> bool:
        if self.is_online():
            return False
        addrs = candidates(self.finder(), self.client.server)
        return bool(addrs) and bool(self.offer(addrs))

    def run(self) -> None:
        if self.stop_flag.wait(self.first_wait):
            return
        while not self.stop_flag.is_set():
            try:
                self.attempt()
            except (OSError, ValueError) as exc:
                log.warning("Ricerca del server interrotta: %s", exc)
            self.stop_flag.wait(self.every)

    def stop(self) -> None:
        self.stop_flag.set()
