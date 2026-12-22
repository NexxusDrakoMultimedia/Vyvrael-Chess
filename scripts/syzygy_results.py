# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""Writes src/syzygy/known_results.txt: tablebase results from python-chess.

    python scripts/syzygy_results.py FOLDER OUT

FOLDER holds all Syzygy tables of 3 to 5 pieces. Random legal positions are
drawn from a fixed seed and probed with python-chess, whose prober shares no
code with the engine's. For every table of 4 and 5 pieces the list takes:

- two positions of any result;
- one with an en passant capture, if both sides have a pawn;
- one cursed win and one blessed loss, if 3,000 tries find them.

It needs python-chess (`pip install chess`), a tool here and not a
dependency of the engine. The same folder, version and seed give the same
file. See docs/TESTING.md, "Unit tests".
"""

import pathlib
import random
import sys

SEED = 0x31031996
KINDS = {"P": 1, "N": 2, "B": 3, "R": 4, "Q": 5, "K": 6}
TRIES = 3000


def draw(chess, rng, name, en_passant):
    """A random position of table `name` with either side to move, or None."""
    board = chess.Board(None)
    board.turn = rng.random() < 0.5
    swap = rng.random() < 0.5
    white, black = name.split("v")
    todo = [(KINDS[c], not swap) for c in white] + [(KINDS[c], swap) for c in black]
    if en_passant:
        # A pawn that has just moved two squares, and one beside it.
        us, file = board.turn, rng.randrange(8)
        beside = [f for f in (file - 1, file + 1) if 0 <= f < 8]
        rank = 4 if us else 3
        board.set_piece_at(chess.square(file, rank), chess.Piece(1, not us))
        board.set_piece_at(chess.square(rng.choice(beside), rank), chess.Piece(1, us))
        todo.remove((1, us))
        todo.remove((1, not us))
        board.ep_square = chess.square(file, 5 if us else 2)
    for kind, color in todo:
        free = [
            square
            for square in chess.SQUARES
            if not board.piece_at(square) and (kind != 1 or 8 <= square < 56)
        ]
        board.set_piece_at(rng.choice(free), chess.Piece(kind, color))
    if not board.is_valid() or (en_passant and not board.has_legal_en_passant()):
        return None
    return board


def results(chess, tables, name):
    """The lines for one table, from a random stream of its own."""
    rng = random.Random(f"{SEED}:{name}")
    lines = []

    def take(board):
        fen = board.fen(en_passant="fen")
        lines.append(f"{fen};{tables.probe_wdl(board)};{tables.probe_dtz(board)}")

    while len(lines) < 2:
        if board := draw(chess, rng, name, False):
            take(board)
    white, black = name.split("v")
    if "P" in white and "P" in black:
        while not (board := draw(chess, rng, name, True)):
            pass
        take(board)
    rare = {1, -1}
    for _ in range(TRIES):
        board = draw(chess, rng, name, False)
        if board and (wdl := tables.probe_wdl(board)) in rare:
            rare.remove(wdl)
            take(board)
            if not rare:
                break
    return lines


def main(arguments):
    if len(arguments) != 2:
        sys.exit(__doc__)
    import chess
    import chess.syzygy

    folder, out = map(pathlib.Path, arguments)
    names = sorted(path.stem for path in folder.glob("*.rtbw") if len(path.stem) in (5, 6))
    if len(names) != 140:
        sys.exit(f"{folder}: {len(names)} WDL tables of 4 and 5 pieces, not 140")
    lines = [
        "# Results of 4- and 5-piece positions: FEN;WDL;DTZ, for the side to move.",
        "# Written by scripts/syzygy_results.py with python-chess "
        f"{chess.__version__} and seed {SEED:#x}.",
    ]
    with chess.syzygy.open_tablebase(str(folder)) as tables:
        for name in names:
            lines += results(chess, tables, name)
    out.write_text("\n".join(lines) + "\n", encoding="ascii", newline="\n")
    print(f"{out}: {len(lines) - 2} positions of {len(names)} tables")


if __name__ == "__main__":
    main(sys.argv[1:])
