// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Command-line front end of the engine binary.
//!
//! The logic lives here, not in `main.rs`, so tests can run it against
//! in-memory buffers.

use std::io::{self, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::bench::{BENCH_DEPTH, bench_with, bench_with_hash, random_net};
use crate::board::Position;
use crate::eval::nnue::{MAX_HIDDEN, Network, Nnue, embedded};
use crate::eval::{self, HandCrafted, default_evaluator};
use crate::perft::{divide, perft, perft_copy_make};
use crate::search::{Limits, MAX_PLY, Report, Search, TranspositionTable, stats_lines};
use crate::suite::{self, SuiteLimit};
use crate::uci::{HASH_DEFAULT, HASH_MAX, THREADS_MAX, score_text};
use crate::{ENGINE_AUTHOR, ENGINE_NAME, ENGINE_VERSION};

/// Usage text for the binary.
pub const USAGE: &str = "\
Usage:
  vyvrael                                  speak UCI on standard input and output
  vyvrael perft <depth> [--divide | --copy-make] [FEN]
                                           count leaf nodes from a position
  vyvrael eval [--net FILE] [FEN]          show the static evaluation
  vyvrael search <depth> [--stats] [FEN]   search to a fixed depth
  vyvrael bench [depth [threads [hash]]]
                [--net FILE | --random-net HIDDEN | --hand-crafted]
                                           a fixed search workload: nodes and speed
  vyvrael suite <file> (--depth N | --nodes N | --movetime MS) [--repair]
                                           run an EPD test suite
  vyvrael help                             show this text

perft counts the positions reachable in exactly <depth> moves from FEN (the
start position if omitted; the FEN may be given unquoted). With --divide the
count is split by first move, for comparing with another engine. With
--copy-make the count is made by copying the position for each move instead
of making and unmaking it, to compare the speed of the two designs. The two
flags cannot be combined.

eval prints the hand-crafted evaluation of FEN (the start position if
omitted) in centipawns, with its parts, and then what the network gives for
the position: the network that comes with the engine, or with --net the one
in the net file FILE. It does not search.

search runs the search to <depth> plies from FEN (the start position if
omitted) with the network that comes with the engine and prints one line per
completed depth, then the best move. Scores are in centipawns for the side
to move, or shown as mate in N moves. With --stats it then prints the nodes
each depth took, the effective branching factor, how often the first move
tried gave the cutoff, the share of the nodes in quiescence search and how
often the transposition table knew a position or settled it.

bench searches a fixed set of positions to a fixed depth (9 unless <depth> is
given) at full strength, with the network that comes with the engine, and
prints `<nodes> nodes <nps> nps`. The node count
is the same on every run of the same build with the same arguments; the
speed is not. <threads> (1 only) and <hash> are accepted in the form other
engines use, `bench <depth> <threads> <hash>`: <hash> is the size of the
transposition table in MiB (1 to 65536; 16 if not given). With --net the
search evaluates with the network in the net file FILE, and with
--random-net with a stand-in network of HIDDEN hidden units (1 to 2048) and
small random weights, the same on every run, for timing a network: the node
count is then that network's, not the engine's own. With --hand-crafted the
search evaluates with the hand-crafted evaluation, as with UseNNUE off.

suite searches every position of an EPD file, each to the depth, node count
or time in milliseconds given, and says for each whether the move found is
one of its best moves (bm) and none of its moves to avoid (am), then how many
were solved. It is a quick check of the search, not a measure of strength.
Positions are read strictly; with --repair a castling right whose king or rook
is not at home, or an en passant square no double push explains, is dropped
instead of skipping the line, and the line says what was dropped.
";

/// Exit status for success.
pub const EXIT_OK: u8 = 0;
/// Exit status for a command that was understood and could not be carried
/// out: a file that cannot be read.
pub const EXIT_FAILURE: u8 = 1;
/// Exit status for a command line that could not be understood.
pub const EXIT_USAGE: u8 = 2;

/// Runs the command line `args` (without the program name), writing results
/// to `out` and diagnostics to `err`, and returns the process exit status.
///
/// # Errors
///
/// Returns an error only if writing to `out` or `err` fails.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    match args.first().map(String::as_str) {
        // The binary starts the UCI loop itself when it has no arguments
        // (see `main.rs`), so this is reached only by calling `run` directly.
        None => {
            writeln!(err, "{ENGINE_NAME} {ENGINE_VERSION} by {ENGINE_AUTHOR}")?;
            write!(err, "{USAGE}")?;
            Ok(EXIT_USAGE)
        }
        Some("help" | "--help" | "-h") => {
            write!(out, "{USAGE}")?;
            Ok(EXIT_OK)
        }
        Some("perft") => run_perft(&args[1..], out, err),
        Some("eval") => run_eval(&args[1..], out, err),
        Some("search") => run_search(&args[1..], out, err),
        Some("bench") => run_bench(&args[1..], out, err),
        Some("suite") => run_suite(&args[1..], out, err),
        Some(other) => {
            writeln!(err, "unknown command: {other}")?;
            write!(err, "{USAGE}")?;
            Ok(EXIT_USAGE)
        }
    }
}

