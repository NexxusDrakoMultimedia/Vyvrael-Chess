// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The `vyvrael-data` command line.

use std::io::{self, BufRead, Write};

use vyvrael::board::Position;
use vyvrael::movegen::to_san;

use crate::args::{self, FILTER_FLAGS, FILTER_SWITCH, Parsed};
use crate::book::{BookError, BookOptions, build};
use crate::check::check;
use crate::datafile::{CHECKPOINT_GAMES, FNV_BASIS, How, Run, fnv1a, generate};
use crate::datagen::{NODES, Settings};
use crate::manifest::{Counting, Manifest, path_for};
use crate::openings::extract;
use crate::polyglot::{decode_move, entries_for, read_book, write_book};
use crate::puzzles::{self, PuzzleFilter};
use crate::records::{self, RECORD_BYTES};

/// What `vyvrael-data help` prints.
pub const USAGE: &str = "\
Usage:
  vyvrael-data pgn-check <pgn|-> [--max-ply N] [filter]
                                           count the games of a PGN file that
                                           can be read and played out
  vyvrael-data book <pgn|-> --out BOOK.bin [--max-ply N] [--min-games N]
                   [--max-games N] [--max-entries N] [filter]
                                           build a Polyglot opening book
  vyvrael-data openings <pgn|-> --ply N --out FILE.epd [--min-count N]
                   [--limit N] [--max-positions N] [filter]
                                           the positions games reach after N
                                           plies, most common first
  vyvrael-data puzzles <csv|-> --out FILE.epd [--min-rating N]
                   [--max-rating N] [--themes LIST] [--limit N] [--repair]
                                           a tactical EPD suite from the
                                           Lichess puzzle database
  vyvrael-data book-probe <book.bin> [FEN]  the moves a Polyglot book gives
                                           for FEN (the start position if
                                           omitted; it may be unquoted)
  vyvrael-data datagen --out FILE --positions N [--threads N] [--seed N]
                   [--nodes N] [--hash MB] [--resume]
                                           self-play positions for training
  vyvrael-data records <txt|-> --out FILE.bin [--seed N] [--no-shuffle]
                                           datagen's lines as the trainer's
                                           records, in a seeded random order
  vyvrael-data tune --out FILE [--pairs N] [--threads N] [--seed N]
                   [--nodes N] [--hash MB] [--resume] [--dry-run]
                                           tune the search's numbers by
                                           self-play (needs a build with
                                           --features tune)
  vyvrael-data help                        show this text

filter (book and openings always filter the games, with these defaults;
pgn-check only when one of these flags is given):
  --min-elo N        both players rated at least N (default 2000)
  --speed LIST       speeds kept, separated by commas, from ultrabullet,
                     bullet, blitz, rapid, classical and correspondence
                     (default blitz,rapid,classical)
  --include-bots     keep games with a player titled BOT

book counts every move of the first --max-ply plies (20) of each game the
filter keeps, for the side that played it, keeps those played in at least
--min-games games (5), weighs each 2 x wins + draws (leaving out a move that
only lost), and writes them sorted:
the same games give the same book. It stops after --max-games games used,
and fails rather than prune if it would hold more than --max-entries moves
(30000000). A manifest of how the book was made is written beside it, as
BOOK.bin.manifest.txt, and printed.

openings writes, as EPD, the different positions the games the filter keeps
reach after N plies, each with a c0 comment of how many games reached it,
the most common first: those reached by at least --min-count games (1), at
most --limit of them. It fails rather than run out of memory if the games
reach more than --max-positions different positions (30000000).
An en passant square is kept only where the capture is legal, so that a
position reached by two move orders is one line. A manifest is written
beside the file and printed.

puzzles reads Lichess's puzzle CSV and writes one EPD record per puzzle: the
position after the opponent's first move, the solver's reply as bm (every
mating move when the reply mates), the puzzle's id, and its rating and
themes in c0. --min-rating and --max-rating keep a range, --themes (names
separated by commas) puzzles with any of them, --limit the first N kept;
--repair reads FENs in the repair mode. A manifest is written beside the
file and printed. The suite runs with: vyvrael suite FILE.epd --depth N

pgn-check reads every game, plays each out (to N plies with --max-ply) and
prints how many there were, how many were skipped, filtered out or could
not be played out, each by reason, and how many were played out.

datagen plays the engine against itself, with the hand-crafted evaluation
whatever network the engine comes with, and writes one line for each
position it keeps, `FEN | score | result`, the score in centipawns and the
result (1.0, 0.5, 0.0) from White's point of view. A game starts with 8
random legal plies drawn from --seed (0x31031996; decimal, or hexadecimal
with 0x) and the game's number, then every move is searched with --nodes
nodes (5000) and a table of --hash MiB (16) emptied for each game. Whole
games are written in the order of their numbers until the file holds
--positions positions, so the file is the same at any --threads (1). The
manifest beside the file is rewritten as the run goes; a run that was
interrupted, or one that is to be made longer, is carried on with --resume.
A file that is there is never overwritten. Progress goes to standard
error, the final manifest to standard output.

records reads datagen's lines and writes each as a 32-byte record for the
trainer, from the point of view of the side to move, in a random order
drawn from --seed (0x31031996), or with --no-shuffle in the order read. One
line that is not `FEN | score | result` stops it, with the line's number;
no line is skipped. All the records are held in memory, 32 bytes each. A
file that is there is never overwritten. A manifest is written beside the
file and printed.

tune plays --pairs pairs of games (30000) between two copies of the engine,
with the network it comes with, whose search numbers are moved a little in
opposite directions, and moves the numbers towards the side that scores more
(SPSA). Both games of a pair start from the same 8 random plies, drawn from
--seed (0x31031996). Every move is searched with --nodes nodes (50000), and
each side has a table of --hash MiB (16). --threads games are played at once
(1, at most 64); the result is the same at any number. FILE lists the result
of every pair, and the manifest beside it, rewritten every 100 pairs, has the
numbers. A run can be stopped at any moment and carried on with --resume and
the same settings. --dry-run says what would be done and plays nothing.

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
        Some("book") => run_book(&args[1..], input, out, err),
        Some("book-probe") => run_probe(&args[1..], out, err),
        Some("openings") => run_openings(&args[1..], input, out, err),
        Some("puzzles") => run_puzzles(&args[1..], input, out, err),
        Some("datagen") => run_datagen(&args[1..], out, err),
        Some("records") => run_records(&args[1..], input, out, err),
        Some("tune") => run_tune(&args[1..], out, err),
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

