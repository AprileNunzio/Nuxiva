import unittest
from unittest.mock import patch

from agenti.cameras import secret_source

URL = "rtsp://admin:s3gr'eto@192.168.1.20:554/s1"


class TestCameraSecretSource(unittest.TestCase):
    def setUp(self):
        patcher = patch.object(secret_source, "concat_supported", return_value=True)
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_credentials_never_reach_the_command_line(self):
        args = secret_source.input_args(URL)
        self.assertNotIn(URL, " ".join(args))
        self.assertNotIn("s3gr", " ".join(args))
        self.assertEqual(args[-2:], ["-i", "pipe:0"])
        self.assertNotIn("file", args[args.index("-protocol_whitelist") + 1].split(","))

    def test_feed_carries_the_url_quoted_and_tcp_transport(self):
        feed = secret_source.feed(URL).decode()
        self.assertTrue(feed.startswith("ffconcat version 1.0\n"))
        self.assertIn("file 'rtsp://admin:s3gr'\\''eto@192.168.1.20:554/s1'", feed)
        self.assertIn("option rtsp_transport tcp", feed)

    def test_urls_without_credentials_stay_plain(self):
        self.assertIsNone(secret_source.feed("rtsp://10.0.0.5/s"))
        self.assertEqual(secret_source.input_args("rtsp://10.0.0.5/s"), ["-rtsp_transport", "tcp", "-i", "rtsp://10.0.0.5/s"])

    def test_control_characters_cannot_inject_directives(self):
        evil = "rtsp://a:b@10.0.0.5/s'\nfile '/etc/shadow"
        self.assertIsNone(secret_source.feed(evil))

    def test_old_ffmpeg_keeps_working(self):
        with patch.object(secret_source, "concat_supported", return_value=False):
            self.assertIsNone(secret_source.feed(URL))
            self.assertIn(URL, secret_source.input_args(URL))


if __name__ == "__main__":
    unittest.main()
