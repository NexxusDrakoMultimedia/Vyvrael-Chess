// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The engine as the protocol sees it: a position, a search that may be
//! running, and the loop that reads commands and answers them.
//!
//! Two threads take part. The one that calls [`Engine::handle`] reads the
//! GUI's commands; `go` starts the search on a second thread, so that
//! `stop`, `ponderhit`, `isready` and `quit` are answered while the engine
//! thinks. They share the output (one line at a time, flushed), the
//! transposition table, a flag that ends the search, a flag that holds its
//! answer (`hold`) and, for a ponder search, the deadlines `ponderhit`
//! sets.

use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::{
    Button, Command, GoParams, HASH_DEFAULT, Options, bestmove_line, bestmove_ponder_line,
    info_line, limits_for, parse,
};
use crate::attacks::rook_attacks;
use crate::board::{Bitboard, Color, Move, Position, Square};
use crate::eval::nnue::{Network, Nnue, embedded};
use crate::eval::{self, Evaluator, HandCrafted};
use crate::movegen::{find_legal_move, legal_moves};
use crate::rng::{Rng, entropy_seed, stream};
use crate::search::{
    DeadlineCell, Limits, Outcome, Report, Search, Tablebases, TranspositionTable, Weakening,
    split_deadline, split_limits, stats_lines, varied_move, variety_applies, weakened_move,
};
use crate::syzygy::{Ranked, Tables};
use crate::{ENGINE_AUTHOR, ENGINE_NAME, ENGINE_VERSION};

/// Where protocol output goes, shared by the command thread and the search
/// thread.
type Output = Arc<Mutex<Box<dyn Write + Send>>>;

/// Stack for the search thread. The search recurses once per ply and keeps
/// a move list in every frame; this leaves a wide margin at the deepest
/// line it can reach.
const SEARCH_STACK_BYTES: usize = 16 * 1024 * 1024;

