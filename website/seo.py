# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""Structured data, the crawlers' files and the HTTP headers.

The structured data states only what the pages show, or for the studio what
nexxusdrako.au states. There is no rating or review markup: a ladder place is
a measurement, not somebody's review.
"""
from __future__ import annotations

import json
import re

from render import Site

NDM = "https://nexxusdrako.au/"
PERSON = {"@id": f"{NDM}#person"}
ORGANISATION = {"@id": f"{NDM}#organization"}
LICENCE = "https://www.gnu.org/licenses/gpl-3.0.html"


def shared_nodes(site: Site) -> list[dict]:
    """The studio's own nodes, as nexxusdrako.au states them, and this site."""
    return [
        {
            "@type": "Person", **PERSON, "name": "Pyra Drake",
            "jobTitle": "Founder and Creative Director", "url": NDM,
            "worksFor": ORGANISATION,
        },
        {
            "@type": "Organization", **ORGANISATION,
            "name": "Nexxus Drako Multimedia", "url": NDM,
            "logo": {
                "@type": "ImageObject",
                "url": f"{NDM}assets/brand/ndm-horizontal-gold.webp",
                "width": 900, "height": 300,
            },
            "email": "nexxus@nexxusdrako.au",
            "description": (
                "Nexxus Drako Multimedia is the brand and creative studio of Pyra Drake in "
                "Brisbane, Australia: games and mods, music as Itavrnai Protocol, board game "
                "designs and design work."),
            "founder": PERSON,
            "sameAs": [
                "https://github.com/NexxusDrakoMultimedia",
                "https://twitch.tv/nexxus_drako",
                "https://youtube.com/@nexxusdrako",
                "https://bsky.app/profile/nexxusdrako.au",
                "https://www.linkedin.com/company/nexxus-drako-multimedia",
            ],
        },
        {
            "@type": "WebSite", "@id": f"{site.url}/#website", "url": f"{site.url}/",
            "name": "Vyvræl", "alternateName": "Vyvrael", "inLanguage": "en-AU",
            "publisher": ORGANISATION,
        },
    ]


def page_node(site: Site, path: str, title: str, description: str, modified: str) -> dict:
    return {
        "@type": "WebPage", "@id": f"{site.url}{path}#webpage",
        "url": f"{site.url}{path}", "name": title, "description": description,
        "inLanguage": "en-AU", "isPartOf": {"@id": f"{site.url}/#website"},
        "dateModified": modified,
    }


def modified(site: Site, page: str) -> str:
    """When the page's content last changed: its own date or the release's."""
    return max(site.config["updated"][page], site.released)


def home_graph(site: Site, title: str, description: str) -> list[dict]:
    engine = {"@id": f"{site.url}/#engine"}
    return shared_nodes(site) + [
        page_node(site, "/", title, description, modified(site, "home")) | {"about": engine},
        {
            "@type": "SoftwareApplication", **engine, "name": "Vyvræl",
            "alternateName": "Vyvrael", "url": f"{site.url}/",
            "description": site.facts["tagline"],
            "image": site.url + site.assets["share"],
            "applicationCategory": "GameApplication",
            "operatingSystem": "Windows, Linux", "softwareVersion": site.version,
            "datePublished": site.released, "license": LICENCE,
            "downloadUrl": site.release_url, "sameAs": site.repository,
            "publisher": ORGANISATION,
            "offers": {"@type": "Offer", "price": "0", "priceCurrency": "AUD"},
        },
    ]


def results_graph(site: Site, title: str, description: str) -> list[dict]:
    ladder = site.config["ladder"]
    path = "/results/"
    raw = site.repository.replace("https://github.com/", "https://raw.githubusercontent.com/")
    return shared_nodes(site) + [
        page_node(site, path, title, description, modified(site, "results"))
        | {"breadcrumb": {"@id": f"{site.url}{path}#breadcrumb"}},
        {
            "@type": "BreadcrumbList", "@id": f"{site.url}{path}#breadcrumb",
            "itemListElement": [
                {"@type": "ListItem", "position": 1, "name": "Home", "item": f"{site.url}/"},
                {"@type": "ListItem", "position": 2, "name": "Results",
                 "item": f"{site.url}{path}"},
            ],
        },
        {
            "@type": "Dataset", "@id": f"{site.url}{path}#ladder",
            "name": "Vyvræl Ladder Baseline 4",
            "description": (
                f"Ordo ratings, errors and scores of {len(site.ladder)} chess engine entries "
                f"after {site.facts['ladder_games']} games at 10+0.1, on the ladder's own "
                "scale with Stockfish 19 at 0. Not a CCRL, Lichess or FIDE rating."),
            "url": f"{site.url}{path}#ladder", "creator": ORGANISATION,
            "license": LICENCE, "isAccessibleForFree": True,
            "temporalCoverage": "/".join(
                re.findall(r"\d{4}-\d{2}-\d{2}", site.facts["ladder_when"])),
            "distribution": {
                "@type": "DataDownload", "encodingFormat": "text/csv",
                "contentUrl": f"{raw}/v{site.version}/{ladder['source']}",
            },
        },
    ]


