# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""Offline checks of the repository's public-facing text.

The Nexxus Drako Multimedia design system deprecates em dashes and
middle-dot separators in public text (see "Conventions" in AGENTS.md).
These tests read the public files named there and fail if either
character appears, naming the file, line and column.

    python3 -m unittest discover -s scripts/tests
"""
from __future__ import annotations

import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# The public-facing files of AGENTS.md's "Conventions", release notes globbed.
PUBLIC_FILES = (
    "README.md",
    "CONTRIBUTING.md",
    "CHANGELOG.md",
    "docs/RELEASING.md",
    "docs/LICHESS.md",
    "branding/README.md",
)
RELEASE_NOTES = "docs/releases"

# The characters the design system rules out, with a name for the message.
FORBIDDEN = {
    "—": "em dash",
    "·": "middle dot",
}


def forbidden_characters(text: str) -> list[tuple[int, int, str]]:
    """Return (line, column, name) for each forbidden character, 1-based."""
    found = []
    for line_number, line in enumerate(text.splitlines(), 1):
        for column, character in enumerate(line, 1):
            name = FORBIDDEN.get(character)
            if name is not None:
                found.append((line_number, column, name))
    return found


def public_paths() -> list[Path]:
    """The public files, release notes included, in a stable order."""
    paths = [ROOT / name for name in PUBLIC_FILES]
    paths += sorted((ROOT / RELEASE_NOTES).glob("*.md"))
    return paths


class ForbiddenCharacterTests(unittest.TestCase):
    def test_finds_each_forbidden_character_with_its_position(self) -> None:
        text = "plain line\nan em — dash\nA · B · C\n"
        self.assertEqual(
            forbidden_characters(text),
            [(2, 7, "em dash"), (3, 3, "middle dot"), (3, 7, "middle dot")],
        )

    def test_allows_hyphens_en_dashes_and_other_text(self) -> None:
        text = "a-b, a – b, Vyvræl, 59.1% ± 28, cargo run -- help\n"
        self.assertEqual(forbidden_characters(text), [])


class PublicTextTests(unittest.TestCase):
    def test_every_public_file_exists(self) -> None:
        for path in public_paths():
            with self.subTest(path=path.relative_to(ROOT).as_posix()):
                self.assertTrue(path.is_file())

    def test_release_notes_are_found(self) -> None:
        notes = sorted((ROOT / RELEASE_NOTES).glob("*.md"))
        # 0.1.0-alpha.1, 0.1.0-alpha.2, 0.1.0, 0.2.0 and 0.3.0 at least.
        self.assertGreaterEqual(len(notes), 5)

    def test_no_em_dash_or_middle_dot_in_public_text(self) -> None:
        for path in public_paths():
            relative = path.relative_to(ROOT).as_posix()
            with self.subTest(path=relative):
                found = forbidden_characters(path.read_text(encoding="utf-8"))
                self.assertEqual(
                    found,
                    [],
                    "\n".join(
                        f"{relative}:{line}:{column}: {name}"
                        for line, column, name in found
                    ),
                )


if __name__ == "__main__":
    unittest.main()