/// Writes one line and flushes it, as the protocol requires.
///
/// A write that fails means the GUI has gone away. There is nobody left to
/// tell, so the failure is ignored; the loop ends when its input closes.
fn send(out: &Output, line: &str) {
    let mut out = out.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// Sends `lines` as `info string` lines under one lock, so that they
/// arrive together whatever the other thread is sending.
fn send_block(out: &Output, lines: &[String]) {
    let mut out = out.lock().unwrap_or_else(PoisonError::into_inner);
    for line in lines {
        let _ = writeln!(out, "info string {line}");
    }
    let _ = out.flush();
}

/// What `ponderhit` needs to give a running ponder search its clock: the
/// `go ponder` it was started by and the deadlines it reads.
struct Pondering {
    /// The parameters of the `go ponder`, clocks included.
    params: GoParams,
    /// The side to move in the position pondered on.
    side: Color,
    /// `Move Overhead` as it was at the `go ponder`.
    overhead: Duration,
    /// Whether `Variety` applies, which gives the ordinary search part of
    /// the time and its checks the rest.
    varying: bool,
    /// The ordinary (full-strength) search's deadline: two thirds of the
    /// time when `varying`, else the whole of it.
    search: Arc<DeadlineCell>,
    /// The deadline of the checks of a varied move, and of a weakened
    /// search: the whole of the time.
    checks: Arc<DeadlineCell>,
}

/// A UCI engine: feed it lines with [`Engine::handle`].
pub struct Engine {
    out: Output,
    /// The position the next `go` searches.
    position: Position,
    /// Hashes of the positions the game went through before `position`,
    /// oldest first, for seeing repetitions.
    history: Vec<u64>,
    /// Raised to end the running search.
    stop: Arc<AtomicBool>,
    /// While raised, the search thread holds its `bestmove` back after the
    /// search ends, until `stop`. Shared, so that the command thread can
    /// release it while the search runs.
    hold: Arc<AtomicBool>,
    /// The running ponder search, until `ponderhit` gives it its clock or
    /// it ends.
    pondering: Option<Pondering>,
    /// The search thread, if a `go` has been given. It may have finished.
    worker: Option<JoinHandle<()>>,
    /// Whether the running search may never end by itself: it reports only
    /// when told to stop (`go infinite`, or `go ponder` until `ponderhit`),
    /// or when it has found the mate it was sent for and nothing else
    /// limits it. [`Engine::wait`] stops such a search.
    until_stopped: bool,
    /// The values of the UCI options.
    options: Options,
    /// The transposition table, kept from one search of a game to the
    /// next. The search thread holds it for as long as a full-strength
    /// search runs.
    table: Arc<Mutex<TranspositionTable>>,
    /// The size the table was made with, in MiB: the option `Hash` as it
    /// was when a search last started.
    table_mb: u32,
    /// Whether `Clear Hash` was pressed, or a tablebase option changed,
    /// since the last search started: the table is emptied before the next
    /// one.
    clear_table: bool,
    /// The seed of strength-affecting randomness: the option `Seed`, or
    /// one from system entropy while `Seed` is 0.
    seed: u32,
    /// The generator of strength-affecting randomness, started from `seed`.
    /// It stays on the command thread: each weakened search, and each varied
    /// choice when `Variety` applies, is given a generator of its own,
    /// seeded from this one.
    rng: Rng,
    /// The network `EvalFile` loaded, if any; without one the network
    /// that comes with the engine is the one in use. A search takes a
    /// share of the network in use when it starts, with `UseNNUE` on, so
    /// a running search keeps the network it started with.
    network: Option<Arc<Nnue>>,
    /// The endgame tablebases `SyzygyPath` opened, if any.
    tables: Option<Arc<Tables>>,
}

impl Engine {
    /// Creates an engine at the start position that writes protocol output
    /// to `out`.
    #[must_use]
    pub fn new(out: Box<dyn Write + Send>) -> Engine {
        // `Seed` is 0 by default, so the seed comes from system entropy.
        // This is the one permitted use of it.
        let seed = entropy_seed();
        Engine {
            out: Arc::new(Mutex::new(out)),
            position: Position::startpos(),
            history: Vec::new(),
            stop: Arc::new(AtomicBool::new(false)),
            hold: Arc::new(AtomicBool::new(false)),
            pondering: None,
            worker: None,
            until_stopped: false,
            options: Options::default(),
            // If even the default size cannot be had, a table of one slot
            // still lets the engine play.
            table: Arc::new(Mutex::new(
                TranspositionTable::new(HASH_DEFAULT)
                    .or_else(|| TranspositionTable::new(0))
                    .expect("memory for a table of one slot"),
            )),
            table_mb: HASH_DEFAULT,
            clear_table: false,
            seed,
            rng: Rng::stream(seed, stream::STRENGTH),
            network: None,
            tables: None,
        }
    }

    /// The seed strength-affecting randomness currently starts from.
    #[must_use]
    pub const fn rng_seed(&self) -> u32 {
        self.seed
    }

    /// Says which seed is in use, so that a run can be replayed: give the
    /// number as `Seed`.
    fn log_seed(&self) {
        let source = if self.options.seed == 0 {
            "system entropy"
        } else {
            "Seed"
        };
        self.say(&format!("info string rng seed {} ({source})", self.seed));
    }

    /// Chooses the seed again after `Seed` may have changed from
    /// `previous`, and logs it if it did.
    fn reseed(&mut self, previous: u32) {
        let seed = match (self.options.seed, previous) {
            // Still 0: keep the entropy seed this game already has, so that
            // setting another option does not reseed in the middle of it.
            (0, 0) => self.seed,
            // Just set back to 0: a fresh seed, not the one a user chose.
            (0, _) => entropy_seed(),
            // A seed was given: use it.
            (given, _) => given,
        };
        if seed != self.seed || (previous == 0) != (self.options.seed == 0) {
            self.seed = seed;
            self.rng = Rng::stream(seed, stream::STRENGTH);
            self.log_seed();
        }
    }

    /// Acts on `EvalFile` after an option was set, given its value
    /// `before` it.
    ///
    /// An `EvalFile` other than the one `before` is loaded at once (the
    /// same value again reads nothing): if it cannot be, the reason is
    /// said, the option gets its old value back and the network in use
    /// before stays. An empty `EvalFile` drops the file's network, and
    /// the network that comes with the engine is in use again.
    fn choose_evaluation(&mut self, before: String) {
        let file = before;
        let changed = self.options.eval_file != file;
        if changed && self.options.eval_file.is_empty() {
            self.network = None;
        } else if changed {
            let path = self.options.eval_file.clone();
            match Network::from_file(std::path::Path::new(&path)) {
                Ok(net) => {
                    self.say(&format!(
                        "info string EvalFile: loaded {path} ({} hidden units)",
                        net.hidden()
                    ));
                    self.network = Some(Arc::new(Nnue::new(net)));
                }
                Err(problem) => {
                    self.say(&format!(
                        "info string EvalFile: {path}: {problem}; the evaluation is unchanged"
                    ));
                    self.options.eval_file = file;
                }
            }
        }
    }

    /// Acts on the tablebase options after an option was set, given their
    /// values `before` it.
    ///
    /// A new `SyzygyPath` is opened at once and what was found is said. If
    /// nothing usable is there, the reason is said, the option is emptied
    /// and no tables are used. A change to any of the three empties the
    /// transposition table before the next search, since its scores may
    /// come from other tables.
    fn choose_tablebases(&mut self, before: &(String, u32, u32)) {
        if self.syzygy_options() == *before {
            return;
        }
        self.clear_table = true;
        let path = self.options.syzygy_path.clone();
        if path == before.0 {
            return;
        }
        self.tables = None;
        if path.is_empty() {
            return;
        }
        match Tables::open(&path) {
            Ok(tables) => {
                self.say(&format!(
                    "info string SyzygyPath: {} WDL and {} DTZ tables, up to {} pieces",
                    tables.wdl_count(),
                    tables.dtz_count(),
                    tables.largest()
                ));
                if !tables.bad().is_empty() {
                    self.say(&format!(
                        "info string SyzygyPath: left out, not sound tables: {}",
                        tables.bad().join(", ")
                    ));
                }
                if tables.dtz_count() < tables.wdl_count() {
                    self.say(
                        "info string SyzygyPath: DTZ tables are missing; where one is \
                         needed, a won ending is not lost but may not make progress",
                    );
                }
                self.tables = Some(Arc::new(tables));
            }
            Err(problem) => {
                self.say(&format!(
                    "info string SyzygyPath: {problem}; no tablebases are used"
                ));
                self.options.syzygy_path = String::new();
            }
        }
    }

    /// The values of the three tablebase options.
    fn syzygy_options(&self) -> (String, u32, u32) {
        (
            self.options.syzygy_path.clone(),
            self.options.syzygy_probe_depth,
            self.options.syzygy_probe_limit,
        )
    }

    /// The network in use: the one `EvalFile` loaded, or the one that
    /// comes with the engine.
    fn network_in_use(&self) -> Arc<Nnue> {
        self.network.clone().unwrap_or_else(embedded)
    }

    /// The current values of the options.
    #[must_use]
    pub const fn options(&self) -> &Options {
        &self.options
    }

    /// Acts on one line of input. Returns `false` when the line was `quit`
    /// and the engine should end.
    pub fn handle(&mut self, line: &str) -> bool {
        match parse(line) {
            Command::Uci => {
                self.say(&format!("id name {ENGINE_NAME} {ENGINE_VERSION}"));
                self.say(&format!("id author {ENGINE_AUTHOR}"));
                for declaration in Options::declarations() {
                    self.say(&declaration);
                }
                self.log_seed();
                self.say("uciok");
            }
            Command::IsReady => {
                // Build the slider tables now, so that the first search does
                // not pay for them on the clock.
                let _ = rook_attacks(Square::A1, Bitboard::EMPTY);
                self.say("readyok");
            }
            Command::NewGame => {
                self.end_search();
                self.position = Position::startpos();
                self.history.clear();
                // What was learnt about the last game's positions says
                // nothing reliable about the next one's, and a game must be
                // repeatable from its own moves. No search is running: it
                // was ended above.
                self.table
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clear();
                self.clear_table = false;
                // Every game starts its random sequence afresh, so that any
                // game can be replayed by itself from one logged number.
                // With a chosen seed that is the same seed again; without
                // one it is a new seed from system entropy. Either way it is
                // logged here, so a match tool's log names it for each game.
                if self.options.seed == 0 {
                    self.seed = entropy_seed();
                }
                self.log_seed();
                self.rng = Rng::stream(self.seed, stream::STRENGTH);
            }
            Command::Position { fen, moves } => self.set_position(fen.as_deref(), &moves),
            Command::Go(params) => self.go(&params),
            Command::Stop => self.end_search(),
            Command::PonderHit => self.ponder_hit(),
            Command::SetOption { name, value } => {
                // An option applies from the next search on; a running one
                // keeps the values it started with. So does a button: the
                // running search holds the table, which is emptied before
                // the next one starts.
                let previous = self.options.seed;
                let before = self.options.eval_file.clone();
                let tablebases = self.syzygy_options();
                match Options::button(&name) {
                    Some(Button::ClearHash) => self.clear_table = true,
                    None => match self.options.set(&name, value.as_deref()) {
                        Ok(()) => {
                            self.reseed(previous);
                            self.choose_evaluation(before);
                            self.choose_tablebases(&tablebases);
                        }
                        Err(problem) => self.say(&format!("info string {problem}")),
                    },
                }
            }
            Command::Display => self.say_lines(&self.display()),
            Command::Eval => {
                let mut lines = eval::report(&self.position);
                let network = self.network_in_use();
                lines.extend(eval::network_report(network.network(), &self.position));
                self.say_lines(&lines);
            }
            Command::Quit => {
                self.end_search();
                return false;
            }
            Command::Malformed(problem) => self.say(&format!("info string {problem}")),
            Command::Unknown(text) => self.say(&format!("info string unknown command: {text}")),
            Command::Empty => {}
        }
        true
    }

    /// Waits for the running search to finish by itself and report. A
    /// search that only reports when stopped (`go infinite`, `go ponder`
    /// before `ponderhit`, or a search for nothing but a mate) is stopped.
    /// Used when the input ends without `quit`, so that a script piping
    /// commands in still gets its `bestmove`.
    pub fn wait(&mut self) {
        if self.until_stopped {
            self.stop.store(true, Ordering::Relaxed);
        }
        self.join();
    }

    fn say(&self, line: &str) {
        send(&self.out, line);
    }

    /// Sends `lines` as `info string` lines, as one block: a search that is
    /// running cannot put a line of its own in between.
    fn say_lines(&self, lines: &[String]) {
        send_block(&self.out, lines);
    }

    /// What `d` shows: the board, the FEN, the hash key and the pieces
    /// giving check. It reads the position and changes nothing.
    fn display(&self) -> Vec<String> {
        let pos = &self.position;
        let checkers: Vec<String> = pos
            .checkers()
            .into_iter()
            .map(|sq| sq.to_string())
            .collect();
        let mut lines = pos.diagram();
        lines.push(format!("fen: {pos}"));
        lines.push(format!("key: {:016x}", pos.hash()));
        lines.push(if checkers.is_empty() {
            "checkers: -".to_owned()
        } else {
            format!("checkers: {}", checkers.join(" "))
        });
        lines
    }

    /// Stops the running search, if any, and waits until it has reported
    /// its best move.
    fn end_search(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.join();
    }

    fn join(&mut self) {
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            self.say("info string the search ended unexpectedly");
        }
        self.until_stopped = false;
        self.pondering = None;
    }

    /// `ponderhit`: the move pondered on was played. The ponder search goes
    /// on, now with the time a plain `go` with the same parameters would
    /// get at this moment, counted from now: `Move Overhead` still covers
    /// the delay of the messages. A search that a plain `go` would also
    /// hold until `stop` (`infinite`, or no limit at all: no clock,
    /// `movetime`, `depth`, `nodes` or `mate`) still answers only at
    /// `stop`; one that is already over answers at once.
    fn ponder_hit(&mut self) {
        let Some(pondering) = self.pondering.take() else {
            self.say("info string ponderhit: no ponder search; ignored");
            return;
        };
        let hit = Instant::now();
        let limits = limits_for(&pondering.params, pondering.side, hit, pondering.overhead);
        if let Some(deadline) = limits.deadline {
            let search = if pondering.varying {
                split_deadline(deadline, hit)
            } else {
                deadline
            };
            pondering.search.set(Some(search));
            pondering.checks.set(Some(deadline));
        }
        // The deadlines are set before the answer is released (Release, and
        // the search thread reads `hold` with Acquire).
        let until_stopped = pondering.params.infinite || limits == Limits::NONE;
        let endless = limits.depth.is_none() && limits.nodes.is_none() && limits.deadline.is_none();
        self.hold.store(until_stopped, Ordering::Release);
        self.until_stopped = until_stopped || endless;
    }

    /// `position`: sets up the position and plays the moves, each of which
    /// must be legal. If anything is wrong the command is refused as a
    /// whole and the position stays as it was.
    fn set_position(&mut self, fen: Option<&str>, moves: &[String]) {
        self.end_search();
        let start = match fen {
            None => Ok(Position::startpos()),
            Some(fen) => Position::from_fen(fen),
        };
        let mut position = match start {
            Ok(position) => position,
            Err(problem) => {
                self.say(&format!(
                    "info string position: invalid FEN ({problem}); position unchanged"
                ));
                return;
            }
        };
        let mut history = Vec::with_capacity(moves.len());
        for (index, text) in moves.iter().enumerate() {
            let Some(mv) = find_legal_move(&position, text) else {
                self.say(&format!(
                    "info string position: illegal move {text} (number {} in the list); \
                     position unchanged",
                    index + 1
                ));
                return;
            };
            history.push(position.hash());
            let _undo = position.make_move(mv);
        }
        self.position = position;
        self.history = history;
    }

    /// Makes the table the size `Hash` asks for, if it is not, and empties
    /// it if `Clear Hash` was pressed. Called with no search running. A
    /// new table is empty; if there is no memory for it the old one stays,
    /// and `Hash` is put back to its size.
    fn fit_table(&mut self) {
        if std::mem::take(&mut self.clear_table) {
            self.table
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clear();
        }
        let wanted = self.options.hash_mb;
        if wanted == self.table_mb {
            return;
        }
        match TranspositionTable::new(wanted) {
            Some(table) => {
                *self.table.lock().unwrap_or_else(PoisonError::into_inner) = table;
                self.table_mb = wanted;
            }
            None => {
                self.say(&format!(
                    "info string Hash: no memory for {wanted} MiB; it stays at {} MiB",
                    self.table_mb
                ));
                self.options.hash_mb = self.table_mb;
            }
        }
    }

    /// The moves a `go searchmoves` restricts the search to: those of the
    /// words sent that are legal moves of the position. Each word that is
    /// not is reported and left out. Empty, for a search of every move,
    /// when none was sent, when none is legal, and when the strength is
    /// limited (a weakened search chooses among all moves).
    fn root_moves(&self, words: &[String]) -> Vec<Move> {
        if words.is_empty() {
            return Vec::new();
        }
        if self.options.limit_strength {
            self.say("info string go: searchmoves is not used with UCI_LimitStrength");
            return Vec::new();
        }
        let mut moves = Vec::new();
        for word in words {
            match find_legal_move(&self.position, word) {
                Some(mv) => {
                    if !moves.contains(&mv) {
                        moves.push(mv);
                    }
                }
                None => self.say(&format!(
                    "info string go: searchmoves: {word} is not a legal move here; left out"
                )),
            }
        }
        if moves.is_empty() {
            self.say("info string go: searchmoves names no legal move; searching all moves");
        }
        moves
    }

    /// What the tablebases say about the moves the next search may play:
    /// `wanted`, or every legal move if that is empty. `None` without
    /// tables, with more pieces than `SyzygyProbeLimit`, when the tables do
    /// not cover every move, and at limited strength, which must not play
    /// perfect endings.
    pub(super) fn rank_root(&self, wanted: &[Move]) -> Option<Ranked> {
        let tables = self.tables.as_deref()?;
        let pos = &self.position;
        if self.options.limit_strength || pos.occupied().count() > self.options.syzygy_probe_limit {
            return None;
        }
        // The positions since the last capture or pawn move, this one
        // included: only they can come again.
        let reversible = usize::from(pos.halfmove_clock()).min(self.history.len());
        let mut keys = self.history[self.history.len() - reversible..].to_vec();
        keys.push(pos.hash());
        keys.sort_unstable();
        let repeated = keys.windows(2).any(|pair| pair[0] == pair[1]);
        let all = legal_moves(pos);
        let moves = if wanted.is_empty() {
            all.as_slice()
        } else {
            wanted
        };
        tables.rank_moves(pos, moves, repeated)
    }

    /// `go`: starts a search of the current position on its own thread. A
    /// search still running is ended first.
    fn go(&mut self, params: &GoParams) {
        self.end_search();
        self.fit_table();
        // With `UseNNUE` on the search takes a share of the network in
        // use; with it off the hand-crafted evaluation plays.
        let network = self.options.use_nnue.then(|| self.network_in_use());
        let table = Arc::clone(&self.table);
        self.stop.store(false, Ordering::Relaxed);
        let mut limits = limits_for(
            params,
            self.position.side_to_move(),
            Instant::now(),
            self.options.move_overhead(),
        );
        // A ponder search runs on the opponent's time: no clock until
        // `ponderhit`. Depth, nodes, `mate` and `searchmoves` still apply.
        if params.ponder {
            limits.deadline = None;
        }
        // With nothing to end it, a search is `infinite` in all but name;
        // a ponder search may never answer before `ponderhit` or `stop`.
        let until_stopped = params.infinite || params.ponder || limits == Limits::NONE;
        // A search with nothing but a mate to find answers when it finds
        // it, which may be never: at the end of the input it is stopped
        // like an infinite one.
        let endless = limits.depth.is_none() && limits.nodes.is_none() && limits.deadline.is_none();
        let mut root_moves = self.root_moves(&params.searchmoves);
        // Where the tablebases know every move, only the best are searched.
        let ranked = self.rank_root(&root_moves);
        let by_tables = ranked.is_some();
        let root_hits = match &ranked {
            Some(_) if root_moves.is_empty() => legal_moves(&self.position).as_slice().len(),
            Some(_) => root_moves.len(),
            None => 0,
        };
        let probe_depth = self.options.syzygy_probe_depth;
        let probe_limit = self.options.syzygy_probe_limit as usize;
        if let Some(ranked) = ranked {
            // An unrestricted search stays one when nothing is left out.
            let all = legal_moves(&self.position);
            if !root_moves.is_empty() || ranked.best.len() < all.as_slice().len() {
                root_moves = ranked.best;
            }
        }
        let tables = self.tables.clone();
        // A ponder search reads its deadlines from two cells, which
        // `ponderhit` sets; any other search has none.
        let cells = params
            .ponder
            .then(|| (Arc::new(DeadlineCell::new()), Arc::new(DeadlineCell::new())));
        let search_cell = cells.as_ref().map(|(search, _)| Arc::clone(search));
        let check_cell = cells.as_ref().map(|(_, checks)| Arc::clone(checks));

        let out = Arc::clone(&self.out);
        let stop = Arc::clone(&self.stop);
        self.hold.store(until_stopped, Ordering::Release);
        let hold = Arc::clone(&self.hold);
        let position = self.position.clone();
        let history = self.history.clone();
        // Full strength touches the generator only when `Variety` applies
        // (below). A weakened search gets its own generator, seeded by one
        // draw here on the command thread, so the sequence of games does not
        // depend on how far each search got.
        let weakened = self.options.limit_strength.then(|| {
            (
                Weakening::for_elo(self.options.elo),
                Rng::from_state(self.rng.next_u64()),
            )
        });
        // `Variety` (full strength only): the search gets part of the budget
        // and the checks of a varied move the rest, with a generator of
        // their own, drawn only when it applies. With `Variety` 0 nothing
        // here changes the search or touches the generator.
        let variety = self.options.variety;
        let tunables = self.options.tunables;
        let show_wdl = self.options.show_wdl;
        let search_stats = self.options.search_stats;
        // Not with `searchmoves`: a varied move is chosen among all moves.
        // Nor where the tablebases chose the moves.
        let varying = !self.options.limit_strength
            && root_moves.is_empty()
            && !by_tables
            && variety_applies(&self.position, variety);
        // With `Ponder` on, a full-strength answer names the reply its
        // line expects; a weakened one names none, nor one while `Variety`
        // applies, so that a GUI does not ponder on moves chosen with
        // noise (the maintainer's decision for pondering).
        let name_reply = self.options.ponder && !self.options.limit_strength && !varying;
        let (search_limits, check_limits) = if varying {
            split_limits(limits, Instant::now())
        } else {
            (limits, Limits::NONE)
        };
        let variety_rng = varying.then(|| Rng::from_state(self.rng.next_u64()));
        let search = move || {
            let evaluator: &dyn Evaluator = match &network {
                Some(network) => network.as_ref(),
                None => &HandCrafted,
            };
            let outcome = match weakened {
                None => {
                    let mut table = table.lock().unwrap_or_else(PoisonError::into_inner);
                    let mut search = Search::new(evaluator)
                        .with_tunables(tunables)
                        .with_history(&history)
                        .with_limits(search_limits)
                        .with_root_moves(&root_moves)
                        .with_stop_flag(&stop)
                        .with_table(&mut table);
                    if let Some(tables) = tables.as_deref().filter(|_| probe_limit > 0) {
                        search = search.with_tablebases(Tablebases {
                            tables,
                            pieces: tables.largest().min(probe_limit),
                            min_depth: probe_depth,
                            root_hits: root_hits as u64,
                        });
                    }
                    if let Some(cell) = search_cell.as_deref() {
                        search = search.with_deadline_cell(cell);
                    }
                    let started = Instant::now();
                    let mut reached = 0;
                    let mut reached_seldepth = 0;
                    let mut reached_hashfull = None;
                    let mut iterations = Vec::new();
                    let outcome = search.iterate(&position, &mut |report| {
                        reached = report.depth;
                        reached_seldepth = report.seldepth;
                        reached_hashfull = report.hashfull;
                        iterations.push((report.depth, report.nodes));
                        send(&out, &info_line(report, show_wdl));
                    });
                    if search_stats {
                        // Of the search just done; the checks of a varied
                        // move, which follow, are not part of them.
                        let lines = stats_lines(&iterations, search.nodes(), &search.stats());
                        send_block(&out, &lines);
                    }
                    match variety_rng {
                        None => outcome,
                        Some(mut rng) => {
                            let varied = varied_move(
                                &position,
                                &history,
                                evaluator,
                                &outcome,
                                reached,
                                variety,
                                check_limits,
                                &stop,
                                check_cell.as_deref(),
                                &mut rng,
                            );
                            match (varied, outcome.best_move) {
                                (Some(varied), Some(best)) if varied.best_move != best => {
                                    send(
                                        &out,
                                        &format!(
                                            "info string variety: {} instead of {best}, {} cp \
                                             below it, one of {} moves",
                                            varied.best_move, varied.loss, varied.choices
                                        ),
                                    );
                                    // The last `info` line is for the move played,
                                    // so a GUI records its score and line.
                                    send(
                                        &out,
                                        &info_line(
                                            &Report {
                                                depth: reached,
                                                seldepth: reached_seldepth,
                                                score: varied.score,
                                                nodes: search.nodes() + varied.nodes,
                                                elapsed: started.elapsed(),
                                                // The checks of a varied
                                                // move use no table.
                                                hashfull: reached_hashfull,
                                                tbhits: search.tbhits(),
                                                pv: vec![varied.best_move],
                                            },
                                            show_wdl,
                                        ),
                                    );
                                    Outcome {
                                        score: varied.score,
                                        best_move: Some(varied.best_move),
                                        pv: vec![varied.best_move],
                                    }
                                }
                                _ => outcome,
                            }
                        }
                    }
                }
                Some((weakening, mut rng)) => {
                    let started = Instant::now();
                    let weak = weakened_move(
                        &position,
                        &history,
                        evaluator,
                        weakening,
                        limits,
                        &stop,
                        check_cell.as_deref(),
                        &mut rng,
                    );
                    send(
                        &out,
                        &info_line(
                            &Report {
                                depth: weak.depth,
                                // Not recorded for the passes of a weakened
                                // search.
                                seldepth: 0,
                                score: weak.outcome.score,
                                nodes: weak.nodes,
                                elapsed: started.elapsed(),
                                // A weakened search uses no table.
                                hashfull: None,
                                tbhits: None,
                                pv: weak.outcome.pv.clone(),
                            },
                            show_wdl,
                        ),
                    );
                    weak.outcome
                }
            };
            if let Some(tables) = &tables {
                for name in tables.take_failures() {
                    send(
                        &out,
                        &format!(
                            "info string SyzygyPath: {name} is broken; it is not used any more"
                        ),
                    );
                }
            }
            // The protocol forbids answering an infinite search before
            // `stop`, or a ponder search before `ponderhit` or `stop`, even
            // when there is nothing left to search. `ponderhit` may lower
            // `hold` while this waits.
            while hold.load(Ordering::Acquire) && !stop.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(1));
            }
            // The second move of the line, when the line starts with the
            // move played.
            let reply = match outcome.pv.as_slice() {
                [first, second, ..] if name_reply && Some(*first) == outcome.best_move => {
                    Some(*second)
                }
                _ => None,
            };
            send(&out, &bestmove_ponder_line(outcome.best_move, reply));
        };
        let spawned = thread::Builder::new()
            .name("search".to_string())
            .stack_size(SEARCH_STACK_BYTES)
            .spawn(search);
        match spawned {
            Ok(worker) => {
                self.worker = Some(worker);
                self.until_stopped = until_stopped || endless;
                self.pondering = cells.map(|(search, checks)| Pondering {
                    params: params.clone(),
                    side: self.position.side_to_move(),
                    overhead: self.options.move_overhead(),
                    varying,
                    search,
                    checks,
                });
            }
            Err(problem) => {
                self.say(&format!(
                    "info string cannot start the search thread: {problem}"
                ));
                self.say(&bestmove_line(None));
            }
        }
    }
}

