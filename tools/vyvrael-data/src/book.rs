// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Building a Polyglot opening book from games.
//!
//! Each game the filter keeps is played out to a number of plies, and every
//! move played counts a win, a draw or a loss for the side that played it.
//! A move played in too few games is left out, and so is one whose weight
//! comes to 0 (one that only ever lost). What is left is weighed as
//! PolyGlot's own `make-book` weighs it, two points a win and one a draw,
//! and written sorted, so that the same games give the same book, byte for
//! byte. Nothing is chosen at random.

use std::collections::BTreeMap;
use std::io::{self, BufRead};

use vyvrael::board::Color;

use crate::filter::Filter;
use crate::games::{GameReader, ReplayError};
use crate::pgn::GameResult;
use crate::polyglot::{Entry, encode_move, key};

/// How to build a book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookOptions {
    /// Which games to use.
    pub filter: Filter,
    /// Plies of each game counted, from the start.
    pub max_plies: usize,
    /// A move is kept only if played in at least this many games.
    pub min_games: u32,
    /// Stop after this many games used, for a trial on part of a file.
    pub max_games: Option<u64>,
    /// The most moves the builder may hold before it gives up, so that a
    /// file too large for the machine fails clearly instead of running out
    /// of memory or being cut short in silence.
    pub max_entries: usize,
}

impl Default for BookOptions {
    /// The book's defaults (the maintainer's decision for milestone 8).
    fn default() -> BookOptions {
        BookOptions {
            filter: Filter::default(),
            max_plies: 20,
            min_games: 5,
            max_games: None,
            max_entries: 30_000_000,
        }
    }
}

/// What building a book did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookReport {
    /// Games found: read and skipped.
    pub games: u64,
    /// Games that could not be read, by reason.
    pub skipped: BTreeMap<String, u64>,
    /// Games the filter turned down, by reason.
    pub filtered: BTreeMap<String, u64>,
    /// Games that could not be played out, by reason.
    pub unplayable: BTreeMap<String, u64>,
    /// Games whose moves were counted.
    pub used: u64,
    /// Different moves of different positions counted.
    pub moves: u64,
    /// Entries written: the moves played in enough games whose weight is
    /// above 0 (a move that only ever lost weighs 0 and is left out).
    pub entries: u64,
    /// Different positions with at least one entry.
    pub positions: u64,
}

/// Why a book could not be built.
#[derive(Debug)]
pub enum BookError {
    /// Reading the input failed.
    Io(io::Error),
    /// More different moves than [`BookOptions::max_entries`].
    TooManyEntries,
}

impl From<io::Error> for BookError {
    fn from(error: io::Error) -> BookError {
        BookError::Io(error)
    }
}

