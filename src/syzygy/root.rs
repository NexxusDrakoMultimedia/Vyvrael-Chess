// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Which moves of a position keep its result, by the tables.

use super::folder::Tables;
use super::probe::Wdl;
use crate::board::{Move, Position};
use crate::movegen::legal_moves;

/// The moves worth searching, by the tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ranked {
    /// The moves of the best rank, in the order they were given.
    pub best: Vec<Move>,
    /// The result they reach for the side to move, the clock as it stands
    /// included: a win too slow for it is a [`Wdl::CursedWin`].
    pub result: Wdl,
    /// Whether the distances were known. If not, the moves keep the result
    /// but need not make progress.
    pub by_distance: bool,
}

/// A move's rank: its result, then how good it is among those.
type Rank = (Wdl, i32);

/// The most plies without a capture or pawn move that a win may need, the
/// clock included. The rule allows 100; one is kept back because a table may
/// say one too few.
const SAFE_PLIES: i32 = 99;

impl Tables {
    /// Ranks `moves`, legal moves of `pos`, and returns the best ones. The
    /// fifty-move rule counts, with the clock of `pos`. `repeated` says that
    /// a position has come up twice since the last capture or pawn move:
    /// only the fastest wins are then good enough, so that the game goes
    /// forward.
    ///
    /// `None` if the tables cannot rank every one of the moves: a ranking
    /// of some would be worse than none.
    #[must_use]
    pub fn rank_moves(&self, pos: &Position, moves: &[Move], repeated: bool) -> Option<Ranked> {
        if moves.is_empty() || !self.covers(pos) {
            return None;
        }
        let rank = |by_distance: bool| -> Option<Vec<Rank>> {
            moves
                .iter()
                .map(|&mv| {
                    let mut next = pos.clone();
                    let _ = next.make_move(mv);
                    if by_distance {
                        self.rank_by_distance(pos, &next, repeated)
                    } else {
                        Some((self.probe_wdl(&next)?.reversed(), 0))
                    }
                })
                .collect()
        };
        let (ranks, by_distance) = match rank(true) {
            Some(ranks) => (ranks, true),
            None => (rank(false)?, false),
        };
        let top = *ranks.iter().max()?;
        // In a lost position a capture or pawn move that still loses has no
        // distance to compare. It may well be the best defence (it may win a
        // rook), so it stays too, and the search decides.
        let kept = |rank: Rank| rank == top || (top.0 < Wdl::Draw && rank == (top.0, 0));
        Some(Ranked {
            best: moves
                .iter()
                .zip(&ranks)
                .filter(|&(_, &rank)| kept(rank))
                .map(|(&mv, _)| mv)
                .collect(),
            result: top.0,
            by_distance,
        })
    }

