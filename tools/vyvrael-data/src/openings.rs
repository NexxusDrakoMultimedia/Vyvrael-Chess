// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Opening positions taken from games: the positions reached after a given
//! number of plies, counted, most common first.

use std::collections::BTreeMap;
use std::io::{self, BufRead};

use vyvrael::board::{MoveKind, Position};
use vyvrael::epd::EpdRecord;
use vyvrael::movegen::legal_moves;

use crate::filter::Filter;
use crate::games::{GameReader, ReplayError};

/// What extracting openings did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpeningsReport {
    /// Games found: read and skipped.
    pub games: u64,
    /// Games that could not be read, by reason.
    pub skipped: BTreeMap<String, u64>,
    /// Games the filter turned down, by reason.
    pub filtered: BTreeMap<String, u64>,
    /// Games that could not be played out to the ply, by reason (a game
    /// that ends before it is "too short").
    pub unplayable: BTreeMap<String, u64>,
    /// Games that reached the ply.
    pub used: u64,
    /// Different positions reached.
    pub positions: u64,
}

/// The positions reached after `ply` plies in the games of `input` that
/// `filter` keeps, each with how many games reached it: the most common
/// first, then by the text of the position, so that the order is fixed.
/// Positions reached by fewer than `min_count` games are left out, and at
/// most `limit` are returned. At most `max_positions` different positions
/// are held while counting, so that a file too large for the machine fails
/// clearly instead of running out of memory.
///
/// # Errors
///
/// An error reading the input, or one of kind
/// [`io::ErrorKind::OutOfMemory`] when more than `max_positions` different
/// positions are reached.
pub fn extract(
    input: impl BufRead,
    ply: usize,
    filter: &Filter,
    min_count: u64,
    limit: Option<usize>,
    max_positions: usize,
) -> io::Result<(Vec<(EpdRecord, u64)>, OpeningsReport)> {
    let mut report = OpeningsReport::default();
    // By the EPD text of the position: its four fields, in a fixed order.
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut reader = GameReader::new(input);
    while let Some(game) = reader.next_game()? {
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
        if let Err(why) = filter.check(&game) {
            *report.filtered.entry(why.to_string()).or_default() += 1;
            continue;
        }
        let reached = match game.replay(ply) {
            Ok(played) if played.len() == ply => {
                let (mut pos, mv) = played.last().map_or_else(
                    || (Position::startpos(), None),
                    |(pos, mv)| (pos.clone(), Some(*mv)),
                );
                if let Some(mv) = mv {
                    let _undo = pos.make_move(mv);
                }
                pos
            }
            Ok(_) => {
                *report.unplayable.entry("too short".to_owned()).or_default() += 1;
                continue;
            }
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
        let record = EpdRecord {
            position: without_idle_en_passant(&reached),
            operations: Vec::new(),
        };
        *counts.entry(record.to_epd()).or_default() += 1;
        if counts.len() > max_positions {
            return Err(io::Error::new(
                io::ErrorKind::OutOfMemory,
                format!("more than {max_positions} different positions to hold"),
            ));
        }
    }
    report.positions = counts.len() as u64;
    let mut found: Vec<(String, u64)> = counts
        .into_iter()
        .filter(|&(_, count)| count >= min_count)
        .collect();
    // The most common first; ties in the order of the text.
    found.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    found.truncate(limit.unwrap_or(usize::MAX));
    let records = found
        .into_iter()
        .map(|(text, count)| {
            let mut record = EpdRecord::parse(&text).expect("written by to_epd");
            record.operations.push(("c0".to_owned(), games(count)));
            (record, count)
        })
        .collect();
    Ok((records, report))
}

/// `pos` without its en passant square unless an en passant capture is
/// legal. The engine keeps the square after every double push, so without
/// this the same position reached by two move orders could be written two
/// ways and counted twice.
fn without_idle_en_passant(pos: &Position) -> Position {
    let capture = legal_moves(pos)
        .iter()
        .any(|mv| mv.kind() == MoveKind::EnPassant);
    if pos.en_passant().is_none() || capture {
        return pos.clone();
    }
    let fen = pos.to_fen();
    let mut fields: Vec<&str> = fen.split(' ').collect();
    fields[3] = "-";
    Position::from_fen(&fields.join(" ")).expect("the same position without its square")
}

/// `count` games, in words.
fn games(count: u64) -> String {
    if count == 1 {
        "1 game".to_owned()
    } else {
        format!("{count} games")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(moves: &str) -> String {
        format!(
            "[Event \"Rated Blitz game\"]\n[Result \"1-0\"]\n[WhiteElo \"2200\"]\n\
             [BlackElo \"2200\"]\n[TimeControl \"300+0\"]\n[Termination \"Normal\"]\n\n\
             {moves} 1-0\n\n"
        )
    }

    #[test]
    fn positions_after_a_ply_most_common_first() {
        let games = [
            game("1. e4 e5 2. Nf3"),
            game("1. e4 e5 2. Nc3"),
            game("1. d4 d5"),
            game("1. e4 e5"),
            game("1. Nf3 d5 2. d4"),
            game("1. d4 d5 2. Nf3"),
            game("1. e4"),
        ]
        .concat();
        let filter = Filter::default();
        let (found, report) = extract(games.as_bytes(), 2, &filter, 1, None, usize::MAX).unwrap();
        let lines: Vec<String> = found.iter().map(|(record, _)| record.to_epd()).collect();
        assert_eq!(
            lines,
            [
                "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - c0 \"3 games\";",
                "rnbqkbnr/ppp1pppp/8/3p4/3P4/8/PPP1PPPP/RNBQKBNR w KQkq - c0 \"2 games\";",
                "rnbqkbnr/ppp1pppp/8/3p4/8/5N2/PPPPPPPP/RNBQKB1R w KQkq - c0 \"1 game\";",
            ]
        );
        assert_eq!((report.games, report.used, report.positions), (7, 6, 3));
        assert_eq!(report.unplayable.get("too short"), Some(&1));
        // Transpositions meet: 1. Nf3 d5 2. d4 and 1. d4 d5 2. Nf3.
        let (after_three, _) = extract(games.as_bytes(), 3, &filter, 2, None, usize::MAX).unwrap();
        assert_eq!(after_three.len(), 1);
        assert_eq!(after_three[0].1, 2);
        // A minimum count, a limit, and the start position at ply 0.
        let (common, _) = extract(games.as_bytes(), 2, &filter, 2, None, usize::MAX).unwrap();
        assert_eq!(common.len(), 2);
        let (top, _) = extract(games.as_bytes(), 2, &filter, 1, Some(1), usize::MAX).unwrap();
        assert_eq!(top.len(), 1);
        let (start, _) = extract(games.as_bytes(), 0, &filter, 1, None, usize::MAX).unwrap();
        assert_eq!(start[0].1, 7);
        // An en passant square is kept where the capture is legal.
        let capture = game("1. e4 a6 2. e5 d5");
        let (kept, _) = extract(capture.as_bytes(), 4, &filter, 1, None, usize::MAX).unwrap();
        assert!(kept[0].0.to_epd().contains(" w KQkq d6 "), "{kept:?}");
        // More different positions than allowed is an error.
        let too_many = extract(games.as_bytes(), 2, &filter, 1, None, 2).unwrap_err();
        assert_eq!(too_many.kind(), io::ErrorKind::OutOfMemory);
        assert_eq!(
            extract(games.as_bytes(), 2, &filter, 1, None, 3)
                .unwrap()
                .0
                .len(),
            3
        );
        // The same games, the same lines.
        let (again, _) = extract(games.as_bytes(), 2, &filter, 1, None, usize::MAX).unwrap();
        assert_eq!(again, found);
    }
}
