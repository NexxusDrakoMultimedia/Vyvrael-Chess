// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The network as an [`Evaluator`].

use super::accumulator::Accumulator;
use super::inference::evaluate;
use super::network::Network;
use crate::board::Position;
use crate::eval::{Evaluator, Score};

/// A neural network that evaluates positions.
///
/// [`Evaluator::evaluate`] computes the accumulator of the position from
/// scratch, which is correct and slow. The search does not call it inside
/// the tree: it takes the network ([`Evaluator::network`]) and keeps the
/// accumulators itself, updated move by move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nnue {
    net: Network,
}

impl Nnue {
    /// An evaluator that scores with `net`.
    #[must_use]
    pub const fn new(net: Network) -> Self {
        Self { net }
    }

    /// The network it scores with.
    #[must_use]
    pub const fn network(&self) -> &Network {
        &self.net
    }
}

impl Evaluator for Nnue {
    fn evaluate(&self, pos: &Position) -> Score {
        let accumulator = Accumulator::from_position(&self.net, pos);
        evaluate(&self.net, &accumulator, pos.side_to_move())
    }

    fn name(&self) -> &'static str {
        "nnue"
    }

    fn network(&self) -> Option<&Network> {
        Some(&self.net)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::testing::{POSITIONS, swap_colours};
    use crate::rng::test_stream;

    fn fen(text: &str) -> Position {
        Position::from_fen(text).unwrap()
    }

    fn sample() -> Nnue {
        Nnue::new(Network::random(32, &mut test_stream(0)))
    }

    /// The side to move sees the same score in a position and in its
    /// colour-swapped mirror, as with the hand-crafted evaluation.
    #[test]
    fn evaluation_is_colour_symmetric() {
        let evaluator = sample();
        let mut scores = std::collections::BTreeSet::new();
        for position in POSITIONS {
            let score = evaluator.evaluate(&fen(position));
            let mirrored = evaluator.evaluate(&fen(&swap_colours(position)));
            assert_eq!(score, mirrored, "{position}");
            scores.insert(score);
        }
        assert!(scores.len() > 4, "the positions score alike: {scores:?}");
    }

    /// Unlike the hand-crafted evaluation, a network may value the move:
    /// the two halves swap output weights, and nothing makes the score of
    /// one side the negative of the other's.
    #[test]
    fn the_side_to_move_swaps_the_halves() {
        use crate::board::Color;
        let evaluator = sample();
        let net = evaluator.network();
        for position in POSITIONS {
            let pos = fen(position);
            let accumulator = Accumulator::from_position(net, &pos);
            let expected = evaluate(net, &accumulator, pos.side_to_move());
            assert_eq!(evaluator.evaluate(&pos), expected, "{position}");
        }
        let white = fen("4k3/8/8/8/3Q4/8/8/4K3 w - - 0 1");
        let black = fen("4k3/8/8/8/3Q4/8/8/4K3 b - - 0 1");
        let accumulator = Accumulator::from_position(net, &white);
        assert_eq!(accumulator, Accumulator::from_position(net, &black));
        let for_white = evaluate(net, &accumulator, Color::White);
        let for_black = evaluate(net, &accumulator, Color::Black);
        assert_eq!(evaluator.evaluate(&white), for_white);
        assert_eq!(evaluator.evaluate(&black), for_black);
        assert_ne!(for_white, for_black);
    }

    #[test]
    fn it_works_as_a_shared_trait_object() {
        let evaluator: std::sync::Arc<dyn Evaluator> = std::sync::Arc::new(sample());
        assert_eq!(evaluator.name(), "nnue");
        let expected = evaluator.evaluate(&Position::startpos());
        let workers: Vec<_> = (0..4)
            .map(|_| {
                let evaluator = std::sync::Arc::clone(&evaluator);
                std::thread::spawn(move || evaluator.evaluate(&Position::startpos()))
            })
            .collect();
        for worker in workers {
            assert_eq!(worker.join().unwrap(), expected);
        }
    }
}