    /// The rank of the move from `pos` to `next`.
    fn rank_by_distance(&self, pos: &Position, next: &Position, repeated: bool) -> Option<Rank> {
        if next.halfmove_clock() == 0 {
            // The count starts again, so the result is the tables' own.
            let result = self.probe_wdl(next)?.reversed();
            return Some((
                result,
                if result == Wdl::Win && repeated {
                    -1
                } else {
                    0
                },
            ));
        }
        let distance = -self.probe_dtz(next)?;
        if distance == 1 && next.in_check() && legal_moves(next).as_slice().is_empty() {
            // Mate, which counts even on the last ply.
            return Some((Wdl::Win, if repeated { -1 } else { 0 }));
        }
        // From `pos`: this move is a ply too.
        let plies = distance.abs() + 1;
        let clock = i32::from(pos.halfmove_clock());
        Some(match distance.signum() {
            1 if plies + clock <= SAFE_PLIES => (Wdl::Win, if repeated { -plies } else { 0 }),
            1 => (Wdl::CursedWin, -plies),
            // Lost: the longer it lasts the better, and past the hundredth
            // ply it is a draw.
            -1 if plies + clock <= SAFE_PLIES + 1 => (Wdl::Loss, plies),
            -1 => (Wdl::BlessedLoss, plies),
            _ => (Wdl::Draw, 0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::PieceKind;
    use crate::syzygy::table::Kind;
    use crate::syzygy::{fixtures, solver};

    fn fen(text: &str) -> Position {
        Position::from_fen(text).unwrap()
    }

    /// Tables written from the solver's results.
    fn tables(kinds: &[(PieceKind, Kind)]) -> Tables {
        let mut tables = Tables::default();
        for &(kind, table) in kinds {
            let letter = kind.to_char().to_ascii_uppercase();
            tables.add_bytes(&format!("K{letter}vK"), table, fixtures::table(kind, table));
        }
        assert!(tables.bad().is_empty());
        tables
    }

    fn rank(tables: &Tables, pos: &Position, repeated: bool) -> Option<Ranked> {
        tables.rank_moves(pos, legal_moves(pos).as_slice(), repeated)
    }

    /// The solver's distance after `mv`, for the side that moved.
    fn exact(pos: &Position, mv: Move) -> i32 {
        let mut next = pos.clone();
        let _ = next.make_move(mv);
        let ending = solver::Ending::of(PieceKind::Rook);
        match ending.value(&next, PieceKind::Rook) {
            Some(solver::Solved::Loss(plies)) => i32::from(plies) + 1,
            _ => 0,
        }
    }

    const ROOK: [(PieceKind, Kind); 2] =
        [(PieceKind::Rook, Kind::Wdl), (PieceKind::Rook, Kind::Dtz)];

    /// Every winning move is as good as another, a move that leaves the
    /// rook to be taken is not among them; after a repetition only the
    /// fastest are left.
    #[test]
    fn winning_moves_stay_and_after_a_repetition_only_the_fastest() {
        let tables = tables(&ROOK);
        let pos = fen("8/8/8/3k4/8/8/3R4/3K4 b - - 0 1");
        assert_eq!(rank(&tables, &pos, false).unwrap().result, Wdl::Loss);
        let pos = fen("8/8/8/3k4/8/8/2R5/3K4 w - - 0 1");
        let ranked = rank(&tables, &pos, false).unwrap();
        assert_eq!((ranked.result, ranked.by_distance), (Wdl::Win, true));
        let wins: Vec<Move> = legal_moves(&pos)
            .as_slice()
            .iter()
            .copied()
            .filter(|&mv| exact(&pos, mv) > 0)
            .collect();
        assert_eq!(ranked.best, wins);
        // Rc4 and Rc5 put the rook next to the king.
        assert!(wins.len() + 2 <= legal_moves(&pos).as_slice().len());
        let fastest = wins.iter().map(|&mv| exact(&pos, mv)).min().unwrap();
        let ranked = rank(&tables, &pos, true).unwrap();
        assert!(ranked.best.iter().all(|&mv| exact(&pos, mv) == fastest));
        assert!(ranked.best.len() < wins.len());
    }

    /// With the clock running out only the wins fast enough are wins.
    #[test]
    fn the_clock_decides_which_wins_are_safe() {
        let tables = tables(&ROOK);
        let placed = |clock| fen(&format!("8/8/8/3k4/8/8/2R5/3K4 w - - {clock} 60"));
        let pos = placed(0);
        let plies = |mv| exact(&pos, mv);
        let fastest = legal_moves(&pos)
            .as_slice()
            .iter()
            .map(|&mv| plies(mv))
            .filter(|&plies| plies > 0)
            .min()
            .unwrap();
        let ranked = rank(&tables, &placed(99 - fastest), false).unwrap();
        assert_eq!(ranked.result, Wdl::Win);
        assert!(ranked.best.iter().all(|&mv| plies(mv) == fastest));
        // One ply later none is safe; the fastest is still tried.
        let ranked = rank(&tables, &placed(100 - fastest), false).unwrap();
        assert_eq!(ranked.result, Wdl::CursedWin);
        assert!(ranked.best.iter().all(|&mv| plies(mv) == fastest));
    }

    /// The side that is losing takes the rook if it can, and otherwise
    /// holds out for as long as it can.
    #[test]
    fn a_lost_side_resists_and_takes_a_draw() {
        let tables = tables(&ROOK);
        let pos = fen("8/8/8/3k4/2R5/8/8/3K4 b - - 0 1");
        let ranked = rank(&tables, &pos, false).unwrap();
        assert_eq!(ranked.result, Wdl::Draw);
        assert_eq!(ranked.best.len(), 1);
        assert!(ranked.best[0].is_capture());
        let pos = fen("8/8/8/3k4/8/8/3R4/3K4 b - - 0 1");
        let ranked = rank(&tables, &pos, false).unwrap();
        assert_eq!(ranked.result, Wdl::Loss);
        assert!(ranked.best.len() < legal_moves(&pos).as_slice().len());
    }

    /// Without distances the moves are ranked by result; if a table is
    /// missing for one move, nothing is ranked.
    #[test]
    fn less_than_all_tables() {
        let pos = fen("8/8/8/3k4/8/8/2R5/3K4 w - - 0 1");
        let ranked = rank(&tables(&ROOK[..1]), &pos, false).unwrap();
        assert_eq!((ranked.result, ranked.by_distance), (Wdl::Win, false));
        // A pawn about to promote: the table of the queen is there, that of
        // the rook is not.
        let some = tables(&[(PieceKind::Pawn, Kind::Wdl), (PieceKind::Queen, Kind::Wdl)]);
        let pos = fen("8/4P3/8/3k4/8/8/8/3K4 w - - 0 1");
        assert!(some.probe_wdl(&pos).is_some());
        assert_eq!(rank(&some, &pos, false), None);
        assert_eq!(some.rank_moves(&pos, &[], false), None);
    }
}