/// Parses the FEN made of `fields` joined by spaces, or returns the start
/// position when there are none. On a bad FEN, reports it on `err` under
/// `command`'s name and returns `None`.
fn position_from(
    fields: &[&str],
    command: &str,
    err: &mut dyn Write,
) -> io::Result<Option<Position>> {
    if fields.is_empty() {
        return Ok(Some(Position::startpos()));
    }
    match Position::from_fen(&fields.join(" ")) {
        Ok(pos) => Ok(Some(pos)),
        Err(problem) => {
            writeln!(err, "{command}: invalid FEN: {problem}")?;
            Ok(None)
        }
    }
}

/// Takes `flag` and the word after it out of `args`, wherever they stand:
/// the other arguments in their order, and the word if the flag was given.
/// `what` names the word in a complaint: "a file".
///
/// # Errors
///
/// What is wrong, if the flag has no word after it or is given twice.
fn take_flag<'a>(
    args: &[&'a str],
    flag: &str,
    what: &str,
) -> Result<(Vec<&'a str>, Option<&'a str>), String> {
    let mut rest = Vec::new();
    let mut value = None;
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        if arg != flag {
            rest.push(arg);
        } else if value.is_some() {
            return Err(format!("{flag} is given twice"));
        } else {
            value = Some(args.next().ok_or_else(|| format!("{flag} needs {what}"))?);
        }
    }
    Ok((rest, value))
}

/// Reads the net file at `path`. On a file that is refused, reports it on
/// `err` under `command`'s name and returns `None`.
fn network_from(path: &str, command: &str, err: &mut dyn Write) -> io::Result<Option<Network>> {
    match Network::from_file(Path::new(path)) {
        Ok(net) => Ok(Some(net)),
        Err(problem) => {
            writeln!(err, "{command}: {path}: {problem}")?;
            Ok(None)
        }
    }
}

fn run_eval(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (fields, net) = match take_flag(&args, "--net", "a file") {
        Ok(taken) => taken,
        Err(problem) => {
            writeln!(err, "eval: {problem}")?;
            write!(err, "{USAGE}")?;
            return Ok(EXIT_USAGE);
        }
    };
    let Some(pos) = position_from(&fields, "eval", err)? else {
        return Ok(EXIT_USAGE);
    };
    let mut lines = eval::report(&pos);
    match net {
        Some(path) => {
            let Some(net) = network_from(path, "eval", err)? else {
                return Ok(EXIT_FAILURE);
            };
            lines.extend(eval::network_report(&net, &pos));
        }
        None => lines.extend(eval::network_report(embedded().network(), &pos)),
    }
    for line in lines {
        writeln!(out, "{line}")?;
    }
    Ok(EXIT_OK)
}

/// One line of search progress, in the vocabulary of UCI `info` lines
/// (without the time, so that the output is the same on every run).
fn progress_line(report: &Report) -> String {
    let mut line = format!(
        "depth {} score {} nodes {}",
        report.depth,
        score_text(report.score),
        report.nodes
    );
    if !report.pv.is_empty() {
        line.push_str(" pv");
        for mv in &report.pv {
            line.push_str(&format!(" {mv}"));
        }
    }
    line
}

fn run_search(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    let with_stats = args.iter().any(|arg| arg == "--stats");
    let args: Vec<&String> = args.iter().filter(|arg| *arg != "--stats").collect();
    let depth = args.first().and_then(|text| text.parse::<u32>().ok());
    let Some(depth) = depth.filter(|depth| (1..=MAX_PLY as u32).contains(depth)) else {
        writeln!(err, "search: expected a depth from 1 to {MAX_PLY}")?;
        write!(err, "{USAGE}")?;
        return Ok(EXIT_USAGE);
    };
    let fields: Vec<&str> = args[1..].iter().map(|arg| arg.as_str()).collect();
    let Some(pos) = position_from(&fields, "search", err)? else {
        return Ok(EXIT_USAGE);
    };

    let start = Instant::now();
    let mut lines = Vec::new();
    let mut iterations = Vec::new();
    // As the engine searches the first move of a game: with an empty
    // table of its default size.
    let Some(mut table) = TranspositionTable::new(HASH_DEFAULT) else {
        writeln!(err, "search: no memory for the transposition table")?;
        return Ok(EXIT_FAILURE);
    };
    let evaluator = default_evaluator();
    let mut searcher = Search::new(evaluator.as_ref())
        .with_limits(Limits::depth(depth))
        .with_table(&mut table);
    let outcome = searcher.iterate(&pos, &mut |report| {
        lines.push(progress_line(report));
        iterations.push((report.depth, report.nodes));
    });
    let elapsed = start.elapsed();
    for line in lines {
        writeln!(out, "{line}")?;
    }
    match outcome.best_move {
        Some(mv) => writeln!(out, "bestmove {mv}")?,
        None => writeln!(out, "bestmove (none)")?,
    }

    let nodes = searcher.nodes();
    if with_stats {
        for line in stats_lines(&iterations, nodes, &searcher.stats()) {
            writeln!(out, "{line}")?;
        }
    }
    let seconds = elapsed.as_secs_f64();
    let rate = if seconds > 0.0 {
        (nodes as f64 / seconds) as u64
    } else {
        0
    };
    writeln!(
        err,
        "time: {} ms, {nodes} nodes, {rate} nodes per second",
        elapsed.as_millis()
    )?;
    Ok(EXIT_OK)
}

