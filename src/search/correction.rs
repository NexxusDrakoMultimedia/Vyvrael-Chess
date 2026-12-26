// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Correction history: how far the static evaluation has been off, by pawn
//! structure.
//!
//! The evaluation misjudges some kinds of position again and again: it
//! likes a locked centre too much, say, or misses what a passed pawn is
//! worth. The search finds that out, since it sees what becomes of the
//! position, and the pawns change little from one line to the next. So the
//! table remembers, for the side to move and the pawns on the board, by how
//! much the search's results differed from the evaluation, and the search
//! adds that to the evaluation wherever it asks for one.

use crate::board::Color;
use crate::eval::Score;

/// How many pawn structures are told apart for each side to move, a power
/// of two. Two that share an entry share its correction.
const ENTRIES: usize = 16_384;

/// The corrections are kept in this many parts of a centipawn, so that
/// small steps are not lost.
const GRAIN: i32 = 256;

/// No correction is larger than this, in centipawns: it is a hint, not a
/// second evaluation. The customary figure; it is not one of the numbers in
/// [`Tunables`](super::Tunables).
pub(super) const CORRECTION_MAX: Score = 32;

/// A result moves the average by its weight in [`WEIGHTS`] parts.
const WEIGHTS: i32 = 256;

/// The largest weight a result has.
const WEIGHT_MAX: i32 = 16;

/// How much a result found `depth` plies deep counts: the deeper, the more
/// it knows.
fn weight(depth: u32) -> i32 {
    i32::try_from(depth)
        .unwrap_or(WEIGHT_MAX)
        .saturating_add(1)
        .min(WEIGHT_MAX)
}

/// For each side to move and pawn structure, the running average of how far
/// the search's results were from the static evaluation.
///
/// It belongs to one search, through all its iterations, and is emptied
/// when the next begins, as the history of the quiet moves is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Corrections {
    /// White's entries, then Black's, in [`GRAIN`] parts of a centipawn.
    values: Vec<i32>,
}

impl Corrections {
    /// A table that knows nothing: every correction is 0.
    pub(super) fn new() -> Corrections {
        Corrections {
            values: vec![0; Color::COUNT * ENTRIES],
        }
    }

    /// Forgets everything.
    pub(super) fn clear(&mut self) {
        self.values.fill(0);
    }

    /// Where the pawns with this hash (see
    /// [`Position::pawn_hash`](crate::board::Position::pawn_hash)) have
    /// their entry when `side` is to move.
    const fn index(side: Color, pawn_hash: u64) -> usize {
        side.index() * ENTRIES + (pawn_hash as usize & (ENTRIES - 1))
    }

    /// What to add to the evaluation of a position with these pawns, from
    /// the view of `side`, which is to move: whole centipawns, rounded
    /// towards 0, at most [`CORRECTION_MAX`] either way.
    pub(super) fn value(&self, side: Color, pawn_hash: u64) -> Score {
        self.values[Self::index(side, pawn_hash)] / GRAIN
    }

    /// Notes that a search `depth` plies deep found a position with these
    /// pawns to be worth `error` more to `side`, which was to move, than
    /// the evaluation (without a correction) said.
    pub(super) fn learn(&mut self, side: Color, pawn_hash: u64, error: Score, depth: u32) {
        let limit = CORRECTION_MAX * GRAIN;
        let weight = weight(depth);
        let value = &mut self.values[Self::index(side, pawn_hash)];
        let average = (*value * (WEIGHTS - weight) + error * GRAIN * weight) / WEIGHTS;
        *value = average.clamp(-limit, limit);
    }
}

// Checked when the crate is compiled: no error between two undecided scores
// makes the sum in `learn` overflow.
const _: () = assert!(
    (2 * super::DECIDED_BOUND as i64 * WEIGHT_MAX as i64 + (CORRECTION_MAX * WEIGHTS) as i64)
        * (GRAIN as i64)
        < i32::MAX as i64
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deeper_results_weigh_more_up_to_a_limit() {
        assert_eq!(weight(0), 1);
        assert_eq!(weight(1), 2);
        assert_eq!(weight(14), 15);
        assert_eq!(weight(15), WEIGHT_MAX);
        assert_eq!(weight(16), WEIGHT_MAX);
        assert_eq!(weight(u32::MAX), WEIGHT_MAX);
    }

    #[test]
    fn a_correction_is_known_by_side_and_pawns() {
        let mut corrections = Corrections::new();
        assert_eq!(corrections.value(Color::White, 7), 0);
        // 16 parts in 256 of 160 centipawns.
        corrections.learn(Color::White, 7, 160, 15);
        assert_eq!(corrections.value(Color::White, 7), 10);
        // Not with the other side to move, nor with other pawns.
        assert_eq!(corrections.value(Color::Black, 7), 0);
        assert_eq!(corrections.value(Color::White, 8), 0);
        corrections.learn(Color::Black, 7, -160, 15);
        assert_eq!(corrections.value(Color::Black, 7), -10);
        assert_eq!(corrections.value(Color::White, 7), 10);
        // Only the low bits of the hash choose the entry.
        let far = 7 + ENTRIES as u64;
        assert_eq!(corrections.value(Color::White, far), 10);
        assert_eq!(corrections.value(Color::White, u64::MAX), 0);
        corrections.clear();
        assert_eq!(corrections, Corrections::new());
    }

    /// The same error again and again is learned, from either side of it,
    /// and an evaluation that is right is left alone.
    #[test]
    fn the_correction_settles_on_the_error() {
        for error in [-20, 0, 20] {
            for start in [-1_000, 0, 1_000] {
                let mut corrections = Corrections::new();
                corrections.learn(Color::White, 0, start, 15);
                for _ in 0..500 {
                    corrections.learn(Color::White, 0, error, 8);
                }
                let value = corrections.value(Color::White, 0);
                assert!((value - error).abs() <= 1, "{value} for {error}");
            }
        }
    }

    /// However large the errors, the correction stays within its limit.
    #[test]
    fn a_correction_never_passes_its_limit() {
        let mut corrections = Corrections::new();
        let huge = 2 * super::super::DECIDED_BOUND;
        for _ in 0..100 {
            corrections.learn(Color::White, 3, huge, 60);
            corrections.learn(Color::Black, 3, -huge, 60);
            assert_eq!(corrections.value(Color::White, 3), CORRECTION_MAX);
            assert_eq!(corrections.value(Color::Black, 3), -CORRECTION_MAX);
        }
        // It comes down again as smaller errors follow.
        for _ in 0..100 {
            corrections.learn(Color::White, 3, 0, 15);
        }
        assert!(corrections.value(Color::White, 3) < CORRECTION_MAX / 4);
    }
}
