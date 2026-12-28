import tempfile
import unittest
import unittest.mock
from datetime import datetime, timedelta, timezone
from pathlib import Path

from agenti.sports import commands, events, football, formula1, speech
from agenti.sports.prefs import SportsPrefs, clean

NOW = datetime(2026, 10, 11, 15, 30, tzinfo=timezone.utc)


def espn_event(state="in", home=0, away=0, details=None, start="2026-10-11T16:00Z"):
    return {"id": "401", "date": start, "competitions": [{
        "status": {"displayClock": "34'", "type": {"state": state, "shortDetail": "34'"}},
        "venue": {"fullName": "Maradona"}, "details": details or [],
        "competitors": [
            {"homeAway": "home", "score": str(home), "team": {"id": "114", "displayName": "Napoli", "shortDisplayName": "Napoli", "abbreviation": "NAP", "color": "12a0d7"}},
            {"homeAway": "away", "score": {"value": float(away), "displayValue": str(away)}, "team": {"id": "110", "displayName": "Internazionale", "shortDisplayName": "Inter", "abbreviation": "INT", "color": "zz"}}]}]}


GOAL = {"scoringPlay": True, "clock": {"displayValue": "34'"}, "team": {"id": "114"}, "athletesInvolved": [{"displayName": "Lukaku"}]}


class ParseTest(unittest.TestCase):
    def test_event_both_score_shapes_and_sanitised_color(self):
        m = football.parse_event(espn_event(home=2, away=1, details=[GOAL]), "ita.1")
        self.assertEqual((m["home"]["score"], m["away"]["score"]), (2, 1))
        self.assertEqual(m["away"]["color"], "")
        self.assertEqual(m["events"][0], {"kind": "goal", "minute": "34'", "side": "home", "player": "Lukaku", "own_goal": False, "penalty": False})

    def test_incomplete_event_is_skipped(self):
        self.assertIsNone(football.parse_event({"competitions": [{"competitors": []}]}, "ita.1"))

    def test_standings(self):
        data = {"children": [{"standings": {"entries": [
            {"team": {"id": "2", "displayName": "B"}, "stats": [{"name": "rank", "value": 2}, {"name": "points", "value": 10}]},
            {"team": {"id": "1", "displayName": "A"}, "stats": [{"name": "rank", "value": 1}, {"name": "points", "value": 13}]}]}}]}
        self.assertEqual([r["id"] for r in football.parse_standings(data)], ["1", "2"])

    def test_league_and_team_validation(self):
        for code in ("ita.1", "uefa.europa.conf", "ita.coppa_italia"):
            self.assertEqual(football.check_league(code), code)
        with self.assertRaises(ValueError):
            football.check_league("../../etc")
        with self.assertRaises(ValueError):
            football.check_team("12a")


class DiffTest(unittest.TestCase):
    def snap(self, **kw):
        m = football.parse_event(espn_event(**kw), "ita.1")
        return {m["id"]: m}

    def test_goal_kickoff_final(self):
        pre, live0 = self.snap(state="pre"), self.snap(state="in")
        self.assertEqual([e["kind"] for e in events.diff(pre, live0, NOW)], ["kickoff"])
        goal = events.diff(live0, self.snap(state="in", home=1, details=[GOAL]), NOW)
        self.assertEqual(goal[0]["kind"], "goal")
        self.assertIn("Lukaku", goal[0]["text"])
        final = events.diff(self.snap(state="in", home=1), self.snap(state="post", home=1), NOW)
        self.assertEqual([e["kind"] for e in final], ["final"])

    def test_kickoff_soon_only_inside_window(self):
        soon = events.diff({}, self.snap(state="pre", start="2026-10-11T15:40Z"), NOW)
        self.assertEqual([e["kind"] for e in soon], ["soon"])
        self.assertEqual(events.diff({}, self.snap(state="pre", start="2026-10-11T18:00Z"), NOW), [])

    def test_first_snapshot_announces_nothing_live(self):
        self.assertEqual(events.diff({}, self.snap(state="in", home=3), NOW), [])


class FormulaOneTest(unittest.TestCase):
    RACE = {"round": "18", "raceName": "Italian GP", "date": "2026-10-11", "time": "13:00:00Z",
            "Circuit": {"circuitName": "Monza", "Location": {"locality": "Monza", "country": "Italy"}},
            "Qualifying": {"date": "2026-10-10", "time": "14:00:00Z"}}

    def test_parse_and_live_session(self):
        race = formula1.parse_race(self.RACE)
        self.assertEqual([s["name"] for s in race["sessions"]], ["Qualifiche", "Gara"])
        live = formula1.next_weekend([race], datetime(2026, 10, 11, 13, 30, tzinfo=timezone.utc))
        self.assertEqual(live["live"]["name"], "Gara")
        before = formula1.next_weekend([race], datetime(2026, 10, 9, tzinfo=timezone.utc))
        self.assertEqual(before["next_session"]["name"], "Qualifiche")
        self.assertIsNone(formula1.next_weekend([race], datetime(2026, 10, 12, tzinfo=timezone.utc)))


