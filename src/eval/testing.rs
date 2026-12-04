// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Helpers shared by the tests of the evaluators.

/// The same position with the colours swapped: the board flipped top to
/// bottom, every piece recoloured, and the side to move, castling rights
/// and en passant square swapped to match.
pub(crate) fn swap_colours(text: &str) -> String {
    let swap_case = |c: char| {
        if c.is_ascii_uppercase() {
            c.to_ascii_lowercase()
        } else {
            c.to_ascii_uppercase()
        }
    };
    let fields: Vec<&str> = text.split(' ').collect();
    let board: Vec<String> = fields[0]
        .split('/')
        .rev()
        .map(|rank| rank.chars().map(swap_case).collect())
        .collect();
    let side = if fields[1] == "w" { "b" } else { "w" };
    let castling = if fields[2] == "-" {
        "-".to_owned()
    } else {
        // Keep the canonical KQkq order after swapping case.
        let swapped: String = fields[2].chars().map(swap_case).collect();
        "KQkq".chars().filter(|&c| swapped.contains(c)).collect()
    };
    let en_passant = match fields[3].as_bytes() {
        [file, b'3'] => format!("{}6", *file as char),
        [file, b'6'] => format!("{}3", *file as char),
        _ => "-".to_owned(),
    };
    format!(
        "{} {side} {castling} {en_passant} {} {}",
        board.join("/"),
        fields[4],
        fields[5]
    )
}

/// Sample positions: full boards, an endgame, castling rights on one side
/// only, an en passant square and both sides to move.
pub(crate) const POSITIONS: [&str; 8] = [
    crate::board::START_FEN,
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    "rnbqkbnr/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3",
    "8/8/8/4k3/8/8/4P3/K7 b - - 3 40",
];