fn run_book(
    args: &[String],
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let mut with_value = vec![
        "--out",
        "--max-ply",
        "--min-games",
        "--max-games",
        "--max-entries",
    ];
    with_value.extend(FILTER_FLAGS);
    let parsed = match Parsed::read(args, &with_value, &[FILTER_SWITCH]) {
        Ok(parsed) => parsed,
        Err(problem) => return usage(err, "book", &problem),
    };
    let ([path], Some(book_path)) = (parsed.positional.as_slice(), parsed.value("--out")) else {
        return usage(
            err,
            "book",
            "expected one PGN file (or -) and --out BOOK.bin",
        );
    };
    let defaults = BookOptions::default();
    let options = (|| -> Result<BookOptions, String> {
        let number = |name, min, default| parsed.number(name, min, default);
        let size = |value: u64| usize::try_from(value).unwrap_or(usize::MAX);
        Ok(BookOptions {
            filter: parsed.filter()?,
            max_plies: size(number("--max-ply", 1, defaults.max_plies as u64)?),
            min_games: u32::try_from(number("--min-games", 1, u64::from(defaults.min_games))?)
                .map_err(|_| "--min-games is too large".to_owned())?,
            max_games: parsed
                .value("--max-games")
                .map(|_| number("--max-games", 1, 0))
                .transpose()?,
            max_entries: size(number("--max-entries", 1, defaults.max_entries as u64)?),
        })
    })();
    let options = match options {
        Ok(options) => options,
        Err(problem) => return usage(err, "book", &problem),
    };
    let mut reader = match args::open(path, input) {
        Ok(reader) => Counting::new(reader),
        Err(problem) => {
            writeln!(err, "vyvrael-data book: cannot read {path}: {problem}")?;
            return Ok(EXIT_FAILURE);
        }
    };
    let (entries, report) = match build(&mut reader, &options) {
        Ok(built) => built,
        Err(BookError::Io(problem)) => {
            writeln!(err, "vyvrael-data book: reading {path} failed: {problem}")?;
            return Ok(EXIT_FAILURE);
        }
        Err(BookError::TooManyEntries) => {
            writeln!(
                err,
                "vyvrael-data book: more than {} moves to hold; use fewer games \
                 (--max-games), fewer plies (--max-ply), or a higher --max-entries \
                 if the machine has the memory",
                options.max_entries
            )?;
            return Ok(EXIT_FAILURE);
        }
    };
    let mut bytes = Vec::with_capacity(entries.len() * crate::polyglot::ENTRY_BYTES);
    write_book(&mut bytes, &entries)?;
    let book_file = std::path::Path::new(book_path);
    if let Err(problem) = std::fs::write(book_file, &bytes) {
        writeln!(
            err,
            "vyvrael-data book: cannot write {book_path}: {problem}"
        )?;
        return Ok(EXIT_FAILURE);
    }
    let mut manifest = Manifest::new("book", args);
    let filter = &options.filter;
    manifest.set("input", path);
    manifest.set("input bytes", reader.count());
    manifest.set("min elo", filter.min_elo);
    let speeds: Vec<&str> = filter.speeds.iter().map(|speed| speed.name()).collect();
    manifest.set("speeds", speeds.join(","));
    manifest.set("include bots", filter.include_bots);
    manifest.set("max ply", options.max_plies);
    manifest.set("min games", options.min_games);
    manifest.set(
        "max games",
        options
            .max_games
            .map_or("none".to_owned(), |max| max.to_string()),
    );
    manifest.set("max entries", options.max_entries);
    manifest.set(
        "weight",
        "2 x wins + draws, scaled within a position to 16 bits",
    );
    manifest.set("games", report.games);
    set_counts(
        &mut manifest,
        &[
            ("skipped", &report.skipped),
            ("filtered out", &report.filtered),
            ("not played out", &report.unplayable),
        ],
    );
    manifest.set("games used", report.used);
    manifest.set("moves counted", report.moves);
    manifest.set("positions", report.positions);
    manifest.set("entries", report.entries);
    manifest.set("output", book_path);
    manifest.set("output bytes", bytes.len());
    if let Err(problem) = manifest.write_beside(book_file) {
        writeln!(
            err,
            "vyvrael-data book: cannot write {}: {problem}",
            path_for(book_file).display()
        )?;
        return Ok(EXIT_FAILURE);
    }
    manifest.write(out)?;
    Ok(EXIT_OK)
}

/// Adds the counts of a report to a manifest: each total, then each reason.
fn set_counts(
    manifest: &mut Manifest,
    counts: &[(&str, &std::collections::BTreeMap<String, u64>)],
) {
    for &(name, by_reason) in counts {
        manifest.set(name, by_reason.values().sum::<u64>());
        for (reason, count) in by_reason {
            manifest.set(&format!("{name}, {reason}"), count);
        }
    }
}

fn run_openings(
    args: &[String],
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let mut with_value = vec![
        "--out",
        "--ply",
        "--min-count",
        "--limit",
        "--max-positions",
    ];
    with_value.extend(FILTER_FLAGS);
    let parsed = match Parsed::read(args, &with_value, &[FILTER_SWITCH]) {
        Ok(parsed) => parsed,
        Err(problem) => return usage(err, "openings", &problem),
    };
    let ([path], Some(out_path), Some(_)) = (
        parsed.positional.as_slice(),
        parsed.value("--out"),
        parsed.value("--ply"),
    ) else {
        return usage(
            err,
            "openings",
            "expected one PGN file (or -), --ply N and --out FILE.epd",
        );
    };
    let max_positions = match parsed.number("--max-positions", 1, 30_000_000) {
        Ok(max) => max,
        Err(problem) => return usage(err, "openings", &problem),
    };
    let numbers = (|| -> Result<(u64, u64, Option<u64>, crate::filter::Filter), String> {
        Ok((
            parsed.number("--ply", 0, 0)?,
            parsed.number("--min-count", 1, 1)?,
            parsed
                .value("--limit")
                .map(|_| parsed.number("--limit", 1, 0))
                .transpose()?,
            parsed.filter()?,
        ))
    })();
    let (ply, min_count, limit, filter) = match numbers {
        Ok(numbers) => numbers,
        Err(problem) => return usage(err, "openings", &problem),
    };
    let size = |value: u64| usize::try_from(value).unwrap_or(usize::MAX);
    let mut reader = match args::open(path, input) {
        Ok(reader) => Counting::new(reader),
        Err(problem) => {
            writeln!(err, "vyvrael-data openings: cannot read {path}: {problem}")?;
            return Ok(EXIT_FAILURE);
        }
    };
    let found = extract(
        &mut reader,
        size(ply),
        &filter,
        min_count,
        limit.map(size),
        size(max_positions),
    );
    let (found, report) = match found {
        Ok(found) => found,
        Err(problem) if problem.kind() == io::ErrorKind::OutOfMemory => {
            writeln!(
                err,
                "vyvrael-data openings: {problem}; use fewer games, or a higher \
                 --max-positions if the machine has the memory"
            )?;
            return Ok(EXIT_FAILURE);
        }
        Err(problem) => {
            writeln!(
                err,
                "vyvrael-data openings: reading {path} failed: {problem}"
            )?;
            return Ok(EXIT_FAILURE);
        }
    };
    let text: String = found
        .iter()
        .map(|(record, _)| record.to_epd() + "\n")
        .collect();
    let out_file = std::path::Path::new(out_path);
    if let Err(problem) = std::fs::write(out_file, &text) {
        writeln!(
            err,
            "vyvrael-data openings: cannot write {out_path}: {problem}"
        )?;
        return Ok(EXIT_FAILURE);
    }
    let mut manifest = Manifest::new("openings", args);
    manifest.set("input", path);
    manifest.set("input bytes", reader.count());
    manifest.set("min elo", filter.min_elo);
    let speeds: Vec<&str> = filter.speeds.iter().map(|speed| speed.name()).collect();
    manifest.set("speeds", speeds.join(","));
    manifest.set("include bots", filter.include_bots);
    manifest.set("ply", ply);
    manifest.set("min count", min_count);
    manifest.set(
        "limit",
        limit.map_or("none".to_owned(), |limit| limit.to_string()),
    );
    manifest.set("max positions", max_positions);
    manifest.set("games", report.games);
    set_counts(
        &mut manifest,
        &[
            ("skipped", &report.skipped),
            ("filtered out", &report.filtered),
            ("not played out", &report.unplayable),
        ],
    );
    manifest.set("games used", report.used);
    manifest.set("positions reached", report.positions);
    manifest.set("positions written", found.len());
    manifest.set("output", out_path);
    manifest.set("output bytes", text.len());
    if let Err(problem) = manifest.write_beside(out_file) {
        writeln!(
            err,
            "vyvrael-data openings: cannot write {}: {problem}",
            path_for(out_file).display()
        )?;
        return Ok(EXIT_FAILURE);
    }
    manifest.write(out)?;
    Ok(EXIT_OK)
}

