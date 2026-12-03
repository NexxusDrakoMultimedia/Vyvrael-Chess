// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The output layer: from an accumulator to a score in centipawns.
//!
//! In real numbers the network computes
//!
//! ```text
//! SCALE * (sum of screlu(a) * w over both halves + bias)
//! ```
//!
//! with `screlu(a) = clamp(a, 0, 1)^2`, the side to move's half first. The
//! stored numbers are scaled: an accumulator value by `QA`, an output
//! weight by `QB` and the output bias by `QA * QB`. So in integers, with
//! `v = clamp(a, 0, QA)`:
//!
//! ```text
//! sum   = sum of v * v * w            (scaled by QA * QA * QB)
//! score = (sum / QA + bias) * SCALE / (QA * QB)
//! ```
//!
//! Both divisions round towards zero. **Bounds.** One term is at most
//! `255^2 * 32,768 = 2,130,739,200` in magnitude, which fits an `i32`, but
//! a sum of terms need not, so the sum is an `i64`: with at most
//! `2 * MAX_HIDDEN = 4,096` terms it stays below `8.8 * 10^12`. After the
//! division by `QA`, adding the bias and multiplying by `SCALE` it stays
//! below `1.4 * 10^13`, far inside an `i64`. The result is then limited to
//! [`MAX_EVAL`], so it fits a [`Score`] and never looks like a mate.

use super::accumulator::Accumulator;
use super::network::{Network, QA, QB, SCALE};
use crate::board::Color;
use crate::eval::Score;

/// The largest score a network gives, in either direction. It is below
/// the scores the search keeps for mates.
pub const MAX_EVAL: Score = 30_000;

/// One half's part of the output sum: `v * v * w` over its units.
fn half_sum(sums: &[i16], weights: &[i16]) -> i64 {
    let qa = QA as i16;
    sums.iter()
        .zip(weights)
        .map(|(&sum, &weight)| {
            let clipped = i32::from(sum.clamp(0, qa));
            i64::from(clipped * clipped * i32::from(weight))
        })
        .sum()
}

