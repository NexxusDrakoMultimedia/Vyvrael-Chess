// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Reading a command's arguments: positional ones, flags with a value and
//! switches, in any order.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{self, BufRead, BufReader};

use crate::filter::{Filter, Speed};

/// A command's arguments, read.
#[derive(Debug, Default)]
pub struct Parsed {
    /// The arguments that are not flags, in order.
    pub positional: Vec<String>,
    values: BTreeMap<String, String>,
    switches: BTreeSet<String>,
}

/// The game filter's flags that take a value; its switch is
/// [`FILTER_SWITCH`].
pub const FILTER_FLAGS: [&str; 2] = ["--min-elo", "--speed"];
/// The filter's switch.
pub const FILTER_SWITCH: &str = "--include-bots";

impl Parsed {
    /// Reads `args`: `with_value` are the flags followed by a value,
    /// `switches` the flags that stand alone. `-` alone is positional
    /// (standard input).
    ///
    /// # Errors
    ///
    /// A message for an unknown flag, a flag given twice, or a flag
    /// without its value.
    pub fn read(args: &[String], with_value: &[&str], switches: &[&str]) -> Result<Parsed, String> {
        let mut parsed = Parsed::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let name = arg.as_str();
            if !name.starts_with("--") {
                parsed.positional.push(arg.clone());
            } else if with_value.contains(&name) {
                let value = args.next().ok_or_else(|| format!("{name} needs a value"))?;
                if parsed
                    .values
                    .insert(name.to_owned(), value.clone())
                    .is_some()
                {
                    return Err(format!("{name} is given twice"));
                }
            } else if switches.contains(&name) {
                if !parsed.switches.insert(name.to_owned()) {
                    return Err(format!("{name} is given twice"));
                }
            } else {
                return Err(format!("unknown flag {name}"));
            }
        }
        Ok(parsed)
    }

    /// Whether the switch was given.
    #[must_use]
    pub fn switch(&self, name: &str) -> bool {
        self.switches.contains(name)
    }

    /// The value of a flag, if it was given.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    /// A whole-number flag at least `min`, or `default` if not given.
    ///
    /// # Errors
    ///
    /// A message if the value is not such a number.
    pub fn number(&self, name: &str, min: u64, default: u64) -> Result<u64, String> {
        match self.value(name) {
            None => Ok(default),
            Some(text) => text
                .parse::<u64>()
                .ok()
                .filter(|number| *number >= min)
                .ok_or_else(|| {
                    format!("{name} must be a whole number of at least {min}, not {text}")
                }),
        }
    }

    /// The game filter the filter flags ask for: the default one changed
    /// by `--min-elo`, `--speed` (names separated by commas) and
    /// `--include-bots`.
    ///
    /// # Errors
    ///
    /// A message for a bad rating or an unknown speed.
    pub fn filter(&self) -> Result<Filter, String> {
        let mut filter = Filter::default();
        filter.min_elo = u32::try_from(self.number("--min-elo", 0, u64::from(filter.min_elo))?)
            .map_err(|_| "--min-elo is too large".to_owned())?;
        if let Some(names) = self.value("--speed") {
            filter.speeds = names
                .split(',')
                .map(|name| Speed::from_name(name).ok_or_else(|| format!("unknown speed {name}")))
                .collect::<Result<_, _>>()?;
        }
        filter.include_bots = self.switch(FILTER_SWITCH);
        Ok(filter)
    }

    /// Whether any of the filter's flags was given.
    #[must_use]
    pub fn asks_for_filter(&self) -> bool {
        FILTER_FLAGS.iter().any(|flag| self.value(flag).is_some()) || self.switch(FILTER_SWITCH)
    }
}

/// The input named `path`: standard input (`stdin`) for `-`, else the file.
///
/// # Errors
///
/// An error opening the file.
pub fn open<'a>(path: &str, stdin: &'a mut dyn BufRead) -> io::Result<Box<dyn BufRead + 'a>> {
    if path == "-" {
        Ok(Box::new(stdin))
    } else {
        Ok(Box::new(BufReader::with_capacity(
            1 << 16,
            File::open(path)?,
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|&arg| arg.to_owned()).collect()
    }

    #[test]
    fn flags_in_any_order() {
        let parsed = Parsed::read(
            &strings(&["a", "--max-ply", "20", "-", "--include-bots", "b"]),
            &["--max-ply"],
            &["--include-bots"],
        )
        .unwrap();
        assert_eq!(parsed.positional, ["a", "-", "b"]);
        assert_eq!(parsed.value("--max-ply"), Some("20"));
        assert_eq!(parsed.number("--max-ply", 1, 99), Ok(20));
        assert_eq!(parsed.number("--min-games", 1, 5), Ok(5));
        assert!(parsed.switch("--include-bots"));
        for (args, problem) in [
            (&["--max-ply"][..], "--max-ply needs a value"),
            (
                &["--max-ply", "1", "--max-ply", "2"],
                "--max-ply is given twice",
            ),
            (
                &["--include-bots", "--include-bots"],
                "--include-bots is given twice",
            ),
            (&["--nonsense"], "unknown flag --nonsense"),
        ] {
            let read = Parsed::read(&strings(args), &["--max-ply"], &["--include-bots"]);
            assert_eq!(read.unwrap_err(), problem, "{args:?}");
        }
        let zero = Parsed::read(&strings(&["--max-ply", "0"]), &["--max-ply"], &[]).unwrap();
        assert!(zero.number("--max-ply", 1, 9).is_err());
        let word = Parsed::read(&strings(&["--max-ply", "x"]), &["--max-ply"], &[]).unwrap();
        assert!(word.number("--max-ply", 1, 9).is_err());
    }

    #[test]
    fn the_filter_flags() {
        let none = Parsed::read(&[], &FILTER_FLAGS, &[FILTER_SWITCH]).unwrap();
        assert!(!none.asks_for_filter());
        assert_eq!(none.filter(), Ok(Filter::default()));
        let args = strings(&[
            "--min-elo",
            "2200",
            "--speed",
            "rapid,classical",
            "--include-bots",
        ]);
        let some = Parsed::read(&args, &FILTER_FLAGS, &[FILTER_SWITCH]).unwrap();
        assert!(some.asks_for_filter());
        assert_eq!(
            some.filter(),
            Ok(Filter {
                min_elo: 2200,
                speeds: vec![Speed::Rapid, Speed::Classical],
                include_bots: true,
            })
        );
        let bad = Parsed::read(&strings(&["--speed", "blitz,fast"]), &FILTER_FLAGS, &[]).unwrap();
        assert_eq!(bad.filter(), Err("unknown speed fast".to_owned()));
        let huge =
            Parsed::read(&strings(&["--min-elo", "99999999999"]), &FILTER_FLAGS, &[]).unwrap();
        assert!(huge.filter().is_err());
    }
}
