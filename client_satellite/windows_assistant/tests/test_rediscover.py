import json
import socket
import threading
import unittest

from connection import rediscover


class FakeClient:
    server = "https://192.168.1.10:8443"


class RediscoveryTest(unittest.TestCase):

    def test_found_masters_keep_the_paired_port(self):
        self.assertEqual(rediscover.candidates(["192.168.1.20"], FakeClient.server), ["192.168.1.20:8443"])
        self.assertEqual(rediscover.candidates(["10.0.0.5"], "https://10.0.0.4"), ["10.0.0.5:443"])

    def test_offline_node_offers_what_the_broadcast_found(self):
        offered = []
        finder = lambda: ["192.168.1.20"]  # noqa: E731
        job = rediscover.Rediscovery(FakeClient(), lambda: False, lambda addrs: offered.append(addrs) or True, finder=finder)
        self.assertTrue(job.attempt())
        self.assertEqual(offered, [["192.168.1.20:8443"]])

    def test_online_node_does_not_search(self):
        calls = []
        job = rediscover.Rediscovery(FakeClient(), lambda: True, lambda addrs: True, finder=lambda: calls.append(1) or [])
        self.assertFalse(job.attempt())
        self.assertEqual(calls, [])

    def test_nothing_found_offers_nothing(self):
        job = rediscover.Rediscovery(FakeClient(), lambda: False, lambda addrs: self.fail("no offer expected"), finder=lambda: [])
        self.assertFalse(job.attempt())

    def test_broadcast_collects_only_master_replies(self):
        server = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        server.bind(("127.0.0.1", 0))
        port = server.getsockname()[1]

        def answer():
            data, addr = server.recvfrom(1024)
            self.assertEqual(json.loads(data)["nuxiva"], "discover")
            server.sendto(b"not json", addr)
            server.sendto(json.dumps({"nuxiva": "node"}).encode(), addr)
            server.sendto(json.dumps({"nuxiva": "master", "v": 1}).encode(), addr)
        worker = threading.Thread(target=answer, daemon=True)
        worker.start()
        original = rediscover.DISCOVER_PORT
        rediscover.DISCOVER_PORT = port
        try:
            self.assertEqual(rediscover.masters(timeout=1.0, target="127.0.0.1"), ["127.0.0.1"])
        finally:
            rediscover.DISCOVER_PORT = original
            worker.join(2)
            server.close()


if __name__ == "__main__":
    unittest.main()
