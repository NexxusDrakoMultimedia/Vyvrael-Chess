# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""Tests of website/sources.py: good input is read exactly, bad input fails.

    python3 -m unittest discover -s scripts/tests
"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "website"))

import sources  # noqa: E402
from sources import SourceError  # noqa: E402

HEADER = '"#","PLAYER","RATING","ERROR","POINTS","PLAYED","(%)"\n'
ROWS = [
    '1,"Anchor",0.0,"-",3.00,4,75.00\n',
    '2,"Vyvrael 0.4.0",-90.5,10.1,2.00,4,50.00\n',
    '3,"Other",-200.0,12.0,1.00,4,25.00\n',
]

SPRT_HEAD = (
    "| " + " | ".join(sources.SPRT_COLUMNS) + " |\n"
    + "|" + " --- |" * len(sources.SPRT_COLUMNS) + "\n"
)
SPRT_ROW = (
    "| 2026-11-27 | A change | A | B | [0, 10] | 0.05, 0.05 | 10+0.1 | 120 "
    "| 96 - 12 - 12 | 301.3 +/- 81.5 | 2.97 | **H1 accepted** | `f38fad1831cb` |\n"
)
MATCH = (
    "| `Vyvrael 0.4.0` against `Vyvrael 0.3.0` | 387 | 8 | 5 "
    "| 391.0/400 (97.8%) | +655.2 ± 114.0, LOS 100.0% |\n"
)


def ladder(text: str, rows: int = 3, played: int = 4):
    return sources.parse_ladder(text, "ladder.csv", rows, played)


class LadderTests(unittest.TestCase):
    def test_reads_rows_without_changing_their_numbers(self) -> None:
        rows = ladder(HEADER + "".join(ROWS))
        self.assertEqual([row.place for row in rows], [1, 2, 3])
        self.assertIsNone(rows[0].error)
        self.assertEqual((rows[1].rating, rows[1].error), ("-90.5", "10.1"))
        self.assertEqual((rows[1].points, rows[1].percent), ("2.00", "50.00"))
        self.assertEqual([row.is_vyvrael for row in rows], [False, True, False])

    def test_bad_input_fails(self) -> None:
        good = HEADER + "".join(ROWS)
        cases = {
            "empty": "",
            "renamed column": good.replace("RATING", "ELO"),
            "missing row": HEADER + "".join(ROWS[:2]),
            "missing cell": good.replace(",25.00", ""),
            "rating not a number": good.replace("-200.0", "n/a"),
            "rating not finite": good.replace("-200.0", "-Infinity"),
            "error missing outside the anchor": good.replace("10.1", '"-"'),
            "error not above 0": good.replace("10.1", "0.0"),
            "no name": good.replace('"Other"', '""'),
            "name twice": good.replace('"Other"', '"Anchor"'),
            "place out of order": good.replace('3,"Other"', '4,"Other"'),
            "not sorted": good.replace("-200.0", "-1.0"),
            "other game count": good.replace("1.00,4,", "1.00,5,"),
            "percent wrong": good.replace("25.00", "26.00"),
            "points do not add up": good.replace("1.00,4,25.00", "2.00,4,50.00"),
        }
        for name, text in cases.items():
            with self.subTest(name), self.assertRaises(SourceError):
                ladder(text)

    def test_the_message_names_the_file_and_line(self) -> None:
        text = HEADER + "".join(ROWS).replace("-200.0", "n/a")
        with self.assertRaisesRegex(SourceError, r"ladder\.csv:4: 'n/a'"):
            ladder(text)


class ReleaseTests(unittest.TestCase):
    def test_takes_the_newest_dated_section_not_unreleased(self) -> None:
        text = "# Changelog\n## [Unreleased]\n### Added\n## [0.5.0] - 2026-12-23\n## [0.4.0] - 2026-12-05\n"
        self.assertEqual(sources.newest_release(text), ("0.5.0", "2026-12-23"))

    def test_bad_headings_fail(self) -> None:
        for text in ("## [Unreleased]\n", "## [0.5.0] - 2026-13-01\n", "## 0.5.0\n"):
            with self.subTest(text), self.assertRaises(SourceError):
                sources.newest_release(text)


class SprtTests(unittest.TestCase):
    def test_stops_at_the_last_run_asked_for(self) -> None:
        later = SPRT_ROW.replace("f38fad1831cb", "0" * 12)
        rows = sources.parse_sprts(SPRT_HEAD + SPRT_ROW + later, "s", "f38fad1831cb", 1)
        self.assertEqual(len(rows), 1)
        self.assertEqual((rows[0].wins, rows[0].losses, rows[0].draws), (96, 12, 12))
        self.assertEqual((rows[0].elo, rows[0].margin), ("301.3", "81.5"))
        self.assertEqual(rows[0].outcome, "H1 accepted")

    def test_bad_input_fails(self) -> None:
        good = SPRT_HEAD + SPRT_ROW
        cases = {
            "renamed column": good.replace("Outcome", "Result"),
            "score does not add up": good.replace("| 120 |", "| 121 |"),
            "unknown outcome": good.replace("H1 accepted", "passed"),
            "extra cell": good.replace("A change", "A | change"),
            "run not found": good.replace("f38fad1831cb", "0" * 12),
        }
        for name, text in cases.items():
            with self.subTest(name), self.assertRaises(SourceError):
                sources.parse_sprts(text, "s", "f38fad1831cb", 1)
        with self.assertRaises(SourceError):
            sources.parse_sprts(good, "s", "f38fad1831cb", 2)


class MatchTests(unittest.TestCase):
    def test_reads_a_head_to_head(self) -> None:
        match = sources.parse_match(MATCH, "m", "0.4.0", "0.3.0")
        self.assertEqual((match.wins, match.draws, match.losses), (387, 8, 5))
        self.assertEqual((match.elo, match.margin), ("+655.2", "114.0"))

    def test_bad_input_fails(self) -> None:
        cases = {
            "missing": "",
            "twice": MATCH * 2,
            "score": MATCH.replace("387", "386"),
            "points": MATCH.replace("391.0", "390.0"),
            "percent": MATCH.replace("97.8", "97.1"),
        }
        for name, text in cases.items():
            with self.subTest(name), self.assertRaises(SourceError):
                sources.parse_match(text, "m", "0.4.0", "0.3.0")


class FactTests(unittest.TestCase):
    def test_every_fact_of_the_site_is_in_its_source(self) -> None:
        facts = sources.read_json(ROOT, "website/data/site.json")["facts"]
        self.assertEqual(set(sources.check_facts(ROOT, facts)), set(facts))

    def test_bad_facts_fail(self) -> None:
        good = {"value": "Vyvræl", "source": "README.md", "quote": "Vyvræl is an Australian chess engine"}
        sources.check_facts(ROOT, {"name": good})
        cases = {
            "quote not in the source": {**good, "quote": "Vyvræl is a strong engine"},
            "value not in the quote": {**good, "value": "0.9.9"},
            "source missing": {**good, "source": "docs/none.md"},
            "no source": {"value": "a", "quote": "a"},
        }
        for name, fact in cases.items():
            with self.subTest(name), self.assertRaises(SourceError):
                sources.check_facts(ROOT, {"name": fact})


if __name__ == "__main__":
    unittest.main()
