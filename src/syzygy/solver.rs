// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! A solver for the 3-piece endings, the independent check of the
//! tablebase prober.
//!
//! It works out every position of king and one piece against king from the
//! rules alone, by retrograde analysis over the engine's move generator
//! (which perft checks). It shares nothing with the prober: no table, no
//! numbering of positions, no decoding. White always has the piece, so
//! White never loses and Black never wins.

use std::sync::OnceLock;

use crate::board::{Color, PieceKind, Position, Square};
use crate::movegen::legal_moves;

/// What a position is worth to the side to move. The number is the
/// distance to the next capture, pawn move or mate in plies, the measure
/// the DTZ tables use, with both sides playing for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Solved {
    /// Not a legal position.
    Illegal,
    /// Neither side wins.
    Draw,
    /// The side to move (White) wins, zeroing or mating in this many plies.
    Win(u16),
    /// The side to move (Black) loses in this many plies; 0 is checkmate.
    Loss(u16),
}

/// All positions of king and one piece against king.
pub(super) struct Ending {
    solved: Vec<Solved>,
}

/// A move, as the solver sees it: where it leads.
#[derive(Clone, Copy)]
enum Step {
    /// To another position of this ending. `zeroing` is a pawn move.
    Stay { to: u32, zeroing: bool },
    /// Out of the ending, into one that is won for White.
    Won,
    /// Out of the ending, into a draw.
    Drawn,
}

const POSITIONS: usize = 2 * 64 * 64 * 64;

fn index(side: Color, white_king: usize, black_king: usize, piece: usize) -> usize {
    ((side.index() * 64 + white_king) * 64 + black_king) * 64 + piece
}

/// The number of `pos` if it is king and `kind` against king.
fn index_of(pos: &Position, kind: PieceKind) -> Option<usize> {
    let piece = pos.pieces_of(Color::White, kind).lsb()?;
    Some(index(
        pos.side_to_move(),
        pos.king_square(Color::White)?.index(),
        pos.king_square(Color::Black)?.index(),
        piece.index(),
    ))
}

/// The position with the given number, if it is legal. It goes through the
/// FEN reader, which refuses what is not.
fn position(number: usize, kind: PieceKind) -> Option<Position> {
    let squares = [(number >> 12) & 63, (number >> 6) & 63, number & 63];
    if squares[0] == squares[1] || squares[0] == squares[2] || squares[1] == squares[2] {
        return None;
    }
    let letters = ['K', 'k', kind.to_char().to_ascii_uppercase()];
    let mut fen = String::with_capacity(80);
    for rank in (0..8).rev() {
        for file in 0..8 {
            let square = rank * 8 + file;
            match squares.iter().position(|&held| held == square) {
                Some(which) => fen.push(letters[which]),
                None => fen.push('1'),
            }
        }
        if rank > 0 {
            fen.push('/');
        }
    }
    fen.push_str(if number >> 18 == Color::White.index() {
        " w - - 0 1"
    } else {
        " b - - 0 1"
    });
    Position::from_fen(&joined(&fen)).ok()
}

/// `fen` with each run of `1` joined into one digit.
fn joined(fen: &str) -> String {
    let (board, rest) = fen.split_once(' ').expect("a FEN has fields");
    let mut out = String::with_capacity(fen.len());
    let mut empty = 0u8;
    for c in board.chars().chain([' ']) {
        if c == '1' {
            empty += 1;
            continue;
        }
        if empty > 0 {
            out.push(char::from(b'0' + empty));
            empty = 0;
        }
        out.push(c);
    }
    out + rest
}