/// Builds a book from the games of `input`: its entries, sorted by key,
/// then weight (heaviest first), then move, and what was done.
///
/// # Errors
///
/// A [`BookError`] if reading fails or the moves outgrow `max_entries`.
pub fn build(
    input: impl BufRead,
    options: &BookOptions,
) -> Result<(Vec<Entry>, BookReport), BookError> {
    let mut report = BookReport::default();
    // Wins, draws and losses of each move of each position, for the side
    // that played it. A BTreeMap, not a HashMap: its order is fixed.
    let mut counts: BTreeMap<(u64, u16), [u32; 3]> = BTreeMap::new();
    let mut reader = GameReader::new(input);
    while let Some(game) = reader.next_game()? {
        if options.max_games.is_some_and(|max| report.used >= max) {
            break;
        }
        report.games += 1;
        let game = match game {
            Ok(game) => game,
            Err(skipped) => {
                *report
                    .skipped
                    .entry(skipped.reason.to_string())
                    .or_default() += 1;
                continue;
            }
        };
        if let Err(why) = options.filter.check(&game) {
            *report.filtered.entry(why.to_string()).or_default() += 1;
            continue;
        }
        // The filter has made sure the result is one of these.
        let white_scored = match game.tag("Result").and_then(GameResult::from_token) {
            Some(GameResult::WhiteWins) => 0,
            Some(GameResult::Draw) => 1,
            _ => 2,
        };
        let played = match game.replay(options.max_plies) {
            Ok(played) => played,
            Err(problem) => {
                let kind = match problem {
                    ReplayError::BadFen => "bad FEN",
                    ReplayError::IllegalMove { .. } => "illegal move",
                };
                *report.unplayable.entry(kind.to_owned()).or_default() += 1;
                continue;
            }
        };
        report.used += 1;
        for (pos, mv) in played {
            // A win for White is a loss for Black: 0 win, 1 draw, 2 loss.
            let outcome = match pos.side_to_move() {
                Color::White => white_scored,
                Color::Black => 2 - white_scored,
            };
            let count = counts.entry((key(&pos), encode_move(mv))).or_default();
            count[outcome] += 1;
            if counts.len() > options.max_entries {
                return Err(BookError::TooManyEntries);
            }
        }
    }
    report.moves = counts.len() as u64;
    let mut entries = Vec::new();
    let mut position: Vec<Entry> = Vec::new();
    let flush = |position: &mut Vec<Entry>, entries: &mut Vec<Entry>| {
        // Scale the position's weights into 16 bits, keeping their ratios,
        // and drop what falls to 0.
        let most = position
            .iter()
            .map(|e| u64::from(e.learn))
            .max()
            .unwrap_or(0);
        for entry in position.iter_mut() {
            let weight = u64::from(entry.learn);
            let scaled = if most > u64::from(u16::MAX) {
                weight * u64::from(u16::MAX) / most
            } else {
                weight
            };
            entry.weight = scaled as u16;
            entry.learn = 0;
        }
        position.retain(|entry| entry.weight > 0);
        position.sort_by(|a, b| b.weight.cmp(&a.weight).then(a.mv.cmp(&b.mv)));
        entries.append(position);
    };
    for (&(key, mv), &[wins, draws, losses]) in &counts {
        if wins + draws + losses < options.min_games {
            continue;
        }
        if position.first().is_some_and(|first| first.key != key) {
            flush(&mut position, &mut entries);
        }
        // The full weight waits in `learn` until the position is scaled.
        position.push(Entry {
            key,
            mv,
            weight: 0,
            learn: 2 * wins + draws,
        });
    }
    flush(&mut position, &mut entries);
    report.entries = entries.len() as u64;
    report.positions = entries
        .windows(2)
        .filter(|pair| pair[0].key != pair[1].key)
        .count() as u64
        + u64::from(!entries.is_empty());
    Ok((entries, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polyglot::{decode_move, entries_for};
    use vyvrael::board::Position;
    use vyvrael::movegen::find_legal_move;

    /// A rated blitz game of two strong players with these moves and
    /// result.
    fn game(moves: &str, result: &str) -> String {
        format!(
            "[Event \"Rated Blitz game\"]\n[Result \"{result}\"]\n[WhiteElo \"2200\"]\n\
             [BlackElo \"2200\"]\n[TimeControl \"300+0\"]\n[Termination \"Normal\"]\n\n\
             {moves} {result}\n\n"
        )
    }

    fn options(min_games: u32, max_plies: usize) -> BookOptions {
        BookOptions {
            min_games,
            max_plies,
            ..BookOptions::default()
        }
    }

    #[test]
    fn weights_from_results_for_the_mover() {
        let games = [
            game("1. e4 e5", "1-0"),
            game("1. e4 c5", "0-1"),
            game("1. e4 e5", "1/2-1/2"),
            game("1. d4 d5", "1-0"),
            "[Event \"Casual Blitz game\"]\n[Result \"1-0\"]\n\n1. c4 1-0\n\n".to_owned(),
        ]
        .concat();
        let (book, report) = build(games.as_bytes(), &options(1, 2)).unwrap();
        assert_eq!((report.games, report.used), (5, 4));
        assert_eq!(report.filtered.get("termination"), Some(&1));
        let start = Position::startpos();
        let moves: Vec<(String, u16)> = entries_for(&book, &start)
            .iter()
            .map(|e| (decode_move(&start, e.mv).unwrap().to_string(), e.weight))
            .collect();
        // e4: a win, a loss and a draw for White, 2 + 0 + 1; d4: a win, 2.
        assert_eq!(moves, [("e2e4".to_owned(), 3), ("d2d4".to_owned(), 2)]);
        let mut after_e4 = start.clone();
        let _undo = after_e4.make_move(find_legal_move(&start, "e2e4").unwrap());
        let replies: Vec<(String, u16)> = entries_for(&book, &after_e4)
            .iter()
            .map(|e| (decode_move(&after_e4, e.mv).unwrap().to_string(), e.weight))
            .collect();
        // For Black: e5 lost once and drew once (1); c5 won (2).
        assert_eq!(replies, [("c7c5".to_owned(), 2), ("e7e5".to_owned(), 1)]);
        // Five moves were counted; d5, which only lost, weighs 0 and is
        // left out, so four entries for two positions remain.
        assert_eq!((report.positions, report.entries, report.moves), (2, 4, 5));
        // Sorted by key, every key's entries together.
        assert!(book.windows(2).all(|pair| pair[0].key <= pair[1].key));
        // Too few games: only e4, played in three, is kept with three.
        let (strict, _) = build(games.as_bytes(), &options(3, 2)).unwrap();
        assert_eq!(strict.len(), 1);
        assert_eq!(strict[0].weight, 3);
        // A move that only ever lost weighs 0 and is left out.
        let lost = [game("1. f3 e5", "0-1"), game("1. f3 e5", "0-1")].concat();
        let (book, report) = build(lost.as_bytes(), &options(1, 1)).unwrap();
        assert!(book.is_empty());
        assert_eq!(report.moves, 1);
    }

    #[test]
    fn the_same_games_give_the_same_book() {
        let games: String = (0..30)
            .map(|i| {
                let result = ["1-0", "0-1", "1/2-1/2"][i % 3];
                let opening = ["1. e4 e5 2. Nf3", "1. d4 Nf6 2. c4", "1. e4 c5 2. Nf3"][i % 3];
                game(opening, result)
            })
            .collect();
        let first = build(games.as_bytes(), &BookOptions::default()).unwrap();
        let again = build(games.as_bytes(), &BookOptions::default()).unwrap();
        assert_eq!(first.0, again.0);
        assert_eq!(first.1, again.1);
        // Each opening was played ten times, always with the same result:
        // the moves of the side that always lost weigh 0, and the five
        // others remain (e4, shared by two openings, counts both).
        assert_eq!(first.1.entries, 5);
        // A cap on the games, and on the moves held.
        let capped = build(
            games.as_bytes(),
            &BookOptions {
                max_games: Some(3),
                min_games: 1,
                ..BookOptions::default()
            },
        )
        .unwrap();
        assert_eq!(capped.1.used, 3);
        let too_many = build(
            games.as_bytes(),
            &BookOptions {
                max_entries: 5,
                ..BookOptions::default()
            },
        );
        assert!(matches!(too_many, Err(BookError::TooManyEntries)));
    }

    #[test]
    fn heavy_weights_are_scaled_within_their_position() {
        // 40,000 wins for e4 and 20,000 for d4 weigh 80,000 and 40,000:
        // more than 16 bits, so both are scaled, keeping their ratio.
        let mut games = game("1. e4", "1-0").repeat(40_000);
        games.push_str(&game("1. d4", "1-0").repeat(20_000));
        let (book, _) = build(games.as_bytes(), &options(1, 1)).unwrap();
        let weights: Vec<u16> = book.iter().map(|entry| entry.weight).collect();
        assert_eq!(weights, [u16::MAX, u16::MAX / 2]);
    }
}
