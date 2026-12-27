# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""The website's three pages, from the checked sources and the templates."""
from __future__ import annotations

from decimal import Decimal

import seo
from render import (
    Html, Site, display, fill, join, minus, ordinal, shell, signed,
)
from sources import LadderRow, SourceError

HOME_TITLE = "Vyvræl: Australian UCI chess engine in Rust, AI made"
HOME_DESCRIPTION = (
    "Vyvræl (Vyvrael) is a free, open source UCI chess engine from Australia, "
    "written in Rust by AI. Download it for Windows or Linux and see how it tests.")
RESULTS_TITLE = "Vyvræl results: opponent ladder, matches and SPRTs"
RESULTS_DESCRIPTION = (
    "Every engine in Vyvræl's 46-engine ladder with its error, the matches between "
    "releases, and the tests that passed, failed or stayed undecided.")


def measured(site: Site) -> LadderRow:
    """The ladder's row of the newest release that played in it."""
    name = f"Vyvrael {site.config['ladder']['newest_measured']}"
    return next(row for row in site.ladder if row.player == name)


def home(site: Site) -> str:
    match = site.matches[0]
    main = fill(
        site.templates["home"], version=site.version, released=site.released,
        tagline=site.facts["tagline"], release_url=site.release_url,
        repository=site.repository, avatar=site.assets["avatar"],
        avx2=site.facts["avx2_processors"], pext=site.facts["pext_processors"],
        engines=len(site.ladder), place=site.facts["rated_place"],
        rating=minus(site.facts["rated_value"]), above=site.facts["rated_above"],
        below=site.facts["rated_below"], rated_games=site.facts["rated_games"],
        rated_opponents=site.facts["rated_opponents"],
        base=match.base, percent=match.percent, games=match.games,
        guis=" and".join(site.facts["guis"].rsplit(",", 1)),
        gui_tried=site.facts["gui_tried"],
        bot=site.facts["bot_account"], bot_version=site.facts["bot_version"],
        uci=site.tagged("docs/UCI.md"), changelog=site.tagged("CHANGELOG.md"),
        licence=site.tagged("LICENSE.md"), lichess=site.tagged("docs/LICHESS.md"),
        notes=site.tagged(f"docs/releases/{site.version}.md"))
    return shell(site, path="/", title=HOME_TITLE, description=HOME_DESCRIPTION,
                 main=main, graph=seo.home_graph(site, HOME_TITLE, HOME_DESCRIPTION))


def ladder_rows(site: Site) -> Html:
    return join(
        fill(
            '<tr$mark><td>$place</td><th scope="row">$name$tag</th><td>$rating</td>'
            "<td>$error</td><td>$points</td><td>$played</td><td>$percent</td></tr>",
            mark=Html(' class="is-vyvrael"') if row.is_vyvrael else "",
            tag=Html(' <span class="nd-tag">This engine</span>') if row.is_vyvrael else "",
            place=row.place, name=display(row.player), rating=minus(row.rating),
            error=f"±{row.error}" if row.error else "anchor",
            points=row.points, played=row.played, percent=row.percent)
        for row in site.ladder)


def chart(site: Site) -> Html:
    """The four releases on the ladder's scale, one row each, oldest first.

    Drawn in 400 units so that its text stays readable on a phone. Every
    point carries its value and error in words, so nothing depends on
    reading the axis or on colour.
    """
    by_name = {row.player: row for row in site.ladder}
    rows = [by_name[f"Vyvrael {release}"] for release in site.config["ladder"]["releases"]]
    low, high, left, right = -2250, -750, 56, 392

    def x(value: Decimal) -> Decimal:
        if not low <= value <= high:
            raise SourceError(f"chart: {value} is outside {low} to {high}")
        return (left + (value - low) * (right - left) / (high - low)).quantize(Decimal("0.1"))

    bottom = 20 + 52 * len(rows)
    parts = []
    for tick in range(-2200, high + 1, 200):
        at = x(Decimal(tick))
        parts.append(fill('<line class="grid" x1="$x" x2="$x" y1="12" y2="$y"/>', x=at, y=bottom))
        if tick % 400 == 0:
            parts.append(fill('<text class="axis" x="$x" y="$y" text-anchor="middle">$tick</text>',
                              x=at, y=bottom + 18, tick=minus(f"{tick:,}")))
    for index, row in enumerate(rows):
        y = 48 + 52 * index
        rating, error = Decimal(row.rating), Decimal(row.error)
        parts.append(fill(
            '<text class="name" x="0" y="$text">$name</text>'
            '<path class="bar" d="M$a $y H$b M$a $top V$end M$b $top V$end"/>'
            '<circle class="dot" cx="$x" cy="$y" r="6"/>'
            '<text class="value" x="$x" y="$above" text-anchor="middle">$value</text>',
            name=row.player.split()[1], a=x(rating - error), b=x(rating + error),
            x=x(rating), y=y, top=y - 5, end=y + 5, text=y + 5, above=y - 13,
            value=f"{minus(row.rating)} ± {row.error}"))
    words = "; ".join(
        f"{display(row.player)}: {minus(row.rating)} ± {row.error}, {ordinal(row.place)} "
        f"of {len(site.ladder)}" for row in rows)
    return fill(
        '<svg class="chart" viewBox="0 0 400 $height" role="img" '
        'aria-labelledby="chart-title chart-text"><title id="chart-title">$title</title>'
        '<desc id="chart-text">$words.</desc>\n$parts\n</svg>',
        height=bottom + 26, title="Ladder rating of each measured Vyvræl release, with its error",
        words=words, parts=join(parts))


