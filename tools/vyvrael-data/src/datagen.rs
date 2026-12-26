// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Self-play games for training data (milestone 9).
//!
//! A game starts with a few random legal moves, so that games differ, and
//! is then played by the engine against itself with a fixed number of
//! nodes for each move. Every position searched becomes a line of training
//! data, with the search's score and the game's result, unless a filter
//! leaves it out: the trainer learns a static evaluation, so positions
//! whose score depends on what is about to be taken are of no use to it.
//!
//! A game depends on nothing but the seed, its own number and the
//! [`Settings`]: its random moves come from a stream of the seed that only
//! it uses ([`game_rng`]), and its transposition table is emptied before
//! it starts. So the same game is the same on every run, on every machine
//! and whichever thread plays it, and [`play_games`] can hand the games
//! of several threads on in the order of their numbers.
//!
//! The numbers here are the maintainer's decisions of 2026-12-03; see
//! `docs/ROADMAP.md`, "Milestone 9", decision 3, and `docs/DATA.md`.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;

use vyvrael::board::{Color, Move, Position};
use vyvrael::eval::{Evaluator, Score, relative_to};
use vyvrael::movegen::legal_moves;
use vyvrael::rng::{DEFAULT_SEED, Rng};
use vyvrael::search::{
    Limits, Search, TranspositionTable, fifty_moves_reached, insufficient_material,
};
use vyvrael::uci::HASH_DEFAULT;

/// The random legal moves a game starts with, in plies.
pub const OPENING_PLIES: u32 = 8;

/// The nodes searched for each move.
pub const NODES: u64 = 5_000;

/// A game whose opening scores more than this for either side, in
/// centipawns by the first search, is not played.
pub const OPENING_LIMIT: Score = 1_000;

/// A position scored this much or more for either side is not written.
/// Mate scores are far above it.
pub const SCORE_LIMIT: Score = 3_000;

/// A game is given to the side whose score is above this for
/// [`WIN_PLIES`] plies running.
pub const WIN_SCORE: Score = 2_500;

/// See [`WIN_SCORE`].
pub const WIN_PLIES: u32 = 4;

/// A game is called a draw when the score is within this of zero
/// (exclusive) for [`DRAW_PLIES`] plies running, from ply
/// [`DRAW_FROM_PLY`] on.
pub const DRAW_SCORE: Score = 10;

/// See [`DRAW_SCORE`].
pub const DRAW_PLIES: u32 = 10;

/// See [`DRAW_SCORE`]. Plies are counted from the start position, the
/// random ones included: the first position searched is at ply
/// [`OPENING_PLIES`].
pub const DRAW_FROM_PLY: u32 = 80;

/// The stream index of game 0; game `n` takes stream `GAME_STREAMS + n`.
/// It is far above the engine's own stream indices (`vyvrael::rng::stream`,
/// from 0 up) and those of its test fixtures (from 2^32 up), so a game
/// shares its numbers with nothing else.
pub const GAME_STREAMS: u64 = 1 << 48;

/// What a run of games is played with. Two runs with the same settings
/// give the same games.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// The base seed of the openings.
    pub seed: u32,
    /// The nodes searched for each move.
    pub nodes: u64,
    /// The size of each game's transposition table, in MiB.
    pub hash_mb: u32,
}

impl Default for Settings {
    /// The default seed, [`NODES`] and the engine's default table size.
    fn default() -> Settings {
        Settings {
            seed: DEFAULT_SEED,
            nodes: NODES,
            hash_mb: HASH_DEFAULT,
        }
    }
}

/// The generator of game `index`'s random moves: stream
/// `GAME_STREAMS + index` of `seed`.
#[must_use]
pub const fn game_rng(seed: u32, index: u64) -> Rng {
    Rng::stream(seed, GAME_STREAMS + index)
}

/// How a game ended, from White's point of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameResult {
    /// White won.
    WhiteWins,
    /// Nobody won.
    Draw,
    /// Black won.
    BlackWins,
}