fn run_puzzles(
    args: &[String],
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let with_value = [
        "--out",
        "--min-rating",
        "--max-rating",
        "--themes",
        "--limit",
    ];
    let parsed = match Parsed::read(args, &with_value, &["--repair"]) {
        Ok(parsed) => parsed,
        Err(problem) => return usage(err, "puzzles", &problem),
    };
    let ([path], Some(out_path)) = (parsed.positional.as_slice(), parsed.value("--out")) else {
        return usage(
            err,
            "puzzles",
            "expected one CSV file (or -) and --out FILE.epd",
        );
    };
    let optional = |name: &str| -> Result<Option<u64>, String> {
        parsed
            .value(name)
            .map(|_| parsed.number(name, 0, 0))
            .transpose()
    };
    let read = (|| -> Result<(PuzzleFilter, Option<u64>), String> {
        let rating = |name: &str| -> Result<Option<u32>, String> {
            optional(name)?
                .map(|value| u32::try_from(value).map_err(|_| format!("{name} is too large")))
                .transpose()
        };
        let filter = PuzzleFilter {
            min_rating: rating("--min-rating")?,
            max_rating: rating("--max-rating")?,
            themes: parsed
                .value("--themes")
                .map(|list| list.split(',').map(str::to_owned).collect())
                .unwrap_or_default(),
            repair: parsed.switch("--repair"),
        };
        let limit = parsed
            .value("--limit")
            .map(|_| parsed.number("--limit", 1, 0))
            .transpose()?;
        Ok((filter, limit))
    })();
    let (filter, limit) = match read {
        Ok(read) => read,
        Err(problem) => return usage(err, "puzzles", &problem),
    };
    let mut reader = match args::open(path, input) {
        Ok(reader) => Counting::new(reader),
        Err(problem) => {
            writeln!(err, "vyvrael-data puzzles: cannot read {path}: {problem}")?;
            return Ok(EXIT_FAILURE);
        }
    };
    let (records, report) = match puzzles::build(&mut reader, &filter, limit) {
        Ok(built) => built,
        Err(problem) => {
            writeln!(
                err,
                "vyvrael-data puzzles: reading {path} failed: {problem}"
            )?;
            return Ok(EXIT_FAILURE);
        }
    };
    let text: String = records
        .iter()
        .map(|record| record.to_epd() + "\n")
        .collect();
    let out_file = std::path::Path::new(out_path);
    if let Err(problem) = std::fs::write(out_file, &text) {
        writeln!(
            err,
            "vyvrael-data puzzles: cannot write {out_path}: {problem}"
        )?;
        return Ok(EXIT_FAILURE);
    }
    let mut manifest = Manifest::new("puzzles", args);
    let shown = |value: Option<u32>| value.map_or("none".to_owned(), |value| value.to_string());
    manifest.set("input", path);
    manifest.set("input bytes", reader.count());
    manifest.set("min rating", shown(filter.min_rating));
    manifest.set("max rating", shown(filter.max_rating));
    manifest.set(
        "themes",
        if filter.themes.is_empty() {
            "any".to_owned()
        } else {
            filter.themes.join(",")
        },
    );
    manifest.set("repair", filter.repair);
    manifest.set(
        "limit",
        limit.map_or("none".to_owned(), |limit| limit.to_string()),
    );
    manifest.set("puzzles", report.rows);
    set_counts(
        &mut manifest,
        &[
            ("skipped", &report.skipped),
            ("filtered out", &report.filtered),
        ],
    );
    manifest.set("repaired", report.repaired);
    manifest.set("records written", report.written);
    manifest.set("output", out_path);
    manifest.set("output bytes", text.len());
    if let Err(problem) = manifest.write_beside(out_file) {
        writeln!(
            err,
            "vyvrael-data puzzles: cannot write {}: {problem}",
            path_for(out_file).display()
        )?;
        return Ok(EXIT_FAILURE);
    }
    manifest.write(out)?;
    Ok(EXIT_OK)
}

/// Reads a seed: a whole number up to 32 bits, in decimal or, after `0x`,
/// in hexadecimal.
fn parse_seed(text: &str) -> Result<u32, String> {
    let read = match text.strip_prefix("0x") {
        Some(digits) => u32::from_str_radix(digits, 16),
        None => text.parse(),
    };
    read.map_err(|_| {
        format!("--seed must be a whole number up to 4294967295 (0xffffffff), not {text}")
    })
}

/// The run a `datagen` command asks for, how to make it and where.
fn datagen_arguments(args: &[String]) -> Result<(Run, How, String), String> {
    let with_value = [
        "--out",
        "--positions",
        "--threads",
        "--seed",
        "--nodes",
        "--hash",
    ];
    let parsed = Parsed::read(args, &with_value, &["--resume"])?;
    let (true, Some(path), Some(_)) = (
        parsed.positional.is_empty(),
        parsed.value("--out"),
        parsed.value("--positions"),
    ) else {
        return Err("expected --out FILE and --positions N, and no other word".to_owned());
    };
    let defaults = Settings::default();
    let small = |name: &str, default: u32, max: u64| -> Result<u32, String> {
        let number = parsed.number(name, 1, u64::from(default))?;
        u32::try_from(number)
            .ok()
            .filter(|_| number <= max)
            .ok_or_else(|| format!("{name} must be at most {max}, not {number}"))
    };
    let settings = Settings {
        seed: parsed
            .value("--seed")
            .map_or(Ok(defaults.seed), parse_seed)?,
        nodes: parsed.number("--nodes", 1, NODES)?,
        hash_mb: small(
            "--hash",
            defaults.hash_mb,
            u64::from(vyvrael::uci::HASH_MAX),
        )?,
    };
    let run = Run {
        settings,
        positions: parsed.number("--positions", 1, 0)?,
    };
    let how = How {
        threads: small("--threads", 1, 256)? as usize,
        resume: parsed.switch("--resume"),
        checkpoint_games: CHECKPOINT_GAMES,
    };
    Ok((run, how, path.to_owned()))
}

fn run_datagen(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    let (run, how, path) = match datagen_arguments(args) {
        Ok(read) => read,
        Err(problem) => return usage(err, "datagen", &problem),
    };
    // The hand-crafted evaluation, by name: the data must come out the
    // same whatever network the engine plays with by default.
    let evaluator = vyvrael::eval::HandCrafted;
    // The first call is the tally the run starts from: the clock and the
    // count of this run's own positions start there.
    let mut start = None;
    let mut written = Ok(());
    let made = generate(
        &evaluator,
        &run,
        &how,
        std::path::Path::new(&path),
        &mut |tally| {
            let Some((from, clock)) = start else {
                start = Some((tally.positions, std::time::Instant::now()));
                return;
            };
            // The speed is that of this run, not of what it resumed.
            let seconds = clock.elapsed().as_secs_f64();
            let rate = if seconds > 0.0 {
                ((tally.positions - from) as f64 / seconds) as u64
            } else {
                0
            };
            let line = writeln!(
                err,
                "datagen: {} games, {} of {} positions, {rate} positions a second",
                tally.games, tally.positions, run.positions
            );
            if written.is_ok() {
                written = line;
            }
        },
    );
    written?;
    match made {
        Ok(manifest) => {
            manifest.write(out)?;
            Ok(EXIT_OK)
        }
        Err(problem) => {
            writeln!(err, "vyvrael-data datagen: {problem}")?;
            Ok(EXIT_FAILURE)
        }
    }
}

/// Without the feature `tune` the engine's numbers are constants.
#[cfg(not(feature = "tune"))]
fn run_tune(_args: &[String], _out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    writeln!(
        err,
        "vyvrael-data tune: this build cannot tune; build it with: \
         cargo build --release -p vyvrael-data --features tune --target-dir target/tune"
    )?;
    Ok(EXIT_FAILURE)
}