def sitemap(site: Site) -> str:
    entries = "".join(
        f"  <url>\n    <loc>{site.url}{path}</loc>\n"
        f"    <lastmod>{modified(site, page)}</lastmod>\n  </url>\n"
        for path, page in (("/", "home"), ("/results/", "results")))
    return ('<?xml version="1.0" encoding="UTF-8"?>\n'
            '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
            f"{entries}</urlset>\n")


def robots(site: Site) -> str:
    return ("# All crawlers are welcome, including AI search and AI training crawlers.\n"
            f"User-agent: *\nAllow: /\n\nSitemap: {site.url}/sitemap.xml\n")


def llms(site: Site) -> str:
    return f"""# Vyvræl

> {site.facts["tagline"]}

Vyvræl (Vyvrael in ASCII) is an Australian chess engine by Nexxus Drako Multimedia. It is AI made (0RWX AI:X), free and licensed GPL-3.0-or-later. The current release is {site.version}, of {site.released}. "Playing for the attack" is a style goal, not a measured result. The ladder on the results page is an ordering on its own scale, not a CCRL, Lichess or FIDE rating.

## Pages

- [Home]({site.url}/): what it is, download, how to use it
- [Results]({site.url}/results/): the opponent ladder with errors, matches between releases, and SPRTs

## Source

- [Repository]({site.repository})
- [Release {site.version}]({site.release_url})
- [UCI commands and options]({site.tagged("docs/UCI.md")})
"""


def manifest(site: Site) -> str:
    return json.dumps({
        "name": "Vyvræl", "short_name": "Vyvræl", "start_url": "/", "display": "browser",
        "background_color": "#000000", "theme_color": "#7f0000",
        "icons": [
            {"src": site.assets["icon_192"], "sizes": "192x192", "type": "image/png"},
            {"src": site.assets["icon_512"], "sizes": "512x512", "type": "image/png"},
        ],
    }, ensure_ascii=False, indent=2) + "\n"


def headers(site: Site) -> str:
    """Cloudflare's _headers: pages revalidate, files with a hash are kept.

    Each file has its own rule. One rule for /assets/* would also match a
    missing file, and browsers would keep that 404 for a year.

    The pages have no scripts of their own. The policy allows the two that
    Cloudflare adds: the Web Analytics beacon, by its host, and the inline bot
    detection script. The text of the second changes with every request, so no
    hash fits, but Cloudflare copies the nonce in this header onto it. The
    nonce is fixed, as no code runs for a request: it is no secret and does not
    stop an attacker who can already add HTML to a page. It is still narrower
    than 'unsafe-inline'. Both scripts, and Lighthouse's check of robots.txt,
    need connect-src.
    """
    policy = "; ".join((
        "default-src 'none'", "style-src 'self'", "font-src 'self'", "img-src 'self'",
        "manifest-src 'self'", "connect-src 'self'",
        "script-src 'self' 'nonce-vyvrael-cloudflare' https://static.cloudflareinsights.com",
        "base-uri 'none'", "form-action 'none'", "frame-ancestors 'none'",
    ))
    kept = "\n".join(
        f"{path}\n  ! Cache-Control\n  Cache-Control: public, max-age=31536000, immutable\n"
        for path in sorted(site.assets.values()))
    return f"""/*
  Content-Security-Policy: {policy}
  X-Content-Type-Options: nosniff
  Referrer-Policy: strict-origin-when-cross-origin
  Permissions-Policy: camera=(), geolocation=(), microphone=(), payment=(), usb=()

{kept}

https://:version.:subdomain.workers.dev/*
  X-Robots-Tag: noindex

"""
