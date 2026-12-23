# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""Reads the numbers of the website from the repository's result files.

Nothing here guesses. A missing file, a changed column, an unexpected row
count, a value that does not parse or a total that does not add up raises
SourceError, and the site is not written. Numbers are kept as the text the
source has, so that nothing is rounded or reformatted on the way.
"""
from __future__ import annotations

import csv
import io
import json
import re
from dataclasses import dataclass
from datetime import date
from decimal import Decimal, InvalidOperation
from pathlib import Path

LADDER_COLUMNS = ["#", "PLAYER", "RATING", "ERROR", "POINTS", "PLAYED", "(%)"]
SPRT_COLUMNS = [
    "Date", "Change", "Test build", "Base build", "Bounds", "alpha, beta",
    "Conditions", "Games", "W - L - D", "Elo", "LLR", "Outcome", "Run",
]
SPRT_OUTCOMES = ("H1 accepted", "H0 accepted", "undecided")


class SourceError(Exception):
    """A source is missing or does not say what the site expects."""


@dataclass(frozen=True)
class LadderRow:
    place: int
    player: str
    rating: str
    error: str | None  # None for the anchor, which has no error
    points: str
    played: int
    percent: str

    @property
    def is_vyvrael(self) -> bool:
        return self.player.startswith("Vyvrael ")


@dataclass(frozen=True)
class SprtRow:
    date: str
    change: str
    bounds: str
    conditions: str
    games: int
    wins: int
    losses: int
    draws: int
    elo: str
    margin: str
    outcome: str
    run: str


@dataclass(frozen=True)
class Match:
    test: str
    base: str
    wins: int
    draws: int
    losses: int
    points: str
    games: int
    percent: str
    elo: str
    margin: str


def read_text(root: Path, name: str) -> str:
    try:
        return (root / name).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        raise SourceError(f"{name}: cannot be read: {error}") from error


def number(text: str, where: str) -> Decimal:
    try:
        value = Decimal(text)
    except InvalidOperation:
        raise SourceError(f"{where}: {text!r} is not a number") from None
    if not value.is_finite():
        raise SourceError(f"{where}: {text!r} is not a finite number")
    return value


def whole(text: str, where: str) -> int:
    if not re.fullmatch(r"[0-9]+", text):
        raise SourceError(f"{where}: {text!r} is not a whole number")
    return int(text)


def iso_date(text: str, where: str) -> str:
    try:
        return date.fromisoformat(text).isoformat()
    except (TypeError, ValueError):
        raise SourceError(f"{where}: {text!r} is not a date") from None


def same_percent(shown: str, part: Decimal, total: int, where: str) -> None:
    """Fail unless `shown` is part/total in percent, to its own precision."""
    value = number(shown, where)
    step = Decimal(1).scaleb(value.as_tuple().exponent)
    if total <= 0 or abs(part * 100 / total - value) > step / 2:
        raise SourceError(f"{where}: {shown}% is not {part} of {total}")


def parse_ladder(text: str, name: str, rows: int, played: int) -> list[LadderRow]:
    """The ladder's rows from Ordo's CSV, in the order of the file."""
    lines = list(csv.reader(io.StringIO(text), strict=True))
    if not lines or lines[0] != LADDER_COLUMNS:
        found = lines[0] if lines else "nothing"
        raise SourceError(f"{name}: columns are {found}, not {LADDER_COLUMNS}")
    ladder: list[LadderRow] = []
    for line_number, cells in enumerate(lines[1:], 2):
        where = f"{name}:{line_number}"
        if len(cells) != len(LADDER_COLUMNS):
            raise SourceError(f"{where}: {len(cells)} cells, not {len(LADDER_COLUMNS)}")
        place, player, rating, error, points, games, percent = cells
        if not player.strip():
            raise SourceError(f"{where}: no engine name")
        value = number(rating, where)
        if error == "-":
            # Ordo gives the anchor, and only the anchor, no error.
            if value != 0:
                raise SourceError(f"{where}: {player} has a rating but no error")
        elif number(error, where) <= 0:
            raise SourceError(f"{where}: error {error!r} is not above 0")
        row = LadderRow(
            whole(place, where), player, rating, None if error == "-" else error,
            points, whole(games, where), percent,
        )
        if row.place != len(ladder) + 1:
            raise SourceError(f"{where}: place {row.place} is out of order")
        if ladder and value > number(ladder[-1].rating, where):
            raise SourceError(f"{where}: rated above the row before it")
        if row.played != played:
            raise SourceError(f"{where}: {row.played} games, not {played}")
        same_percent(percent, number(points, where), row.played, where)
        ladder.append(row)
    if len(ladder) != rows:
        raise SourceError(f"{name}: {len(ladder)} rows, not the {rows} expected")
    if len({row.player for row in ladder}) != rows:
        raise SourceError(f"{name}: an engine is listed twice")
    if sum(row.error is None for row in ladder) != 1:
        raise SourceError(f"{name}: there is not exactly one anchor")
    # Every game shares out one point, so the points are half the seats.
    if sum(number(row.points, name) for row in ladder) * 2 != rows * played:
        raise SourceError(f"{name}: the points do not add up to the games")
    return ladder


def newest_release(changelog: str, name: str = "CHANGELOG.md") -> tuple[str, str]:
    """Version and date of the newest dated section; Unreleased is skipped."""
    for line in changelog.splitlines():
        if not line.startswith("## ") or line == "## [Unreleased]":
            continue
        match = re.fullmatch(r"## \[(\d+\.\d+\.\d+)\] - (\S+)", line)
        if match is None:
            raise SourceError(f"{name}: cannot read the heading {line!r}")
        return match[1], iso_date(match[2], name)
    raise SourceError(f"{name}: no dated release")


def parse_sprts(text: str, name: str, last_run: str, rows: int) -> list[SprtRow]:
    """The rows of the SPRT history up to and including the run `last_run`."""
    table = [line for line in text.splitlines() if line.startswith("|")]
    cells = [[c.strip() for c in line.strip().strip("|").split("|")] for line in table]
    if len(cells) < 3 or cells[0] != SPRT_COLUMNS:
        raise SourceError(f"{name}: the table's columns have changed")
    sprts: list[SprtRow] = []
    for index, row in enumerate(cells[2:], 1):
        where = f"{name}: row {index}"
        if len(row) != len(SPRT_COLUMNS):
            raise SourceError(f"{where}: {len(row)} cells, not {len(SPRT_COLUMNS)}")
        record = dict(zip(SPRT_COLUMNS, row))
        score = re.fullmatch(r"(\d+) - (\d+) - (\d+)", record["W - L - D"])
        elo = re.fullmatch(r"(-?\d+\.\d+) \+/- (\d+\.\d+)", record["Elo"])
        bounds = re.fullmatch(r"\[-?\d+, -?\d+\]", record["Bounds"])
        run = re.fullmatch(r"`([0-9a-f]{12})`", record["Run"])
        outcome = record["Outcome"].strip("*")
        if not (score and elo and bounds and run) or outcome not in SPRT_OUTCOMES:
            raise SourceError(f"{where}: a cell does not parse")
        wins, losses, draws = (int(part) for part in score.groups())
        games = whole(record["Games"], where)
        if wins + losses + draws != games:
            raise SourceError(f"{where}: the score does not add up to {games} games")
        sprts.append(SprtRow(
            iso_date(record["Date"], where), record["Change"], record["Bounds"],
            record["Conditions"], games, wins, losses, draws, elo[1], elo[2],
            outcome, run[1],
        ))
        if run[1] == last_run:
            if len(sprts) != rows:
                raise SourceError(f"{name}: {len(sprts)} rows to {last_run}, not {rows}")
            return sprts
    raise SourceError(f"{name}: the run {last_run} is not in the table")


def parse_match(text: str, name: str, test: str, base: str) -> Match:
    """The head-to-head row of `test` against `base` in a results document."""
    pattern = re.compile(
        rf"^\| `Vyvrael {re.escape(test)}` against `Vyvrael {re.escape(base)}` "
        r"\| (\d+) \| (\d+) \| (\d+) \| (\d+\.\d)/(\d+) \((\d+\.\d)%\) "
        r"\| ([+-]\d+\.\d) ± (\d+\.\d), LOS ", re.MULTILINE)
    found = pattern.findall(text)
    where = f"{name}: {test} against {base}"
    if len(found) != 1:
        raise SourceError(f"{where}: {len(found)} rows found, not 1")
    wins, draws, losses, points, games, percent, elo, margin = found[0]
    match = Match(test, base, int(wins), int(draws), int(losses), points,
                  int(games), percent, elo, margin)
    if match.wins + match.draws + match.losses != match.games:
        raise SourceError(f"{where}: the score does not add up")
    if number(points, where) != match.wins + Decimal(match.draws) / 2:
        raise SourceError(f"{where}: {points} points do not match the score")
    same_percent(percent, number(points, where), match.games, where)
    return match


def squash(text: str) -> str:
    """Text with every run of white space, line breaks too, as one space."""
    return " ".join(text.split())


def check_facts(root: Path, facts: dict) -> dict[str, str]:
    """The hand-kept values, each found in a quote its source really has."""
    values: dict[str, str] = {}
    for key, fact in facts.items():
        if set(fact) != {"value", "source", "quote"}:
            raise SourceError(f"site.json: {key} needs value, source and quote")
        if fact["value"] not in fact["quote"]:
            raise SourceError(f"site.json: {key}: the value is not in its quote")
        if squash(fact["quote"]) not in squash(read_text(root, fact["source"])):
            raise SourceError(
                f"site.json: {key}: {fact['source']} no longer says {fact['quote']!r}")
        values[key] = fact["value"]
    return values


def read_json(root: Path, name: str) -> dict:
    try:
        return json.loads(read_text(root, name))
    except json.JSONDecodeError as error:
        raise SourceError(f"{name}: is not valid JSON: {error}") from error
