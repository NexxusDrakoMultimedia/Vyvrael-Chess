# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""Builds the website from the repository's result files.

    python3 website/build.py            # writes website/dist/
    python3 website/build.py --check    # builds in memory, writes nothing

Standard library only. The same input gives the same output: no clock, no
network. Every page is made in memory first, so a build that fails leaves
the last good website/dist/ as it was. See website/README.md.
"""
from __future__ import annotations

import argparse
import hashlib
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import pages  # noqa: E402
import seo  # noqa: E402
import sources  # noqa: E402
from render import Site  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "website" / "dist"

# Files the pages load, by the name the templates use. Their served names
# carry a hash of their content, so browsers may keep them for good.
ASSETS = {
    "exo2": "website/static/fonts/exo2-latin.woff2",
    "orbitron": "website/static/fonts/orbitron-latin.woff2",
    "flag_aboriginal": "website/static/flag-aboriginal.webp",
    "flag_pride": "website/static/flag-pride.webp",
    "ai_badge": "website/static/0rwx-ai-x-dark.svg",
    "pattern": "branding/nxd-fractal.svg",
    "avatar": "branding/web/avatar-ring.webp",
    "ndm_logo": "branding/web/ndm-horizontal-gold.webp",
    "icon_192": "branding/web/icon-192.png",
    "icon_512": "branding/vyvrael-avatar.png",
    "share": "branding/web/share-1200x630.png",
}
STYLESHEET = "website/static/site.css"
# Files served under a fixed name, because browsers ask for them by it.
FIXED = {
    "favicon.ico": "branding/web/favicon.ico",
    "apple-touch-icon.png": "branding/web/apple-touch-icon.png",
    "fonts/OFL-Exo2.txt": "website/static/fonts/OFL-Exo2.txt",
    "fonts/OFL-Orbitron.txt": "website/static/fonts/OFL-Orbitron.txt",
}


def read_bytes(root: Path, name: str) -> bytes:
    try:
        return (root / name).read_bytes()
    except OSError as error:
        raise sources.SourceError(f"{name}: cannot be read: {error}") from error


def hashed(name: str, data: bytes) -> str:
    path = Path(name)
    return f"/assets/{path.stem}.{hashlib.sha256(data).hexdigest()[:12]}{path.suffix}"


def load(root: Path) -> Site:
    """Read and check every source."""
    config = sources.read_json(root, "website/data/site.json")
    version, released = sources.newest_release(sources.read_text(root, "CHANGELOG.md"))
    if version != config["written_for_release"]:
        raise sources.SourceError(
            f"CHANGELOG.md's newest release is {version}, but site.json was written "
            f"for {config['written_for_release']}: check the site's words and facts "
            "against the new release, then change written_for_release")
    ladder, sprts = config["ladder"], config["sprts"]
    rows = sources.parse_ladder(
        sources.read_text(root, ladder["source"]), ladder["source"],
        ladder["rows"], ladder["played"])
    found = {row.player for row in rows if row.is_vyvrael}
    if found != {f"Vyvrael {release}" for release in ladder["releases"]}:
        raise sources.SourceError(f"{ladder['source']}: Vyvræl builds are {sorted(found)}")
    history = sources.parse_sprts(
        sources.read_text(root, sprts["source"]), sprts["source"],
        sprts["last_run"], sprts["rows"])
    by_run = {row.run: row for row in history}
    for shown in sprts["shown"]:
        row = by_run.get(shown["run"])
        if row is None or shown["quote"] not in row.change:
            raise sources.SourceError(
                f"site.json: the SPRT {shown['run']} is not the one described")
    # No test that did not pass may be left out quietly.
    missing = {row.run for row in history if row.outcome != "H1 accepted"} - {
        shown["run"] for shown in sprts["shown"]}
    if missing:
        raise sources.SourceError(f"site.json: SPRTs not accepted and not shown: {missing}")
    return Site(
        config=config, version=version, released=released, ladder=rows,
        sprts=history,
        matches=[
            sources.parse_match(
                sources.read_text(root, match["source"]), match["source"],
                match["test"], match["base"])
            for match in config["matches"]
        ],
        facts=sources.check_facts(root, config["facts"]),
        statements=sources.read_json(root, "website/data/statements.json"),
        templates={
            path.stem: path.read_text(encoding="utf-8")
            for path in sorted((root / "website" / "templates").glob("*.html"))
        },
        assets={},
    )


def build(root: Path = ROOT) -> dict[str, bytes]:
    """Every file of the site, by its path below dist/."""
    site = load(root)
    files: dict[str, bytes] = {}
    for key, name in ASSETS.items():
        data = read_bytes(root, name)
        site.assets[key] = hashed(name, data)
        files[site.assets[key].lstrip("/")] = data
    style = sources.read_text(root, STYLESHEET)
    for key in ("exo2", "orbitron", "pattern"):
        marker = f"asset:{key}"
        if marker not in style:
            raise sources.SourceError(f"{STYLESHEET}: {marker} is not used")
        style = style.replace(marker, site.assets[key])
    data = style.encode("utf-8")
    site.assets["style"] = hashed(STYLESHEET, data)
    files[site.assets["style"].lstrip("/")] = data
    for name, source in FIXED.items():
        files[name] = read_bytes(root, source)
    for name, text in {
        "index.html": pages.home(site),
        "results/index.html": pages.results(site),
        "404.html": pages.not_found(site),
        "sitemap.xml": seo.sitemap(site),
        "robots.txt": seo.robots(site),
        "llms.txt": seo.llms(site),
        "site.webmanifest": seo.manifest(site),
        "_headers": seo.headers(site),
    }.items():
        files[name] = text.encode("utf-8")
    return files


def write(files: dict[str, bytes], dist: Path) -> None:
    """Replace `dist` with the finished site."""
    fresh = dist.with_name(dist.name + ".new")
    if fresh.exists():
        shutil.rmtree(fresh)
    for name, data in files.items():
        path = fresh / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    if dist.exists():
        shutil.rmtree(dist)
    fresh.rename(dist)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="write nothing")
    options = parser.parse_args()
    try:
        files = build()
    except sources.SourceError as error:
        print(f"build.py: {error}", file=sys.stderr)
        return 1
    if not options.check:
        write(files, DIST)
    total = sum(len(data) for data in files.values())
    print(f"{len(files)} files, {total:,} bytes" + ("" if options.check else f" in {DIST}"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
