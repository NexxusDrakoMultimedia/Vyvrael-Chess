// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The PGN reader fed generated games, whole and damaged.
//!
//! Games are random legal games, written as Lichess writes them (tags,
//! numbered moves in SAN, clock comments, a variation now and then, the
//! result), from the engine's own generator at its default seed, so every
//! run reads the same text. Whole, they must read back as the moves
//! played; damaged, the reader must never panic, must always reach the end
//! of the input, and every game it reads must be one it can say what of.

use vyvrael::board::{Move, Position};
use vyvrael::movegen::{legal_moves, to_san};
use vyvrael::rng::Rng;
use vyvrael_data::games::GameReader;

/// A random legal game of at most `plies` plies from the start position.
fn random_game(rng: &mut Rng, plies: usize) -> Vec<Move> {
    let mut pos = Position::startpos();
    let mut moves = Vec::new();
    for _ in 0..plies {
        let legal = legal_moves(&pos);
        if legal.is_empty() {
            break;
        }
        let mv = legal.as_slice()[rng.next_below(legal.len() as u64) as usize];
        moves.push(mv);
        let _undo = pos.make_move(mv);
    }
    moves
}

/// The game written as PGN text, with comments and a variation here and
/// there as Lichess and annotators write them.
fn pgn(rng: &mut Rng, number: usize, moves: &[Move]) -> String {
    let mut text = format!(
        "[Event \"Generated {number}\"]\n[Site \"https://example.org/{number}\"]\n\
         [White \"A \\\"quoted\\\" player\"]\n[Black \"B\"]\n[Result \"*\"]\n\n"
    );
    let mut pos = Position::startpos();
    for (ply, &mv) in moves.iter().enumerate() {
        if ply % 2 == 0 {
            text.push_str(&format!("{}. ", ply / 2 + 1));
        } else if rng.next_below(4) == 0 {
            text.push_str(&format!("{}... ", ply / 2 + 1));
        }
        text.push_str(&to_san(&pos, mv));
        text.push(' ');
        match rng.next_below(6) {
            0 => text.push_str("{ [%clk 0:03:00] } "),
            1 => text.push_str("$1 "),
            2 => text.push_str("(1. a3 { line\n} h6) "),
            _ => {}
        }
        if rng.next_below(8) == 0 {
            text.push('\n');
        }
        let _undo = pos.make_move(mv);
    }
    text.push_str("*\n\n");
    text
}

/// Every game read, as moves (or `None` for a skipped one).
fn read_all(text: &[u8]) -> Vec<Option<Vec<Move>>> {
    let mut reader = GameReader::new(text);
    let mut read = Vec::new();
    while let Some(game) = reader.next_game().unwrap() {
        read.push(game.ok().and_then(|game| {
            game.replay(usize::MAX)
                .ok()
                .map(|played| played.into_iter().map(|(_, mv)| mv).collect())
        }));
    }
    read
}

#[test]
fn generated_games_read_back_as_played() {
    let mut rng = Rng::default();
    let mut text = String::new();
    let mut played = Vec::new();
    for number in 0..2_000 {
        let plies = rng.next_below(120) as usize;
        let moves = random_game(&mut rng, plies);
        text.push_str(&pgn(&mut rng, number, &moves));
        played.push(moves);
    }
    let read = read_all(text.as_bytes());
    assert_eq!(read.len(), played.len());
    for (number, (read, played)) in read.iter().zip(&played).enumerate() {
        assert_eq!(read.as_ref(), Some(played), "game {number}");
    }
}

#[test]
fn damaged_games_never_stop_the_reader() {
    const ALPHABET: &[u8] = b"[]{}()\";$.\n 0123456789-/*+#=!?abcdefghxKQRBNO\xff\xc3";
    let mut rng = Rng::default();
    let (mut whole, mut skipped_or_wrong) = (0, 0);
    for round in 0..400 {
        let mut text = String::new();
        for number in 0..5 {
            let plies = rng.next_below(60) as usize;
            let moves = random_game(&mut rng, plies);
            text.push_str(&pgn(&mut rng, round * 5 + number, &moves));
        }
        let mut bytes = text.into_bytes();
        for _ in 0..rng.next_below(12) {
            let at = rng.next_below(bytes.len() as u64) as usize;
            let letter = ALPHABET[rng.next_below(ALPHABET.len() as u64) as usize];
            match rng.next_below(3) {
                0 => bytes[at] = letter,
                1 => {
                    bytes.remove(at);
                }
                _ => bytes.insert(at, letter),
            }
        }
        for game in read_all(&bytes) {
            match game {
                Some(_) => whole += 1,
                None => skipped_or_wrong += 1,
            }
        }
    }
    assert!(
        whole > 1_000,
        "only {whole} games of damaged files were whole"
    );
    assert!(
        skipped_or_wrong > 400,
        "only {skipped_or_wrong} games were refused"
    );
}
