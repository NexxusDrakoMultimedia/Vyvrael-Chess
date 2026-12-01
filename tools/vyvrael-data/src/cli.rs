// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The `vyvrael-data` command line.

use std::io::{self, BufRead, Write};

/// What `vyvrael-data help` prints.
pub const USAGE: &str = "\
Usage:
  vyvrael-data help                        show this text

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
    let _ = input;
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
        Some(other) => {
            writeln!(err, "vyvrael-data: unknown command `{other}`")?;
            write!(err, "{USAGE}")?;
            Ok(EXIT_USAGE)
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
}