impl GameResult {
    /// The win of `winner`.
    #[must_use]
    pub const fn win_of(winner: Color) -> GameResult {
        match winner {
            Color::White => GameResult::WhiteWins,
            Color::Black => GameResult::BlackWins,
        }
    }

    /// The result as the data file writes it: `1.0`, `0.5` or `0.0`.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            GameResult::WhiteWins => "1.0",
            GameResult::Draw => "0.5",
            GameResult::BlackWins => "0.0",
        }
    }
}

/// Why a game ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The side to move was mated.
    Checkmate,
    /// The side to move had no legal move and was not in check.
    Stalemate,
    /// The position occurred for the third time.
    Repetition,
    /// A hundred plies went by without a capture or a pawn move.
    FiftyMoves,
    /// Neither side had the material to mate.
    InsufficientMaterial,
    /// One side's score stayed above [`WIN_SCORE`].
    AdjudicatedWin,
    /// The score stayed within [`DRAW_SCORE`] of zero.
    AdjudicatedDraw,
}

/// Why a game was not played, and so gives no positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dropped {
    /// The random moves ended the game, or left a position that is
    /// already drawn.
    OpeningEnded,
    /// The first search scored the opening above [`OPENING_LIMIT`] for
    /// one side.
    OpeningLopsided,
}

/// One position of a game with the score its search gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The position.
    pub fen: String,
    /// The score in centipawns, from White's point of view.
    pub score: Score,
}

/// A game that was played, or the reason it was not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    /// The game's number.
    pub index: u64,
    /// The positions that passed the filters, in the order played. None
    /// for a game that was dropped.
    pub records: Vec<Record>,
    /// The result and why the game ended, or why it was not played.
    pub outcome: Result<(GameResult, Ending), Dropped>,
    /// The plies played, the random ones included.
    pub plies: u32,
}

impl Game {
    /// The game's lines of training data, one for each record:
    /// `<FEN> | <score> | <result>`, the score in centipawns and the
    /// result (`1.0`, `0.5`, `0.0`) both from White's point of view.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let Ok((result, _)) = self.outcome else {
            return Vec::new();
        };
        self.records
            .iter()
            .map(|record| format!("{} | {} | {}", record.fen, record.score, result.text()))
            .collect()
    }
}

/// The position game `index` starts from, after [`OPENING_PLIES`] random
/// legal moves from the start position, each drawn evenly from the legal
/// moves, and the hashes of the positions before it, oldest first. `None`
/// if the random moves ended the game.
#[must_use]
pub fn opening(seed: u32, index: u64) -> Option<(Position, Vec<u64>)> {
    random_opening(&mut game_rng(seed, index))
}

/// [`opening`] with the moves drawn from `rng`.
pub(crate) fn random_opening(rng: &mut Rng) -> Option<(Position, Vec<u64>)> {
    let mut pos = Position::startpos();
    let mut keys = Vec::new();
    for _ in 0..OPENING_PLIES {
        let moves = legal_moves(&pos);
        if moves.is_empty() {
            return None;
        }
        let chosen = moves[rng.next_below(moves.len() as u64) as usize];
        keys.push(pos.hash());
        let _undo = pos.make_move(chosen);
    }
    Some((pos, keys))
}

/// Whether the rules have ended the game at `pos`, reached through the
/// positions with the hashes `earlier`: checkmate, stalemate, the third
/// occurrence of the position, a hundred plies without a capture or a pawn
/// move, or too little material to mate (as the engine judges it).
/// Checkmate comes first: a mate on the hundredth ply is a mate.
#[must_use]
pub fn natural_end(pos: &Position, earlier: &[u64]) -> Option<(GameResult, Ending)> {
    if legal_moves(pos).is_empty() {
        return Some(if pos.in_check() {
            let winner = match pos.side_to_move() {
                Color::White => Color::Black,
                Color::Black => Color::White,
            };
            (GameResult::win_of(winner), Ending::Checkmate)
        } else {
            (GameResult::Draw, Ending::Stalemate)
        });
    }
    let seen_before = earlier.iter().filter(|&&key| key == pos.hash()).count();
    let ending = if seen_before >= 2 {
        Ending::Repetition
    } else if fifty_moves_reached(pos) {
        Ending::FiftyMoves
    } else if insufficient_material(pos) {
        Ending::InsufficientMaterial
    } else {
        return None;
    };
    Some((GameResult::Draw, ending))
}

