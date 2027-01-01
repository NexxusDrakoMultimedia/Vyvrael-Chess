# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""Tests of the built website: website/build.py on the real sources.

    python3 -m unittest discover -s scripts/tests
"""
from __future__ import annotations

import contextlib
import io
import json
import re
import shutil
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ElementTree
from html.parser import HTMLParser
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "website"))

import build  # noqa: E402
import render  # noqa: E402
import sources  # noqa: E402
from test_public_text import forbidden_characters  # noqa: E402

URL = "https://vyvrael.nexxusdrako.au"
PAGES = {"/": "index.html", "/results/": "results/index.html"}


class Page(HTMLParser):
    """What the tests ask of a page: its tags, tables and text."""

    def __init__(self, text: str) -> None:
        super().__init__()
        self.tags: list[tuple[str, dict]] = []
        self.rows: list[list[str]] = []
        self.words: list[str] = []
        self.statements: dict[str, str] = {}
        self.statement: str | None = None
        self.cell = False
        self.data: list[str] = []
        self.quiet = False
        self.feed(text)

    def handle_starttag(self, tag, attrs):
        attributes = dict(attrs)
        self.tags.append((tag, attributes))
        if tag == "tr":
            self.rows.append([])
        if tag in ("td", "th"):
            self.rows[-1].append("")
            self.cell = True
        if "data-statement" in attributes:
            self.statement = attributes["data-statement"]
            self.statements[self.statement] = ""
        if tag == "script":
            self.quiet = True

    def handle_endtag(self, tag):
        if tag in ("td", "th"):
            self.cell = False
        if tag == "div":
            self.statement = None
        if tag == "script":
            self.quiet = False
        if tag == "p" and self.statement:
            self.statements[self.statement] += "\n"

    def handle_data(self, data):
        if self.quiet:
            self.data.append(data)
            return
        self.words.append(data)
        if self.cell:
            self.rows[-1][-1] += data
        if self.statement:
            self.statements[self.statement] += data.strip("\n")

    def all(self, tag: str) -> list[dict]:
        return [attributes for name, attributes in self.tags if name == tag]

    def meta(self, name: str) -> str | None:
        found = [m["content"] for m in self.all("meta")
                 if name in (m.get("name"), m.get("property"))]
        return found[0] if len(found) == 1 else None


def plain(text: str) -> str:
    """Statement text without its bold and link marks."""
    return re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", text).replace("**", "")



class SiteTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.files = build.build()
        cls.html = {name: data.decode("utf-8") for name, data in cls.files.items()
                    if name.endswith(".html")}
        cls.pages = {name: Page(text) for name, text in cls.html.items()}

    def test_the_same_input_gives_the_same_output(self) -> None:
        self.assertEqual(build.build(), self.files)

    def test_each_page_has_one_h1_and_no_skipped_heading_level(self) -> None:
        for name, page in self.pages.items():
            with self.subTest(name):
                levels = [int(tag[1]) for tag, _ in page.tags if re.fullmatch("h[1-6]", tag)]
                self.assertEqual(levels.count(1), 1)
                self.assertEqual(levels[0], 1)
                for before, after in zip(levels, levels[1:]):
                    self.assertLessEqual(after - before, 1)

    def test_titles_and_descriptions_are_unique_and_sized(self) -> None:
        titles = [re.search("<title>(.*?)</title>", text)[1] for text in self.html.values()]
        descriptions = [page.meta("description") for page in self.pages.values()]
        for texts in (titles, descriptions):
            self.assertNotIn(None, texts)
            self.assertEqual(len(set(texts)), len(self.pages))
        self.assertLessEqual(max(map(len, titles)), 60)
        self.assertLessEqual(max(map(len, descriptions)), 160)

    def test_language_and_skip_link(self) -> None:
        for name, page in self.pages.items():
            with self.subTest(name):
                self.assertEqual(page.all("html"), [{"lang": "en-AU"}])
                self.assertEqual(page.all("a")[0]["href"], "#main")
                self.assertEqual(page.all("main")[0]["id"], "main")

    def test_canonicals_and_share_tags(self) -> None:
        for path, name in PAGES.items():
            with self.subTest(name):
                page = self.pages[name]
                canonical = [x["href"] for x in page.all("link") if x["rel"] == "canonical"]
                self.assertEqual(canonical, [URL + path])
                self.assertEqual(page.meta("og:url"), URL + path)
                self.assertIn(page.meta("og:image").removeprefix(URL + "/"), self.files)
                self.assertTrue(page.meta("og:image:alt"))
                self.assertIsNone(page.meta("robots"))
        lost = self.pages["404.html"]
        self.assertEqual(lost.meta("robots"), "noindex")
        self.assertNotIn("canonical", self.html["404.html"])

    def test_internal_links_files_and_fragments_exist(self) -> None:
        for name, page in self.pages.items():
            ids = [a["id"] for _, a in page.tags if "id" in a]
            self.assertEqual(len(ids), len(set(ids)), name)
            for tag, attributes in page.tags:
                target = attributes.get("href") or attributes.get("src")
                if not target or target.startswith("https://") or tag == "html":
                    continue
                with self.subTest(page=name, target=target):
                    path, _, fragment = target.partition("#")
                    if path in PAGES:
                        goal = self.pages[PAGES[path]]
                    else:
                        goal = page if not path else None
                        if goal is None:
                            self.assertIn(path.lstrip("/"), self.files)
                    if fragment:
                        self.assertIn(fragment, [a.get("id") for _, a in goal.tags])

    def test_the_stylesheet_loads_only_files_that_exist(self) -> None:
        style = next(d for n, d in self.files.items() if n.endswith(".css")).decode()
        targets = re.findall(r'url\("([^"]+)"\)', style)
        self.assertEqual(len(targets), 3)
        for target in targets:
            self.assertIn(target.lstrip("/"), self.files)

    def test_images_have_dimensions_and_alt_text(self) -> None:
        for page in self.pages.values():
            for image in page.all("img"):
                with self.subTest(image["src"]):
                    self.assertTrue(image["alt"])
                    self.assertTrue(int(image["width"]) and int(image["height"]))

    def test_no_scripts_no_inline_styles_and_a_matching_policy(self) -> None:
        for name, page in self.pages.items():
            with self.subTest(name):
                for script in page.all("script"):
                    self.assertEqual(script, {"type": "application/ld+json"})
                self.assertFalse([a for _, a in page.tags if "style" in a])
                self.assertFalse(page.all("style"))
        headers = self.files["_headers"].decode()
        self.assertIn("default-src 'none'", headers)
        self.assertNotIn("unsafe", headers)

    def test_the_policy_allows_cloudflares_two_scripts_and_no_other(self) -> None:
        headers = self.files["_headers"].decode()
        policy = re.search(r"Content-Security-Policy: (.*)", headers)[1]
        rules = dict(rule.split(" ", 1) for rule in policy.split("; "))
        self.assertEqual(rules.get("script-src"), (
            "'self' 'nonce-vyvrael-cloudflare' https://static.cloudflareinsights.com"))

    def test_the_policy_lets_lighthouse_fetch_robots_txt(self) -> None:
        self.assertIn("; connect-src 'self';", self.files["_headers"].decode())

    def test_only_existing_hashed_files_are_cached_for_long(self) -> None:
        headers = self.files["_headers"].decode()
        kept = set(re.findall(r"^/(\S+)\n  ! Cache-Control\n", headers, re.MULTILINE))
        self.assertEqual(kept, {n for n in self.files if n.startswith("assets/")})
        for name in kept:
            self.assertRegex(name, r"\.[0-9a-f]{12}\.")
        self.assertEqual(headers.count("immutable"), len(kept))
        self.assertIn("workers.dev/*\n  X-Robots-Tag: noindex", headers)

    def test_structured_data(self) -> None:
        for path, name in PAGES.items():
            with self.subTest(name):
                page = self.pages[name]
                self.assertEqual(len(page.all("script")), 1)
                graph = json.loads("".join(page.data))["@graph"]
                nodes = {node["@type"]: node for node in graph}
                self.assertEqual(len(nodes), len(graph))
                self.assertEqual(nodes["Person"]["@id"], "https://nexxusdrako.au/#person")
                studio = nodes["Organization"]
                for key in ("name", "url", "logo", "description", "email", "sameAs"):
                    self.assertTrue(studio.get(key), key)
                for profile in studio["sameAs"]:
                    self.assertTrue(profile.startswith("https://"), profile)
                self.assertEqual(nodes["WebPage"]["url"], URL + path)
                self.assertNotRegex("".join(page.data), "(?i)aggregateRating|review")
                known = {node["@id"] for node in graph}
                for used in re.findall(r'"@id": "([^"]+)"', "".join(page.data)):
                    self.assertIn(used, known)
                if path == "/":
                    engine = nodes["SoftwareApplication"]
                    self.assertEqual(engine["alternateName"], "Vyvrael")
                    self.assertEqual(engine["offers"]["price"], "0")
                    self.assertIn(engine["softwareVersion"], "".join(page.words))
                else:
                    self.assertIn("BreadcrumbList", nodes)
                    self.assertIn("Dataset", nodes)

    def test_sitemap_robots_and_llms(self) -> None:
        space = "{http://www.sitemaps.org/schemas/sitemap/0.9}"
        tree = ElementTree.fromstring(self.files["sitemap.xml"])
        self.assertEqual([x.text for x in tree.iter(f"{space}loc")], [URL + p for p in PAGES])
        for date in tree.iter(f"{space}lastmod"):
            self.assertEqual(sources.iso_date(date.text, "sitemap"), date.text)
        self.assertIn(f"Sitemap: {URL}/sitemap.xml", self.files["robots.txt"].decode())
        self.assertNotIn("Disallow", self.files["robots.txt"].decode())
        self.assertIn(f"{URL}/results/", self.files["llms.txt"].decode())

    def test_statements_match_the_checked_in_copy_and_the_readme(self) -> None:
        copy = sources.read_json(ROOT, "website/data/statements.json")
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        for key in ("acknowledgement", "queer", "ai"):
            wanted = "\n".join(plain(text) for text in copy[key])
            for text in copy[key]:
                self.assertIn(text, readme)
            for name, page in self.pages.items():
                with self.subTest(statement=key, page=name):
                    self.assertEqual(page.statements[key].strip(), wanted)

    def test_every_ladder_number_is_the_csv_s(self) -> None:
        name = sources.read_json(ROOT, "website/data/site.json")["ladder"]["source"]
        lines = (ROOT / name).read_text(encoding="utf-8").splitlines()[1:]
        wanted = [line.replace('"', "").split(",") for line in lines]
        rows = [row for row in self.pages["results/index.html"].rows if len(row) == 7]
        shown = []
        for row in rows:
            if not row[0].isdigit():
                continue
            shown.append([
                row[0], row[1].replace(" This engine", "").replace("æ", "ae"),
                row[2].replace("\u2212", "-"),
                "-" if row[3] == "anchor" else row[3].lstrip("±"), *row[4:]])
        self.assertEqual(shown, wanted)
        self.assertEqual(sum("This engine" in row[1] for row in rows), 4)

    def test_every_test_that_was_not_accepted_is_shown(self) -> None:
        text = (ROOT / "docs/testing/sprt-history.md").read_text(encoding="utf-8")
        config = sources.read_json(ROOT, "website/data/site.json")["sprts"]
        history = sources.parse_sprts(text, "s", config["last_run"], config["rows"])
        missed = [row for row in history if row.outcome != "H1 accepted"]
        shown = [row for row in self.pages["results/index.html"].rows if len(row) == 9]
        for row in missed:
            with self.subTest(row.run):
                self.assertTrue([cells for cells in shown if cells[2] == row.date
                                 and cells[4] == f"{row.games:,}"
                                 and cells[1].startswith(("Rejected", "Undecided"))])

    def test_the_honesty_rules_are_on_the_pages(self) -> None:
        for name in PAGES.values():
            words = " ".join("".join(self.pages[name].words).split())
            with self.subTest(name):
                self.assertIn("CCRL, Lichess or FIDE rating", words)
                self.assertNotRegex(words, r"(?i)\bstrong (chess )?engine\b")
        self.assertIn("isn't evidence of a gain", self.html["results/index.html"].replace("&#x27;", "'"))

    def test_no_em_dash_or_middle_dot(self) -> None:
        for name in [*self.html, "llms.txt", "site.webmanifest"]:
            with self.subTest(name):
                self.assertEqual(forbidden_characters(self.files[name].decode("utf-8")), [])


class EscapingTests(unittest.TestCase):
    def test_values_are_escaped_and_own_markup_is_not(self) -> None:
        self.assertEqual(
            render.fill("<p>$a$b</p>", a='<script>"&', b=render.Html("<br>")),
            "<p>&lt;script&gt;&quot;&amp;<br></p>")

    def test_a_missing_value_fails(self) -> None:
        with self.assertRaises(sources.SourceError):
            render.fill("$a $b", a="1")

    def test_json_ld_cannot_close_its_script(self) -> None:
        text = render.script_json([{"name": "</script><b>"}])
        self.assertNotIn("<", text)
        self.assertEqual(json.loads(text)["@graph"], [{"name": "</script><b>"}])

    def test_statement_marks(self) -> None:
        self.assertEqual(
            render.paragraphs(["a **b** [c](https://d.example/) <i>"]),
            '<p>a <strong>b</strong> <a href="https://d.example/">c</a> &lt;i&gt;</p>')


class FailureTests(unittest.TestCase):
    """A build from a copy of the sources with one of them spoilt."""

    LADDER = "docs/testing/ladder-Baseline-4-ratings.csv"

    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        ignore = shutil.ignore_patterns("dist", "dist.new", ".wrangler", "__pycache__")
        for name in ("website", "branding", "docs"):
            shutil.copytree(ROOT / name, self.root / name, ignore=ignore)
        for name in ("README.md", "CHANGELOG.md"):
            shutil.copy(ROOT / name, self.root / name)

    def spoil(self, name: str, old: str, new: str) -> None:
        path = self.root / name
        text = path.read_text(encoding="utf-8")
        self.assertIn(old, text)
        path.write_text(text.replace(old, new, 1), encoding="utf-8")

    def test_the_copy_builds_like_the_original(self) -> None:
        self.assertEqual(build.build(self.root), build.build())

    def test_a_missing_ladder_fails(self) -> None:
        (self.root / self.LADDER).unlink()
        with self.assertRaisesRegex(sources.SourceError, "cannot be read"):
            build.build(self.root)

    def test_a_missing_image_fails(self) -> None:
        (self.root / "branding/web/avatar-ring.webp").unlink()
        with self.assertRaisesRegex(sources.SourceError, "avatar-ring"):
            build.build(self.root)

    def test_a_renamed_column_fails(self) -> None:
        self.spoil(self.LADDER, "RATING", "ELO")
        with self.assertRaisesRegex(sources.SourceError, "columns"):
            build.build(self.root)

    def test_a_new_release_asks_for_a_review_of_the_words(self) -> None:
        self.spoil("CHANGELOG.md", "## [Unreleased]", "## [Unreleased]\n\n## [9.9.9] - 2027-01-01")
        with self.assertRaisesRegex(sources.SourceError, "written_for_release"):
            build.build(self.root)

    def test_a_failed_build_leaves_the_last_site_alone(self) -> None:
        dist = self.root / "dist"
        build.write({"index.html": b"good"}, dist)
        self.spoil(self.LADDER, "257.50", "x")
        whole = build.build
        with mock.patch.object(build, "build", lambda: whole(self.root)), \
                mock.patch.object(build, "DIST", dist), \
                mock.patch.object(sys, "argv", ["build.py"]), \
                contextlib.redirect_stderr(io.StringIO()) as errors:
            self.assertEqual(build.main(), 1)
        self.assertIn("ladder-Baseline-4-ratings.csv:2", errors.getvalue())
        self.assertEqual((dist / "index.html").read_bytes(), b"good")


if __name__ == "__main__":
    unittest.main()