/// Runs the protocol loop: reads commands from `input` until `quit` or the
/// end of the input, writing protocol output to `out`.
///
/// Lines are read as bytes. One that is not valid UTF-8 (a file path in an
/// old code page, line noise) is not an error: the bad bytes are replaced
/// and the line is handled like any other, which usually means it is
/// reported as not understood.
///
/// # Errors
///
/// Returns an error if reading `input` fails. A search that was running is
/// allowed to finish and report first.
pub fn run(mut input: impl BufRead, out: Box<dyn Write + Send>) -> io::Result<()> {
    let mut engine = Engine::new(out);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        match input.read_until(b'\n', &mut bytes) {
            Ok(0) => break,
            Ok(_) => {
                if !engine.handle(&String::from_utf8_lossy(&bytes)) {
                    return Ok(());
                }
            }
            Err(problem) => {
                engine.wait();
                return Err(problem);
            }
        }
    }
    engine.wait();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::HandCrafted;
    use crate::eval::nnue::testing::NetFile;
    use crate::search::{ELO_MAX, ELO_MIN, Outcome};

    /// An output the test can read back.
    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);

    impl Write for Captured {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Captured {
        fn lines(&self) -> Vec<String> {
            let bytes = self.0.lock().unwrap().clone();
            String::from_utf8(bytes)
                .unwrap()
                .lines()
                .map(str::to_owned)
                .collect()
        }
    }

    /// An engine as it starts, with the network that comes with it on.
    fn default_engine() -> (Engine, Captured) {
        let captured = Captured::default();
        (Engine::new(Box::new(captured.clone())), captured)
    }

    /// An engine that starts with `UseNNUE` off, as every engine did
    /// until the first net was accepted. The tests of the protocol pin
    /// what the hand-crafted search answers (moves, scores, node counts,
    /// how full the table gets), and those are not about the network:
    /// they use this engine, so that a new network does not move them.
    /// The tests of the network itself start from [`default_engine`] or
    /// switch `UseNNUE` on.
    fn engine() -> (Engine, Captured) {
        let (mut engine, captured) = default_engine();
        engine.options.use_nnue = false;
        (engine, captured)
    }

    /// Feeds `lines` to a new engine, lets the search finish, and returns
    /// everything it wrote.
    fn session(lines: &[&str]) -> Vec<String> {
        let (mut engine, captured) = engine();
        for line in lines {
            assert!(engine.handle(line), "{line}");
        }
        engine.wait();
        captured.lines()
    }

    /// The library's own search of `fen` to `depth`, as the engine makes
    /// the first search of a game: with an empty table of the default size.
    fn direct(fen: &str, depth: u32) -> (Outcome, u64) {
        let pos = Position::from_fen(fen).unwrap();
        let mut table = TranspositionTable::new(HASH_DEFAULT).unwrap();
        let mut search = Search::new(&HandCrafted)
            .with_limits(Limits::depth(depth))
            .with_table(&mut table);
        let outcome = search.iterate(&pos, &mut |_| {});
        (outcome, search.nodes())
    }

    const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

    /// A test net of 16 hidden units from test stream `case`, and the file
    /// it was written to.
    fn net_file(name: &str, case: u64) -> (Network, NetFile) {
        let net = Network::random(16, &mut crate::rng::test_stream(case));
        let file = NetFile::new(name, &net.to_bytes());
        (net, file)
    }

    /// The library's own search of Kiwipete to depth 4 with `evaluator`,
    /// as the engine makes it: the last `info depth` line's score, the
    /// nodes and the move.
    fn expected_with(evaluator: &dyn Evaluator) -> (i32, u64, String) {
        let pos = Position::from_fen(KIWIPETE).unwrap();
        let mut table = TranspositionTable::new(HASH_DEFAULT).unwrap();
        let mut search = Search::new(evaluator)
            .with_limits(Limits::depth(4))
            .with_table(&mut table);
        let outcome = search.iterate(&pos, &mut |_| {});
        (
            outcome.score,
            search.nodes(),
            outcome.best_move.unwrap().to_string(),
        )
    }

    /// What the engine answered to a `go depth 4` on Kiwipete: the score
    /// and nodes of its last `info depth` line, and its move.
    fn answered(lines: &[String]) -> (i32, u64, String) {
        let info = lines
            .iter()
            .rfind(|line| line.starts_with("info depth 4 "))
            .unwrap();
        let after = |word: &str| -> &str {
            let words: Vec<&str> = info.split(' ').collect();
            let at = words.iter().position(|&w| w == word).unwrap();
            words[at + 1]
        };
        let best = lines.last().unwrap().strip_prefix("bestmove ").unwrap();
        (
            after("cp").parse().unwrap(),
            after("nodes").parse().unwrap(),
            best.to_string(),
        )
    }

    const GO_KIWIPETE: [&str; 2] = [
        "position fen r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "go depth 4",
    ];

    /// Runs `lines` and then the Kiwipete search, and returns everything
    /// written.
    fn kiwipete_after(lines: &[String]) -> Vec<String> {
        let mut all: Vec<&str> = lines.iter().map(String::as_str).collect();
        all.extend(GO_KIWIPETE);
        session(&all)
    }

    #[test]
    fn use_nnue_with_an_eval_file_searches_with_the_network() {
        let (net, file) = net_file("engine-plays", 0);
        let path = file.path().to_str().unwrap();
        let lines = kiwipete_after(&[
            format!("setoption name EvalFile value {path}"),
            "setoption name UseNNUE value true".to_string(),
        ]);
        assert_eq!(
            lines[0],
            format!("info string EvalFile: loaded {path} (16 hidden units)")
        );
        assert!(lines[1].starts_with("info depth 1 "), "{lines:?}");
        let network = expected_with(&Nnue::new(net));
        assert_eq!(answered(&lines), network);
        assert_ne!(network, expected_with(&HandCrafted));
        // The other order of the two options gives the same.
        let lines = kiwipete_after(&[
            "setoption name UseNNUE value true".to_string(),
            format!("setoption name EvalFile value {path}"),
        ]);
        assert!(lines[0].starts_with("info string EvalFile: loaded "));
        assert!(lines[1].starts_with("info depth 1 "), "{lines:?}");
        assert_eq!(answered(&lines), network);
        // And so does an engine as it starts, where `UseNNUE` is on.
        let (mut engine, captured) = default_engine();
        engine.handle(&format!("setoption name EvalFile value {path}"));
        for line in GO_KIWIPETE {
            engine.handle(line);
        }
        engine.wait();
        assert_eq!(answered(&captured.lines()), network);
    }

    /// Loading a file does not turn the network on: `UseNNUE` does.
    #[test]
    fn an_eval_file_alone_changes_nothing() {
        let (_net, file) = net_file("engine-off", 0);
        let path = file.path().to_str().unwrap();
        let lines = kiwipete_after(&[format!("setoption name EvalFile value {path}")]);
        assert_eq!(answered(&lines), expected_with(&HandCrafted));
        let lines = kiwipete_after(&[
            format!("setoption name EvalFile value {path}"),
            "setoption name UseNNUE value true".to_string(),
            "setoption name UseNNUE value false".to_string(),
        ]);
        assert_eq!(answered(&lines), expected_with(&HandCrafted));
        assert_eq!(
            lines.iter().filter(|line| line.contains("UseNNUE")).count(),
            0
        );
    }

    /// Without an `EvalFile` the network is the one that comes with the
    /// engine: nothing is said about it, and `UseNNUE` alone decides.
    #[test]
    fn without_an_eval_file_the_embedded_network_plays() {
        let with_embedded = expected_with(embedded().as_ref());
        let hand_crafted = expected_with(&HandCrafted);
        assert_ne!(with_embedded, hand_crafted);
        // An engine as it starts.
        let (mut engine, captured) = default_engine();
        assert!(engine.options().use_nnue);
        for line in GO_KIWIPETE {
            engine.handle(line);
        }
        engine.wait();
        let lines = captured.lines();
        assert!(lines[0].starts_with("info depth 1 "), "{lines:?}");
        assert_eq!(answered(&lines), with_embedded);
        // Switched on by the option, and off again.
        let lines = kiwipete_after(&["setoption name UseNNUE value true".to_string()]);
        assert!(lines[0].starts_with("info depth 1 "), "{lines:?}");
        assert_eq!(answered(&lines), with_embedded);
        let (mut engine, captured) = default_engine();
        engine.handle("setoption name UseNNUE value false");
        for line in GO_KIWIPETE {
            engine.handle(line);
        }
        engine.wait();
        assert_eq!(answered(&captured.lines()), hand_crafted);
        assert_eq!(
            captured
                .lines()
                .iter()
                .filter(|line| line.contains("UseNNUE"))
                .count(),
            0
        );
    }

    #[test]
    fn a_bad_eval_file_is_refused_and_the_network_before_it_stays() {
        let (net, good) = net_file("engine-good", 1);
        let good_path = good.path().to_str().unwrap().to_string();
        let mut damaged = net.to_bytes();
        damaged[100] ^= 1;
        let bad = NetFile::new("engine-bad", &damaged);
        let bad_path = bad.path().to_str().unwrap();
        let (mut engine, captured) = engine();
        engine.handle(&format!("setoption name EvalFile value {good_path}"));
        engine.handle("setoption name UseNNUE value true");
        for (path, reason) in [
            (bad_path, "checksum "),
            ("no/such/file.nnue", "cannot read the file ("),
        ] {
            engine.handle(&format!("setoption name EvalFile value {path}"));
            let said = captured.lines().last().unwrap().clone();
            let start = format!("info string EvalFile: {path}: {reason}");
            assert!(said.starts_with(&start), "{said}");
            assert!(said.ends_with("; the evaluation is unchanged"), "{said}");
            assert_eq!(engine.options().eval_file, good_path);
        }
        for line in GO_KIWIPETE {
            engine.handle(line);
        }
        engine.wait();
        assert_eq!(answered(&captured.lines()), expected_with(&Nnue::new(net)));
    }

    #[test]
    fn an_empty_eval_file_brings_the_embedded_network_back() {
        let (net, file) = net_file("engine-dropped", 0);
        let path = file.path().to_str().unwrap();
        let with_embedded = expected_with(embedded().as_ref());
        assert_ne!(with_embedded, expected_with(&Nnue::new(net)));
        for empty in [
            "setoption name EvalFile value <empty>",
            "setoption name EvalFile value",
        ] {
            let lines = kiwipete_after(&[
                format!("setoption name EvalFile value {path}"),
                "setoption name UseNNUE value true".to_string(),
                empty.to_string(),
            ]);
            // Only the loading is said; then the search.
            assert!(
                lines[0].starts_with("info string EvalFile: loaded "),
                "{empty}"
            );
            assert!(lines[1].starts_with("info depth 1 "), "{empty}: {lines:?}");
            assert_eq!(answered(&lines), with_embedded, "{empty}");
        }
    }

    /// A search under way keeps the network it started with.
    #[test]
    fn a_running_search_keeps_its_network() {
        let (net, file) = net_file("engine-kept", 0);
        let path = file.path().to_str().unwrap();
        let (mut engine, captured) = engine();
        engine.handle(&format!("setoption name EvalFile value {path}"));
        engine.handle("setoption name UseNNUE value true");
        for line in GO_KIWIPETE {
            engine.handle(line);
        }
        engine.handle("setoption name EvalFile value <empty>");
        engine.wait();
        let lines = captured.lines();
        // Dropping the file says nothing.
        assert!(lines[1].starts_with("info depth 1 "), "{lines:?}");
        assert_eq!(answered(&lines), expected_with(&Nnue::new(net)));
    }

    /// A file that cannot be loaded, given to an engine as it starts:
    /// `EvalFile` is empty again and the embedded network still plays.
    #[test]
    fn a_bad_eval_file_leaves_the_embedded_network_in_use() {
        let (mut engine, captured) = default_engine();
        engine.handle("setoption name EvalFile value no/such/file.nnue");
        let said = captured.lines();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("info string EvalFile: no/such/file.nnue: cannot read the file ("),
            "{said:?}"
        );
        assert!(
            said[0].ends_with("; the evaluation is unchanged"),
            "{said:?}"
        );
        assert_eq!(engine.options().eval_file, "");
        assert!(engine.options().use_nnue);
        for line in GO_KIWIPETE {
            engine.handle(line);
        }
        engine.wait();
        assert_eq!(
            answered(&captured.lines()[1..]),
            expected_with(embedded().as_ref())
        );
    }

    /// Weakened play searches with the evaluation in use, like the full
    /// search: the network on an engine as it starts, the hand-crafted
    /// evaluation with `UseNNUE` off. With a seed it is the same every
    /// time with either.
    #[test]
    fn limited_strength_plays_with_the_evaluation_in_use() {
        let play = |use_nnue: &str| {
            let (mut engine, captured) = default_engine();
            for line in [
                &format!("setoption name UseNNUE value {use_nnue}"),
                "setoption name Seed value 1",
                "setoption name UCI_LimitStrength value true",
                "position startpos",
                "go depth 9",
            ] {
                engine.handle(line);
            }
            engine.wait();
            stable(&captured.lines())
        };
        let with_network = play("true");
        assert_eq!(with_network.len(), 3, "{with_network:?}");
        assert!(with_network[1].starts_with("info depth 3 score cp "));
        assert!(with_network[2].starts_with("bestmove "));
        assert_eq!(play("true"), with_network);
        let hand_crafted = play("false");
        assert_eq!(
            hand_crafted,
            stable(&weakened(1, &["position startpos", "go depth 9"]))
        );
        // The same depth and the same noise on another evaluation: the
        // score reported is not the same.
        assert_ne!(with_network[1], hand_crafted[1]);
    }

    #[test]
    fn uci_identifies_the_engine() {
        let lines = session(&["uci"]);
        assert_eq!(lines[0], format!("id name Vyvræl {ENGINE_VERSION}"));
        assert_eq!(lines[1], "id author Nexxus Drako Multimedia");
        assert_eq!(lines.last().unwrap(), "uciok");
    }

    #[test]
    fn uci_lists_the_options_before_uciok() {
        let lines = session(&["uci"]);
        let declared: Vec<&String> = lines
            .iter()
            .filter(|line| line.starts_with("option "))
            .collect();
        assert_eq!(declared.len(), Options::declarations().len());
        assert!(!declared.is_empty());
        let first = lines.iter().position(|line| line.starts_with("option "));
        assert!(first.unwrap() >= 2, "after the id lines");
        assert_eq!(lines.last().unwrap(), "uciok");
    }

    /// A number set by its option is the one the search works with.
    #[cfg(feature = "tune")]
    #[test]
    fn a_tuning_option_reaches_the_search() {
        let nodes = |setting: &str| {
            let lines = session(&[setting, GO_KIWIPETE[0], GO_KIWIPETE[1]]);
            answered(&lines).1
        };
        let usual = nodes("setoption name RfpMargin value 100");
        assert_eq!(usual, nodes("isready"));
        assert_ne!(usual, nodes("setoption name RfpMargin value 30"));
    }

    #[test]
    fn setoption_changes_an_option_and_says_nothing() {
        let (mut engine, captured) = engine();
        engine.handle("setoption name Hash value 128");
        assert_eq!(engine.options().hash_mb, 128);
        assert!(captured.lines().is_empty());
        // A refused value is reported and changes nothing.
        engine.handle("setoption name Hash value 0");
        assert_eq!(engine.options().hash_mb, 128);
        assert_eq!(
            captured.lines(),
            ["info string Hash: expected a whole number from 1 to 65536, got `0`"]
        );
    }

    /// No test here relies on two entropy seeds differing: an entropy seed
    /// is only checked to be a valid seed and to be the one logged.
    #[test]
    fn the_seed_comes_from_entropy_unless_told_otherwise() {
        let (mut engine, captured) = engine();
        // By default: system entropy, logged in reply to `uci`.
        engine.handle("uci");
        let entropy = engine.rng_seed();
        assert!((1..=crate::rng::SEED_MAX).contains(&entropy));
        let lines = captured.lines();
        assert_eq!(
            lines[lines.len() - 2],
            format!("info string rng seed {entropy} (system entropy)")
        );

        // A seed given: that is the seed, logged as such.
        engine.handle("setoption name Seed value 5");
        assert_eq!(engine.rng_seed(), 5);
        assert_eq!(
            captured.lines().last().unwrap(),
            "info string rng seed 5 (Seed)"
        );
        // Setting the same seed again changes nothing and says nothing.
        let before = captured.lines().len();
        engine.handle("setoption name Seed value 5");
        engine.handle("setoption name Hash value 8");
        assert_eq!(captured.lines().len(), before);
        // Another seed: used and logged.
        engine.handle("setoption name Seed value 77");
        assert_eq!(engine.rng_seed(), 77);
        assert_eq!(
            captured.lines().last().unwrap(),
            "info string rng seed 77 (Seed)"
        );
        // A refused value is reported and keeps the seed.
        engine.handle("setoption name Seed value 2147483648");
        assert_eq!(engine.rng_seed(), 77);

        // Back to 0: a seed from entropy again, logged as such. (Whether
        // it differs from 77 is left to chance and not tested.)
        engine.handle("setoption name Seed value 0");
        let fresh = engine.rng_seed();
        assert!((1..=crate::rng::SEED_MAX).contains(&fresh));
        assert_eq!(
            captured.lines().last().unwrap(),
            &format!("info string rng seed {fresh} (system entropy)")
        );
        // 0 again changes nothing and says nothing.
        let before = captured.lines().len();
        engine.handle("setoption name Seed value 0");
        assert_eq!(engine.rng_seed(), fresh);
        assert_eq!(captured.lines().len(), before);
    }

    /// The seed is logged at every `ucinewgame`, whether it was given or
    /// taken from entropy, and a given seed stays the same.
    #[test]
    fn every_new_game_logs_its_seed() {
        let (mut engine, captured) = engine();
        engine.handle("setoption name Seed value 1234");
        for _ in 0..2 {
            // Each `ucinewgame` adds a line of its own.
            let before = captured.lines().len();
            engine.handle("ucinewgame");
            let lines = captured.lines();
            assert_eq!(lines.len(), before + 1);
            assert_eq!(lines[before], "info string rng seed 1234 (Seed)");
        }
        engine.handle("setoption name Seed value 0");
        let before = captured.lines().len();
        engine.handle("ucinewgame");
        let seed = engine.rng_seed();
        let lines = captured.lines();
        assert_eq!(lines.len(), before + 1);
        assert_eq!(
            lines[before],
            format!("info string rng seed {seed} (system entropy)")
        );
    }

    /// The lines of a weakened game from the start position with a chosen
    /// seed: one `go` per entry of `commands` after the options are set.
    fn weakened(seed: u32, commands: &[&str]) -> Vec<String> {
        assert_ne!(seed, 0, "Seed 0 would mean a seed from entropy");
        let mut lines = vec![
            format!("setoption name Seed value {seed}"),
            "setoption name UCI_LimitStrength value true".to_string(),
        ];
        lines.extend(commands.iter().map(ToString::to_string));
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        played(&lines)
    }

    /// Feeds `lines` to a new engine as a GUI does, waiting for the move
    /// after every `go` before sending anything else (the next command
    /// would otherwise end the search early), and returns the output
    /// without speeds and times.
    fn played(lines: &[&str]) -> Vec<String> {
        let (mut engine, captured) = engine();
        for line in lines {
            assert!(engine.handle(line), "{line}");
            if line.starts_with("go") {
                engine.wait();
            }
        }
        stable(&captured.lines())
    }

    /// Waits until the engine has written something, for up to ten
    /// seconds. A fixed pause is not enough on a busy machine.
    fn wait_for_output(captured: &Captured) {
        let started = Instant::now();
        while captured.lines().is_empty() {
            assert!(started.elapsed() < Duration::from_secs(10), "no output");
            thread::sleep(Duration::from_millis(1));
        }
    }

    const QUEEN_ENDING_AFTER_MOVES: &str =
        "position fen 7k/8/8/8/8/2K5/8/1Q6 w - - 10 30 moves b1c1 h8g8 c1b1";
    /// Perft position 6, a quiet middlegame, with either side to move.
    const MIDDLEGAME: &str = "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1";

    /// Limited strength is still given the game's history and the limits
    /// of `go`.
    #[test]
    fn limited_strength_gets_the_history_and_the_limits() {
        // The repetition is found only with the history: a draw, where the
        // same position as a bare FEN is lost.
        let strongest = format!("setoption name UCI_Elo value {ELO_MAX}");
        let with_history = weakened(2, &[&strongest, QUEEN_ENDING_AFTER_MOVES, GO]);
        assert!(
            with_history[with_history.len() - 2].contains(" score cp 0 "),
            "{with_history:?}"
        );
        assert_eq!(with_history.last().unwrap(), "bestmove g8h8");
        let bare = weakened(
            2,
            &[
                &strongest,
                "position fen 6k1/8/8/8/8/2K5/8/1Q6 b - - 13 31",
                GO,
            ],
        );
        assert!(!bare[bare.len() - 2].contains(" score cp 0 "), "{bare:?}");

        // A node limit cuts the passes short: one ply, where the weakest
        // setting unhurried looks two.
        let kiwipete = format!("position fen {KIWIPETE}");
        let weakest = format!("setoption name UCI_Elo value {ELO_MIN}");
        let hurried = weakened(2, &[&weakest, &kiwipete, "go nodes 1"]);
        assert!(
            hurried[hurried.len() - 2].starts_with("info depth 1 "),
            "{hurried:?}"
        );
        let calm = weakened(2, &[&weakest, &kiwipete, GO]);
        assert!(
            calm[calm.len() - 2].starts_with("info depth 2 "),
            "{calm:?}"
        );
    }

    /// The side to move thinks on its own clock. Each `go` here gives the
    /// mover ten minutes and the opponent nothing, with a depth that takes
    /// far longer than a millisecond: reading the wrong clock would cut the
    /// search off after the first depth.
    #[test]
    fn go_uses_the_clock_of_the_side_to_move() {
        for (side, go) in [
            ("w", "go wtime 600000 btime 0 depth 2"),
            ("b", "go wtime 0 btime 600000 depth 2"),
        ] {
            let lines = played(&[&format!("position fen {MIDDLEGAME} {side} - - 0 10"), go]);
            assert_eq!(lines.len(), 3, "{side}: {lines:?}");
            assert!(lines[1].starts_with("info depth 2 "));
        }
        // And the other way round: with nothing on its own clock the mover
        // answers at once, however much the opponent has.
        for (side, go) in [
            ("w", "go wtime 0 btime 600000"),
            ("b", "go wtime 600000 btime 0"),
        ] {
            let started = Instant::now();
            let lines = played(&[&format!("position fen {MIDDLEGAME} {side} - - 0 10"), go]);
            assert!(started.elapsed() < Duration::from_secs(5), "{side}");
            assert!(lines.last().unwrap().starts_with("bestmove "));
        }
        // A clock within `Move Overhead` (30 ms) gets no time at all: the
        // move comes from the first depth alone, every time.
        for go in ["go wtime 30 btime 600000", "go wtime 1 btime 600000 winc 9"] {
            let lines = played(&[&format!("position fen {MIDDLEGAME} w - - 0 10"), go]);
            assert_eq!(lines.len(), 2, "{go}: {lines:?}");
            assert!(lines[0].starts_with("info depth 1 "));
            assert!(lines[1].starts_with("bestmove "));
        }
    }

    /// `Move Overhead` reaches the clock. With five seconds kept back from a
    /// five-second move time there is a millisecond left, so the answer
    /// comes at once; with the default 30 ms the same `go` would think for
    /// almost five seconds.
    #[test]
    fn move_overhead_is_kept_back_from_the_clock() {
        let (mut engine, captured) = engine();
        engine.handle("setoption name Move Overhead value 5000");
        assert_eq!(engine.options().move_overhead_ms, 5_000);
        assert!(captured.lines().is_empty());
        let started = Instant::now();
        engine.handle(&format!("position fen {MIDDLEGAME} w - - 0 10"));
        engine.handle("go movetime 5000");
        engine.wait();
        assert!(started.elapsed() < Duration::from_secs(3));
        assert!(captured.lines().last().unwrap().starts_with("bestmove "));
        // And the other way: with nothing kept back, a move time is used,
        // so the search gets past the first depth.
        let lines = played(&[
            "setoption name Move Overhead value 0",
            &format!("position fen {MIDDLEGAME} w - - 0 10"),
            "go movetime 3000 depth 2",
        ]);
        assert!(lines.iter().any(|line| line.starts_with("info depth 2 ")));
    }

    /// Full strength draws no random numbers: a full-strength move played
    /// first leaves the weakened move that follows exactly as it would
    /// have been.
    #[test]
    fn full_strength_does_not_draw_random_numbers() {
        for seed in 1..=6 {
            let seed_option = format!("setoption name Seed value {seed}");
            let after_full_strength = played(&[
                &seed_option,
                "go depth 2",
                "setoption name UCI_LimitStrength value true",
                GO,
            ]);
            let alone = weakened(seed, &[GO]);
            assert_eq!(after_full_strength.last(), alone.last(), "seed {seed}");
        }
    }

    /// Which stream the engine draws from, and how each search's generator
    /// is taken from it, is part of what makes a logged seed replayable:
    /// the engine's move is the one the library gives for the first number
    /// of the strength stream of that seed.
    #[test]
    fn weakened_play_draws_from_the_strength_stream() {
        for seed in 1..=6 {
            let mut base = Rng::stream(seed, stream::STRENGTH);
            let mut rng = Rng::from_state(base.next_u64());
            let stop = AtomicBool::new(false);
            let expected = weakened_move(
                &Position::startpos(),
                &[],
                &HandCrafted,
                Weakening::for_elo(crate::search::ELO_DEFAULT),
                Limits::NONE,
                &stop,
                None,
                &mut rng,
            );
            let lines = weakened(seed, &[GO]);
            assert_eq!(
                lines.last().unwrap(),
                &bestmove_line(expected.outcome.best_move),
                "seed {seed}"
            );
        }
    }

    #[test]
    fn position_and_ucinewgame_end_a_running_search() {
        let (mut engine, captured) = engine();
        engine.handle(&format!("position fen {KIWIPETE}"));
        engine.handle("go infinite");
        engine.handle("position startpos");
        assert_eq!(
            best_moves(&captured),
            1,
            "ended before the position changed"
        );
        engine.handle("go infinite");
        engine.handle("ucinewgame");
        assert_eq!(best_moves(&captured), 2);
        // The second search was of the start position, not of Kiwipete.
        let last = captured.lines();
        let last = last
            .iter()
            .rev()
            .find(|line| line.starts_with("bestmove "))
            .unwrap();
        let best = last.strip_prefix("bestmove ").unwrap();
        assert!(find_legal_move(&Position::startpos(), best).is_some());
    }

    #[test]
    fn infinite_with_a_depth_still_waits_for_stop() {
        let (mut engine, captured) = engine();
        engine.handle("go infinite depth 1");
        wait_for_output(&captured);
        thread::sleep(Duration::from_millis(50));
        assert_eq!(best_moves(&captured), 0, "{:?}", captured.lines());
        // The depth limit was honoured: one depth and no more.
        assert_eq!(captured.lines().len(), 1);
        engine.handle("stop");
        assert_eq!(best_moves(&captured), 1);
    }

    /// A `go` whose limit is never reached, so the result does not depend
    /// on the machine: only depth and node limits are reproducible.
    const GO: &str = "go nodes 50000000";

    fn best_of(lines: &[String]) -> Vec<&String> {
        lines
            .iter()
            .filter(|line| line.starts_with("bestmove"))
            .collect()
    }

    #[test]
    fn limited_strength_plays_a_weakened_move() {
        let lines = weakened(1, &["go depth 9"]);
        // The seed line, then one `info` for the weakened choice (its own
        // shallow depth, whatever `go` asked for), then the move.
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines[0], "info string rng seed 1 (Seed)");
        assert!(
            lines[1].starts_with("info depth 3 score cp "),
            "{}",
            lines[1]
        );
        let best = lines[2].strip_prefix("bestmove ").unwrap();
        assert!(find_legal_move(&Position::startpos(), best).is_some());
        assert!(lines[1].ends_with(&format!(" pv {best}")));
    }

    #[test]
    fn a_chosen_seed_makes_weakened_play_reproducible() {
        let game = [GO, "position startpos moves e2e4", GO];
        assert_eq!(weakened(7, &game), weakened(7, &game));
        // Other seeds play other moves: of twenty, not all open the same.
        let openings: Vec<Vec<String>> = (1..=20).map(|seed| weakened(seed, &[GO])).collect();
        let first = best_of(&openings[0])[0].clone();
        assert!(
            openings.iter().any(|lines| *best_of(lines)[0] != first),
            "every seed played {first}"
        );
    }

    #[test]
    fn a_new_game_restarts_the_sequence_of_a_chosen_seed() {
        for seed in 1..=5 {
            let lines = weakened(seed, &[GO, "ucinewgame", GO]);
            let best = best_of(&lines);
            assert_eq!(best[0], best[1], "seed {seed}");
        }
        // Without a new game the sequence runs on: the same position is not
        // always answered with the same move.
        let differs = (1..=20).any(|seed| {
            let lines = weakened(seed, &[GO, GO]);
            let best = best_of(&lines);
            best[0] != best[1]
        });
        assert!(differs);
    }

    #[test]
    fn the_rating_sets_how_weakly_it_plays() {
        // The two ends of the range differ in how far they look, which the
        // `info` line shows.
        let weakest = format!("setoption name UCI_Elo value {ELO_MIN}");
        let low = weakened(3, &[&weakest, GO]);
        assert!(low[1].starts_with("info depth 2 "), "{}", low[1]);
        let strongest = format!("setoption name UCI_Elo value {ELO_MAX}");
        let high = weakened(3, &[&strongest, GO]);
        assert!(high[1].starts_with("info depth 6 "), "{}", high[1]);
        // A rating out of range is refused and the old one kept, the old
        // lowest settings included (400 up to 0.1.0, 730 in 0.3.0).
        for out in ["3000", "400", "730"] {
            let refused = weakened(3, &[&format!("setoption name UCI_Elo value {out}"), GO]);
            assert_eq!(
                refused[1],
                format!(
                    "info string UCI_Elo: expected a whole number from 830 to 2070, got `{out}`"
                )
            );
            assert_eq!(
                refused[2..],
                weakened(3, &[GO])[1..],
                "still the default rating"
            );
        }
        // Without `UCI_LimitStrength` the rating changes nothing.
        assert_eq!(
            stable(&session(&[&weakest, "go depth 3"])),
            stable(&session(&["go depth 3"]))
        );
    }

    /// The seed logged for a game, read back from an `info string`.
    fn logged_seed(line: &str) -> u32 {
        let rest = line.strip_prefix("info string rng seed ").unwrap();
        rest.split(' ').next().unwrap().parse().unwrap()
    }

    /// Without a chosen seed every game gets its own entropy seed, logged
    /// at `ucinewgame`. That one number is enough to replay the game, also
    /// the second game of a session, which is what a match tool plays: one
    /// engine process, `ucinewgame` between games.
    #[test]
    fn each_game_of_an_entropy_session_can_be_replayed() {
        let (mut engine, captured) = engine();
        engine.handle("setoption name UCI_LimitStrength value true");
        let mut games = Vec::new();
        for _ in 0..3 {
            engine.handle("ucinewgame");
            let seed = logged_seed(captured.lines().last().unwrap());
            assert_eq!(seed, engine.rng_seed());
            let mut moves = Vec::new();
            for position in ["position startpos", "position startpos moves e2e4 e7e5"] {
                engine.handle(position);
                engine.handle(GO);
                engine.wait();
                moves.push(captured.lines().last().unwrap().clone());
            }
            games.push((seed, moves));
        }
        // Whether the games had different seeds is left to chance and not
        // tested; what matters is that each can be replayed from its own.
        for (seed, moves) in games {
            let replay = weakened(
                seed,
                &[
                    "ucinewgame",
                    "position startpos",
                    GO,
                    "position startpos moves e2e4 e7e5",
                    GO,
                ],
            );
            let replayed: Vec<String> = best_of(&replay).into_iter().cloned().collect();
            assert_eq!(replayed, moves, "seed {seed}");
        }
    }

    #[test]
    fn full_strength_is_untouched_by_the_option_being_off() {
        let plain = stable(&session(&["go depth 3"]));
        let off = stable(&session(&[
            "setoption name UCI_LimitStrength value true",
            "setoption name UCI_LimitStrength value false",
            "go depth 3",
        ]));
        assert_eq!(off, plain);
        // And it is not the weakened search under another name.
        assert_ne!(weakened(1, &["go depth 3"])[2..], plain[..]);
    }

    #[test]
    fn isready_is_answered() {
        assert_eq!(session(&["isready"]), ["readyok"]);
        assert_eq!(session(&["isready", "isready"]), ["readyok", "readyok"]);
    }

    #[test]
    fn go_depth_searches_the_start_position() {
        let lines = session(&["position startpos", "go depth 3"]);
        let (outcome, nodes) = direct(crate::board::START_FEN, 3);
        assert_eq!(lines.len(), 4, "{lines:?}");
        // The selective depths: at depth 3 quiescence goes deeper than the
        // search.
        for (line, (depth, seldepth)) in lines.iter().zip([(1, 1), (2, 2), (3, 8)]) {
            assert!(
                line.starts_with(&format!("info depth {depth} seldepth {seldepth} score cp ")),
                "{line}"
            );
        }
        // Exactly the search a direct call makes: same nodes, same line.
        assert!(
            lines[2].contains(&format!(" nodes {nodes} ")),
            "{}",
            lines[2]
        );
        let pv: Vec<String> = outcome.pv.iter().map(ToString::to_string).collect();
        assert!(lines[2].ends_with(&format!(" pv {}", pv.join(" "))));
        assert_eq!(lines[3], bestmove_line(outcome.best_move));
    }

    #[test]
    fn a_new_engine_is_at_the_start_position() {
        assert_eq!(
            stable(&session(&["go depth 2"])),
            stable(&session(&["position startpos", "go depth 2"]))
        );
    }

    /// An `info` line without its speed and time, which vary from run to
    /// run.
    fn strip_time(line: &str) -> String {
        let words: Vec<&str> = line.split(' ').collect();
        let mut kept = Vec::new();
        let mut index = 0;
        while index < words.len() {
            if words[index] == "nps" || words[index] == "time" {
                index += 2;
            } else {
                kept.push(words[index]);
                index += 1;
            }
        }
        kept.join(" ")
    }

    fn stable(lines: &[String]) -> Vec<String> {
        lines.iter().map(|line| strip_time(line)).collect()
    }

    /// The move of a session's last `bestmove` line.
    fn last_best(lines: &[String]) -> String {
        lines
            .iter()
            .rev()
            .find_map(|line| line.strip_prefix("bestmove "))
            .unwrap()
            .to_string()
    }

    /// `UCI_ShowWDL` adds the chances after the score of every `info` line
    /// of a search, weakened ones included, and changes nothing else: the
    /// lines without them, and the move, are those of the plain search.
    #[test]
    fn show_wdl_adds_chances_and_changes_nothing_else() {
        let on = "setoption name UCI_ShowWDL value true";
        let limited = "setoption name UCI_LimitStrength value true";
        for setup in [&[][..], &["setoption name Seed value 7", limited]] {
            let mut plain: Vec<&str> = setup.to_vec();
            plain.push("go depth 3");
            let mut shown = vec![on];
            shown.extend(&plain);
            let (plain, shown) = (stable(&session(&plain)), stable(&session(&shown)));
            assert_eq!(plain.len(), shown.len());
            assert!(plain.iter().all(|line| !line.contains(" wdl ")));
            let mut seen = 0;
            for (plain, shown) in plain.iter().zip(&shown) {
                if !plain.starts_with("info depth ") {
                    assert_eq!(plain, shown);
                    continue;
                }
                let words: Vec<&str> = shown.split(' ').collect();
                let at = words.iter().position(|&word| word == "wdl").unwrap();
                // Straight after `score cp <n>` or `score mate <n>`.
                assert_eq!(words[at - 3], "score", "{shown}");
                let chances: Vec<u32> = words[at + 1..at + 4]
                    .iter()
                    .map(|word| word.parse().unwrap())
                    .collect();
                assert_eq!(chances.iter().sum::<u32>(), 1000, "{shown}");
                let without = [&words[..at], &words[at + 4..]].concat().join(" ");
                assert_eq!(&without, plain);
                seen += 1;
            }
            assert!(seen >= 1, "{shown:?}");
        }
    }

    /// `SearchStats` adds the statistics of a full-strength search before
    /// its `bestmove`, as `info string` lines, and changes nothing else. A
    /// weakened search has none to show.
    #[test]
    fn search_stats_are_sent_before_the_best_move() {
        let plain = stable(&session(&["go depth 3"]));
        let on = "setoption name SearchStats value true";
        let shown = stable(&session(&[on, "go depth 3"]));
        assert_eq!(shown.len(), plain.len() + 6, "{shown:?}");
        assert_eq!(shown[..3], plain[..3]);
        assert_eq!(shown[3], "info string stats depth 1 nodes 21");
        assert_eq!(shown[4], "info string stats depth 2 nodes 49 ebf 2.33");
        assert_eq!(shown[5], "info string stats depth 3 nodes 173 ebf 3.53");
        assert!(shown[6].starts_with("info string stats cutoffs "));
        assert!(shown[7].starts_with("info string stats qnodes "));
        assert!(shown[7].contains(" of 243 ("));
        assert!(shown[8].starts_with("info string stats table probes "));
        assert_eq!(shown[9], plain[3]);
        assert!(shown[9].starts_with("bestmove "));
        // The figures are those of the library's own search.
        let pos = Position::startpos();
        let mut table = TranspositionTable::new(HASH_DEFAULT).unwrap();
        let mut search = Search::new(&HandCrafted)
            .with_limits(Limits::depth(3))
            .with_table(&mut table);
        let _ = search.iterate(&pos, &mut |_| {});
        let own = stats_lines(&[], search.nodes(), &search.stats());
        assert_eq!(shown[6], format!("info string {}", own[0]));
        assert_eq!(shown[7], format!("info string {}", own[1]));
        assert_eq!(shown[8], format!("info string {}", own[2]));
        // Limited strength: the option is accepted and nothing is added.
        let limited = [
            "setoption name Seed value 7",
            "setoption name UCI_LimitStrength value true",
            "go depth 3",
        ];
        let mut with_stats = vec![on];
        with_stats.extend(limited);
        assert_eq!(stable(&session(&with_stats)), stable(&session(&limited)));
    }

    /// The node count of the last `info depth` line of `lines`.
    fn last_nodes(lines: &[String]) -> u64 {
        let line = lines.iter().rfind(|line| line.starts_with("info depth "));
        let words: Vec<&str> = line.unwrap().split(' ').collect();
        let at = words.iter().position(|&word| word == "nodes").unwrap();
        words[at + 1].parse().unwrap()
    }

    /// The `hashfull` of a line, if it has one.
    fn hashfull(line: &str) -> Option<u32> {
        let words: Vec<&str> = line.split(' ').collect();
        let at = words.iter().position(|&word| word == "hashfull")?;
        Some(words[at + 1].parse().unwrap())
    }

    /// Every `info` line of a full-strength search says how full the table
    /// is with that search's results: more as it goes on, and from 0 again
    /// in the next one. A weakened search has no table and says nothing.
    #[test]
    fn hashfull_follows_the_table() {
        // Deep enough to fill more than a thousandth of the table.
        const DEPTH: usize = 9;
        let go = &format!("go depth {DEPTH}");
        let lines = played(&[go, go, "ucinewgame", "go depth 1"]);
        let fills: Vec<u32> = lines
            .iter()
            .filter(|line| line.starts_with("info depth "))
            .map(|line| hashfull(line).unwrap())
            .collect();
        // Every depth, every depth again, and one after the new game.
        assert_eq!(fills.len(), 2 * DEPTH + 1);
        let (first, second) = (&fills[..DEPTH], &fills[DEPTH..2 * DEPTH]);
        assert!(first.is_sorted(), "{fills:?}");
        assert!(second.is_sorted(), "{fills:?}");
        assert_eq!(first[0], 0);
        let full = first[DEPTH - 1];
        assert!(full > 0 && full < 1000, "{fills:?}");
        assert!(second[0] < full, "{fills:?}");
        assert_eq!(fills[2 * DEPTH], 0);
        let weak = played(&["setoption name UCI_LimitStrength value true", "go depth 3"]);
        let info: Vec<&String> = weak
            .iter()
            .filter(|line| line.starts_with("info depth "))
            .collect();
        assert!(!info.is_empty());
        assert!(info.iter().all(|line| hashfull(line).is_none()), "{info:?}");
    }

    /// The transposition table is kept from one search of a game to the
    /// next and emptied by `ucinewgame`: the same search again is quicker,
    /// and after a new game it is the first search again, line for line.
    #[test]
    fn the_table_lasts_a_game_and_a_new_game_empties_it() {
        let go = "go depth 5";
        let first = stable(&played(&[go]));
        let twice = stable(&played(&[go, go]));
        assert_eq!(twice[..first.len()], first[..]);
        let again = &twice[first.len()..];
        assert_eq!(again.last(), first.last());
        assert!(last_nodes(again) * 4 < last_nodes(&first), "{again:?}");
        // A new game in between: the seed line it logs, then the first
        // search once more.
        let renewed = stable(&played(&[
            "setoption name Seed value 5",
            go,
            "ucinewgame",
            go,
        ]));
        let seed = "info string rng seed 5 (Seed)";
        assert_eq!(renewed[0], seed);
        assert_eq!(renewed[1..=first.len()], first[..]);
        assert_eq!(renewed[first.len() + 1], seed);
        assert_eq!(renewed[first.len() + 2..], first[..]);
    }

    /// `Clear Hash` empties the table: the search after it is the first
    /// search of the game again, line for line, in any letter case and
    /// whatever value is sent along. It says nothing and changes no
    /// option. Pressed during a search, it leaves that search alone and
    /// empties the table before the next one.
    #[test]
    fn clear_hash_empties_the_table() {
        let go = "go depth 5";
        let first = played(&[go]);
        for press in [
            "setoption name Clear Hash",
            "setoption name clear hash",
            "setoption name Clear Hash value true",
        ] {
            let lines = played(&[go, press, go]);
            assert_eq!(lines.len(), 2 * first.len(), "{press}");
            assert_eq!(lines[..first.len()], first[..], "{press}");
            assert_eq!(lines[first.len()..], first[..], "{press}");
        }
        // Pressed once, it empties once.
        let twice = played(&[go, go]);
        let pressed = played(&[go, "setoption name Clear Hash", go, go]);
        assert_eq!(pressed[first.len()..], twice[..]);
        // Before any search, and before a new game, it changes nothing.
        let press = "setoption name Clear Hash";
        assert_eq!(played(&[press, go]), first);
        let (mut engine, captured) = engine();
        engine.handle(press);
        // `engine()` starts with `UseNNUE` off; nothing else has moved.
        let untouched = Options {
            use_nnue: false,
            ..Options::default()
        };
        assert_eq!(engine.options, untouched);
        assert!(captured.lines().is_empty());
        // During a search: the search goes on with what it knows, and the
        // next one starts from nothing.
        engine.handle("go infinite");
        // Deep enough for the table to hold something that shows.
        let started = Instant::now();
        while captured.lines().len() < 10 {
            assert!(started.elapsed() < Duration::from_secs(60), "no depth 10");
            thread::sleep(Duration::from_millis(1));
        }
        engine.handle(press);
        assert!(engine.clear_table);
        engine.handle("stop");
        engine.wait();
        assert!(engine.table.lock().unwrap().hashfull() > 0);
        let before = captured.lines().len();
        engine.handle(go);
        engine.wait();
        assert_eq!(stable(&captured.lines()[before..]), first);
        assert!(!engine.clear_table);
    }

    /// `Hash` sizes the table from the next search on. A new size is a new,
    /// empty table; the same size again keeps what the table holds.
    #[test]
    fn hash_sizes_the_table() {
        let (mut engine, captured) = engine();
        assert_eq!(engine.table_mb, HASH_DEFAULT);
        let slots = |engine: &Engine| engine.table.lock().unwrap().len();
        assert_eq!(slots(&engine), 1 << 20);
        engine.handle("setoption name Hash value 2");
        // Not yet: an option applies from the next search.
        assert_eq!(slots(&engine), 1 << 20);
        engine.handle("go depth 4");
        engine.wait();
        assert_eq!((engine.table_mb, slots(&engine)), (2, 1 << 17));
        let first = last_nodes(&captured.lines());
        // The same size named again: the table is kept, so the search is
        // quicker.
        engine.handle("setoption name Hash value 2");
        engine.handle("go depth 4");
        engine.wait();
        assert!(last_nodes(&captured.lines()) * 2 < first);
        // Another size: an empty table, and the first search's work again.
        engine.handle("setoption name Hash value 1");
        engine.handle("go depth 4");
        engine.wait();
        assert_eq!((engine.table_mb, slots(&engine)), (1, 1 << 16));
        assert_eq!(last_nodes(&captured.lines()), first);
        // A size that is refused changes nothing.
        engine.handle("setoption name Hash value 0");
        engine.handle("go depth 1");
        engine.wait();
        assert_eq!(engine.table_mb, 1);
    }

    /// With `Variety` 0, the default, the root move is always the search's
    /// best, with the same output, whatever the seed.
    #[test]
    fn variety_0_plays_the_best_move() {
        let plain = stable(&session(&["go depth 3"]));
        assert_eq!(
            stable(&session(&["setoption name Variety value 0", "go depth 3"])),
            plain
        );
        for seed in 1..=3 {
            let lines = stable(&session(&[
                &format!("setoption name Seed value {seed}"),
                "setoption name Variety value 0",
                "go depth 3",
            ]));
            assert_eq!(lines[1..], plain[..], "seed {seed}");
        }
        assert_eq!(
            last_best(&plain),
            direct(crate::board::START_FEN, 3)
                .0
                .best_move
                .unwrap()
                .to_string()
        );
    }

    /// With a fixed `Seed` and `go depth`, a varied game is reproducible;
    /// over several seeds some move other than the best is played, and each
    /// time the engine says so and stays within `Variety`.
    #[test]
    fn variety_with_a_fixed_seed_is_reproducible_and_near_the_best() {
        let plain = stable(&session(&["go depth 3"]));
        let best = last_best(&plain);
        let start = Position::startpos();
        let best_score = direct(crate::board::START_FEN, 3).0.score;
        let mut varied = 0;
        for seed in 1..=12 {
            let game = [
                format!("setoption name Seed value {seed}"),
                "setoption name Variety value 60".to_string(),
                "go depth 3".to_string(),
            ];
            let game: Vec<&str> = game.iter().map(String::as_str).collect();
            let lines = stable(&session(&game));
            assert_eq!(lines, stable(&session(&game)), "seed {seed}");
            // Root only: after the seed line, the search's own lines are
            // exactly those of the plain search; only what follows differs.
            assert_eq!(lines[1..4], plain[..3], "seed {seed}");
            let played = last_best(&lines);
            if played != best {
                varied += 1;
                // An independent exact search of the move played puts it at
                // most 60 centipawns below the best move's score. It may
                // come out above it, since each check is a search of its
                // own; that counts as no loss.
                let mv = find_legal_move(&start, &played).unwrap();
                let mut next = start.clone();
                let _undo = next.make_move(mv);
                let score = -Search::new(&HandCrafted)
                    .with_history(&[start.hash()])
                    .reply_value(&next, 2);
                let loss = (best_score - score).max(0);
                assert!(loss <= 60, "seed {seed}: {played}");
                // The last `info` line is for the move played.
                // It keeps the selective depth of the search's last
                // iteration (8, as the third line of the plain search says).
                assert!(plain[2].starts_with("info depth 3 seldepth 8 "));
                let last_info = &lines[lines.len() - 2];
                assert!(
                    last_info.starts_with(&format!("info depth 3 seldepth 8 score cp {score} "))
                        && last_info.ends_with(&format!(" pv {played}")),
                    "{last_info}"
                );
                let note = lines
                    .iter()
                    .find(|line| line.starts_with("info string variety: "))
                    .unwrap();
                assert!(
                    note.starts_with(&format!(
                        "info string variety: {played} instead of {best}, {loss} cp below it, "
                    )),
                    "{note}"
                );
                let loss: i32 = note
                    .split(", ")
                    .nth(1)
                    .unwrap()
                    .split(' ')
                    .next()
                    .unwrap()
                    .parse()
                    .unwrap();
                assert!((0..=60).contains(&loss), "{note}");
            }
        }
        assert!(varied > 0, "no seed varied the move");
    }

    /// After the twelfth full move, and under `UCI_LimitStrength`, `Variety`
    /// changes nothing.
    #[test]
    fn variety_is_only_for_the_opening_at_full_strength() {
        let late =
            "position fen r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N1PN2/PP3PPP/R2QKB1R w KQ - 0 13";
        let plain = stable(&session(&[late, "go depth 3"]));
        for seed in 1..=4 {
            let lines = stable(&session(&[
                &format!("setoption name Seed value {seed}"),
                "setoption name Variety value 100",
                late,
                "go depth 3",
            ]));
            assert_eq!(lines[1..], plain[..], "seed {seed}");
        }
        // Limited strength draws exactly what it drew before: Variety adds
        // no draw of its own there. Over three moves an extra draw at the
        // first would shift the generators of the second and third.
        let moves = [
            GO,
            "position startpos moves e2e4",
            GO,
            "position startpos moves e2e4 e7e5",
            GO,
        ];
        for seed in 1..=3 {
            let mut with_variety = vec!["setoption name Variety value 100"];
            with_variety.extend(moves);
            assert_eq!(
                weakened(seed, &with_variety),
                weakened(seed, &moves),
                "seed {seed}"
            );
        }
    }

    #[test]
    fn position_plays_the_moves_it_is_given() {
        // After 1. e4 e5 2. Nf3 the position is this one.
        let after = "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2";
        let by_moves = session(&["position startpos moves e2e4 e7e5 g1f3", "go depth 2"]);
        let by_fen = session(&[&format!("position fen {after}"), "go depth 2"]);
        assert_eq!(stable(&by_moves), stable(&by_fen));
        assert_eq!(
            by_fen.last().unwrap(),
            &bestmove_line(direct(after, 2).0.best_move)
        );
    }

    #[test]
    fn position_from_a_fen_with_moves() {
        let lines = session(&[
            &format!("position fen {KIWIPETE} moves e2a6 b4c3"),
            "go depth 1",
        ]);
        let after = "r3k2r/p1ppqpb1/Bn2pnp1/3PN3/4P3/2p2Q1p/PPPB1PPP/R3K2R w KQkq - 0 2";
        assert_eq!(
            lines.last().unwrap(),
            &bestmove_line(direct(after, 1).0.best_move)
        );
    }

    #[test]
    fn an_illegal_move_refuses_the_whole_command() {
        // After 1. e4 it is Black's move: a rook jumping over its pawn, a
        // queen jumping over hers, a move for the wrong side, and text that
        // is not a move.
        for bad in ["a8a5", "d8d5", "d2d4", "banana", "e7e5q"] {
            let lines = session(&[
                &format!("position fen {KIWIPETE}"),
                &format!("position startpos moves e2e4 {bad} e7e5"),
                "go depth 1",
            ]);
            assert_eq!(
                lines[0],
                format!(
                    "info string position: illegal move {bad} (number 2 in the list); \
                     position unchanged"
                )
            );
            // Still Kiwipete, not the start position after 1. e4.
            assert_eq!(
                lines.last().unwrap(),
                &bestmove_line(direct(KIWIPETE, 1).0.best_move),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_bad_fen_is_reported_and_changes_nothing() {
        let lines = session(&[
            &format!("position fen {KIWIPETE}"),
            "position fen 8/8/8/8/8/8/8/8 w - - 0 1",
            "go depth 1",
        ]);
        assert!(
            lines[0].starts_with("info string position: invalid FEN (")
                && lines[0].ends_with("); position unchanged"),
            "{}",
            lines[0]
        );
        assert_eq!(
            lines.last().unwrap(),
            &bestmove_line(direct(KIWIPETE, 1).0.best_move)
        );
    }

    /// The moves of a `position` command are the game's history: a queen
    /// down, Black finds the repetition only because the engine remembers
    /// the positions the game went through.
    #[test]
    fn the_game_history_reaches_the_search() {
        let lines = session(&[
            "position fen 7k/8/8/8/8/2K5/8/1Q6 w - - 10 30 moves b1c1 h8g8 c1b1",
            "go depth 2",
        ]);
        assert!(
            lines[1].starts_with("info depth 2 seldepth 1 score cp 0 "),
            "{lines:?}"
        );
        assert_eq!(lines.last().unwrap(), "bestmove g8h8");
        // The same position given as a FEN has no history: Black is lost.
        let lines = session(&[
            "position fen 6k1/8/8/8/8/2K5/8/1Q6 b - - 13 31",
            "go depth 2",
        ]);
        assert!(!lines[1].contains("score cp 0 "), "{lines:?}");
    }

    #[test]
    fn ucinewgame_returns_to_the_start_position() {
        let lines = session(&[
            &format!("position fen {KIWIPETE}"),
            "ucinewgame",
            "go depth 1",
        ]);
        assert_eq!(
            lines.last().unwrap(),
            &bestmove_line(direct(crate::board::START_FEN, 1).0.best_move)
        );
    }

    #[test]
    fn no_legal_move_gives_the_null_move() {
        let mated = session(&[
            "position fen R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1",
            "go depth 3",
        ]);
        assert!(
            mated[0].starts_with("info depth 1 score mate 0 "),
            "{mated:?}"
        );
        assert_eq!(mated.last().unwrap(), "bestmove 0000");
        let stalemate = session(&["position fen 7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", "go depth 3"]);
        assert!(stalemate[0].starts_with("info depth 1 score cp 0 "));
        assert_eq!(stalemate.last().unwrap(), "bestmove 0000");
    }

    #[test]
    fn mate_scores_are_reported_in_moves() {
        let lines = session(&["position fen 7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", "go depth 5"]);
        // Proven at depth 3, where the search stops by itself.
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(lines[2].starts_with("info depth 3 seldepth 6 score mate 2 "));
    }

    /// `go searchmoves` restricts the search to the moves named: the
    /// answer and every line shown start with one of them.
    #[test]
    fn searchmoves_restricts_the_search() {
        let free = session(&["go depth 3"]);
        assert_eq!(free.last().unwrap(), "bestmove d2d4");
        let lines = session(&["go depth 3 searchmoves a2a3 h2h4"]);
        assert_eq!(lines.len(), 4, "{lines:?}");
        let best = lines.last().unwrap().strip_prefix("bestmove ").unwrap();
        assert!(["a2a3", "h2h4"].contains(&best), "{best}");
        for line in &lines[..3] {
            let first = line
                .split(" pv ")
                .nth(1)
                .unwrap()
                .split(' ')
                .next()
                .unwrap();
            assert!(["a2a3", "h2h4"].contains(&first), "{line}");
        }
        // One move: that move. The order of the parameters does not matter.
        let one = session(&["go searchmoves g1f3 depth 2"]);
        assert_eq!(one.last().unwrap(), "bestmove g1f3");
        // The next search is not restricted any more.
        let again = session(&["go searchmoves a2a3 depth 2", "go depth 3"]);
        assert_eq!(again.last().unwrap(), "bestmove d2d4");
    }

    /// A word of `searchmoves` that is no legal move is reported and left
    /// out; if none is left, every move is searched.
    #[test]
    fn searchmoves_that_are_not_legal_are_reported() {
        let lines = session(&["go depth 2 searchmoves e2e5 a2a3 xyz a2a3"]);
        assert_eq!(
            lines[..2],
            [
                "info string go: searchmoves: e2e5 is not a legal move here; left out",
                "info string go: searchmoves: xyz is not a legal move here; left out",
            ]
        );
        assert_eq!(lines.last().unwrap(), "bestmove a2a3");
        let none = session(&["go depth 2 searchmoves e7e5"]);
        assert_eq!(
            none[..2],
            [
                "info string go: searchmoves: e7e5 is not a legal move here; left out",
                "info string go: searchmoves names no legal move; searching all moves",
            ]
        );
        assert_eq!(none.last().unwrap(), "bestmove d2d4");
        // A move that is illegal only because it leaves the king in check.
        let pinned = session(&[
            "position fen 4k3/4r3/8/8/8/8/4N3/4K3 w - - 0 1",
            "go depth 2 searchmoves e2c3 e1d1",
        ]);
        assert!(
            pinned[0].contains("e2c3 is not a legal move here"),
            "{pinned:?}"
        );
        assert_eq!(pinned.last().unwrap(), "bestmove e1d1");
    }

    /// A weakened search chooses among all moves and says so.
    #[test]
    fn searchmoves_is_not_used_with_limited_strength() {
        let lines = session(&[
            "setoption name UCI_LimitStrength value true",
            "setoption name Seed value 7",
            "ucinewgame",
            "go depth 2 searchmoves a2a3",
        ]);
        assert!(
            lines.contains(
                &"info string go: searchmoves is not used with UCI_LimitStrength".to_string()
            ),
            "{lines:?}"
        );
        assert!(lines.last().unwrap().starts_with("bestmove "));
    }

    #[test]
    fn a_node_limit_ends_the_search() {
        let lines = session(&[&format!("position fen {KIWIPETE}"), "go nodes 2000"]);
        let best = lines.last().unwrap();
        assert!(best.starts_with("bestmove ") && best != "bestmove 0000");
        // Depth 1 always completes; the limit stops the search soon after.
        assert!(lines.len() >= 2 && lines.len() <= 3, "{lines:?}");
    }

    #[test]
    fn a_move_time_ends_the_search() {
        let started = Instant::now();
        let lines = session(&[&format!("position fen {KIWIPETE}"), "go movetime 100"]);
        assert!(lines.last().unwrap().starts_with("bestmove "));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    /// The number of `bestmove` lines written so far.
    fn best_moves(captured: &Captured) -> usize {
        captured
            .lines()
            .iter()
            .filter(|line| line.starts_with("bestmove"))
            .count()
    }

    #[test]
    fn an_infinite_search_answers_only_when_stopped() {
        // Mate in one: the search itself is over in an instant, yet the
        // answer must wait for `stop`.
        let (mut engine, captured) = engine();
        engine.handle("position fen 6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1");
        engine.handle("go infinite");
        wait_for_output(&captured);
        assert!(captured.lines()[0].starts_with("info depth 1 seldepth 1 score mate 1 "));
        // The search is over (a mate is proven), yet no move is announced.
        thread::sleep(Duration::from_millis(50));
        assert_eq!(best_moves(&captured), 0, "{:?}", captured.lines());
        // It still answers other commands meanwhile.
        engine.handle("isready");
        assert_eq!(captured.lines().last().unwrap(), "readyok");
        engine.handle("stop");
        assert_eq!(captured.lines().last().unwrap(), "bestmove a1a8");
        assert_eq!(best_moves(&captured), 1);
    }

    /// A ponder search holds its answer until `stop`, even when the search
    /// itself is over (a depth limit, a mate), and answers other commands
    /// meanwhile; `stop` gives exactly one `bestmove`.
    #[test]
    fn go_ponder_answers_only_when_stopped() {
        let (mut engine, captured) = engine();
        engine.handle("position fen 6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1");
        engine.handle("go ponder depth 1");
        wait_for_output(&captured);
        thread::sleep(Duration::from_millis(50));
        assert_eq!(best_moves(&captured), 0, "{:?}", captured.lines());
        engine.handle("isready");
        assert_eq!(captured.lines().last().unwrap(), "readyok");
        engine.handle("stop");
        assert_eq!(captured.lines().last().unwrap(), "bestmove a1a8");
        assert_eq!(best_moves(&captured), 1);
    }

    /// Waits up to ten seconds for a line starting with `prefix`.
    fn wait_for_line(captured: &Captured, prefix: &str) {
        let started = Instant::now();
        while !captured.lines().iter().any(|line| line.starts_with(prefix)) {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "no `{prefix}` line: {:?}",
                captured.lines()
            );
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// A ponder search ignores the clock it is sent. With a millisecond
    /// left a plain `go` searches the first depth only (and a weakened one
    /// its first pass); a ponder search goes on past it, to depth 5 at full
    /// strength and through every pass of the strongest weakening, and
    /// still waits for `stop`.
    #[test]
    fn go_ponder_runs_without_the_clock() {
        let (mut engine, captured) = engine();
        engine.handle("go ponder wtime 1 btime 1");
        wait_for_line(&captured, "info depth 5 ");
        assert_eq!(best_moves(&captured), 0, "{:?}", captured.lines());
        engine.handle("stop");
        assert_eq!(best_moves(&captured), 1, "{:?}", captured.lines());

        let deepest = Weakening::for_elo(ELO_MAX).depth;
        assert!(deepest >= 2, "{deepest}");
        let (mut engine, captured) = self::engine();
        engine.handle("setoption name UCI_LimitStrength value true");
        engine.handle(&format!("setoption name UCI_Elo value {ELO_MAX}"));
        engine.handle("go ponder wtime 1 btime 1");
        // A weakened search reports once, when its passes are over.
        wait_for_output(&captured);
        assert!(
            captured.lines()[0].starts_with(&format!("info depth {deepest} ")),
            "{:?}",
            captured.lines()
        );
        thread::sleep(Duration::from_millis(20));
        assert_eq!(best_moves(&captured), 0, "{:?}", captured.lines());
        engine.handle("stop");
        assert_eq!(best_moves(&captured), 1, "{:?}", captured.lines());
    }

    /// Whatever ends a ponder search ends it with one `bestmove`: a new
    /// `go` (whose own search then answers), `position`, `ucinewgame`,
    /// `quit` and the end of the input.
    #[test]
    fn every_way_out_of_pondering_answers_once() {
        let ends: [&[&str]; 4] = [
            &["go depth 1"],
            &["position startpos moves e2e4"],
            &["ucinewgame"],
            &["quit"],
        ];
        for end in ends {
            let (mut engine, captured) = engine();
            engine.handle("go ponder");
            thread::sleep(Duration::from_millis(20));
            for line in end {
                engine.handle(line);
            }
            engine.wait();
            let expected = if end[0].starts_with("go") { 2 } else { 1 };
            assert_eq!(best_moves(&captured), expected, "{end:?}");
        }
        let (mut engine, captured) = engine();
        engine.handle("go ponder depth 2");
        engine.wait();
        assert_eq!(best_moves(&captured), 1, "end of input");
    }

    /// Waits up to five seconds for the engine's next `bestmove`, the
    /// `count`th in all.
    fn wait_for_best_move(captured: &Captured, count: usize) {
        let started = Instant::now();
        while best_moves(captured) < count {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "{:?}",
                captured.lines()
            );
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// At `ponderhit` the clock starts: the search gets the time a plain
    /// `go` with the same parameters would, counted from the `ponderhit`.
    /// Counted from the `go`, 300 ms of a 400 ms move would be gone.
    #[test]
    fn ponderhit_starts_the_clock_then() {
        let (mut engine, captured) = engine();
        engine.handle(&format!("position fen {KIWIPETE}"));
        engine.handle("go ponder movetime 400");
        thread::sleep(Duration::from_millis(300));
        assert_eq!(best_moves(&captured), 0);
        let hit = Instant::now();
        engine.handle("ponderhit");
        wait_for_best_move(&captured, 1);
        // 400 ms less the 30 ms of `Move Overhead`, less some slack.
        let took = hit.elapsed();
        assert!(took >= Duration::from_millis(300), "{took:?}");
        engine.wait();
        assert_eq!(best_moves(&captured), 1);
    }

    /// A ponder search that is already over answers at `ponderhit` at once.
    #[test]
    fn ponderhit_after_the_search_is_over_answers_at_once() {
        let (mut engine, captured) = engine();
        engine.handle("position fen 6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1");
        engine.handle("go ponder depth 1 wtime 60000 btime 60000");
        wait_for_output(&captured);
        thread::sleep(Duration::from_millis(50));
        assert_eq!(best_moves(&captured), 0);
        engine.handle("ponderhit");
        wait_for_best_move(&captured, 1);
        assert_eq!(captured.lines().last().unwrap(), "bestmove a1a8");
    }

    /// A ponder search that a plain `go` would not hold (a depth, node or
    /// mate limit, with no clock) answers by itself after `ponderhit`,
    /// without `stop`.
    #[test]
    fn ponderhit_releases_a_search_with_any_limit() {
        for go in [
            "go ponder depth 2",
            "go ponder nodes 5000",
            "go ponder mate 1",
        ] {
            let (mut engine, captured) = engine();
            engine.handle("position fen 6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1");
            engine.handle(go);
            wait_for_output(&captured);
            thread::sleep(Duration::from_millis(50));
            assert_eq!(best_moves(&captured), 0, "{go}");
            engine.handle("ponderhit");
            wait_for_best_move(&captured, 1);
            assert_eq!(captured.lines().last().unwrap(), "bestmove a1a8", "{go}");
        }
    }

    /// With `infinite`, or nothing at all to end it, the search still
    /// answers only at `stop` after `ponderhit`.
    #[test]
    fn ponderhit_keeps_an_endless_search_held() {
        for go in [
            "go ponder infinite",
            "go ponder",
            "go ponder infinite wtime 100",
        ] {
            let (mut engine, captured) = engine();
            engine.handle("position fen 6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1");
            engine.handle(go);
            wait_for_output(&captured);
            engine.handle("ponderhit");
            thread::sleep(Duration::from_millis(50));
            assert_eq!(best_moves(&captured), 0, "{go}");
            engine.handle("stop");
            assert_eq!(best_moves(&captured), 1, "{go}");
        }
    }

    /// `ponderhit` with no ponder search running is reported and changes
    /// nothing: with no search, during an ordinary one, after `stop`, and a
    /// second time.
    #[test]
    fn ponderhit_without_a_ponder_search_is_reported() {
        const IGNORED: &str = "info string ponderhit: no ponder search; ignored";
        let (mut engine, captured) = engine();
        engine.handle("ponderhit");
        assert_eq!(captured.lines(), [IGNORED]);

        let (mut engine, captured) = self::engine();
        engine.handle("go infinite");
        engine.handle("ponderhit");
        assert!(captured.lines().contains(&IGNORED.to_string()));
        thread::sleep(Duration::from_millis(20));
        assert_eq!(best_moves(&captured), 0);
        engine.handle("stop");
        assert_eq!(best_moves(&captured), 1);

        let (mut engine, captured) = self::engine();
        engine.handle("go ponder");
        engine.handle("stop");
        engine.handle("ponderhit");
        assert_eq!(captured.lines().last().unwrap(), IGNORED);
        assert_eq!(best_moves(&captured), 1);

        let (mut engine, captured) = self::engine();
        engine.handle("go ponder movetime 50");
        engine.handle("ponderhit");
        engine.handle("ponderhit");
        engine.wait();
        assert!(captured.lines().contains(&IGNORED.to_string()));
        assert_eq!(best_moves(&captured), 1);
    }

    /// After `ponderhit` a weakened search and a varied one answer once,
    /// without `stop`. The varied search has no depth limit, so it answers
    /// only because the clock `ponderhit` starts reaches it. That the
    /// weakened passes and the checks of a varied move read a deadline cell
    /// is tested in `search::weaken` and `search::variety`; this test does
    /// not time them.
    #[test]
    fn ponderhit_reaches_weakened_and_varied_searches() {
        for option in [
            "setoption name UCI_LimitStrength value true",
            "setoption name Variety value 100",
        ] {
            let (mut engine, captured) = engine();
            engine.handle(option);
            engine.handle("go ponder movetime 200");
            thread::sleep(Duration::from_millis(50));
            assert_eq!(best_moves(&captured), 0, "{option}");
            engine.handle("ponderhit");
            wait_for_best_move(&captured, 1);
            engine.wait();
            assert_eq!(best_moves(&captured), 1, "{option}");
        }
    }

    /// With `Ponder` on, a full-strength answer names the reply its line
    /// expects: the second move of the line, legal after the first, with
    /// every `info` line as without it. Off (the default) the answer is as
    /// it always was, and a weakened answer names none.
    #[test]
    fn ponder_names_the_expected_reply() {
        let (outcome, _) = direct(crate::board::START_FEN, 3);
        let plain = played(&["go depth 3"]);
        assert_eq!(plain.last().unwrap(), &bestmove_line(outcome.best_move));
        let named = played(&["setoption name Ponder value true", "go depth 3"]);
        let [first, second, ..] = outcome.pv.as_slice() else {
            panic!("a line of two moves at least: {:?}", outcome.pv);
        };
        assert_eq!(
            named.last().unwrap(),
            &format!("bestmove {first} ponder {second}")
        );
        assert_eq!(named[..named.len() - 1], plain[..plain.len() - 1]);
        let mut pos = Position::startpos();
        let _undo = pos.make_move(*first);
        assert!(find_legal_move(&pos, &second.to_string()).is_some());
        let weak = played(&[
            "setoption name Ponder value true",
            "setoption name UCI_LimitStrength value true",
            "go depth 3",
        ]);
        assert!(weak.last().unwrap().starts_with("bestmove "));
        assert!(!weak.last().unwrap().contains(" ponder "), "{weak:?}");
    }

    /// While `Variety` applies (the first twelve full moves) no reply is
    /// named, whether the move played is the best one or not; after it, a
    /// reply is named again.
    #[test]
    fn ponder_names_no_reply_while_variety_applies() {
        // Black's queen on g5 hangs: only taking it is within 1 cp of the
        // best, so `Variety` keeps the best move, whose line has a reply.
        // From the start position `Variety` 100 often plays another move.
        let hanging_queen = "position fen             r3k2r/p1pp1pb1/bn2pnp1/3PN1q1/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        for (variety, position) in [(1, hanging_queen), (100, "position startpos")] {
            for seed in 1..=5 {
                let early = played(&[
                    &format!("setoption name Seed value {seed}"),
                    &format!("setoption name Variety value {variety}"),
                    "setoption name Ponder value true",
                    position,
                    "go depth 3",
                ]);
                assert!(early.last().unwrap().starts_with("bestmove "));
                assert!(
                    !early.last().unwrap().contains(" ponder "),
                    "{variety} {early:?}"
                );
            }
        }
        // The same capture is named with its reply without `Variety`.
        let plain = played(&[
            "setoption name Ponder value true",
            hanging_queen,
            "go depth 3",
        ]);
        assert!(
            plain.last().unwrap().starts_with("bestmove d2g5 ponder "),
            "{plain:?}"
        );
        // Perft position 6 at move 20, where `Variety` no longer applies.
        let late_position = format!("position fen {MIDDLEGAME} w - - 0 20");
        let late = played(&[
            "setoption name Variety value 100",
            "setoption name Ponder value true",
            &late_position,
            "go depth 3",
        ]);
        assert!(late.last().unwrap().contains(" ponder "), "{late:?}");
    }

    /// A full-strength ponder search draws no random numbers either.
    #[test]
    fn pondering_does_not_draw_random_numbers() {
        for seed in 1..=3 {
            let seed_option = format!("setoption name Seed value {seed}");
            let after_pondering = played(&[
                &seed_option,
                "go ponder depth 2",
                "setoption name UCI_LimitStrength value true",
                GO,
            ]);
            let alone = weakened(seed, &[GO]);
            assert_eq!(after_pondering.last(), alone.last(), "seed {seed}");
        }
    }

    #[test]
    fn a_bare_go_is_infinite() {
        let (mut engine, captured) = engine();
        engine.handle("position fen 6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1");
        engine.handle("go");
        wait_for_output(&captured);
        thread::sleep(Duration::from_millis(50));
        assert_eq!(best_moves(&captured), 0);
        engine.handle("stop");
        assert_eq!(captured.lines().last().unwrap(), "bestmove a1a8");
    }

    #[test]
    fn stop_ends_a_long_search_promptly() {
        let (mut engine, captured) = engine();
        engine.handle(&format!("position fen {KIWIPETE}"));
        engine.handle("go infinite");
        thread::sleep(Duration::from_millis(50));
        let stopping = Instant::now();
        engine.handle("stop");
        assert!(stopping.elapsed() < Duration::from_secs(2));
        let last = captured.lines().last().unwrap().clone();
        assert!(last.starts_with("bestmove ") && last != "bestmove 0000");
        assert_eq!(best_moves(&captured), 1);
    }

    #[test]
    fn stop_without_a_search_says_nothing() {
        assert!(session(&["stop", "stop"]).is_empty());
        // And after a search has finished it does not report a second time.
        let lines = session(&["go depth 1", "stop"]);
        assert_eq!(
            lines
                .iter()
                .filter(|line| line.starts_with("bestmove"))
                .count(),
            1
        );
    }

    #[test]
    fn a_second_go_ends_the_first() {
        let (mut engine, captured) = engine();
        engine.handle(&format!("position fen {KIWIPETE}"));
        engine.handle("go infinite");
        engine.handle("go depth 1");
        engine.wait();
        // One answer from each search, never two searches at once.
        assert_eq!(best_moves(&captured), 2);
    }

    #[test]
    fn quit_ends_the_engine_and_any_search() {
        let (mut engine, captured) = engine();
        assert!(engine.handle("isready"));
        engine.handle(&format!("position fen {KIWIPETE}"));
        engine.handle("go infinite");
        assert!(!engine.handle("quit"));
        assert_eq!(best_moves(&captured), 1, "the search was ended first");
    }

    #[test]
    fn what_is_not_understood_is_said_so() {
        assert_eq!(
            session(&["hello there"]),
            ["info string unknown command: hello there"]
        );
        assert_eq!(
            session(&["position e2e4"]),
            [
                "info string position: expected `startpos` or `fen <fen>`, then optionally `moves ...`"
            ]
        );
        assert_eq!(
            session(&["setoption name Nonsense value 3"]),
            ["info string unknown option: Nonsense"]
        );
        assert!(session(&["", "   "]).is_empty());
    }

    /// `d` draws the position the next `go` would search.
    #[test]
    fn d_shows_the_board_the_fen_the_key_and_the_checkers() {
        let lines = session(&["position startpos moves e2e4", "d"]);
        let after_e4 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
        let key = Position::from_fen(after_e4).unwrap().hash();
        assert_eq!(lines.len(), 12, "{lines:?}");
        assert_eq!(lines[0], "info string 8 r n b q k b n r");
        assert_eq!(lines[4], "info string 4 . . . . P . . .");
        assert_eq!(lines[8], "info string + a b c d e f g h");
        assert_eq!(lines[9], format!("info string fen: {after_e4}"));
        assert_eq!(lines[10], format!("info string key: {key:016x}"));
        assert_eq!(lines[11], "info string checkers: -");
        // A double check: both checking pieces are named.
        let double = "position fen 4k3/8/3N4/8/8/8/8/4R1K1 b - - 0 1";
        let lines = session(&[double, "d"]);
        assert_eq!(lines[11], "info string checkers: e1 d6");
    }

    /// `eval` sends what the `eval` command of the binary prints.
    #[test]
    fn eval_shows_the_evaluation_of_the_current_position() {
        let after_e4 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
        // The hand-crafted evaluation's seven lines, then the three of
        // the network that comes with the engine, whether `UseNNUE` is on
        // (a new engine) or off (`session`).
        let pos = Position::from_fen(after_e4).unwrap();
        let mut expected = eval::report(&pos);
        assert_eq!(expected.len(), 7);
        expected.extend(eval::network_report(embedded().network(), &pos));
        let expected: Vec<String> = expected
            .iter()
            .map(|line| format!("info string {line}"))
            .collect();
        assert_eq!(expected.len(), 10);
        assert_eq!(session(&["position startpos moves e2e4", "eval"]), expected);
        let (mut engine, captured) = default_engine();
        engine.handle("position startpos moves e2e4");
        engine.handle("eval");
        assert_eq!(captured.lines(), expected);
        assert!(expected.contains(&"info string total for White: +40".to_owned()));
        assert!(expected.contains(&"info string network: 128 hidden units".to_owned()));
    }

    /// With a file's network loaded, used or not, `eval` adds that
    /// network's three lines; without a file, those of the network that
    /// comes with the engine.
    #[test]
    fn eval_adds_the_loaded_networks_score() {
        let (net, file) = net_file("engine-eval", 0);
        let path = file.path().to_str().unwrap();
        let pos = Position::from_fen(KIWIPETE).unwrap();
        let mut expected = eval::report(&pos);
        expected.extend(eval::network_report(&net, &pos));
        let expected: Vec<String> = expected
            .iter()
            .map(|line| format!("info string {line}"))
            .collect();
        assert_eq!(expected.len(), 10);
        let position = GO_KIWIPETE[0];
        for use_nnue in ["true", "false"] {
            let lines = session(&[
                &format!("setoption name EvalFile value {path}"),
                &format!("setoption name UseNNUE value {use_nnue}"),
                position,
                "eval",
            ]);
            assert_eq!(lines[1..], expected, "UseNNUE {use_nnue}");
        }
        // Without the file, the network that comes with the engine.
        let mut embedded_lines = eval::report(&pos);
        embedded_lines.extend(eval::network_report(embedded().network(), &pos));
        let embedded_lines: Vec<String> = embedded_lines
            .iter()
            .map(|line| format!("info string {line}"))
            .collect();
        assert_eq!(embedded_lines[..7], expected[..7]);
        assert_ne!(embedded_lines[7..], expected[7..]);
        let lines = session(&[
            &format!("setoption name EvalFile value {path}"),
            "setoption name EvalFile value <empty>",
            position,
            "eval",
        ]);
        assert_eq!(lines[1..], embedded_lines);
    }

    /// Neither command ends a search or changes what it finds, and their
    /// blocks arrive whole.
    #[test]
    fn d_and_eval_leave_a_running_search_alone() {
        let plain = played(&["go depth 3"]);
        let (mut engine, captured) = engine();
        engine.handle("go depth 3");
        engine.handle("d");
        engine.handle("eval");
        engine.wait();
        let lines = captured.lines();
        let start = lines
            .iter()
            .position(|line| line == "info string 8 r n b q k b n r")
            .unwrap();
        assert_eq!(lines[start + 8], "info string + a b c d e f g h");
        assert_eq!(lines[start + 11], "info string checkers: -");
        let search: Vec<String> = lines
            .iter()
            .filter(|line| !line.starts_with("info string "))
            .cloned()
            .collect();
        assert_eq!(stable(&search), plain);
    }

    #[test]
    fn every_line_of_output_is_protocol() {
        let lines = session(&[
            "uci",
            "isready",
            "nonsense",
            "d",
            "eval",
            "position startpos moves e2e4",
            "go depth 2",
        ]);
        for line in &lines {
            let first = line.split(' ').next().unwrap();
            assert!(
                ["id", "uciok", "readyok", "info", "bestmove", "option"].contains(&first),
                "{line}"
            );
        }
    }

    #[test]
    fn the_loop_runs_until_quit() {
        let captured = Captured::default();
        let input = "uci\nisready\nposition startpos\ngo depth 2\nquit\nisready\n";
        run(input.as_bytes(), Box::new(captured.clone())).unwrap();
        let lines = captured.lines();
        assert!(lines.contains(&"uciok".to_string()));
        // `quit` stops the search, which still reports, and nothing after
        // `quit` is read.
        assert_eq!(lines.iter().filter(|line| *line == "readyok").count(), 1);
        assert!(lines.last().unwrap().starts_with("bestmove "));
    }

    /// Bytes that are not UTF-8 spoil one line, not the session: the line
    /// is reported like anything else that is not understood, the commands
    /// after it are read, and a search that was running still reports.
    #[test]
    fn input_that_is_not_utf8_is_survived() {
        let captured = Captured::default();
        let mut input = b"go depth 2\n".to_vec();
        input.extend_from_slice(b"\xff\xfe junk\n");
        input.extend_from_slice(b"setoption name Hash value caf\xe9\n");
        input.extend_from_slice(b"isready\n");
        run(input.as_slice(), Box::new(captured.clone())).unwrap();
        let lines = captured.lines();
        assert_eq!(best_moves(&captured), 1, "{lines:?}");
        assert!(lines.contains(&"readyok".to_string()));
        assert!(
            lines.contains(&"info string unknown command: \u{fffd}\u{fffd} junk".to_string()),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("info string Hash: expected")),
            "{lines:?}"
        );
    }

    /// A reader that fails after its first line.
    struct Failing(bool);

    impl io::Read for Failing {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.0 {
                return Err(io::Error::other("the pipe broke"));
            }
            self.0 = true;
            let line = b"go depth 2\n";
            buffer[..line.len()].copy_from_slice(line);
            Ok(line.len())
        }
    }

    #[test]
    fn a_read_error_ends_the_loop_after_the_search_has_reported() {
        let captured = Captured::default();
        let result = run(
            io::BufReader::new(Failing(false)),
            Box::new(captured.clone()),
        );
        assert_eq!(result.unwrap_err().to_string(), "the pipe broke");
        assert_eq!(best_moves(&captured), 1, "{:?}", captured.lines());
    }

    #[test]
    fn at_the_end_of_input_the_search_is_allowed_to_finish() {
        let captured = Captured::default();
        // With `UseNNUE` off, so that the answer is the hand-crafted
        // search's, which `direct` makes.
        run(
            "setoption name UseNNUE value false\nposition startpos\ngo depth 3\n".as_bytes(),
            Box::new(captured.clone()),
        )
        .unwrap();
        let lines = captured.lines();
        // All three depths, not a search cut off at the first.
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert_eq!(
            lines[3],
            bestmove_line(direct(crate::board::START_FEN, 3).0.best_move)
        );

        // An infinite search cannot finish by itself, so it is stopped.
        let captured = Captured::default();
        run("go infinite\n".as_bytes(), Box::new(captured.clone())).unwrap();
        assert!(captured.lines().last().unwrap().starts_with("bestmove "));
    }
}
