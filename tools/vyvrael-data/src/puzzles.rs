// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! A tactical test suite from the Lichess puzzle database.
//!
//! The database is a CSV file with a header line. In each puzzle `FEN` is
//! the position before the opponent's move, and `Moves` (UCI notation,
//! separated by spaces) starts with that move, followed by the solution.
//! The suite's record is the position after the opponent's move, with the
//! solver's first move as the best move (`bm`); when that move mates, every
//! move that mates is a best move, since any mate solves it.

use std::collections::BTreeMap;
use std::io::{self, BufRead};

use vyvrael::board::{Move, Position};
use vyvrael::epd::EpdRecord;
use vyvrael::movegen::{find_legal_move, legal_moves, to_san};

/// Which puzzles to keep.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PuzzleFilter {
    /// Rated at least this.
    pub min_rating: Option<u32>,
    /// Rated at most this.
    pub max_rating: Option<u32>,
    /// With at least one of these themes; any theme if empty.
    pub themes: Vec<String>,
    /// Read the FEN in the repair mode (see
    /// [`Position::from_fen_repaired`]).
    pub repair: bool,
}

/// What building the suite did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PuzzleReport {
    /// Puzzle lines read, the header not included.
    pub rows: u64,
    /// Lines not used, by reason.
    pub skipped: BTreeMap<String, u64>,
    /// Puzzles the filter turned down, by reason.
    pub filtered: BTreeMap<String, u64>,
    /// Puzzles whose FEN was repaired (with `repair` only).
    pub repaired: u64,
    /// Records written.
    pub written: u64,
}

/// The fields of one CSV line. A field may be quoted, with `""` for a
/// quote inside it.
fn fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '"' if quoted && letters.peek() == Some(&'"') => {
                field.push('"');
                letters.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(std::mem::take(&mut field)),
            _ => field.push(letter),
        }
    }
    fields.push(field);
    fields
}

/// Builds the suite from the puzzles of `input` that `filter` keeps, in the
/// order of the file, at most `limit` of them.
///
/// # Errors
///
/// An error reading, or [`io::ErrorKind::InvalidData`] if the header lacks
/// a column the suite needs (`PuzzleId`, `FEN`, `Moves`, `Rating`,
/// `Themes`).
pub fn build(
    input: impl BufRead,
    filter: &PuzzleFilter,
    limit: Option<u64>,
) -> io::Result<(Vec<EpdRecord>, PuzzleReport)> {
    let mut report = PuzzleReport::default();
    let mut records = Vec::new();
    let mut lines = input.lines();
    let header = fields(lines.next().transpose()?.unwrap_or_default().trim_end());
    let column = |name: &str| {
        header
            .iter()
            .position(|field| field == name)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("no {name} column in the header"),
                )
            })
    };
    let [id, fen, moves, rating, themes] = [
        column("PuzzleId")?,
        column("FEN")?,
        column("Moves")?,
        column("Rating")?,
        column("Themes")?,
    ];
    let skip = |report: &mut PuzzleReport, why: &str| {
        *report.skipped.entry(why.to_owned()).or_default() += 1;
    };
    for line in lines {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if limit.is_some_and(|limit| report.written >= limit) {
            break;
        }
        report.rows += 1;
        let row = fields(line.trim_end());
        let field = |index: usize| row.get(index).map(String::as_str);
        let (Some(name), Some(fen), Some(moves), Some(rating), Some(themes)) = (
            field(id),
            field(fen),
            field(moves),
            field(rating),
            field(themes),
        ) else {
            skip(&mut report, "missing fields");
            continue;
        };
        let Ok(rating) = rating.parse::<u32>() else {
            skip(&mut report, "bad rating");
            continue;
        };
        if filter.min_rating.is_some_and(|min| rating < min)
            || filter.max_rating.is_some_and(|max| rating > max)
        {
            *report.filtered.entry("rating".to_owned()).or_default() += 1;
            continue;
        }
        let tagged: Vec<&str> = themes.split_whitespace().collect();
        if !filter.themes.is_empty() && !filter.themes.iter().any(|t| tagged.contains(&t.as_str()))
        {
            *report.filtered.entry("themes".to_owned()).or_default() += 1;
            continue;
        }
        let read = if filter.repair {
            Position::from_fen_repaired(fen)
        } else {
            Position::from_fen(fen).map(|pos| (pos, Default::default()))
        };
        let Ok((mut pos, repairs)) = read else {
            skip(&mut report, "bad FEN");
            continue;
        };
        let mut moves = moves.split_whitespace();
        let Some(theirs) = moves.next().and_then(|text| find_legal_move(&pos, text)) else {
            skip(&mut report, "bad opponent's move");
            continue;
        };
        let _undo = pos.make_move(theirs);
        let Some(answer) = moves.next().and_then(|text| find_legal_move(&pos, text)) else {
            skip(&mut report, "bad solution");
            continue;
        };
        let best: Vec<Move> = if mates(&pos, answer) {
            legal_moves(&pos)
                .iter()
                .copied()
                .filter(|&mv| mates(&pos, mv))
                .collect()
        } else {
            vec![answer]
        };
        let best: Vec<String> = best.iter().map(|&mv| to_san(&pos, mv)).collect();
        report.repaired += u64::from(!repairs.is_empty());
        report.written += 1;
        records.push(EpdRecord {
            position: pos,
            operations: vec![
                ("bm".to_owned(), best.join(" ")),
                ("id".to_owned(), name.to_owned()),
                ("c0".to_owned(), format!("rating {rating}; themes {themes}")),
            ],
        });
    }
    Ok((records, report))
}

