// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The records `vyvrael-data records` writes, against the trainer's own
//! reader: `bulletformat`'s `ChessBoard`, as `bullet_lib` hands it on,
//! reads a line of text into the bytes it trains from, and those must be
//! the bytes of our record for the same line.

use bullet_lib::game::formats::bulletformat::{BulletFormat, ChessBoard};
use vyvrael::rng::DEFAULT_SEED;
use vyvrael_data::datagen::opening;
use vyvrael_data::records::{RECORD_BYTES, parse_line};

/// The bytes the trainer's reader makes of `line`.
fn theirs(line: &str) -> Vec<u8> {
    let board: ChessBoard = line.parse().expect("a line bullet's reader takes");
    ChessBoard::as_bytes_slice(&[board]).to_vec()
}

/// Lines of both sides to move, with scores of both signs and the three
/// results: random openings and positions picked by hand.
fn lines() -> Vec<String> {
    let mut fens: Vec<String> = (0..60)
        .filter_map(|index| opening(DEFAULT_SEED, index))
        .map(|(pos, _)| pos.to_fen())
        .collect();
    assert!(fens.len() > 50);
    fens.extend(
        [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 b - - 0 1",
            "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
            "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1",
            "7k/8/8/8/8/8/8/K7 w - - 0 1",
            "Q7/7k/8/8/8/8/K7/7q b - - 12 80",
        ]
        .map(str::to_owned),
    );
    fens.iter()
        .enumerate()
        .map(|(number, fen)| {
            let score = number as i32 * 97 - 2900;
            let result = ["1.0", "0.5", "0.0"][number % 3];
            format!("{fen} | {score} | {result}")
        })
        .collect()
}

#[test]
fn our_records_are_the_trainers_own() {
    assert_eq!(std::mem::size_of::<ChessBoard>(), RECORD_BYTES);
    let lines = lines();
    let (mut white, mut black) = (0, 0);
    for line in &lines {
        if line.contains(" w ") {
            white += 1;
        } else {
            black += 1;
        }
        assert_eq!(parse_line(line).unwrap().to_vec(), theirs(line), "{line}");
    }
    assert!(white > 50 && black >= 5, "{white} and {black}");
    // The largest scores either way, for both sides to move.
    for side in ["w", "b"] {
        for score in [32_767, -32_767] {
            let line = format!("4k3/8/8/8/8/8/4P3/4K3 {side} - - 0 1 | {score} | 0.5");
            assert_eq!(parse_line(&line).unwrap().to_vec(), theirs(&line), "{line}");
        }
    }
}

/// Every line of a data file against the trainer's reader: a check to
/// run by hand on a real file, named in `VYVRAEL_RECORDS_FILE` (a path
/// that is not absolute is taken from the repository's root).
/// `cargo test --release -p vyvrael-train --test records -- --ignored`
#[test]
#[ignore = "reads the data file named in VYVRAEL_RECORDS_FILE"]
fn every_line_of_a_data_file_is_the_trainers_own() {
    let named = std::env::var("VYVRAEL_RECORDS_FILE").expect("VYVRAEL_RECORDS_FILE names a file");
    // Cargo runs a test in its package's folder, two below the root.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(&named);
    let text = std::fs::read_to_string(&path).expect("the file can be read");
    let path = path.display();
    let mut count = 0u64;
    for line in text.lines() {
        assert_eq!(parse_line(line).unwrap().to_vec(), theirs(line), "{line}");
        count += 1;
    }
    assert!(count > 0, "{path} has no line");
    eprintln!("{count} lines of {path} match");
}