/// The network's score for the position `accumulator` was computed for,
/// in centipawns **from the point of view of `side_to_move`**, between
/// `-MAX_EVAL` and [`MAX_EVAL`].
///
/// # Panics
///
/// Panics if `accumulator` was computed with a network of another width.
#[must_use]
pub fn evaluate(net: &Network, accumulator: &Accumulator, side_to_move: Color) -> Score {
    let hidden = net.hidden();
    let own = accumulator.half(side_to_move);
    let theirs = accumulator.half(side_to_move.flip());
    assert_eq!(own.len(), hidden, "an accumulator of another network");
    let (own_weights, their_weights) = net.output_weights().split_at(hidden);
    let sum = half_sum(own, own_weights) + half_sum(theirs, their_weights);
    let qa = i64::from(QA);
    let score = (sum / qa + i64::from(net.output_bias())) * i64::from(SCALE) / (qa * i64::from(QB));
    let limit = i64::from(MAX_EVAL);
    Score::try_from(score.clamp(-limit, limit)).expect("within MAX_EVAL")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Position;
    use crate::eval::nnue::INPUTS;
    use crate::rng::test_stream;

    const POSITIONS: [&str; 6] = [
        crate::board::START_FEN,
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 b - - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        "rnbqkbnr/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3",
        "8/8/8/4k3/8/8/4P3/K7 b - - 3 40",
    ];

    /// A net of one hidden unit: every feature weighs `weight`, so each
    /// half's sum is `bias + weight * pieces`.
    fn one_unit(weight: i16, bias: i16, output: [i16; 2], output_bias: i16) -> Network {
        let weights = vec![weight; INPUTS];
        Network::from_parts(1, weights, vec![bias], output.to_vec(), output_bias).unwrap()
    }

    fn score(net: &Network, text: &str) -> Score {
        let pos = Position::from_fen(text).unwrap();
        evaluate(
            net,
            &Accumulator::from_position(net, &pos),
            pos.side_to_move(),
        )
    }

    /// The same computation in real numbers, from the de-quantised
    /// parameters.
    fn reference(net: &Network, text: &str) -> f64 {
        let pos = Position::from_fen(text).unwrap();
        let accumulator = Accumulator::from_position(net, &pos);
        let (qa, qb) = (f64::from(QA), f64::from(QB));
        let mut output = f64::from(net.output_bias()) / (qa * qb);
        let sides = [pos.side_to_move(), pos.side_to_move().flip()];
        for (half, side) in sides.into_iter().enumerate() {
            let weights = &net.output_weights()[half * net.hidden()..];
            for (&sum, &weight) in accumulator.half(side).iter().zip(weights) {
                let activation = (f64::from(sum) / qa).clamp(0.0, 1.0);
                output += activation * activation * f64::from(weight) / qb;
            }
        }
        output * f64::from(SCALE)
    }

    /// Worked by hand. Start position, 32 pieces: each half's sum is
    /// 5 + 3 * 32 = 101. sum = 101^2 * 64 + 101^2 * -32 = 326,432;
    /// 326,432 / 255 = 1,280; (1,280 + 1,000) * 400 / 16,320 = 55.
    #[test]
    fn a_small_net_gives_the_score_worked_by_hand() {
        let net = one_unit(3, 5, [64, -32], 1000);
        assert_eq!(score(&net, POSITIONS[0]), 55);
    }

    #[test]
    fn the_activation_clips_at_zero_and_at_qa() {
        // Sums of -27 on both sides: nothing passes, only the bias is left.
        let negative = one_unit(-1, 5, [64, 64], 16_320);
        assert_eq!(score(&negative, POSITIONS[0]), 400);
        // Sums of 20 * 32 = 640, clipped to 255: 2 * 255^2 * 64 / 255 is
        // 32,640, times 400 / 16,320 is 800, the largest two units of
        // weight 1.0 can give.
        let saturated = one_unit(20, 0, [64, 64], 0);
        assert_eq!(score(&saturated, POSITIONS[0]), 800);
        // At exactly QA nothing is lost: 3 pieces of weight 85.
        let exact = one_unit(85, 0, [64, 64], 0);
        assert_eq!(score(&exact, POSITIONS[5]), 800);
    }

    #[test]
    fn the_side_to_move_gets_the_first_half_of_the_output_weights() {
        // Own pieces weigh 60, the other side's nothing; only the first
        // output weight counts. White has 2 pieces, Black 1.
        let mut weights = vec![0_i16; INPUTS];
        weights[..INPUTS / 2].fill(60);
        let net = Network::from_parts(1, weights, vec![0], vec![64, 0], 0).unwrap();
        let black_to_move = score(&net, "8/8/8/4k3/8/8/4P3/K7 b - - 3 40");
        let white_to_move = score(&net, "8/8/8/4k3/8/8/4P3/K7 w - - 3 40");
        // 60^2 * 64 / 255 = 903, * 400 / 16,320 = 22; 120^2 gives 3,614
        // and 88.
        assert_eq!((black_to_move, white_to_move), (22, 88));
    }

    #[test]
    fn integer_inference_stays_within_a_centipawn_of_real_arithmetic() {
        // The two divisions each drop less than one unit: less than
        // 400 / 16,320 of a centipawn, then less than one centipawn.
        let tolerance = 1.0 + f64::from(SCALE) / f64::from(QA * QB);
        for (case, hidden) in [1, 8, 128, 256].into_iter().enumerate() {
            let net = Network::random(hidden, &mut test_stream(case as u64));
            let mut distinct = std::collections::BTreeSet::new();
            for text in POSITIONS {
                let (integer, real) = (score(&net, text), reference(&net, text));
                assert!(
                    (f64::from(integer) - real).abs() < tolerance,
                    "{hidden} hidden, {text}: {integer} against {real}"
                );
                assert!(integer.abs() < MAX_EVAL, "{hidden} hidden, {text}");
                distinct.insert(integer);
            }
            // One unit of small weights can score every position alike.
            assert!(
                hidden == 1 || distinct.len() > 1,
                "{hidden} hidden: every score is the same"
            );
        }
    }

    /// The largest net of the largest weights: the sum passes the range of
    /// an `i32` many times over, and the score is limited, not wrapped.
    #[test]
    fn the_largest_sums_are_limited_not_wrapped() {
        let hidden = crate::eval::nnue::MAX_HIDDEN;
        let net = |output: i16| {
            Network::from_parts(
                hidden,
                vec![8; INPUTS * hidden],
                vec![0; hidden],
                vec![output; 2 * hidden],
                output,
            )
            .unwrap()
        };
        assert_eq!(score(&net(i16::MAX), POSITIONS[0]), MAX_EVAL);
        assert_eq!(score(&net(i16::MIN), POSITIONS[0]), -MAX_EVAL);
        const { assert!(MAX_EVAL < crate::search::MATE_BOUND) };
    }
}
