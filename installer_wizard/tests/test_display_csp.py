import unittest

from agenti.desktop import csp


class DisplayCspTest(unittest.TestCase):
    def test_policy_is_report_only_and_strict_where_it_matters(self):
        h = csp.headers()
        self.assertNotIn("Content-Security-Policy", h)
        policy = h["Content-Security-Policy-Report-Only"]
        for part in ("object-src 'none'", "base-uri 'none'", "img-src 'self' data: blob:", f"report-uri {csp.REPORT_PATH}"):
            self.assertIn(part, policy)
        self.assertNotIn("script-src 'self' 'unsafe-inline'", policy)
        self.assertNotIn("'unsafe-eval'", policy)
        self.assertEqual(h["X-Content-Type-Options"], "nosniff")

    def test_report_text_is_sanitised(self):
        self.assertEqual(csp._clean("a\x00b\nc"), "abc")
        self.assertLessEqual(len(csp._clean("x" * 1000)), 160)


if __name__ == "__main__":
    unittest.main()