class PrefsTest(unittest.TestCase):
    def test_clean_rejects_bad_teams_and_filters_codes(self):
        with self.assertRaises(ValueError):
            clean({"teams": [{"league": "x", "id": "1"}]})
        out = clean({"teams": [{"league": "ita.1", "id": "114", "name": "<b>Napoli</b>", "color": "nope"}] * 2,
                     "f1_drivers": ["lec", "toolong", "HAM"]})
        self.assertEqual(len(out["teams"]), 1)
        self.assertEqual(out["teams"][0]["name"], "bNapoli/b")
        self.assertEqual(out["f1_drivers"], ["LEC", "HAM"])

    def test_store_followed_and_corrupt_file(self):
        with tempfile.TemporaryDirectory() as root:
            path, key = Path(root) / "sports.sealed", Path(root) / "sports.key"
            store = SportsPrefs(path, key)
            store.put("mario", {"teams": [{"league": "ita.1", "id": "114", "name": "Napoli"}], "f1": True})
            self.assertEqual(SportsPrefs(path, key).followed_teams()[("ita.1", "114")]["fans"], ["mario"])
            self.assertNotIn(b"Napoli", path.read_bytes())
            path.write_bytes(b"broken")
            self.assertEqual(SportsPrefs(path, key).everyone(), {})
            self.assertTrue(path.with_suffix(".corrotto").exists())

    def test_people_are_isolated(self):
        with tempfile.TemporaryDirectory() as root:
            store = SportsPrefs(Path(root) / "s.sealed", Path(root) / "k")
            napoli = {"league": "ita.1", "id": "114", "name": "Napoli"}
            inter = {"league": "ita.1", "id": "110", "name": "Inter"}
            store.put("mario", {"teams": [napoli], "tv": {"football": "DAZN 1 HD"}, "picks": {"hockey": ["Bruins", "Bruins"]}})
            store.put("lucia", {"teams": [inter]})
            self.assertEqual([t["id"] for t in store.get("mario")["teams"]], ["114"])
            self.assertEqual([t["id"] for t in store.get("lucia")["teams"]], ["110"])
            self.assertEqual(store.get("mario")["picks"], {"hockey": ["Bruins"]})
            self.assertEqual(store.get("lucia")["tv"], {})
            self.assertTrue(store.forget("mario"))
            self.assertEqual(store.get("mario")["teams"], [])
            self.assertEqual([t["id"] for t in SportsPrefs(Path(root) / "s.sealed", Path(root) / "k").get("lucia")["teams"]], ["110"])

    def test_legacy_plaintext_is_migrated_and_removed(self):
        with tempfile.TemporaryDirectory() as root:
            legacy = Path(root) / "sports.json"
            legacy.write_text('{"household": {"teams": [{"league": "ita.1", "id": "114", "name": "Napoli"}]}, "mario": {"f1": true}, "../x": {}}', encoding="utf-8")
            path, key = Path(root) / "sports.sealed", Path(root) / "k"
            store = SportsPrefs(path, key, legacy)
            self.assertEqual(store.get("_casa")["teams"][0]["id"], "114")
            self.assertTrue(store.get("mario")["f1"])
            self.assertFalse(legacy.exists())
            self.assertNotIn(b"Napoli", path.read_bytes())
            self.assertEqual(SportsPrefs(path, key).get("_casa")["teams"][0]["id"], "114")


class VoiceTest(unittest.TestCase):
    TEAMS = [{"league": "ita.1", "id": "110", "name": "Internazionale", "short": "Inter"},
             {"league": "ita.1", "id": "104", "name": "AS Roma", "short": "Roma"},
             {"league": "ita.1", "id": "103", "name": "AC Milan", "short": "Milan"}]

    def test_team_aliases(self):
        self.assertEqual(commands.find_team("com è finita l'inter?", self.TEAMS)["id"], "110")
        self.assertEqual(commands.find_team("risultato della roma", self.TEAMS)["id"], "104")
        self.assertIsNone(commands.find_team("che tempo fa domani", self.TEAMS))

    def test_league_words_need_whole_words(self):
        self.assertEqual(commands.find_league("classifica della serie a").code, "ita.1")
        self.assertEqual(commands.find_league("risultati di hockey").code, "nhl")
        self.assertIsNone(commands.find_league("è obbligatorio"))

    def test_f1_trigger(self):
        self.assertTrue(commands.find_f1("Quando corre la Formula 1?"))
        self.assertFalse(commands.find_f1("accendi la luce"))


