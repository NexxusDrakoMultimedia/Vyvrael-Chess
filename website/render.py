# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""The website's templates, and the shell every page shares.

Everything put into a template is escaped unless it is Html, which only
this generator's own markup is.
"""
from __future__ import annotations

import html
import json
import re
from dataclasses import dataclass
from string import Template

from sources import LadderRow, Match, SourceError, SprtRow


class Html(str):
    """Markup made here, put into a template as it is."""


@dataclass
class Site:
    config: dict
    version: str
    released: str
    ladder: list[LadderRow]
    sprts: list[SprtRow]
    matches: list[Match]
    facts: dict[str, str]
    statements: dict
    templates: dict[str, str]
    assets: dict[str, str]

    @property
    def url(self) -> str:
        return self.config["url"]

    @property
    def repository(self) -> str:
        return self.config["repository"]

    @property
    def release_url(self) -> str:
        return f"{self.repository}/releases/tag/v{self.version}"

    def tagged(self, name: str) -> str:
        """The file as it was in the current release, so it cannot change."""
        return f"{self.repository}/blob/v{self.version}/{name}"


def escape(value: object) -> str:
    return value if isinstance(value, Html) else html.escape(str(value))


def fill(template: str, **values: object) -> Html:
    """The template with its $names filled in; a name without a value fails."""
    try:
        return Html(Template(template).substitute(
            {key: escape(value) for key, value in values.items()}))
    except (KeyError, ValueError) as error:
        raise SourceError(f"a template cannot be filled in: {error}") from error


def join(parts) -> Html:
    return Html("\n".join(escape(part) for part in parts))


def minus(text: str) -> str:
    """A number of a source with a real minus sign, otherwise as it is."""
    return "\u2212" + text[1:] if text.startswith("-") else text


def signed(text: str) -> str:
    """An Elo difference with its sign shown both ways."""
    return minus(text) if text[0] in "+-" else "+" + text


def display(player: str) -> str:
    """An engine's name in the games as it is written in prose."""
    return player.replace("Vyvrael ", "Vyvræl ")


def ordinal(value: int) -> str:
    ending = "th" if value % 100 in (11, 12, 13) else {1: "st", 2: "nd", 3: "rd"}.get(value % 10, "th")
    return f"{value}{ending}"


def paragraphs(texts: list[str]) -> Html:
    """Statement paragraphs: escaped, then **bold** and [links](url)."""
    parts = []
    for text in texts:
        body = html.escape(text, quote=False)
        body = re.sub(r"\[([^\]]+)\]\((https://[^)\s]+)\)", r'<a href="\2">\1</a>', body)
        body = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", body)
        parts.append(f"<p>{body}</p>")
    return Html("\n".join(parts))


def script_json(graph: list[dict]) -> Html:
    """JSON-LD that cannot close its own script element."""
    text = json.dumps({"@context": "https://schema.org", "@graph": graph},
                      ensure_ascii=False, indent=1)
    return Html(text.replace("<", "\\u003c"))


NAV = (("/", "Home"), ("/results/", "Results"), ("/#download", "Download"))


def shell(site: Site, *, path: str | None, title: str, description: str,
          main: Html, graph: list[dict] | None = None) -> str:
    """A whole page. Without a path it is the 404: no canonical, no index."""
    if path is None:
        meta = Html('<meta name="robots" content="noindex">')
    else:
        meta = fill(
            site.templates["meta"], title=title, description=description,
            url=site.url + path, image=site.url + site.assets["share"],
            image_alt="Vyvræl, Australian chess engine, AI made, open source: "
                      "a red-haired girl with small horns in a gold ring on maroon",
            graph=script_json(graph or []))
    nav = join(
        fill('<li><a href="$href"$current>$label</a></li>', href=href, label=label,
             current=Html(' aria-current="page"') if href == path else "")
        for href, label in NAV)
    return fill(
        site.templates["shell"], title=title, description=description, meta=meta,
        nav=nav, main=main, repository=site.repository,
        acknowledgement=paragraphs(site.statements["acknowledgement"]),
        queer=paragraphs(site.statements["queer"]),
        ai=paragraphs(site.statements["ai"]),
        year=site.released[:4],
        **{f"asset_{key}": value for key, value in site.assets.items()})
