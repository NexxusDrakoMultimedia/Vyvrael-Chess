// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! `vyvrael bench`: a fixed amount of search work, for comparing builds.
//!
//! A fixed set of positions is searched to a fixed depth at full strength,
//! and the positions visited are counted. The count depends only on the
//! search itself, not on the machine or the clock, so it is the same on
//! every run: a change that leaves the count alone has not changed what the
//! search does, and one that changes it has. The speed is printed beside it
//! and is what a pure speed change should improve.
//!
//! The bench searches with the engine's default evaluator, the network
//! that comes with it ([`bench`], [`quick_bench`]); [`bench_with`] takes
//! another, such as the hand-crafted evaluation (`bench --hand-crafted`).
//! Both of those counts are pinned in `tests/bench.rs`.
//!
//! Full-strength search draws no random numbers, so the bench needs no seed
//! and has nothing to vary: it is what the engine plays with `Seed` fixed and
//! `Variety` 0. Each position gets a search of its own, as a new game would.

use std::time::{Duration, Instant};

use crate::board::Position;
use crate::eval::nnue::Network;
use crate::eval::{Evaluator, default_evaluator};
use crate::rng::{DEFAULT_SEED, Rng, stream};
use crate::search::{Limits, Search, TranspositionTable};
use crate::uci::HASH_DEFAULT;

/// The depth every bench position is searched to, in plies: deep enough
/// that the whole bench takes a second or more, so that its speed can be
/// timed (queued task 2).
pub const BENCH_DEPTH: u32 = 9;