/// What a `tune` command asks for: the run, its threads, its file, whether
/// to carry it on and whether only to say what would be done.
#[cfg(feature = "tune")]
fn tune_arguments(
    args: &[String],
) -> Result<(crate::tune::Settings, usize, String, bool, bool), String> {
    use crate::tune::{LAG, Settings};

    let with_value = [
        "--out",
        "--pairs",
        "--threads",
        "--seed",
        "--nodes",
        "--hash",
    ];
    let parsed = Parsed::read(args, &with_value, &["--resume", "--dry-run"])?;
    let (true, Some(path)) = (parsed.positional.is_empty(), parsed.value("--out")) else {
        return Err("expected --out FILE, and no other word".to_owned());
    };
    let defaults = Settings::default();
    let small = |name: &str, default: u32, max: u64| -> Result<u32, String> {
        let number = parsed.number(name, 1, u64::from(default))?;
        u32::try_from(number)
            .ok()
            .filter(|_| number <= max)
            .ok_or_else(|| format!("{name} must be at most {max}, not {number}"))
    };
    let settings = Settings {
        seed: parsed
            .value("--seed")
            .map_or(Ok(defaults.seed), parse_seed)?,
        pairs: parsed.number("--pairs", 1, defaults.pairs)?,
        nodes: parsed.number("--nodes", 1, defaults.nodes)?,
        hash_mb: small(
            "--hash",
            defaults.hash_mb,
            u64::from(vyvrael::uci::HASH_MAX),
        )?,
    };
    Ok((
        settings,
        small("--threads", 1, LAG)? as usize,
        path.to_owned(),
        parsed.switch("--resume"),
        parsed.switch("--dry-run"),
    ))
}

#[cfg(feature = "tune")]
fn run_tune(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    use crate::tune::{Tuner, manifest, run};
    use vyvrael::search::Tunables;

    let (settings, threads, path, resume, dry_run) = match tune_arguments(args) {
        Ok(read) => read,
        Err(problem) => return usage(err, "tune", &problem),
    };
    let file = std::path::Path::new(&path);
    if dry_run {
        manifest(&Tuner::new(settings)).write(out)?;
        let there = file.exists() || path_for(file).exists();
        let how = match (resume, there) {
            (true, true) => "carried on from what is there",
            (true, false) => "refused: there is nothing to carry on",
            (false, true) => "refused: the file or its manifest is there already",
            (false, false) => "started",
        };
        writeln!(
            err,
            "tune: dry run, nothing was played or written; {path} would be {how}, with \
             {} pairs of games and {threads} at once",
            settings.pairs
        )?;
        return Ok(EXIT_OK);
    }
    let evaluator = vyvrael::eval::default_evaluator();
    let mut start = None;
    let mut written = Ok(());
    let mut progress = |tuner: &Tuner| {
        let done = tuner.applied();
        let Some((from, clock)) = start else {
            start = Some((done, std::time::Instant::now()));
            return;
        };
        // The speed is that of this run, not of what it carried on.
        let clock: std::time::Instant = clock;
        let a_pair = clock.elapsed().as_secs_f64() / (done - from).max(1) as f64;
        let minutes = ((settings.pairs - done) as f64 * a_pair / 60.0).ceil() as u64;
        let games = (120.0 / a_pair.max(1e-9)) as u64;
        let numbers: Vec<String> = Tunables::PARAMETERS
            .iter()
            .zip(tuner.values())
            .map(|(parameter, value)| format!("{} {value:.1}", parameter.name))
            .collect();
        let line = writeln!(
            err,
            "tune: {done} of {} pairs, {games} games a minute, about {} h {:02} min left\n  {}",
            settings.pairs,
            minutes / 60,
            minutes % 60,
            numbers.join(", ")
        );
        if written.is_ok() {
            written = line;
        }
    };
    let made = run(
        evaluator.as_ref(),
        settings,
        threads,
        file,
        resume,
        &mut progress,
    );
    written?;
    match made {
        Ok(manifest) => {
            manifest.write(out)?;
            Ok(EXIT_OK)
        }
        Err(problem) => {
            writeln!(err, "vyvrael-data tune: {problem}")?;
            Ok(EXIT_FAILURE)
        }
    }
}

fn run_records(
    args: &[String],
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let parsed = match Parsed::read(args, &["--out", "--seed"], &["--no-shuffle"]) {
        Ok(parsed) => parsed,
        Err(problem) => return usage(err, "records", &problem),
    };
    let ([path], Some(out_path)) = (parsed.positional.as_slice(), parsed.value("--out")) else {
        return usage(
            err,
            "records",
            "expected one file of datagen's lines (or -) and --out FILE.bin",
        );
    };
    let shuffled = !parsed.switch("--no-shuffle");
    let seed = match parsed.value("--seed").map(parse_seed).transpose() {
        Ok(Some(_)) if !shuffled => {
            return usage(err, "records", "--seed has no use with --no-shuffle");
        }
        Ok(seed) => seed.unwrap_or(vyvrael::rng::DEFAULT_SEED),
        Err(problem) => return usage(err, "records", &problem),
    };
    let out_file = std::path::Path::new(out_path);
    let beside = path_for(out_file);
    // Refused before anything is read: neither file is ever overwritten.
    if let Some(there) = [out_file, beside.as_path()]
        .into_iter()
        .find(|file| file.exists())
    {
        writeln!(
            err,
            "vyvrael-data records: {} is there already; it is not overwritten",
            there.display()
        )?;
        return Ok(EXIT_FAILURE);
    }
    let mut reader = match args::open(path, input) {
        Ok(reader) => Counting::new(reader),
        Err(problem) => {
            writeln!(err, "vyvrael-data records: cannot read {path}: {problem}")?;
            return Ok(EXIT_FAILURE);
        }
    };
    let mut packed = match records::convert(&mut reader) {
        Ok(packed) => packed,
        Err(problem) => {
            writeln!(err, "vyvrael-data records: {path}: {problem}")?;
            return Ok(EXIT_FAILURE);
        }
    };
    if packed.is_empty() {
        writeln!(err, "vyvrael-data records: {path} has no line")?;
        return Ok(EXIT_FAILURE);
    }
    if shuffled {
        records::shuffle(&mut packed, seed);
    }
    let mut manifest = Manifest::new("records", args);
    manifest.set("input", path);
    manifest.set("input bytes", reader.count());
    manifest.set("shuffled", if shuffled { "yes" } else { "no" });
    manifest.set(
        "seed",
        if shuffled {
            format!("{seed:#010x}")
        } else {
            "none".to_owned()
        },
    );
    manifest.set("records written", packed.len());
    manifest.set("output", out_path);
    manifest.set("output bytes", packed.len() * RECORD_BYTES);
    let fingerprint = packed
        .iter()
        .fold(FNV_BASIS, |hash, record| fnv1a(hash, record));
    manifest.set("fnv1a64", format!("{fingerprint:016x}"));
    if let Err((file, problem)) = write_records(out_file, &beside, &packed, &manifest) {
        writeln!(
            err,
            "vyvrael-data records: cannot write {}: {problem}",
            file.display()
        )?;
        return Ok(EXIT_FAILURE);
    }
    manifest.write(out)?;
    Ok(EXIT_OK)
}

/// Writes `packed` to the new file `out_file` and `manifest` to the new
/// file `beside`. Neither is written over a file that is there, and when
/// either cannot be written no file this call made is left behind.
///
/// # Errors
///
/// The file that could not be written, and why.
fn write_records(
    out_file: &std::path::Path,
    beside: &std::path::Path,
    packed: &[records::Record],
    manifest: &Manifest,
) -> Result<(), (std::path::PathBuf, io::Error)> {
    let new = |path: &std::path::Path| {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
    };
    // A file that was there (it appeared since the command's own check) is
    // not this call's to remove; one this call made is.
    let failed = |path: &std::path::Path, made: &[&std::path::Path], problem: io::Error| {
        for file in made {
            let _ = std::fs::remove_file(file);
        }
        (path.to_owned(), problem)
    };
    let file = new(out_file).map_err(|problem| failed(out_file, &[], problem))?;
    (|| {
        let mut file = io::BufWriter::with_capacity(1 << 20, file);
        for record in packed {
            file.write_all(record)?;
        }
        file.into_inner()?.sync_all()
    })()
    .map_err(|problem| failed(out_file, &[out_file], problem))?;
    let mut file = new(beside).map_err(|problem| failed(beside, &[out_file], problem))?;
    manifest
        .write(&mut file)
        .and_then(|()| file.sync_all())
        .map_err(|problem| failed(beside, &[out_file, beside], problem))
}

