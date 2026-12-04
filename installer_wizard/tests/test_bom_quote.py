import asyncio
import json
import unittest
from unittest import mock

from agenti.sourcing import quote, service
from agenti.sourcing.tools import sourcing_tools


def run(coro):
    return asyncio.run(coro)


def found(name, price, profile="economico"):
    return {"status": "ok", "candidates": [{"name": name, "price": price, "currency": "EUR", "supplier": "", "profile": profile, "connection": "I2C",
                                            "source": {"n": 1, "url": "https://s.example", "domain": "s.example"}}]}


class PriceTest(unittest.TestCase):
    def test_prices_are_read_in_both_notations(self):
        self.assertEqual(quote.unit_price("4,50 €"), 4.5)
        self.assertEqual(quote.unit_price("1.234,50"), 1234.5)
        self.assertEqual(quote.unit_price("$1,234.50"), 1234.5)
        self.assertEqual(quote.unit_price("12"), 12.0)
        for bad in ("", "gratis", "0", None):
            self.assertIsNone(quote.unit_price(bad))


class QuoteTest(unittest.TestCase):
    def test_only_priced_lines_enter_the_total_and_the_rest_is_reported(self):
        async def find(part, need, profile, think):
            if part == "sensore":
                return found("INA219", "4,50")
            if part == "scheda":
                return found("ESP32", "")
            raise service.SourcingError("boom")

        engine = mock.Mock(return_value=json.dumps({"kind": "cost_rollup", "verdict": "pass", "values": {"subtotal": 18.0}}))
        items = [{"name": "sensore", "qty": 4}, {"name": "scheda", "qty": 1}, {"name": "x", "qty": 1}, {"name": "", "qty": 1}, {"name": "y", "qty": -2}]
        with mock.patch.object(service, "find", find), mock.patch("native_module.feature", return_value=engine):
            out = run(quote.quote(items, "economico", None, 100.0))
        self.assertEqual([r["choice"] for r in out["lines"]], ["INA219"])
        self.assertEqual(len(out["unpriced"]), 2)
        sent = json.loads(engine.call_args.args[0])
        self.assertEqual(sent["items"], [{"name": "INA219", "qty": 4.0, "unit_price": 4.5}])
        self.assertEqual(sent["budget"], 100.0)
        self.assertTrue(out["review_required"])

    def test_empty_bom_and_unknown_profile_are_errors(self):
        with self.assertRaises(service.SourcingError):
            run(quote.quote([], "economico", None))
        with self.assertRaises(service.SourcingError):
            run(quote.quote([{"name": "a", "qty": 1}], "lusso", None))

    def test_tool_returns_errors_as_text(self):
        self.assertTrue(run(sourcing_tools.bom_quote("[]")).startswith("ERRORE"))
        self.assertTrue(run(sourcing_tools.bom_quote("non json")).startswith("ERRORE"))
        self.assertTrue(run(sourcing_tools.bom_quote("[]", "entrambi", "abc")).startswith("ERRORE"))


if __name__ == "__main__":
    unittest.main()