/// The positions of the bench, as FEN, searched in this order: ten each of
/// openings, middlegames, endgames and tactical positions. The openings,
/// the middlegames and the tactical positions given with their moves are
/// the positions after the moves named, played from the start position by
/// the engine itself; the others are written by hand or taken from the
/// perft suite and the tests, as named.
pub const BENCH_POSITIONS: [&str; 40] = [
    // Openings.
    // Ruy Lopez, Closed: 1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7.
    "r1bqk2r/1pppbppp/p1n2n2/4p3/B3P3/5N2/PPPP1PPP/RNBQ1RK1 w kq - 4 6",
    // Sicilian, Najdorf: 1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6.
    "rnbqkb1r/1p2pppp/p2p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R w KQkq - 0 6",
    // French, Winawer: 1. e4 e6 2. d4 d5 3. Nc3 Bb4 4. e5 c5.
    "rnbqk1nr/pp3ppp/4p3/2ppP3/1b1P4/2N5/PPP2PPP/R1BQKBNR w KQkq c6 0 5",
    // Caro-Kann, Classical: 1. e4 c6 2. d4 d5 3. Nc3 dxe4 4. Nxe4 Bf5 5. Ng3
    // Bg6.
    "rn1qkbnr/pp2pppp/2p3b1/8/3P4/6N1/PPP2PPP/R1BQKBNR w KQkq - 3 6",
    // Queen's Gambit Declined: 1. d4 d5 2. c4 e6 3. Nc3 Nf6 4. Bg5 Be7 5. e3
    // O-O.
    "rnbq1rk1/ppp1bppp/4pn2/3p2B1/2PP4/2N1P3/PP3PPP/R2QKBNR w KQ - 1 6",
    // King's Indian: 1. d4 Nf6 2. c4 g6 3. Nc3 Bg7 4. e4 d6 5. Nf3 O-O.
    "rnbq1rk1/ppp1ppbp/3p1np1/8/2PPP3/2N2N2/PP3PPP/R1BQKB1R w KQ - 2 6",
    // Nimzo-Indian, Classical: 1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. Qc2 O-O.
    "rnbq1rk1/pppp1ppp/4pn2/8/1bPP4/2N5/PPQ1PPPP/R1B1KBNR w KQ - 4 5",
    // English, Reversed Sicilian: 1. c4 e5 2. Nc3 Nf6 3. g3 d5 4. cxd5 Nxd5
    // 5. Bg2 Nb6.
    "rnbqkb1r/ppp2ppp/1n6/4p3/8/2N3P1/PP1PPPBP/R1BQK1NR w KQkq - 2 6",
    // Scandinavian: 1. e4 d5 2. exd5 Qxd5 3. Nc3 Qa5 4. d4 Nf6.
    "rnb1kb1r/ppp1pppp/5n2/q7/3P4/2N5/PPP2PPP/R1BQKBNR w KQkq - 1 5",
    // King's Gambit, Kieseritzky: 1. e4 e5 2. f4 exf4 3. Nf3 g5 4. h4 g4
    // 5. Ne5, Black to move.
    "rnbqkbnr/pppp1p1p/8/4N3/4PppP/8/PPPP2P1/RNBQKB1R b KQkq - 1 5",
    // Middlegames.
    // Ruy Lopez, Chigorin: the Closed line above, then 6. Re1 b5 7. Bb3 d6
    // 8. c3 O-O 9. h3 Na5 10. Bc2 c5 11. d4 Qc7.
    "r1b2rk1/2q1bppp/p2p1n2/npp1p3/3PP3/2P2N1P/PPB2PP1/RNBQR1K1 w - - 1 12",
    // Sicilian, Najdorf, English Attack: the Najdorf above, then 6. Be3 e5
    // 7. Nb3 Be6 8. f3 Be7 9. Qd2 O-O 10. O-O-O Nbd7 11. g4 b5.
    "r2q1rk1/3nbppp/p2pbn2/1p2p3/4P1P1/1NN1BP2/PPPQ3P/2KR1B1R w - b6 0 12",
    // King's Indian, Mar del Plata: the King's Indian above, then 6. Be2 e5
    // 7. O-O Nc6 8. d5 Ne7 9. Ne1 Nd7 10. Nd3 f5.
    "r1bq1rk1/pppnn1bp/3p2p1/3Ppp2/2P1P3/2NN4/PP2BPPP/R1BQ1RK1 w - f6 0 11",
    // Queen's Gambit Declined, Exchange: 1. d4 d5 2. c4 e6 3. Nc3 Nf6
    // 4. cxd5 exd5 5. Bg5 Be7 6. e3 O-O 7. Bd3 Nbd7 8. Nf3 Re8 9. Qc2 c6
    // 10. O-O Nf8.
    "r1bqrnk1/pp2bppp/2p2n2/3p2B1/3P4/2NBPN2/PPQ2PPP/R4RK1 w - - 2 11",
    // Caro-Kann, Classical main line: the Caro-Kann above, then 6. h4 h6
    // 7. Nf3 Nd7 8. h5 Bh7 9. Bd3 Bxd3 10. Qxd3 e6 11. Bd2 Ngf6 12. O-O-O
    // Be7.
    "r2qk2r/pp1nbpp1/2p1pn1p/7P/3P4/3Q1NN1/PPPB1PP1/2KR3R w kq - 4 13",
    // French, Advance: 1. e4 e6 2. d4 d5 3. e5 c5 4. c3 Nc6 5. Nf3 Qb6 6. a3
    // c4 7. Nbd2 Na5 8. Be2 Bd7 9. O-O Ne7.
    "r3kb1r/pp1bnppp/1q2p3/n2pP3/2pP4/P1P2N2/1P1NBPPP/R1BQ1RK1 w kq - 6 10",
    // Sicilian, Dragon, Yugoslav Attack: 1. e4 c5 2. Nf3 d6 3. d4 cxd4
    // 4. Nxd4 Nf6 5. Nc3 g6 6. Be3 Bg7 7. f3 O-O 8. Qd2 Nc6 9. Bc4 Bd7
    // 10. O-O-O Rc8 11. Bb3 Ne5.
    "2rq1rk1/pp1bppbp/3p1np1/4n3/3NP3/1BN1BP2/PPPQ2PP/2KR3R w - - 9 12",
    // Catalan, Open: 1. d4 Nf6 2. c4 e6 3. g3 d5 4. Bg2 Be7 5. Nf3 O-O
    // 6. O-O dxc4 7. Qc2 a6 8. Qxc4 b5 9. Qc2 Bb7.
    "rn1q1rk1/1bp1bppp/p3pn2/1p6/3P4/5NP1/PPQ1PPBP/RNB2RK1 w - - 2 10",
    // Italian, Giuoco Pianissimo: 1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. c3 Nf6
    // 5. d3 d6 6. O-O O-O 7. Re1 a6 8. a4 Ba7 9. h3 h6 10. Nbd2 Re8.
    "r1bqr1k1/bpp2pp1/p1np1n1p/4p3/P1B1P3/2PP1N1P/1P1N1PP1/R1BQR1K1 w - - 2 11",
    // Gruenfeld, Exchange: 1. d4 Nf6 2. c4 g6 3. Nc3 d5 4. cxd5 Nxd5 5. e4
    // Nxc3 6. bxc3 Bg7 7. Nf3 c5 8. Rb1 O-O 9. Be2 cxd4 10. cxd4 Qa5+
    // 11. Bd2 Qxa2 12. O-O, Black to move.
    "rnb2rk1/pp2ppbp/6p1/8/3PP3/5N2/q2BBPPP/1R1Q1RK1 b - - 1 12",
    // Endgames.
    // A rook endgame (perft position 3).
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    // A king and pawn endgame.
    "8/5pk1/6p1/1p1P4/1P3PP1/8/5K2/8 w - - 0 45",
    // The Lucena position: rook and pawn on the seventh against rook.
    "1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1",
    // Rook and pawn against rook, Black to move.
    "4k3/R7/8/3KP3/8/8/8/r7 b - - 0 1",
    // Queen against rook.
    "8/8/8/3k4/8/8/2r5/K3Q3 w - - 0 1",
    // Bishop against knight, with pawns.
    "8/5k2/1p2pnp1/p2p4/P2P1P2/1P2B1P1/5K2/8 w - - 0 40",
    // Rooks, with pawns on both wings.
    "8/1p3kpp/p7/P1r5/2R5/6P1/5PKP/8 w - - 0 35",
    // Queens, with pawns.
    "6k1/5p2/6p1/8/7P/6P1/1q3PK1/3Q4 w - - 0 45",
    // Bishops of opposite colours.
    "8/8/4kp2/2b1p1p1/4P1P1/3K1P2/2B5/8 w - - 0 50",
    // Knights, with pawns.
    "8/6k1/4n1p1/5p2/5P2/3N2P1/6K1/8 w - - 0 45",
    // Tactical positions.
    // Kiwipete (perft position 2).
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    // Promotions, checks and a queen en prise (perft position 4).
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    // A pawn about to promote, with a knight fork on the board (perft
    // position 5).
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    // A symmetrical Italian with pins on both sides (perft position 6).
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    // Kiwipete with a black queen on g5 that the bishop on d2 can take (the
    // weakened search's tests).
    "r3k2r/p1pp1pb1/bn2pnp1/3PN1q1/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    // Two Knights, Fried Liver: 1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6 4. Ng5 d5
    // 5. exd5 Nxd5 6. Nxf7 Kxf7 7. Qf3+ Ke6 8. Nc3 Ncb4.
    "r1bq1b1r/ppp3pp/4k3/3np3/1nB5/2N2Q2/PPPP1PPP/R1B1K2R w KQ - 4 9",
    // French, Classical, Steinitz: 1. e4 e6 2. d4 d5 3. Nc3 Nf6 4. e5 Nfd7
    // 5. f4 c5 6. Nf3 Nc6 7. Be3 cxd4 8. Nxd4 Bc5 9. Qd2 O-O.
    "r1bq1rk1/pp1n1ppp/2n1p3/2bpP3/3N1P2/2N1B3/PPPQ2PP/R3KB1R w KQ - 3 10",
    // Evans Gambit: 1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. b4 Bxb4 5. c3 Ba5
    // 6. d4 exd4 7. O-O dxc3.
    "r1bqk1nr/pppp1ppp/2n5/b7/2B1P3/2p2N2/P4PPP/RNBQ1RK1 w kq - 0 8",
    // Ruy Lopez, Marshall Attack: 1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6
    // 5. O-O Be7 6. Re1 b5 7. Bb3 O-O 8. c3 d5 9. exd5 Nxd5 10. Nxe5 Nxe5
    // 11. Rxe5 c6.
    "r1bq1rk1/4bppp/p1p5/1p1nR3/8/1BP5/PP1P1PPP/RNBQ2K1 w - - 0 12",
    // Smith-Morra Gambit: 1. e4 c5 2. d4 cxd4 3. c3 dxc3 4. Nxc3 Nc6 5. Nf3
    // d6 6. Bc4 e6 7. O-O Nf6 8. Qe2 Be7 9. Rd1 e5.
    "r1bqk2r/pp2bppp/2np1n2/4p3/2B1P3/2N2N2/PP2QPPP/R1BR2K1 w kq - 0 10",
];

