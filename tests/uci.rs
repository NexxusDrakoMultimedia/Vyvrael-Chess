// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The UCI interface, tested on the real binary over real pipes.
//!
//! The unit tests in `src/uci/` cover the protocol in detail on an engine
//! object. These tests check what only a separate process can show: that
//! the binary starts the loop when it has no arguments, that every line
//! reaches the other side of the pipe as soon as it is written, that the
//! engine answers while it is thinking, and that the process ends when it
//! should.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use vyvrael::board::Position;
use vyvrael::eval::{HandCrafted, default_evaluator};
use vyvrael::movegen::find_legal_move;
use vyvrael::search::{Limits, Search, TranspositionTable};
use vyvrael::uci::HASH_DEFAULT;

/// A running engine process and both ends of its pipes.
struct Engine {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl Engine {
    fn start() -> Engine {
        let mut child = Command::new(env!("CARGO_BIN_EXE_vyvrael"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the engine binary starts");
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Engine {
            child,
            stdin,
            stdout,
        }
    }

    fn send(&mut self, line: &str) {
        self.send_bytes(line.as_bytes());
    }

    /// Sends a line that need not be text.
    fn send_bytes(&mut self, line: &[u8]) {
        let stdin = self.stdin.as_mut().expect("input is still open");
        stdin.write_all(line).unwrap();
        stdin.write_all(b"\n").unwrap();
        stdin.flush().unwrap();
    }

    /// Reads one line. Blocks until the engine writes one, which is the
    /// point: an engine that did not flush would hang the test here.
    fn line(&mut self) -> String {
        let mut line = String::new();
        let read = self.stdout.read_line(&mut line).unwrap();
        assert!(read > 0, "the engine closed its output");
        line.trim_end_matches(['\r', '\n']).to_string()
    }

    /// Reads lines up to and including the first that starts with `prefix`
    /// and returns them all.
    fn lines_until(&mut self, prefix: &str) -> Vec<String> {
        let mut lines = Vec::new();
        loop {
            let line = self.line();
            let found = line.starts_with(prefix);
            lines.push(line);
            if found {
                return lines;
            }
        }
    }

    /// Closes the engine's input and waits for it to end. Returns whether
    /// it ended successfully, what was left on its output, and its stderr.
    fn finish(mut self) -> (bool, Vec<String>, String) {
        drop(self.stdin.take());
        let rest: Vec<String> = (&mut self.stdout).lines().map(Result::unwrap).collect();
        let output = self.child.wait_with_output().unwrap();
        (
            output.status.success(),
            rest,
            String::from_utf8(output.stderr).unwrap(),
        )
    }
}

#[test]
fn a_whole_conversation() {
    let mut engine = Engine::start();
    engine.send("uci");
    let hello = engine.lines_until("uciok");
    // The name is sent in UTF-8, with its ligature.
    assert_eq!(
        hello[0],
        format!("id name Vyvræl {}", env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(hello[1], "id author Nexxus Drako Multimedia");
    assert_eq!(
        hello
            .iter()
            .filter(|line| line.starts_with("option name "))
            .count(),
        // A build for tuning has seventeen more.
        if cfg!(feature = "tune") { 33 } else { 16 }
    );
    assert!(hello.contains(&"option name Variety type spin default 0 min 0 max 100".to_string()));
    assert!(
        hello.contains(&"option name Seed type spin default 0 min 0 max 2147483647".to_string())
    );
    assert!(hello.contains(&"option name UseNNUE type check default true".to_string()));

    engine.send("isready");
    assert_eq!(engine.line(), "readyok");

    engine.send("ucinewgame");
    engine.send("position startpos moves e2e4 e7e5");
    engine.send("go depth 3");
    let mut search = engine.lines_until("bestmove");
    // A new game takes a new seed for strength-affecting randomness and
    // says which, so that the game can be replayed.
    let seed = search.remove(0);
    assert!(
        seed.starts_with("info string rng seed ") && seed.ends_with(" (system entropy)"),
        "{seed}"
    );

    // The same search, made directly through the library.
    let mut pos = Position::startpos();
    for text in ["e2e4", "e7e5"] {
        let mv = find_legal_move(&pos, text).unwrap();
        let _undo = pos.make_move(mv);
    }
    // With an empty table of the default size, as the engine has for the
    // first search of a game.
    let mut table = TranspositionTable::new(HASH_DEFAULT).unwrap();
    // With the engine's default evaluator: the network that comes with it.
    let evaluator = default_evaluator();
    let mut direct = Search::new(evaluator.as_ref())
        .with_limits(Limits::depth(3))
        .with_table(&mut table);
    let outcome = direct.iterate(&pos, &mut |_| {});
    assert_eq!(search.len(), 4, "{search:?}");
    assert!(search[2].contains(&format!(" nodes {} ", direct.nodes())));
    assert_eq!(
        search[3],
        format!("bestmove {}", outcome.best_move.unwrap())
    );

    // With `UseNNUE` off the binary plays the hand-crafted search, which
    // is another search of this position.
    let mut table = TranspositionTable::new(HASH_DEFAULT).unwrap();
    let mut hand_crafted = Search::new(&HandCrafted)
        .with_limits(Limits::depth(3))
        .with_table(&mut table);
    let outcome = hand_crafted.iterate(&pos, &mut |_| {});
    assert_ne!(hand_crafted.nodes(), direct.nodes());
    engine.send("setoption name UseNNUE value false");
    engine.send("ucinewgame");
    engine.send("position startpos moves e2e4 e7e5");
    engine.send("go depth 3");
    let mut search = engine.lines_until("bestmove");
    assert!(search.remove(0).starts_with("info string rng seed "));
    assert_eq!(search.len(), 4, "{search:?}");
    assert!(search[2].contains(&format!(" nodes {} ", hand_crafted.nodes())));
    assert_eq!(
        search[3],
        format!("bestmove {}", outcome.best_move.unwrap())
    );

    engine.send("quit");
    let (ok, rest, stderr) = engine.finish();
    assert!(ok);
    assert!(rest.is_empty(), "nothing after quit: {rest:?}");
    assert!(stderr.is_empty(), "nothing on stderr: {stderr}");
}

#[test]
fn it_answers_while_thinking_and_stops_when_told() {
    let mut engine = Engine::start();
    engine
        .send("position fen r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1");
    engine.send("go infinite");
    // The first depth arrives while the search goes on.
    assert!(engine.line().starts_with("info depth 1 "));
    engine.send("isready");
    let seen = engine.lines_until("readyok");
    assert!(
        seen.iter().all(|line| !line.starts_with("bestmove")),
        "an infinite search does not answer by itself: {seen:?}"
    );

    let stopping = Instant::now();
    engine.send("stop");
    let last = engine.lines_until("bestmove").pop().unwrap();
    assert!(stopping.elapsed() < Duration::from_secs(5));
    assert_ne!(last, "bestmove 0000");

    // It is ready for the next command, and `quit` ends the process.
    engine.send("isready");
    assert_eq!(engine.line(), "readyok");
    engine.send("quit");
    assert!(engine.finish().0);
}

#[test]
fn quit_ends_a_running_search() {
    let mut engine = Engine::start();
    engine.send("go infinite");
    assert!(engine.line().starts_with("info depth 1 "));
    let quitting = Instant::now();
    engine.send("quit");
    let (ok, rest, _) = engine.finish();
    assert!(ok);
    assert!(quitting.elapsed() < Duration::from_secs(5));
    assert!(rest.last().unwrap().starts_with("bestmove "), "{rest:?}");
}

#[test]
fn the_end_of_input_lets_the_search_finish() {
    // What `printf 'go depth 3\n' | vyvrael` does: no `quit`, the input
    // simply ends.
    let mut engine = Engine::start();
    engine.send("go depth 3");
    let (ok, rest, stderr) = engine.finish();
    assert!(ok);
    assert_eq!(rest.len(), 4, "three depths and the move: {rest:?}");
    assert!(rest[2].starts_with("info depth 3 "));
    assert!(rest[3].starts_with("bestmove "));
    assert!(stderr.is_empty());
}

#[test]
fn bad_input_is_survived() {
    let mut engine = Engine::start();
    for line in [
        "",
        "hello",
        "position",
        "position fen not a fen at all",
        "position startpos moves e2e5",
        "position startpos moves e2e4 e2e4",
        "setoption name Hash value -5",
        "setoption name NoSuchOption value 1",
        "setoption",
    ] {
        engine.send(line);
    }
    // Not even text: bytes that are not UTF-8, as a line of their own and
    // inside a command.
    engine.send_bytes(b"\xff\xfe\x00 noise");
    engine.send_bytes(b"setoption name Hash value caf\xe9");
    engine.send("go depth banana wtime x");
    engine.send("stop");
    // `go depth banana wtime x` has no usable limit, so it is an infinite
    // search, and `stop` ended it. Everything before it was refused.
    let lines = engine.lines_until("bestmove");
    let refusals = lines
        .iter()
        .filter(|line| line.starts_with("info string "))
        .count();
    assert_eq!(refusals, 10, "{lines:?}");
    // The refused `position` commands left the start position in place.
    let best = lines.last().unwrap().strip_prefix("bestmove ").unwrap();
    assert!(find_legal_move(&Position::startpos(), best).is_some());

    // Still alive and well.
    engine.send("isready");
    assert_eq!(engine.line(), "readyok");
    engine.send("quit");
    let (ok, _, stderr) = engine.finish();
    assert!(ok);
    assert!(stderr.is_empty(), "{stderr}");
}

/// `go searchmoves` over the real pipes: the answer is one of the moves
/// named, and a word that is no legal move is reported.
#[test]
fn searchmoves_restricts_the_answer() {
    let mut engine = Engine::start();
    engine.send("position startpos moves e2e4");
    engine.send("go depth 3 searchmoves a7a6 e2e4 h7h5");
    let lines = engine.lines_until("bestmove");
    assert_eq!(
        lines[0],
        "info string go: searchmoves: e2e4 is not a legal move here; left out"
    );
    let best = lines.last().unwrap().strip_prefix("bestmove ").unwrap();
    assert!(["a7a6", "h7h5"].contains(&best), "{lines:?}");
    // Without the restriction it plays something else.
    engine.send("go depth 3");
    let free = engine.lines_until("bestmove").pop().unwrap();
    assert!(
        !["bestmove a7a6", "bestmove h7h5"].contains(&free.as_str()),
        "{free}"
    );
    engine.send("quit");
    assert!(engine.finish().0);
}

/// `go mate` answers by itself as soon as it has the mate, with nothing
/// else to end the search; where there is no such mate, another limit or
/// `stop` ends it.
#[test]
fn go_mate_answers_when_the_mate_is_found() {
    let mut engine = Engine::start();
    engine.send("position fen 7k/8/8/8/8/8/R7/1R4K1 w - - 0 1");
    engine.send("go mate 2");
    let lines = engine.lines_until("bestmove");
    let shown = &lines[lines.len() - 2];
    assert!(shown.contains(" score mate 2 "), "{lines:?}");
    assert_ne!(lines.last().unwrap(), "bestmove 0000");
    // There is no mate in one: the search ends on the mate in two it
    // proves, or on the move time.
    let started = Instant::now();
    engine.send("go mate 1 movetime 300");
    let lines = engine.lines_until("bestmove");
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(lines.iter().all(|line| !line.contains(" score mate 1 ")));
    // No mate at all, and no other limit: it searches until `stop`.
    engine.send("position startpos");
    engine.send("go mate 3");
    assert!(engine.line().starts_with("info depth 1 "));
    engine.send("isready");
    let seen = engine.lines_until("readyok");
    assert!(
        seen.iter().all(|line| !line.starts_with("bestmove")),
        "{seen:?}"
    );
    engine.send("stop");
    assert!(
        engine
            .lines_until("bestmove")
            .pop()
            .unwrap()
            .starts_with("bestmove ")
    );
    engine.send("quit");
    assert!(engine.finish().0);
}

/// The answer of a `bestmove` line, checked to be legal in `pos`.
fn legal_answer(line: &str, pos: &Position) -> String {
    let best = line.strip_prefix("bestmove ").expect("a bestmove line");
    let best = best.split(' ').next().unwrap();
    assert!(find_legal_move(pos, best).is_some(), "{line}");
    best.to_string()
}

/// A ponder hit as a GUI plays it: `go ponder` with the clocks, no answer
/// while the engine thinks on the opponent's time, however far past its
/// own time it gets, then `ponderhit` and a legal answer in time.
#[test]
fn a_ponder_hit_is_answered_on_the_clock() {
    let mut engine = Engine::start();
    engine.send("position startpos moves e2e4 e7e5");
    // A millisecond a move: a plain `go` would answer after the first depth.
    engine.send("go ponder movetime 1");
    let lines = engine.lines_until("info depth 6 ");
    assert!(lines.iter().all(|line| !line.starts_with("bestmove")));
    engine.send("isready");
    let seen = engine.lines_until("readyok");
    assert!(
        seen.iter().all(|line| !line.starts_with("bestmove")),
        "{seen:?}"
    );
    let hit = Instant::now();
    engine.send("ponderhit");
    let answer = engine.lines_until("bestmove").pop().unwrap();
    assert!(hit.elapsed() < Duration::from_secs(5));
    let mut pos = Position::startpos();
    for mv in ["e2e4", "e7e5"] {
        let _undo = pos.make_move(find_legal_move(&pos, mv).unwrap());
    }
    legal_answer(&answer, &pos);
    engine.send("isready");
    assert_eq!(engine.line(), "readyok");
    engine.send("quit");
    assert!(engine.finish().0);
}

/// A ponder miss as a GUI plays it: `stop` (one answer, which the GUI
/// throws away), then the position actually reached and a new `go`.
#[test]
fn a_ponder_miss_is_stop_then_a_new_search() {
    let mut engine = Engine::start();
    engine.send("position startpos moves e2e4 e7e5");
    engine.send("go ponder wtime 60000 btime 60000");
    assert!(engine.line().starts_with("info depth 1 "));
    engine.send("stop");
    engine.lines_until("bestmove");
    engine.send("position startpos moves e2e4 c7c5");
    engine.send("go depth 3");
    let lines = engine.lines_until("bestmove");
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.starts_with("bestmove"))
            .count(),
        1
    );
    let mut pos = Position::startpos();
    for mv in ["e2e4", "c7c5"] {
        let _undo = pos.make_move(find_legal_move(&pos, mv).unwrap());
    }
    legal_answer(lines.last().unwrap(), &pos);
    engine.send("isready");
    assert_eq!(engine.line(), "readyok");
    engine.send("quit");
    assert!(engine.finish().0);
}

#[test]
fn with_arguments_it_is_not_a_uci_engine() {
    let output = Command::new(env!("CARGO_BIN_EXE_vyvrael"))
        .args(["perft", "1"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "nodes: 20"
    );
}
