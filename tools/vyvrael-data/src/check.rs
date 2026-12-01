// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! `pgn-check`: reading every game of a PGN file and counting what can be
//! used, before anything is built from it.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, BufRead};

use crate::filter::Filter;
use crate::games::GameReader;

/// What a PGN file holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckReport {
    /// Games found: read and skipped.
    pub games: u64,
    /// Games that could not be read, by reason.
    pub skipped: BTreeMap<String, u64>,
    /// Games the filter turned down, by reason (with a filter only).
    pub filtered: BTreeMap<String, u64>,
    /// Games that could not be played out, by reason.
    pub unplayable: BTreeMap<String, u64>,
    /// Games read, kept and played out to the ply limit.
    pub played: u64,
    /// Plies played out, over those games.
    pub plies: u64,
}

/// Reads every game of `input`, applies `filter` if there is one, and
/// plays the games kept out for at most `max_plies` plies.
///
/// # Errors
///
/// Only an error reading the input.
pub fn check(
    input: impl BufRead,
    max_plies: usize,
    filter: Option<&Filter>,
) -> io::Result<CheckReport> {
    let mut report = CheckReport::default();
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
        if let Some(Err(why)) = filter.map(|filter| filter.check(&game)) {
            *report.filtered.entry(why.to_string()).or_default() += 1;
            continue;
        }
        match game.replay(max_plies) {
            Ok(played) => {
                report.played += 1;
                report.plies += played.len() as u64;
            }
            Err(problem) => {
                // The kind of problem, not the move: so that counts add up.
                let kind = match problem {
                    crate::games::ReplayError::BadFen => "bad FEN",
                    crate::games::ReplayError::IllegalMove { .. } => "illegal move",
                };
                *report.unplayable.entry(kind.to_owned()).or_default() += 1;
            }
        }
    }
    Ok(report)
}

impl fmt::Display for CheckReport {
    /// The report as lines of `name: count`, the counts by reason indented
    /// under their total, in a fixed order.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "games: {}", self.games)?;
        for (name, counts) in [
            ("skipped", &self.skipped),
            ("filtered out", &self.filtered),
            ("not played out", &self.unplayable),
        ] {
            writeln!(f, "{name}: {}", counts.values().sum::<u64>())?;
            for (reason, count) in counts {
                writeln!(f, "  {reason}: {count}")?;
            }
        }
        writeln!(f, "played out: {}", self.played)?;
        writeln!(f, "plies: {}", self.plies)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "\
[Event \"Rated Blitz game\"]
[Result \"1-0\"]
[WhiteElo \"2100\"]
[BlackElo \"2050\"]
[TimeControl \"180+0\"]
[Termination \"Normal\"]

1. e4 e5 2. Nf3 Nc6 1-0

[Event \"Casual Blitz game\"]
[Result \"0-1\"]

1. d4 d5 0-1

[Event \"bad]

1. e4 *

[Event \"Rated Blitz game\"]
[Result \"1-0\"]
[WhiteElo \"2100\"]
[BlackElo \"2050\"]
[TimeControl \"180+0\"]
[Termination \"Normal\"]

1. e4 e5 2. Ke3 1-0
";

    #[test]
    fn counts_with_and_without_a_filter() {
        let all = check(FILE.as_bytes(), usize::MAX, None).unwrap();
        assert_eq!(all.games, 4);
        assert_eq!(
            all.skipped.get("a tag pair is not [Name \"value\"]"),
            Some(&1)
        );
        assert!(all.filtered.is_empty());
        assert_eq!(all.unplayable.get("illegal move"), Some(&1));
        assert_eq!((all.played, all.plies), (2, 6));
        assert_eq!(
            all.to_string(),
            "games: 4\nskipped: 1\n  a tag pair is not [Name \"value\"]: 1\nfiltered out: 0\n\
             not played out: 1\n  illegal move: 1\nplayed out: 2\nplies: 6\n"
        );
        let kept = check(FILE.as_bytes(), usize::MAX, Some(&Filter::default())).unwrap();
        // The casual game has no `Termination` tag either, which is
        // looked at first.
        assert_eq!(kept.filtered.get("termination"), Some(&1));
        assert_eq!((kept.played, kept.plies), (1, 4));
        // A ply limit stops before the illegal move.
        let short = check(FILE.as_bytes(), 2, None).unwrap();
        assert_eq!((short.played, short.plies), (3, 6));
        assert!(short.unplayable.is_empty());
        assert_eq!(check(&b""[..], 1, None).unwrap(), CheckReport::default());
    }
}