def match_rows(site: Site) -> Html:
    return join(
        fill(
            '<tr><th scope="row" class="wide">Vyvræl $test against $base</th><td>$wins</td><td>$draws</td>'
            '<td>$losses</td><td>$points of $games ($percent%)</td><td>$elo ± $margin</td>'
            '<td><a href="$url">Results of $test</a></td></tr>',
            test=match.test, base=match.base, wins=match.wins, draws=match.draws,
            losses=match.losses, points=match.points, games=match.games,
            percent=match.percent, elo=signed(match.elo), margin=match.margin,
            url=site.tagged(config["source"]))
        for match, config in zip(site.matches, site.config["matches"], strict=True))


def sprt_rows(site: Site) -> Html:
    by_run = {row.run: row for row in site.sprts}
    words = {
        "H1 accepted": "Accepted (H1)",
        "H0 accepted": "Rejected (H0)",
        "undecided": "Undecided",
    }
    parts = []
    for shown in site.config["sprts"]["shown"]:
        row = by_run[shown["run"]]
        parts.append(fill(
            '<tr><th scope="row" class="wide">$label<span class="note">$note</span></th><td class="word">$outcome</td>'
            "<td>$date</td><td>$bounds</td><td>$games</td><td>$wins</td><td>$draws</td>"
            "<td>$losses</td><td>$elo ± $margin</td></tr>",
            label=shown["label"], note=shown["note"], outcome=words[row.outcome],
            date=row.date, bounds=row.bounds.replace("-", "\u2212"), games=f"{row.games:,}",
            wins=f"{row.wins:,}", draws=f"{row.draws:,}", losses=f"{row.losses:,}",
            elo=signed(row.elo), margin=row.margin))
    return join(parts)


def results(site: Site) -> str:
    row = measured(site)
    ladder = site.config["ladder"]
    count = {name: sum(s.outcome == name for s in site.sprts)
             for name in ("H1 accepted", "H0 accepted", "undecided")}
    main = fill(
        site.templates["results"], version=site.version,
        measured=row.player.split()[1], engines=len(site.ladder),
        base=site.matches[0].base, rated_place=site.facts["rated_place"],
        rated_value=minus(site.facts["rated_value"]),
        rated_above=site.facts["rated_above"], rated_below=site.facts["rated_below"],
        rated_games=site.facts["rated_games"],
        rated_opponents=site.facts["rated_opponents"],
        rated_url=site.tagged(site.config["matches"][0]["source"]),
        played=ladder["played"], place=ordinal(row.place),
        chart=chart(site), ladder=ladder_rows(site), matches=match_rows(site),
        sprts=sprt_rows(site), sprt_total=len(site.sprts),
        sprt_accepted=count["H1 accepted"], sprt_rejected=count["H0 accepted"],
        sprt_undecided=count["undecided"],
        ladder_url=site.tagged(ladder["document"]), csv_url=site.tagged(ladder["source"]),
        sprt_url=site.tagged(site.config["sprts"]["source"]),
        **{key: value for key, value in site.facts.items() if key.startswith("ladder_")})
    return shell(site, path="/results/", title=RESULTS_TITLE,
                 description=RESULTS_DESCRIPTION, main=main,
                 graph=seo.results_graph(site, RESULTS_TITLE, RESULTS_DESCRIPTION))


def not_found(site: Site) -> str:
    return shell(site, path=None, title="Page not found | Vyvræl",
                 description="There's no page at this address on the Vyvræl site.",
                 main=fill(site.templates["not_found"]))
