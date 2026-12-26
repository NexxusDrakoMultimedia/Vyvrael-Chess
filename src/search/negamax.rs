// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Negamax search with alpha-beta pruning.
//!
//! Negamax is minimax written once for both sides: a position's value for
//! the side to move is the best, over its moves, of the *negated* value of
//! the position that move leads to. Alpha-beta skips moves that cannot
//! change the result: `alpha` is the score the side to move is already sure
//! of, `beta` the score the opponent can already hold it to, and once a move
//! scores at least `beta` the opponent would never allow this position, so
//! the remaining moves need not be looked at.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::correction::Corrections;
use super::history::{Continuation, ContinuationHistory, History, QuietScores, bonus};
#[cfg(test)]
use super::ordering::is_tactical;
use super::ordering::{
    Killers, MovePicker, QuiescencePicker, gain, is_quiet, loses_material, loses_more_than,
    table_move_first,
};
use super::{
    Bound, DECIDED_BOUND, DRAW, DeadlineCell, Entry, INFINITY, Limits, MATE, MATE_BOUND, MAX_PLY,
    SearchStats, TranspositionTable, Tunables, fifty_moves_reached, insufficient_material,
    is_repetition, mate_in, mated_in, moves_to_mate, tablebase_win_in,
};
use crate::attacks::{bishop_attacks, knight_attacks, pawn_attacks, rook_attacks};
use crate::board::{Color, Move, MoveKind, PieceKind, Position, Square};
use crate::eval::nnue::{self, Accumulator, Network};
use crate::eval::{Evaluator, Score};
use crate::movegen::{MoveList, is_pseudo_legal, legal_moves, noisy_moves, pseudo_legal_moves};
use crate::syzygy::{Tables, Wdl};

/// What a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The value of the position for the side to move.
    pub score: Score,
    /// The move that achieves it, or `None` when the side to move has no
    /// legal move (checkmate or stalemate).
    pub best_move: Option<Move>,
    /// The principal variation: the line of best play for both sides that
    /// the score comes from, starting with `best_move`. It is shorter than
    /// the search depth when the line ends early in a mate or a draw, and
    /// can be longer where a position in check was searched a ply deeper
    /// (check extensions).
    pub pv: Vec<Move>,
}

/// Progress after one completed iteration of [`Search::iterate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The depth just completed, in plies.
    pub depth: u32,
    /// The selective depth: how many plies from the root the deepest
    /// position of this iteration was, quiescence search included. It is 0
    /// when the root has no legal move.
    pub seldepth: u32,
    /// The score at that depth, for the side to move.
    pub score: Score,
    /// Positions visited since the search began, over all iterations.
    pub nodes: u64,
    /// Time since the search began.
    pub elapsed: Duration,
    /// How full the transposition table is, in slots per thousand
    /// ([`TranspositionTable::hashfull`]), or `None` for a search without
    /// a table.
    pub hashfull: Option<u32>,
    /// How many times the endgame tablebases gave a result since the search
    /// began, or `None` for a search without them.
    pub tbhits: Option<u64>,
    /// The principal variation at that depth.
    pub pv: Vec<Move>,
}

/// The endgame tablebases a search may probe, and when.
#[derive(Debug, Clone, Copy)]
pub struct Tablebases<'a> {
    /// The tables.
    pub tables: &'a Tables,
    /// Positions with more pieces than this, kings included, are not
    /// probed.
    pub pieces: usize,
    /// Positions with exactly `pieces` pieces are probed only with at least
    /// this much depth left; smaller ones at any depth.
    pub min_depth: u32,
    /// Probes the caller made for this search before it began (for the
    /// root's moves); they are counted in [`Report::tbhits`].
    pub root_hits: u64,
}

/// A search in progress: the evaluator it uses and what it has counted.
pub struct Search<'a> {
    evaluator: &'a dyn Evaluator,
    /// The evaluator's network, if it is one ([`Evaluator::network`]).
    network: Option<&'a Network>,
    /// With a network: the accumulator of the position at each ply of the
    /// line being searched, the child's worked out from its parent's when
    /// a move is played. Empty without one.
    pub(super) accumulators: Vec<Accumulator>,
    nodes: u64,
    /// Hashes of the positions before the one being searched, oldest first:
    /// the game so far, then the path from the root. Used to see
    /// repetitions.
    keys: Vec<u64>,
    /// The best line found from each ply ("triangular" table): `pv[p]` is
    /// the line starting at ply `p`. A node that finds a new best move writes
    /// that move followed by its child's line.
    pv: Vec<Vec<Move>>,
    limits: Limits,
    /// The only moves searched at the root, if any are named (see
    /// [`Search::with_root_moves`]); empty for all of them.
    root_moves: Vec<Move>,
    /// Set from outside (another thread) to end the search early.
    stop_flag: Option<&'a AtomicBool>,
    /// A deadline set from outside (another thread) while the search runs,
    /// beside the one in `limits`; the earlier of the two applies.
    deadline_cell: Option<&'a DeadlineCell>,
    /// Latched once any limit is hit: from then on every node returns at
    /// once and the search unwinds.
    stopped: bool,
    /// What the first iteration is spared, so that there is always a move
    /// to play.
    shield: Shield,
    /// The deepest ply visited since the current iteration (or fixed-depth
    /// search) began, over every root search it made.
    /// It is only ever written here and read by [`Search::seldepth`]: the
    /// search decides nothing by it.
    seldepth: usize,
    /// Counts of what the search did. Like `seldepth`, written here and
    /// read only from outside, by [`Search::stats`].
    stats: SearchStats,
    /// What earlier searching found out about positions, if the caller
    /// lent a table (see [`Search::with_table`]). Without one every
    /// position is searched afresh.
    table: Option<&'a mut TranspositionTable>,
    /// The endgame tablebases, if the caller lent them (see
    /// [`Search::with_tablebases`]).
    tablebases: Option<Tablebases<'a>>,
    /// How many probes of them gave a result in this search.
    tbhits: u64,
    /// The killer moves of each ply: `killers[p]` holds the quiet moves
    /// that last cut off the search at ply `p`. They last for one search,
    /// through all its iterations, and start empty in the next.
    killers: Vec<Killers>,
    /// How well each quiet move has done in this search, wherever it was
    /// played (see `history.rs`). Like the killers it lasts for one search.
    history: History,
    /// How well each quiet move has done after the moves one and two plies
    /// before it (see `history.rs`). It lasts for one search too.
    continuation: ContinuationHistory,
    /// Whether the quiet moves are ordered by it as well. Always true
    /// outside the tests, which compare the search with and without it, and
    /// weakened play.
    continued: bool,
    /// `played[p]` is the move being searched at ply `p`, as continuation
    /// history knows it, so that the positions below know the moves that
    /// led to them; `None` for a null move.
    played: Vec<Option<Continuation>>,
    /// `no_null[p]` is set while the position at ply `p` must not try a
    /// null move: it was reached by one, or it is being searched to verify
    /// one.
    no_null: Vec<bool>,
    /// `verifying[p]` is set while the position at ply `p` is searched to
    /// verify a null move: its own moves must then really be searched, so
    /// nothing may cut it off from its evaluation alone.
    verifying: Vec<bool>,
    /// `evals[p]` is the static evaluation of the position at ply `p` of
    /// the line being searched, for its side to move; `None` if that side is
    /// in check or it was not worked out. See [`Search::improving`].
    evals: Vec<Option<Score>>,
    /// Whether evaluations are compared along the line (the "improving"
    /// flag). Always true outside the tests, which compare the search with
    /// and without it, and weakened play.
    trends: bool,
    /// How far the evaluation has been off in this search, by pawn structure
    /// (see `correction.rs`). Like the history it lasts for one search.
    corrections: Corrections,
    /// Whether the evaluation is corrected by it. Always true outside the
    /// tests, which compare the search with and without it, and weakened
    /// play.
    correction: bool,
    /// How many results it learned from in this search. For the tests.
    corrections_learned: u64,
    /// Whether null-move pruning is used at all. Always true outside the
    /// tests, which compare the search with and without it.
    null_moves: bool,
    /// What null-move pruning did in this search. Not part of the
    /// statistics that are shown; the tests read it.
    nulls: NullCounts,
    /// Whether reverse futility pruning is used. Always true outside the
    /// tests.
    futility: bool,
    /// How many positions it cut off in this search. For the tests.
    futile: u64,
    /// Whether late moves are searched less deep. Always true outside
    /// the tests, which compare the search with and without it.
    reductions: bool,
    /// How many moves were searched reduced in this search, and how many
    /// of them had to be searched again in full. For the tests, like
    /// `nulls`.
    reduced: (u64, u64),
    /// Whether late quiet moves near the horizon are not searched at all
    /// (late move pruning). Always true outside the tests, which compare
    /// the search with and without it.
    late_pruning: bool,
    /// How many moves it skipped in this search. For the tests.
    late_pruned: u64,
    /// Whether quiet moves near the horizon are not searched when the
    /// evaluation is too far below alpha (futility pruning). Always true
    /// outside the tests, which compare the search with and without it.
    move_futility: bool,
    /// How many moves it skipped in this search. For the tests.
    futile_moves: u64,
    /// Whether moves near the horizon that lose too much material are not
    /// searched (pruning by static exchange evaluation). Always true
    /// outside the tests, which compare the search with and without it.
    exchange_pruning: bool,
    /// How many moves it skipped in this search. For the tests.
    exchange_pruned: u64,
    /// Whether a move after the first is asked with a window of one point
    /// before it is searched for its value (principal variation search).
    /// Always true outside the tests, which compare the search with and
    /// without it.
    zero_window: bool,
    /// How many moves beat alpha with a window of one point without
    /// reaching beta, and were searched again with the whole window. For
    /// the tests.
    pvs_researches: u64,
    /// Whether an iteration from the fourth on starts with a narrow window
    /// around the score of the one before (aspiration windows). Always
    /// true outside the tests, which compare the search with and without
    /// it.
    aspiration: bool,
    /// How many times an iteration missed its window and the root was
    /// searched again with a wider one. For the tests.
    aspiration_researches: u64,
    /// Whether a position the table knows no move for is searched a ply
    /// shallower (internal iterative reduction). Always true outside the
    /// tests, which compare the search with and without it.
    iir: bool,
    /// How many positions were searched a ply shallower for it in this
    /// search. For the tests.
    iir_reductions: u64,
    /// Whether a position in check is searched a ply deeper (check
    /// extensions). Always true outside the tests, which compare the
    /// search with and without it.
    check_extensions: bool,
    /// How many positions were searched a ply deeper for it in this
    /// search. For the tests.
    extended: u64,
    /// Whether the table's move is searched a ply deeper where every other
    /// move is clearly worse (singular extensions). Always true outside the
    /// tests, which compare the search with and without it, and weakened
    /// play.
    singular: bool,
    /// How many positions were searched without their table move to find
    /// out, and how many of those moves were extended. For the tests.
    singular_tests: (u64, u64),
    /// `excluded[p]` is the move left out while the position at ply `p` is
    /// searched without its table move (see [`Search::singular_move`]).
    /// What that search finds is not the position's value, so it neither
    /// asks the table nor writes to it.
    excluded: Vec<Option<Move>>,
    /// The depth the root is being searched to: no line is made longer by
    /// singular extensions from twice as many plies on.
    root_depth: u32,
    /// The margins, reductions and steps to search with: those of a normal
    /// build unless [`Search::with_tunables`] gave others.
    tunables: Tunables,
    /// Whether the search running is the check of a mate (see
    /// [`Search::check_mate`]): nothing is reduced or pruned on a guess,
    /// the table orders moves but settles nothing, and lines that cannot
    /// beat a mate already in the window are cut at once.
    checking_mate: bool,
    /// How many mates were checked in this search, and how many checks
    /// gave a different score: the check is exact within the depth, so
    /// that is a shorter mate. For the tests.
    mate_checks: (u64, u64),
}

/// Counts of null-move pruning in one search.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct NullCounts {
    /// Null moves searched.
    tried: u64,
    /// Those whose reduced search came back at or above beta.
    failed_high: u64,
    /// Of those, the ones checked by a search without the null move
    /// because the side to move had a single piece left.
    verified: u64,
    /// Nodes cut off in the end.
    cutoffs: u64,
}

/// A move is reduced from this depth up: below it there is nothing to
/// take off without falling into quiescence search.
const LMR_MIN_DEPTH: u32 = 3;

/// The first moves of a position are never reduced: this many are
/// searched in full before any is.
const LMR_FULL_MOVES: u32 = 3;

/// The natural logarithm of 1 to 63, times 1,000 and rounded. A table of
/// whole numbers and not a call of `ln`, so that the reductions, and with
/// them every node count, are the same on every machine.
const LN_THOUSANDTHS: [u32; 63] = [
    0, 693, 1099, 1386, 1609, 1792, 1946, 2079, 2197, 2303, 2398, 2485, 2565, 2639, 2708, 2773,
    2833, 2890, 2944, 2996, 3045, 3091, 3135, 3178, 3219, 3258, 3296, 3332, 3367, 3401, 3434, 3466,
    3497, 3526, 3555, 3584, 3611, 3638, 3664, 3689, 3714, 3738, 3761, 3784, 3807, 3829, 3850, 3871,
    3892, 3912, 3932, 3951, 3970, 3989, 4007, 4025, 4043, 4060, 4078, 4094, 4111, 4127, 4143,
];

/// How many plies less a late quiet move is searched: the move that is
/// tried after `searched` others, at `depth`. It is
/// `base + ln(depth) * ln(searched) / divisor`, rounded down: one ply for
/// the first late moves at low depth, more the later the move and the
/// deeper the search, since both make it likelier that the move changes
/// nothing. Always at least one ply is left to search.
///
/// The two numbers are [`Tunables::lmr_base`] and
/// [`Tunables::lmr_divisor`], in hundredths; both sides of the division are
/// multiplied by what makes them whole numbers.
fn late_move_reduction(tunables: &Tunables, depth: u32, searched: u32) -> u32 {
    let ln = |n: u32| LN_THOUSANDTHS[n.clamp(1, 63) as usize - 1];
    let divisor = tunables.lmr_divisor().unsigned_abs();
    let base = tunables.lmr_base().unsigned_abs() * divisor * 100;
    let reduction = (base + ln(depth) * ln(searched)) / (divisor * 10_000);
    reduction.min(depth.saturating_sub(2))
}

/// Late move pruning is used up to this depth: with more plies left, a
/// quiet move has time to show what it is for.
const LMP_MAX_DEPTH: u32 = 6;

/// How many moves of a position are searched at `depth` before the quiet
/// moves still to come are skipped (late move pruning): a few at every
/// depth ([`Tunables::lmp_base`]), and more with the square of the depth
/// ([`Tunables::lmp_factor`]), both in hundredths. The deeper the search,
/// the more moves get their chance.
const fn late_move_limit(tunables: &Tunables, depth: u32) -> u32 {
    let (base, factor) = (tunables.lmp_base(), tunables.lmp_factor());
    (base.unsigned_abs() + factor.unsigned_abs() * depth * depth) / 100
}

/// Futility pruning of moves is used up to this depth, as reverse
/// futility pruning is.
const FP_MAX_DEPTH: u32 = 6;

/// How much a quiet move is expected to improve on the static evaluation
/// at most, with `depth` plies left (futility pruning): a part that is the
/// same at every depth ([`Tunables::fp_base`]), and one for each ply
/// ([`Tunables::fp_margin`]).
const fn futility_margin(tunables: &Tunables, depth: u32) -> Score {
    tunables.fp_base() + tunables.fp_margin() * depth as Score
}

/// Pruning by static exchange evaluation is used up to this depth, as the
/// other prunings of moves are.
const SEE_MAX_DEPTH: u32 = 6;

/// How much material a move may lose on its destination square and still be
/// searched, with `depth` plies left (pruning by static exchange
/// evaluation): the deeper the search, the more room for a sacrifice to pay
/// off. A capture or promotion may lose [`Tunables::see_noisy`] for every
/// ply; a quiet move, which has won nothing, less:
/// [`Tunables::see_quiet`]. Both are in the values of the exchange
/// evaluation.
const fn exchange_margin(tunables: &Tunables, depth: u32, quiet: bool) -> i32 {
    let a_ply = if quiet {
        tunables.see_quiet()
    } else {
        tunables.see_noisy()
    };
    a_ply * depth as i32
}

/// Reverse futility pruning is used up to this depth: further from the
/// horizon too much can still happen for the evaluation to be trusted.
const RFP_MAX_DEPTH: u32 = 6;

/// Principal variation search asks with a window of one point from this
/// depth up. At depth 1 every move leads to a quiescence search, where a
/// bound costs hardly less than the value, so a move that beat alpha
/// would be searched twice for almost nothing saved; there every move
/// gets the whole window, and the search never visits more positions
/// than plain minimax (a test checks it).
const PVS_MIN_DEPTH: u32 = 2;

/// Internal iterative reduction applies from this depth up. Below it a
/// ply saved is little work, and a shallow position without a move from
/// the table is common and cheap to order anyway.
const IIR_MIN_DEPTH: u32 = 4;

/// Aspiration windows are used from this depth up. The first iterations
/// are cheap and their scores still move a lot from one depth to the
/// next, so a window around them would miss often for nothing saved.
const ASPIRATION_MIN_DEPTH: u32 = 4;

/// Once the widening step of an aspiration window passes this, the side
/// that missed is opened completely: the score has moved by many pawns,
/// and further narrow guesses would only cost more searches.
const ASPIRATION_MAX_STEP: Score = 1_000;

/// A null move is tried from this depth up. Below it the reduced search
/// would be a quiescence search of a position hardly different from the
/// one whose evaluation already said "at least beta".
const NULL_MIN_DEPTH: u32 = 3;

/// How much shallower the search after a null move is than the search of
/// a real move would be, at `depth`: [`Tunables::null_base`] at every
/// depth, and [`Tunables::null_slope`] more for every ply of it, both in
/// hundredths of a ply and the sum rounded down. The deeper the search, the
/// more it can afford to take on trust.
const fn null_reduction(tunables: &Tunables, depth: u32) -> u32 {
    let (base, slope) = (tunables.null_base(), tunables.null_slope());
    (base.unsigned_abs() + slope.unsigned_abs() * depth) / 100
}

/// The least depth at which the table's move is tested for being singular
/// (see [`Search::singular_move`]): the test is a search of its own, which
/// must be small beside the one it steers.
const SINGULAR_MIN_DEPTH: u32 = 8;

/// How many plies shallower than now the table's result may have been
/// found to still say what its move is worth.
const SINGULAR_ENTRY_PLIES: u32 = 3;

/// The pieces of the side to move that are not pawns or the king.
fn pieces_of_mover(pos: &Position) -> u32 {
    let side = pos.side_to_move();
    [
        PieceKind::Knight,
        PieceKind::Bishop,
        PieceKind::Rook,
        PieceKind::Queen,
    ]
    .iter()
    .map(|&kind| pos.pieces_of(side, kind).count())
    .sum()
}

/// Which limits the search relaxes for the moment. The first
/// iteration of [`Search::iterate`] must leave a move to play, so the
/// clock and the stop flag are looked at only rarely during it, and a node
/// limit not at all; if they end it, the answer is the best of the root
/// moves that were finished, or the first root move if none was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shield {
    /// Every limit applies: every search but the first iteration.
    Nothing,
    /// The node limit does not apply, and the stop flag and the clock are
    /// looked at only once per [`FIRST_DEPTH_CHECK_INTERVAL`] nodes: the
    /// first iteration. A node limit asks for a reproducible search, and
    /// what one gives stays as it was: the whole first depth.
    NodeLimit,
}

/// How often the stop flag and the clock are looked at during the first
/// iteration. A first depth is nearly always far shorter than this (tens
/// to a few thousand nodes) and then completes whatever the clock says, as
/// it always has, so that a move played with no time left is still the
/// best of all the moves at one ply. Only a first depth that takes tens of
/// milliseconds, in a position with very many captures, can be cut short,
/// and only a first root move as long as that can be cut short itself
/// (known issue KI-10 was that it could not).
pub(super) const FIRST_DEPTH_CHECK_INTERVAL: u64 = 1 << 16;

/// From this many half-moves without a capture or a pawn move, a result in
/// the table is not taken on trust: it was found with another count, and
/// the fifty-move rule is about to make the count matter.
const FIFTY_MOVE_GUARD: u16 = 90;

/// A tablebase result is kept in the transposition table as if searched
/// this much deeper than it was asked for: it holds at any depth, but a
/// much deeper search may still find the mate.
const TABLEBASE_DEPTH: u32 = 6;

/// The stop flag and the clock are looked at once per this many nodes:
/// reading them at every node would cost more than the search itself.
const CHECK_INTERVAL: u64 = 1024;

impl<'a> Search<'a> {
    /// Creates a search that scores positions with `evaluator`.
    #[must_use]
    pub fn new(evaluator: &'a dyn Evaluator) -> Search<'a> {
        let network = evaluator.network();
        Search {
            evaluator,
            network,
            // One per ply, as for `pv`.
            accumulators: network
                .map_or_else(Vec::new, |net| vec![Accumulator::new(net); MAX_PLY + 2]),
            nodes: 0,
            keys: Vec::new(),
            // One line per ply, plus one for the child of the deepest node.
            pv: vec![Vec::new(); MAX_PLY + 2],
            limits: Limits::NONE,
            root_moves: Vec::new(),
            stop_flag: None,
            deadline_cell: None,
            stopped: false,
            shield: Shield::Nothing,
            seldepth: 0,
            stats: SearchStats::ZERO,
            table: None,
            tablebases: None,
            tbhits: 0,
            killers: vec![Killers::NONE; MAX_PLY],
            history: History::new(),
            continuation: ContinuationHistory::new(),
            continued: true,
            played: vec![None; MAX_PLY + 2],
            no_null: vec![false; MAX_PLY + 2],
            verifying: vec![false; MAX_PLY + 2],
            evals: vec![None; MAX_PLY + 2],
            trends: true,
            corrections: Corrections::new(),
            correction: true,
            corrections_learned: 0,
            null_moves: true,
            nulls: NullCounts::default(),
            futility: true,
            futile: 0,
            reductions: true,
            reduced: (0, 0),
            late_pruning: true,
            late_pruned: 0,
            move_futility: true,
            futile_moves: 0,
            exchange_pruning: true,
            exchange_pruned: 0,
            zero_window: true,
            pvs_researches: 0,
            aspiration: true,
            aspiration_researches: 0,
            iir: true,
            iir_reductions: 0,
            check_extensions: true,
            extended: 0,
            singular: true,
            singular_tests: (0, 0),
            excluded: vec![None; MAX_PLY + 2],
            root_depth: 0,
            tunables: Tunables::DEFAULT,
            checking_mate: false,
            mate_checks: (0, 0),
        }
    }

    /// Searches every move, without the prunings that skip moves (late move
    /// pruning, futility pruning and pruning by exchange), and without
    /// comparing evaluations along the line, which steers what is left. For
    /// weakened play, which scores each root move by a search of its own to
    /// a depth of a few plies: there the prunings would leave out moves the
    /// opponent really has, and all of it would change the strengths that
    /// `UCI_Elo` was calibrated to. Singular extensions and the correction
    /// of the evaluation are off for the same reason.
    #[must_use]
    pub(super) fn searching_every_move(mut self) -> Search<'a> {
        (self.late_pruning, self.move_futility) = (false, false);
        (self.exchange_pruning, self.trends) = (false, false);
        self.correction = false;
        self.singular = false;
        // It leaves no move out by itself, but late moves are reduced, so
        // the order decides how deep each one is searched.
        self.continued = false;
        self
    }