/// The depth of the quick bench, in plies.
pub const QUICK_DEPTH: u32 = 4;

/// The quick bench: the seven positions of the bench before queued task 2,
/// kept so that its node count at [`QUICK_DEPTH`] (pinned in
/// `tests/bench.rs`) can still be checked in a fraction of a second. It is too short to time.
pub const QUICK_POSITIONS: [&str; 7] = [
    // The start position.
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    // A rook endgame with pawns (perft position 3).
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    // Promotions, checks and a queen en prise (perft position 4).
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    // A pawn about to promote, with a knight fork on the board (perft
    // position 5).
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    // A quiet Queen's Gambit Declined middlegame.
    "r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N1PN2/PP3PPP/R2QKB1R w KQ - 0 8",
    // An Italian Game middlegame with pins on both sides, Black to move.
    "r2q1rk1/ppp2ppp/2np1n2/2b1p1B1/2B1P1b1/2NP1N2/PPP2PPP/R2Q1RK1 b - - 0 8",
    // A king and pawn endgame.
    "8/5pk1/6p1/1p1P4/1P3PP1/8/5K2/8 w - - 0 45",
];

/// What a bench run did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BenchResult {
    /// Positions visited, over all the bench positions.
    pub nodes: u64,
    /// How long the searches took, all together.
    pub elapsed: Duration,
}