/// Whether a searched position is written as training data: not when the
/// side to move is in check, when the best move is a capture or a
/// promotion, or when the score is [`SCORE_LIMIT`] or more for either
/// side.
#[must_use]
pub fn is_written(pos: &Position, best: Move, score: Score) -> bool {
    !pos.in_check() && !best.is_capture() && best.promotion().is_none() && score.abs() < SCORE_LIMIT
}

/// Ends games that are decided or dead, from the scores of their
/// searches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Adjudicator {
    /// The side whose score has been above [`WIN_SCORE`], and for how
    /// many plies running.
    winning: Option<(Color, u32)>,
    /// For how many plies running the score has been within
    /// [`DRAW_SCORE`] of zero.
    level: u32,
}

impl Adjudicator {
    /// Takes the score of the position at `ply`, in centipawns from
    /// White's point of view, and says whether the game ends there: a win
    /// once one side's score has been above [`WIN_SCORE`] for
    /// [`WIN_PLIES`] plies running, a draw once the score has been within
    /// [`DRAW_SCORE`] of zero for [`DRAW_PLIES`] plies running and `ply`
    /// is [`DRAW_FROM_PLY`] or more.
    pub fn update(&mut self, ply: u32, score: Score) -> Option<(GameResult, Ending)> {
        let ahead = if score > WIN_SCORE {
            Some(Color::White)
        } else if score < -WIN_SCORE {
            Some(Color::Black)
        } else {
            None
        };
        self.winning = ahead.map(|side| match self.winning {
            Some((before, plies)) if before == side => (side, plies + 1),
            _ => (side, 1),
        });
        self.level = if score.abs() < DRAW_SCORE {
            self.level + 1
        } else {
            0
        };
        match self.winning {
            Some((side, plies)) if plies >= WIN_PLIES => {
                Some((GameResult::win_of(side), Ending::AdjudicatedWin))
            }
            _ if ply >= DRAW_FROM_PLY && self.level >= DRAW_PLIES => {
                Some((GameResult::Draw, Ending::AdjudicatedDraw))
            }
            _ => None,
        }
    }
}

/// Plays game `index`: its opening ([`opening`]), then the engine against
/// itself with `evaluator` and `settings.nodes` nodes for each move, until
/// the rules or the [`Adjudicator`] end it. `table` is emptied first, so
/// what it held does not matter; its size should be `settings.hash_mb`.
#[must_use]
pub fn play_game(
    evaluator: &dyn Evaluator,
    settings: &Settings,
    index: u64,
    table: &mut TranspositionTable,
) -> Game {
    match opening(settings.seed, index) {
        Some((pos, keys)) => play_from(evaluator, settings, index, pos, keys, table),
        None => Game {
            index,
            records: Vec::new(),
            outcome: Err(Dropped::OpeningEnded),
            plies: 0,
        },
    }
}