/// The evaluation a `bench` command asks for in place of the network
/// that comes with the engine, taken out of its arguments: the file of
/// `--net FILE`, the width of `--random-net HIDDEN`, or `--hand-crafted`.
enum BenchNet<'a> {
    File(&'a str),
    Random(usize),
    HandCrafted,
}

/// Takes `--net FILE`, `--random-net HIDDEN` or `--hand-crafted` out of
/// the arguments of a `bench` command.
///
/// # Errors
///
/// What is wrong: a flag without its word or given twice, two of the
/// flags, or a width that is not a whole number from 1 to [`MAX_HIDDEN`].
fn take_bench_net<'a>(args: &[&'a str]) -> Result<(Vec<&'a str>, Option<BenchNet<'a>>), String> {
    let (rest, file) = take_flag(args, "--net", "a file")?;
    let (rest, width) = take_flag(&rest, "--random-net", "a number of hidden units")?;
    let flags = rest.iter().filter(|arg| **arg == "--hand-crafted").count();
    let rest: Vec<&str> = rest
        .into_iter()
        .filter(|arg| *arg != "--hand-crafted")
        .collect();
    if flags > 1 {
        return Err("--hand-crafted is given twice".to_string());
    }
    let net = match (file, width) {
        (Some(_), Some(_)) => return Err("--net and --random-net cannot be combined".to_string()),
        (Some(_), None) | (None, Some(_)) if flags == 1 => {
            return Err("--hand-crafted cannot be combined with a network".to_string());
        }
        (None, None) if flags == 1 => Some(BenchNet::HandCrafted),
        (Some(file), None) => Some(BenchNet::File(file)),
        (None, Some(width)) => Some(BenchNet::Random(
            width
                .parse::<usize>()
                .ok()
                .filter(|hidden| (1..=MAX_HIDDEN).contains(hidden))
                .ok_or_else(|| {
                    format!("--random-net: expected a whole number from 1 to {MAX_HIDDEN}, got `{width}`")
                })?,
        )),
        (None, None) => None,
    };
    Ok((rest, net))
}

fn run_bench(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (args, net) = match take_bench_net(&args) {
        Ok(taken) => taken,
        Err(problem) => {
            writeln!(err, "bench: {problem}")?;
            write!(err, "{USAGE}")?;
            return Ok(EXIT_USAGE);
        }
    };
    // Up to three numbers: the depth, then the threads and the hash size
    // in MiB, checked against the ranges of the UCI options `Threads` and
    // `Hash`. There is one search thread, so the threads change nothing.
    let ranges = [(1, MAX_PLY as u32), (1, THREADS_MAX), (1, HASH_MAX)];
    let in_range = |(text, (low, high)): (&&str, &(u32, u32))| {
        text.parse::<u32>()
            .ok()
            .filter(|value| (*low..=*high).contains(value))
    };
    let numbers: Option<Vec<u32>> = if args.len() > ranges.len() {
        None
    } else {
        args.iter().zip(&ranges).map(in_range).collect()
    };
    let Some(numbers) = numbers else {
        writeln!(
            err,
            "bench: expected up to three numbers: a depth from 1 to {MAX_PLY}, threads (1 only) and a hash size from 1 to {HASH_MAX}"
        )?;
        write!(err, "{USAGE}")?;
        return Ok(EXIT_USAGE);
    };
    let depth = numbers.first().copied().unwrap_or(BENCH_DEPTH);
    let hash_mb = numbers.get(2).copied().unwrap_or(HASH_DEFAULT);
    let result = match net {
        Some(BenchNet::File(path)) => match network_from(path, "bench", err)? {
            Some(net) => bench_with(&Nnue::new(net), depth, hash_mb),
            None => return Ok(EXIT_FAILURE),
        },
        Some(BenchNet::Random(hidden)) => {
            bench_with(&Nnue::new(random_net(hidden)), depth, hash_mb)
        }
        Some(BenchNet::HandCrafted) => bench_with(&HandCrafted, depth, hash_mb),
        None => bench_with_hash(depth, hash_mb),
    };
    let Some(result) = result else {
        writeln!(err, "bench: no memory for tables of {hash_mb} MiB")?;
        return Ok(EXIT_FAILURE);
    };
    writeln!(
        out,
        "{} nodes {} nps",
        result.nodes,
        result.nodes_per_second()
    )?;
    Ok(EXIT_OK)
}

/// The file and the limit of a `suite` command, or `None` if the arguments
/// are not one file and exactly one limit with a whole number above 0
/// (0 is allowed for a time).
fn suite_arguments(args: &[String]) -> Option<(&str, SuiteLimit)> {
    let [first, second, third] = args else {
        return None;
    };
    // The file may stand before or after the limit.
    let (file, flag, value) = if first.starts_with("--") {
        (third, first, second)
    } else {
        (first, second, third)
    };
    let limit = match flag.as_str() {
        "--depth" => {
            let depth = value
                .parse()
                .ok()
                .filter(|depth| (1..=MAX_PLY as u32).contains(depth));
            SuiteLimit::Depth(depth?)
        }
        "--nodes" => SuiteLimit::Nodes(value.parse().ok().filter(|nodes| *nodes > 0)?),
        "--movetime" => SuiteLimit::MoveTime(Duration::from_millis(value.parse().ok()?)),
        _ => return None,
    };
    (!file.starts_with("--")).then_some((file.as_str(), limit))
}