impl BenchResult {
    /// Positions visited per second, or 0 if no time could be measured.
    #[must_use]
    pub fn nodes_per_second(&self) -> u64 {
        let seconds = self.elapsed.as_secs_f64();
        if seconds > 0.0 {
            (self.nodes as f64 / seconds) as u64
        } else {
            0
        }
    }
}

/// Searches every bench position to `depth` plies, with iterative deepening
/// as in a game, and counts the positions visited. Each position gets a
/// new transposition table of the engine's default size, [`HASH_DEFAULT`],
/// so the count belongs to the build and not to a setting.
///
/// # Panics
///
/// Panics if a bench position is not a valid FEN, which the tests rule out,
/// or if there is no memory for a table of the default size.
#[must_use]
pub fn bench(depth: u32) -> BenchResult {
    bench_with_hash(depth, HASH_DEFAULT).expect("memory for the bench's table")
}

/// [`bench()`] with tables of `hash_mb` MiB, or `None` if there is no memory
/// for one. The node count can differ from one table size to another: a
/// smaller table forgets more.
///
/// # Panics
///
/// Panics if a bench position is not a valid FEN, which the tests rule out.
#[must_use]
pub fn bench_with_hash(depth: u32, hash_mb: u32) -> Option<BenchResult> {
    bench_positions(&BENCH_POSITIONS, depth, hash_mb)
}

/// The quick bench: [`QUICK_POSITIONS`] to [`QUICK_DEPTH`], with tables of
/// the default size.
///
/// # Panics
///
/// As [`bench()`].
#[must_use]
pub fn quick_bench() -> BenchResult {
    bench_positions(&QUICK_POSITIONS, QUICK_DEPTH, HASH_DEFAULT)
        .expect("memory for the bench's table")
}

/// Searches `positions` (FEN) to `depth` plies as [`bench_with_hash`] does,
/// or gives `None` if there is no memory for a table of `hash_mb` MiB.
///
/// # Panics
///
/// Panics if a position is not a valid FEN.
#[must_use]
pub fn bench_positions(positions: &[&str], depth: u32, hash_mb: u32) -> Option<BenchResult> {
    bench_positions_with(default_evaluator().as_ref(), positions, depth, hash_mb)
}