/// [`play_game`] from a given opening: `pos`, reached through the
/// positions with the hashes `keys`.
#[must_use]
pub fn play_from(
    evaluator: &dyn Evaluator,
    settings: &Settings,
    index: u64,
    mut pos: Position,
    mut keys: Vec<u64>,
    table: &mut TranspositionTable,
) -> Game {
    table.clear();
    let first_ply = keys.len() as u32;
    let mut ply = first_ply;
    let mut records = Vec::new();
    let mut adjudicator = Adjudicator::default();
    let dropped = |reason: Dropped, plies: u32| Game {
        index,
        records: Vec::new(),
        outcome: Err(reason),
        plies,
    };
    let ended = loop {
        if let Some(ended) = natural_end(&pos, &keys) {
            if ply == first_ply {
                return dropped(Dropped::OpeningEnded, ply);
            }
            break ended;
        }
        let found = Search::new(evaluator)
            .with_history(&keys)
            .with_limits(Limits::nodes(settings.nodes))
            .with_table(table)
            .iterate(&pos, &mut |_| {});
        let best = found
            .best_move
            .expect("a position with a legal move has a best move");
        let score = relative_to(pos.side_to_move(), found.score);
        if ply == first_ply && score.abs() > OPENING_LIMIT {
            return dropped(Dropped::OpeningLopsided, ply);
        }
        if is_written(&pos, best, score) {
            records.push(Record {
                fen: pos.to_fen(),
                score,
            });
        }
        if let Some(ended) = adjudicator.update(ply, score) {
            break ended;
        }
        keys.push(pos.hash());
        let _undo = pos.make_move(best);
        ply += 1;
    };
    Game {
        index,
        records,
        outcome: Ok(ended),
        plies: ply,
    }
}