fn run_suite(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    // `--repair` may stand anywhere, once.
    let repair = args.iter().filter(|arg| *arg == "--repair").count();
    let args: Vec<String> = args
        .iter()
        .filter(|arg| *arg != "--repair")
        .cloned()
        .collect();
    let arguments = suite_arguments(&args).filter(|_| repair <= 1);
    let Some((file, limit)) = arguments else {
        writeln!(
            err,
            "suite: expected a file and one of --depth (1 to {MAX_PLY}), --nodes or --movetime \
             (milliseconds), with a number, and --repair at most once"
        )?;
        write!(err, "{USAGE}")?;
        return Ok(EXIT_USAGE);
    };
    let text = match std::fs::read(file) {
        // Suite files are old and not always UTF-8; a stray byte in a
        // comment should not cost the whole file.
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(problem) => {
            writeln!(err, "suite: cannot read {file}: {problem}")?;
            return Ok(EXIT_FAILURE);
        }
    };
    let start = Instant::now();
    let result = if repair == 1 {
        suite::run_repaired(&text, limit, out)?
    } else {
        suite::run(&text, limit, out)?
    };
    writeln!(
        err,
        "time: {} ms, {} nodes",
        start.elapsed().as_millis(),
        result.nodes
    )?;
    Ok(EXIT_OK)
}

