# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""Offline tests for scripts/sprt_queue.py.

No game is played. Most tests replace the match script with a small Python
program that writes notes and a log as the real one does, with the outcome
the test asks for. The last class runs this system's real match script with
a stand-in cutechess-cli.

    python3 -m unittest discover -s scripts/tests
"""
from __future__ import annotations

import contextlib
import hashlib
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import sprt_queue  # noqa: E402

SPRT_LINES = {
    "H1": "SPRT: llr 2.95 (100.2%), lbound -2.94, ubound 2.94 - H1 was accepted",
    "H0": "SPRT: llr -2.96 (-100.5%), lbound -2.94, ubound 2.94 - H0 was accepted",
    "undecided": "SPRT: llr 1.20 (40.8%), lbound -2.94, ubound 2.94",
}
SCORE_LINES = ["Score of T vs B: 60 - 40 - 20  [0.583] 120",
               "Elo difference: 58.5 +/- 30.1, LOS: 99.9 %, DrawRatio: 16.7 %"]

# The stand-in for match.sh: takes its options, writes its files. What it
# does for a label is read from plan.json; every real run goes to runs.txt.
FAKE = r'''
import hashlib, json, sys
from pathlib import Path
here = Path(__file__).parent
words = sys.argv[1:]
assert words.pop(0) == "sprt"
given = {}
while words:
    key = words.pop(0)
    if key in ("--dry-run", "--deterministic", "--low-priority"):
        given[key] = True
    else:
        given.setdefault(key, []).append(words.pop(0))
one = {key: value if value is True else value[-1] for key, value in given.items()}
label = one["--label"]
plan = json.loads((here / "plan.json").read_text())
does = plan.get(label, "H1")
if "--dry-run" in one:
    if does == "ask to stop while checking":
        (here / "queue.stop").touch()
    if does == "refuse":
        print("match.sh: bad bounds", file=sys.stderr)
        sys.exit(2)
    print("cutechess-cli", json.dumps(given))
    sys.exit(0)
with (here / "runs.txt").open("a") as runs:
    runs.write(label + "\n")
if does == "crash":
    sys.exit(3)
if does == "ask to stop":
    (here / "queue.stop").touch()
lines = json.loads((here / "lines.json").read_text())
says = lines.get(does, lines["H1"])
stem = here / f"run-{label}"
sha = lambda path: hashlib.sha256(Path(path).read_bytes()).hexdigest()
notes, log = Path(f"{stem}.notes.txt"), Path(f"{stem}.log")
print(f"match.sh: log {log}, notes {notes}", flush=True)
log.write_text("\n".join(lines["score"] + [says]) + "\n")
outcome = {"H0": "H0 accepted", "undecided": "undecided"}.get(does, "H1 accepted")
notes.write_text("\n".join([
    "Vyvrael match run notes", "mode:       sprt", "started:    2026-12-24T01:02:03Z",
    "repository: " + "a" * 40 + " (clean)", "",
    "engines (name, file, SHA-256):",
    "  " + one["--test-name"], "    x", "    " + sha(one["--test"]),
    "  " + one["--base-name"], "    x", "    " + sha(one["--base"]), "",
    "options given (--test-option, --base-option):", "  T: none", "  B: none", "",
    "command:",
    "  cutechess-cli tc=inf nodes=100000 option.Hash=64 -rounds 15000 -concurrency 14 "
    "-sprt elo0=0 elo1=5 alpha=0.05 beta=0.05", "",
    "status:     0", "outcome:    " + outcome, "pgn sha256: " + "b" * 64]) + "\n")
# As the real script does, the notes hold the SHA-256 from before the games.
if does.startswith("swap "):
    Path(one[does.split()[1]]).write_bytes(b"other")
'''


class Fixture(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name).resolve()
        for name in ("a.exe", "b.exe", "c.exe", "openings.epd", "net.nnue"):
            (self.tmp / name).write_bytes(name.encode())
        (self.tmp / "fake.py").write_text(FAKE, encoding="utf-8")
        (self.tmp / "lines.json").write_text(json.dumps({**SPRT_LINES, "score": SCORE_LINES}))
        self.plan()
        patch = mock.patch.object(
            sprt_queue, "runner", lambda: ([sys.executable, str(self.tmp / "fake.py")], False))
        patch.start()
        self.addCleanup(patch.stop)
        self.queue = self.tmp / "queue.json"
        self.write([self.entry("first", "a.exe", "b.exe"), self.entry("second", "c.exe", "a.exe")])

    def plan(self, **does: str):
        (self.tmp / "plan.json").write_text(json.dumps({k.replace("_", "-"): v for k, v in does.items()}))

    def entry(self, label: str, test: str, base: str, **more) -> dict:
        return {"label": label, "test": test, "test-name": "T", "base": base, "base-name": "B",
                **{key.replace("_", "-"): value for key, value in more.items()}}

    def write(self, tests: list, **defaults):
        self.queue.write_text(json.dumps({
            "defaults": {"elo0": 0, "elo1": 5, "alpha": 0.05, "beta": 0.05, "rounds": 15000,
                         "nodes": 100000, "openings": "openings.epd", **defaults},
            "tests": tests}), encoding="utf-8")

    def start(self, *options: str) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            status = sprt_queue.main([str(self.queue), *options])
        return status, out.getvalue(), err.getvalue()

    def runs(self) -> list[str]:
        path = self.tmp / "runs.txt"
        return path.read_text().split() if path.exists() else []

    def results(self) -> dict:
        return json.loads((self.tmp / "queue.results.json").read_text(encoding="utf-8"))


class RunningTheQueue(Fixture):
    def test_every_test_runs_in_order_while_h1_is_accepted(self):
        status, out, err = self.start()
        self.assertEqual((status, err), (0, ""))
        self.assertEqual(self.runs(), ["first", "second"])
        self.assertIn("1. first: H1 accepted, 60 - 40 - 20 in 120 games, Elo 58.5 +/- 30.1", out)
        self.assertEqual(self.results()["second"]["outcome"], "H1 accepted")
        self.assertTrue(Path(self.results()["second"]["notes"]).is_file())

    def test_a_test_with_a_result_is_not_played_again(self):
        self.start()
        status, _, _ = self.start()
        self.assertEqual(status, 0)
        self.assertEqual(self.runs(), ["first", "second"])

    def test_the_queue_stops_at_the_first_test_that_is_not_accepted(self):
        for outcome, says in (("H0", "H0 accepted"), ("undecided", "undecided")):
            with self.subTest(outcome):
                (self.tmp / "runs.txt").unlink(missing_ok=True)
                (self.tmp / "queue.results.json").unlink(missing_ok=True)
                self.plan(first=outcome)
                status, out, _ = self.start()
                self.assertEqual(status, 1)
                self.assertIn(f"'first' ended {says}", out)
                # Starting it again does not walk past the result.
                self.assertEqual(self.start()[0], 1)
                self.assertEqual(self.runs(), ["first"])

    def test_a_failed_match_stops_the_queue_and_is_tried_again_under_a_new_name(self):
        self.plan(first="crash")
        status, _, err = self.start()
        self.assertEqual(status, 2)
        self.assertIn("ended with status 3", err)
        self.assertNotIn("outcome", self.results()["first"])
        self.plan()
        self.assertEqual(self.start()[0], 0)
        self.assertEqual(self.runs(), ["first", "first-try2", "second"])

    def test_a_request_to_stop_is_kept_between_tests(self):
        self.plan(first="ask to stop")
        status, out, _ = self.start()
        self.assertEqual(status, 0)
        self.assertIn("Stopped as asked, before 'second'", out)
        self.assertEqual(self.runs(), ["first"])
        # The request is used up: the next start goes on.
        self.assertEqual(self.start()[0], 0)
        self.assertEqual(self.runs(), ["first", "second"])

    def test_an_old_request_does_not_stop_a_new_start(self):
        (self.tmp / "queue.stop").touch()
        self.assertEqual(self.start()[0], 0)
        self.assertEqual(self.runs(), ["first", "second"])

    def test_a_mistake_in_the_last_test_is_found_before_the_first_is_played(self):
        self.plan(second="refuse")
        status, _, err = self.start()
        self.assertEqual(status, 2)
        self.assertIn("refuses test 'second'", err)
        self.assertIn("bad bounds", err)
        self.assertEqual(self.runs(), [])

    def test_a_result_does_not_count_for_another_build_or_other_bounds(self):
        self.start()
        self.write([self.entry("first", "a.exe", "b.exe"), self.entry("second", "c.exe", "a.exe")], elo0=-5, elo1=0)
        self.assertIn("other settings", self.start()[2])
        self.write([self.entry("first", "a.exe", "b.exe"), self.entry("second", "c.exe", "a.exe")])
        (self.tmp / "a.exe").write_bytes(b"rebuilt")
        status, _, err = self.start()
        self.assertEqual(status, 2)
        self.assertIn("another build", err)
        self.assertEqual(self.runs(), ["first", "second"])

    def test_how_many_games_run_at_once_may_change(self):
        self.start()
        self.write([self.entry("first", "a.exe", "b.exe"), self.entry("second", "c.exe", "a.exe")],
                   concurrency=6, **{"low-priority": True})
        self.assertEqual(self.start()[0], 0)
        self.assertEqual(self.runs(), ["first", "second"])

    def test_a_file_that_changes_during_its_test_gives_no_result(self):
        for option in ("--test", "--base", "--openings"):
            with self.subTest(option):
                (self.tmp / "queue.results.json").unlink(missing_ok=True)
                self.plan(first=f"swap {option}")
                status, _, err = self.start()
                self.assertEqual(status, 2)
                self.assertIn("changed while it was running", err)
                self.assertNotIn("outcome", self.results()["first"])

    def test_a_result_does_not_count_for_another_network_or_other_openings(self):
        net = self.tmp / "net.nnue"
        self.write([self.entry("first", "a.exe", "b.exe", test_option=[f"EvalFile={net}"])])
        self.assertEqual(self.start()[0], 0)
        self.assertEqual(self.start()[0], 0)
        for path in (net, self.tmp / "openings.epd"):
            with self.subTest(path.name):
                before = path.read_bytes()
                path.write_bytes(b"new content, same name")
                status, _, err = self.start()
                self.assertEqual(status, 2)
                self.assertIn("another build, network or opening file", err)
                path.write_bytes(before)
        self.assertEqual(self.runs(), ["first"])

    def test_a_request_to_stop_made_during_the_checks_is_kept(self):
        self.plan(second="ask to stop while checking")
        status, out, _ = self.start()
        self.assertEqual(status, 0)
        self.assertIn("Stopped as asked, before 'first'", out)
        self.assertEqual(self.runs(), [])

    def test_an_interrupted_test_has_no_result_and_is_played_again(self):
        with mock.patch.object(sprt_queue, "FILES") as files:
            files.match.side_effect = KeyboardInterrupt
            status, _, err = self.start()
        self.assertEqual(status, 130)
        self.assertIn("interrupted", err)
        self.assertNotIn("outcome", self.results()["first"])
        self.assertEqual(self.start()[0], 0)
        self.assertEqual(self.runs(), ["first", "first-try2", "second"])


class OtherCommands(Fixture):
    def test_a_dry_run_shows_each_command_and_writes_nothing(self):
        before = sorted(self.tmp.iterdir())
        status, out, _ = self.start("--dry-run")
        self.assertEqual(status, 0)
        self.assertEqual(out.count("cutechess-cli"), 2)
        self.assertIn('"--nodes": ["100000"]', out)
        self.assertEqual(sorted(self.tmp.iterdir()), before)

    def test_status_shows_what_is_done_and_what_is_not(self):
        self.plan(first="ask to stop")
        self.start()
        status, out, _ = self.start("--status")
        self.assertEqual(status, 0)
        self.assertIn("1. first: H1 accepted", out)
        self.assertIn("2. second: no result yet", out)

    def test_a_queue_cannot_run_twice_and_only_a_running_one_can_be_stopped(self):
        self.assertIn("not running", self.start("--stop")[2])
        self.assertFalse((self.tmp / "queue.stop").exists())
        with sprt_queue.Lock(self.tmp / "queue.lock") as lock:
            self.assertTrue(lock.take())
            self.assertIn("already running", self.start()[2])
            self.assertEqual(self.start("--stop")[0], 0)
            self.assertTrue((self.tmp / "queue.stop").exists())
        self.assertEqual(self.start()[0], 0)


class ReadingTheList(Fixture):
    def refused(self, says: str):
        status, _, err = self.start()
        self.assertEqual(status, 2)
        self.assertIn(says, err)
        self.assertEqual(self.runs(), [])

    def test_mistakes_are_named(self):
        good = self.entry("first", "a.exe", "b.exe")
        for tests, says in [
            ([], "not empty"),
            (["first"], "test 1 is not an object"),
            ([{**good, "label": "a b"}], "needs a 'label'"),
            ([good, {**good, "label": "First"}], "there twice"),
            ([{**good, "elo2": 1}], "unknown setting 'elo2'"),
            ([{key: value for key, value in good.items() if key != "base"}], "'base' is missing"),
            ([{**good, "tc": "10+0.1"}], "cannot go together"),
            ([{**good, "deterministic": "yes"}], "wrong kind"),
            ([{**good, "test-option": "Hash=1"}], "wrong kind"),
            ([{**good, "rounds": True}], "wrong kind"),
            ([{**good, "test-option": ["EvalFile=net.nnue"]}], "needs a full path"),
            ([{**good, "test": "gone.exe"}], "gone.exe"),
        ]:
            with self.subTest(says):
                self.write(tests)
                self.refused(says)

    def test_bounds_have_no_default(self):
        self.queue.write_text(json.dumps({"tests": [self.entry("first", "a.exe", "b.exe")]}))
        self.refused("'elo0' is missing")

    def test_a_file_that_is_not_a_list_of_tests_is_refused(self):
        for text in ("{", "[]", '{"tests": [], "test": []}'):
            with self.subTest(text):
                self.queue.write_text(text)
                self.assertEqual(self.start()[0], 2)

    def test_damaged_results_are_refused_and_not_replaced(self):
        damaged = self.tmp / "queue.results.json"
        damaged.write_text("{")
        self.refused("cannot read the results")
        self.assertEqual(damaged.read_text(), "{")


class TheCommand(Fixture):
    def words(self, powershell: bool, **more) -> list[str]:
        self.write([self.entry("first", "a.exe", "b.exe", **more)])
        with mock.patch.object(sprt_queue, "runner", lambda: (["match"], powershell)):
            return sprt_queue.command(sprt_queue.read_queue(self.queue)[0], "first", False)

    def test_bash_repeats_an_option_and_powershell_joins_the_list(self):
        more = {"test_option": ["A=1", "B=2"], "deterministic": True, "low_priority": False}
        bash = self.words(False, **more)
        self.assertEqual(bash[:2], ["match", "sprt"])
        text = " ".join(bash)
        self.assertIn("--test-option A=1 --test-option B=2", text)
        self.assertIn("--deterministic", bash)
        self.assertNotIn("--low-priority", bash)
        self.assertIn("--no-low-priority", bash)
        shell = self.words(True, **more)
        self.assertEqual(shell[shell.index("-TestOption") + 1], "A=1;B=2")
        self.assertEqual(shell[shell.index("-TestName") + 1], "T")
        self.assertIn("-Deterministic", shell)
        self.assertIn("-NoLowPriority", shell)

    def test_a_semicolon_in_an_option_is_refused_for_powershell(self):
        self.assertIn("--base-option", self.words(False, base_option=["SyzygyPath=a;b"]))
        with self.assertRaisesRegex(sprt_queue.QueueError, "';'"):
            self.words(True, base_option=["SyzygyPath=a;b"])

    def test_paths_are_taken_from_the_folder_of_the_list(self):
        words = self.words(False)
        self.assertEqual(words[words.index("--test") + 1], str(self.tmp / "a.exe"))


def shell_there() -> bool:
    if os.name == "nt":
        return bool(shutil.which("pwsh") or shutil.which("powershell"))
    return bool(shutil.which("bash"))


@unittest.skipUnless(shell_there(), "no shell for this system's match script")
class TheRealMatchScript(unittest.TestCase):
    """The queue, the real match script and a stand-in cutechess-cli."""

    FLAGS = ("engine", "each", "concurrency", "draw", "resign", "tournament", "games", "rounds", "sprt",
             "ratinginterval", "openings", "pgnout", "recover", "repeat", "seeds", "srand")

    def test_a_queue_of_two(self):
        with tempfile.TemporaryDirectory() as folder:
            tmp = Path(folder).resolve()
            for name in ("a.exe", "b.exe", "c.exe", "openings.epd"):
                (tmp / name).write_bytes(name.encode())
                (tmp / name).chmod(0o755)
            tool = self.cutechess(tmp)
            (tmp / "queue.json").write_text(json.dumps({
                "defaults": {"elo0": -5, "elo1": 0, "alpha": 0.05, "beta": 0.05, "rounds": 100,
                             "nodes": 1000, "hash": 1, "concurrency": 2, "openings": "openings.epd",
                             "out-dir": "Vyvræl matches", "test-option": ["UseNNUE=true", "Hash2=1"]},
                "tests": [
                    {"label": "one", "test": "a.exe", "test-name": "Vyvrael a", "base": "b.exe",
                     "base-name": "Vyvrael b"},
                    {"label": "two", "test": "c.exe", "test-name": "Vyvrael c", "base": "a.exe",
                     "base-name": "Vyvrael a"}]}), encoding="utf-8")
            clean = {key: value for key, value in os.environ.items() if not key.startswith("VYVRAEL_")}
            clean.update(VYVRAEL_LOCAL_ENV=str(tmp / "none.env"), VYVRAEL_CUTECHESS_CLI=str(tool),
                         VYVRAEL_PHYSICAL_CORES="4", VYVRAEL_LOGICAL_PROCESSORS="8")
            out, err = io.StringIO(), io.StringIO()
            with mock.patch.dict(os.environ, clean, clear=True), contextlib.redirect_stdout(out), \
                    contextlib.redirect_stderr(err):
                status = sprt_queue.main([str(tmp / "queue.json")])
            self.assertEqual((status, err.getvalue()), (0, ""), out.getvalue())
            results = json.loads((tmp / "queue.results.json").read_text(encoding="utf-8"))
            self.assertEqual([entry["outcome"] for entry in results.values()], ["H1 accepted"] * 2)
            notes = Path(results["two"]["notes"]).read_text(encoding="utf-8")
            self.assertIn("elo0=-5 elo1=0", notes)
            self.assertIn("UseNNUE=true; Hash2=1", notes)
            self.assertIn(hashlib.sha256(b"c.exe").hexdigest(), notes)

    def cutechess(self, tmp: Path) -> Path:
        flags = [f"  -{flag} X" for flag in self.FLAGS]
        lines = SCORE_LINES + [SPRT_LINES["H1"]]
        if os.name == "nt":
            path = tmp / "cutechess-cli.ps1"
            say = "\n".join(f"'{line}'" for line in lines)
            path.write_text(
                "if ($args[0] -eq '-help') { @'\n" + "\n".join(flags) + "\n'@\nexit 0 }\n"
                "if ($args[0] -eq '-version') { 'cutechess-cli 9'; exit 0 }\n"
                "$pgn = $args[[Array]::IndexOf($args, '-pgnout') + 1]\n"
                "[IO.File]::WriteAllText($pgn, \"[Event `\"x`\"]`n\")\n" + say + "\nexit 0\n", encoding="utf-8")
        else:
            path = tmp / "cutechess-cli"
            say = "\n".join(f"echo '{line}'" for line in lines)
            path.write_text(
                "#!/usr/bin/env bash\nif [[ $1 == -help ]]; then cat <<'EOF'\n" + "\n".join(flags) + "\nEOF\n"
                "exit 0; fi\nif [[ $1 == -version ]]; then echo 'cutechess-cli 9'; exit 0; fi\n"
                "while (($# > 0)); do [[ $1 == -pgnout ]] && echo '[Event \"x\"]' >\"$2\"; shift; done\n"
                + say + "\n", encoding="utf-8")
            path.chmod(0o755)
        return path


if __name__ == "__main__":
    unittest.main()
