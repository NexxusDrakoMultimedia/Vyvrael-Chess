// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The `vyvrael-data` command line.

use std::io::{self, BufRead, Write};

use crate::args::{self, FILTER_FLAGS, FILTER_SWITCH, Parsed};
use crate::check::check;

/// What `vyvrael-data help` prints.
pub const USAGE: &str = "\
Usage:
  vyvrael-data pgn-check <pgn|-> [--max-ply N] [filter]
                                           count the games of a PGN file that
                                           can be read and played out
  vyvrael-data help                        show this text

filter (any of these flags filters the games, from the book's defaults):
  --min-elo N        both players rated at least N (default 2000)
  --speed LIST       speeds kept, separated by commas, from ultrabullet,
                     bullet, blitz, rapid, classical and correspondence
                     (default blitz,rapid,classical)
  --include-bots     keep games with a player titled BOT

pgn-check reads every game, plays each out (to N plies with --max-ply) and
prints how many there were, how many were skipped, filtered out or could
not be played out, each by reason, and how many were played out.

Open data tooling for Vyvrael. Input is read from a file or, given as -,
from standard input, so that compressed files can be piped in:
  zstd -dc FILE.pgn.zst | vyvrael-data <command> - ...
Nothing it writes depends on the run: the same input and arguments give
the same output.
";

/// Exit status for success.
pub const EXIT_OK: u8 = 0;
/// Exit status for a command that was understood and could not be carried
/// out, such as a file that cannot be read.
pub const EXIT_FAILURE: u8 = 1;
/// Exit status for a command line that could not be understood.
pub const EXIT_USAGE: u8 = 2;

/// Runs the command line `args` (without the program name), reading
/// standard input from `input` where a command is given `-`, writing
/// results to `out` and diagnostics to `err`, and returns the process exit
/// status.
///
/// # Errors
///
/// Returns an error only if writing to `out` or `err` fails.
pub fn run(
    args: &[String],
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    match args.first().map(String::as_str) {
        None => {
            writeln!(
                err,
                "vyvrael-data {}, on {} {}",
                env!("CARGO_PKG_VERSION"),
                vyvrael::ENGINE_NAME,
                vyvrael::ENGINE_VERSION
            )?;
            write!(err, "{USAGE}")?;
            Ok(EXIT_USAGE)
        }
        Some("help" | "--help" | "-h") => {
            write!(out, "{USAGE}")?;
            Ok(EXIT_OK)
        }
        Some("pgn-check") => run_check(&args[1..], input, out, err),
        Some(other) => {
            writeln!(err, "vyvrael-data: unknown command `{other}`")?;
            write!(err, "{USAGE}")?;
            Ok(EXIT_USAGE)
        }
    }
}

/// Writes a usage error for `command` and returns its exit status.
fn usage(err: &mut dyn Write, command: &str, problem: &str) -> io::Result<u8> {
    writeln!(err, "vyvrael-data {command}: {problem}")?;
    write!(err, "{USAGE}")?;
    Ok(EXIT_USAGE)
}

fn run_check(
    args: &[String],
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let mut with_value = vec!["--max-ply"];
    with_value.extend(FILTER_FLAGS);
    let parsed = match Parsed::read(args, &with_value, &[FILTER_SWITCH]) {
        Ok(parsed) => parsed,
        Err(problem) => return usage(err, "pgn-check", &problem),
    };
    let [path] = parsed.positional.as_slice() else {
        return usage(
            err,
            "pgn-check",
            "expected one PGN file, or - for standard input",
        );
    };
    let max_plies = match parsed.number("--max-ply", 1, u64::MAX) {
        Ok(plies) => usize::try_from(plies).unwrap_or(usize::MAX),
        Err(problem) => return usage(err, "pgn-check", &problem),
    };
    let filter = match parsed
        .asks_for_filter()
        .then(|| parsed.filter())
        .transpose()
    {
        Ok(filter) => filter,
        Err(problem) => return usage(err, "pgn-check", &problem),
    };
    let reader = match args::open(path, input) {
        Ok(reader) => reader,
        Err(problem) => {
            writeln!(err, "vyvrael-data pgn-check: cannot read {path}: {problem}")?;
            return Ok(EXIT_FAILURE);
        }
    };
    match check(reader, max_plies, filter.as_ref()) {
        Ok(report) => {
            write!(out, "{report}")?;
            Ok(EXIT_OK)
        }
        Err(problem) => {
            writeln!(
                err,
                "vyvrael-data pgn-check: reading {path} failed: {problem}"
            )?;
            Ok(EXIT_FAILURE)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `args` with `stdin` as standard input and returns the status,
    /// what was written to standard output and to standard error.
    pub(crate) fn run_with(args: &[&str], stdin: &str) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|&arg| arg.to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run(&args, &mut stdin.as_bytes(), &mut out, &mut err).unwrap();
        (
            status,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn help_and_what_is_not_a_command() {
        for help in ["help", "--help", "-h"] {
            let (status, out, err) = run_with(&[help], "");
            assert_eq!(status, EXIT_OK);
            assert_eq!(out, USAGE);
            assert!(err.is_empty());
        }
        let (status, out, err) = run_with(&[], "");
        assert_eq!(status, EXIT_USAGE);
        assert!(out.is_empty());
        assert!(err.starts_with("vyvrael-data "), "{err}");
        assert!(err.contains(vyvrael::ENGINE_VERSION), "{err}");
        assert!(err.ends_with(USAGE));
        let (status, out, err) = run_with(&["frobnicate"], "");
        assert_eq!(status, EXIT_USAGE);
        assert!(out.is_empty());
        assert!(err.starts_with("vyvrael-data: unknown command `frobnicate`\n"));
    }

    /// Two games: one the default filter keeps, one it does not.
    const GAMES: &str = "\
[Event \"Rated Blitz game\"]
[Result \"1-0\"]
[WhiteElo \"2100\"]
[BlackElo \"2050\"]
[TimeControl \"180+0\"]
[Termination \"Normal\"]

1. e4 e5 2. Nf3 1-0

[Event \"Casual\"]

1. d4 *
";

    #[test]
    fn pgn_check_from_standard_input_and_a_file() {
        let (status, out, err) = run_with(&["pgn-check", "-"], GAMES);
        assert_eq!(status, EXIT_OK, "{err}");
        assert!(out.starts_with("games: 2\nskipped: 0\n"), "{out}");
        assert!(out.ends_with("played out: 2\nplies: 4\n"), "{out}");
        let (_, filtered, _) = run_with(&["pgn-check", "--min-elo", "2000", "-"], GAMES);
        assert!(
            filtered.contains("filtered out: 1\n  unfinished: 1\n"),
            "{filtered}"
        );
        let (_, short, _) = run_with(&["pgn-check", "-", "--max-ply", "1"], GAMES);
        assert!(short.ends_with("plies: 2\n"), "{short}");
        let path = std::env::temp_dir().join(format!("vyvrael-data-{}.pgn", std::process::id()));
        std::fs::write(&path, GAMES).unwrap();
        let (status, from_file, _) = run_with(&["pgn-check", path.to_str().unwrap()], "");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(status, EXIT_OK);
        assert_eq!(from_file, out);
    }

    #[test]
    fn pgn_check_refuses_bad_command_lines() {
        for args in [
            &["pgn-check"][..],
            &["pgn-check", "a", "b"],
            &["pgn-check", "-", "--max-ply", "0"],
            &["pgn-check", "-", "--speed", "fast"],
            &["pgn-check", "-", "--depth", "3"],
        ] {
            let (status, out, err) = run_with(args, "");
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            assert!(err.starts_with("vyvrael-data pgn-check: "), "{err}");
        }
        let (status, _, err) = run_with(&["pgn-check", "no/such/file.pgn"], "");
        assert_eq!(status, EXIT_FAILURE);
        assert!(err.starts_with("vyvrael-data pgn-check: cannot read no/such/file.pgn: "));
    }
}