fn run_perft(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    let split = args.iter().any(|arg| arg == "--divide");
    let copy_make = args.iter().any(|arg| arg == "--copy-make");
    if split && copy_make {
        writeln!(err, "perft: --divide and --copy-make cannot be combined")?;
        return Ok(EXIT_USAGE);
    }
    let mut rest = args
        .iter()
        .filter(|arg| *arg != "--divide" && *arg != "--copy-make");

    let Some(depth) = rest.next().and_then(|text| text.parse::<u32>().ok()) else {
        writeln!(err, "perft: expected a depth (a non-negative whole number)")?;
        write!(err, "{USAGE}")?;
        return Ok(EXIT_USAGE);
    };
    let fen: Vec<&str> = rest.map(String::as_str).collect();
    let Some(mut pos) = position_from(&fen, "perft", err)? else {
        return Ok(EXIT_USAGE);
    };

    let start = Instant::now();
    let nodes = if split {
        let mut counts = divide(&mut pos, depth);
        counts.sort_by_key(|(mv, _)| mv.to_string());
        for (mv, count) in &counts {
            writeln!(out, "{mv}: {count}")?;
        }
        writeln!(out)?;
        // At depth 0 `divide` lists nothing, but the count is still 1.
        if depth == 0 {
            1
        } else {
            counts.iter().map(|&(_, count)| count).sum()
        }
    } else if copy_make {
        perft_copy_make(&pos, depth)
    } else {
        perft(&mut pos, depth)
    };
    let elapsed = start.elapsed();
    writeln!(out, "nodes: {nodes}")?;

    let seconds = elapsed.as_secs_f64();
    let rate = if seconds > 0.0 {
        (nodes as f64 / seconds) as u64
    } else {
        0
    };
    writeln!(
        err,
        "time: {} ms, {rate} nodes per second",
        elapsed.as_millis()
    )?;
    Ok(EXIT_OK)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the command line and returns (exit status, stdout, stderr).
    fn run_args(args: &[&str]) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|&arg| arg.to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run(&args, &mut out, &mut err).unwrap();
        (
            status,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn no_arguments_is_not_a_command() {
        // Without arguments the binary speaks UCI and never calls `run`.
        // Called directly, `run` has no command to carry out.
        let (status, out, err) = run_args(&[]);
        assert_eq!(status, EXIT_USAGE);
        assert!(out.is_empty(), "stdout is reserved for protocol output");
        assert!(err.contains(ENGINE_NAME));
        assert!(err.contains(ENGINE_VERSION));
        assert!(err.contains(USAGE));
    }

    #[test]
    fn help_prints_usage_on_stdout() {
        for flag in ["help", "--help", "-h"] {
            let (status, out, err) = run_args(&[flag]);
            assert_eq!(status, EXIT_OK);
            assert_eq!(out, USAGE);
            assert!(err.is_empty());
        }
    }

    #[test]
    fn unknown_command_is_a_usage_error() {
        let (status, out, err) = run_args(&["frobnicate"]);
        assert_eq!(status, EXIT_USAGE);
        assert!(out.is_empty());
        assert!(err.contains("unknown command: frobnicate"));
    }

    #[test]
    fn perft_from_the_start_position() {
        let (status, out, err) = run_args(&["perft", "3"]);
        assert_eq!(status, EXIT_OK);
        assert_eq!(out, "nodes: 8902\n");
        assert!(err.contains("nodes per second"));
        assert_eq!(run_args(&["perft", "0"]).1, "nodes: 1\n");
    }

    #[test]
    fn perft_accepts_a_fen_quoted_or_unquoted() {
        let kiwipete = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        let quoted = run_args(&["perft", "2", kiwipete]);
        assert_eq!(quoted.1, "nodes: 2039\n");
        let mut unquoted = vec!["perft", "2"];
        unquoted.extend(kiwipete.split(' '));
        assert_eq!(run_args(&unquoted).1, "nodes: 2039\n");
    }

    #[test]
    fn perft_divide_lists_sorted_moves_then_the_total() {
        let (status, out, _) = run_args(&["perft", "2", "--divide"]);
        assert_eq!(status, EXIT_OK);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 22, "20 moves, a blank line, the total");
        assert_eq!(lines[0], "a2a3: 20");
        assert_eq!(lines[19], "h2h4: 20");
        assert_eq!(lines[20], "");
        assert_eq!(lines[21], "nodes: 400");
        let sorted = {
            let mut moves = lines[..20].to_vec();
            moves.sort_unstable();
            moves
        };
        assert_eq!(sorted, lines[..20]);
        // The flag may come before the depth, and depth 0 still counts 1.
        assert_eq!(run_args(&["perft", "--divide", "2"]).1, out);
        assert_eq!(run_args(&["perft", "0", "--divide"]).1, "\nnodes: 1\n");
    }

    #[test]
    fn perft_copy_make_gives_the_same_count() {
        let (status, out, _) = run_args(&["perft", "3", "--copy-make"]);
        assert_eq!(status, EXIT_OK);
        assert_eq!(out, "nodes: 8902\n");
        let (status, out, err) = run_args(&["perft", "2", "--copy-make", "--divide"]);
        assert_eq!(status, EXIT_USAGE);
        assert!(out.is_empty());
        assert!(err.contains("cannot be combined"));
    }

    #[test]
    fn eval_prints_a_breakdown() {
        let (status, out, err) = run_args(&["eval"]);
        assert_eq!(status, EXIT_OK);
        assert!(err.is_empty());
        let expected = "\
position: rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1
evaluator: hand-crafted
material: +0
piece-square: +0 middlegame, +0 endgame
phase: 24 of 24
total for White: +0
total for the side to move: +0
network: 128 hidden units
network total for White: +26
network total for the side to move: +26
";
        assert_eq!(out, expected);
    }

    #[test]
    fn eval_reports_both_points_of_view() {
        let after_e4 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
        let (status, out, _) = run_args(&["eval", after_e4]);
        assert_eq!(status, EXIT_OK);
        assert!(out.contains("piece-square: +40 middlegame, +12 endgame\n"));
        assert!(out.contains("total for White: +40\n"));
        assert!(out.contains("total for the side to move: -40\n"));
        // The FEN may be given unquoted.
        let mut unquoted = vec!["eval"];
        unquoted.extend(after_e4.split(' '));
        assert_eq!(run_args(&unquoted).1, out);
        // A queen up shows in the material line.
        let (_, out, _) = run_args(&["eval", "4k3/8/8/8/8/8/8/Q3K3 w - - 0 1"]);
        assert!(out.contains("material: +900\n"));
        assert!(out.contains("phase: 4 of 24\n"));
    }

    /// With a net file the network's three lines follow the seven of the
    /// hand-crafted evaluation, which do not change; the flag may stand
    /// before or after the FEN.
    #[test]
    fn eval_with_a_net_adds_the_networks_score() {
        use crate::eval::nnue::testing::NetFile;
        let net = Network::random(16, &mut crate::rng::test_stream(0));
        let file = NetFile::new("cli-eval", &net.to_bytes());
        let path = file.path().to_str().unwrap();
        let after_e4 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
        let pos = Position::from_fen(after_e4).unwrap();
        let mut expected = eval::report(&pos);
        expected.extend(eval::network_report(&net, &pos));
        assert_eq!(expected.len(), 10);
        let expected = expected.join("\n") + "\n";
        let (status, out, err) = run_args(&["eval", "--net", path, after_e4]);
        assert_eq!((status, err.as_str()), (EXIT_OK, ""));
        assert_eq!(out, expected);
        let mut flag_last = vec!["eval"];
        flag_last.extend(after_e4.split(' '));
        flag_last.extend(["--net", path]);
        assert_eq!(run_args(&flag_last).1, expected);
        // Without a FEN: the start position. The hand-crafted lines are
        // those of a plain `eval`; the network's are the file's, not those
        // of the network that comes with the engine.
        let (_, out, _) = run_args(&["eval", "--net", path]);
        let (_, plain, _) = run_args(&["eval"]);
        let seven = |text: &str| text.lines().take(7).map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(seven(&out), seven(&plain));
        assert_eq!(out.lines().count(), 10);
        assert_eq!(plain.lines().count(), 10);
        assert_ne!(out, plain);
    }

    #[test]
    fn eval_refuses_a_bad_net_and_a_flag_without_a_file() {
        use crate::eval::nnue::testing::NetFile;
        let text = NetFile::new("cli-eval-bad", b"not a net");
        let path = text.path().to_str().unwrap();
        let (status, out, err) = run_args(&["eval", "--net", path]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert_eq!(
            err,
            format!("eval: {path}: 9 bytes is too short for a net file (the header is 44)\n")
        );
        let (status, out, err) = run_args(&["eval", "--net", "no/such/net.nnue"]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert!(err.starts_with("eval: no/such/net.nnue: cannot read the file ("));
        for (args, problem) in [
            (&["eval", "--net"][..], "eval: --net needs a file\n"),
            (
                &["eval", "--net", "a", "--net", "b"],
                "eval: --net is given twice\n",
            ),
        ] {
            let (status, out, err) = run_args(args);
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            assert!(err.starts_with(problem), "{err}");
            assert!(err.contains("Usage:"));
        }
    }

    #[test]
    fn eval_rejects_a_bad_fen() {
        let (status, out, err) = run_args(&["eval", "not", "a", "fen"]);
        assert_eq!(status, EXIT_USAGE);
        assert!(out.is_empty());
        assert!(err.contains("eval: invalid FEN"));
    }

    #[test]
    fn search_prints_a_line_per_depth_then_the_best_move() {
        let (status, out, err) = run_args(&["search", "3"]);
        assert_eq!(status, EXIT_OK);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 4);
        for (line, depth) in lines[..3].iter().zip(1..) {
            assert!(
                line.starts_with(&format!("depth {depth} score cp ")),
                "{line}"
            );
            assert!(line.contains(" nodes ") && line.contains(" pv "), "{line}");
        }
        // With the network that comes with the engine (40 with the
        // hand-crafted evaluation, until the first net was accepted).
        assert_eq!(lines[0], "depth 1 score cp 27 nodes 21 pv d2d4");
        assert!(lines[3].starts_with("bestmove "));
        // The best move is the first move of the last line's variation.
        let best = lines[3].trim_start_matches("bestmove ");
        assert!(lines[2].contains(&format!(" pv {best}")));
        assert!(err.contains("nodes per second"));
        // The same command gives the same output: nothing depends on time.
        assert_eq!(run_args(&["search", "3"]).1, out);
    }

    /// `--stats` adds the statistics after the best move and changes
    /// nothing before it; it may stand anywhere after the command.
    #[test]
    fn search_with_stats_adds_the_statistics() {
        let (_, plain, _) = run_args(&["search", "3"]);
        let (status, out, err) = run_args(&["search", "3", "--stats"]);
        assert_eq!(status, EXIT_OK);
        assert!(err.starts_with("time: "));
        let added = out.strip_prefix(plain.as_str()).unwrap();
        let lines: Vec<&str> = added.lines().collect();
        assert_eq!(lines.len(), 6, "{added}");
        assert_eq!(lines[0], "stats depth 1 nodes 21");
        assert_eq!(lines[1], "stats depth 2 nodes 116 ebf 5.52");
        assert_eq!(lines[2], "stats depth 3 nodes 570 ebf 4.91");
        assert!(lines[3].starts_with("stats cutoffs "), "{added}");
        assert!(lines[4].starts_with("stats qnodes "), "{added}");
        assert!(lines[4].contains(" of 707 ("), "{added}");
        assert!(lines[5].starts_with("stats table probes "), "{added}");
        // The same on every run, and wherever the flag stands.
        assert_eq!(run_args(&["search", "--stats", "3"]).1, out);
        let kiwipete = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        let (_, first, _) = run_args(&["search", "2", "--stats", kiwipete]);
        let (_, last, _) = run_args(&["search", "2", kiwipete, "--stats"]);
        assert_eq!(first, last);
        assert!(first.contains("\nstats depth 2 nodes "));
    }

    #[test]
    fn search_reports_mates_in_moves() {
        let (_, out, _) = run_args(&["search", "5", "7k/8/8/8/8/8/R7/1R4K1 w - - 0 1"]);
        let lines: Vec<&str> = out.lines().collect();
        // Mate in two is proven at depth 3, and the search stops there.
        assert_eq!(lines.len(), 4);
        assert!(
            lines[2].starts_with("depth 3 score mate 2 nodes "),
            "{}",
            lines[2]
        );
        assert!(lines[3] == "bestmove b1b7" || lines[3] == "bestmove a2a7");

        let (_, lost, _) = run_args(&["search", "4", "7k/1R6/8/8/8/8/R7/6K1 b - - 0 1"]);
        assert!(lost.contains("score mate -1 "), "{lost}");
        assert!(lost.ends_with("bestmove h8g8\n"));
    }

    #[test]
    fn search_with_no_legal_move() {
        let (status, out, _) = run_args(&["search", "3", "R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1"]);
        assert_eq!(status, EXIT_OK);
        assert_eq!(out, "depth 1 score mate 0 nodes 1\nbestmove (none)\n");
        let (_, stale, _) = run_args(&["search", "3", "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1"]);
        assert_eq!(stale, "depth 1 score cp 0 nodes 1\nbestmove (none)\n");
    }

    #[test]
    fn search_rejects_bad_input() {
        for args in [
            &["search"][..],
            &["search", "0"],
            &["search", "deep"],
            &["search", "129"],
        ] {
            let (status, out, err) = run_args(args);
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            assert!(err.contains("expected a depth from 1 to 128"));
        }
        let (status, _, err) = run_args(&["search", "2", "not", "a", "fen"]);
        assert_eq!(status, EXIT_USAGE);
        assert!(err.contains("search: invalid FEN"));
    }

    /// A file for the `suite` tests, in the system's temporary directory
    /// under a name of this process, removed when dropped.
    struct SuiteFile(std::path::PathBuf);

    impl SuiteFile {
        fn new(name: &str, bytes: &[u8]) -> SuiteFile {
            let file = format!("vyvrael-{}-{name}.epd", std::process::id());
            let path = std::env::temp_dir().join(file);
            std::fs::write(&path, bytes).unwrap();
            SuiteFile(path)
        }

        fn path(&self) -> &str {
            self.0.to_str().unwrap()
        }
    }

    impl Drop for SuiteFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn suite_runs_a_file_and_reports() {
        // A byte that is not UTF-8 in a comment does not stop the file.
        let file = SuiteFile::new(
            "runs",
            b"# by \xe9douard\n6k1/5ppp/8/8/8/8/8/R5K1 w - - bm Ra8+; id \"back rank\";\n\
              4k3/8/8/3q4/8/8/8/3RK3 w - - bm Rd2;\nnot a record\n",
        );
        let (status, out, err) = run_args(&["suite", file.path(), "--depth", "2"]);
        assert_eq!(status, EXIT_OK);
        assert_eq!(
            out,
            "2 back rank: solved, played a1a8 (bm Ra8+)\n\
             3: failed, played d1d5 (bm Rd2)\n\
             4: skipped, fewer than the four fields of a position\n\
             solved 1 of 2 positions (1 line skipped)\n"
        );
        assert!(
            err.starts_with("time: ") && err.trim_end().ends_with(" nodes"),
            "{err}"
        );
        // With --repair, anywhere, the same lines and a count of repairs.
        for args in [
            ["suite", file.path(), "--depth", "2", "--repair"],
            ["suite", "--repair", file.path(), "--depth", "2"],
        ] {
            let (status, repaired, _) = run_args(&args);
            assert_eq!(status, EXIT_OK, "{args:?}");
            assert_eq!(
                repaired,
                out.replace("(1 line skipped)", "(1 line skipped, 0 repaired)"),
                "{args:?}"
            );
        }
        // The limit may come first, and the other limits work.
        assert_eq!(run_args(&["suite", "--depth", "2", file.path()]).1, out);
        for limit in [["--nodes", "200"], ["--movetime", "0"]] {
            let (status, out, _) = run_args(&["suite", file.path(), limit[0], limit[1]]);
            assert_eq!(status, EXIT_OK, "{limit:?}");
            assert!(
                out.ends_with("positions (1 line skipped)\n"),
                "{limit:?}: {out}"
            );
        }
    }

    #[test]
    fn suite_rejects_bad_input() {
        let file = SuiteFile::new("rejects", b"");
        let path = file.path();
        for args in [
            &["suite"][..],
            &["suite", path],
            &["suite", path, "--depth"],
            &["suite", path, "--depth", "0"],
            &["suite", path, "--depth", "129"],
            &["suite", path, "--depth", "deep"],
            &["suite", path, "--nodes", "0"],
            &["suite", path, "--movetime", "-5"],
            &["suite", path, "--time", "5"],
            &["suite", "--depth", "2", "--nodes"],
            &["suite", path, "--depth", "2", "--nodes", "5"],
            &["suite", path, "--depth", "2", "--repair", "--repair"],
            &["suite", "--repair"],
        ] {
            let (status, out, err) = run_args(args);
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            assert!(
                err.starts_with("suite: expected a file and one of --depth"),
                "{err}"
            );
        }
        // A file that is not there is not a usage error.
        let (status, out, err) = run_args(&["suite", "no/such/file.epd", "--depth", "1"]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert!(
            err.starts_with("suite: cannot read no/such/file.epd: "),
            "{err}"
        );
        assert!(!err.contains("Usage:"));
    }

    /// The bench prints one line, `<nodes> nodes <nps> nps`, and the same
    /// node count every time. A shallow depth keeps the test quick.
    #[test]
    fn bench_prints_nodes_and_speed_the_same_every_run() {
        let (status, first, err) = run_args(&["bench", "2"]);
        assert_eq!(status, EXIT_OK);
        assert!(err.is_empty());
        let words: Vec<&str> = first.split_whitespace().collect();
        assert_eq!(words.len(), 4, "{first}");
        assert_eq!((words[1], words[3]), ("nodes", "nps"));
        assert!(words[0].parse::<u64>().unwrap() > 0);
        assert!(words[2].parse::<u64>().is_ok());
        assert!(first.ends_with(" nps\n"));
        let (_, second, _) = run_args(&["bench", "2"]);
        assert_eq!(second.split_whitespace().next(), Some(words[0]));
    }

    /// `bench <depth> <threads> <hash>`, the form other engines use. The
    /// threads change nothing; the hash size is the table's, and the
    /// default size gives the count of the bench without arguments.
    #[test]
    fn bench_accepts_threads_and_a_hash_size() {
        let nodes = |args: &[&str]| {
            let (status, out, err) = run_args(args);
            assert_eq!(status, EXIT_OK, "{args:?}");
            assert!(err.is_empty(), "{args:?}");
            assert_eq!(out.split_whitespace().count(), 4, "{args:?}");
            out.split_whitespace().next().unwrap().to_owned()
        };
        let plain = nodes(&["bench", "2"]);
        assert_eq!(nodes(&["bench", "2", "1"]), plain);
        assert_eq!(nodes(&["bench", "2", "1", "16"]), plain);
        // Other sizes run; their counts are their own.
        for size in ["1", "2", "64"] {
            assert!(nodes(&["bench", "2", "1", size]).parse::<u64>().unwrap() > 0);
        }
    }

    /// The bench with a network: the stand-in net gives a count of its own,
    /// the same on every run and for the same net read from a file.
    #[test]
    fn bench_with_a_network_counts_that_networks_nodes() {
        use crate::eval::nnue::testing::NetFile;
        let nodes = |args: &[&str]| {
            let (status, out, err) = run_args(args);
            assert_eq!((status, err.as_str()), (EXIT_OK, ""), "{args:?}");
            let words: Vec<&str> = out.trim_end().split(' ').collect();
            assert_eq!((words.len(), words[1], words[3]), (4, "nodes", "nps"));
            words[0].parse::<u64>().unwrap()
        };
        let plain = nodes(&["bench", "2"]);
        let random = nodes(&["bench", "2", "--random-net", "16"]);
        assert_ne!(random, plain);
        assert_eq!(nodes(&["bench", "--random-net", "16", "2"]), random);
        assert_eq!(
            nodes(&["bench", "2", "1", "16", "--random-net", "16"]),
            random
        );
        assert_ne!(nodes(&["bench", "2", "--random-net", "8"]), random);
        let file = NetFile::new("cli-bench", &random_net(16).to_bytes());
        let path = file.path().to_str().unwrap();
        assert_eq!(nodes(&["bench", "2", "--net", path]), random);
        // Without a flag, the network that comes with the engine; with
        // --hand-crafted, the hand-crafted evaluation.
        let count = |evaluator: &dyn crate::eval::Evaluator| {
            bench_with(evaluator, 2, HASH_DEFAULT).unwrap().nodes
        };
        assert_eq!(plain, count(embedded().as_ref()));
        let hand_crafted = nodes(&["bench", "2", "--hand-crafted"]);
        assert_eq!(hand_crafted, count(&HandCrafted));
        assert_ne!(hand_crafted, plain);
        assert_eq!(
            nodes(&["bench", "--hand-crafted", "2", "1", "16"]),
            hand_crafted
        );
    }

    #[test]
    fn bench_rejects_a_bad_network() {
        let (status, out, err) = run_args(&["bench", "2", "--net", "no/such/net.nnue"]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert!(err.starts_with("bench: no/such/net.nnue: cannot read the file ("));
        for (args, problem) in [
            (&["bench", "--net"][..], "bench: --net needs a file\n"),
            (
                &["bench", "--random-net"],
                "bench: --random-net needs a number of hidden units\n",
            ),
            (
                &["bench", "--net", "a", "--random-net", "16"],
                "bench: --net and --random-net cannot be combined\n",
            ),
            (
                &["bench", "--random-net", "8", "--random-net", "16"],
                "bench: --random-net is given twice\n",
            ),
            (
                &["bench", "--hand-crafted", "--hand-crafted"],
                "bench: --hand-crafted is given twice\n",
            ),
            (
                &["bench", "--hand-crafted", "--net", "a"],
                "bench: --hand-crafted cannot be combined with a network\n",
            ),
            (
                &["bench", "--random-net", "16", "--hand-crafted"],
                "bench: --hand-crafted cannot be combined with a network\n",
            ),
            (
                &["bench", "--random-net", "0"],
                "bench: --random-net: expected a whole number from 1 to 2048, got `0`\n",
            ),
            (
                &["bench", "--random-net", "2049"],
                "bench: --random-net: expected a whole number from 1 to 2048, got `2049`\n",
            ),
            (
                &["bench", "--random-net", "wide"],
                "bench: --random-net: expected a whole number from 1 to 2048, got `wide`\n",
            ),
        ] {
            let (status, out, err) = run_args(args);
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            assert!(err.starts_with(problem), "{err}");
            assert!(err.contains("Usage:"));
        }
    }

    #[test]
    fn bench_rejects_bad_input() {
        for args in [
            &["bench", "0"][..],
            &["bench", "deep"],
            &["bench", "129"],
            // More than the one thread there is, or none.
            &["bench", "2", "3"],
            &["bench", "2", "0"],
            &["bench", "2", "many"],
            // A hash size outside the range of the option `Hash`.
            &["bench", "2", "1", "0"],
            &["bench", "2", "1", "65537"],
            &["bench", "2", "1", "big"],
            // A bad depth is not excused by what follows it.
            &["bench", "0", "1", "16"],
            // A fourth number.
            &["bench", "2", "1", "16", "4"],
        ] {
            let (status, out, err) = run_args(args);
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            assert!(err.contains(
                "bench: expected up to three numbers: a depth from 1 to 128, threads (1 only) and a hash size from 1 to 65536"
            ));
        }
    }

    #[test]
    fn perft_rejects_bad_input() {
        for args in [&["perft"][..], &["perft", "deep"], &["perft", "-1"]] {
            let (status, out, err) = run_args(args);
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            assert!(err.contains("expected a depth"));
        }
        let (status, out, err) = run_args(&["perft", "1", "not", "a", "fen"]);
        assert_eq!(status, EXIT_USAGE);
        assert!(out.is_empty());
        assert!(err.contains("invalid FEN"));
    }
}