fn run_probe(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    let Some((path, fen)) = args.split_first() else {
        return usage(
            err,
            "book-probe",
            "expected a book file and, if wanted, a FEN",
        );
    };
    let pos = if fen.is_empty() {
        Position::startpos()
    } else {
        match Position::from_fen(&fen.join(" ")) {
            Ok(pos) => pos,
            Err(problem) => return usage(err, "book-probe", &format!("invalid FEN: {problem}")),
        }
    };
    let book = match std::fs::File::open(path).and_then(read_book) {
        Ok(book) => book,
        Err(problem) => {
            writeln!(
                err,
                "vyvrael-data book-probe: cannot read {path}: {problem}"
            )?;
            return Ok(EXIT_FAILURE);
        }
    };
    let entries = entries_for(&book, &pos);
    if entries.is_empty() {
        writeln!(out, "not in the book")?;
        return Ok(EXIT_OK);
    }
    let total: u64 = entries.iter().map(|entry| u64::from(entry.weight)).sum();
    for entry in entries {
        let share = if total == 0 {
            0.0
        } else {
            100.0 * f64::from(entry.weight) / total as f64
        };
        match decode_move(&pos, entry.mv) {
            Some(mv) => writeln!(
                out,
                "{} {mv} weight {} ({share:.1}%)",
                to_san(&pos, mv),
                entry.weight
            )?,
            None => writeln!(
                out,
                "not a legal move here: {:#06x} weight {}",
                entry.mv, entry.weight
            )?,
        }
    }
    Ok(EXIT_OK)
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
        assert!(
            err.starts_with(&format!(
                "vyvrael-data {}, on {} {}\n",
                env!("CARGO_PKG_VERSION"),
                vyvrael::ENGINE_NAME,
                vyvrael::ENGINE_VERSION
            )),
            "{err}"
        );
        assert!(err.ends_with(USAGE));
        let (status, out, err) = run_with(&["frobnicate"], "");
        assert_eq!(status, EXIT_USAGE);
        assert!(out.is_empty());
        assert!(err.starts_with("vyvrael-data: unknown command `frobnicate`\n"));
        assert!(err.ends_with(USAGE));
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

    /// A small book written for the test, in a temporary file.
    struct BookFile(std::path::PathBuf);

    impl Drop for BookFile {
        /// Removes the file and the manifest written beside it, whether the
        /// test passed or not.
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            let _ = std::fs::remove_file(path_for(&self.0));
        }
    }

    #[test]
    fn book_probe_lists_the_moves_of_a_position() {
        use crate::polyglot::{Entry, encode_move, key, write_book};
        use vyvrael::movegen::find_legal_move;
        let start = Position::startpos();
        let entry = |uci: &str, weight| Entry {
            key: key(&start),
            mv: encode_move(find_legal_move(&start, uci).unwrap()),
            weight,
            learn: 0,
        };
        let book = [
            entry("e2e4", 3),
            entry("d2d4", 1),
            Entry {
                mv: 0xffff,
                ..entry("c2c4", 0)
            },
        ];
        let file = BookFile(
            std::env::temp_dir().join(format!("vyvrael-data-{}-probe.bin", std::process::id())),
        );
        let mut bytes = Vec::new();
        write_book(&mut bytes, &book).unwrap();
        std::fs::write(&file.0, bytes).unwrap();
        let path = file.0.to_str().unwrap();
        let (status, out, err) = run_with(&["book-probe", path], "");
        assert_eq!(status, EXIT_OK, "{err}");
        assert_eq!(
            out,
            "e4 e2e4 weight 3 (75.0%)\nd4 d2d4 weight 1 (25.0%)\n\
             not a legal move here: 0xffff weight 0\n"
        );
        let (_, elsewhere, _) = run_with(
            &["book-probe", path, "8/8/8/8/8/8/8/K6k", "w", "-", "-"],
            "",
        );
        assert_eq!(elsewhere, "not in the book\n");
        let (status, _, err) = run_with(&["book-probe", path, "nonsense"], "");
        assert_eq!(status, EXIT_USAGE);
        assert!(
            err.starts_with("vyvrael-data book-probe: invalid FEN"),
            "{err}"
        );
        let (status, _, _) = run_with(&["book-probe"], "");
        assert_eq!(status, EXIT_USAGE);
        let (status, _, err) = run_with(&["book-probe", "no/such/book.bin"], "");
        assert_eq!(status, EXIT_FAILURE);
        assert!(err.starts_with("vyvrael-data book-probe: cannot read no/such/book.bin: "));
        // A file that is not a whole number of entries is refused.
        std::fs::write(&file.0, [0u8; 20]).unwrap();
        let (status, _, err) = run_with(&["book-probe", path], "");
        assert_eq!(status, EXIT_FAILURE);
        assert!(err.contains("not a whole number"), "{err}");
    }

    #[test]
    fn book_builds_a_book_and_its_manifest() {
        let game = |moves: &str, result: &str| {
            format!(
                "[Event \"Rated Rapid game\"]\n[Result \"{result}\"]\n[WhiteElo \"2300\"]\n\
                 [BlackElo \"2250\"]\n[TimeControl \"600+0\"]\n[Termination \"Normal\"]\n\n\
                 {moves} {result}\n\n"
            )
        };
        let games = [
            game("1. e4 e5", "1-0"),
            game("1. e4 c5", "1/2-1/2"),
            game("1. d4 d5", "0-1"),
        ]
        .concat();
        let file = BookFile(
            std::env::temp_dir().join(format!("vyvrael-data-{}-built.bin", std::process::id())),
        );
        let path = file.0.to_str().unwrap();
        let args = ["book", "-", "--out", path, "--min-games", "1"];
        let (status, out, err) = run_with(&args, &games);
        assert_eq!(status, EXIT_OK, "{err}");
        let manifest = std::fs::read_to_string(path_for(&file.0)).unwrap();
        let _ = std::fs::remove_file(path_for(&file.0));
        assert_eq!(out, manifest);
        for line in [
            "command: book",
            "input: -",
            &format!("input bytes: {}", games.len()),
            "min elo: 2000",
            "speeds: blitz,rapid,classical",
            "max ply: 20",
            "min games: 1",
            "games: 3",
            "games used: 3",
            "entries: 3",
            "output bytes: 48",
        ] {
            assert!(
                manifest.lines().any(|known| known == line),
                "{line}\n{manifest}"
            );
        }
        // e4 won and drew for White (3), c5 drew for Black (1), d5 won for
        // Black (2); e5 and d4 only lost (0, left out). From the start
        // position the book gives e4 alone.
        let (_, probe, _) = run_with(&["book-probe", path], "");
        assert_eq!(probe, "e4 e2e4 weight 3 (100.0%)\n");
        // The same games and arguments give the same bytes and manifest.
        let first = std::fs::read(&file.0).unwrap();
        let (_, again, _) = run_with(&args, &games);
        let _ = std::fs::remove_file(path_for(&file.0));
        assert_eq!(std::fs::read(&file.0).unwrap(), first);
        assert_eq!(again, out);
        // Too many moves to hold is a failure, not a smaller book.
        let (status, _, err) =
            run_with(&["book", "-", "--out", path, "--max-entries", "2"], &games);
        assert_eq!(status, EXIT_FAILURE);
        assert!(err.contains("more than 2 moves to hold"), "{err}");
        for bad in [
            &["book", "-"][..],
            &["book", "--out", path],
            &["book", "-", "--out", path, "--min-games", "0"],
            &["book", "-", "--out", path, "--speed", "slow"],
        ] {
            assert_eq!(run_with(bad, "").0, EXIT_USAGE, "{bad:?}");
        }
    }

    #[test]
    fn openings_writes_an_epd_file_and_its_manifest() {
        let game = |moves: &str| {
            format!(
                "[Event \"Rated Rapid game\"]\n[Result \"1-0\"]\n[WhiteElo \"2300\"]\n\
                 [BlackElo \"2250\"]\n[TimeControl \"600+0\"]\n[Termination \"Normal\"]\n\n\
                 {moves} 1-0\n\n"
            )
        };
        let games = [
            game("1. e4 e5"),
            game("1. d4 d5"),
            game("1. e4 e5"),
            game("1. e4"),
        ]
        .concat();
        let file = BookFile(
            std::env::temp_dir().join(format!("vyvrael-data-{}-openings.epd", std::process::id())),
        );
        let path = file.0.to_str().unwrap();
        let (status, out, err) = run_with(&["openings", "-", "--ply", "2", "--out", path], &games);
        assert_eq!(status, EXIT_OK, "{err}");
        let written = std::fs::read_to_string(&file.0).unwrap();
        let manifest = std::fs::read_to_string(path_for(&file.0)).unwrap();
        let _ = std::fs::remove_file(path_for(&file.0));
        assert_eq!(
            written,
            "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - c0 \"2 games\";\n\
             rnbqkbnr/ppp1pppp/8/3p4/3P4/8/PPP1PPPP/RNBQKBNR w KQkq - c0 \"1 game\";\n"
        );
        assert_eq!(out, manifest);
        for line in [
            "command: openings",
            "ply: 2",
            "min count: 1",
            "limit: none",
            "max positions: 30000000",
            "games used: 3",
            "not played out, too short: 1",
            "positions written: 2",
        ] {
            assert!(
                manifest.lines().any(|known| known == line),
                "{line}\n{manifest}"
            );
        }
        // Each line reads back as an EPD record.
        for line in written.lines() {
            assert!(vyvrael::epd::EpdRecord::parse(line).is_ok(), "{line}");
        }
        let (status, _, err) = run_with(
            &[
                "openings",
                "-",
                "--ply",
                "2",
                "--out",
                path,
                "--max-positions",
                "1",
            ],
            &games,
        );
        assert_eq!(status, EXIT_FAILURE);
        assert!(err.contains("more than 1 different positions"), "{err}");
        let (_, _, _) = run_with(
            &["openings", "-", "--ply", "2", "--out", path, "--limit", "1"],
            &games,
        );
        assert_eq!(std::fs::read_to_string(&file.0).unwrap().lines().count(), 1);
        let _ = std::fs::remove_file(path_for(&file.0));
        for bad in [
            &["openings", "-", "--out", path][..],
            &["openings", "-", "--ply", "2"],
            &["openings", "-", "--ply", "x", "--out", path],
            &[
                "openings",
                "-",
                "--ply",
                "2",
                "--out",
                path,
                "--min-count",
                "0",
            ],
        ] {
            assert_eq!(run_with(bad, "").0, EXIT_USAGE, "{bad:?}");
        }
    }

    #[test]
    fn puzzles_writes_a_suite_and_its_manifest() {
        let csv = "PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags\n\
            aaaa1,6k1/1p3ppp/8/8/8/8/5PPP/R5K1 b - - 0 1,b7b6 a1a8,900,80,90,100,mate mateIn1,u,\n\
            cccc3,4k3/8/8/2q5/8/8/8/3RK3 b - - 0 1,c5d5 d1d5 e8e7,1500,80,90,100,hangingPiece,u,\n";
        let file = BookFile(
            std::env::temp_dir().join(format!("vyvrael-data-{}-puzzles.epd", std::process::id())),
        );
        let path = file.0.to_str().unwrap();
        let (status, out, err) = run_with(&["puzzles", "-", "--out", path], csv);
        assert_eq!(status, EXIT_OK, "{err}");
        let written = std::fs::read_to_string(&file.0).unwrap();
        let manifest = std::fs::read_to_string(path_for(&file.0)).unwrap();
        let _ = std::fs::remove_file(path_for(&file.0));
        assert_eq!(written.lines().count(), 2);
        assert!(written.starts_with("6k1/5ppp/1p6/8/8/8/5PPP/R5K1 w - - bm Ra8#; id \"aaaa1\";"));
        assert_eq!(out, manifest);
        for line in [
            "command: puzzles",
            "min rating: none",
            "themes: any",
            "repair: false",
            "puzzles: 2",
            "records written: 2",
        ] {
            assert!(
                !manifest.lines().any(|known| known.starts_with(':')),
                "{manifest}"
            );
            assert!(
                manifest.lines().any(|known| known == line),
                "{line}\n{manifest}"
            );
        }
        // The suite the engine runs: both solved at depth 2.
        let mut suite_out = Vec::new();
        let result = vyvrael::suite::run(
            &written,
            vyvrael::suite::SuiteLimit::Depth(2),
            &mut suite_out,
        )
        .unwrap();
        assert_eq!((result.positions, result.solved), (2, 2));
        let (_, _, _) = run_with(
            &["puzzles", "-", "--out", path, "--min-rating", "1000"],
            csv,
        );
        assert_eq!(std::fs::read_to_string(&file.0).unwrap().lines().count(), 1);
        let _ = std::fs::remove_file(path_for(&file.0));
        for bad in [
            &["puzzles", "-"][..],
            &["puzzles", "-", "--out", path, "--limit", "0"],
            &["puzzles", "-", "--out", path, "--min-rating", "x"],
        ] {
            assert_eq!(run_with(bad, csv).0, EXIT_USAGE, "{bad:?}");
        }
        let (status, _, err) = run_with(&["puzzles", "-", "--out", path], "PuzzleId,FEN\n");
        assert_eq!(status, EXIT_FAILURE);
        assert!(err.contains("no Moves column"), "{err}");
    }

    /// A run from the command line: the file, the manifest beside it and
    /// on standard output, progress on standard error; no overwriting;
    /// and a longer run carried on with `--resume`.
    #[test]
    fn datagen_writes_a_file_and_its_manifest() {
        let path =
            std::env::temp_dir().join(format!("vyvrael-data-{}-datagen.txt", std::process::id()));
        let beside = path_for(&path);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&beside);
        let file = path.to_str().unwrap();
        let common = ["--nodes", "200", "--hash", "1"];
        let mut args = vec!["datagen", "--out", file, "--positions", "60"];
        args.extend(common);
        args.extend(["--threads", "2", "--seed", "0x31031996"]);
        let (status, out, err) = run_with(&args, "");
        assert_eq!(status, EXIT_OK, "{err}");
        assert_eq!(out, std::fs::read_to_string(&beside).unwrap());
        for line in [
            "command: datagen
",
            "arguments: --positions 60 --seed 0x31031996 --nodes 200 --hash 1
",
            "nodes a move: 200
",
            "positions wanted: 60
",
            "complete: yes
",
        ] {
            assert!(out.contains(line), "{line}: {out}");
        }
        let last = err.lines().last().unwrap();
        assert!(last.starts_with("datagen: "), "{err}");
        assert!(last.contains(" of 60 positions, "), "{err}");
        let data = std::fs::read_to_string(&path).unwrap();
        assert!(out.contains(&format!(
            "positions written: {}
",
            data.lines().count()
        )));
        for line in data.lines() {
            let parts: Vec<&str> = line.split(" | ").collect();
            assert_eq!(parts.len(), 3, "{line}");
            assert!(Position::from_fen(parts[0]).is_ok(), "{line}");
            assert!(parts[1].parse::<i32>().is_ok(), "{line}");
            assert!(["1.0", "0.5", "0.0"].contains(&parts[2]), "{line}");
        }
        // The same command again does not touch the file.
        let (status, out, err) = run_with(&args, "");
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert!(
            err.contains("is there already; it is not overwritten"),
            "{err}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), data);
        // Carried on to more positions, the seed in decimal this time.
        let mut more = vec!["datagen", "--resume", "--positions", "150", "--out", file];
        more.extend(common);
        more.extend(["--seed", "822286742"]);
        let (status, out, err) = run_with(&more, "");
        assert_eq!(status, EXIT_OK, "{err}");
        assert!(out.contains(
            "positions wanted: 150
"
        ));
        let longer = std::fs::read_to_string(&path).unwrap();
        assert!(longer.starts_with(&data) && longer.len() > data.len());
        // With other nodes it is another run, and is refused.
        let (status, _, err) = run_with(&more[..6], "");
        assert_eq!(status, EXIT_FAILURE);
        assert!(err.starts_with("vyvrael-data datagen: cannot resume: the file was made with"));
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&beside).unwrap();
    }

    /// Datagen's lines made into records from the command line: the file,
    /// its manifest, the seeded order, the order read, and no overwriting.
    #[test]
    fn records_writes_a_file_and_its_manifest() {
        let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let lines: Vec<String> = (0..50)
            .map(|number| format!("{start} | {number} | 0.5"))
            .collect();
        let text = lines.join("\n") + "\n";
        let path =
            std::env::temp_dir().join(format!("vyvrael-data-{}-records.bin", std::process::id()));
        let beside = path_for(&path);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&beside);
        let file = path.to_str().unwrap();
        let scores = |bytes: &[u8]| -> Vec<i16> {
            assert_eq!(bytes.len() % RECORD_BYTES, 0);
            bytes
                .chunks(RECORD_BYTES)
                .map(|record| i16::from_le_bytes([record[24], record[25]]))
                .collect()
        };

        let (status, out, err) = run_with(&["records", "-", "--out", file], &text);
        assert_eq!(status, EXIT_OK, "{err}");
        assert!(err.is_empty());
        assert_eq!(out, std::fs::read_to_string(&beside).unwrap());
        let bytes = std::fs::read(&path).unwrap();
        let mut expected: Vec<records::Record> = lines
            .iter()
            .map(|line| records::parse_line(line).unwrap())
            .collect();
        records::shuffle(&mut expected, vyvrael::rng::DEFAULT_SEED);
        assert_eq!(bytes, expected.concat());
        assert_ne!(scores(&bytes), (0..50).collect::<Vec<i16>>());
        let fingerprint = fnv1a(FNV_BASIS, &bytes);
        for line in [
            "command: records\n".to_owned(),
            format!("arguments: - --out {file}\n"),
            "input: -\n".to_owned(),
            format!("input bytes: {}\n", text.len()),
            "shuffled: yes\n".to_owned(),
            "seed: 0x31031996\n".to_owned(),
            "records written: 50\n".to_owned(),
            format!("output: {file}\n"),
            "output bytes: 1600\n".to_owned(),
            format!("fnv1a64: {fingerprint:016x}\n"),
        ] {
            assert!(out.contains(&line), "{line}: {out}");
        }

        // The same command again touches neither file, nor does one for
        // which only the manifest is there.
        let (status, out, err) = run_with(&["records", "-", "--out", file, "--no-shuffle"], &text);
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert_eq!(
            err,
            format!("vyvrael-data records: {file} is there already; it is not overwritten\n")
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        std::fs::remove_file(&path).unwrap();
        let (status, _, err) = run_with(&["records", "-", "--out", file], &text);
        assert_eq!(status, EXIT_FAILURE);
        assert!(err.contains(".manifest.txt is there already"), "{err}");
        assert!(!path.exists());
        std::fs::remove_file(&beside).unwrap();

        // Another seed is another order; decimal and hexadecimal agree.
        let (status, _, err) = run_with(&["records", "-", "--out", file, "--seed", "0x10"], &text);
        assert_eq!(status, EXIT_OK, "{err}");
        let other = std::fs::read(&path).unwrap();
        assert_ne!(other, bytes);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&beside).unwrap();
        let (status, out, _) = run_with(&["records", "-", "--out", file, "--seed", "16"], &text);
        assert_eq!(status, EXIT_OK);
        assert!(out.contains("seed: 0x00000010\n"), "{out}");
        assert_eq!(std::fs::read(&path).unwrap(), other);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&beside).unwrap();

        // Without the shuffle the records are in the order read, from a
        // file this time.
        let input = std::env::temp_dir().join(format!(
            "vyvrael-data-{}-records-input.txt",
            std::process::id()
        ));
        std::fs::write(&input, &text).unwrap();
        let name = input.to_str().unwrap();
        let (status, out, err) = run_with(&["records", name, "--no-shuffle", "--out", file], "");
        assert_eq!(status, EXIT_OK, "{err}");
        assert!(out.contains("shuffled: no\nseed: none\n"), "{out}");
        assert!(out.contains(&format!("input: {name}\n")), "{out}");
        assert_eq!(
            scores(&std::fs::read(&path).unwrap()),
            (0..50).collect::<Vec<i16>>()
        );
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&beside).unwrap();
        std::fs::remove_file(&input).unwrap();
    }

    /// Neither file is written over one that is there, and a manifest
    /// that cannot be written takes the records file with it, so that the
    /// command can be run again.
    #[test]
    fn records_leaves_no_file_without_its_manifest() {
        let dir = std::env::temp_dir();
        let name = |end: &str| dir.join(format!("vyvrael-data-{}-{end}", std::process::id()));
        let (out_file, beside) = (name("write.bin"), name("write.bin.manifest.txt"));
        let _ = std::fs::remove_file(&out_file);
        let _ = std::fs::remove_file(&beside);
        let packed = [[7u8; RECORD_BYTES], [9u8; RECORD_BYTES]];
        let manifest = Manifest::new("records", &[]);
        let mut text = Vec::new();
        manifest.write(&mut text).unwrap();

        // A manifest in a folder that is not there cannot be made.
        let nowhere = name("no-such-folder").join("m.txt");
        let (file, _) = write_records(&out_file, &nowhere, &packed, &manifest).unwrap_err();
        assert_eq!(file, nowhere);
        assert!(!out_file.exists());

        // A manifest that is there is kept, and the records file is gone.
        std::fs::write(&beside, "someone else's").unwrap();
        let (file, problem) = write_records(&out_file, &beside, &packed, &manifest).unwrap_err();
        assert_eq!(file, beside);
        assert_eq!(problem.kind(), io::ErrorKind::AlreadyExists);
        assert!(!out_file.exists());
        assert_eq!(std::fs::read_to_string(&beside).unwrap(), "someone else's");
        std::fs::remove_file(&beside).unwrap();

        // A records file that is there is kept, and no manifest is made.
        std::fs::write(&out_file, "kept").unwrap();
        let (file, problem) = write_records(&out_file, &beside, &packed, &manifest).unwrap_err();
        assert_eq!(file, out_file);
        assert_eq!(problem.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&out_file).unwrap(), "kept");
        assert!(!beside.exists());
        std::fs::remove_file(&out_file).unwrap();

        // With neither there, both are written.
        write_records(&out_file, &beside, &packed, &manifest).unwrap();
        assert_eq!(std::fs::read(&out_file).unwrap(), packed.concat());
        assert_eq!(std::fs::read(&beside).unwrap(), text);
        std::fs::remove_file(&out_file).unwrap();
        std::fs::remove_file(&beside).unwrap();
    }

    #[test]
    fn records_rejects_bad_input() {
        for (args, problem) in [
            (
                &["records"][..],
                "expected one file of datagen's lines (or -) and --out FILE.bin",
            ),
            (
                &["records", "-"],
                "expected one file of datagen's lines (or -) and --out FILE.bin",
            ),
            (
                &["records", "--out", "x"],
                "expected one file of datagen's lines (or -) and --out FILE.bin",
            ),
            (
                &["records", "-", "-", "--out", "x"],
                "expected one file of datagen's lines (or -) and --out FILE.bin",
            ),
            (
                &["records", "-", "--out", "x", "--seed", "0x100000000"],
                "--seed must be a whole number up to 4294967295 (0xffffffff), not 0x100000000",
            ),
            (
                &["records", "-", "--out", "x", "--seed", "5", "--no-shuffle"],
                "--seed has no use with --no-shuffle",
            ),
            (
                &["records", "-", "--out", "x", "--threads", "2"],
                "unknown flag --threads",
            ),
        ] {
            let (status, out, err) = run_with(args, "");
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            assert!(
                err.starts_with(&format!("vyvrael-data records: {problem}")),
                "{args:?}: {err}"
            );
        }
        // What cannot be carried out leaves no file behind.
        let path = std::env::temp_dir().join(format!(
            "vyvrael-data-{}-records-refused.bin",
            std::process::id()
        ));
        let file = path.to_str().unwrap();
        let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        for (stdin, problem) in [
            (String::new(), "vyvrael-data records: - has no line\n"),
            (
                format!("{start} | 1 | 0.5\n{start} | 1 | 0.7\n"),
                "vyvrael-data records: -: line 2: the result is not 1.0, 0.5 or 0.0\n",
            ),
        ] {
            let (status, out, err) = run_with(&["records", "-", "--out", file], &stdin);
            assert_eq!(status, EXIT_FAILURE);
            assert!(out.is_empty());
            assert_eq!(err, problem);
            assert!(!path.exists() && !path_for(&path).exists());
        }
        let (status, _, err) = run_with(&["records", "no-such-file.txt", "--out", file], "");
        assert_eq!(status, EXIT_FAILURE);
        assert!(
            err.starts_with("vyvrael-data records: cannot read no-such-file.txt: "),
            "{err}"
        );
        assert!(!path.exists() && !std::path::Path::new("x").exists());
    }

    /// The first game with the decided settings, pinned, so that a change
    /// of the data never goes unnoticed. A search change moves it; the data
    /// the first net was trained on is made by 0.5.0 and older
    /// (`docs/DATA.md`). Datagen plays with the hand-crafted evaluation by
    /// name, so the network that comes with the engine, or a later one,
    /// does not change the data.
    #[test]
    fn datagen_makes_the_pinned_first_game() {
        let path = std::env::temp_dir().join(format!(
            "vyvrael-data-{}-datagen-recorded.txt",
            std::process::id()
        ));
        let beside = path_for(&path);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&beside);
        let (status, out, err) = run_with(
            &[
                "datagen",
                "--out",
                path.to_str().unwrap(),
                "--positions",
                "1",
            ],
            "",
        );
        let data = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&beside);
        assert_eq!(status, EXIT_OK, "{err}");
        for line in [
            "arguments: --positions 1 --seed 0x31031996 --nodes 5000 --hash 16
",
            "games: 1
",
            "positions written: 84
",
            "fnv1a64: 8df04925ee08b6e9
",
        ] {
            assert!(out.contains(line), "{line}: {out}");
        }
        assert_eq!(
            data.lines().next().unwrap(),
            "rnq1kb1r/ppp1pppp/3p3n/5P2/3P4/8/PPPB1PPP/RN1QKBNR w KQkq - 1 5 | 322 | 0.5"
        );
        assert_eq!(data.lines().count(), 84);
    }

    #[cfg(not(feature = "tune"))]
    #[test]
    fn tune_needs_a_build_of_its_own() {
        let (status, out, err) = run_with(&["tune", "--out", "x"], "");
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert!(err.contains("--features tune"), "{err}");
        assert!(!std::path::Path::new("x").exists());
    }

    /// A dry run writes nothing; a run writes its file and manifest, which
    /// is also what it prints; nothing is overwritten.
    #[cfg(feature = "tune")]
    #[test]
    fn tune_writes_its_results_and_the_numbers() {
        let path =
            std::env::temp_dir().join(format!("vyvrael-data-{}-tune.txt", std::process::id()));
        let beside = path_for(&path);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&beside);
        let file = path.to_str().unwrap();
        let args = [
            "tune",
            "--out",
            file,
            "--pairs",
            "100",
            "--nodes",
            "40",
            "--hash",
            "1",
            "--threads",
            "4",
        ];
        let with = |more: &str| {
            let mut args = args.to_vec();
            args.push(more);
            run_with(&args, "")
        };
        let (status, plan, err) = with("--dry-run");
        assert_eq!(status, EXIT_OK, "{err}");
        assert!(err.contains("would be started, with 100 pairs of games and 4 at once"));
        assert!(!path.exists() && !beside.exists());

        let (status, out, err) = run_with(&args, "");
        assert_eq!(status, EXIT_OK, "{err}");
        assert!(err.starts_with("tune: 100 of 100 pairs, "), "{err}");
        assert_eq!(out, std::fs::read_to_string(&beside).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 100);
        assert!(out.contains("pairs played: 100\n") && out.ends_with("complete: yes\n"));
        // The plan is the manifest of the run before its first pair.
        let settings = |text: &str| text.split("pairs played").next().unwrap().to_owned();
        assert_eq!(settings(&plan), settings(&out));
        assert!(plan.contains("value LmrBase: 75 (75.000)\n"), "{plan}");

        assert_eq!(run_with(&args, "").0, EXIT_FAILURE);
        assert!(with("--dry-run").2.contains("refused"));
        let (status, again, _) = with("--resume");
        assert_eq!((status, again), (EXIT_OK, out));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&beside);
    }

    #[cfg(feature = "tune")]
    #[test]
    fn tune_rejects_bad_input() {
        for (args, problem) in [
            (&["tune"][..], "expected --out FILE"),
            (&["tune", "--out", "x", "y"], "expected --out FILE"),
            (&["tune", "--out", "x", "--pairs", "0"], "--pairs must be"),
            (&["tune", "--out", "x", "--nodes", "0"], "--nodes must be"),
            (
                &["tune", "--out", "x", "--threads", "65"],
                "--threads must be at most 64, not 65",
            ),
            (&["tune", "--out", "x", "--seed", "q"], "--seed must be"),
            (
                &["tune", "--out", "x", "--rate", "1"],
                "unknown flag --rate",
            ),
        ] {
            let (status, out, err) = run_with(args, "");
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            let start = format!("vyvrael-data tune: {problem}");
            assert!(err.starts_with(&start), "{args:?}: {err}");
        }
        assert!(!std::path::Path::new("x").exists());
    }

    #[test]
    fn datagen_rejects_bad_input() {
        for (args, problem) in [
            (&["datagen"][..], "expected --out FILE and --positions N"),
            (
                &["datagen", "--out", "x"],
                "expected --out FILE and --positions N",
            ),
            (&["datagen", "--positions", "5"], "expected --out FILE"),
            (
                &["datagen", "--out", "x", "--positions", "5", "extra"],
                "expected --out FILE and --positions N, and no other word",
            ),
            (
                &["datagen", "--out", "x", "--positions", "0"],
                "--positions must be a whole number of at least 1, not 0",
            ),
            (
                &[
                    "datagen",
                    "--out",
                    "x",
                    "--positions",
                    "5",
                    "--threads",
                    "0",
                ],
                "--threads must be a whole number of at least 1, not 0",
            ),
            (
                &[
                    "datagen",
                    "--out",
                    "x",
                    "--positions",
                    "5",
                    "--threads",
                    "257",
                ],
                "--threads must be at most 256, not 257",
            ),
            (
                &[
                    "datagen",
                    "--out",
                    "x",
                    "--positions",
                    "5",
                    "--hash",
                    "65537",
                ],
                "--hash must be at most 65536, not 65537",
            ),
            (
                &["datagen", "--out", "x", "--positions", "5", "--nodes", "0"],
                "--nodes must be a whole number of at least 1, not 0",
            ),
            (
                &[
                    "datagen",
                    "--out",
                    "x",
                    "--positions",
                    "5",
                    "--seed",
                    "0x100000000",
                ],
                "--seed must be a whole number up to 4294967295 (0xffffffff), not 0x100000000",
            ),
            (
                &["datagen", "--out", "x", "--positions", "5", "--seed", "-1"],
                "--seed must be a whole number up to 4294967295 (0xffffffff), not -1",
            ),
            (
                &["datagen", "--out", "x", "--positions", "5", "--depth", "3"],
                "unknown flag --depth",
            ),
        ] {
            let (status, out, err) = run_with(args, "");
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            assert!(
                err.starts_with(&format!("vyvrael-data datagen: {problem}")),
                "{args:?}: {err}"
            );
        }
        assert!(!std::path::Path::new("x").exists());
    }
}