    /// Tells the search which positions the game has already been through,
    /// as their hashes, oldest first and **not** including the position that
    /// will be searched. Without this the search can only see repetitions
    /// inside its own lines.
    #[must_use]
    pub fn with_history(mut self, earlier: &[u64]) -> Search<'a> {
        self.keys = earlier.to_vec();
        self
    }

    /// Sets when the search should stop by itself.
    #[must_use]
    pub fn with_limits(mut self, limits: Limits) -> Search<'a> {
        self.limits = limits;
        self
    }

    /// Searches with these margins, reductions and steps instead of the
    /// usual ones. Without the Cargo feature `tune` there are no others, and
    /// this changes nothing.
    #[must_use]
    pub const fn with_tunables(mut self, tunables: Tunables) -> Search<'a> {
        self.tunables = tunables;
        self
    }

    /// Restricts the search to these moves of the position searched (UCI
    /// `searchmoves`): the outcome is the best of them, and the others are
    /// not looked at. An empty list restricts nothing.
    ///
    /// The moves must be legal in that position. A restricted search does
    /// not record the root in the table, where its result would pass for
    /// the value of the position.
    #[must_use]
    pub fn with_root_moves(mut self, moves: &[Move]) -> Search<'a> {
        self.root_moves = moves.to_vec();
        self
    }

    /// Lends the search a transposition table: it uses what the table
    /// knows and adds what it finds. The table outlives the search, so the
    /// next search, of the next move of the game, starts with it.
    ///
    /// A search with a table is no longer a function of the position alone:
    /// what it visits depends on what the table held. It is still
    /// repeatable, since the same searches in the same order fill the table
    /// the same way, and a new table makes it a function of the position
    /// again.
    #[must_use]
    pub fn with_table(mut self, table: &'a mut TranspositionTable) -> Search<'a> {
        self.table = Some(table);
        self
    }

    /// Lends the search endgame tablebases: a position they cover, just
    /// after a capture or pawn move, takes its result from them. The root
    /// itself is not probed, so the moves of a root the tables cover should
    /// be chosen with [`Tables::rank_moves`] first and given with
    /// [`Search::with_root_moves`].
    #[must_use]
    pub fn with_tablebases(mut self, tablebases: Tablebases<'a>) -> Search<'a> {
        self.tablebases = Some(tablebases);
        self
    }

    /// Makes the search obey the rule of a first depth: the node limit
    /// does not apply, and the stop flag and the clock are looked at only
    /// once per [`FIRST_DEPTH_CHECK_INTERVAL`] nodes, never before the
    /// first. For the first pass
    /// of a search that scores the root moves one at a time with
    /// [`Search::reply_value`], as the weakened search does.
    #[must_use]
    pub(super) fn with_first_depth_rule(mut self) -> Search<'a> {
        self.shield = Shield::NodeLimit;
        self
    }

    /// Gives the search a flag that another thread can set to stop it. This
    /// is how `stop` reaches a search that is already running.
    #[must_use]
    pub fn with_stop_flag(mut self, flag: &'a AtomicBool) -> Search<'a> {
        self.stop_flag = Some(flag);
        self
    }

    /// Gives the search a deadline that another thread can set or move
    /// while it runs. This is how `ponderhit` gives a clock to a search
    /// that started without one. The deadline of the limits still applies;
    /// the earlier of the two ends the search.
    #[must_use]
    pub fn with_deadline_cell(mut self, cell: &'a DeadlineCell) -> Search<'a> {
        self.deadline_cell = Some(cell);
        self
    }

    /// Whether the search was cut short by a limit or the stop flag. If so,
    /// the outcome of the search that was running is incomplete.
    #[must_use]
    pub const fn was_stopped(&self) -> bool {
        self.stopped
    }

    /// Whether the search must stop now. Once true it stays true.
    fn should_stop(&mut self) -> bool {
        if self.stopped {
            return true;
        }
        let first_depth = self.shield == Shield::NodeLimit;
        let counted_out =
            !first_depth && self.limits.nodes.is_some_and(|limit| self.nodes >= limit);
        let interval = if first_depth {
            FIRST_DEPTH_CHECK_INTERVAL
        } else {
            CHECK_INTERVAL
        };
        if counted_out {
            self.stopped = true;
        } else if self.nodes.is_multiple_of(interval) && !(first_depth && self.nodes == 0) {
            // In the first iteration not before its first node: a clock
            // that has run out must still leave a move that was searched.
            let flagged = self
                .stop_flag
                .is_some_and(|flag| flag.load(Ordering::Relaxed));
            let out_of_time = self.deadline().is_some_and(|at| Instant::now() >= at);
            self.stopped = flagged || out_of_time;
        }
        self.stopped
    }

    /// Whether a limit has been reached, checked right now instead of
    /// waiting for the next periodic check. Used between iterations.
    fn limit_reached_now(&self) -> bool {
        self.limits.nodes.is_some_and(|limit| self.nodes >= limit)
            || self
                .stop_flag
                .is_some_and(|flag| flag.load(Ordering::Relaxed))
            || self.deadline().is_some_and(|at| Instant::now() >= at)
    }

    /// The deadline that applies now: the earlier of the one in the limits
    /// and the one in the cell, if either is set.
    fn deadline(&self) -> Option<Instant> {
        super::earlier_deadline(self.limits.deadline, self.deadline_cell)
    }

    /// Searches `pos` by iterative deepening: depth 1, then 2, and so on,
    /// until a limit is reached, and returns the outcome of the deepest
    /// iteration that completed. `report` is called after each one.
    ///
    /// Deepening looks wasteful, since every iteration repeats the work of
    /// the one before, but each level of a chess tree is many times larger
    /// than the last, so the repeats are a small part of the total. In
    /// return the search can be stopped at any moment and still has a
    /// complete answer from the previous depth, which is what playing to a
    /// clock requires.
    ///
    /// The outcome always names a move if one exists: a node limit never
    /// ends the first iteration, and the stop flag and the clock are looked
    /// at only once per 65,536 nodes during it, so they end only a long one.
    /// The outcome is then the best of the root moves that were finished,
    /// or, if the first root move itself was cut short, that move with the
    /// static evaluation of the root position as its score; [`Search::was_stopped`] is true and
    /// nothing is reported. A later iteration that a limit interrupts
    /// is thrown away. The search also ends early once it has found a
    /// forced mate that fits inside the depth just searched and a search
    /// of that depth with no reductions or pruning on a guess (see
    /// [`Search::check_mate`]) agrees: searching deeper cannot find a
    /// shorter one. Where the check finds a shorter mate, that one is
    /// reported for the same depth and taken instead.
    ///
    /// Each call is a new search: the node count and the stopped state start
    /// afresh, so one `Search` can be used for move after move.
    pub fn iterate(&mut self, pos: &Position, report: &mut dyn FnMut(&Report)) -> Outcome {
        let start = Instant::now();
        self.begin();
        let deepest = self
            .limits
            .depth
            .map_or(MAX_PLY as u32, |depth| depth.clamp(1, MAX_PLY as u32));
        let mut best: Option<Outcome> = None;
        for depth in 1..=deepest {
            self.shield = if depth == 1 {
                Shield::NodeLimit
            } else {
                Shield::Nothing
            };
            // Once per iteration, not per root search: the searches again
            // after an aspiration window misses belong to the same one.
            self.seldepth = 0;
            let outcome = match &best {
                Some(before)
                    if self.aspiration
                        && depth >= ASPIRATION_MIN_DEPTH
                        && before.score.abs() < DECIDED_BOUND =>
                {
                    self.search_aspirated(pos, depth, before.score)
                }
                _ => self.search_root(pos, depth, -INFINITY, INFINITY),
            };
            if self.stopped {
                // Only the first iteration can be cut short with nothing
                // before it, and then it still names a move.
                best = best.or(Some(outcome));
                break;
            }
            let mut outcome = outcome;
            let mut reporting = |outcome: &Outcome, searcher: &Search| {
                report(&Report {
                    depth,
                    seldepth: searcher.seldepth(),
                    score: outcome.score,
                    nodes: searcher.nodes,
                    elapsed: start.elapsed(),
                    hashfull: searcher.table.as_deref().map(TranspositionTable::hashfull),
                    tbhits: searcher.tbhits(),
                    pv: outcome.pv.clone(),
                });
            };
            reporting(&outcome, self);
            let nothing_to_search = outcome.best_move.is_none();
            // A mate score counts plies from the root. A mate within `depth`
            // would be the shortest there is if the search were full width,
            // but reductions and pruning can hide a shorter one, so it is
            // checked by a search that has neither before it is believed.
            let mut mate_found = !nothing_to_search && MATE - outcome.score.abs() <= depth as Score;
            if mate_found {
                let checked = self.check_mate(pos, depth);
                if self.stopped {
                    // The check was cut short: the mate seen stands.
                    best = Some(outcome);
                    break;
                }
                if checked.score != outcome.score {
                    self.mate_checks.1 += 1;
                    outcome = checked;
                    reporting(&outcome, self);
                }
                // The check is exact within `depth`: if what it found is
                // still a mate there, that mate is the shortest.
                mate_found = MATE - outcome.score.abs() <= depth as Score;
            }
            // The mate that was asked for (`Limits::mate`), however deep
            // the search had to look to see it.
            let mate_wanted = self.limits.mate.is_some_and(|within| {
                moves_to_mate(outcome.score)
                    .is_some_and(|moves| moves > 0 && moves.unsigned_abs() <= within)
            });
            best = Some(outcome);
            if nothing_to_search || mate_found || mate_wanted || self.limit_reached_now() {
                break;
            }
        }
        self.shield = Shield::Nothing;
        best.expect("the first iteration names a move or has none to search")
    }

    /// The check of a mate that an iteration of [`Search::iterate`] found
    /// within `depth`: `pos` searched to `depth` once more, with the whole
    /// window, nothing reduced (internal iterative reduction, late move
    /// reductions) and nothing pruned on a guess (the null move, reverse
    /// futility pruning, late move pruning, futility pruning, pruning by exchange), and the table ordering moves without settling
    /// any, since what it holds was found by the searches that did prune.
    /// Such a search sees every line to `depth`, so its value is exact
    /// there: a mate it finds within `depth` is the shortest (known issue
    /// KI-16 was that the iteration's own mate was taken as the shortest).
    ///
    /// Only lines that could still beat the best mate in the window are
    /// searched (mate distance pruning, see [`Search::negamax`]), so once
    /// the first move has shown the mate again the rest is quick.
    ///
    /// The limits apply; if one cuts the check short,
    /// [`Search::was_stopped`] is true and the outcome means nothing.
    fn check_mate(&mut self, pos: &Position, depth: u32) -> Outcome {
        self.mate_checks.0 += 1;
        let saved = (
            self.shield,
            self.iir,
            self.reductions,
            self.null_moves,
            self.futility,
            self.late_pruning,
            self.move_futility,
            self.exchange_pruning,
            self.trends,
        );
        self.shield = Shield::Nothing;
        (self.iir, self.reductions, self.null_moves) = (false, false, false);
        (self.futility, self.late_pruning, self.move_futility) = (false, false, false);
        (self.exchange_pruning, self.trends) = (false, false);
        self.checking_mate = true;
        let outcome = self.search_root(pos, depth, -INFINITY, INFINITY);
        self.checking_mate = false;
        (
            self.shield,
            self.iir,
            self.reductions,
            self.null_moves,
            self.futility,
            self.late_pruning,
            self.move_futility,
            self.exchange_pruning,
            self.trends,
        ) = saved;
        outcome
    }

    /// Whether `pos` is drawn by rule, so that searching it is pointless:
    /// too little material, a repeated position, or the fifty-move rule.
    fn is_draw(&self, pos: &Position) -> bool {
        if insufficient_material(pos) || is_repetition(pos, &self.keys) {
            return true;
        }
        // A mate delivered by the hundredth ply still counts as a mate.
        fifty_moves_reached(pos) && !(pos.in_check() && legal_moves(pos).is_empty())
    }

    /// Records `mv` as the best move at `ply`, followed by the best line
    /// already found for the position it leads to.
    fn update_pv(&mut self, ply: usize, mv: Move) {
        let (upper, lower) = self.pv.split_at_mut(ply + 1);
        let line = &mut upper[ply];
        line.clear();
        line.push(mv);
        line.extend_from_slice(&lower[0]);
    }

    /// Starts a new search: forgets the node count and the stopped state of
    /// the one before. The game history and the limits are kept.
    fn begin(&mut self) {
        self.nodes = 0;
        self.tbhits = 0;
        self.stopped = false;
        self.seldepth = 0;
        self.stats = SearchStats::ZERO;
        self.killers.fill(Killers::NONE);
        self.history.clear();
        self.continuation.clear();
        self.played.fill(None);
        self.corrections.clear();
        self.corrections_learned = 0;
        self.no_null.fill(false);
        self.verifying.fill(false);
        self.evals.fill(None);
        self.nulls = NullCounts::default();
        self.reduced = (0, 0);
        self.late_pruned = 0;
        self.futile_moves = 0;
        self.exchange_pruned = 0;
        self.pvs_researches = 0;
        self.aspiration_researches = 0;
        self.futile = 0;
        self.iir_reductions = 0;
        self.extended = 0;
        self.mate_checks = (0, 0);
        self.singular_tests = (0, 0);
        self.excluded.fill(None);
        if let Some(table) = self.table.as_deref_mut() {
            table.new_search();
        }
    }

    /// What the current or most recent search has counted: cutoffs, how
    /// many of them the first move gave, and the quiescence search's share.
    /// An interrupted iteration's work is included, as it is in
    /// [`Search::nodes`].
    #[must_use]
    pub const fn stats(&self) -> SearchStats {
        self.stats
    }

    /// The selective depth of the current or most recent search from the
    /// root: how many plies from it the deepest position visited was,
    /// quiescence search included. Under [`Search::iterate`] it is that of
    /// the iteration last started, which a limit may have interrupted; the
    /// value of each completed iteration is in its [`Report`].
    #[must_use]
    pub const fn seldepth(&self) -> u32 {
        self.seldepth as u32
    }

    /// How many times the tablebases gave a result in the current or most
    /// recent search, the caller's own probes for the root included; `None`
    /// without tablebases.
    #[must_use]
    pub fn tbhits(&self) -> Option<u64> {
        self.tablebases.map(|lent| lent.root_hits + self.tbhits)
    }

    /// How many positions the current or most recent search has visited.
    #[must_use]
    pub const fn nodes(&self) -> u64 {
        self.nodes
    }

    /// Searches `pos` to `depth` plies (lines can go deeper through check
    /// extensions and the quiescence search, or shallower through
    /// reductions and pruning) and returns the score and the best move.
    /// The position is not modified: each move is played on a copy
    /// ("copy-make"), which measured slightly faster here than making and
    /// unmaking moves in place.
    ///
    /// The node limit, deadline and stop flag apply (the depth limit does
    /// not: the depth is the argument). If one of them cuts the search short,
    /// [`Search::was_stopped`] is true and the outcome covers only the root
    /// moves that were searched completely, which may be none.
    ///
    /// Each call is a new search, as with [`Search::iterate`].
    ///
    /// # Panics
    ///
    /// Panics if `depth` is 0 or more than [`MAX_PLY`].
    pub fn fixed_depth(&mut self, pos: &Position, depth: u32) -> Outcome {
        assert!(
            depth >= 1 && depth as usize <= MAX_PLY,
            "search depth must be between 1 and MAX_PLY"
        );
        self.begin();
        self.search_root(pos, depth, -INFINITY, INFINITY)
    }

    /// The value of `pos` for its side to move, searched `depth` plies deep
    /// (0 means quiescence search only), when `pos` is **one move away from
    /// the position a move is being chosen for**. The history given with
    /// [`Search::with_history`] must then end with that position's hash.
    ///
    /// Unlike [`Search::fixed_depth`], this treats `pos` as a node inside a
    /// search and not as its root: a position drawn by rule is worth
    /// [`DRAW`], and a mate is counted from the position before it. It is
    /// what scoring the root moves one at a time needs.
    ///
    /// Each call is a new search. If a limit cuts it short,
    /// [`Search::was_stopped`] is true and the value means nothing.
    pub fn reply_value(&mut self, pos: &Position, depth: u32) -> Score {
        self.begin();
        self.refresh_accumulator(pos, 1);
        let depth = depth.min(MAX_PLY as u32 - 1);
        self.root_depth = depth + 1;
        self.negamax(pos, depth, 1, -INFINITY, INFINITY)
    }

    /// One iteration of [`Search::iterate`] with an aspiration window:
    /// the root is first searched with a window of [`Tunables::aspiration_window`]
    /// on each side of `guess`, the score of the iteration before. A
    /// narrow window cuts off more of the tree; if the score falls outside
    /// it, the side it missed on is widened, twice as far each time, and
    /// the root searched again, until the score lands inside the window.
    ///
    /// The searches that missed are not wasted: the table keeps what they
    /// found, and the move that failed high is tried first in the next.
    /// A decided score (a mate or a tablebase result), or a step past [`ASPIRATION_MAX_STEP`], opens the
    /// side that missed completely.
    fn search_aspirated(&mut self, pos: &Position, depth: u32, guess: Score) -> Outcome {
        let mut step = self.tunables.aspiration_window();
        let (mut lower, mut upper) = (guess - step, guess + step);
        loop {
            let outcome = self.search_root(pos, depth, lower, upper);
            let failed_low = outcome.score <= lower;
            let failed_high = outcome.score >= upper;
            if self.stopped || outcome.best_move.is_none() || !(failed_low || failed_high) {
                return outcome;
            }
            self.aspiration_researches += 1;
            step *= 2;
            let open = step > ASPIRATION_MAX_STEP || outcome.score.abs() >= DECIDED_BOUND;
            if failed_low {
                lower = if open {
                    -INFINITY
                } else {
                    outcome.score - step
                };
            } else {
                upper = if open { INFINITY } else { outcome.score + step };
            }
        }
    }

    /// One fixed-depth search from the root, as part of the search already
    /// begun: [`Search::iterate`] calls this once per depth (more than once
    /// when an aspiration window misses) and the node count carries on
    /// from one search to the next.
    ///
    /// Only scores strictly between `lower` and `upper` matter. Like
    /// [`Search::negamax`] the root fails soft: a score at or below `lower`
    /// is an upper bound on the value, and its move only the first one
    /// searched; a score at or above `upper` is a lower bound, and the
    /// root stops at the move that reached it.
    ///
    /// The selective depth carries on too: the caller resets it once per
    /// iteration, so that it covers every search of the iteration.
    fn search_root(&mut self, pos: &Position, depth: u32, lower: Score, upper: Score) -> Outcome {
        self.pv[0].clear();
        self.refresh_accumulator(pos, 0);
        self.root_depth = depth;
        self.evals[0] = self.eval_to_compare(pos, 0);
        let mut alpha = lower;
        let mut best = -INFINITY;
        let mut best_move = None;
        let mut any_legal = false;
        if self.should_stop() {
            return Outcome {
                score: DRAW,
                best_move: None,
                pv: Vec::new(),
            };
        }
        self.nodes += 1;
        // The best move of the iteration before, which the table holds,
        // then captures and promotions: see `ordering.rs`. The root is
        // never settled from the table, only ordered by it.
        let key = pos.hash();
        let table_move = self
            .table
            .as_deref()
            .and_then(|table| table.probe(key, 0))
            .and_then(|known| known.best);
        // No killer moves at the root, and the quiet moves as generated:
        // a root order that changed from one iteration to the next would
        // change which of two equally good moves is found first (the root
        // cuts off only when an aspiration window fails high).
        let moves = table_move_first(pos, &pseudo_legal_moves(pos), table_move, Killers::NONE);
        let restricted = !self.root_moves.is_empty();
        // The move to play if the first iteration is cut short before any
        // move is searched to the end.
        let mut first_legal = None;
        for &mv in &moves {
            if restricted && !self.root_moves.contains(&mv) {
                continue;
            }
            self.keys.push(pos.hash());
            let mut next = pos.clone();
            let _undo = next.make_move(mv);
            if next.can_capture_king() {
                self.keys.pop();
                continue;
            }
            self.advance_accumulator(pos, &next, 0);
            let first = !any_legal;
            any_legal = true;
            first_legal = first_legal.or(Some(mv));
            self.played[0] = Continuation::of(pos, mv);
            // As everywhere else, a move after the first is first asked
            // whether it beats the best so far (see `search_later`). Root
            // moves are not reduced.
            let score = if first {
                -self.negamax(&next, depth - 1, 1, -upper, -alpha)
            } else {
                self.search_later(&next, depth, 0, alpha, upper, 0)
            };
            self.keys.pop();
            if self.stopped {
                // This move was not searched to the end; its score means
                // nothing.
                break;
            }
            // The first legal move is always taken, so a best move exists
            // whenever any legal move does.
            if best_move.is_none() || score > alpha {
                best_move = Some(mv);
                self.update_pv(0, mv);
            }
            best = best.max(score);
            alpha = alpha.max(score);
            if alpha >= upper {
                // Above the window: the value is at least this, and the
                // other moves cannot lower it.
                break;
            }
        }
        // Remember the root's best move for the next iteration and the next
        // search of the game. Not after a stop: the move may be the best
        // of only the moves that were searched. Not after a fail low
        // either: its move is only the first one searched, and the table's
        // move from the search before is the better guess for the search
        // with a wider window that follows.
        let bound = if best >= upper {
            Bound::Lower
        } else {
            Bound::Exact
        };
        if let (Some(table), false) = (
            self.table.as_deref_mut(),
            self.stopped || restricted || best <= lower,
        ) && best_move.is_some()
        {
            table.store(key, 0, depth, best, bound, best_move);
        }
        match best_move {
            Some(_) => Outcome {
                score: best,
                best_move,
                pv: self.pv[0].clone(),
            },
            // The first iteration was cut short in its first root move: that
            // move, first in the ordering (the table's move, or the best
            // capture), is played unfinished, with the only value there is.
            None if self.shield == Shield::NodeLimit && first_legal.is_some() => Outcome {
                score: self.evaluate_at(pos, 0),
                best_move: first_legal,
                pv: first_legal.into_iter().collect(),
            },
            // Stopped before any move was searched completely.
            None if any_legal => Outcome {
                score: DRAW,
                best_move: None,
                pv: Vec::new(),
            },
            None => Outcome {
                score: no_moves_score(pos, 0),
                best_move: None,
                pv: Vec::new(),
            },
        }
    }

    /// The value of `pos` for the side to move, searched `depth` plies
    /// deeper, given that only scores strictly between `alpha` and `beta`
    /// matter. `ply` is the distance from the root.
    ///
    /// "Fail-soft": the result may lie outside the window, in which case it
    /// is a bound on the true value, not the value itself.
    fn negamax(
        &mut self,
        pos: &Position,
        depth: u32,
        ply: usize,
        mut alpha: Score,
        beta: Score,
    ) -> Score {
        self.pv[ply].clear();
        if self.should_stop() {
            // The value is ignored: every caller checks `stopped` first.
            return DRAW;
        }
        self.seldepth = self.seldepth.max(ply);
        // The root is never scored as a draw here: a move must still be
        // chosen there. Everywhere else a drawn position ends the line.
        if self.is_draw(pos) {
            self.nodes += 1;
            return DRAW;
        }
        // Check extensions: a position in check is searched a ply deeper
        // (see `check_extension`), so it is never left to the quiescence
        // search from here.
        let depth = depth + self.check_extension(pos);
        if depth == 0 || ply >= MAX_PLY {
            // Out of depth: do not evaluate in the middle of an exchange.
            return self.quiesce(pos, ply, alpha, beta);
        }
        self.nodes += 1;

        // Mate distance pruning, only while checking a mate (see
        // `check_mate`), so that the search that plays is unchanged: from
        // here the best there is is to mate on the next ply, the worst to
        // be mated now. If the window lies outside that, no line from here
        // can matter.
        let mut beta = beta;
        if self.checking_mate {
            alpha = alpha.max(mated_in(ply));
            beta = beta.min(mate_in(ply + 1));
            if alpha >= beta {
                return alpha;
            }
        }

        // Has this position been searched at least this deep before? Then
        // what was found may settle it: its value, or a bound on the value
        // that already lies outside the window.
        // Not while its table move is left out: the result is about another
        // question.
        let key = pos.hash();
        let excluded = self.excluded[ply];
        let mut table_move = None;
        let mut known = None;
        if let (Some(table), None) = (self.table.as_deref(), excluded) {
            self.stats.table_probes += 1;
            known = table.probe(key, ply);
        }
        if let Some(known) = known {
            self.stats.table_hits += 1;
            // Whatever the depth it was found at, the move that was best
            // before is the one to try first now.
            table_move = known.best;
            // Never while checking a mate: what the table holds may come
            // from a pruned search.
            if known.depth >= depth
                && pos.halfmove_clock() < FIFTY_MOVE_GUARD
                && !self.checking_mate
            {
                let settles = match known.bound {
                    Bound::Exact => true,
                    Bound::Lower => known.score >= beta,
                    Bound::Upper => known.score <= alpha,
                };
                if settles {
                    self.stats.table_cutoffs += 1;
                    return known.score;
                }
            }
        }

        // The tablebases know the result. A draw is the value; a win is a
        // bound, since a mate would be worth more, and so is a loss. A bound
        // that does not settle the position still limits its score.
        let alpha_at_first = alpha;
        let mut floor = -INFINITY;
        let mut ceiling = INFINITY;
        if let Some(result) = self.probe_tablebases(pos, depth) {
            let (score, bound) = match result {
                Wdl::Win => (tablebase_win_in(ply), Bound::Lower),
                Wdl::Loss => (-tablebase_win_in(ply), Bound::Upper),
                // With the fifty-move rule these are draws.
                Wdl::CursedWin | Wdl::Draw | Wdl::BlessedLoss => (DRAW, Bound::Exact),
            };
            let settles = match bound {
                Bound::Exact => true,
                Bound::Lower => score >= beta,
                Bound::Upper => score <= alpha,
            };
            if settles {
                if let Some(table) = self.table.as_deref_mut() {
                    let depth = (depth + TABLEBASE_DEPTH).min(MAX_PLY as u32);
                    table.store(key, ply, depth, score, bound, table_move);
                }
                return score;
            }
            if bound == Bound::Lower {
                floor = score;
                alpha = alpha.max(score);
            } else {
                ceiling = score;
            }
        }
        let undecided = floor == -INFINITY && ceiling == INFINITY;

        // Internal iterative reduction: with no move from the table to try
        // first, this deep a position is searched a ply shallower (see
        // `internal_reduction`). A search without the table's move is as
        // shallow as it should be already.
        let depth = if excluded.is_none() {
            depth - self.internal_reduction(depth, table_move)
        } else {
            depth
        };

        // The static evaluation, worked out at most once: here, to be
        // compared along the line, or if that is switched off when one of
        // the prunings below asks for it.
        // A search without the table's move finds it worked out.
        let uncorrected = if excluded.is_none() {
            self.uncorrected_eval(pos, ply)
        } else {
            None
        };
        let mut static_eval = if excluded.is_none() {
            uncorrected.map(|eval| self.corrected(pos, eval))
        } else {
            self.evals[ply]
        };
        self.evals[ply] = static_eval;
        // Unknown counts as neither better nor worse.
        let worsening = self.improving(ply) == Some(false);
        // Neither pruning on the whole position's worth while the table's
        // move is left out: what is asked is what the other moves are worth.
        let may_cut_off = undecided && excluded.is_none();
        if may_cut_off
            && !self.verifying[ply]
            && let Some(score) =
                self.reverse_futility_cutoff(pos, depth, ply, beta, &mut static_eval)
        {
            self.futile += 1;
            return score;
        }
        if may_cut_off
            && let Some(score) = self.null_move_cutoff(pos, depth, ply, beta, &mut static_eval)
        {
            if let Some(table) = self.table.as_deref_mut() {
                table.store(key, ply, depth, score, Bound::Lower, table_move);
            }
            return score;
        }
        if self.stopped {
            return DRAW;
        }
        // Before the moves are ordered, since it may change the killers.
        let singular = if may_cut_off {
            self.singular_move(pos, depth, ply, known)
        } else {
            None
        };
        if self.stopped {
            return DRAW;
        }

        let mut best = floor;
        let mut best_move = None;
        let mut any_legal = false;
        // The table's move first, before the other moves are generated,
        // then captures and promotions, most valuable victim first, then
        // this ply's killer moves, then the other quiet moves by their
        // history and their continuation history after the two moves
        // before: see `ordering.rs`.
        let mut moves = MovePicker::new(pos, table_move, self.killers[ply]);
        let earlier = self.moves_before(ply);
        // Late moves may be reduced, but not to get out of a check.
        let may_reduce = self.reductions && depth >= LMR_MIN_DEPTH && !pos.in_check();
        let may_prune_late = self.may_prune_late(pos, depth, ply, undecided);
        let may_prune_futile = self.may_prune_futile(pos, depth, ply, undecided);
        let may_prune_losing = self.may_prune_losing(pos, depth, ply, undecided);
        let mut searched = 0;
        // The quiet moves searched here that did not cut off.
        let mut quiet_failures = MoveList::new();
        while let Some(mv) = moves.pick(Some(&QuietScores::new(
            &self.history,
            &self.continuation,
            earlier,
        ))) {
            if excluded == Some(mv) {
                continue;
            }
            // Late move pruning and futility pruning, before the move is
            // made. Both wait for a first move that was searched and for a
            // score that is not decided.
            if (may_prune_late || may_prune_futile)
                && any_legal
                && best.abs() < DECIDED_BOUND
                && alpha.abs() < DECIDED_BOUND
                && is_quiet(pos, mv)
            {
                let late = may_prune_late
                    && searched >= late_move_limit(&self.tunables, depth) >> u32::from(worsening);
                // What the move is expected to reach at most.
                let hoped = (may_prune_futile && !late)
                    .then(|| {
                        self.static_eval(pos, ply, &mut static_eval)
                            + futility_margin(&self.tunables, depth)
                    })
                    .filter(|&hoped| hoped <= alpha);
                if (late || hoped.is_some()) && !gives_check(pos, mv) {
                    if let Some(hoped) = hoped {
                        self.futile_moves += 1;
                        // The position may be worth that much after all.
                        best = best.max(hoped);
                    } else {
                        self.late_pruned += 1;
                    }
                    continue;
                }
            }
            // Pruning by static exchange evaluation, under the same
            // conditions, for every kind of move.
            if may_prune_losing
                && any_legal
                && best.abs() < DECIDED_BOUND
                && alpha.abs() < DECIDED_BOUND
                && loses_more_than(
                    pos,
                    mv,
                    exchange_margin(&self.tunables, depth, is_quiet(pos, mv)),
                )
                && !gives_check(pos, mv)
            {
                self.exchange_pruned += 1;
                continue;
            }
            self.keys.push(pos.hash());
            let mut next = pos.clone();
            let _undo = next.make_move(mv);
            if next.can_capture_king() {
                self.keys.pop();
                continue;
            }
            self.advance_accumulator(pos, &next, ply);
            let first = !any_legal;
            any_legal = true;
            self.played[ply] = Continuation::of(pos, mv);
            // The first move is searched with the whole window; every later
            // one is first only asked whether it beats alpha (see
            // `search_later`), less deep if it is a late quiet move.
            let score = if first {
                // A ply deeper if no other move comes near it.
                let extension = u32::from(singular == Some(mv));
                -self.negamax(&next, depth - 1 + extension, ply + 1, -beta, -alpha)
            } else {
                let reduce = may_reduce
                    && searched >= LMR_FULL_MOVES
                    && is_quiet(pos, mv)
                    && !next.in_check();
                let reduction = if reduce {
                    // A ply more where things are getting worse, but one is
                    // always left to search.
                    (late_move_reduction(&self.tunables, depth, searched) + u32::from(worsening))
                        .min(depth - 2)
                } else {
                    0
                };
                self.search_later(&next, depth, ply, alpha, beta, reduction)
            };
            searched += 1;
            self.keys.pop();
            if self.stopped {
                return DRAW;
            }

            if score > best {
                best = score;
                if score > alpha {
                    alpha = score;
                    best_move = Some(mv);
                    self.update_pv(ply, mv);
                    if alpha >= beta {
                        // The opponent has a better option elsewhere and
                        // will never let the game reach this position.
                        self.stats.cutoffs += 1;
                        self.stats.first_move_cutoffs += u64::from(first);
                        if is_quiet(pos, mv) {
                            self.killers[ply].remember(mv);
                            // The move that cut off gains, and the quiet
                            // moves tried in vain before it lose as much.
                            let (side, step) = (pos.side_to_move(), bonus(&self.tunables, depth));
                            self.history.reward(side, mv, step);
                            for &tried in &quiet_failures {
                                self.history.punish(side, tried, step);
                            }
                            self.learn_continuation(pos, earlier, mv, &quiet_failures, step);
                        }
                        break;
                    }
                }
            }
            if is_quiet(pos, mv) {
                quiet_failures.push(mv);
            }
        }

        if !any_legal {
            // With a move left out it is neither mate nor stalemate: there
            // is no other move, so none comes near.
            return if excluded.is_some() {
                alpha
            } else {
                no_moves_score(pos, ply)
            };
        }
        if excluded.is_some() {
            return best;
        }
        best = best.min(ceiling);
        // Remember the result. It is the value if some move raised alpha
        // without reaching beta; a move that reached beta shows only that
        // the value is at least that; and if no move raised alpha, only
        // that it is at most the best seen.
        let bound = bound_of(best, alpha_at_first, beta, floor, ceiling);
        if let Some(table) = self.table.as_deref_mut() {
            table.store(key, ply, depth, best, bound, best_move);
        }
        // What the evaluation missed, for the next position with these pawns.
        // Not from what the tablebases said: that is no evaluation.
        if undecided && let Some(eval) = uncorrected {
            self.learn_correction(pos, depth, eval, best, bound, best_move);
        }
        best
    }
}

/// Whether a result shows that the evaluation `eval` was off: the value does,
/// and so does a bound that `eval` lies on the wrong side of. A lower bound
/// below the evaluation, or an upper bound above it, agrees with it.
const fn shows_error(eval: Score, best: Score, bound: Bound) -> bool {
    match bound {
        Bound::Exact => true,
        Bound::Lower => best > eval,
        Bound::Upper => best < eval,
    }
}

/// What a searched score of `best` says about a position's value, given the
/// window it was searched with and what the tablebases knew: `floor` and
/// `ceiling`, minus and plus [`INFINITY`] if nothing. A score that is only
/// the tablebases' bound stays that bound: the value may lie beyond it.
fn bound_of(best: Score, alpha: Score, beta: Score, floor: Score, ceiling: Score) -> Bound {
    if best == ceiling {
        Bound::Upper
    } else if best >= beta || best == floor {
        Bound::Lower
    } else if best > alpha {
        Bound::Exact
    } else {
        Bound::Upper
    }
}

impl Search<'_> {
    /// What the tablebases say about `pos`, a position below the root with
    /// `depth` plies left, if it is one to ask them about:
    ///
    /// - **After a capture or pawn move only.** Their results are for a
    ///   fifty-move count that starts now.
    /// - **Within the piece limit,** and at the limit with enough depth
    ///   left: a probe reads the file, which must pay for itself.
    /// - **Never while checking a mate,** which must find a real one.
    fn probe_tablebases(&mut self, pos: &Position, depth: u32) -> Option<Wdl> {
        let lent = self.tablebases?;
        let pieces = pos.occupied().count() as usize;
        if self.checking_mate
            || pos.halfmove_clock() != 0
            || pieces > lent.pieces
            || (pieces == lent.pieces && depth < lent.min_depth)
        {
            return None;
        }
        let result = lent.tables.probe_wdl(pos)?;
        self.tbhits += 1;
        Some(result)
    }

    /// Check extensions: how many plies deeper to search `pos`. One if
    /// the side to move is in check, none otherwise.
    ///
    /// A check leaves few replies and often starts something forcing: a
    /// mating attack, or a combination that wins material. Searched to
    /// the usual depth, the line would end a ply short of its point, and a
    /// position in check at the horizon would be left to the quiescence
    /// search, which looks at nothing quiet after the evasion. A position
    /// in check is cheap to search a ply deeper, having few moves.
    ///
    /// Along a run of checks the depth does not always fall: where every
    /// evasion gives check as well (cross-checks), every position on the
    /// line is extended and the depth stays level from ply to ply. What
    /// ends the search there is [`MAX_PLY`] and repetition, as anywhere
    /// else; where the evasions give no check, the side giving the checks
    /// still loses a ply every two plies.
    fn check_extension(&mut self, pos: &Position) -> u32 {
        if self.check_extensions && pos.in_check() {
            self.extended += 1;
            1
        } else {
            0
        }
    }

    /// The moves that led to the position at `ply`, the last one first, as
    /// far as continuation history asks for them: none before the root, none
    /// for a null move, and none at all if it is switched off.
    fn moves_before(&self, ply: usize) -> [Option<Continuation>; 2] {
        if !self.continued {
            return [None, None];
        }
        [1, 2].map(|back| ply.checked_sub(back).and_then(|before| self.played[before]))
    }

    /// Notes that the quiet move `mv` of `pos` cut off the search after the
    /// moves `earlier`, by `step`, and that the quiet moves `failed`, tried
    /// before it, did not.
    fn learn_continuation(
        &mut self,
        pos: &Position,
        earlier: [Option<Continuation>; 2],
        mv: Move,
        failed: &MoveList,
        step: i32,
    ) {
        for before in earlier.into_iter().flatten() {
            if let Some(now) = Continuation::of(pos, mv) {
                self.continuation.reward(before, now, step);
            }
            for &tried in failed {
                if let Some(tried) = Continuation::of(pos, tried) {
                    self.continuation.punish(before, tried, step);
                }
            }
        }
    }

    /// Singular extensions: the table's move of `pos`, if it is the only
    /// good one, to be searched a ply deeper. `known` is what the table
    /// holds for `pos`, about to be searched to `depth` at `ply`.
    ///
    /// A move that is far better than all others is where the line hangs:
    /// if it fails there is nothing to fall back on, so it is worth looking
    /// at more closely. Whether it is, is found out by searching the
    /// position without it, about half as deep, with a window of one point
    /// at the table's score less a margin ([`Tunables::singular_margin`]): if the
    /// others all stay below, the move is singular. With no other legal move
    /// it always is.
    ///
    /// That search is at the same ply as this position. It leaves out
    /// everything that would answer for the whole position: the table, the
    /// null move, reverse futility pruning and internal iterative reduction.
    fn singular_move(
        &mut self,
        pos: &Position,
        depth: u32,
        ply: usize,
        known: Option<Entry>,
    ) -> Option<Move> {
        let (mv, score) = self.singular_candidate(pos, depth, ply, known)?;
        let bar = score - self.tunables.singular_margin() * depth as Score / 100;
        self.singular_tests.0 += 1;
        self.excluded[ply] = Some(mv);
        let others = self.negamax(pos, (depth - 1) / 2, ply, bar - 1, bar);
        self.excluded[ply] = None;
        // The line it found is not this position's.
        self.pv[ply].clear();
        if self.stopped || others >= bar {
            return None;
        }
        self.singular_tests.1 += 1;
        Some(mv)
    }

    /// The table's move of `pos` and its score, if it is to be tested for
    /// being singular:
    ///
    /// - **From [`SINGULAR_MIN_DEPTH`] on,** since the test costs a search.
    /// - **Only with a score to compare with:** the value or a lower bound,
    ///   found at most [`SINGULAR_ENTRY_PLIES`] shallower, not a mate or a
    ///   tablebase result, and not close to the fifty-move rule.
    /// - **Not in check, nor for a move that gives check:** check extensions
    ///   see to those, and both together would make a line longer with every
    ///   move.
    /// - **Not from twice the root's depth on.** Where each side has only one
    ///   good move after another, every move is extended and the depth
    ///   left does not fall; this is what ends such a line.
    /// - **Not while checking a mate,** which searches to an exact depth.
    fn singular_candidate(
        &self,
        pos: &Position,
        depth: u32,
        ply: usize,
        known: Option<Entry>,
    ) -> Option<(Move, Score)> {
        if !self.singular
            || self.checking_mate
            || depth < SINGULAR_MIN_DEPTH
            || ply as u32 >= 2 * self.root_depth
            || pos.halfmove_clock() >= FIFTY_MOVE_GUARD
            || pos.in_check()
        {
            return None;
        }
        let known = known.filter(|known| {
            known.bound != Bound::Upper
                && known.depth + SINGULAR_ENTRY_PLIES >= depth
                && known.score.abs() < DECIDED_BOUND
        })?;
        let mv = known.best.filter(|&mv| is_pseudo_legal(pos, mv))?;
        (!gives_check(pos, mv)).then_some((mv, known.score))
    }

    /// Internal iterative reduction: how many plies less deep to search a
    /// position at `depth` whose table entry gave `table_move`. One ply if
    /// a table is lent, it knows no move for the position, and the depth
    /// is at least [`IIR_MIN_DEPTH`]; none otherwise.
    ///
    /// A position deep in the tree that the table knows no move for has
    /// not been searched before, or its entry was replaced, and its moves
    /// are ordered by guesswork alone. Searching it a ply shallower costs
    /// less where the order is worst, and leaves a move in the table for
    /// the next iteration, which reaches the position again one ply
    /// deeper and starts with that move. Without a table no position ever
    /// has a move from it, so nothing is reduced.
    fn internal_reduction(&mut self, depth: u32, table_move: Option<Move>) -> u32 {
        if self.iir && self.table.is_some() && table_move.is_none() && depth >= IIR_MIN_DEPTH {
            self.iir_reductions += 1;
            1
        } else {
            0
        }
    }

    /// Late move pruning: whether the late quiet moves of `pos`, searched
    /// to `depth` at `ply`, may be skipped. The moves are tried best first
    /// as far as the search can tell, so near the horizon a quiet move that
    /// comes after many others hardly ever matters, and is not searched at
    /// all once [`late_move_limit`] moves have been.
    ///
    /// - **Only up to [`LMP_MAX_DEPTH`].**
    /// - **Not in check:** every way out counts.
    /// - **Not while a null move is verified at this ply,** which must
    ///   search real moves, **nor where the tablebases limit the score**
    ///   (`undecided` is false).
    ///
    /// The caller skips no capture, no promotion and no move that gives
    /// check, and nothing at all while alpha or the best score so far is a
    /// mate or tablebase score: until a move is found that does not lose
    /// by force, each of them could be the one that saves the game. So at
    /// least one legal move is always searched, and a position never looks
    /// like mate because its moves were skipped.
    fn may_prune_late(&self, pos: &Position, depth: u32, ply: usize, undecided: bool) -> bool {
        self.late_pruning
            && depth <= LMP_MAX_DEPTH
            && undecided
            && !self.verifying[ply]
            && !pos.in_check()
    }

    /// Futility pruning: whether quiet moves of `pos`, searched to `depth`
    /// at `ply`, may be skipped because the static evaluation is so far
    /// below alpha that a quiet move is not expected to make up for it (by
    /// more than [`futility_margin`]). It is the mirror image of reverse
    /// futility pruning, and holds under the conditions of late move
    /// pruning (see [`Search::may_prune_late`]), up to [`FP_MAX_DEPTH`].
    ///
    /// The score a skipped move was expected to reach at most counts as a
    /// score of the position, since the move was not shown to be worse. It
    /// is not above alpha, so it is never the position's value, only a more
    /// careful bound.
    fn may_prune_futile(&self, pos: &Position, depth: u32, ply: usize, undecided: bool) -> bool {
        self.move_futility
            && depth <= FP_MAX_DEPTH
            && undecided
            && !self.verifying[ply]
            && !pos.in_check()
    }

    /// Pruning by static exchange evaluation: whether moves of `pos`,
    /// searched to `depth` at `ply`, may be skipped because they lose more
    /// material on their destination square than [`exchange_margin`]
    /// allows. So near the horizon the search hardly ever finds out what
    /// such a move was good for. It holds under the conditions of late move
    /// pruning (see [`Search::may_prune_late`]), up to [`SEE_MAX_DEPTH`],
    /// but for captures and promotions too.
    fn may_prune_losing(&self, pos: &Position, depth: u32, ply: usize, undecided: bool) -> bool {
        self.exchange_pruning
            && depth <= SEE_MAX_DEPTH
            && undecided
            && !self.verifying[ply]
            && !pos.in_check()
    }

    /// Principal variation search and late move reductions: the value, for
    /// the side that moved, of the position `next` after a move that is
    /// not the first of its position, searched `reduction` plies less deep
    /// than the `depth - 1` plies the first move gets.
    ///
    /// The moves are tried best first as far as the search can tell: the
    /// table's move, the captures that win, the killers, then the other
    /// quiet moves by their history. Once the first
    /// move has set alpha, a later one is expected not to beat it, so it is
    /// first only asked, with a window of one point, whether it does: a
    /// question that needs a proof of one bound, which costs less than
    /// the value. Usually the answer is no, and that answer is final.
    ///
    /// - **Late move reductions:** a late quiet move (see
    ///   [`late_move_reduction`]) is asked first at reduced depth. If it
    ///   beats alpha there, the doubt was wrong and it is asked again at
    ///   full depth, so a good late move costs time but is not missed for
    ///   being late.
    /// - **Principal variation search:** a move that beats alpha at full
    ///   depth is searched again with the whole window for its value,
    ///   unless it already reached beta. With a window of one point
    ///   (alpha one below beta), beating alpha is reaching beta, so outside
    ///   the principal variation there is nothing to search again. Not
    ///   below [`PVS_MIN_DEPTH`].
    ///
    /// The caller does not reduce captures and promotions, moves that
    /// give check, moves out of check, the first moves of a position, or
    /// anything at low depth.
    fn search_later(
        &mut self,
        next: &Position,
        depth: u32,
        ply: usize,
        alpha: Score,
        beta: Score,
        reduction: u32,
    ) -> Score {
        if reduction > 0 {
            self.reduced.0 += 1;
            let shallow = depth - 1 - reduction;
            let score = -self.negamax(next, shallow, ply + 1, -alpha - 1, -alpha);
            if self.stopped || score <= alpha {
                return score;
            }
            self.reduced.1 += 1;
        }
        if !self.zero_window || depth < PVS_MIN_DEPTH {
            return -self.negamax(next, depth - 1, ply + 1, -beta, -alpha);
        }
        let score = -self.negamax(next, depth - 1, ply + 1, -alpha - 1, -alpha);
        if self.stopped || score <= alpha || score >= beta {
            return score;
        }
        self.pvs_researches += 1;
        -self.negamax(next, depth - 1, ply + 1, -beta, -alpha)
    }

    /// Reverse futility pruning: near the horizon, a position whose static
    /// evaluation is far above beta is cut off without being searched.
    /// Returns the score to cut off with, or `None`.
    ///
    /// "Far" is [`Tunables::rfp_margin`] for every ply of depth left, less
    /// [`Tunables::rfp_improving`] if the side to move is improving: the side to
    /// move is so well off that the few moves left to search are not
    /// expected to bring it below beta, whatever they are. It is the
    /// mirror image of futility pruning, which gives up on moves that
    /// cannot lift a bad position to alpha.
    ///
    /// - **Only up to [`RFP_MAX_DEPTH`]:** with more moves to come, more
    ///   than the margin can change.
    /// - **Not in check:** the evaluation of a position in check says
    ///   little, and there may be a mate.
    /// - **Not when beta is a mate or tablebase score:** an evaluation
    ///   proves neither.
    ///
    /// The score returned is the evaluation less the margin: still at
    /// least beta, and not more than the pruning itself vouches for.
    ///
    /// `static_eval` holds the evaluation of `pos` once it has been worked
    /// out (see [`Search::static_eval`]).
    fn reverse_futility_cutoff(
        &self,
        pos: &Position,
        depth: u32,
        ply: usize,
        beta: Score,
        static_eval: &mut Option<Score>,
    ) -> Option<Score> {
        if !self.futility || depth > RFP_MAX_DEPTH || beta.abs() >= DECIDED_BOUND || pos.in_check()
        {
            return None;
        }
        let mut margin = self.tunables.rfp_margin() * depth as Score;
        if self.improving(ply) == Some(true) {
            // Never less than nothing, whatever the numbers are tuned to.
            margin = (margin - self.tunables.rfp_improving()).max(0);
        }
        let cautious = self.static_eval(pos, ply, static_eval) - margin;
        (cautious >= beta).then_some(cautious)
    }

    /// The static evaluation of `pos`, at `ply` of the line being searched,
    /// to be compared with those before and after it: `None` in check, where
    /// it says little, and when comparing is switched off.
    fn eval_to_compare(&self, pos: &Position, ply: usize) -> Option<Score> {
        self.uncorrected_eval(pos, ply)
            .map(|eval| self.corrected(pos, eval))
    }

    /// The same as the evaluator gives it: what the search's result is
    /// measured against, to learn a correction.
    fn uncorrected_eval(&self, pos: &Position, ply: usize) -> Option<Score> {
        (self.trends && !pos.in_check()).then(|| self.evaluate_at(pos, ply))
    }

    /// Whether the evaluation is corrected and corrections are learned. Not
    /// while checking a mate, which must not depend on a guess.
    const fn corrects(&self) -> bool {
        self.correction && !self.checking_mate
    }

    /// The evaluation `eval` of `pos`, corrected by how far evaluations were
    /// off with the same pawns before (see `correction.rs`). It never becomes
    /// a decided score.
    fn corrected(&self, pos: &Position, eval: Score) -> Score {
        if !self.corrects() {
            return eval;
        }
        let limit = DECIDED_BOUND - 1;
        let correction = self.corrections.value(pos.side_to_move(), pos.pawn_hash());
        (eval + correction).clamp(-limit, limit)
    }

    /// Learns from the result of searching `pos` to `depth`, `best`, by how
    /// much its evaluation `eval` (without a correction) was off.
    ///
    /// Only where the difference is the evaluation's fault:
    ///
    /// - **Not in check,** where there is no evaluation (the caller has none
    ///   then).
    /// - **Not when the best move captures or promotes:** the position was
    ///   not quiet, and what the search saw is the material won.
    /// - **Not from a mate or a tablebase result,** which no evaluation
    ///   could have known.
    /// - **Only if the result contradicts the evaluation** (see
    ///   [`shows_error`]).
    fn learn_correction(
        &mut self,
        pos: &Position,
        depth: u32,
        eval: Score,
        best: Score,
        bound: Bound,
        best_move: Option<Move>,
    ) {
        if !self.corrects()
            || best.abs() >= DECIDED_BOUND
            || best_move.is_some_and(|mv| !is_quiet(pos, mv))
            || !shows_error(eval, best, bound)
        {
            return;
        }
        self.corrections_learned += 1;
        self.corrections
            .learn(pos.side_to_move(), pos.pawn_hash(), best - eval, depth);
    }

    /// The "improving" flag: whether the side to move at `ply` stands better
    /// than when it was last to move, two plies before, by the static
    /// evaluation; if it was in check then, than four plies before. `None`
    /// if there is nothing to compare: in check, near the root, or after
    /// two checks.
    ///
    /// A side whose moves are working out is worth searching with care, and
    /// is likelier to hold a score above beta; one that is getting worse
    /// will hardly find its rescue among the late quiet moves. So the flag
    /// moves the margin of reverse futility pruning, halves the moves that
    /// late move pruning lets through, and adds a ply to the reductions.
    /// Where it is `None` all three are as they are without it.
    fn improving(&self, ply: usize) -> Option<bool> {
        let now = self.evals[ply]?;
        let before = |plies: usize| ply.checked_sub(plies).and_then(|at| self.evals[at]);
        before(2).or_else(|| before(4)).map(|then| now > then)
    }

    /// The static evaluation of `pos`, worked out the first time it is
    /// asked for and kept in `cache`, so that the prunings of one position
    /// evaluate it once between them, and all go by the same value. `ply` is
    /// where `pos` stands in the line being searched.
    fn static_eval(&self, pos: &Position, ply: usize, cache: &mut Option<Score>) -> Score {
        *cache.get_or_insert_with(|| self.corrected(pos, self.evaluate_at(pos, ply)))
    }

    /// The static evaluation of `pos`, the position at `ply` of the line
    /// being searched: the evaluator's, or with a network the output
    /// layer's from the accumulator kept for that ply, which is the same
    /// number without adding up the whole board again.
    fn evaluate_at(&self, pos: &Position, ply: usize) -> Score {
        let Some(net) = self.network else {
            return self.evaluator.evaluate(pos);
        };
        let accumulator = &self.accumulators[ply];
        // In tests and debug builds every evaluation checks that the
        // accumulator kept is the one the position has.
        if cfg!(any(test, debug_assertions)) {
            assert!(
                *accumulator == Accumulator::from_position(net, pos),
                "the accumulator at ply {ply} is not that of {}",
                pos.to_fen()
            );
        }
        nnue::evaluate(net, accumulator, pos.side_to_move())
    }

    /// With a network, makes the accumulator at `ply` that of `pos`, from
    /// scratch: where a search starts.
    fn refresh_accumulator(&mut self, pos: &Position, ply: usize) {
        if let Some(net) = self.network {
            self.accumulators[ply].refresh(net, pos);
        }
    }

    /// With a network, works out the accumulator at `ply + 1` for `next`,
    /// the position a move (or a null move) leads to from `pos` at `ply`.
    /// Called once the move is known to be searched, before anything is
    /// searched below it.
    fn advance_accumulator(&mut self, pos: &Position, next: &Position, ply: usize) {
        if let Some(net) = self.network {
            let (parents, children) = self.accumulators.split_at_mut(ply + 1);
            children[0].advance_from(net, &parents[ply], pos, next);
        }
    }

    /// Whether a null move may be tried in `pos`: see
    /// [`Search::null_move_cutoff`] for what each condition is for.
    /// `static_eval` as for [`Search::reverse_futility_cutoff`].
    fn null_move_applies(
        &self,
        pos: &Position,
        depth: u32,
        ply: usize,
        beta: Score,
        static_eval: &mut Option<Score>,
    ) -> bool {
        self.null_moves
            && depth >= NULL_MIN_DEPTH
            && !self.no_null[ply]
            && beta.abs() < DECIDED_BOUND
            && !pos.in_check()
            && pieces_of_mover(pos) > 0
            && self.static_eval(pos, ply, static_eval) >= beta
    }

    /// Null-move pruning: if the side to move could pass and still be at
    /// least as well off as `beta`, a real move will nearly always do at
    /// least as well, so the position is not searched. Returns the score
    /// to cut off with, or `None` to search the position as usual (also
    /// after a stop: the caller checks `stopped`).
    ///
    /// "Could pass" is found out by giving the opponent the move and
    /// searching [`null_reduction`] plies shallower than usual, with a
    /// window of one point at beta, since only "at least beta or not" is
    /// asked. It is a large saving and it takes something on trust (as
    /// reverse futility pruning and late move reductions do), so it is
    /// hedged:
    ///
    /// - **Not in check:** passing would leave the king to be taken.
    /// - **Not when the evaluation is below beta:** a side that stands
    ///   worse than beta at rest will seldom prove beta by passing.
    /// - **Not twice running, and not at low depth or with a mate or
    ///   tablebase score as beta:** two passes search the same position
    ///   again shallower, and neither is proved by a reduced search.
    /// - **Not with pawns and king alone.** The reasoning fails exactly in
    ///   zugzwang, where every move makes things worse and passing would
    ///   be best, and pawn endgames are full of it.
    /// - **With one piece left, only after verification.** Zugzwang is
    ///   still common there, so the fail-high is checked by searching the
    ///   position itself at the reduced depth, at least one ply, with
    ///   real moves only: no null move there, and no reverse futility
    ///   pruning, which would answer from the same evaluation that
    ///   allowed the null move. (Below that position the search is the
    ///   ordinary one.)
    fn null_move_cutoff(
        &mut self,
        pos: &Position,
        depth: u32,
        ply: usize,
        beta: Score,
        static_eval: &mut Option<Score>,
    ) -> Option<Score> {
        if !self.null_move_applies(pos, depth, ply, beta, static_eval) {
            return None;
        }
        let reduced = depth.saturating_sub(1 + null_reduction(&self.tunables, depth));
        let mut next = pos.clone();
        next.make_null_move();
        // No piece moves: the child's accumulator is a copy of this one.
        self.advance_accumulator(pos, &next, ply);
        self.played[ply] = None;
        self.nulls.tried += 1;
        self.keys.push(pos.hash());
        self.no_null[ply + 1] = true;
        let score = -self.negamax(&next, reduced, ply + 1, -beta, -beta + 1);
        self.no_null[ply + 1] = false;
        self.keys.pop();
        if self.stopped || score < beta {
            return None;
        }
        self.nulls.failed_high += 1;
        if pieces_of_mover(pos) == 1 {
            self.nulls.verified += 1;
            (self.no_null[ply], self.verifying[ply]) = (true, true);
            // At least a ply: at depth 0 it would be a quiescence search,
            // which stands pat on the evaluation and tries no quiet move.
            let verified = self.negamax(pos, reduced.max(1), ply, beta - 1, beta);
            (self.no_null[ply], self.verifying[ply]) = (false, false);
            if self.stopped || verified < beta {
                return None;
            }
        }
        self.nulls.cutoffs += 1;
        // A mate or a tablebase win seen behind a null move is neither: the
        // opponent did not really pass.
        Some(if score >= DECIDED_BOUND { beta } else { score })
    }

    /// Quiescence search: the value of `pos` once the captures have been
    /// played out, within the window `alpha..beta`.
    ///
    /// A static evaluation is only meaningful in a quiet position. Stopping
    /// the search at a fixed depth and evaluating there would, for example,
    /// count a queen that has just taken a defended pawn as a pawn won (the
    /// "horizon effect"). So at the horizon the search continues, but with
    /// captures and queen promotions only:
    ///
    /// - The side to move may always decline to capture, so the static
    ///   evaluation is a lower bound on its score ("standing pat").
    /// - When it is in check there is no standing pat: every legal move is
    ///   searched, and having none is checkmate.
    /// - When it is not in check and has no legal move at all, that is
    ///   stalemate and a draw, whatever the material says.
    ///
    /// Captures cannot go on for ever, so this ends without a depth limit.
    ///
    /// `ply` 0 means the position is being valued on its own, not as part of
    /// a search from somewhere else; like the root of the main search, it is
    /// then not scored as a dead draw.
    fn quiesce(&mut self, pos: &Position, ply: usize, mut alpha: Score, beta: Score) -> Score {
        if self.should_stop() {
            return DRAW;
        }
        self.seldepth = self.seldepth.max(ply);
        self.nodes += 1;
        self.stats.quiescence_nodes += 1;
        // A capture can leave too little material to mate with. Repetition
        // and the fifty-move rule are not looked for here: captures cannot
        // lead to either, and the quiet moves that get out of a check are
        // few and are not tested for them.
        if ply > 0 && insufficient_material(pos) {
            return DRAW;
        }

        let in_check = pos.in_check();
        // Stalemate has to be seen before standing pat: the side that
        // cannot move is usually far behind, and the evaluation would call
        // the position won for the other side. Generating moves at every
        // node just for this would be costly, so a glance at the pawns and
        // knights rules it out first, which it nearly always does.
        let mut generated = None;
        if !in_check && !has_free_piece(pos) {
            let moves = pseudo_legal_moves(pos);
            if !has_legal_move(pos, &moves) {
                return DRAW;
            }
            generated = Some(moves);
        }
        let mut best = -INFINITY;
        // The static evaluation, where the side to move may stand pat.
        let mut standing = None;
        if !in_check || ply >= MAX_PLY {
            let stand_pat = self.corrected(pos, self.evaluate_at(pos, ply));
            if stand_pat >= beta || ply >= MAX_PLY {
                self.stats.stand_pat_cutoffs += u64::from(stand_pat >= beta);
                return stand_pat;
            }
            best = stand_pat;
            alpha = alpha.max(stand_pat);
            standing = Some(stand_pat);
        }

        let mut any_legal = false;
        // Most valuable victim first: see `ordering.rs` for why this is not
        // optional here. Out of check only captures and queen promotions
        // are tried, and `QuiescencePicker` hands them out in that order
        // one at a time without sorting them all; only the captures and
        // promotions are generated unless the moves are there already from
        // the test for stalemate (the order is the same either way); of
        // those, only the ones that do not lose material on their square: a
        // capture that loses is not a way to show that the position is
        // better than it stands. In check every move is generated and
        // tried, since one of them has to be played.
        let moves = if in_check {
            pseudo_legal_moves(pos)
        } else {
            generated.unwrap_or_else(|| noisy_moves(pos))
        };
        for mv in QuiescencePicker::new(pos, moves, in_check) {
            if !in_check && loses_material(pos, mv) {
                continue;
            }
            let mut next = pos.clone();
            let _undo = next.make_move(mv);
            if next.can_capture_king() {
                continue;
            }
            // Delta pruning: a capture that could not lift the score to
            // alpha even if what it takes were won for nothing, with a
            // margin to spare, is not tried. The position is then worth
            // no more than that hopeful figure, which is what is reported
            // for it rather than the lower standing-pat score. A capture
            // that gives check is tried all the same: the reply is forced,
            // and what it wins may be the next capture, not this one.
            // The figure reported stays below the mate scores: a network's
            // evaluation can be large enough for the sum to pass them, and
            // no capture makes a position that is not a mate into one.
            if let Some(stand_pat) = standing {
                let hopeful = stand_pat + gain(pos, mv) + self.tunables.delta_margin();
                if hopeful <= alpha && !next.in_check() {
                    best = best.max(hopeful.min(MATE_BOUND - 1));
                    continue;
                }
            }
            self.advance_accumulator(pos, &next, ply);
            let first = !any_legal;
            any_legal = true;
            let score = -self.quiesce(&next, ply + 1, -beta, -alpha);
            if self.stopped {
                return DRAW;
            }
            if score > best {
                best = score;
                if score > alpha {
                    alpha = score;
                    if alpha >= beta {
                        self.stats.quiescence_cutoffs += 1;
                        self.stats.quiescence_first_move_cutoffs += u64::from(first);
                        break;
                    }
                }
            }
        }

        if in_check && !any_legal {
            mated_in(ply)
        } else {
            best
        }
    }
}

/// Whether the side to move, which must **not be in check**, has a pawn or
/// a knight that is certain to have a legal move. `false` means "not
/// certain", not "no legal move".
///
/// When the king is not in check, a move can only be illegal by exposing
/// it: a king move onto an attacked square, or a piece leaving a line it
/// shared with its king. A piece that stands on no rank, file or diagonal
/// with its own king therefore moves freely. So a pawn off the king's lines
/// with an empty square ahead, or a knight off them with a square to go to,
/// proves the position is not stalemate, from the bitboards alone and
/// without generating a move.
fn has_free_piece(pos: &Position) -> bool {
    let side = pos.side_to_move();
    let Some(king) = pos.king_square(side) else {
        return false;
    };
    let (ahead, back) = match side {
        Color::White => (pos.pieces_of(side, PieceKind::Pawn).north(), -1),
        Color::Black => (pos.pieces_of(side, PieceKind::Pawn).south(), 1),
    };
    let mut pushes = ahead & !pos.occupied();
    while let Some(to) = pushes.pop_lsb() {
        if to
            .offset(0, back)
            .is_some_and(|from| !on_a_line(from, king))
        {
            return true;
        }
    }
    let mut knights = pos.pieces_of(side, PieceKind::Knight);
    while let Some(from) = knights.pop_lsb() {
        let targets = knight_attacks(from) & !pos.occupied_by(side);
        if !on_a_line(from, king) && !targets.is_empty() {
            return true;
        }
    }
    false
}

/// Whether at least one of the pseudo-legal `moves` of `pos` is legal, for
/// a side to move that is **not in check**.
///
/// Playing a move to test it is costly, so the same reasoning as in
/// [`has_free_piece`] comes first: any move by a piece off the king's lines
/// is legal (en passant aside, which takes a second pawn off a rank). Only
/// when there is no such move are moves played out.
fn has_legal_move(pos: &Position, moves: &MoveList) -> bool {
    let Some(king) = pos.king_square(pos.side_to_move()) else {
        return !moves.is_empty();
    };
    let cannot_be_pinned = |mv: &Move| {
        mv.kind() != MoveKind::EnPassant && mv.from() != king && !on_a_line(mv.from(), king)
    };
    moves.iter().any(cannot_be_pinned)
        || moves.iter().any(|&mv| {
            let mut next = pos.clone();
            let _undo = next.make_move(mv);
            !next.can_capture_king()
        })
}

/// Whether `mv`, a pseudo-legal move of `pos`, gives check: with the piece
/// that moves (or that a pawn becomes), or by opening the line of another
/// one. Worked out without making the move, except for castling and en
/// passant, which are rare and change more than two squares.
fn gives_check(pos: &Position, mv: Move) -> bool {
    let side = pos.side_to_move();
    let (from, to) = (mv.from(), mv.to());
    let (Some(king), Some(piece)) = (pos.king_square(side.flip()), pos.piece_at(from)) else {
        return false;
    };
    if mv.is_castle() || mv.kind() == MoveKind::EnPassant {
        let mut next = pos.clone();
        let _undo = next.make_move(mv);
        return next.in_check();
    }
    let occupied = pos.occupied().without(from).with(to);
    let direct = match mv.promotion().unwrap_or(piece.kind) {
        PieceKind::Pawn => pawn_attacks(side, to).contains(king),
        PieceKind::Knight => knight_attacks(to).contains(king),
        PieceKind::Bishop => bishop_attacks(to, occupied).contains(king),
        PieceKind::Rook => rook_attacks(to, occupied).contains(king),
        PieceKind::Queen => {
            on_a_line(to, king)
                && (bishop_attacks(to, occupied) | rook_attacks(to, occupied)).contains(king)
        }
        PieceKind::King => false,
    };
    if direct || !on_a_line(from, king) {
        return direct;
    }
    // The piece that moved cannot be the one behind the line it opened.
    let of = |kind| pos.pieces_of(side, kind).without(from);
    let queens = of(PieceKind::Queen);
    !(bishop_attacks(king, occupied) & (of(PieceKind::Bishop) | queens)).is_empty()
        || !(rook_attacks(king, occupied) & (of(PieceKind::Rook) | queens)).is_empty()
}

/// Whether two squares share a rank, a file or a diagonal.
const fn on_a_line(a: Square, b: Square) -> bool {
    let files = a.file().abs_diff(b.file());
    let ranks = a.rank().abs_diff(b.rank());
    files == 0 || ranks == 0 || files == ranks
}

/// The score of a position whose side to move has no legal move: checkmate
/// if it is in check, stalemate otherwise.
fn no_moves_score(pos: &Position, ply: usize) -> Score {
    if pos.in_check() { mated_in(ply) } else { DRAW }
}

#[cfg(test)]
mod tests {
    use super::super::mate_in;
    use super::super::tune::{DELTA_MARGIN, RFP_IMPROVING, RFP_MARGIN};
    use super::*;
    use crate::eval::HandCrafted;

    // The formulas with the numbers of a normal build.

    fn late_move_reduction(depth: u32, searched: u32) -> u32 {
        super::late_move_reduction(&Tunables::DEFAULT, depth, searched)
    }

    fn late_move_limit(depth: u32) -> u32 {
        super::late_move_limit(&Tunables::DEFAULT, depth)
    }

    fn futility_margin(depth: u32) -> Score {
        super::futility_margin(&Tunables::DEFAULT, depth)
    }

    fn exchange_margin(depth: u32, quiet: bool) -> i32 {
        super::exchange_margin(&Tunables::DEFAULT, depth, quiet)
    }

    fn null_reduction(depth: u32) -> u32 {
        super::null_reduction(&Tunables::DEFAULT, depth)
    }

    /// Every number that can be tuned is one the search uses: a search with
    /// it at one end of its range or the other visits other positions.
    #[cfg(feature = "tune")]
    #[test]
    fn every_tunable_number_changes_the_search() {
        let nodes = |tunables: Tunables| {
            // A middlegame, and an endgame deep enough for singular extensions
            // and for the largest history step to matter.
            [
                (KIWIPETE, 7),
                ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 12),
            ]
            .map(|(text, depth)| {
                let mut table = TranspositionTable::new(8).unwrap();
                let mut searcher = Search::new(&HandCrafted)
                    .with_limits(Limits::depth(depth))
                    .with_tunables(tunables)
                    .with_table(&mut table);
                searcher.iterate(&fen(text), &mut |_| {});
                searcher.nodes()
            })
        };
        let usual = nodes(Tunables::DEFAULT);
        for parameter in Tunables::PARAMETERS {
            let changed = [parameter.min, parameter.max].map(|value| {
                let mut tunables = Tunables::DEFAULT;
                tunables.set(parameter.name, value).unwrap();
                nodes(tunables) != usual
            });
            assert_eq!(changed, [true, true], "{}", parameter.name);
        }
    }

    fn fen(text: &str) -> Position {
        Position::from_fen(text).unwrap()
    }

    fn search(text: &str, depth: u32) -> Outcome {
        Search::new(&HandCrafted).fixed_depth(&fen(text), depth)
    }

    /// As [`search`], without check extensions: for the tests that need
    /// the search to stop at the depth given.
    fn unextended(text: &str, depth: u32) -> Outcome {
        let mut searcher = Search::new(&HandCrafted);
        searcher.check_extensions = false;
        searcher.fixed_depth(&fen(text), depth)
    }

    fn best(text: &str, depth: u32) -> String {
        search(text, depth)
            .best_move
            .map(|mv| mv.to_string())
            .unwrap()
    }

    /// The exact quiescence value of a position: a full window leaves
    /// nothing to prune against.
    fn quiet_value(pos: &Position, ply: usize) -> Score {
        Search::new(&HandCrafted).quiesce(pos, ply, -INFINITY, INFINITY)
    }

    /// Plain minimax with no pruning at all: the definition that alpha-beta
    /// must agree with. Its leaves are valued by a full-window quiescence
    /// search, the same leaf value the real search uses. Returns the score
    /// and counts the nodes visited, quiescence nodes included.
    fn minimax(pos: &mut Position, depth: u32, ply: usize, nodes: &mut u64) -> Score {
        // The same draw rules as the real search, apart from repetition,
        // which cannot arise within three plies of these positions.
        if ply > 0 && Search::new(&HandCrafted).is_draw(pos) {
            *nodes += 1;
            return DRAW;
        }
        if depth == 0 {
            let mut leaf = Search::new(&HandCrafted);
            let value = leaf.quiesce(pos, ply, -INFINITY, INFINITY);
            *nodes += leaf.nodes();
            return value;
        }
        *nodes += 1;
        let moves = legal_moves(pos);
        if moves.is_empty() {
            return no_moves_score(pos, ply);
        }
        let mut best = -INFINITY;
        for &mv in &moves {
            let undo = pos.make_move(mv);
            best = best.max(-minimax(pos, depth - 1, ply + 1, nodes));
            pos.unmake_move(mv, undo);
        }
        best
    }

    /// Pruning must never change the answer, only the work.
    #[test]
    fn alpha_beta_agrees_with_minimax() {
        // Unpruned minimax with a full quiescence search at every leaf is
        // very expensive on busy positions, so those go one ply less deep.
        let positions = [
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                3,
            ),
            (KIWIPETE, 2),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 3),
            (
                "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
                2,
            ),
            (
                "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
                2,
            ),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 b - - 0 10",
                2,
            ),
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 3),
            ("4k3/8/8/3q4/8/8/8/3RK3 b - - 0 1", 3),
            (
                "r1bqk2r/pppp1ppp/2n2n2/4p3/1bB1P3/2N2N2/PPPP1PPP/R1BQK2R w KQkq - 0 1",
                2,
            ),
        ];
        for (text, deepest) in positions {
            for depth in 1..=deepest {
                let mut pos = fen(text);
                let mut minimax_nodes = 0;
                let expected = minimax(&mut pos, depth, 0, &mut minimax_nodes);

                // Check extensions search deeper than minimax does, which
                // is not pruning: they are compared with it switched off.
                let mut searcher = Search::new(&HandCrafted);
                searcher.check_extensions = false;
                // Nor is late move pruning a pruning that keeps the value.
                (searcher.late_pruning, searcher.move_futility) = (false, false);
                searcher.exchange_pruning = false;
                // Minimax takes the evaluations as they are.
                searcher.correction = false;
                let outcome = searcher.fixed_depth(&pos, depth);
                assert_eq!(outcome.score, expected, "{text} depth {depth}");
                assert!(searcher.nodes() <= minimax_nodes, "{text} depth {depth}");
                assert_eq!(pos, fen(text), "the position must be restored");

                // The move it names really leads to that score.
                let mv = outcome.best_move.unwrap();
                let undo = pos.make_move(mv);
                let reply = minimax(&mut pos, depth - 1, 1, &mut 0);
                pos.unmake_move(mv, undo);
                assert_eq!(-reply, expected, "{text} depth {depth} move {mv}");
            }
        }
    }

    #[test]
    fn pruning_saves_work_at_depth() {
        let text = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
        let mut minimax_nodes = 0;
        minimax(&mut fen(text), 4, 0, &mut minimax_nodes);
        let mut searcher = Search::new(&HandCrafted);
        searcher.fixed_depth(&fen(text), 4);
        assert!(searcher.nodes() * 2 < minimax_nodes);
    }

    #[test]
    fn takes_a_hanging_queen() {
        assert_eq!(best("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", 1), "d1d5");
        assert_eq!(best("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", 3), "d1d5");
        // And does not put its own queen where it can be taken for nothing.
        let outcome = search("4k3/8/8/3q4/8/8/8/3RK3 b - - 0 1", 2);
        assert!(outcome.score > 300, "Black keeps the queen: {outcome:?}");
    }

    #[test]
    fn finds_mate_in_one() {
        let text = "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1";
        let outcome = search(text, 2);
        assert_eq!(outcome.score, mate_in(1));
        assert_eq!(best(text, 2), "a1a8");
        assert_eq!(
            search(text, 1).score,
            mate_in(1),
            "seen at depth 1 through the check"
        );
        // Deeper searches still report the same, quickest, mate.
        assert_eq!(search(text, 4).score, mate_in(1));
    }

    #[test]
    fn finds_mate_in_two() {
        // Two rooks against a bare king in the corner: cut off the seventh
        // rank, then mate on the eighth. Either rook can go first.
        let text = "7k/8/8/8/8/8/R7/1R4K1 w - - 0 1";
        let outcome = search(text, 4);
        assert_eq!(outcome.score, mate_in(3));
        assert!(["b1b7", "a2a7"].contains(&best(text, 4).as_str()));
        // One ply shallower the mating move is the last one searched; the
        // quiescence search sees that the reply to its check does not exist.
        assert_eq!(search(text, 3).score, mate_in(3));
        // Shallower than that the mate is beyond the horizon.
        assert!(!crate::search::is_mate_score(search(text, 2).score));
    }

    #[test]
    fn sees_its_own_defeat_coming() {
        // After 1. Rb7 Black's only move is Kg8, and Ra8 is mate.
        let outcome = search("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 3);
        assert_eq!(outcome.score, mated_in(2));
        assert_eq!(outcome.best_move.unwrap().to_string(), "h8g8");
    }

    #[test]
    fn checkmate_and_stalemate_at_the_root() {
        let mated = search("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1", 3);
        assert_eq!(mated.score, mated_in(0));
        assert_eq!(mated.best_move, None);
        let stalemate = search("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 3);
        assert_eq!(stalemate.score, DRAW);
        assert_eq!(stalemate.best_move, None);
    }

    /// Whether the side to move in `pos` is stalemated.
    fn is_stalemate(pos: &Position) -> bool {
        legal_moves(pos).is_empty() && !pos.in_check()
    }

    /// A queen up with three tempting moves, Qf7, Qg6 and Kg6, that leave
    /// the bare king without a legal move and not in check. A search that
    /// scored "no legal moves" as a win would play one of them and report a
    /// mate; this one must count them as draws and keep the win instead.
    #[test]
    fn stalemate_is_scored_as_a_draw_inside_the_tree() {
        let text = "7k/8/4QK2/8/8/8/8/8 w - - 0 1";
        let stalemating = ["e6f7", "e6g6", "f6g6"];
        for text_move in stalemating {
            let mut pos = fen(text);
            let mv = pos.parse_move(text_move).unwrap();
            let _undo = pos.make_move(mv);
            assert!(is_stalemate(&pos), "{text_move}");
        }
        // Depth 1 as well: there the stalemates sit at the horizon, where
        // quiescence search has to recognise them.
        for depth in 1..=3 {
            let outcome = search(text, depth);
            let chosen = outcome.best_move.unwrap();
            assert!(
                !stalemating.contains(&chosen.to_string().as_str()),
                "depth {depth}: {chosen}"
            );
            let mut pos = fen(text);
            let _undo = pos.make_move(chosen);
            assert!(!is_stalemate(&pos), "depth {depth}: {chosen}");
            assert!(outcome.score > 500, "depth {depth}: {outcome:?}");
            // Mate is three plies away, so only depth 3 may report one.
            assert_eq!(
                crate::search::is_mate_score(outcome.score),
                depth == 3,
                "depth {depth}: {outcome:?}"
            );
        }
    }

    /// At the horizon a stalemate is a draw, not the static evaluation,
    /// which would call a position a queen down lost.
    #[test]
    fn quiescence_scores_stalemate_as_a_draw() {
        let stalemate = fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
        assert!(is_stalemate(&stalemate));
        assert!(HandCrafted.evaluate(&stalemate) < -800);
        assert_eq!(quiet_value(&stalemate, 0), DRAW);
        assert_eq!(quiet_value(&stalemate, 3), DRAW);
        // Even when the window says the evaluation would be good enough.
        let mut searcher = Search::new(&HandCrafted);
        assert_eq!(searcher.quiesce(&stalemate, 1, -2_000, -1_000), DRAW);

        // A one-ply search must not walk into one: after Kb2 the black king
        // on d1 has no move.
        let text = "8/8/8/8/8/8/5Q2/K2k4 w - - 0 1";
        let mut pos = fen(text);
        let trap = pos.parse_move("a1b2").unwrap();
        let _undo = pos.make_move(trap);
        assert!(is_stalemate(&pos));
        assert_ne!(best(text, 1), "a1b2");
    }

    /// The principal variation must be a line of legal moves that really
    /// leads to the reported score.
    #[test]
    fn the_principal_variation_explains_the_score() {
        // Busy middlegames are searched less deep, which keeps this test
        // quick.
        let positions = [
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                3,
            ),
            (KIWIPETE, 2),
            (ROOK_ENDGAME, 4),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 b - - 0 10",
                2,
            ),
            ("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", 4),
        ];
        for (text, deepest) in positions {
            for depth in 1..=deepest {
                let outcome = search(text, depth);
                assert_eq!(outcome.pv.first().copied(), outcome.best_move, "{text}");
                // At least the depth; longer where a check was extended.
                let plies = outcome.pv.len();
                assert!(plies >= depth as usize, "{text} depth {depth}");

                let mut pos = fen(text);
                for mv in &outcome.pv {
                    assert!(legal_moves(&pos).contains(mv), "{text}: {mv} is not legal");
                    let _undo = pos.make_move(*mv);
                }
                // These positions have no mate or draw within these depths, so
                // the line runs to the horizon and ends in a position whose
                // quiescence value, seen from the root side, is the score.
                let from_root_side = if plies.is_multiple_of(2) { 1 } else { -1 };
                let leaf = quiet_value(&pos, plies) * from_root_side;
                assert_eq!(leaf, outcome.score, "{text} depth {depth}");
            }
        }
    }

    #[test]
    fn the_principal_variation_of_a_mate_ends_in_checkmate() {
        let outcome = search("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 4);
        assert_eq!(
            outcome.pv.len(),
            3,
            "mate in two is three plies: {:?}",
            outcome.pv
        );
        let mut pos = fen("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1");
        for mv in &outcome.pv {
            assert!(legal_moves(&pos).contains(mv));
            let _undo = pos.make_move(*mv);
        }
        assert!(pos.in_check() && legal_moves(&pos).is_empty());

        // No legal move at the root: nothing to play.
        assert!(search("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1", 3).pv.is_empty());
    }

    /// Plays `moves` from `pos` and returns the hashes of the positions
    /// passed through, for use as game history.
    fn play(pos: &mut Position, moves: &[&str]) -> Vec<u64> {
        let mut keys = Vec::new();
        for text in moves {
            keys.push(pos.hash());
            let mv = pos.parse_move(text).unwrap();
            let _undo = pos.make_move(mv);
        }
        keys
    }

    /// A queen down, Black can still draw by returning to a position the
    /// game has already been through. The search sees that only when it is
    /// told the game's history.
    #[test]
    fn the_losing_side_takes_a_repetition_from_the_game_history() {
        let mut pos = fen("7k/8/8/8/8/2K5/8/1Q6 w - - 10 30");
        let history = play(&mut pos, &["b1c1", "h8g8", "c1b1"]);
        assert_eq!(pos.to_fen(), "6k1/8/8/8/8/2K5/8/1Q6 b - - 13 31");

        let blind = Search::new(&HandCrafted).fixed_depth(&pos.clone(), 2);
        assert!(blind.score < -500, "without history Black is just lost");

        let informed = Search::new(&HandCrafted)
            .with_history(&history)
            .fixed_depth(&pos, 2);
        assert_eq!(informed.score, DRAW);
        assert_eq!(informed.best_move.unwrap().to_string(), "g8h8");
    }

    /// A perpetual check, with no game history at all: a queen and a rook
    /// down, White checks on e8 and h5 for ever, and Black's king has one
    /// square each time. The fourth ply returns to the root position, which
    /// the search can only know from the hashes it recorded on its own way
    /// down.
    #[test]
    fn a_repetition_inside_the_search_line_is_a_draw() {
        let text = "6k1/6p1/8/7Q/8/7K/1r6/q7 w - - 0 1";
        let root = fen(text);
        let mut pos = root.clone();
        for (check, only_reply) in [("h5e8", "g8h7"), ("e8h5", "h7g8")] {
            let mv = pos.parse_move(check).unwrap();
            let _undo = pos.make_move(mv);
            let replies = legal_moves(&pos);
            assert_eq!(replies.len(), 1, "after {check}");
            assert_eq!(replies[0].to_string(), only_reply);
            let _undo = pos.make_move(replies[0]);
        }
        assert_eq!(pos.hash(), root.hash(), "four plies return to the root");

        // Without check extensions three plies do not reach the
        // repetition: White is simply lost. With them each of the two
        // checks is searched a ply deeper, and three plies reach it.
        assert!(unextended(text, 3).score < -300);
        assert_eq!(search(text, 3).score, DRAW);
        // Four do, and the draw is the best White can get.
        let mut searcher = Search::new(&HandCrafted).with_history(&[1, 2, 3]);
        let outcome = searcher.fixed_depth(&root, 4);
        assert_eq!(outcome.score, DRAW);
        let line: Vec<String> = outcome.pv.iter().map(ToString::to_string).collect();
        assert_eq!(line, ["h5e8", "g8h7", "e8h5", "h7g8"]);
        // The search took back every hash it recorded, including those of
        // the many illegal moves it tried while in check.
        assert_eq!(searcher.keys, [1, 2, 3]);

        // The same perpetual entered from outside: the queen starts on e2,
        // so the root position never comes back. The position that repeats
        // is the one after Qe8+, one ply down, which only the hashes
        // recorded inside the tree can show. It comes back at ply 5.
        let text = "6k1/6p1/8/8/8/7K/1r2Q3/q7 w - - 0 1";
        assert!(unextended(text, 4).score < -300);
        let outcome = search(text, 5);
        assert_eq!(outcome.score, DRAW);
        let line: Vec<String> = outcome.pv.iter().map(ToString::to_string).collect();
        assert_eq!(line, ["e2e8", "g8h7", "e8h5", "h7g8", "h5e8"]);
    }

    #[test]
    fn the_fifty_move_rule_ends_the_line() {
        // Mate in two is on the board, but every move brings the clock to
        // 100 and nothing can reset it.
        assert_eq!(search("7k/8/8/8/8/8/R7/1R4K1 w - - 99 80", 4).score, DRAW);
        // With one ply less on the clock the mate is still too late.
        assert_eq!(search("7k/8/8/8/8/8/R7/1R4K1 w - - 98 80", 4).score, DRAW);
        // Delivered on exactly the hundredth ply, the mate counts.
        assert_eq!(
            search("7k/8/8/8/8/8/R7/1R4K1 w - - 97 80", 4).score,
            mate_in(3)
        );
        assert_eq!(
            search("7k/8/8/8/8/8/R7/1R4K1 w - - 0 80", 4).score,
            mate_in(3)
        );
    }

    #[test]
    fn bare_material_is_a_draw_inside_the_tree() {
        // After the rooks come off there are only kings: White must
        // recapture (the alternatives stay a rook down) and that is a draw.
        let outcome = search("4k3/8/8/8/8/8/8/3rK3 w - - 0 1", 2);
        assert_eq!(outcome.score, DRAW);
        assert_eq!(outcome.best_move.unwrap().to_string(), "e1d1");
        // King and knight against king: every line is drawn at once, so the
        // search visits the root and one node per root move, however deep it
        // was asked to go.
        let dead = fen("4k3/8/8/8/8/8/8/3NK3 w - - 0 1");
        let mut searcher = Search::new(&HandCrafted);
        assert_eq!(searcher.fixed_depth(&dead, 3).score, DRAW);
        assert_eq!(searcher.nodes(), 1 + legal_moves(&dead).len() as u64);
    }

    const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
    /// Perft position 3: few pieces, so deeper searches stay quick.
    const ROOK_ENDGAME: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";

    #[test]
    fn a_node_limit_stops_the_search_and_restores_the_key_history() {
        let pos = fen(KIWIPETE);
        let mut searcher = Search::new(&HandCrafted)
            .with_history(&[1, 2, 3])
            .with_limits(Limits::nodes(500));
        let outcome = searcher.fixed_depth(&pos, 4);
        assert!(searcher.was_stopped());
        assert_eq!(searcher.nodes(), 500, "stops exactly at the limit");
        // Unwinding took back every hash recorded on the way down. (The
        // position itself cannot change: the search only borrows it.)
        assert_eq!(searcher.keys, [1, 2, 3]);
        // Whatever move it names is legal; the next test checks that it was
        // searched completely.
        if let Some(mv) = outcome.best_move {
            assert!(legal_moves(&pos).contains(&mv));
        }
    }

    /// A search cut short answers from the root moves it finished and from
    /// nothing else. White is a queen down here, so every move scores far
    /// below zero; the half-searched move comes back as zero and would win
    /// the comparison if it were allowed to take part.
    #[test]
    fn an_interrupted_search_ignores_the_move_it_was_working_on() {
        let pos = fen("4k3/8/8/3q4/8/8/P7/4K3 w - - 0 1");
        let depth = 3;
        // The exact value of each root move, in the order they are tried.
        let mut exact = Vec::new();
        for &mv in &legal_moves(&pos) {
            let mut next = pos.clone();
            let _undo = next.make_move(mv);
            let mut child = Search::new(&HandCrafted);
            (child.late_pruning, child.move_futility) = (false, false);
            child.exchange_pruning = false;
            child.keys.push(pos.hash());
            let score = -child.negamax(&next, depth - 1, 1, -INFINITY, INFINITY);
            assert!(score < -300, "{mv}: {score}");
            exact.push((score, mv));
        }
        // What the search may answer: nothing, or the best of the first one,
        // two, three... root moves, the earliest of equals.
        let mut allowed = vec![(DRAW, None)];
        for done in 1..=exact.len() {
            let best = exact[..done].iter().map(|&(score, _)| score).max().unwrap();
            let first = exact[..done].iter().find(|&&(score, _)| score == best);
            allowed.push((best, first.map(|&(_, mv)| mv)));
        }

        let mut full = Search::new(&HandCrafted);
        (full.late_pruning, full.move_futility) = (false, false);
        full.exchange_pruning = false;
        let complete = full.fixed_depth(&pos, depth);
        assert_eq!(allowed.last(), Some(&(complete.score, complete.best_move)));
        let total = full.nodes();

        let mut named_a_move = 0;
        for quarter in 1..=3 {
            let limit = total * quarter / 4;
            let mut searcher = Search::new(&HandCrafted).with_limits(Limits::nodes(limit));
            (searcher.late_pruning, searcher.move_futility) = (false, false);
            searcher.exchange_pruning = false;
            let outcome = searcher.fixed_depth(&pos, depth);
            assert!(searcher.was_stopped(), "limit {limit}");
            assert!(
                allowed.contains(&(outcome.score, outcome.best_move)),
                "limit {limit}: {outcome:?}"
            );
            named_a_move += u32::from(outcome.best_move.is_some());
        }
        assert!(named_a_move >= 2, "the limits must fall between root moves");
    }

    #[test]
    fn a_generous_node_limit_changes_nothing() {
        let unlimited = search(ROOK_ENDGAME, 3);
        let mut searcher = Search::new(&HandCrafted).with_limits(Limits::nodes(u64::MAX));
        let limited = searcher.fixed_depth(&fen(ROOK_ENDGAME), 3);
        assert!(!searcher.was_stopped());
        assert_eq!(limited, unlimited);
    }

    #[test]
    fn a_raised_stop_flag_ends_the_search_at_the_next_check() {
        let flag = AtomicBool::new(true);
        let pos = fen(KIWIPETE);
        let mut searcher = Search::new(&HandCrafted).with_stop_flag(&flag);
        let outcome = searcher.fixed_depth(&pos, 5);
        assert!(searcher.was_stopped());
        // Seen before the first node, since zero is a multiple of the interval.
        assert_eq!(searcher.nodes(), 0);
        assert_eq!(outcome.best_move, None);

        // A flag that is never raised does not disturb the search.
        let calm = AtomicBool::new(false);
        let mut searcher = Search::new(&HandCrafted).with_stop_flag(&calm);
        assert_eq!(searcher.fixed_depth(&pos, 2), search(KIWIPETE, 2));
        assert!(!searcher.was_stopped());
    }

    #[test]
    fn a_passed_deadline_ends_the_search() {
        let pos = fen(KIWIPETE);
        let mut searcher = Search::new(&HandCrafted).with_limits(Limits::until(Instant::now()));
        searcher.fixed_depth(&pos, 6);
        assert!(searcher.was_stopped());
        assert!(searcher.nodes() <= CHECK_INTERVAL);
    }

    /// A deadline cell that is never set changes nothing: the same outcome
    /// and the same nodes as a search without one.
    #[test]
    fn an_unset_deadline_cell_changes_nothing() {
        let pos = fen(KIWIPETE);
        let mut plain = Search::new(&HandCrafted);
        let expected = plain.fixed_depth(&pos, 4);
        let cell = DeadlineCell::new();
        let mut searcher = Search::new(&HandCrafted).with_deadline_cell(&cell);
        assert_eq!(searcher.fixed_depth(&pos, 4), expected);
        assert_eq!(searcher.nodes(), plain.nodes());
        assert!(!searcher.was_stopped());
    }

    /// A passed deadline in the cell ends the search as one in the limits
    /// does, and whichever of the two comes first applies.
    #[test]
    fn the_earlier_of_the_two_deadlines_ends_the_search() {
        let pos = fen(KIWIPETE);
        let far = Instant::now() + Duration::from_secs(3600);
        for fixed in [None, Some(far)] {
            let cell = DeadlineCell::new();
            cell.set(Some(Instant::now()));
            let limits = Limits {
                deadline: fixed,
                ..Limits::NONE
            };
            let mut searcher = Search::new(&HandCrafted)
                .with_limits(limits)
                .with_deadline_cell(&cell);
            searcher.fixed_depth(&pos, 6);
            assert!(searcher.was_stopped(), "{fixed:?}");
            assert!(searcher.nodes() <= CHECK_INTERVAL);
        }
        // A far deadline in the cell does not lift a passed one in the limits.
        let cell = DeadlineCell::new();
        cell.set(Some(far));
        let mut searcher = Search::new(&HandCrafted)
            .with_limits(Limits::until(Instant::now()))
            .with_deadline_cell(&cell);
        searcher.fixed_depth(&pos, 6);
        assert!(searcher.was_stopped());
        assert!(searcher.nodes() <= CHECK_INTERVAL);
    }

    /// A deadline set from another thread while the search runs reaches it:
    /// a search with no limits at all, which would otherwise go on to the
    /// maximum depth, ends soon after, and not before. (Whether it ends
    /// inside an iteration or between two, where `was_stopped` stays false
    /// because the last iteration finished, depends on the moment.)
    #[test]
    fn a_deadline_set_while_searching_ends_the_search() {
        let pos = fen(KIWIPETE);
        let cell = DeadlineCell::new();
        let start = Instant::now();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(50));
                cell.set(Some(Instant::now()));
            });
            let mut searcher = Search::new(&HandCrafted).with_deadline_cell(&cell);
            let outcome = searcher.iterate(&pos, &mut |_| {});
            assert!(start.elapsed() >= Duration::from_millis(50));
            assert!(outcome.best_move.is_some());
        });
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
    }

    /// Runs iterative deepening and collects the reports.
    fn iterate(text: &str, limits: Limits) -> (Outcome, Vec<Report>, bool) {
        let mut reports = Vec::new();
        let mut searcher = Search::new(&HandCrafted).with_limits(limits);
        let outcome = searcher.iterate(&fen(text), &mut |report| reports.push(report.clone()));
        (outcome, reports, searcher.was_stopped())
    }

    /// Without a table, deepening to depth N gives what a direct depth-N
    /// search gives in these positions (the killer moves kept from the
    /// shallower iterations do not change the result here).
    #[test]
    fn iterating_to_a_depth_equals_searching_that_depth() {
        for text in [
            crate::board::START_FEN,
            "4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1",
            ROOK_ENDGAME,
        ] {
            let (outcome, reports, stopped) = iterate(text, Limits::depth(3));
            assert!(!stopped);
            assert_eq!(outcome, search(text, 3), "{text}");
            // One report per depth, in order, each matching that depth.
            assert_eq!(reports.len(), 3);
            for (report, depth) in reports.iter().zip(1..) {
                assert_eq!(report.depth, depth);
                let direct = search(text, depth);
                assert_eq!((report.score, &report.pv), (direct.score, &direct.pv));
            }
            assert!(reports.windows(2).all(|pair| pair[0].nodes < pair[1].nodes));
            assert!(
                reports
                    .windows(2)
                    .all(|pair| pair[0].elapsed <= pair[1].elapsed)
            );
        }
    }

    #[test]
    fn iteration_stops_once_a_mate_is_proven() {
        // Mate in two (three plies) is proven at depth 3; nothing deeper is
        // searched.
        let (outcome, reports, _) = iterate("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", Limits::depth(12));
        assert_eq!(outcome.score, mate_in(3));
        assert_eq!(reports.last().unwrap().depth, 3);
        // Being mated in one (two plies) is proven at depth 2.
        let (lost, reports, _) = iterate("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", Limits::depth(12));
        assert_eq!(lost.score, mated_in(2));
        assert_eq!(reports.last().unwrap().depth, 2);
        // A mate score alone does not end the search. Here depth 1 already
        // reports mate in two (Re8+ Qxe8, Qxe8#), seen through the checks
        // and captures of quiescence search, which does not look at every
        // move and so cannot prove it the shortest. The search goes on until
        // the mate fits inside the depth, at depth 3.
        let (outcome, reports, _) =
            iterate("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", Limits::depth(12));
        assert_eq!(reports[0].score, mate_in(3), "seen at depth 1");
        assert_eq!(reports.len(), 3, "but only proven at depth 3");
        assert_eq!(outcome.score, mate_in(3));
    }

    #[test]
    fn iteration_ends_at_once_when_there_is_nothing_to_search() {
        let (mated, reports, _) = iterate("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1", Limits::depth(9));
        assert_eq!((mated.score, mated.best_move), (mated_in(0), None));
        assert_eq!(reports.len(), 1);
        let (stale, reports, _) = iterate("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", Limits::depth(9));
        assert_eq!((stale.score, stale.best_move), (DRAW, None));
        assert_eq!(reports.len(), 1);
    }

    /// A limit that interrupts an iteration discards it: the answer is the
    /// last depth that finished, which is always a complete, legal answer.
    #[test]
    fn an_interrupted_iteration_is_discarded() {
        // Find how many nodes three and four iterations take, then set the
        // limit between them so the fourth is cut off partway.
        let (_, three, _) = iterate(ROOK_ENDGAME, Limits::depth(3));
        let (_, four, _) = iterate(ROOK_ENDGAME, Limits::depth(4));
        let (after_three, after_four) = (three[2].nodes, four[3].nodes);
        let limit = after_three + (after_four - after_three) / 2;

        let (outcome, reports, stopped) = iterate(ROOK_ENDGAME, Limits::nodes(limit));
        assert!(stopped);
        assert_eq!(reports.last().unwrap().depth, 3);
        assert_eq!(outcome, search(ROOK_ENDGAME, 3));
    }

    /// A first iteration of ordinary length completes even with a one-node
    /// limit, a raised stop flag or a passed deadline. Kiwipete's is on the
    /// long side of ordinary: longer than the interval between looks at
    /// the clock in the rest of the search.
    #[test]
    fn an_ordinary_first_iteration_always_completes() {
        let whole = search(KIWIPETE, 1);
        let mut direct = Search::new(&HandCrafted);
        direct.fixed_depth(&fen(KIWIPETE), 1);
        assert!(direct.nodes() > CHECK_INTERVAL);
        assert!(direct.nodes() < FIRST_DEPTH_CHECK_INTERVAL);

        let (outcome, reports, stopped) = iterate(KIWIPETE, Limits::nodes(1));
        assert_eq!(reports.len(), 1);
        assert_eq!(outcome, whole);
        // The limit is noticed between iterations, so no second one is
        // started only to be thrown away: nothing was interrupted.
        assert!(!stopped);

        let flag = AtomicBool::new(true);
        let mut searcher = Search::new(&HandCrafted).with_stop_flag(&flag);
        let mut count = 0;
        let outcome = searcher.iterate(&fen(KIWIPETE), &mut |_| count += 1);
        assert_eq!((count, &outcome), (1, &whole));
        assert!(!searcher.was_stopped());

        let (outcome, reports, stopped) = iterate(KIWIPETE, Limits::until(Instant::now()));
        assert_eq!((reports.len(), &outcome), (1, &whole));
        assert!(!stopped);
    }

    /// Eight queens a side: the first depth takes some 600,000 positions,
    /// nearly all of them in quiescence search. (With nine a side it takes
    /// millions, and seconds: that was known issue KI-10.)
    const MANY_QUEENS: &str = "qqqqkqqq/q7/8/8/8/8/Q7/QQQQKQQQ w - - 0 1";

    /// Where the first iteration is long but its first root move is not,
    /// the stop flag and the clock end it at their first look, 65,536
    /// positions in, which here comes after the first root move: the
    /// answer is then that move with its exact value, or the best of the
    /// first few, and no report is made.
    #[test]
    fn a_long_first_iteration_can_be_stopped_after_its_first_move() {
        let pos = fen(MANY_QUEENS);
        // The first root move and what searching it alone costs and finds.
        let first = table_move_first(&pos, &pseudo_legal_moves(&pos), None, Killers::NONE)
            .iter()
            .copied()
            .find(|&mv| legal_moves(&pos).contains(&mv))
            .unwrap();
        let mut next = pos.clone();
        let _undo = next.make_move(first);
        let mut child = Search::new(&HandCrafted);
        child.keys.push(pos.hash());
        let first_score = -child.negamax(&next, 0, 1, -INFINITY, INFINITY);
        let first_nodes = child.nodes() + 1;
        assert!(first_nodes < FIRST_DEPTH_CHECK_INTERVAL);
        let mut direct = Search::new(&HandCrafted);
        direct.fixed_depth(&pos, 1);
        assert!(direct.nodes() > first_nodes + 2 * FIRST_DEPTH_CHECK_INTERVAL);

        let flag = AtomicBool::new(true);
        let mut by_flag = Search::new(&HandCrafted).with_stop_flag(&flag);
        let late = Limits::until(Instant::now());
        let mut by_clock = Search::new(&HandCrafted).with_limits(late);
        for searcher in [&mut by_flag, &mut by_clock] {
            let mut count = 0;
            let outcome = searcher.iterate(&pos, &mut |_| count += 1);
            assert!(searcher.was_stopped());
            assert_eq!(count, 0, "an interrupted iteration is not reported");
            // It went on to the end of the first move and at most to the
            // next look at the flag and the clock.
            assert!(searcher.nodes() >= first_nodes);
            assert!(searcher.nodes() <= first_nodes + FIRST_DEPTH_CHECK_INTERVAL);
            assert!(legal_moves(&pos).contains(&outcome.best_move.unwrap()));
            assert!(outcome.score >= first_score);
            if outcome.best_move == Some(first) {
                assert_eq!(outcome.score, first_score);
            }
            assert_eq!(outcome.pv.first(), outcome.best_move.as_ref());
            assert_eq!(searcher.keys, [], "the path was unwound");
        }
        // And the search can be used again: stopped is not a lasting state.
        flag.store(false, Ordering::Relaxed);
        by_flag.limits = Limits::depth(1);
        let mut count = 0;
        let whole = by_flag.iterate(&fen(ROOK_ENDGAME), &mut |_| count += 1);
        assert_eq!((count, whole), (1, search(ROOK_ENDGAME, 1)));
        assert!(!by_flag.was_stopped());
    }

    /// Nine queens a side: the first root move alone takes far more than
    /// [`FIRST_DEPTH_CHECK_INTERVAL`] positions.
    const NINE_QUEENS: &str = "qqqqkqqq/qq6/8/8/8/8/QQ6/QQQQKQQQ w - - 0 1";

    /// Where even the first root move is long, the stop flag and the clock
    /// end it at their first look: the answer is that move, unfinished,
    /// with the static evaluation as its score (known issue KI-10 was that
    /// they could not end it, and a stop waited about 0.3 s here).
    #[test]
    fn a_long_first_root_move_can_be_stopped() {
        let pos = fen(NINE_QUEENS);
        let first = table_move_first(&pos, &pseudo_legal_moves(&pos), None, Killers::NONE)
            .iter()
            .copied()
            .find(|&mv| legal_moves(&pos).contains(&mv))
            .unwrap();
        let mut next = pos.clone();
        let _undo = next.make_move(first);
        let mut child = Search::new(&HandCrafted);
        child.keys.push(pos.hash());
        let _ = child.negamax(&next, 0, 1, -INFINITY, INFINITY);
        assert!(child.nodes() > 2 * FIRST_DEPTH_CHECK_INTERVAL);

        let flag = AtomicBool::new(true);
        let mut by_flag = Search::new(&HandCrafted).with_stop_flag(&flag);
        let late = Limits::until(Instant::now());
        let mut by_clock = Search::new(&HandCrafted).with_limits(late);
        for searcher in [&mut by_flag, &mut by_clock] {
            let mut count = 0;
            let outcome = searcher.iterate(&pos, &mut |_| count += 1);
            assert!(searcher.was_stopped());
            assert_eq!(count, 0, "an interrupted iteration is not reported");
            assert_eq!(searcher.nodes(), FIRST_DEPTH_CHECK_INTERVAL);
            let expected = Outcome {
                score: HandCrafted.evaluate(&pos),
                best_move: Some(first),
                pv: vec![first],
            };
            assert_eq!(outcome, expected);
            assert_eq!(searcher.keys, [], "the path was unwound");
        }
    }

    /// A node limit asks for a reproducible search: it does not end the
    /// first iteration even where that is long.
    #[test]
    fn a_node_limit_never_ends_the_first_iteration() {
        let mut direct = Search::new(&HandCrafted);
        let whole = direct.fixed_depth(&fen(MANY_QUEENS), 1);
        assert!(direct.nodes() > 2 * FIRST_DEPTH_CHECK_INTERVAL);
        let (outcome, reports, stopped) = iterate(MANY_QUEENS, Limits::nodes(1));
        assert_eq!((reports.len(), outcome), (1, whole));
        assert!(!stopped);
    }

    /// A `Search` is not used up by a search that was cut short: the next
    /// call starts afresh, and its first iteration completes as promised.
    #[test]
    fn a_stopped_search_can_be_used_again() {
        let pos = fen(ROOK_ENDGAME);
        let mut searcher = Search::new(&HandCrafted).with_limits(Limits::nodes(500));
        let first = searcher.iterate(&pos, &mut |_| {});
        assert!(searcher.was_stopped());
        let first_nodes = searcher.nodes();

        let second = searcher.iterate(&pos, &mut |_| {});
        assert_eq!(second, first, "the same search gives the same answer");
        assert_eq!(searcher.nodes(), first_nodes, "the count starts afresh");

        // The same for fixed-depth searches: a stopped one, then a full one.
        let mut searcher = Search::new(&HandCrafted).with_limits(Limits::nodes(500));
        searcher.fixed_depth(&pos, 6);
        assert!(searcher.was_stopped());
        searcher.limits = Limits::NONE;
        assert_eq!(searcher.fixed_depth(&pos, 2), search(ROOK_ENDGAME, 2));
        assert!(!searcher.was_stopped());
    }

    #[test]
    fn a_depth_limit_of_zero_still_searches_one_ply() {
        let (outcome, reports, _) = iterate(KIWIPETE, Limits::depth(0));
        assert_eq!(reports.len(), 1);
        assert_eq!(outcome, search(KIWIPETE, 1));
    }

    #[test]
    fn a_quiet_position_is_worth_its_static_evaluation() {
        for text in [
            crate::board::START_FEN,
            "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1",
            "r4rk1/ppp2ppp/8/8/8/8/PPP2PPP/R4RK1 w - - 0 1",
        ] {
            let pos = fen(text);
            assert_eq!(quiet_value(&pos, 0), HandCrafted.evaluate(&pos), "{text}");
        }
        // Valued on its own (ply 0), a dead position is not called a draw,
        // just as the root of a search is not; inside a line it is.
        let dead = fen("4k3/8/8/8/8/8/8/3NK3 w - - 0 1");
        assert_ne!(HandCrafted.evaluate(&dead), DRAW);
        assert_eq!(quiet_value(&dead, 0), HandCrafted.evaluate(&dead));
        assert_eq!(quiet_value(&dead, 1), DRAW);
    }

    #[test]
    fn quiescence_plays_out_a_winning_capture() {
        // White is a queen for a rook down on the board, but takes the queen.
        let pos = fen("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1");
        assert!(HandCrafted.evaluate(&pos) < -300);
        assert!(quiet_value(&pos, 0) > 300);
    }

    /// The horizon effect: at depth 1 a search that evaluated straight away
    /// would take the pawn with the queen, not seeing the recapture.
    #[test]
    fn does_not_grab_a_defended_pawn_with_the_queen() {
        let text = "4k3/8/3p4/4p3/8/8/4Q3/4K3 w - - 0 1";
        // The capture really is available and really loses the queen.
        let mut pos = fen(text);
        let grab = pos.parse_move("e2e5").unwrap();
        assert!(legal_moves(&pos).contains(&grab));
        let _undo = pos.make_move(grab);
        // After dxe5 White has a bare king against a pawn.
        assert!(-quiet_value(&pos, 1) < 0, "the queen is lost after dxe5");

        for depth in 1..=3 {
            assert_ne!(best(text, depth), "e2e5", "depth {depth}");
            assert!(search(text, depth).score > 500, "depth {depth}");
        }
    }

    /// Out of check, a capture that loses material is not tried: the rook
    /// could take a pawn that a pawn defends, and the position is simply
    /// judged as it stands, in one node. In check it is tried like every
    /// other move: here rook takes knight is the only way out, and leaving
    /// it out would call the position mate.
    #[test]
    fn quiescence_leaves_out_captures_that_lose_material() {
        let pos = fen("4k3/8/4p3/3p4/8/8/8/3RK3 w - - 0 1");
        let mut searcher = Search::new(&HandCrafted);
        let value = searcher.quiesce(&pos, 0, -INFINITY, INFINITY);
        assert_eq!(value, HandCrafted.evaluate(&pos));
        assert_eq!(searcher.nodes(), 1);
        // The same pawn without its defender is taken.
        let free = fen("4k3/8/8/3p4/8/8/8/3RK3 w - - 0 1");
        let mut searcher = Search::new(&HandCrafted);
        let value = searcher.quiesce(&free, 0, -INFINITY, INFINITY);
        assert!(value > HandCrafted.evaluate(&free));
        assert!(searcher.nodes() > 1);
        let checked = fen("k4r2/8/8/8/8/8/5nPP/5RNK w - - 0 1");
        assert!(checked.in_check());
        assert_eq!(crate::movegen::legal_moves(&checked).len(), 1);
        let mut searcher = Search::new(&HandCrafted);
        let value = searcher.quiesce(&checked, 0, -INFINITY, INFINITY);
        assert!(!crate::search::is_mate_score(value), "{value}");
        assert!(searcher.nodes() > 1);
    }

    /// An evaluation near the top of what a network may give, under a
    /// window of mate scores: the capture left out by delta pruning would
    /// be worth 30,950 by the sum, which reads as a mate nobody saw. The
    /// figure reported stops just below the mate scores.
    #[test]
    fn delta_pruning_never_reports_a_mate_score() {
        struct Winning;
        impl Evaluator for Winning {
            fn evaluate(&self, _pos: &Position) -> Score {
                29_750
            }

            fn name(&self) -> &'static str {
                "winning"
            }
        }
        let pos = fen("4k3/8/8/3q4/4P3/8/8/4K3 w - - 0 1");
        let alpha = mate_in(11);
        const { assert!(29_750 + 1_000 + DELTA_MARGIN >= MATE_BOUND) };
        assert!(29_750 + 1_000 + DELTA_MARGIN <= alpha);
        let mut searcher = Search::new(&Winning);
        let value = searcher.quiesce(&pos, 1, alpha, alpha + 5);
        assert_eq!(searcher.nodes(), 1, "the capture is not tried");
        assert_eq!(value, MATE_BOUND - 1);
        assert!(!super::super::is_mate_score(value));
    }

    /// Delta pruning: a capture is not tried when even winning what it
    /// takes for nothing, and the margin more, would leave the score at or
    /// below alpha. The rook can take a free pawn; whether it is tried
    /// depends on how much the window asks for.
    #[test]
    fn quiescence_leaves_out_captures_that_cannot_reach_alpha() {
        let pos = fen("4k3/8/8/3p4/8/8/8/3RK3 w - - 0 1");
        let stands = HandCrafted.evaluate(&pos);
        let hopeful = stands + 100 + DELTA_MARGIN;
        // Alpha is just within reach: the capture is tried.
        let mut searcher = Search::new(&HandCrafted);
        searcher.quiesce(&pos, 1, hopeful - 1, hopeful + 100);
        assert!(searcher.nodes() > 1);
        // Alpha is exactly what the capture could hope for, or more: it is
        // not tried, and the position is reported as worth no more than
        // that, which is more than standing pat gives.
        for alpha in [hopeful, hopeful + 500] {
            let mut searcher = Search::new(&HandCrafted);
            let value = searcher.quiesce(&pos, 1, alpha, alpha + 100);
            assert_eq!(searcher.nodes(), 1, "alpha {alpha}");
            assert_eq!(value, hopeful, "alpha {alpha}");
        }
        // A promotion counts for what the new queen is worth more than the
        // pawn, so it is still tried where a pawn's worth would not be (the
        // black king stands where the new queen does not check it).
        let promotes = fen("8/3P4/8/8/8/7k/8/4K3 w - - 0 1");
        let stands = HandCrafted.evaluate(&promotes);
        let mut searcher = Search::new(&HandCrafted);
        searcher.quiesce(&promotes, 1, stands + 800, stands + 900);
        assert!(searcher.nodes() > 1);
        let hopeful = stands + 900 + DELTA_MARGIN;
        let mut searcher = Search::new(&HandCrafted);
        let value = searcher.quiesce(&promotes, 1, hopeful, hopeful + 100);
        assert_eq!(searcher.nodes(), 1);
        assert_eq!(value, hopeful);
    }

    /// Delta pruning stops where a check is involved. A capture that gives
    /// check is tried however little it takes: the same rook and pawn as
    /// above, with the black king on the rook's file. And in check there
    /// is no standing-pat score to prune by, so the only way out is tried
    /// and the position is not called mate.
    #[test]
    fn delta_pruning_leaves_checks_alone() {
        let pos = fen("3k4/8/8/3p4/8/8/8/3RK3 w - - 0 1");
        let stands = HandCrafted.evaluate(&pos);
        let alpha = stands + 100 + DELTA_MARGIN + 500;
        let mut searcher = Search::new(&HandCrafted);
        let value = searcher.quiesce(&pos, 1, alpha, alpha + 100);
        assert!(searcher.nodes() > 1);
        assert!(value <= alpha);

        let checked = fen("k4r2/8/8/8/8/8/5nPP/5RNK w - - 0 1");
        assert!(checked.in_check());
        let mut searcher = Search::new(&HandCrafted);
        let value = searcher.quiesce(&checked, 1, 5_000, 5_100);
        assert!(searcher.nodes() > 1);
        assert!(!crate::search::is_mate_score(value), "{value}");
    }

    #[test]
    fn quiescence_does_not_stand_pat_in_check() {
        // Checkmated: no standing pat, no moves.
        let mated = fen("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1");
        assert_eq!(quiet_value(&mated, 0), mated_in(0));
        assert_eq!(quiet_value(&mated, 5), mated_in(5));
        // In check with two ways out, taking the queen or stepping aside:
        // the value is what the best of them leads to, not the static
        // evaluation of the checked position.
        let checked = fen("4k3/8/8/8/8/8/3q4/4K3 w - - 0 1");
        assert_eq!(legal_moves(&checked).len(), 2);
        // King takes queen: bare kings, which is level.
        assert_eq!(quiet_value(&checked, 0), 0);
        assert!(HandCrafted.evaluate(&checked) < -800);
        // A skewer: White is a queen for a rook up, but the king is in
        // check, must step aside, and the queen behind it falls. Standing
        // pat here would claim the material; the truth is a draw at best
        // (the king retakes the rook).
        let skewered = fen("4r2k/8/8/8/8/8/4K3/4Q3 w - - 0 1");
        assert!(skewered.in_check());
        assert!(HandCrafted.evaluate(&skewered) > 300);
        assert_eq!(quiet_value(&skewered, 0), DRAW);
    }

    #[test]
    fn quiescence_considers_queen_promotions() {
        let pos = fen("8/4P1k1/8/8/8/8/8/4K3 w - - 0 1");
        let before = HandCrafted.evaluate(&pos);
        assert!(quiet_value(&pos, 0) > before + 500);
    }

    #[test]
    fn quiescence_terminates_on_a_position_full_of_captures() {
        let mut searcher = Search::new(&HandCrafted);
        let pos = fen(KIWIPETE);
        let value = searcher.quiesce(&pos, 0, -INFINITY, INFINITY);
        assert!(value.abs() < 2_000, "{value}");
        assert!(searcher.nodes() < 1_000_000, "{}", searcher.nodes());
    }

    /// The shortcut in `has_legal_move` must agree with real legality on
    /// every position of a tree that is not in check, pins, en passant and
    /// stalemates included.
    #[test]
    fn has_legal_move_agrees_with_move_generation() {
        fn walk(pos: &mut Position, depth: u32, seen: &mut u64, free: &mut u64) {
            let legal = legal_moves(pos);
            if !pos.in_check() {
                *seen += 1;
                let fast = has_legal_move(pos, &pseudo_legal_moves(pos));
                assert_eq!(fast, !legal.is_empty(), "{}", pos.to_fen());
                // The glance at pawns and knights may only say "yes" when
                // there really is a legal move.
                if has_free_piece(pos) {
                    *free += 1;
                    assert!(!legal.is_empty(), "{}", pos.to_fen());
                }
            }
            if depth == 0 {
                return;
            }
            for &mv in &legal {
                let undo = pos.make_move(mv);
                walk(pos, depth - 1, seen, free);
                pos.unmake_move(mv, undo);
            }
        }
        let (mut seen, mut free) = (0, 0);
        for (text, depth) in [
            (KIWIPETE, 2),
            (ROOK_ENDGAME, 3),
            // En passant that would expose the king along the rank.
            ("8/8/8/KPp4r/8/8/8/7k w - c6 0 2", 2),
            // Queen and king against king, close to stalemate.
            ("7k/8/4QK2/8/8/8/8/8 w - - 0 1", 3),
            ("8/8/8/8/8/8/5Q2/K2k4 w - - 0 1", 3),
        ] {
            walk(&mut fen(text), depth, &mut seen, &mut free);
        }
        assert!(seen > 5_000, "{seen}");
        // The glance settles many positions, but not all of them.
        assert!(free > seen / 4 && free < seen, "{free} of {seen}");

        // The rook is pinned by the bishop on c3 and the king's two squares
        // are covered by the other bishop and the knight: stalemate,
        // although there are pseudo-legal moves.
        let pinned = fen("k7/8/4b3/8/8/2b5/1R1n4/K7 w - - 0 1");
        assert!(!pseudo_legal_moves(&pinned).is_empty());
        assert!(is_stalemate(&pinned));
        assert!(!has_legal_move(&pinned, &pseudo_legal_moves(&pinned)));
        assert!(!has_free_piece(&pinned));
        // A pinned pawn and a pinned knight are not counted as free; ones
        // off the king's lines are.
        assert!(!has_free_piece(&fen("4k3/4r3/8/8/8/8/4P3/4K3 w - - 0 1")));
        assert!(!has_free_piece(&fen("4k3/4r3/8/8/8/8/4N3/4K3 w - - 0 1")));
        assert!(has_free_piece(&fen("4k3/4r3/8/8/8/8/1P6/4K3 w - - 0 1")));
        assert!(has_free_piece(&fen("4k3/4r3/8/8/8/1N6/8/4K3 w - - 0 1")));
        // A blocked pawn is not free, for either colour.
        assert!(!has_free_piece(&fen("4k3/8/8/8/1p6/1P6/8/4K3 w - - 0 1")));
        assert!(!has_free_piece(&fen("4k3/8/8/8/1p6/1P6/8/4K3 b - - 0 1")));
        assert!(has_free_piece(&fen("4k3/8/8/8/1p6/8/1P6/4K3 b - - 0 1")));
        assert_eq!(quiet_value(&pinned, 1), DRAW);
    }

    #[test]
    fn squares_on_a_line() {
        use crate::board::Square;
        assert!(on_a_line(Square::A1, Square::A8));
        assert!(on_a_line(Square::A1, Square::H1));
        assert!(on_a_line(Square::A1, Square::H8));
        assert!(on_a_line(Square::H1, Square::A8));
        assert!(on_a_line(Square::E4, Square::E4));
        assert!(!on_a_line(Square::A1, Square::B3));
        assert!(!on_a_line(Square::E4, Square::F6));
        assert!(!on_a_line(Square::A1, Square::H7));
    }

    #[test]
    fn tactical_moves() {
        use crate::board::MoveKind;
        let mv = |kind| Move::new(Square::E7, Square::E8, kind);
        assert!(is_tactical(mv(MoveKind::Capture)));
        assert!(is_tactical(mv(MoveKind::EnPassant)));
        assert!(is_tactical(mv(MoveKind::Promotion(PieceKind::Queen))));
        assert!(is_tactical(mv(MoveKind::PromotionCapture(
            PieceKind::Knight
        ))));
        assert!(!is_tactical(mv(MoveKind::Promotion(PieceKind::Rook))));
        assert!(!is_tactical(mv(MoveKind::Quiet)));
        assert!(!is_tactical(mv(MoveKind::DoublePush)));
        assert!(!is_tactical(mv(MoveKind::KingCastle)));
    }

    /// What is stored for a score: the window's bound, unless the score is
    /// no more than what the tablebases said.
    #[test]
    fn a_tablebase_bound_is_stored_as_that_bound() {
        let none = (-INFINITY, INFINITY);
        let of = |best, (floor, ceiling)| bound_of(best, -50, 50, floor, ceiling);
        assert_eq!(of(60, none), Bound::Lower);
        assert_eq!(of(50, none), Bound::Lower);
        assert_eq!(of(10, none), Bound::Exact);
        assert_eq!(of(-50, none), Bound::Upper);
        let win = tablebase_win_in(3);
        let of = |best, floor, ceiling| bound_of(best, -INFINITY, INFINITY, floor, ceiling);
        assert_eq!(of(win, win, INFINITY), Bound::Lower);
        assert_eq!(of(mate_in(5), win, INFINITY), Bound::Exact);
        assert_eq!(of(-win, -INFINITY, -win), Bound::Upper);
        assert_eq!(of(mated_in(4), -INFINITY, -win), Bound::Exact);
    }

    /// The two prunings of one position share its static evaluation: the
    /// first that needs it works it out, the second reads it, and either
    /// returns what it would have returned evaluating for itself.
    #[test]
    fn the_prunings_share_one_static_evaluation() {
        let ahead = fen("r3k3/8/8/8/8/8/8/R2QK3 w - - 0 1");
        let searcher = Search::new(&HandCrafted);
        let stands = HandCrafted.evaluate(&ahead);
        let mut cache = None;
        // With beta at the evaluation itself the margin keeps reverse
        // futility pruning from cutting off, but the evaluation is known.
        assert_eq!(
            searcher.reverse_futility_cutoff(&ahead, 1, 1, stands, &mut cache),
            None
        );
        assert_eq!(cache, Some(stands));
        // The null move reads it: a cache holding another value is
        // believed, which shows it is read rather than worked out again.
        assert!(searcher.null_move_applies(&ahead, 3, 1, stands, &mut cache));
        let mut wrong = Some(stands - 1);
        assert!(!searcher.null_move_applies(&ahead, 3, 1, stands, &mut wrong));
        // A pruning that stops before asking leaves the cache empty.
        let mut untouched = None;
        assert!(!searcher.null_move_applies(&ahead, 2, 1, stands, &mut untouched));
        assert_eq!(untouched, None);
    }

    #[test]
    fn counts_nodes() {
        let mut searcher = Search::new(&HandCrafted);
        assert_eq!(searcher.nodes(), 0);
        searcher.fixed_depth(&Position::startpos(), 1);
        // The root plus its 20 children.
        assert_eq!(searcher.nodes(), 21);
    }

    /// The selective depth is the deepest ply visited. In a quiet position
    /// every line ends at the horizon, so it equals the depth; captures
    /// played out in quiescence take it further.
    #[test]
    fn the_selective_depth_is_the_deepest_ply_visited() {
        // Every move is searched, so the captures meant below are among them.
        let mut searcher = Search::new(&HandCrafted).searching_every_move();
        assert_eq!(searcher.seldepth(), 0);
        // After one move from the start position nothing can be captured.
        searcher.fixed_depth(&Position::startpos(), 1);
        assert_eq!(searcher.seldepth(), 1);
        // After two there can be (1. e4 d5, and the pawns trade): the
        // quiescence search goes below the depth asked for.
        searcher.fixed_depth(&Position::startpos(), 2);
        assert!(searcher.seldepth() > 2);
        // Queen takes queen, king takes queen: two plies below a depth of
        // one, both in quiescence.
        let exchange = fen("3qk3/8/8/8/8/8/8/3QK3 w - - 0 1");
        searcher.fixed_depth(&exchange, 1);
        assert_eq!(searcher.seldepth(), 3);
        // Each search from the root starts again from nothing.
        searcher.fixed_depth(&Position::startpos(), 1);
        assert_eq!(searcher.seldepth(), 1);
        // No legal move: nothing below the root was visited.
        searcher.fixed_depth(&fen("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1"), 3);
        assert_eq!(searcher.seldepth(), 0);
    }

    /// The selective depth covers the whole iteration: a root search made
    /// again in the same iteration, as when an aspiration window misses,
    /// keeps the deepest ply of the ones before, and the next iteration
    /// starts from nothing.
    #[test]
    fn the_selective_depth_covers_every_root_search_of_an_iteration() {
        let pos = Position::startpos();
        let mut searcher = Search::new(&HandCrafted);
        searcher.begin();
        searcher.search_root(&pos, 4, -INFINITY, INFINITY);
        let deep = searcher.seldepth();
        assert!(deep > 4, "{deep}");
        // A second root search that alone reaches only ply 1.
        searcher.search_root(&pos, 1, -INFINITY, INFINITY);
        assert_eq!(searcher.seldepth(), deep);
        // Under iterate each iteration starts again: depth 1 from the start
        // position reaches ply 1 only, whatever the searcher did before.
        let mut reports = Vec::new();
        searcher.limits = Limits::depth(2);
        searcher.iterate(&pos, &mut |report| reports.push(report.seldepth));
        assert_eq!(reports[0], 1);
        assert!(reports[1] >= 2);
    }

    /// Every report carries the selective depth of its own iteration. In
    /// this endgame it is never less than the depth; it can be where every
    /// line ends sooner in a draw by rule.
    #[test]
    fn each_report_has_the_selective_depth_of_its_iteration() {
        let (_, reports, _) = iterate(ROOK_ENDGAME, Limits::depth(4));
        assert_eq!(reports.len(), 4);
        for report in &reports {
            assert!(report.seldepth >= report.depth, "{report:?}");
            assert!((report.seldepth as usize) <= MAX_PLY);
        }
        let (_, mated, _) = iterate("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1", Limits::depth(3));
        assert_eq!(mated[0].seldepth, 0);
    }

    /// Killer moves are quiet moves of the plies between the root and the
    /// horizon, and they last for one search.
    #[test]
    fn killers_are_quiet_moves_kept_for_one_search() {
        let mut searcher = Search::new(&HandCrafted);
        // Without check extensions, which would carry the main search past
        // ply 4 after a check.
        searcher.check_extensions = false;
        searcher.fixed_depth(&fen(crate::board::START_FEN), 5);
        // Nothing cuts off at the root, and below ply 4 there is only
        // quiescence search, which keeps none.
        assert_eq!(searcher.killers[0], Killers::NONE);
        assert!(searcher.killers[5..].iter().all(|at| *at == Killers::NONE));
        let kept: Vec<Move> = searcher.killers[1..5]
            .iter()
            .flat_map(|at| at.moves())
            .flatten()
            .collect();
        assert!(kept.len() >= 4, "{kept:?}");
        for mv in kept {
            assert!(!mv.is_capture() && mv.promotion().is_none(), "{mv}");
        }
        // They are found again by the same search, and the next search of
        // anything starts without them.
        let first = searcher.killers.clone();
        searcher.fixed_depth(&fen(crate::board::START_FEN), 5);
        assert_eq!(searcher.killers, first);
        searcher.fixed_depth(&fen(ROOK_ENDGAME), 1);
        assert!(searcher.killers.iter().all(|at| *at == Killers::NONE));
    }

    /// The history table fills during a search, with rewards and with
    /// punishments, for both sides, and lasts for that search only.
    #[test]
    fn history_is_gathered_during_a_search_and_kept_for_one() {
        let pos = fen(crate::board::START_FEN);
        let mut searcher = Search::new(&HandCrafted);
        assert_eq!(searcher.history, History::new());
        searcher.fixed_depth(&pos, 5);
        // Every first move of either side, by what the search made of it.
        let values = |searcher: &Search, pos: &Position| -> Vec<i32> {
            legal_moves(pos)
                .iter()
                .map(|&mv| searcher.history.value(pos.side_to_move(), mv))
                .collect()
        };
        let mut black = pos.clone();
        let _undo = black.make_move(legal_moves(&pos).as_slice()[0]);
        for side in [&pos, &black] {
            let found = values(&searcher, side);
            assert!(found.iter().any(|&value| value > 0), "{found:?}");
            assert!(found.iter().any(|&value| value < 0), "{found:?}");
        }
        // The same search gathers the same history, and the next search
        // of anything starts without it.
        let first = searcher.history.clone();
        searcher.fixed_depth(&pos, 5);
        assert_eq!(searcher.history, first);
        searcher.fixed_depth(&fen("7k/8/8/8/8/8/8/K7 w - - 0 1"), 1);
        assert_eq!(searcher.history, History::new());
    }

    /// Continuation history fills during a search, for pairs of moves of
    /// the two sides, and lasts for that search only.
    #[test]
    fn continuation_history_is_gathered_during_a_search_and_kept_for_one() {
        let start = fen(crate::board::START_FEN);
        let mut searcher = Search::new(&HandCrafted);
        assert_eq!(searcher.continuation, ContinuationHistory::new());
        searcher.fixed_depth(&start, 5);
        // Every pair of a first move of White and an answer of Black.
        let mut found = Vec::new();
        for &white in &legal_moves(&start) {
            let mut after = start.clone();
            let _undo = after.make_move(white);
            let before = Continuation::of(&start, white).unwrap();
            for &black in &legal_moves(&after) {
                let now = Continuation::of(&after, black).unwrap();
                found.push(searcher.continuation.value(before, now));
            }
        }
        assert!(found.iter().any(|&value| value > 0));
        assert!(found.iter().any(|&value| value < 0));
        // The same search gathers the same, and the next search of
        // anything starts without it.
        let first = searcher.continuation.clone();
        searcher.fixed_depth(&start, 5);
        assert!(searcher.continuation == first);
        searcher.fixed_depth(&fen("7k/8/8/8/8/8/8/K7 w - - 0 1"), 1);
        assert!(searcher.continuation == ContinuationHistory::new());
    }

    /// The moves looked back to: the last one first, none before the root,
    /// none for a null move, and none if it is switched off or in weakened
    /// play, where nothing is learned either.
    #[test]
    fn continuation_history_looks_back_two_moves() {
        let start = fen(crate::board::START_FEN);
        let named = |text: &str| Continuation::of(&start, start.parse_move(text).unwrap());
        let (e4, d4) = (named("e2e4"), named("d2d4"));
        assert!(e4.is_some() && e4 != d4);
        let mut searcher = Search::new(&HandCrafted);
        (searcher.played[0], searcher.played[1]) = (e4, d4);
        assert_eq!(searcher.moves_before(0), [None, None]);
        assert_eq!(searcher.moves_before(1), [e4, None]);
        assert_eq!(searcher.moves_before(2), [d4, e4]);
        // After a null move the one before it still counts.
        searcher.played[1] = None;
        assert_eq!(searcher.moves_before(2), [None, e4]);
        searcher.continued = false;
        assert_eq!(searcher.moves_before(1), [None, None]);
        let mut weakened = Search::new(&HandCrafted).searching_every_move();
        weakened.fixed_depth(&start, 5);
        assert!(weakened.played[0].is_some());
        assert_eq!(weakened.moves_before(1), [None, None]);
        assert!(weakened.continuation == ContinuationHistory::new());
    }

    /// The null move leaves no move behind for the position after it.
    #[test]
    fn a_null_move_is_no_move_to_continue() {
        let pos = fen(KIWIPETE);
        let mut searcher = Search::new(&HandCrafted);
        searcher.played[1] = Continuation::of(&pos, legal_moves(&pos)[0]);
        assert!(searcher.played[1].is_some());
        let low = HandCrafted.evaluate(&pos) - 50;
        searcher.null_move_cutoff(&pos, 3, 1, low, &mut None);
        assert_eq!(searcher.nulls.tried, 1);
        assert_eq!(searcher.played[1], None);
    }

    /// An order of the moves changes the work, never the answer: without
    /// whatever leaves moves out or reduces them, the value and the move of
    /// the root are the same with and without continuation history.
    #[test]
    fn continuation_history_changes_the_work_and_no_answer() {
        let search = |text: &str, depth, continued| {
            let mut searcher = Search::new(&HandCrafted);
            (searcher.null_moves, searcher.futility, searcher.reductions) = (false, false, false);
            (searcher.late_pruning, searcher.move_futility) = (false, false);
            searcher.exchange_pruning = false;
            searcher.correction = false;
            searcher.continued = continued;
            let outcome = searcher.fixed_depth(&fen(text), depth);
            (outcome, searcher.nodes())
        };
        let mut changed = false;
        for (text, depth) in [
            (crate::board::START_FEN, 5),
            (KIWIPETE, 4),
            (ROOK_ENDGAME, 6),
        ] {
            let (with, nodes_with) = search(text, depth, true);
            let (without, nodes_without) = search(text, depth, false);
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
            changed |= nodes_with != nodes_without;
        }
        assert!(changed);
    }

    #[test]
    fn the_null_move_reduction_grows_with_depth() {
        assert_eq!(null_reduction(3), 2);
        assert_eq!(null_reduction(4), 3);
        assert_eq!(null_reduction(6), 3);
        assert_eq!(null_reduction(7), 4);
        assert_eq!(null_reduction(16), 6);
    }

    #[test]
    fn the_pieces_of_the_mover_are_counted_without_pawns_and_king() {
        let count = |text: &str| pieces_of_mover(&fen(text));
        assert_eq!(count(crate::board::START_FEN), 7);
        assert_eq!(count("4k3/pppp4/8/8/8/8/PPPP4/4K3 w - - 0 1"), 0);
        assert_eq!(count("4k3/pppp4/8/8/8/8/PPPP4/R3K3 w - - 0 1"), 1);
        assert_eq!(count("4k3/pppp4/8/8/8/8/PPPP4/R3K3 b - - 0 1"), 0);
        assert_eq!(count("qnb1k3/8/8/8/8/8/8/R3K3 b - - 0 1"), 3);
    }

    /// Each guard of the null move, one at a time, on a position where
    /// White is a queen up and a null move is in order.
    #[test]
    fn a_null_move_is_tried_only_where_it_is_safe() {
        let ahead = fen("r3k3/8/8/8/8/8/8/R2QK3 w - - 0 1");
        let mut searcher = Search::new(&HandCrafted);
        let stands = HandCrafted.evaluate(&ahead);
        assert!(stands > 500);
        assert!(searcher.null_move_applies(&ahead, 3, 1, 0, &mut None));
        assert!(searcher.null_move_applies(&ahead, 9, 4, stands, &mut None));
        // Too shallow; the evaluation below beta; a mate score as beta.
        assert!(!searcher.null_move_applies(&ahead, 2, 1, 0, &mut None));
        assert!(!searcher.null_move_applies(&ahead, 3, 1, stands + 1, &mut None));
        assert!(!searcher.null_move_applies(&ahead, 3, 1, -MATE_BOUND, &mut None));
        assert!(!searcher.null_move_applies(&ahead, 3, 1, -MATE, &mut None));
        // Reached by a null move, or being verified.
        searcher.no_null[1] = true;
        assert!(!searcher.null_move_applies(&ahead, 3, 1, 0, &mut None));
        assert!(searcher.null_move_applies(&ahead, 3, 2, 0, &mut None));
        searcher.no_null[1] = false;
        // In check, however far ahead.
        let checked = fen("4r1k1/8/8/8/8/8/8/R2QK3 w - - 0 1");
        assert!(checked.in_check());
        assert!(!searcher.null_move_applies(&checked, 3, 1, 0, &mut None));
        // Pawns and king alone, however far ahead.
        let pawns = fen("4k3/8/8/8/8/8/PPPPPPPP/4K3 w - - 0 1");
        assert!(HandCrafted.evaluate(&pawns) > 500);
        assert!(!searcher.null_move_applies(&pawns, 3, 1, 0, &mut None));
        // Switched off.
        searcher.null_moves = false;
        assert!(!searcher.null_move_applies(&ahead, 3, 1, 0, &mut None));
    }

    /// The verification of a null move searches the position's own moves:
    /// neither the null move nor reverse futility pruning may answer it.
    /// White has a rook and stands far above beta, so that reverse
    /// futility pruning would cut the verification off at once if it were
    /// allowed to.
    #[test]
    fn a_null_move_is_verified_by_searching_real_moves() {
        let pos = fen("8/8/8/4k3/8/8/4K3/R7 w - - 0 1");
        let (depth, ply, beta) = (6, 1, 0);
        let reduced = depth - 1 - null_reduction(depth);
        assert!((1..=RFP_MAX_DEPTH).contains(&reduced));
        let stands = HandCrafted.evaluate(&pos);
        assert!(stands - RFP_MARGIN * reduced as Score >= beta, "{stands}");
        assert_eq!(pieces_of_mover(&pos), 1);
        // What the null move's own search costs. No search here skips moves:
        // Black's king alone is so far behind that its moves would be.
        let mut alone = Search::new(&HandCrafted).searching_every_move();
        let mut passed = pos.clone();
        passed.make_null_move();
        alone.keys.push(pos.hash());
        alone.no_null[ply + 1] = true;
        let score = -alone.negamax(&passed, reduced, ply + 1, -beta, -beta + 1);
        assert!(score >= beta);
        let null_nodes = alone.nodes();

        let mut searcher = Search::new(&HandCrafted).searching_every_move();
        let cutoff = searcher.null_move_cutoff(&pos, depth, ply, beta, &mut None);
        assert!(searcher.nulls.verified >= 1);
        // The verification visited the position and at least one position
        // after each of its legal moves, unless one of them cut it off:
        // far more than the single node of an answer by evaluation.
        let verification_nodes = searcher.nodes() - null_nodes;
        assert!(verification_nodes > 3, "{verification_nodes}");
        // And it agrees with a plain search of the same thing.
        let mut plain = Search::new(&HandCrafted).searching_every_move();
        (plain.null_moves, plain.futility) = (false, false);
        let real = plain.negamax(&pos, reduced, ply, beta - 1, beta);
        assert_eq!(cutoff.is_some(), real >= beta);
        // The flags are down again afterwards.
        assert!(searcher.verifying.iter().all(|&set| !set));
        assert!(searcher.no_null.iter().all(|&set| !set));
    }

    /// A fixed-depth search with and without null-move pruning, both
    /// without late move reductions and reverse futility pruning, so that null moves are measured by
    /// themselves.
    fn with_and_without_null_moves(text: &str, depth: u32) -> [(Outcome, u64, NullCounts); 2] {
        [true, false].map(|null_moves| {
            let mut searcher = Search::new(&HandCrafted);
            (searcher.reductions, searcher.futility) = (false, false);
            (searcher.late_pruning, searcher.move_futility) = (false, false);
            searcher.exchange_pruning = false;
            searcher.null_moves = null_moves;
            let outcome = searcher.fixed_depth(&fen(text), depth);
            (outcome, searcher.nodes(), searcher.nulls)
        })
    }

    /// Null-move pruning saves a large part of the work in ordinary
    /// positions. It is not exact, so the move and score may differ from
    /// the search without it; what it costs or gains in play is for its
    /// SPRT to say.
    #[test]
    fn null_moves_save_work() {
        for (text, depth) in [
            (crate::board::START_FEN, 6),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                5,
            ),
            (
                "r1bq1rk1/pp2ppbp/2np1np1/8/3NP3/2N1BP2/PPPQ2PP/R3KB1R w KQ - 0 9",
                5,
            ),
        ] {
            let [(with, fewer, nulls), (without, nodes, none)] =
                with_and_without_null_moves(text, depth);
            assert_eq!(none, NullCounts::default(), "{text}");
            assert!(nulls.tried > 0 && nulls.cutoffs > 0, "{text}: {nulls:?}");
            assert!(nulls.cutoffs <= nulls.failed_high && nulls.failed_high <= nulls.tried);
            // With every piece on the board nothing needs verifying.
            assert_eq!(nulls.verified, 0, "{text}");
            assert!(
                fewer * 4 < nodes * 3,
                "{text}: {fewer} with, {nodes} without"
            );
            assert!(with.best_move.is_some() && without.best_move.is_some());
        }
    }

    /// With pawns and kings alone no null move is tried, so the search is
    /// the same search, node for node; with a single piece, every null
    /// move that fails high is verified.
    #[test]
    fn null_moves_keep_out_of_the_endgames_where_zugzwang_lives() {
        for text in [
            "8/8/8/3k4/8/3K4/3P4/8 w - - 0 1",
            "8/5p2/5k2/8/5K2/8/4P3/8 b - - 0 1",
            "8/pp3k2/8/8/8/8/PP3K2/8 w - - 0 1",
        ] {
            let [(with, nodes, nulls), (without, plain, _)] = with_and_without_null_moves(text, 7);
            assert_eq!(nulls, NullCounts::default(), "{text}");
            assert_eq!((with, nodes), (without, plain), "{text}");
        }
        // A rook each: the side to move has one piece wherever it is not
        // the lone king's turn.
        let [(_, _, nulls), _] = with_and_without_null_moves(ROOK_ENDGAME, 7);
        assert!(nulls.failed_high > 0, "{nulls:?}");
        assert_eq!(nulls.verified, nulls.failed_high);
        assert!(nulls.cutoffs <= nulls.verified);
    }

    /// Mates are found at the same depth and distance with null moves: a
    /// mate is never taken from behind a null move.
    #[test]
    fn null_moves_do_not_change_what_mates_are_found() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
        ] {
            let [(with, _, _), (without, _, _)] = with_and_without_null_moves(text, depth);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
        }
    }

    #[test]
    fn late_moves_are_reduced_more_the_later_and_the_deeper() {
        // The formula, at a few points worked out by hand.
        assert_eq!(late_move_reduction(3, 3), 1);
        assert_eq!(late_move_reduction(4, 10), 2);
        assert_eq!(late_move_reduction(6, 6), 2);
        assert_eq!(late_move_reduction(8, 4), 2);
        assert_eq!(late_move_reduction(10, 10), 3);
        assert_eq!(late_move_reduction(16, 40), 5);
        assert_eq!(late_move_reduction(32, 40), 6);
        // Never less the later the move or the deeper the search, always
        // something from the first late move on, and always a ply left.
        for depth in LMR_MIN_DEPTH..=MAX_PLY as u32 {
            for searched in LMR_FULL_MOVES..=250 {
                let reduction = late_move_reduction(depth, searched);
                assert!(reduction >= 1, "{depth} {searched}");
                assert!(depth - 1 - reduction >= 1, "{depth} {searched}");
                assert!(reduction >= late_move_reduction(depth, searched - 1));
                assert!(reduction >= late_move_reduction(depth - 1, searched).min(depth - 3));
            }
        }
        // Past the end of the table the last entry counts.
        assert_eq!(late_move_reduction(63, 63), late_move_reduction(200, 200));
        // Too shallow to take anything off.
        assert_eq!(late_move_reduction(2, 30), 0);
        assert_eq!(late_move_reduction(1, 30), 0);
        // The table is the logarithm it says it is.
        for (index, &entry) in LN_THOUSANDTHS.iter().enumerate() {
            let exact = (f64::from(index as u32 + 1).ln() * 1_000.0).round();
            assert!((f64::from(entry) - exact).abs() <= 1.0, "{index}");
        }
    }

    /// A fixed-depth search with and without late move reductions, both
    /// without null moves and reverse futility pruning: the outcome, the nodes, and the moves reduced
    /// and searched again.
    fn with_and_without_reductions(text: &str, depth: u32) -> [(Outcome, u64, (u64, u64)); 2] {
        [true, false].map(|reductions| {
            let mut searcher = Search::new(&HandCrafted);
            (searcher.null_moves, searcher.futility) = (false, false);
            (searcher.late_pruning, searcher.move_futility) = (false, false);
            searcher.exchange_pruning = false;
            searcher.reductions = reductions;
            let outcome = searcher.fixed_depth(&fen(text), depth);
            (outcome, searcher.nodes(), searcher.reduced)
        })
    }

    /// Late move reductions save a large part of the work, and only some
    /// of the reduced moves have to be searched again.
    #[test]
    fn late_move_reductions_save_work() {
        for (text, depth) in [
            (crate::board::START_FEN, 6),
            (KIWIPETE, 5),
            (ROOK_ENDGAME, 7),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                5,
            ),
        ] {
            let [(with, fewer, (reduced, again)), (without, nodes, none)] =
                with_and_without_reductions(text, depth);
            assert_eq!(none, (0, 0), "{text}");
            assert!(reduced > 0, "{text}");
            assert!(again * 2 < reduced, "{text}: {again} of {reduced}");
            assert!(
                fewer * 4 < nodes * 3,
                "{text}: {fewer} with, {nodes} without"
            );
            assert!(with.best_move.is_some() && without.best_move.is_some());
        }
    }

    /// Mates are found with the same score and move: the moves that give
    /// check, and the moves out of check, are never reduced.
    #[test]
    fn late_move_reductions_do_not_change_what_mates_are_found() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
        ] {
            let [(with, _, _), (without, _, _)] = with_and_without_reductions(text, depth);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
        }
    }

    /// A fixed-depth search with and without principal variation search,
    /// the rest of the search as `prunings` says (null moves, reverse
    /// futility pruning, late move reductions): the outcome, the nodes and
    /// the number of moves searched again with the whole window.
    fn with_and_without_zero_windows(
        text: &str,
        depth: u32,
        prunings: bool,
    ) -> [(Outcome, u64, u64); 2] {
        [true, false].map(|zero_window| {
            let mut searcher = Search::new(&HandCrafted);
            (searcher.null_moves, searcher.futility, searcher.reductions) =
                (prunings, prunings, prunings);
            (searcher.late_pruning, searcher.move_futility) = (prunings, prunings);
            searcher.exchange_pruning = prunings;
            searcher.zero_window = zero_window;
            let outcome = searcher.fixed_depth(&fen(text), depth);
            (outcome, searcher.nodes(), searcher.pvs_researches)
        })
    }

    /// Without the prunings that depend on the window, asking a move first
    /// whether it beats alpha changes the work but not the answer: the
    /// root's value is the same, and so is its move. Some moves do beat
    /// alpha and are searched again; without it none is.
    #[test]
    fn principal_variation_search_keeps_the_value() {
        for (text, depth) in [
            (crate::board::START_FEN, 5),
            (KIWIPETE, 4),
            (ROOK_ENDGAME, 6),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                4,
            ),
        ] {
            let [(with, _, again), (without, _, none)] =
                with_and_without_zero_windows(text, depth, false);
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
            assert!(again > 0, "{text}");
            assert_eq!(none, 0, "{text}");
        }
    }

    /// With every pruning on, mates are found with the same score and
    /// move: a move that might mate is searched again for its value.
    #[test]
    fn principal_variation_search_does_not_change_what_mates_are_found() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
        ] {
            let [(with, _, _), (without, _, _)] = with_and_without_zero_windows(text, depth, true);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
        }
    }

    /// A root search with a window that misses the value on either side
    /// says so with a bound, and one that holds it gives the value itself.
    #[test]
    fn a_root_window_that_misses_gives_a_bound() {
        for (text, depth) in [(crate::board::START_FEN, 4), (KIWIPETE, 3)] {
            let pos = fen(text);
            let mut searcher = Search::new(&HandCrafted);
            (searcher.null_moves, searcher.futility, searcher.reductions) = (false, false, false);
            (searcher.late_pruning, searcher.move_futility) = (false, false);
            searcher.exchange_pruning = false;
            searcher.correction = false;
            let value = searcher.fixed_depth(&pos, depth).score;
            let mut root = |lower: Score, upper: Score| {
                searcher.begin();
                searcher.search_root(&pos, depth, lower, upper)
            };
            let low = root(value + 50, value + 100);
            assert!(low.score <= value + 50 && low.best_move.is_some(), "{text}");
            let high = root(value - 100, value - 50);
            assert!(
                high.score >= value - 50 && high.best_move.is_some(),
                "{text}"
            );
            let held = root(value - 1, value + 1);
            assert_eq!(held.score, value, "{text}");
        }
    }

    /// Deepening with and without aspiration windows: the outcome, the
    /// nodes and how many times a window missed.
    fn with_and_without_aspiration(
        text: &str,
        depth: u32,
        prunings: bool,
    ) -> [(Outcome, u64, u64); 2] {
        [true, false].map(|aspiration| {
            let mut searcher = Search::new(&HandCrafted).with_limits(Limits::depth(depth));
            (searcher.null_moves, searcher.futility, searcher.reductions) =
                (prunings, prunings, prunings);
            (searcher.late_pruning, searcher.move_futility) = (prunings, prunings);
            searcher.exchange_pruning = prunings;
            searcher.correction = prunings;
            searcher.aspiration = aspiration;
            let outcome = searcher.iterate(&fen(text), &mut |_| {});
            (outcome, searcher.nodes(), searcher.aspiration_researches)
        })
    }

    /// Without the prunings that depend on the window and the corrections of
    /// the evaluation, which depend on what was searched before, starting an
    /// iteration with a narrow window changes the work but not the answer:
    /// the root's value and move are the same. Some windows miss and are
    /// widened; without aspiration none is.
    #[test]
    fn aspiration_windows_keep_the_value() {
        let mut missed = 0;
        for (text, depth) in [
            (crate::board::START_FEN, 6),
            (KIWIPETE, 5),
            (ROOK_ENDGAME, 8),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                5,
            ),
        ] {
            let [(with, _, again), (without, _, none)] =
                with_and_without_aspiration(text, depth, false);
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
            assert_eq!(none, 0, "{text}");
            missed += again;
        }
        assert!(missed > 0);
    }

    /// With every pruning on, mates are found with the same score and
    /// move when deepening with aspiration windows as without them.
    ///
    /// The first four are proven by depth 3, before any window is used
    /// (from depth 4, after a score that is not a mate). The last three
    /// are mates in 3 and 4 that the search sees only after depth 4, so
    /// the iteration that finds them starts with a window, which misses.
    #[test]
    fn aspiration_windows_do_not_change_what_mates_are_found() {
        let mut missed = 0;
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
            (DEEP_QUEEN_MATE, 9),
            (DEEP_QUEEN_MATE_BLACK, 9),
            (DEEP_ROOK_MATE, 10),
        ] {
            let [(with, _, again), (without, _, _)] =
                with_and_without_aspiration(text, depth, true);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
            missed += again;
        }
        assert!(missed > 0, "no aspiration window was used");
    }

    /// A queen and king against a king, mate in 3, seen only after depth 4.
    const DEEP_QUEEN_MATE: &str = "8/3k4/8/3K4/8/8/8/7Q w - - 0 1";
    /// The same with the colours reversed: Black mates.
    const DEEP_QUEEN_MATE_BLACK: &str = "7q/8/8/8/3k4/8/3K4/8 b - - 0 1";
    /// Two rooks against a king, mate in 4, seen only after depth 4.
    const DEEP_ROOK_MATE: &str = "8/4k3/8/8/8/8/R7/1R4K1 w - - 0 1";

    /// Each condition of reverse futility pruning, on a position where
    /// White is a queen up.
    #[test]
    fn reverse_futility_pruning_needs_a_margin_for_every_ply() {
        let ahead = fen("r3k3/8/8/8/8/8/8/R2QK3 w - - 0 1");
        let mut searcher = Search::new(&HandCrafted);
        let stands = HandCrafted.evaluate(&ahead);
        let cut = |searcher: &Search, depth: u32, beta: Score| {
            searcher.reverse_futility_cutoff(&ahead, depth, 1, beta, &mut None)
        };
        // Exactly the margin above beta is enough; one point less is not.
        for depth in 1..=RFP_MAX_DEPTH {
            let margin = RFP_MARGIN * depth as Score;
            assert_eq!(
                cut(&searcher, depth, stands - margin),
                Some(stands - margin)
            );
            assert_eq!(cut(&searcher, depth, stands - margin + 1), None);
            // Further above beta, the score is still the cautious one.
            assert_eq!(cut(&searcher, depth, -400), Some(stands - margin));
        }
        // Too deep, however far ahead; and no mate is claimed.
        assert_eq!(cut(&searcher, RFP_MAX_DEPTH + 1, -5_000), None);
        assert_eq!(cut(&searcher, 1, -MATE_BOUND), None);
        assert_eq!(cut(&searcher, 1, -MATE), None);
        // In check.
        let checked = fen("4r1k1/8/8/8/8/8/8/R2QK3 w - - 0 1");
        assert!(checked.in_check() && HandCrafted.evaluate(&checked) > 300);
        assert_eq!(
            searcher.reverse_futility_cutoff(&checked, 1, 1, -5_000, &mut None),
            None
        );
        // Switched off.
        searcher.futility = false;
        assert_eq!(cut(&searcher, 1, -5_000), None);
    }

    /// A fixed-depth search with and without reverse futility pruning,
    /// both without null moves and reductions: the outcome, the nodes and
    /// the positions it cut off.
    fn with_and_without_futility(text: &str, depth: u32) -> [(Outcome, u64, u64); 2] {
        [true, false].map(|futility| {
            let mut searcher = Search::new(&HandCrafted);
            (searcher.null_moves, searcher.reductions) = (false, false);
            (searcher.late_pruning, searcher.move_futility) = (false, false);
            searcher.exchange_pruning = false;
            searcher.futility = futility;
            let outcome = searcher.fixed_depth(&fen(text), depth);
            (outcome, searcher.nodes(), searcher.futile)
        })
    }

    #[test]
    fn reverse_futility_pruning_saves_work() {
        for (text, depth) in [
            (crate::board::START_FEN, 5),
            (KIWIPETE, 4),
            (ROOK_ENDGAME, 6),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                4,
            ),
        ] {
            let [(with, fewer, cut), (without, nodes, none)] =
                with_and_without_futility(text, depth);
            assert_eq!(none, 0, "{text}");
            assert!(cut > 0, "{text}");
            assert!(fewer < nodes, "{text}: {fewer} with, {nodes} without");
            assert!(with.best_move.is_some() && without.best_move.is_some());
        }
    }

    /// Mates are found with the same score and move: nothing is pruned in
    /// check or against a mate score.
    #[test]
    fn reverse_futility_pruning_does_not_change_what_mates_are_found() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
        ] {
            let [(with, _, _), (without, _, _)] = with_and_without_futility(text, depth);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
        }
    }

    #[test]
    fn more_moves_are_searched_the_deeper_before_late_ones_are_skipped() {
        let limits: Vec<u32> = (1..=LMP_MAX_DEPTH).map(late_move_limit).collect();
        assert_eq!(limits, [6, 10, 18, 28, 42, 58]);
    }

    /// Each condition of late move pruning that holds for a whole position.
    #[test]
    fn late_moves_are_skipped_only_near_the_horizon_and_out_of_check() {
        let quiet = fen(crate::board::START_FEN);
        let checked = fen("4r1k1/8/8/8/8/8/8/R2QK3 w - - 0 1");
        let mut searcher = Search::new(&HandCrafted);
        assert!(searcher.may_prune_late(&quiet, 1, 1, true));
        assert!(searcher.may_prune_late(&quiet, LMP_MAX_DEPTH, 1, true));
        assert!(!searcher.may_prune_late(&quiet, LMP_MAX_DEPTH + 1, 1, true));
        assert!(!searcher.may_prune_late(&checked, 1, 1, true));
        // The tablebases know something about the position.
        assert!(!searcher.may_prune_late(&quiet, 1, 1, false));
        // A null move is being verified, at this ply only.
        searcher.verifying[1] = true;
        assert!(!searcher.may_prune_late(&quiet, 1, 1, true));
        assert!(searcher.may_prune_late(&quiet, 1, 2, true));
        searcher.verifying[1] = false;
        // Switched off.
        searcher.late_pruning = false;
        assert!(!searcher.may_prune_late(&quiet, 1, 1, true));
    }

    /// Whether a move gives check is worked out right without making it:
    /// the same answer as making it, for every move of the positions of
    /// seeded random games, castling, captures, promotions and en passant
    /// among them.
    #[test]
    fn moves_that_give_check_are_seen_without_making_them() {
        let mut rng = crate::rng::test_stream(0x4c4d51);
        let (mut checks, mut others, mut castles) = (0, 0, 0);
        let (mut captures, mut promotions, mut en_passant) = (0, 0, 0);
        for start in [
            crate::board::START_FEN,
            KIWIPETE,
            ROOK_ENDGAME,
            // Castling gives check with the rook.
            "5k2/8/8/8/8/8/8/4K2R w K - 0 1",
            "3k4/8/8/8/8/8/8/R3K3 w Q - 0 1",
            // A knight and a pawn in front of a line to the king.
            "4k3/8/8/8/4N3/8/3P4/K3RB2 w - - 0 1",
            "k7/8/8/3P4/4Q3/8/8/7K w - - 0 1",
            // En passant opens a line for the rook, by the pawn it takes.
            "8/8/8/R2pP2k/8/8/8/4K3 w - d6 0 1",
            // Promotions, with a capture and without.
            "3r2k1/2P1P3/8/8/8/8/2p1p3/3R2K1 w - - 0 1",
        ] {
            let first = fen(start);
            for _ in 0..40 {
                let mut pos = first.clone();
                for _ in 0..60 {
                    let moves = legal_moves(&pos);
                    if moves.is_empty() {
                        break;
                    }
                    for &mv in &moves {
                        let mut next = pos.clone();
                        let _undo = next.make_move(mv);
                        let gives = next.in_check();
                        assert_eq!(gives_check(&pos, mv), gives, "{} {mv}", pos.to_fen());
                        if is_quiet(&pos, mv) {
                            *(if gives { &mut checks } else { &mut others }) += 1;
                            castles += u32::from(gives && mv.is_castle());
                        } else if gives {
                            captures += u32::from(mv.promotion().is_none());
                            promotions += u32::from(mv.promotion().is_some());
                            en_passant += u32::from(mv.kind() == MoveKind::EnPassant);
                        }
                    }
                    let index = rng.next_below(moves.len() as u64) as usize;
                    let _undo = pos.make_move(moves[index]);
                }
            }
        }
        assert!(checks > 1_000 && others > 10_000 && castles > 0);
        assert!(
            captures > 100 && promotions > 20 && en_passant > 0,
            "{captures} captures, {promotions} promotions, {en_passant} en passant"
        );
    }

    /// A fixed-depth search with and without late move pruning, the other
    /// prunings and the reductions off: the outcome, the nodes and the
    /// moves skipped.
    fn with_and_without_late_pruning(text: &str, depth: u32) -> [(Outcome, u64, u64); 2] {
        [true, false].map(|late_pruning| {
            let mut searcher = Search::new(&HandCrafted);
            (searcher.null_moves, searcher.futility, searcher.reductions) = (false, false, false);
            (searcher.move_futility, searcher.exchange_pruning) = (false, false);
            searcher.late_pruning = late_pruning;
            let outcome = searcher.fixed_depth(&fen(text), depth);
            (outcome, searcher.nodes(), searcher.late_pruned)
        })
    }

    #[test]
    fn late_move_pruning_saves_work() {
        for (text, depth) in [
            (crate::board::START_FEN, 5),
            (KIWIPETE, 4),
            (ROOK_ENDGAME, 6),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                4,
            ),
        ] {
            let [(with, fewer, skipped), (without, nodes, none)] =
                with_and_without_late_pruning(text, depth);
            assert_eq!(none, 0, "{text}");
            assert!(skipped > 0, "{text}");
            assert!(fewer < nodes, "{text}: {fewer} with, {nodes} without");
            assert!(with.best_move.is_some() && without.best_move.is_some());
        }
    }

    /// Mates are found with the same score and move: no check is skipped,
    /// and no way out of one.
    #[test]
    fn late_move_pruning_does_not_change_what_mates_are_found() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
        ] {
            let [(with, _, _), (without, _, _)] = with_and_without_late_pruning(text, depth);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
        }
    }

    /// A mate that the search reports is real, though it skips moves: as
    /// long as everything tried loses by force nothing is skipped, so the
    /// quiet move that defends is found. Checked against the search without
    /// it on positions of seeded random games with few pieces, where mates
    /// are common. (The other way round does not hold: a quiet move that
    /// mates by force can be skipped, and is found at a greater depth.)
    /// `set` switches the pruning under test on or off, with every other one
    /// off; `count` reads how many moves it skipped.
    fn assert_no_mate_is_invented(set: fn(&mut Search, bool), count: fn(&Search) -> u64) {
        let mut rng = crate::rng::test_stream(0x4c4d50);
        let (mut mates, mut skipped) = (0, 0);
        for _ in 0..30 {
            for start in [
                "3qk3/pp3ppp/8/8/8/8/PP3PPP/3QK3 w - - 0 1",
                "4k3/3r1ppp/8/8/8/8/3R1PPP/3QK2q w - - 0 1",
            ] {
                let mut pos = fen(start);
                for _ in 0..40 {
                    let moves = legal_moves(&pos);
                    if moves.is_empty() {
                        break;
                    }
                    let mut searcher = Search::new(&HandCrafted);
                    (searcher.null_moves, searcher.futility) = (false, false);
                    (searcher.reductions, searcher.late_pruning) = (false, false);
                    (searcher.move_futility, searcher.exchange_pruning) = (false, false);
                    set(&mut searcher, true);
                    let with = searcher.fixed_depth(&pos, 3).score;
                    skipped += count(&searcher);
                    if with.abs() >= DECIDED_BOUND {
                        mates += 1;
                        set(&mut searcher, false);
                        let without = searcher.fixed_depth(&pos, 3).score;
                        assert!(without.abs() >= DECIDED_BOUND, "{}", pos.to_fen());
                        assert_eq!(with > 0, without > 0, "{}", pos.to_fen());
                    }
                    let index = rng.next_below(moves.len() as u64) as usize;
                    let _undo = pos.make_move(moves[index]);
                }
            }
        }
        assert!(
            mates > 50 && skipped > 1_000,
            "{mates} mates, {skipped} skipped"
        );
    }

    #[test]
    fn late_move_pruning_never_invents_a_mate() {
        assert_no_mate_is_invented(
            |searcher, on| searcher.late_pruning = on,
            |searcher| searcher.late_pruned,
        );
    }

    #[test]
    fn futility_pruning_never_invents_a_mate() {
        assert_no_mate_is_invented(
            |searcher, on| searcher.move_futility = on,
            |searcher| searcher.futile_moves,
        );
    }

    #[test]
    fn a_quiet_move_is_hoped_to_gain_more_the_deeper_the_search() {
        let margins: Vec<Score> = (1..=FP_MAX_DEPTH).map(futility_margin).collect();
        assert_eq!(margins, [165, 232, 299, 366, 433, 500]);
    }

    /// Each condition of futility pruning that holds for a whole position.
    #[test]
    fn futile_moves_are_skipped_only_near_the_horizon_and_out_of_check() {
        let quiet = fen(crate::board::START_FEN);
        let checked = fen("4r1k1/8/8/8/8/8/8/R2QK3 w - - 0 1");
        let mut searcher = Search::new(&HandCrafted);
        assert!(searcher.may_prune_futile(&quiet, 1, 1, true));
        assert!(searcher.may_prune_futile(&quiet, FP_MAX_DEPTH, 1, true));
        assert!(!searcher.may_prune_futile(&quiet, FP_MAX_DEPTH + 1, 1, true));
        assert!(!searcher.may_prune_futile(&checked, 1, 1, true));
        assert!(!searcher.may_prune_futile(&quiet, 1, 1, false));
        searcher.verifying[1] = true;
        assert!(!searcher.may_prune_futile(&quiet, 1, 1, true));
        assert!(searcher.may_prune_futile(&quiet, 1, 2, true));
        searcher.verifying[1] = false;
        searcher.move_futility = false;
        assert!(!searcher.may_prune_futile(&quiet, 1, 1, true));
    }

    /// The margin is exact: with alpha at the evaluation and the margin
    /// every quiet move after the first is skipped, and the score is that
    /// sum; one point lower and none is.
    #[test]
    fn quiet_moves_are_skipped_from_the_margin_on() {
        let pos = fen("4k3/pppp4/8/8/8/8/PPPP4/4K3 w - - 0 1");
        let hoped = HandCrafted.evaluate(&pos) + futility_margin(1);
        let run = |alpha: Score| {
            let mut searcher = Search::new(&HandCrafted);
            (searcher.null_moves, searcher.futility) = (false, false);
            (searcher.reductions, searcher.late_pruning) = (false, false);
            searcher.exchange_pruning = false;
            let score = searcher.negamax(&pos, 1, 1, alpha, alpha + 1);
            (score, searcher.futile_moves)
        };
        let quiet = legal_moves(&pos).len() as u64;
        assert_eq!(run(hoped), (hoped, quiet - 1));
        assert_eq!(run(hoped - 1).1, 0);
    }

    /// A fixed-depth search with and without futility pruning, the other
    /// prunings and the reductions off: the outcome, the nodes and the
    /// moves skipped.
    fn with_and_without_move_futility(text: &str, depth: u32) -> [(Outcome, u64, u64); 2] {
        [true, false].map(|move_futility| {
            let mut searcher = Search::new(&HandCrafted);
            (searcher.null_moves, searcher.futility) = (false, false);
            (searcher.reductions, searcher.late_pruning) = (false, false);
            searcher.exchange_pruning = false;
            searcher.move_futility = move_futility;
            let outcome = searcher.fixed_depth(&fen(text), depth);
            (outcome, searcher.nodes(), searcher.futile_moves)
        })
    }

    #[test]
    fn futility_pruning_saves_work() {
        for (text, depth) in [
            (crate::board::START_FEN, 5),
            (KIWIPETE, 4),
            (ROOK_ENDGAME, 6),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                4,
            ),
        ] {
            let [(with, fewer, skipped), (without, nodes, none)] =
                with_and_without_move_futility(text, depth);
            assert_eq!(none, 0, "{text}");
            assert!(skipped > 0, "{text}");
            assert!(fewer < nodes, "{text}: {fewer} with, {nodes} without");
            assert!(with.best_move.is_some() && without.best_move.is_some());
        }
    }

    /// Mates are found with the same score and move: no check is skipped,
    /// and no way out of one.
    #[test]
    fn futility_pruning_does_not_change_what_mates_are_found() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
        ] {
            let [(with, _, _), (without, _, _)] = with_and_without_move_futility(text, depth);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
        }
    }

    #[test]
    fn pruning_by_exchange_never_invents_a_mate() {
        assert_no_mate_is_invented(
            |searcher, on| searcher.exchange_pruning = on,
            |searcher| searcher.exchange_pruned,
        );
    }

    #[test]
    fn a_move_may_lose_more_material_the_deeper_the_search() {
        let margins = |quiet| -> Vec<i32> {
            (1..=SEE_MAX_DEPTH)
                .map(|depth| exchange_margin(depth, quiet))
                .collect()
        };
        assert_eq!(margins(true), [40, 80, 120, 160, 200, 240]);
        assert_eq!(margins(false), [105, 210, 315, 420, 525, 630]);
    }

    /// Each condition of pruning by exchange that holds for a whole
    /// position.
    #[test]
    fn losing_moves_are_skipped_only_near_the_horizon_and_out_of_check() {
        let quiet = fen(crate::board::START_FEN);
        let checked = fen("4r1k1/8/8/8/8/8/8/R2QK3 w - - 0 1");
        let mut searcher = Search::new(&HandCrafted);
        assert!(searcher.may_prune_losing(&quiet, 1, 1, true));
        assert!(searcher.may_prune_losing(&quiet, SEE_MAX_DEPTH, 1, true));
        assert!(!searcher.may_prune_losing(&quiet, SEE_MAX_DEPTH + 1, 1, true));
        assert!(!searcher.may_prune_losing(&checked, 1, 1, true));
        assert!(!searcher.may_prune_losing(&quiet, 1, 1, false));
        searcher.verifying[1] = true;
        assert!(!searcher.may_prune_losing(&quiet, 1, 1, true));
        assert!(searcher.may_prune_losing(&quiet, 1, 2, true));
        searcher.verifying[1] = false;
        searcher.exchange_pruning = false;
        assert!(!searcher.may_prune_losing(&quiet, 1, 1, true));
    }

    /// A fixed-depth search with and without pruning by exchange, the other
    /// prunings and the reductions off: the outcome, the nodes and the
    /// moves skipped.
    fn with_and_without_exchange_pruning(text: &str, depth: u32) -> [(Outcome, u64, u64); 2] {
        [true, false].map(|exchange_pruning| {
            let mut searcher = Search::new(&HandCrafted).searching_every_move();
            (searcher.null_moves, searcher.futility) = (false, false);
            searcher.reductions = false;
            searcher.exchange_pruning = exchange_pruning;
            let outcome = searcher.fixed_depth(&fen(text), depth);
            (outcome, searcher.nodes(), searcher.exchange_pruned)
        })
    }

    #[test]
    fn pruning_by_exchange_saves_work() {
        for (text, depth) in [
            (crate::board::START_FEN, 5),
            (KIWIPETE, 4),
            (ROOK_ENDGAME, 6),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                4,
            ),
        ] {
            let [(with, fewer, skipped), (without, nodes, none)] =
                with_and_without_exchange_pruning(text, depth);
            assert_eq!(none, 0, "{text}");
            assert!(skipped > 0, "{text}");
            assert!(fewer < nodes, "{text}: {fewer} with, {nodes} without");
            assert!(with.best_move.is_some() && without.best_move.is_some());
        }
    }

    /// Mates are found with the same score and move, one of them by a
    /// sacrifice: no check is skipped, whatever it loses.
    #[test]
    fn pruning_by_exchange_does_not_change_what_mates_are_found() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
        ] {
            let [(with, _, _), (without, _, _)] = with_and_without_exchange_pruning(text, depth);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
        }
    }

    /// The flag compares with two plies before, with four if that was a
    /// check, and knows nothing where there is nothing to compare.
    #[test]
    fn improving_compares_with_the_same_sides_last_move() {
        let mut searcher = Search::new(&HandCrafted);
        searcher.evals[..6].copy_from_slice(&[
            Some(10),
            Some(-50),
            Some(11),
            None,
            Some(11),
            Some(-49),
        ]);
        // The first two plies have nothing before them.
        assert_eq!(searcher.improving(0), None);
        assert_eq!(searcher.improving(1), None);
        assert_eq!(searcher.improving(2), Some(true));
        // In check.
        assert_eq!(searcher.improving(3), None);
        // No better is not improving.
        assert_eq!(searcher.improving(4), Some(false));
        // In check two plies before: compared with four.
        assert_eq!(searcher.improving(5), Some(true));
        searcher.evals[1] = None;
        assert_eq!(searcher.improving(5), None);
    }

    /// In check there is no evaluation to compare, nor when comparing is
    /// switched off, as weakened play has it.
    #[test]
    fn evaluations_are_compared_only_out_of_check() {
        let quiet = fen(KIWIPETE);
        let checked = fen("4r1k1/8/8/8/8/8/8/R2QK3 w - - 0 1");
        let searcher = Search::new(&HandCrafted);
        let stands = HandCrafted.evaluate(&quiet);
        assert_eq!(searcher.eval_to_compare(&quiet, 1), Some(stands));
        assert_eq!(searcher.eval_to_compare(&checked, 1), None);
        let without = Search::new(&HandCrafted).searching_every_move();
        assert_eq!(without.eval_to_compare(&quiet, 1), None);
    }

    /// Reverse futility pruning asks for about half a pawn less of a side
    /// that is improving, and for the whole margin otherwise.
    #[test]
    fn an_improving_side_needs_less_of_a_margin() {
        let ahead = fen("r3k3/8/8/8/8/8/8/R2QK3 w - - 0 1");
        let stands = HandCrafted.evaluate(&ahead);
        for (before, margin) in [
            (None, 2 * RFP_MARGIN),
            (Some(stands), 2 * RFP_MARGIN),
            (Some(stands - 1), 2 * RFP_MARGIN - RFP_IMPROVING),
        ] {
            let mut searcher = Search::new(&HandCrafted);
            (searcher.evals[1], searcher.evals[3]) = (before, Some(stands));
            let cutoff = |beta| searcher.reverse_futility_cutoff(&ahead, 2, 3, beta, &mut None);
            assert_eq!(cutoff(stands - margin), Some(stands - margin));
            assert_eq!(cutoff(stands - margin + 1), None);
        }
    }

    /// The flag steers the search, and the mates it finds stay the same.
    #[test]
    fn comparing_evaluations_changes_the_work_and_not_the_mates() {
        let run = |text: &str, depth: u32, trends: bool| {
            let mut searcher = Search::new(&HandCrafted);
            searcher.trends = trends;
            let outcome = searcher.fixed_depth(&fen(text), depth);
            (outcome, searcher.nodes())
        };
        let (_, with) = run(KIWIPETE, 5, true);
        let (_, without) = run(KIWIPETE, 5, false);
        assert_ne!(with, without);
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
        ] {
            let ((with, _), (without, _)) = (run(text, depth, true), run(text, depth, false));
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
        }
    }

    /// Each condition for testing whether the table's move is singular.
    #[test]
    fn a_singular_move_is_looked_for_only_where_the_table_says_enough() {
        let pos = fen(KIWIPETE);
        let mv = legal_moves(&pos)
            .iter()
            .copied()
            .find(|&mv| !gives_check(&pos, mv))
            .unwrap();
        let depth = SINGULAR_MIN_DEPTH;
        let entry = |bound, below: u32, score, best| {
            Some(Entry {
                depth: depth - below,
                score,
                bound,
                best,
            })
        };
        let good = entry(Bound::Lower, SINGULAR_ENTRY_PLIES, 40, Some(mv));
        let mut searcher = Search::new(&HandCrafted);
        searcher.root_depth = depth;
        let asks = |searcher: &Search, pos: &Position, depth, ply, known| {
            searcher.singular_candidate(pos, depth, ply, known)
        };
        assert_eq!(asks(&searcher, &pos, depth, 1, good), Some((mv, 40)));
        let exact = entry(Bound::Exact, 0, -40, Some(mv));
        assert_eq!(asks(&searcher, &pos, depth, 1, exact), Some((mv, -40)));
        // Not near the horizon, and not without a score to compare with.
        assert_eq!(asks(&searcher, &pos, depth - 1, 1, good), None);
        for known in [
            None,
            entry(Bound::Upper, 0, 40, Some(mv)),
            entry(Bound::Lower, SINGULAR_ENTRY_PLIES + 1, 40, Some(mv)),
            entry(Bound::Lower, 0, DECIDED_BOUND, Some(mv)),
            entry(Bound::Lower, 0, -DECIDED_BOUND, Some(mv)),
            entry(Bound::Lower, 0, 40, None),
        ] {
            assert_eq!(asks(&searcher, &pos, depth, 1, known), None, "{known:?}");
        }
        // The limit along a line.
        let last = 2 * depth as usize - 1;
        assert!(asks(&searcher, &pos, depth, last, good).is_some());
        assert_eq!(asks(&searcher, &pos, depth, last + 1, good), None);
        // Not while checking a mate, nor switched off.
        searcher.checking_mate = true;
        assert_eq!(asks(&searcher, &pos, depth, 1, good), None);
        searcher.checking_mate = false;
        searcher.singular = false;
        assert_eq!(asks(&searcher, &pos, depth, 1, good), None);
        let mut weakened = Search::new(&HandCrafted).searching_every_move();
        weakened.root_depth = depth;
        assert_eq!(asks(&weakened, &pos, depth, 1, good), None);
    }

    /// Checks are left to the check extensions, on either side of the move,
    /// and a score close to the fifty-move rule is not trusted.
    #[test]
    fn a_singular_move_is_not_looked_for_around_checks_or_fifty_moves() {
        let asked = |text: &str, played: &str| {
            let pos = fen(text);
            let known = Entry {
                depth: SINGULAR_MIN_DEPTH,
                score: 0,
                bound: Bound::Exact,
                best: Some(pos.parse_move(played).unwrap()),
            };
            let mut searcher = Search::new(&HandCrafted);
            searcher.root_depth = SINGULAR_MIN_DEPTH;
            searcher
                .singular_candidate(&pos, SINGULAR_MIN_DEPTH, 1, Some(known))
                .is_some()
        };
        assert!(asked("4k3/8/8/8/8/8/8/R3K3 w - - 0 1", "a1a7"));
        // Gives check.
        assert!(!asked("4k3/8/8/8/8/8/8/R3K3 w - - 0 1", "a1a8"));
        // Is in check.
        assert!(!asked("4k3/8/8/8/8/8/4r3/R3K3 w - - 0 1", "e1e2"));
        assert!(asked("4k3/8/8/8/8/8/8/R3K3 w - - 89 80", "a1a7"));
        assert!(!asked("4k3/8/8/8/8/8/8/R3K3 w - - 90 80", "a1a7"));
    }

    /// The search without a move does not play it, and leaves what the
    /// table holds for the position as it was.
    #[test]
    fn a_search_without_a_move_does_not_write_to_the_position() {
        let pos = fen(KIWIPETE);
        let mv = search(KIWIPETE, 4).best_move.unwrap();
        let mut table = TranspositionTable::new(1).unwrap();
        table.new_search();
        table.store(pos.hash(), 1, 1, 7, Bound::Exact, Some(mv));
        let before = table.probe(pos.hash(), 1);
        let mut searcher = Search::new(&HandCrafted).with_table(&mut table);
        searcher.evals[1] = searcher.eval_to_compare(&pos, 1);
        searcher.excluded[1] = Some(mv);
        searcher.negamax(&pos, 4, 1, -INFINITY, INFINITY);
        assert_eq!(searcher.excluded[1], Some(mv));
        let line = searcher.pv[1].clone();
        assert!(!line.is_empty() && line[0] != mv, "{line:?}");
        // It was a search like any other below the position.
        assert!(searcher.nodes() > 1);
        assert_eq!(table.probe(pos.hash(), 1), before);
    }

    /// With one legal move there is nothing to compare it with: the search
    /// without it is neither mate nor stalemate, and the move is singular.
    #[test]
    fn the_only_legal_move_is_singular() {
        let pos = fen("7k/8/8/8/8/P7/5q2/7K w - - 0 1");
        let moves = legal_moves(&pos);
        assert_eq!(moves.len(), 1);
        let mv = moves[0];
        let mut searcher = Search::new(&HandCrafted);
        searcher.excluded[1] = Some(mv);
        assert_eq!(searcher.negamax(&pos, 3, 1, -701, -700), -701);
        searcher.excluded[1] = None;
        searcher.root_depth = SINGULAR_MIN_DEPTH;
        let known = Entry {
            depth: SINGULAR_MIN_DEPTH,
            score: -700,
            bound: Bound::Exact,
            best: Some(mv),
        };
        assert_eq!(
            searcher.singular_move(&pos, SINGULAR_MIN_DEPTH, 1, Some(known)),
            Some(mv)
        );
        assert_eq!(searcher.singular_tests, (1, 1));
        assert_eq!(searcher.excluded[1], None);
    }

    /// Deepening with a table, with and without singular extensions: the
    /// outcome, the nodes, and the moves tested and extended.
    fn with_and_without_singular(text: &str, depth: u32) -> [(Outcome, u64, (u64, u64)); 2] {
        [true, false].map(|singular| {
            let mut table = TranspositionTable::new(1).unwrap();
            // Far more than either needs: reached only if the lines no
            // longer end.
            let limits = Limits {
                nodes: Some(5_000_000),
                ..Limits::depth(depth)
            };
            let mut searcher = Search::new(&HandCrafted)
                .with_limits(limits)
                .with_table(&mut table);
            searcher.singular = singular;
            let outcome = searcher.iterate(&fen(text), &mut |_| {});
            assert!(!searcher.was_stopped(), "{text} at depth {depth}");
            (outcome, searcher.nodes(), searcher.singular_tests)
        })
    }

    /// Some moves tested are singular and some are not, and it changes the
    /// search.
    #[test]
    fn singular_extensions_change_the_work() {
        let [
            (with, nodes_with, (tested, extended)),
            (without, nodes_without, none),
        ] = with_and_without_singular(KIWIPETE, 11);
        assert_eq!(none, (0, 0));
        assert!(0 < extended && extended < tested, "{extended} of {tested}");
        assert_ne!(nodes_with, nodes_without);
        assert!(with.best_move.is_some() && without.best_move.is_some());
    }

    /// Positions full of forced moves, where move after move is singular:
    /// the lines end, well inside the node limit.
    #[test]
    fn singular_extensions_end_where_every_move_is_forced() {
        for (text, depth) in [
            // One legal move for White at first, and few after it.
            ("7k/8/8/8/8/P7/5q2/7K w - - 0 1", 12),
            // Locked pawns: the kings alone move.
            ("4k3/8/p1p1p1p1/P1P1P1P1/8/8/8/4K3 w - - 0 1", 14),
            // Queens and open kings, with checks and cross-checks.
            ("6k1/8/8/q7/8/8/1Q6/K7 w - - 0 1", 10),
            (ROOK_ENDGAME, 14),
        ] {
            let [(_, _, (tested, _)), _] = with_and_without_singular(text, depth);
            assert!(tested > 0, "{text}");
        }
    }

    /// The mates found stay the same: the check of a mate extends nothing.
    #[test]
    fn singular_extensions_do_not_change_what_mates_are_found() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
            (HIDDEN_QUEEN_MATE, 9),
        ] {
            let [(with, _, _), (without, _, _)] = with_and_without_singular(text, depth);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
        }
    }

    /// Which results say that an evaluation of 50 was off.
    #[test]
    fn a_result_shows_an_error_only_if_it_contradicts_the_evaluation() {
        for (best, exact, lower, upper) in [
            (80, true, true, false),
            (50, true, false, false),
            (20, true, false, true),
        ] {
            assert_eq!(shows_error(50, best, Bound::Exact), exact, "{best}");
            assert_eq!(shows_error(50, best, Bound::Lower), lower, "{best}");
            assert_eq!(shows_error(50, best, Bound::Upper), upper, "{best}");
        }
    }

    /// Each condition for learning, and that what was learned is added
    /// wherever the search asks for an evaluation.
    #[test]
    fn a_correction_is_learned_from_quiet_undecided_results_and_used() {
        let pos = fen(KIWIPETE);
        let quiet = pos.parse_move("a1b1").unwrap();
        let capture = pos.parse_move("e2a6").unwrap();
        let eval = HandCrafted.evaluate(&pos);
        // Learned from a result 160 centipawns above the evaluation.
        let learned = |best: Score, bound, best_move| {
            let mut searcher = Search::new(&HandCrafted);
            searcher.learn_correction(&pos, 15, eval, best, bound, best_move);
            assert!(searcher.corrections_learned <= 1);
            assert_eq!(
                searcher.corrections_learned == 1,
                searcher.corrections != Corrections::new()
            );
            searcher.corrected(&pos, eval) - eval
        };
        assert_eq!(learned(eval + 160, Bound::Exact, Some(quiet)), 10);
        assert_eq!(learned(eval + 160, Bound::Lower, Some(quiet)), 10);
        assert_eq!(learned(eval - 160, Bound::Upper, None), -10);
        // A bound that agrees, a capture, a mate for either side.
        assert_eq!(learned(eval + 160, Bound::Upper, None), 0);
        assert_eq!(learned(eval + 160, Bound::Exact, Some(capture)), 0);
        assert_eq!(learned(DECIDED_BOUND, Bound::Lower, Some(quiet)), 0);
        assert_eq!(learned(-DECIDED_BOUND, Bound::Upper, None), 0);

        let mut searcher = Search::new(&HandCrafted);
        searcher.learn_correction(&pos, 15, eval, eval + 160, Bound::Exact, Some(quiet));
        assert_eq!(searcher.eval_to_compare(&pos, 1), Some(eval + 10));
        assert_eq!(searcher.uncorrected_eval(&pos, 1), Some(eval));
        assert_eq!(searcher.static_eval(&pos, 1, &mut None), eval + 10);
        // Nobody stands pat below the evaluation as corrected.
        assert_eq!(searcher.quiesce(&pos, 1, eval + 9, eval + 10), eval + 10);
        // Not for the other side to move, nor with other pawns.
        let other = fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1");
        assert_eq!(searcher.corrected(&other, 0), 0);
        assert_eq!(searcher.corrected(&Position::startpos(), 0), 0);
        // Never a decided score.
        assert_eq!(
            searcher.corrected(&pos, DECIDED_BOUND - 1),
            DECIDED_BOUND - 1
        );
        // A new search starts from nothing.
        searcher.begin();
        assert_eq!(searcher.corrected(&pos, eval), eval);
        assert_eq!(searcher.corrections_learned, 0);
    }

    /// While a mate is checked, switched off, and in weakened play the
    /// evaluation is left as it is and nothing is learned.
    #[test]
    fn nothing_is_corrected_while_checking_a_mate_or_switched_off() {
        let pos = fen(KIWIPETE);
        let mut searcher = Search::new(&HandCrafted);
        searcher.learn_correction(&pos, 15, 0, 160, Bound::Exact, None);
        assert_eq!(searcher.corrected(&pos, 0), 10);
        let unmoved = |searcher: &mut Search| {
            let before = searcher.corrections.clone();
            searcher.learn_correction(&pos, 15, 0, 160, Bound::Exact, None);
            searcher.corrections == before && searcher.corrected(&pos, 0) == 0
        };
        searcher.checking_mate = true;
        assert!(unmoved(&mut searcher));
        searcher.checking_mate = false;
        searcher.correction = false;
        assert!(unmoved(&mut searcher));
        let mut weakened = Search::new(&HandCrafted).searching_every_move();
        assert!(unmoved(&mut weakened));
    }

    /// Deepening with a table, with and without the corrections: the
    /// outcome, the nodes and the results learned from.
    fn with_and_without_correction(text: &str, depth: u32) -> [(Outcome, u64, u64); 2] {
        [true, false].map(|correction| {
            let mut table = TranspositionTable::new(1).unwrap();
            let mut searcher = Search::new(&HandCrafted)
                .with_limits(Limits::depth(depth))
                .with_table(&mut table);
            searcher.correction = correction;
            let outcome = searcher.iterate(&fen(text), &mut |_| {});
            (outcome, searcher.nodes(), searcher.corrections_learned)
        })
    }

    #[test]
    fn corrections_change_the_work() {
        let [(with, nodes_with, learned), (without, nodes_without, none)] =
            with_and_without_correction(KIWIPETE, 6);
        assert_eq!(none, 0);
        assert!(0 < learned && learned < nodes_with, "{learned}");
        assert_ne!(nodes_with, nodes_without);
        assert!(with.best_move.is_some() && without.best_move.is_some());
    }

    /// The mates found stay the same.
    #[test]
    fn corrections_do_not_change_what_mates_are_found() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
            (HIDDEN_QUEEN_MATE, 9),
        ] {
            let [(with, _, _), (without, _, _)] = with_and_without_correction(text, depth);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
        }
    }

    /// Each condition of internal iterative reduction.
    #[test]
    fn internal_iterative_reduction_needs_depth_a_table_and_no_move_from_it() {
        let known = legal_moves(&fen(crate::board::START_FEN))[0];
        // Without a table nothing is reduced, however deep.
        let mut alone = Search::new(&HandCrafted);
        assert_eq!(alone.internal_reduction(20, None), 0);
        let mut table = TranspositionTable::new(1).unwrap();
        let mut searcher = Search::new(&HandCrafted).with_table(&mut table);
        // One ply, from the least depth up.
        assert_eq!(searcher.internal_reduction(IIR_MIN_DEPTH, None), 1);
        assert_eq!(searcher.internal_reduction(20, None), 1);
        assert_eq!(searcher.internal_reduction(IIR_MIN_DEPTH - 1, None), 0);
        // Not with a move from the table.
        assert_eq!(searcher.internal_reduction(20, Some(known)), 0);
        assert_eq!(searcher.iir_reductions, 2);
        // Switched off.
        searcher.iir = false;
        assert_eq!(searcher.internal_reduction(20, None), 0);
        assert_eq!(searcher.iir_reductions, 2);
    }

    /// Deepening with a table, with and without internal iterative
    /// reduction: the outcome, the nodes and the positions it reduced.
    fn with_and_without_iir(text: &str, depth: u32) -> [(Outcome, u64, u64); 2] {
        [true, false].map(|iir| {
            let mut table = TranspositionTable::new(1).unwrap();
            let mut searcher = Search::new(&HandCrafted)
                .with_limits(Limits::depth(depth))
                .with_table(&mut table);
            searcher.iir = iir;
            let outcome = searcher.iterate(&fen(text), &mut |_| {});
            (outcome, searcher.nodes(), searcher.iir_reductions)
        })
    }

    /// Positions are reduced, and over four positions the searches with
    /// it visit fewer nodes than those without.
    #[test]
    fn internal_iterative_reduction_saves_work() {
        let (mut fewer, mut more) = (0, 0);
        for (text, depth) in [
            (crate::board::START_FEN, 7),
            (KIWIPETE, 6),
            (ROOK_ENDGAME, 9),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                6,
            ),
        ] {
            let [(with, nodes_with, reduced), (without, nodes_without, none)] =
                with_and_without_iir(text, depth);
            assert_eq!(none, 0, "{text}");
            assert!(reduced > 0, "{text}");
            assert!(with.best_move.is_some() && without.best_move.is_some());
            fewer += nodes_with;
            more += nodes_without;
        }
        assert!(fewer < more, "{fewer} with, {more} without");
    }

    /// With internal iterative reduction the search finds a mate for the
    /// same side wherever it finds one without it.
    ///
    /// The first four stop by depth 3, where nothing is deep enough to be
    /// reduced (from depth 4), so score and move are the same too. The last
    /// three are searched deeper and positions are reduced on the way; the
    /// score is still the same, because a mate is checked by a search with
    /// no reductions before deepening stops (known issue KI-16, see
    /// `HIDDEN_QUEEN_MATE`), though the move can be another mate as short.
    #[test]
    fn internal_iterative_reduction_still_finds_the_mates() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
        ] {
            let [(with, _, _), (without, _, _)] = with_and_without_iir(text, depth);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
        }
        for (text, depth) in [
            (DEEP_QUEEN_MATE, 9),
            (DEEP_QUEEN_MATE_BLACK, 9),
            (DEEP_ROOK_MATE, 10),
        ] {
            let [(with, _, reduced), (without, _, _)] = with_and_without_iir(text, depth);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert_eq!(with.score, without.score, "{text}");
            assert!(reduced > 0, "{text}: nothing was reduced");
        }
    }

    /// A mate in 3 that a reduction hides until a mate in 4 fits inside the
    /// depth, with the table as it is since milestone 11. It was found by
    /// trying about 3,500 placements of these three pieces: with buckets the
    /// search sees the mate from `DEEP_QUEEN_MATE` by itself.
    const HIDDEN_QUEEN_MATE: &str = "8/8/7Q/8/8/8/1k1K4/8 w - - 0 1";

    /// Known issue KI-16: from `HIDDEN_QUEEN_MATE`, deepening with a table
    /// and internal iterative reduction first finds a mate in 4 inside the
    /// depth, because a reduction hid the mate in 3. The check of the mate
    /// finds the mate in 3, and the search ends there.
    #[test]
    fn the_shortest_mate_is_found_though_a_reduction_hid_it() {
        let mut table = TranspositionTable::new(1).unwrap();
        let mut reports = Vec::new();
        let mut searcher = Search::new(&HandCrafted)
            .with_limits(Limits::depth(20))
            .with_table(&mut table)
            // Only the reduction is to hide the mate.
            .searching_every_move();
        let outcome = searcher.iterate(&fen(HIDDEN_QUEEN_MATE), &mut |report| {
            reports.push(report.score);
        });
        assert_eq!(outcome.score, mate_in(5), "mate in 3");
        assert!(searcher.iir_reductions > 0);
        let (checks, shorter) = searcher.mate_checks;
        assert_eq!((checks, shorter), (1, 1), "one check, and it was shorter");
        // The longer mate was reported first, then the check's.
        assert_eq!(&reports[reports.len() - 2..], &[mate_in(7), mate_in(5)]);
        assert!(!searcher.was_stopped());
    }

    /// A mate the check confirms is kept as the iteration found it, move
    /// and all, and reported once.
    #[test]
    fn a_confirmed_mate_is_kept_and_reported_once() {
        for text in [
            "7k/8/8/8/8/8/R7/1R4K1 w - - 0 1",
            "7k/1R6/8/8/8/8/R7/6K1 b - - 0 1",
            "3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1",
        ] {
            let mut reports = Vec::new();
            let mut searcher = Search::new(&HandCrafted).with_limits(Limits::depth(12));
            let outcome = searcher.iterate(&fen(text), &mut |report| reports.push(report.clone()));
            assert_eq!(
                searcher.mate_checks,
                (1, 0),
                "{text}: checked and confirmed"
            );
            let last = reports.last().unwrap();
            assert_eq!(last.score, outcome.score, "{text}");
            assert_eq!(last.pv.first(), outcome.best_move.as_ref(), "{text}");
            let depths: Vec<u32> = reports.iter().map(|report| report.depth).collect();
            let mut unique = depths.clone();
            unique.dedup();
            assert_eq!(depths, unique, "{text}: one report a depth");
        }
    }

    /// The check of a mate is cut short by a limit like any search, and
    /// the mate the iteration found stands.
    #[test]
    fn a_stopped_check_keeps_the_mate_seen() {
        let mut table = TranspositionTable::new(1).unwrap();
        let mut seen = Vec::new();
        // Run once to learn how many nodes the iterations take before the
        // check, then stop a few nodes into the check.
        let mut probe = Search::new(&HandCrafted)
            .with_limits(Limits::depth(20))
            .with_table(&mut table)
            .searching_every_move();
        let mut before_check = 0;
        probe.iterate(&fen(HIDDEN_QUEEN_MATE), &mut |report| {
            // The iteration whose mate fits inside its depth: the check
            // follows it.
            if report.score == mate_in(7) && report.depth >= 7 && before_check == 0 {
                before_check = report.nodes;
            }
        });
        assert!(before_check > 0);
        let mut table = TranspositionTable::new(1).unwrap();
        let mut searcher = Search::new(&HandCrafted)
            .with_limits(Limits::nodes(before_check + 10))
            .with_table(&mut table)
            .searching_every_move();
        let outcome = searcher.iterate(&fen(HIDDEN_QUEEN_MATE), &mut |report| {
            seen.push(report.score);
        });
        assert!(searcher.was_stopped());
        assert_eq!(searcher.mate_checks, (1, 0));
        assert_eq!(outcome.score, mate_in(7), "the mate in 4 stands");
        assert_eq!(seen.last(), Some(&mate_in(7)));
    }

    /// Each condition of the check extension.
    #[test]
    fn a_position_in_check_is_searched_a_ply_deeper() {
        let checked = fen("4r1k1/8/8/8/8/8/8/R2QK3 w - - 0 1");
        let quiet = fen(crate::board::START_FEN);
        assert!(checked.in_check() && !quiet.in_check());
        let mut searcher = Search::new(&HandCrafted);
        assert_eq!(searcher.check_extension(&checked), 1);
        assert_eq!(searcher.check_extension(&quiet), 0);
        assert_eq!(searcher.extended, 1);
        // Switched off.
        searcher.check_extensions = false;
        assert_eq!(searcher.check_extension(&checked), 0);
        assert_eq!(searcher.extended, 1);
    }

    /// A position in check at the horizon is searched by the main search,
    /// not left to the quiescence search: with the extension it is one
    /// node of the main search and every other node is the quiescence
    /// search's (none of the evasions gives check); without it every node
    /// is the quiescence search's.
    #[test]
    fn a_position_in_check_at_the_horizon_is_searched() {
        let checked = fen("4r1k1/8/8/8/8/8/8/R2QK3 w - - 0 1");
        let [with, without] = [true, false].map(|extend| {
            let mut searcher = Search::new(&HandCrafted);
            searcher.check_extensions = extend;
            let score = searcher.negamax(&checked, 0, 1, -INFINITY, INFINITY);
            let stats = searcher.stats();
            (
                score,
                searcher.nodes(),
                stats.quiescence_nodes,
                searcher.extended,
            )
        });
        assert_eq!((with.3, without.3), (1, 0));
        assert_eq!(with.1, with.2 + 1);
        assert_eq!(without.1, without.2);
        // White is a queen and a rook up whichever way: not a mate score.
        assert!(with.0 > 300 && !crate::search::is_mate_score(with.0));
    }

    /// A fixed-depth search with and without check extensions: the
    /// outcome, the nodes and the positions extended.
    fn with_and_without_extensions(text: &str, depth: u32) -> [(Outcome, u64, u64); 2] {
        [true, false].map(|extend| {
            let mut searcher = Search::new(&HandCrafted);
            searcher.check_extensions = extend;
            let outcome = searcher.fixed_depth(&fen(text), depth);
            (outcome, searcher.nodes(), searcher.extended)
        })
    }

    /// Positions in check are extended in ordinary searches, and none
    /// without the extension.
    #[test]
    fn check_extensions_extend_positions_in_check() {
        for (text, depth) in [
            (crate::board::START_FEN, 5),
            (KIWIPETE, 4),
            (ROOK_ENDGAME, 6),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                4,
            ),
        ] {
            let [(with, _, extended), (without, _, none)] =
                with_and_without_extensions(text, depth);
            assert_eq!(none, 0, "{text}");
            assert!(extended > 0, "{text}");
            assert!(with.best_move.is_some() && without.best_move.is_some());
        }
    }

    /// Every mate found without check extensions is found with them, and
    /// none longer: a line of checks is only searched deeper.
    #[test]
    fn check_extensions_lose_no_mate() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1", 5),
        ] {
            let [(with, _, _), (without, _, _)] = with_and_without_extensions(text, depth);
            assert!(crate::search::is_mate_score(without.score), "{text}");
            assert!(crate::search::is_mate_score(with.score), "{text}");
            assert!(
                with.score.signum() == without.score.signum()
                    && with.score.abs() >= without.score.abs(),
                "{text}: {} with, {} without",
                with.score,
                without.score
            );
        }
    }

    /// With root moves named, the search answers with the best of them
    /// and its value, looks at no other, and leaves the root out of the
    /// table.
    #[test]
    fn a_search_can_be_restricted_to_some_root_moves() {
        // The queen can be taken; restricted to two quiet moves, the
        // search must make do with the better of those.
        let pos = fen("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1");
        let free = search("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", 3);
        assert_eq!(free.best_move.unwrap().to_string(), "d1d5");
        let named: Vec<Move> = legal_moves(&pos)
            .iter()
            .copied()
            .filter(|mv| ["e1e2", "d1a1"].contains(&mv.to_string().as_str()))
            .collect();
        assert_eq!(named.len(), 2);
        // What each is worth by itself, with a table of its own as in the
        // search below: results the table keeps can move a score a little.
        let worth = |mv: Move| {
            let mut next = pos.clone();
            let _undo = next.make_move(mv);
            let mut table = TranspositionTable::new(1).unwrap();
            let mut child = Search::new(&HandCrafted).with_table(&mut table);
            child.keys.push(pos.hash());
            -child.negamax(&next, 2, 1, -INFINITY, INFINITY)
        };
        let best = named.iter().copied().max_by_key(|&mv| worth(mv)).unwrap();

        let mut table = TranspositionTable::new(1).unwrap();
        let mut searcher = Search::new(&HandCrafted)
            .with_root_moves(&named)
            .with_table(&mut table);
        let outcome = searcher.fixed_depth(&pos, 3);
        assert_eq!(outcome.best_move, Some(best));
        assert_eq!(outcome.score, worth(best));
        assert!(outcome.score < free.score);
        assert_eq!(outcome.pv.first(), Some(&best));
        drop(searcher);
        assert_eq!(table.probe(pos.hash(), 0), None, "the root is not recorded");
        // One move named: that move, whatever it is worth.
        let only = [named[0]];
        let mut searcher = Search::new(&HandCrafted).with_root_moves(&only);
        assert_eq!(searcher.fixed_depth(&pos, 2).best_move, Some(named[0]));
        // Iterating, every depth answers within the list.
        let mut searcher = Search::new(&HandCrafted)
            .with_root_moves(&named)
            .with_limits(Limits::depth(4));
        let mut firsts = Vec::new();
        let outcome = searcher.iterate(&pos, &mut |report| firsts.push(report.pv[0]));
        assert_eq!(firsts.len(), 4);
        assert!(firsts.iter().all(|mv| named.contains(mv)));
        assert!(named.contains(&outcome.best_move.unwrap()));
        // No list is no restriction.
        let mut searcher = Search::new(&HandCrafted).with_root_moves(&[]);
        assert_eq!(searcher.fixed_depth(&pos, 3), free);
    }

    /// A mate limit ends the iteration as soon as a mate that short is
    /// seen, and only then.
    #[test]
    fn a_mate_limit_ends_the_search_when_the_mate_is_found() {
        // Depth 1 already sees a mate in two here, through quiescence
        // search; unlimited, the search goes on to depth 3 to prove it.
        let seen_early = "3q2k1/5ppp/8/8/Q7/8/6K1/4R3 w - - 0 1";
        let mate = |within| Limits {
            depth: Some(12),
            ..Limits::mate(within)
        };
        let (outcome, reports, stopped) = iterate(seen_early, mate(2));
        assert_eq!((reports.len(), outcome.score), (1, mate_in(3)));
        assert!(!stopped);
        // More moves allowed: the same.
        assert_eq!(iterate(seen_early, mate(5)).1.len(), 1);
        // A mate in one was asked for and there is none: the search goes
        // on as it would have, to where the mate in two is proved.
        let (outcome, reports, _) = iterate(seen_early, mate(1));
        assert_eq!((reports.len(), outcome.score), (3, mate_in(3)));
        // Being mated is not the mate that was asked for.
        let lost = "7k/1R6/8/8/8/8/R7/6K1 b - - 0 1";
        let (outcome, reports, _) = iterate(lost, mate(1));
        assert_eq!(outcome.score, mated_in(2));
        assert_eq!(
            reports.last().unwrap().depth,
            2,
            "ended as without the limit"
        );
        // No mate anywhere: the other limits end the search.
        let (outcome, reports, _) = iterate(
            ROOK_ENDGAME,
            Limits {
                depth: Some(3),
                ..Limits::mate(4)
            },
        );
        assert_eq!(reports.len(), 3);
        assert!(!crate::search::is_mate_score(outcome.score));
    }

    /// The statistics in cases small enough to check by hand.
    #[test]
    fn the_statistics_count_cutoffs_and_quiescence_nodes() {
        let mut searcher = Search::new(&HandCrafted);
        assert_eq!(searcher.stats(), SearchStats::ZERO);
        // Depth 1 from the start: the root, then one quiescence position
        // for each of the 20 moves. The root's window is open, so the main
        // search has no cutoff; no capture is possible, so quiescence has
        // none by a move.
        searcher.fixed_depth(&Position::startpos(), 1);
        let stats = searcher.stats();
        assert_eq!(searcher.nodes(), 21);
        assert_eq!(stats.quiescence_nodes, 20);
        assert_eq!((stats.cutoffs, stats.first_move_cutoffs), (0, 0));
        assert_eq!(stats.quiescence_cutoffs, 0);
        // A reply that is no better for White than the best so far is cut
        // off as it stands: all 19 others at most.
        assert!((1..=19).contains(&stats.stand_pat_cutoffs), "{stats:?}");
        // One quiescence position that is good enough as it stands.
        let mut alone = Search::new(&HandCrafted);
        alone.quiesce(&Position::startpos(), 0, -1_000, -500);
        let expected = SearchStats {
            quiescence_nodes: 1,
            stand_pat_cutoffs: 1,
            ..SearchStats::ZERO
        };
        assert_eq!(alone.stats(), expected);
        // Queen takes queen refutes at once: a cutoff by the first move
        // tried, since captures are tried most valuable victim first.
        let mut capture = Search::new(&HandCrafted);
        capture.quiesce(&fen("3qk3/8/8/8/8/8/8/3QK3 w - - 0 1"), 0, -100, 100);
        let stats = capture.stats();
        assert_eq!(
            (
                stats.quiescence_cutoffs,
                stats.quiescence_first_move_cutoffs
            ),
            (1, 1)
        );
        assert_eq!(stats.quiescence_first_move_rate(), Some(1000));
    }

    /// The table's counts: none without a table; with one, a probe for
    /// every position of the main search below the root, the hits among
    /// the probes and the cutoffs among the hits; and a table that already
    /// holds the search's work knows more of what it is asked.
    #[test]
    fn the_table_is_counted() {
        let pos = fen(KIWIPETE);
        let mut plain = Search::new(&HandCrafted);
        plain.fixed_depth(&pos, 3);
        let none = plain.stats();
        assert_eq!(
            (none.table_probes, none.table_hits, none.table_cutoffs),
            (0, 0, 0)
        );
        let mut table = TranspositionTable::new(1).unwrap();
        let mut searcher = Search::new(&HandCrafted).with_table(&mut table);
        searcher.fixed_depth(&pos, 3);
        let (first, nodes) = (searcher.stats(), searcher.nodes());
        // Every node is the root, a quiescence position or a probe.
        assert_eq!(first.table_probes, nodes - 1 - first.quiescence_nodes);
        assert!(first.table_probes > 0);
        assert!(first.table_cutoffs <= first.table_hits);
        assert!(first.table_hits <= first.table_probes);
        searcher.fixed_depth(&pos, 3);
        let again = searcher.stats();
        assert!(
            again.table_hits * first.table_probes > first.table_hits * again.table_probes,
            "{first:?} {again:?}"
        );
        assert!(again.table_cutoffs > 0);
    }

    /// What holds whatever the position: the first-move cutoffs are among
    /// the cutoffs, the quiescence nodes among the nodes, and each search
    /// starts counting from nothing.
    #[test]
    fn the_statistics_are_consistent_and_start_afresh() {
        let mut searcher = Search::new(&HandCrafted);
        for position in [KIWIPETE, ROOK_ENDGAME, crate::board::START_FEN] {
            let pos = fen(position);
            searcher.fixed_depth(&pos, 2);
            let (stats, nodes) = (searcher.stats(), searcher.nodes());
            assert!(stats.cutoffs > 0, "{position}");
            assert!(stats.first_move_cutoffs <= stats.cutoffs);
            assert!(stats.quiescence_first_move_cutoffs <= stats.quiescence_cutoffs);
            assert!(stats.quiescence_nodes < nodes);
            assert!(stats.stand_pat_cutoffs + stats.quiescence_cutoffs <= stats.quiescence_nodes);
            // The same search again counts the same again, not twice as much.
            searcher.fixed_depth(&pos, 2);
            assert_eq!((searcher.stats(), searcher.nodes()), (stats, nodes));
        }
    }

    /// A search with a table and one without, each iterating to `depth`.
    /// Both are exact searches, without null moves, reductions, reverse
    /// futility pruning, corrections of the evaluation (which depend on what
    /// was searched before) and internal iterative reduction (which reduces
    /// only with a table, so the two would not search alike): only of an
    /// exact search can it be asked that a table changes no answer.
    fn with_and_without_a_table(text: &str, depth: u32) -> ((Outcome, u64), (Outcome, u64)) {
        let pos = fen(text);
        let mut table = TranspositionTable::new(1).unwrap();
        let mut helped = Search::new(&HandCrafted)
            .with_limits(Limits::depth(depth))
            .with_table(&mut table);
        (
            helped.null_moves,
            helped.reductions,
            helped.futility,
            helped.iir,
        ) = (false, false, false, false);
        (helped.late_pruning, helped.move_futility) = (false, false);
        helped.exchange_pruning = false;
        helped.correction = false;
        let with = (helped.iterate(&pos, &mut |_| {}), helped.nodes());
        let mut plain = Search::new(&HandCrafted).with_limits(Limits::depth(depth));
        (plain.null_moves, plain.reductions, plain.futility) = (false, false, false);
        (plain.late_pruning, plain.move_futility) = (false, false);
        plain.exchange_pruning = false;
        plain.correction = false;
        let without = (plain.iterate(&pos, &mut |_| {}), plain.nodes());
        (with, without)
    }

    /// The table saves work and changes no answer: the same score as the
    /// search without it, in fewer positions, and a move worth that score.
    /// Not always the same move: where several are equally good, the move
    /// the table tries first can make another of them the first found (in
    /// the queen against two pawns ten moves are worth 695 at depth 5
    /// with check extensions). So the table's move is searched again
    /// without a table, and must be worth exactly the score.
    #[test]
    fn a_table_saves_work_and_changes_no_answer() {
        for (text, depth) in [
            (crate::board::START_FEN, 5),
            (KIWIPETE, 4),
            (ROOK_ENDGAME, 6),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                4,
            ),
            ("4k3/8/3p4/4p3/8/8/4Q3/4K3 w - - 0 1", 5),
        ] {
            let ((with, fewer), (without, nodes)) = with_and_without_a_table(text, depth);
            assert_eq!(with.score, without.score, "{text}");
            let best = with.best_move.unwrap();
            let pos = fen(text);
            let mut next = pos.clone();
            let _undo = next.make_move(best);
            let mut plain = Search::new(&HandCrafted).with_history(&[pos.hash()]);
            (plain.null_moves, plain.reductions, plain.futility) = (false, false, false);
            (plain.late_pruning, plain.move_futility) = (false, false);
            plain.exchange_pruning = false;
            plain.correction = false;
            let worth = -plain.reply_value(&next, depth - 1);
            assert_eq!(worth, without.score, "{text}: {best}");
            assert!(fewer < nodes, "{text}: {fewer} with, {nodes} without");
        }
    }

    /// Mates are found at the same distance with a table, where the scores
    /// it hands back were stored at other distances from the root.
    #[test]
    fn a_table_keeps_mate_distances_right() {
        for (text, depth) in [
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 5),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 4),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3),
            ("8/8/8/8/8/5k2/8/3q1K2 w - - 0 1", 6),
        ] {
            let ((with, _), (without, _)) = with_and_without_a_table(text, depth);
            assert_eq!(with.score, without.score, "{text}");
            assert_eq!(with.best_move, without.best_move, "{text}");
        }
    }

    /// The table outlives a search. The same position searched again finds
    /// its answer almost at once, and after `clear` the work is the first
    /// search's again, node for node.
    #[test]
    fn a_table_is_kept_between_searches_until_it_is_cleared() {
        let pos = fen(KIWIPETE);
        let mut table = TranspositionTable::new(1).unwrap();
        let search = |table: &mut TranspositionTable| {
            let mut searcher = Search::new(&HandCrafted)
                .with_limits(Limits::depth(3))
                .with_table(table)
                .searching_every_move();
            (searcher.iterate(&pos, &mut |_| {}), searcher.nodes())
        };
        let (first, nodes) = search(&mut table);
        let (again, fewer) = search(&mut table);
        assert_eq!(
            (again.score, again.best_move),
            (first.score, first.best_move)
        );
        assert!(fewer * 4 < nodes, "{fewer} against {nodes}");
        table.clear();
        assert_eq!(search(&mut table), (first, nodes));
    }

    /// Near the fifty-move rule the table is not believed: a value found
    /// with a low count would hide the draw that the count is about to
    /// force. Rook against bare king, 98 half-moves in: a mate in two that
    /// the hundredth half-move turns into a draw.
    #[test]
    fn a_table_does_not_hide_the_fifty_move_rule() {
        let mut table = TranspositionTable::new(1).unwrap();
        let won = |clock: u32| fen(&format!("7k/8/5K2/8/8/8/8/R7 w - - {clock} 60"));
        // Fill the table from the position with a count of 0.
        let mut filling = Search::new(&HandCrafted)
            .with_limits(Limits::depth(5))
            .with_table(&mut table);
        let fresh = filling.iterate(&won(0), &mut |_| {});
        assert!(crate::search::is_mate_score(fresh.score), "{}", fresh.score);
        // The count is not part of the hash: the same table, the same
        // squares, and a search that must still see the draw.
        let late = won(98);
        assert_eq!(late.hash(), won(0).hash());
        let mut helped = Search::new(&HandCrafted)
            .with_limits(Limits::depth(5))
            .with_table(&mut table);
        let with = helped.iterate(&late, &mut |_| {});
        let without = Search::new(&HandCrafted)
            .with_limits(Limits::depth(5))
            .iterate(&late, &mut |_| {});
        assert_eq!(with.score, without.score);
        assert!(!crate::search::is_mate_score(with.score), "{}", with.score);
    }

    #[test]
    #[should_panic(expected = "between 1 and MAX_PLY")]
    fn depth_zero_is_rejected() {
        Search::new(&HandCrafted).fixed_depth(&Position::startpos(), 0);
    }
}