class SpeechTest(unittest.TestCase):
    def test_result_sentence(self):
        m = football.parse_event(espn_event(state="post", home=2, away=1, details=[GOAL], start="2026-10-10T18:45Z"), "ita.1")
        team = {"id": "114", "short": "Napoli", "name": "Napoli"}
        text = speech.match_speech({"kind": "result", "match": m}, team, NOW + timedelta(hours=1))
        self.assertTrue(text.startswith("Napoli ha vinto 2 a 1 contro Inter"))
        self.assertIn("Lukaku", text)


if __name__ == "__main__":
    unittest.main()


class AnswerRefreshTest(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.saved = dict(commands._INDEX)
        commands._INDEX.update(at=0.0, teams=[])
        self.addCleanup(commands._INDEX.update, self.saved)

    async def test_unknown_index_is_loaded_by_the_question_itself(self):
        napoli = {"id": "114", "name": "Napoli", "short": "Napoli", "abbr": "NAP", "color": ""}
        calls = []

        async def teams(code):
            calls.append(code)
            return [napoli] if code == "ita.1" else []

        async def team_card(team):
            return {"kind": "next", "match": {"id": "9", "home": {"id": "114", "short": "Napoli"}, "away": {"id": "110", "short": "Inter"},
                                              "start": "2030-01-01T18:00:00Z", "venue": "", "league_name": "Serie A"}, "team": team}

        shown = []

        class Desk:
            def show(self, *args, **kwargs):
                shown.append(args[0])

        with unittest.mock.patch.object(football, "teams", teams), unittest.mock.patch.object(commands.spotlight, "team_card", team_card), \
                unittest.mock.patch.object(commands, "_desk", lambda: Desk()):
            text, _ = await commands.answer("quando gioca il napoli?")
        self.assertIn("Napoli contro Inter", text)
        self.assertEqual(shown, ["sport_match"])
        self.assertIn("ita.1", calls)

    async def test_offline_index_leaves_the_question_to_research(self):
        async def teams(code):
            raise commands.SportsUnavailable("offline")

        with unittest.mock.patch.object(football, "teams", teams):
            with self.assertRaises(LookupError):
                await commands.answer("quando gioca il napoli?")

    async def test_tool_answers_or_asks_for_clarification(self):
        from agenti.sports import tools

        async def answer(question):
            raise LookupError("sports")

        with unittest.mock.patch.object(commands, "answer", answer):
            with self.assertRaises(ValueError):
                await tools.sport_query("gioca qualcuno?")


class UniversalSportsTest(unittest.IsolatedAsyncioTestCase):
    TEAMS = {"sports": [{"leagues": [{"teams": [
        {"team": {"id": "1", "displayName": "Boston Bruins", "shortDisplayName": "Bruins", "abbreviation": "BOS"}},
        {"team": {"id": "2", "displayName": "Florida Panthers", "shortDisplayName": "Panthers", "abbreviation": "FLA"}}]}]}]}
    STANDINGS = {"children": [{"name": "Eastern Conference", "standings": {"entries": [
        {"team": {"id": "2", "displayName": "Florida Panthers", "shortDisplayName": "Panthers"},
         "stats": [{"name": "points", "value": 10}, {"name": "wins", "value": 5}, {"name": "gamesPlayed", "value": 8}]},
        {"team": {"id": "1", "displayName": "Boston Bruins", "shortDisplayName": "Bruins"},
         "stats": [{"name": "points", "value": 17}, {"name": "wins", "value": 8}, {"name": "losses", "value": 2}, {"name": "gamesPlayed", "value": 11}]}]}},
        {"name": "Western Conference", "standings": {"entries": [
        {"team": {"id": "7", "displayName": "Edmonton Oilers", "shortDisplayName": "Oilers"}, "stats": [{"name": "points", "value": 15}]}]}}]}

    def board(self):
        return {"events": [{"id": "9", "date": "2026-10-11T01:00Z", "competitions": [{
            "status": {"displayClock": "0:00", "type": {"state": "post", "shortDetail": "Final"}},
            "competitors": [
                {"homeAway": "home", "score": "6", "team": {"id": "1", "displayName": "Boston Bruins", "shortDisplayName": "Bruins"}},
                {"homeAway": "away", "score": "0", "team": {"id": "5", "displayName": "Nashville Predators", "shortDisplayName": "Predators"}}]}]}]}

    async def fake(self, url, ttl):
        if "/hockey/nhl/teams" in url and "schedule" not in url:
            return self.TEAMS
        if "standings" in url:
            return self.STANDINGS
        if "/hockey/nhl/" in url:
            return self.board()
        return {}

    async def ask(self, text, plan):
        async def decide(*_a, **_k):
            return plan
        commands._INDEX.update(at=0.0, teams=[])
        with unittest.mock.patch("agenti.sports.fetch.get_json", self.fake), \
                unittest.mock.patch("agenti.sports.football.get_json", self.fake), \
                unittest.mock.patch("agenti.sports.understand.generate", decide), \
                unittest.mock.patch.object(commands, "_desk", return_value=unittest.mock.Mock()):
            return (await commands.answer(text))[0]

    async def test_standings_for_team_and_league(self):
        plan = {"sport": True, "want": "standings", "focus": "auto"}
        self.assertIn("Bruins è 1° nel gruppo Eastern Conference (NHL) con 17 punti", await self.ask("hockey classifica dei Bruins", plan))
        self.assertIn("Eastern Conference: Bruins 17, Panthers 10", await self.ask("classifica hockey", plan))

    async def test_team_result_and_day_summary(self):
        self.assertIn("Bruins ha vinto 6 a 0 contro Predators", await self.ask("com'è finita l'hockey dei Bruins", {"sport": True, "want": "team", "focus": "result"}))
        self.assertIn("Bruins 6, Predators 0", await self.ask("risultati hockey di ieri", {"sport": True, "want": "day", "focus": "auto"}))

    async def test_model_can_reject_a_false_match(self):
        with self.assertRaises(LookupError):
            await self.ask("vado a vedere i Bruins in giardino", {"sport": False, "want": "auto", "focus": "auto"})

    async def test_unknown_names_are_left_to_research(self):
        with self.assertRaises(LookupError):
            await self.ask("chi ha vinto il premio nobel", {"sport": True, "want": "auto", "focus": "auto"})

    async def test_new_sport_needs_only_a_catalog_entry(self):
        from agenti.sports.catalog import BY_CODE
        self.assertEqual({BY_CODE[c].sport for c in ("nhl", "nba", "nfl", "mlb")}, {"hockey", "basketball", "football", "baseball"})
        self.assertEqual(football.check_league("nba"), "nba")


class NightlyDigestTest(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        from agenti.sports import fetch
        self.fetch = fetch
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        patcher = unittest.mock.patch.object(fetch, "DIGEST_PATH", Path(self.dir.name) / "digest.json")
        patcher.start()
        self.addCleanup(patcher.stop)
        fetch._state = None
        fetch._cache.clear()
        self.addCleanup(setattr, fetch, "_state", None)
        self.url = "https://site.api.espn.com/apis/v2/sports/soccer/ita.1/standings"

    async def test_digest_answers_without_network_until_it_expires(self):
        fetch = self.fetch
        fetch._remember(self.url, {"children": []}, __import__("time").time() + 3600)
        fetch.commit("2026-10-24")
        fetch._cache.clear()
        with unittest.mock.patch.object(fetch.httpx, "AsyncClient", side_effect=AssertionError("rete usata")):
            self.assertEqual(await fetch.get_json(self.url, 60), {"children": []})

    async def test_expired_digest_goes_online_and_survives_failure(self):
        fetch = self.fetch
        fetch._remember(self.url, {"old": 1}, __import__("time").time() - 5)
        fetch._cache.clear()
        fresh = unittest.mock.MagicMock()
        fresh.json.return_value = {"new": 1}
        client = unittest.mock.AsyncMock()
        client.__aenter__.return_value.get = unittest.mock.AsyncMock(return_value=fresh)
        with unittest.mock.patch.object(fetch.httpx, "AsyncClient", return_value=client):
            self.assertEqual(await fetch.get_json(self.url, 60), {"new": 1})
        fetch._cache.clear()
        broken = unittest.mock.AsyncMock()
        broken.__aenter__.return_value.get = unittest.mock.AsyncMock(side_effect=fetch.httpx.ConnectError("x"))
        with unittest.mock.patch.object(fetch.httpx, "AsyncClient", return_value=broken):
            self.assertEqual(await fetch.get_json(self.url, 60), {"old": 1})

    async def test_capture_stores_and_expiry_follows_first_kickoff(self):
        from agenti.sports import digest
        now = 1_000_000.0
        pre = {"state": "pre", "start": datetime.fromtimestamp(now + 7200, timezone.utc).isoformat()}
        post = {"state": "post", "start": datetime.fromtimestamp(now - 7200, timezone.utc).isoformat()}
        self.assertEqual(digest._expiry([post, pre], now), now + 7200)
        self.assertEqual(digest._expiry([post], now), now + digest.HORIZON)
        self.assertEqual(digest._expiry([{**pre, "state": "in"}], now), now)

    async def test_nothing_followed_means_nothing_cached(self):
        from agenti.sports import digest
        self.fetch._remember(self.url, {"a": 1}, 9e12)
        with unittest.mock.patch.object(digest.prefs, "followed_teams", return_value={}), \
                unittest.mock.patch.object(digest.prefs, "f1_fans", return_value=[]):
            self.assertFalse(digest.due())
            status = await digest.build()
        self.assertEqual(status["entries"], 0)