/// Plays the games from number `first` on, `threads` at a time, and hands
/// each to `sink` in the order of their numbers, with none left out,
/// until `sink` returns `false`. What `sink` is given, and so where it
/// stops, does not depend on `threads`: a thread only decides when a game
/// is played, and a game that finishes before an earlier one waits for
/// it. Games already under way when `sink` stops are finished and thrown
/// away.
///
/// Returns `false`, having played nothing, if there is no memory for
/// `threads` tables of `settings.hash_mb` MiB.
///
/// # Panics
///
/// Panics if `threads` is 0.
pub fn play_games(
    evaluator: &dyn Evaluator,
    settings: &Settings,
    first: u64,
    threads: usize,
    sink: &mut dyn FnMut(Game) -> bool,
) -> bool {
    assert!(threads > 0, "at least one thread");
    let tables: Option<Vec<TranspositionTable>> = (0..threads)
        .map(|_| TranspositionTable::new(settings.hash_mb))
        .collect();
    let Some(mut tables) = tables else {
        return false;
    };
    let next = AtomicU64::new(first);
    let stop = AtomicBool::new(false);
    let (send, receive) = mpsc::channel::<Game>();
    std::thread::scope(|scope| {
        for table in &mut tables {
            let send = send.clone();
            let (next, stop) = (&next, &stop);
            scope.spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let game = play_game(evaluator, settings, index, table);
                    if send.send(game).is_err() {
                        break;
                    }
                }
            });
        }
        // Only the workers hold a sender now, so the loop below also ends
        // if they all stop.
        drop(send);
        let mut early = BTreeMap::new();
        let mut wanted = first;
        'games: for game in &receive {
            early.insert(game.index, game);
            while let Some(game) = early.remove(&wanted) {
                wanted += 1;
                if !sink(game) {
                    break 'games;
                }
            }
        }
        stop.store(true, Ordering::Relaxed);
        // A worker that finds the receiver gone stops at once.
        drop(receive);
    });
    true
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use vyvrael::eval::HandCrafted;

    /// Few nodes a move, so that the tests play whole games quickly.
    const QUICK: Settings = Settings {
        seed: DEFAULT_SEED,
        nodes: 300,
        hash_mb: 1,
    };

    fn table() -> TranspositionTable {
        TranspositionTable::new(QUICK.hash_mb).unwrap()
    }

    fn fen(text: &str) -> Position {
        Position::from_fen(text).unwrap()
    }

    /// FNV-1a over the lines, each followed by a line feed: a fingerprint
    /// of a run's output.
    fn fingerprint(lines: &[String]) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in lines.iter().flat_map(|line| line.bytes().chain(*b"\n")) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }

    #[test]
    fn the_settings_are_the_decided_ones() {
        let settings = Settings::default();
        assert_eq!(settings.seed, 0x3103_1996);
        assert_eq!((settings.nodes, settings.hash_mb), (5_000, 16));
        assert_eq!(
            (OPENING_PLIES, OPENING_LIMIT, SCORE_LIMIT),
            (8, 1_000, 3_000)
        );
        assert_eq!((WIN_SCORE, WIN_PLIES), (2_500, 4));
        assert_eq!((DRAW_SCORE, DRAW_PLIES, DRAW_FROM_PLY), (10, 10, 80));
    }

    /// An opening is eight plies from the start position, the same every
    /// time it is asked for, and another for another game or seed.
    #[test]
    fn openings_are_eight_random_plies_fixed_by_seed_and_game() {
        let mut seen = BTreeSet::new();
        for index in 0..200 {
            let (pos, keys) = opening(DEFAULT_SEED, index).expect("no mate in eight random plies");
            assert_eq!(keys.len(), 8);
            assert_eq!(keys[0], Position::startpos().hash());
            assert_eq!(pos.side_to_move(), Color::White);
            assert_eq!(pos.fullmove_number(), 5);
            assert_eq!(opening(DEFAULT_SEED, index), Some((pos.clone(), keys)));
            seen.insert(pos.to_fen());
        }
        assert!(seen.len() >= 199, "{} distinct openings", seen.len());
        let other_seed = opening(DEFAULT_SEED + 1, 0).unwrap().0;
        assert_ne!(other_seed, opening(DEFAULT_SEED, 0).unwrap().0);
    }

    /// The first three openings of the default seed, pinned: they depend
    /// on the generator, the stream numbering and the order of the legal
    /// moves, and on nothing in the search.
    #[test]
    fn the_first_openings_are_pinned() {
        let fens: Vec<String> = (0..3)
            .map(|index| opening(DEFAULT_SEED, index).unwrap().0.to_fen())
            .collect();
        assert_eq!(fens, GOLDEN_OPENINGS);
        assert_eq!(GAME_STREAMS, 281_474_976_710_656);
        assert_eq!(
            game_rng(DEFAULT_SEED, 7),
            Rng::stream(DEFAULT_SEED, GAME_STREAMS + 7)
        );
    }

    const GOLDEN_OPENINGS: [&str; 3] = [
        "rnq1kb1r/ppp1pppp/3p3n/5P2/3P4/8/PPPB1PPP/RN1QKBNR w KQkq - 1 5",
        "rn1qkbnr/p1p1p1pp/3p1p2/1p3b2/P3P3/1PN5/2PP1PPP/R1BQKBNR w KQkq - 1 5",
        "rnb1kbnr/2pp1ppp/1p2pq2/p7/1P3P2/3P4/P1P1PKPP/RNBQ1BNR w kq - 0 5",
    ];

    #[test]
    fn the_rules_end_a_game() {
        let none: [u64; 0] = [];
        // Fool's mate: White is mated.
        let mated = fen("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3");
        assert_eq!(
            natural_end(&mated, &none),
            Some((GameResult::BlackWins, Ending::Checkmate))
        );
        // The same with colours swapped: Black is mated.
        let mated = fen("rnbqkbnr/ppppp2p/5p2/6pQ/4P3/8/PPPP1PPP/RNB1KBNR b KQkq - 1 3");
        assert_eq!(
            natural_end(&mated, &none),
            Some((GameResult::WhiteWins, Ending::Checkmate))
        );
        let stalemate = fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
        assert_eq!(
            natural_end(&stalemate, &none),
            Some((GameResult::Draw, Ending::Stalemate))
        );
        let bare = fen("8/8/4k3/8/8/3KN3/8/8 w - - 0 1");
        assert_eq!(
            natural_end(&bare, &none),
            Some((GameResult::Draw, Ending::InsufficientMaterial))
        );
        let rook = "8/8/4k3/8/8/R2K4/8/8 w - - 99 80";
        assert_eq!(natural_end(&fen(rook), &none), None);
        let fifty = fen("8/8/4k3/8/8/R2K4/8/8 w - - 100 80");
        assert_eq!(
            natural_end(&fifty, &none),
            Some((GameResult::Draw, Ending::FiftyMoves))
        );
        // A mate on the hundredth ply is a mate.
        let late_mate = fen("R5k1/8/6K1/8/8/8/8/8 b - - 100 80");
        assert!(late_mate.in_check());
        assert_eq!(
            natural_end(&late_mate, &none),
            Some((GameResult::WhiteWins, Ending::Checkmate))
        );
    }

    /// The third occurrence ends the game, not the second.
    #[test]
    fn a_position_seen_twice_before_is_a_draw() {
        let pos = fen("8/8/4k3/8/8/R2K4/8/8 w - - 10 80");
        let key = pos.hash();
        assert_eq!(natural_end(&pos, &[1, key, 2, 3]), None);
        assert_eq!(
            natural_end(&pos, &[key, 1, 2, 3, key, 4, 5, 6]),
            Some((GameResult::Draw, Ending::Repetition))
        );
    }

    #[test]
    fn the_filters_leave_out_checks_captures_promotions_and_large_scores() {
        let find = |pos: &Position, text: &str| -> Move {
            *legal_moves(pos)
                .iter()
                .find(|mv| mv.to_string() == text)
                .unwrap_or_else(|| panic!("{text} is legal"))
        };
        let start = Position::startpos();
        let quiet = find(&start, "e2e4");
        assert!(is_written(&start, quiet, 30));
        assert!(is_written(&start, quiet, -2_999));
        assert!(is_written(&start, quiet, 2_999));
        assert!(!is_written(&start, quiet, 3_000));
        assert!(!is_written(&start, quiet, -3_000));
        assert!(!is_written(&start, quiet, 30_990));
        // A capture, an en passant capture, a promotion and a promotion
        // that captures as the best move.
        let takes = fen("4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1");
        assert!(!is_written(&takes, find(&takes, "e4d5"), 30));
        assert!(is_written(&takes, find(&takes, "e4e5"), 30));
        let en_passant = fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1");
        assert!(!is_written(&en_passant, find(&en_passant, "e5d6"), 30));
        let promotes = fen("3rk3/4P3/8/8/8/8/8/4K3 w - - 0 1");
        assert!(!is_written(&promotes, find(&promotes, "e7d8q"), 30));
        let under = fen("4k3/8/8/8/8/8/4p3/2K5 b - - 0 1");
        assert!(!is_written(&under, find(&under, "e2e1n"), 30));
        assert!(is_written(&under, find(&under, "e8d7"), 30));
        // In check, whatever the move.
        let checked = fen("4k3/8/8/8/8/8/4r3/4K3 w - - 0 1");
        assert!(checked.in_check());
        assert!(!is_written(&checked, find(&checked, "e1d1"), 30));
    }

    #[test]
    fn four_plies_above_the_win_score_end_the_game() {
        let win = Some((GameResult::WhiteWins, Ending::AdjudicatedWin));
        let mut judge = Adjudicator::default();
        assert_eq!(judge.update(8, 2_501), None);
        assert_eq!(judge.update(9, 2_600), None);
        assert_eq!(judge.update(10, 31_000), None);
        assert_eq!(judge.update(11, 2_501), win);
        // Exactly the win score does not count, and breaks the run.
        let mut judge = Adjudicator::default();
        for ply in 8..11 {
            assert_eq!(judge.update(ply, 2_501), None);
        }
        assert_eq!(judge.update(11, 2_500), None);
        for ply in 12..15 {
            assert_eq!(judge.update(ply, 2_501), None);
        }
        assert_eq!(judge.update(15, 2_501), win);
        // For Black, and a run for one side does not count for the other.
        let mut judge = Adjudicator::default();
        for ply in 8..11 {
            assert_eq!(judge.update(ply, 2_600), None);
        }
        for ply in 11..14 {
            assert_eq!(judge.update(ply, -2_600), None);
        }
        assert_eq!(
            judge.update(14, -2_600),
            Some((GameResult::BlackWins, Ending::AdjudicatedWin))
        );
    }

    #[test]
    fn ten_level_plies_from_ply_80_are_a_draw() {
        let draw = Some((GameResult::Draw, Ending::AdjudicatedDraw));
        // Level from the start: nothing before ply 80, however long.
        let mut judge = Adjudicator::default();
        for ply in 8..80 {
            assert_eq!(judge.update(ply, 0), None, "ply {ply}");
        }
        assert_eq!(judge.update(80, 9), draw);
        // The ten plies may begin before ply 80 and end at it.
        let mut judge = Adjudicator::default();
        assert_eq!(judge.update(70, 50), None);
        for ply in 71..80 {
            assert_eq!(judge.update(ply, -9), None, "ply {ply}");
        }
        assert_eq!(judge.update(80, 9), draw);
        // A score of 10 either way is not level, and breaks the run.
        let mut judge = Adjudicator::default();
        for ply in 100..109 {
            assert_eq!(judge.update(ply, 0), None);
        }
        assert_eq!(judge.update(109, -10), None);
        for ply in 110..119 {
            assert_eq!(judge.update(ply, 0), None, "ply {ply}");
        }
        assert_eq!(judge.update(119, 0), draw);
    }

    #[test]
    fn a_result_is_written_from_whites_point_of_view() {
        let record = |fen: &str, score| Record {
            fen: fen.to_string(),
            score,
        };
        let mut game = Game {
            index: 0,
            records: vec![record("a", 25), record("b", -310)],
            outcome: Ok((GameResult::BlackWins, Ending::Checkmate)),
            plies: 40,
        };
        assert_eq!(game.lines(), ["a | 25 | 0.0", "b | -310 | 0.0"]);
        game.outcome = Ok((GameResult::Draw, Ending::Repetition));
        assert_eq!(game.lines(), ["a | 25 | 0.5", "b | -310 | 0.5"]);
        game.outcome = Ok((GameResult::WhiteWins, Ending::AdjudicatedWin));
        assert_eq!(game.lines(), ["a | 25 | 1.0", "b | -310 | 1.0"]);
        game.outcome = Err(Dropped::OpeningLopsided);
        assert!(game.lines().is_empty());
        assert_eq!(GameResult::win_of(Color::White), GameResult::WhiteWins);
        assert_eq!(GameResult::win_of(Color::Black), GameResult::BlackWins);
    }

    /// Whole games: every line is a position the filters allow, with a
    /// score and a result in the file's form, and the games end for
    /// reasons of more than one kind.
    #[test]
    fn games_give_lines_the_filters_allow() {
        let mut table = table();
        let mut endings = Vec::new();
        let mut written = 0;
        for index in 0..12 {
            let game = play_game(&HandCrafted, &QUICK, index, &mut table);
            assert_eq!(game.index, index);
            let Ok((result, ending)) = game.outcome else {
                assert!(game.records.is_empty());
                continue;
            };
            assert!(game.plies > OPENING_PLIES, "game {index}");
            assert!(game.records.len() < (game.plies - OPENING_PLIES + 1) as usize);
            for (record, line) in game.records.iter().zip(game.lines()) {
                let pos = fen(&record.fen);
                assert!(!pos.in_check(), "{line}");
                assert!(record.score.abs() < SCORE_LIMIT, "{line}");
                assert!(pos.fullmove_number() >= 5, "{line}");
                assert_eq!(
                    line,
                    format!("{} | {} | {}", record.fen, record.score, result.text())
                );
            }
            written += game.records.len();
            if !endings.contains(&ending) {
                endings.push(ending);
            }
        }
        assert!(written > 200, "{written} positions");
        assert!(endings.len() >= 2, "{endings:?}");
    }

    /// A game is the same whatever the table held before and however
    /// often it is played, and differs from its neighbour.
    #[test]
    fn a_game_depends_only_on_its_number() {
        let mut used = table();
        let before = play_game(&HandCrafted, &QUICK, 4, &mut used);
        let game = play_game(&HandCrafted, &QUICK, 5, &mut used);
        assert_eq!(play_game(&HandCrafted, &QUICK, 5, &mut table()), game);
        assert_eq!(play_game(&HandCrafted, &QUICK, 5, &mut used), game);
        assert_ne!(before.records, game.records);
        // The nodes of a move and the seed are part of what a game is.
        let deeper = Settings {
            nodes: 600,
            ..QUICK
        };
        assert_ne!(
            play_game(&HandCrafted, &deeper, 5, &mut used).lines(),
            game.lines()
        );
        let reseeded = Settings { seed: 1, ..QUICK };
        assert_ne!(
            play_game(&HandCrafted, &reseeded, 5, &mut used).lines(),
            game.lines()
        );
    }

    /// An opening that is already decided, or already over, gives no
    /// positions.
    #[test]
    fn a_lopsided_or_finished_opening_is_dropped() {
        let mut table = table();
        // A queen and a rook up.
        let queen_up = fen("1nb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQk - 0 5");
        let game = play_from(&HandCrafted, &QUICK, 9, queen_up, vec![1, 2], &mut table);
        assert_eq!(game.outcome, Err(Dropped::OpeningLopsided));
        assert!(game.records.is_empty());
        assert_eq!((game.index, game.plies), (9, 2));
        // The same for the side to move a queen and a rook down.
        let queen_down = fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/1NB1KBNR w Kkq - 0 5");
        let game = play_from(&HandCrafted, &QUICK, 9, queen_down, Vec::new(), &mut table);
        assert_eq!(game.outcome, Err(Dropped::OpeningLopsided));
        let mated = fen("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3");
        let game = play_from(&HandCrafted, &QUICK, 9, mated, vec![1, 2, 3, 4], &mut table);
        assert_eq!(game.outcome, Err(Dropped::OpeningEnded));
        assert_eq!(game.plies, 4);
    }

    /// The output of the first six games at 300 nodes a move, pinned by
    /// its number of lines and a fingerprint. Recorded from this
    /// implementation: it changes when the search or the evaluation
    /// changes what they find, as the bench count does, and then the new
    /// values go here.
    #[test]
    fn the_first_games_are_pinned() {
        let mut table = table();
        let lines: Vec<String> = (0..6)
            .flat_map(|index| play_game(&HandCrafted, &QUICK, index, &mut table).lines())
            .collect();
        assert_eq!((lines.len(), fingerprint(&lines)), GOLDEN_GAMES);
    }

    /// Several threads hand on exactly the games one thread plays, in
    /// order, from any first game, and stop where the sink says.
    #[test]
    fn games_come_in_order_whatever_the_threads() {
        let mut table = table();
        let direct: Vec<Game> = (3..15)
            .map(|index| play_game(&HandCrafted, &QUICK, index, &mut table))
            .collect();
        for threads in [1, 2, 5, 16] {
            let mut games = Vec::new();
            let played = play_games(&HandCrafted, &QUICK, 3, threads, &mut |game| {
                games.push(game);
                games.len() < 12
            });
            assert!(played);
            assert_eq!(games, direct, "{threads} threads");
        }
        // Stopping at the first game hands on that game only.
        let mut count = 0;
        play_games(&HandCrafted, &QUICK, 3, 4, &mut |game| {
            assert_eq!(game, direct[0]);
            count += 1;
            false
        });
        assert_eq!(count, 1);
    }

    #[test]
    fn games_are_not_played_without_memory_for_the_tables() {
        let huge = Settings {
            hash_mb: u32::MAX,
            ..QUICK
        };
        let mut called = false;
        assert!(!play_games(&HandCrafted, &huge, 0, 2, &mut |_| {
            called = true;
            false
        }));
        assert!(!called);
    }

    const GOLDEN_GAMES: (usize, u64) = (386, 6_043_615_145_094_995_767);
}