/// Whether `mv` mates in `pos`.
fn mates(pos: &Position, mv: Move) -> bool {
    let mut after = pos.clone();
    let _undo = after.make_move(mv);
    after.in_check() && legal_moves(&after).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Puzzles written for the test, in the database's columns.
    const PUZZLES: &str = "\
PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags
aaaa1,6k1/1p3ppp/8/8/8/8/5PPP/R5K1 b - - 0 1,b7b6 a1a8,900,80,90,100,mate mateIn1 backRankMate,https://example.org/1,
bbbb2,7k/p4Q2/6K1/8/8/8/8/8 b - - 0 1,a7a6 f7g7,1100,80,90,100,mate mateIn1,https://example.org/2,
cccc3,4k3/8/8/2q5/8/8/8/3RK3 b - - 0 1,c5d5 d1d5 e8e7,1500,80,90,100,hangingPiece crushing,https://example.org/3,
dddd4,4k3/8/8/8/8/8/8/4K3 x - - 0 1,e1e2 e8e7,1000,80,90,100,endgame,https://example.org/4,
eeee5,4k3/8/8/8/8/8/8/4K3 w - - 0 1,e1e5 e8e7,1000,80,90,100,endgame,https://example.org/5,
ffff6,4k3/8/8/8/8/8/8/4K3 w - - 0 1,e1e2 e8e1,1000,80,90,100,endgame,https://example.org/6,
gggg7,4k3/8/8/8/8/8/8/4K3 w - - 0 1,e1e2,strong,80,90,100,endgame,https://example.org/7,
hhhh8,r3k3/8/8/8/8/8/8/4K3 w KQkq - 0 1,e1e2 e8e7,1200,80,90,100,\"endgame, short\",https://example.org/8,
";

    #[test]
    fn a_suite_from_puzzles() {
        let (records, report) = build(PUZZLES.as_bytes(), &PuzzleFilter::default(), None).unwrap();
        let lines: Vec<String> = records.iter().map(EpdRecord::to_epd).collect();
        assert_eq!(
            lines,
            [
                "6k1/5ppp/1p6/8/8/8/5PPP/R5K1 w - - bm Ra8#; id \"aaaa1\"; \
                 c0 \"rating 900; themes mate mateIn1 backRankMate\";",
                // Any of the four mates solves it.
                "7k/5Q2/p5K1/8/8/8/8/8 w - - bm Qg7# Qh7# Qe8# Qf8#; id \"bbbb2\"; \
                 c0 \"rating 1100; themes mate mateIn1\";",
                "4k3/8/8/3q4/8/8/8/3RK3 w - - bm Rxd5; id \"cccc3\"; \
                 c0 \"rating 1500; themes hangingPiece crushing\";",
            ]
        );
        assert_eq!((report.rows, report.written, report.repaired), (8, 3, 0));
        for (why, count) in [
            ("bad FEN", 2),
            ("bad opponent's move", 1),
            ("bad solution", 1),
            ("bad rating", 1),
        ] {
            assert_eq!(report.skipped.get(why), Some(&count), "{why}");
        }
        // Each record reads back, and its best moves are legal.
        for line in &lines {
            let record = EpdRecord::parse(line).unwrap();
            for san in record.words("bm") {
                assert!(vyvrael::movegen::find_san_move(&record.position, san).is_some());
            }
        }
    }

    #[test]
    fn filters_limits_and_repairs() {
        let rated = PuzzleFilter {
            min_rating: Some(1000),
            max_rating: Some(1200),
            ..PuzzleFilter::default()
        };
        let (records, report) = build(PUZZLES.as_bytes(), &rated, None).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(report.filtered.get("rating"), Some(&2));
        let themed = PuzzleFilter {
            themes: vec!["hangingPiece".to_owned(), "nothing".to_owned()],
            ..PuzzleFilter::default()
        };
        let (records, _) = build(PUZZLES.as_bytes(), &themed, None).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].operand("id"), Some("cccc3"));
        let (first, _) = build(PUZZLES.as_bytes(), &PuzzleFilter::default(), Some(1)).unwrap();
        assert_eq!(first.len(), 1);
        // The stale castling rights of the last puzzle, repaired; its theme
        // field was quoted, with a comma inside.
        let repair = PuzzleFilter {
            repair: true,
            ..PuzzleFilter::default()
        };
        let (records, report) = build(PUZZLES.as_bytes(), &repair, None).unwrap();
        assert_eq!((report.written, report.repaired), (4, 1));
        assert!(
            records[3]
                .to_epd()
                .ends_with("c0 \"rating 1200; themes endgame, short\";")
        );
        // A header without a needed column.
        let wrong = build("PuzzleId,FEN\n".as_bytes(), &PuzzleFilter::default(), None);
        assert_eq!(wrong.unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(fields("a,\"b,\"\"c\"\"\",d"), ["a", "b,\"c\"", "d"]);
    }
}