/// [`bench_with_hash`] with `evaluator` in place of the engine's own:
/// the bench with another network, or with the hand-crafted evaluation.
/// The node count then belongs to that evaluator.
///
/// # Panics
///
/// As [`bench_with_hash`].
#[must_use]
pub fn bench_with(evaluator: &dyn Evaluator, depth: u32, hash_mb: u32) -> Option<BenchResult> {
    bench_positions_with(evaluator, &BENCH_POSITIONS, depth, hash_mb)
}

/// A network of `hidden` hidden units with small random weights, the same
/// on every run and machine: stream [`stream::BENCH_NET`] of the default
/// seed. It stands in for a trained net when a network's speed is
/// measured, and when the integer arithmetic of two builds is compared by
/// their node counts. It plays nonsense.
///
/// # Panics
///
/// Panics if `hidden` is 0 or above [`crate::eval::nnue::MAX_HIDDEN`].
#[must_use]
pub fn random_net(hidden: usize) -> Network {
    Network::random(hidden, &mut Rng::stream(DEFAULT_SEED, stream::BENCH_NET))
}

/// [`bench_positions`] with `evaluator` in place of the engine's own.
///
/// # Panics
///
/// Panics if a position is not a valid FEN.
#[must_use]
pub fn bench_positions_with(
    evaluator: &dyn Evaluator,
    positions: &[&str],
    depth: u32,
    hash_mb: u32,
) -> Option<BenchResult> {
    let mut nodes = 0;
    let mut elapsed = Duration::ZERO;
    for fen in positions {
        let pos = Position::from_fen(fen).expect("the bench positions are valid");
        // A new table for each position, as a new game has.
        let mut table = TranspositionTable::new(hash_mb)?;
        let mut search = Search::new(evaluator)
            .with_limits(Limits::depth(depth))
            .with_table(&mut table);
        let start = Instant::now();
        let _ = search.iterate(&pos, &mut |_| {});
        elapsed += start.elapsed();
        nodes += search.nodes();
    }
    Some(BenchResult { nodes, elapsed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_position_is_valid() {
        for fen in BENCH_POSITIONS.iter().chain(&QUICK_POSITIONS) {
            assert!(Position::from_fen(fen).is_ok(), "{fen}");
        }
    }

    /// Each position is in the bench once, and each the engine writes back
    /// as it was given, so no FEN carries a field the engine would change.
    #[test]
    fn every_position_is_there_once_as_written() {
        for (index, fen) in BENCH_POSITIONS.iter().enumerate() {
            assert!(!BENCH_POSITIONS[..index].contains(fen), "{fen}");
            assert_eq!(Position::from_fen(fen).unwrap().to_fen(), *fen);
        }
    }

    /// The count is the same however often the bench runs.
    #[test]
    fn the_node_count_is_the_same_every_run() {
        let first = bench(3).nodes;
        assert!(first > 0);
        for _ in 0..2 {
            assert_eq!(bench(3).nodes, first);
        }
    }

    /// The hash size reaches the tables: the default size is the plain
    /// bench, a table of one slot visits fewer, and a size no machine has
    /// is an answer.
    ///
    /// Fewer, not more: a table of one slot remembers next to nothing, so
    /// almost no position has a move from it, and internal iterative
    /// reduction searches almost every position from depth 4 up a ply
    /// shallower. From depth 5 that outweighs what is lost by remembering
    /// nothing (at depth 8 the one slot visited two thirds of the plain
    /// bench when this was measured, before check extensions); at depth 4
    /// it still visited more. Before internal iterative
    /// reduction the one slot visited far more from depth 5 up.
    #[test]
    fn the_hash_size_is_used() {
        let plain = bench(5).nodes;
        assert_eq!(bench_with_hash(5, HASH_DEFAULT).unwrap().nodes, plain);
        assert!(bench_with_hash(5, 0).unwrap().nodes < plain);
        assert_eq!(bench_with_hash(1, u32::MAX), None);
    }

    #[test]
    fn the_rate_is_nodes_over_seconds() {
        let result = BenchResult {
            nodes: 3_000,
            elapsed: Duration::from_millis(1_500),
        };
        assert_eq!(result.nodes_per_second(), 2_000);
        let instant = BenchResult {
            nodes: 10,
            elapsed: Duration::ZERO,
        };
        assert_eq!(instant.nodes_per_second(), 0);
    }
}