impl Ending {
    /// The ending of king and `kind` against king, solved once and kept.
    pub(super) fn of(kind: PieceKind) -> &'static Ending {
        static ENDINGS: [OnceLock<Ending>; 5] = [const { OnceLock::new() }; 5];
        ENDINGS[kind.index()].get_or_init(|| Ending::solve(kind))
    }

    /// What `pos` is worth, if it is king and `kind` against king with
    /// White holding the piece.
    pub(super) fn value(&self, pos: &Position, kind: PieceKind) -> Option<Solved> {
        Some(self.solved[index_of(pos, kind)?])
    }

    /// Every legal position of the ending with its value.
    pub(super) fn positions(
        &self,
        kind: PieceKind,
    ) -> impl Iterator<Item = (Position, Solved)> + '_ {
        self.solved
            .iter()
            .enumerate()
            .filter(|(_, solved)| **solved != Solved::Illegal)
            .map(move |(number, &solved)| {
                let pos = position(number, kind).expect("legal when it was solved");
                (pos, solved)
            })
    }

    fn solve(kind: PieceKind) -> Ending {
        let mut solved = vec![Solved::Illegal; POSITIONS];
        // Each position's moves, one after another in one list.
        let mut steps: Vec<Step> = Vec::new();
        let mut open: Vec<(u32, std::ops::Range<usize>)> = Vec::new();
        for (number, value) in solved.iter_mut().enumerate() {
            let Some(pos) = position(number, kind) else {
                continue;
            };
            let first = steps.len();
            for &mv in legal_moves(&pos).as_slice() {
                let mut next = pos.clone();
                let _ = next.make_move(mv);
                steps.push(match index_of(&next, kind) {
                    Some(to) => Step::Stay {
                        to: u32::try_from(to).expect("few positions"),
                        zeroing: next.halfmove_clock() == 0,
                    },
                    None => Self::outside(&next, mv.promotion()),
                });
            }
            *value = if steps.len() > first || !pos.in_check() {
                Solved::Draw
            } else {
                Solved::Loss(0)
            };
            if steps.len() > first {
                open.push((
                    u32::try_from(number).expect("few positions"),
                    first..steps.len(),
                ));
            }
        }
        // A pawn only moves forward: with the furthest pawns solved first,
        // what a pawn move leads to is always known.
        let ranks: &[usize] = if kind == PieceKind::Pawn {
            &[6, 5, 4, 3, 2, 1]
        } else {
            &[0]
        };
        for &rank in ranks {
            let mut left: Vec<_> = open
                .iter()
                .filter(|(number, _)| kind != PieceKind::Pawn || (number & 63) / 8 == rank as u32)
                .cloned()
                .collect();
            // Two rounds in a row without a new result: the rest is drawn.
            let mut quiet = 0;
            let mut plies = 1;
            while quiet < 2 {
                let mut found = Vec::new();
                left.retain(|(number, moves)| {
                    let value = Self::settled(&steps[moves.clone()], &solved, plies);
                    if let Some(value) = value {
                        found.push((*number, value));
                    }
                    value.is_none()
                });
                quiet = if found.is_empty() { quiet + 1 } else { 0 };
                for (number, value) in found {
                    solved[number as usize] = value;
                }
                plies += 1;
            }
        }
        Ending { solved }
    }

    /// Where a move that leaves the ending leads: a capture leaves bare
    /// kings, a promotion another ending of three pieces.
    fn outside(next: &Position, promotion: Option<PieceKind>) -> Step {
        match promotion.map(|kind| (kind, Ending::of(kind))) {
            Some((kind, ending)) => match ending.value(next, kind) {
                Some(Solved::Loss(_)) => Step::Won,
                _ => Step::Drawn,
            },
            None => Step::Drawn,
        }
    }

    /// The value of a position with these moves if it is settled in exactly
    /// `plies`, given everything settled in fewer.
    fn settled(moves: &[Step], solved: &[Solved], plies: u16) -> Option<Solved> {
        let mut longest = Some(0);
        for &step in moves {
            match step {
                Step::Won if plies == 1 => return Some(Solved::Win(1)),
                Step::Won | Step::Drawn => longest = None,
                Step::Stay { to, zeroing } => match solved[to as usize] {
                    Solved::Loss(_) if zeroing && plies == 1 => return Some(Solved::Win(1)),
                    Solved::Loss(n) if !zeroing && n + 1 == plies => {
                        return Some(Solved::Win(plies));
                    }
                    Solved::Win(n) => longest = longest.map(|most: u16| most.max(n)),
                    _ => longest = None,
                },
            }
        }
        (longest? + 1 == plies).then_some(Solved::Loss(plies))
    }
}

/// How many positions with `side` to move are legal, how many of them White
/// wins, and the most plies a win takes.
fn summary(kind: PieceKind, side: Color) -> (usize, usize, u16) {
    let half = side.index() * POSITIONS / 2;
    let mut counts = (0, 0, 0);
    for solved in &Ending::of(kind).solved[half..half + POSITIONS / 2] {
        match *solved {
            Solved::Illegal => {}
            Solved::Draw => counts.0 += 1,
            Solved::Win(n) | Solved::Loss(n) => {
                counts = (counts.0 + 1, counts.1 + 1, counts.2.max(n));
            }
        }
    }
    counts
}

/// The longest wins are published: ten moves with a queen, sixteen with a
/// rook. With White to move that is 19 and 31 plies. There is no pawn and
/// nothing to capture, so the distance is to mate.
#[test]
fn queen_and_rook_win_in_the_published_number_of_moves() {
    assert_eq!(summary(PieceKind::Queen, Color::White).2, 2 * 10 - 1);
    assert_eq!(summary(PieceKind::Rook, Color::White).2, 2 * 16 - 1);
    // With White to move both always win: the piece cannot be lost first.
    let (legal, won, _) = summary(PieceKind::Queen, Color::White);
    assert_eq!(legal, won);
    let (legal, won, _) = summary(PieceKind::Rook, Color::White);
    assert_eq!(legal, won);
}

/// A lone minor piece cannot win.
#[test]
fn a_lone_minor_piece_never_wins() {
    for kind in [PieceKind::Bishop, PieceKind::Knight] {
        for side in Color::ALL {
            let (legal, won, _) = summary(kind, side);
            assert!(legal > 100_000);
            assert_eq!(won, 0, "{kind:?}");
        }
    }
}

/// King and pawn against king: a bitbase of the pawn on files a to d only
/// holds 111,282 wins, as published at
/// <https://talkchess.com/viewtopic.php?p=503220>, which is half of all.
/// The split by side to move was counted from the Syzygy table with
/// python-chess 2.0.0 on 2026-12-22.
#[test]
fn king_and_pawn_has_the_published_totals() {
    let (legal, won, _) = summary(PieceKind::Pawn, Color::White);
    assert_eq!((legal, won), (163_328, 124_960));
    let white = won;
    let (legal, won, _) = summary(PieceKind::Pawn, Color::Black);
    assert_eq!((legal, won), (168_024, 97_604));
    assert_eq!(white + won, 2 * 111_282);
}

/// The numbering of positions goes both ways.
#[test]
fn positions_and_numbers_match() {
    let pos = Position::from_fen("8/8/8/4k3/8/8/4P3/4K3 b - - 0 1").unwrap();
    let number = index_of(&pos, PieceKind::Pawn).unwrap();
    let back = position(number, PieceKind::Pawn).unwrap();
    assert_eq!(back.to_fen(), pos.to_fen());
    assert_eq!(back.king_square(Color::Black), Some(Square::new(4, 4)));
    let ending = Ending::of(PieceKind::Pawn);
    for (pos, solved) in ending.positions(PieceKind::Pawn).step_by(97) {
        assert_eq!(ending.value(&pos, PieceKind::Pawn), Some(solved));
    }
}
