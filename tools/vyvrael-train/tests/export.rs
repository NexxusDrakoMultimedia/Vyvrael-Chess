// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! An exported net against the trainer's own account of its network.
//!
//! The reference here uses nothing of the engine: it reads the quantised
//! bytes as bullet's example reads them (`examples/simple.rs`: the
//! feature weights by feature, the bias, the output weights with the side
//! to move's half first, the output bias), takes the input features from
//! bullet's own `Chess768` for a position read by bullet's own reader,
//! and computes the output as that example does. The engine, given the
//! same bytes through `export`, must give the same score for the same
//! position.

use bullet_lib::game::formats::bulletformat::ChessBoard;
use bullet_lib::game::inputs::{Chess768, SparseInputType};
use vyvrael::board::Position;
use vyvrael::eval::nnue::{Accumulator, MAX_EVAL, Network, QA, QB, SCALE, evaluate};
use vyvrael::rng::{DEFAULT_SEED, Rng};
use vyvrael_data::datagen::opening;
use vyvrael_train::export::{from_quantised, to_quantised};

/// The score bullet's example inference gives `fen` from the quantised
/// bytes of a network of width `hidden`, from the side to move's view.
fn reference(quantised: &[u8], hidden: usize, fen: &str) -> i64 {
    let value = |index: usize| -> i64 {
        i64::from(i16::from_le_bytes([
            quantised[2 * index],
            quantised[2 * index + 1],
        ]))
    };
    let (biases, output, output_bias) = (768 * hidden, 769 * hidden, 771 * hidden);
    let board: ChessBoard = format!("{fen} | 0 | 0.5").parse().unwrap();
    let mut us: Vec<i64> = (0..hidden).map(|unit| value(biases + unit)).collect();
    let mut them = us.clone();
    Chess768.map_features(&board, |stm, ntm| {
        for unit in 0..hidden {
            us[unit] += value(stm * hidden + unit);
            them[unit] += value(ntm * hidden + unit);
        }
    });
    let screlu = |sum: i64| sum.clamp(0, i64::from(QA)).pow(2);
    let mut sum = 0;
    for unit in 0..hidden {
        sum += screlu(us[unit]) * value(output + unit);
        sum += screlu(them[unit]) * value(output + hidden + unit);
    }
    (sum / i64::from(QA) + value(output_bias)) * i64::from(SCALE) / i64::from(QA * QB)
}

/// Positions of both sides to move: random openings and some by hand.
fn fens() -> Vec<String> {
    let mut fens: Vec<String> = (0..40)
        .filter_map(|index| opening(DEFAULT_SEED, index))
        .map(|(pos, _)| pos.to_fen())
        .collect();
    fens.extend(
        [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 b - - 0 1",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1",
            "Q7/7k/8/8/8/8/K7/7q b - - 12 80",
        ]
        .map(str::to_owned),
    );
    fens
}

#[test]
fn an_exported_net_scores_as_the_trainers_inference_does() {
    let fens = fens();
    let mut scores = Vec::new();
    for (case, hidden) in [(120, 1), (121, 16), (122, 128)] {
        // A test fixture's stream: 2^32 + case of the default seed.
        let mut rng = Rng::stream(DEFAULT_SEED, (1 << 32) + case);
        let quantised = to_quantised(&Network::random(hidden, &mut rng));
        let net = from_quantised(&quantised).unwrap();
        assert_eq!(net.hidden(), hidden);
        for fen in &fens {
            let pos = Position::from_fen(fen).unwrap();
            let ours = evaluate(
                &net,
                &Accumulator::from_position(&net, &pos),
                pos.side_to_move(),
            );
            let theirs = reference(&quantised, hidden, fen);
            assert!(theirs.abs() < i64::from(MAX_EVAL), "{fen}: {theirs}");
            assert_eq!(i64::from(ours), theirs, "{hidden} hidden, {fen}");
            scores.push(theirs);
        }
    }
    // The check means something only if the scores are not all alike.
    scores.sort_unstable();
    scores.dedup();
    assert!(scores.len() > 60, "{} different scores", scores.len());
}
