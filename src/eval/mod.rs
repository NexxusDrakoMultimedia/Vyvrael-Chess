// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Static evaluation: a number saying how good a position looks without
//! searching any further.
//!
//! See `docs/ARCHITECTURE.md` ("Evaluation") for the design.

mod handcrafted;
mod material;
pub mod nnue;
mod phase;
mod pst;
mod report;
mod tapered;
#[cfg(test)]
pub(crate) mod testing;

pub use handcrafted::{Breakdown, HandCrafted};
pub use material::{Material, material_balance, material_of, piece_value};
pub use phase::{MAX_PHASE, game_phase, phase_weight};
pub use pst::{piece_square, piece_square_balance};
pub use report::{network_report, report};
pub use tapered::Tapered;

use std::sync::Arc;

use crate::board::{Color, Position};

/// An evaluation in centipawns: 100 is roughly the value of a pawn.
///
/// Positive is good for whichever side the score is "relative to", which is
/// always stated where a score is produced.
pub type Score = i32;

/// Something that can evaluate a position.
///
/// Search talks to evaluation only through this trait, so the hand-crafted
/// evaluation and a neural network are interchangeable and can be compared
/// by playing them against each other.
///
/// Evaluators must be `Send + Sync`: search runs on its own thread (so the
/// engine can still hear `stop`), and later on several threads at once, all
/// sharing one evaluator. An evaluator that needs scratch state per search
/// must keep it outside the shared object.
pub trait Evaluator: Send + Sync {
    /// The static evaluation of `pos` **from the point of view of the side
    /// to move**: positive means the side to move stands better.
    ///
    /// This is the convention negamax search needs. The position should be
    /// "quiet" for the number to mean much; resolving captures first is
    /// search's job (quiescence search), not the evaluator's.
    fn evaluate(&self, pos: &Position) -> Score;

    /// A short name for logs and for comparing evaluators.
    fn name(&self) -> &'static str;

    /// The neural network this evaluator scores with, if it is one.
    ///
    /// An evaluator that returns a network promises that
    /// [`Evaluator::evaluate`] gives exactly what [`nnue::evaluate`] gives
    /// for that network, the position's accumulator and its side to move.
    /// The search then keeps the accumulators itself, updated move by
    /// move, and does not call `evaluate` inside the tree: that is the
    /// per-search state an evaluator may not hold. Outside the tree it
    /// still may (weakened play does, once, for a search cut short in its
    /// first move).
    fn network(&self) -> Option<&nnue::Network> {
        None
    }
}

/// The evaluator the engine uses unless told otherwise: the network that
/// comes with it ([`nnue::embedded`]), as the UCI loop plays with
/// `UseNNUE` on and no `EvalFile`.
///
/// What must not change when the network does (self-play data for
/// training, the search's own tests) names [`HandCrafted`] instead.
#[must_use]
pub fn default_evaluator() -> Arc<dyn Evaluator> {
    nnue::embedded()
}

/// Converts a score counted as "White minus Black" into the score from the
/// point of view of `side_to_move`.
///
/// Evaluators add up what each side has, which naturally gives a
/// White-relative number; this turns it into what [`Evaluator::evaluate`]
/// must return.
#[must_use]
pub const fn relative_to(side_to_move: Color, white_minus_black: Score) -> Score {
    match side_to_move {
        Color::White => white_minus_black,
        Color::Black => -white_minus_black,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in evaluator that always says White is a pawn up.
    struct WhiteIsAPawnUp;

    impl Evaluator for WhiteIsAPawnUp {
        fn evaluate(&self, pos: &Position) -> Score {
            relative_to(pos.side_to_move(), 100)
        }

        fn name(&self) -> &'static str {
            "white-is-a-pawn-up"
        }
    }

    #[test]
    fn relative_to_flips_the_sign_for_black() {
        assert_eq!(relative_to(Color::White, 35), 35);
        assert_eq!(relative_to(Color::Black, 35), -35);
        assert_eq!(relative_to(Color::Black, -120), 120);
        assert_eq!(relative_to(Color::White, 0), relative_to(Color::Black, 0));
    }

    /// The evaluator is created on one thread and used on another, and can
    /// be shared by several at once.
    #[test]
    fn evaluators_cross_and_share_threads() {
        fn assert_send_sync<T: Send + Sync + ?Sized>() {}
        assert_send_sync::<dyn Evaluator>();
        assert_send_sync::<Box<dyn Evaluator>>();

        let evaluator: Box<dyn Evaluator> = Box::new(WhiteIsAPawnUp);
        let moved = std::thread::spawn(move || evaluator.evaluate(&Position::startpos()));
        assert_eq!(moved.join().unwrap(), 100);

        let shared: std::sync::Arc<dyn Evaluator> = std::sync::Arc::new(WhiteIsAPawnUp);
        let workers: Vec<_> = (0..4)
            .map(|_| {
                let evaluator = std::sync::Arc::clone(&shared);
                std::thread::spawn(move || evaluator.evaluate(&Position::startpos()))
            })
            .collect();
        for worker in workers {
            assert_eq!(worker.join().unwrap(), 100);
        }
    }

    /// Search holds the evaluator as a trait object so it can be swapped at
    /// run time (hand-crafted or network).
    #[test]
    fn evaluators_can_be_used_as_trait_objects() {
        let evaluator: Box<dyn Evaluator> = Box::new(WhiteIsAPawnUp);
        let white = Position::startpos();
        let black =
            Position::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1")
                .unwrap();
        assert_eq!(evaluator.evaluate(&white), 100);
        assert_eq!(evaluator.evaluate(&black), -100);
        assert_eq!(evaluator.name(), "white-is-a-pawn-up");
    }
}
