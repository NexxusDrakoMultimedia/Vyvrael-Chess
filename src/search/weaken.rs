// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Playing below full strength on purpose.
//!
//! A weakened engine should still look like a chess player: it should make
//! plausible mistakes, not random moves. So it scores every move of the
//! position to a shallow depth, as a weaker player sees less far, then
//! misjudges each move's value by a random amount and plays the one that
//! looks best to it. Every move is scored to the same depth, in passes of
//! increasing depth, so this holds however little time there is, unless
//! even the first pass is too long to finish (see [`weakened_move`]). A small
//! misjudgement picks the second-best move now and then; it never prefers a
//! move that loses a queen to one that does not, unless twice the noise is
//! as large as a queen.
//!
//! This is **strength-affecting randomness**: the generator is handed in by
//! the caller, which seeds it according to the UCI option `Seed`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::negamax::FIRST_DEPTH_CHECK_INTERVAL;
use super::ordering::{Killers, table_move_first};
use super::{
    DRAW, DeadlineCell, Limits, Outcome, Search, earlier_deadline, is_mate_score, mated_in,
};
use crate::board::Position;
use crate::eval::{Evaluator, Score};
use crate::movegen::{legal_moves, pseudo_legal_moves};
use crate::rng::Rng;

/// Lowest rating that can be asked for: the weakest setting measured.
pub const ELO_MIN: u32 = CALIBRATION[0].elo;
/// Highest rating that can be asked for: the strongest setting measured.
pub const ELO_MAX: u32 = CALIBRATION[CALIBRATION.len() - 1].elo;
/// The rating used when none is chosen: three plies and 145 centipawns.
/// It is the round number nearest to what the default played before the
/// calibration of 0.3.0 (1080 then: three plies and 143 centipawns, itself
/// kept from 0.1.0's 1360), so a GUI that never sets `UCI_Elo` gets nearly
/// the same play as before.
pub const ELO_DEFAULT: u32 = 1100;

/// One point of the calibration: a rating on the `UCI_Elo` scale and the
/// weakening that plays at it.
struct Point {
    elo: u32,
    depth: u32,
    noise: Score,
}

/// The calibration of `UCI_Elo`: thirteen weakenings measured with the
/// calibration build of 0.3.0 on 2026-12-02 (`docs/TESTING.md`,
/// "Calibration of `UCI_Elo` (0.3.0)"), their ratings on the scale of
/// Ladder Baseline 3, rounded to tens.
///
/// The points are grouped by depth, the depths in rising order, and within
/// a depth sorted by rating, with the misjudgement falling as the rating
/// rises. The groups touch or overlap: a deeper search with much
/// misjudgement rates level with or below a shallower one with little
/// (five plies and 40 centipawns level with four plies and 10, six plies
/// and 30 below five plies and 5). [`Weakening::for_elo`] gives a rating
/// to the deepest group whose measured range holds it.
///
/// Between 1,020 (the last point of two plies) and 1,090 (the first of
/// three) no group's range holds a rating, so 1,021 to 1,089 play as
/// 1,020; between 1,330 (the last of three) and 1,340 (the first of four),
/// 1,331 to 1,339 play as 1,330: weak for the number, never stronger than
/// a higher one.
///
/// **Provisional:** measured for one build of the search, with the
/// hand-crafted evaluation. With a network (`UseNNUE` on, the default
/// since 2026-12-05) the same weakenings play above these ratings, until
/// the calibration is made again (known issue KI-8 in `docs/ROADMAP.md`).
const CALIBRATION: [Point; 13] = [
    Point {
        elo: 730,
        depth: 2,
        noise: 300,
    },
    Point {
        elo: 820,
        depth: 2,
        noise: 230,
    },
    Point {
        elo: 920,
        depth: 2,
        noise: 171,
    },
    Point {
        elo: 1020,
        depth: 2,
        noise: 112,
    },
    Point {
        elo: 1090,
        depth: 3,
        noise: 151,
    },
    Point {
        elo: 1180,
        depth: 3,
        noise: 90,
    },
    Point {
        elo: 1330,
        depth: 3,
        noise: 20,
    },
    Point {
        elo: 1340,
        depth: 4,
        noise: 60,
    },
    Point {
        elo: 1500,
        depth: 4,
        noise: 10,
    },
    Point {
        elo: 1500,
        depth: 5,
        noise: 40,
    },
    Point {
        elo: 1630,
        depth: 5,
        noise: 5,
    },
    Point {
        elo: 1590,
        depth: 6,
        noise: 30,
    },
    Point {
        elo: 1690,
        depth: 6,
        noise: 5,
    },
];

/// How much to weaken play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weakening {
    /// How many plies to look ahead, at least 1.
    pub depth: u32,
    /// The largest error, in centipawns, made in judging a move. Errors are
    /// spread between minus and plus this, small ones being more likely.
    pub noise: Score,
}

impl Weakening {
    /// The weakening for a target rating, which is clamped to
    /// [`ELO_MIN`]`..=`[`ELO_MAX`].
    ///
    /// The rating is on the scale of the reference ladder (see
    /// `docs/UCI.md`, "Limited strength"). It gets the depth of the
    /// deepest group of the calibration whose measured range holds it, and
    /// a misjudgement interpolated in a straight line between the two
    /// points of that group around it, rounded towards the weaker. A
    /// rating that is itself a point of that group gets the point's
    /// weakening. A rating in no group's range gets the weakening of the
    /// nearest point below it.
    ///
    /// **Provisional:** see the calibration's own notes.
    #[must_use]
    pub const fn for_elo(elo: u32) -> Weakening {
        let elo = if elo < ELO_MIN {
            ELO_MIN
        } else if elo > ELO_MAX {
            ELO_MAX
        } else {
            elo
        };
        // The deepest group first: two neighbouring points of one depth
        // with the rating between them.
        let mut index = CALIBRATION.len() - 1;
        while index > 0 {
            let low = &CALIBRATION[index - 1];
            let high = &CALIBRATION[index];
            if low.depth == high.depth && low.elo <= elo && elo <= high.elo {
                // The misjudgement falls as the rating rises, so dividing
                // a negative change rounds it towards zero: towards more
                // noise.
                let along = (elo - low.elo) as Score;
                let span = (high.elo - low.elo) as Score;
                return Weakening {
                    depth: low.depth,
                    noise: low.noise + (high.noise - low.noise) * along / span,
                };
            }
            index -= 1;
        }
        // In no group's range: the nearest point below, which is the last
        // of its group.
        let mut below = &CALIBRATION[0];
        let mut index = 1;
        while index < CALIBRATION.len() {
            let point = &CALIBRATION[index];
            if point.elo <= elo && point.elo >= below.elo {
                below = point;
            }
            index += 1;
        }
        Weakening {
            depth: below.depth,
            noise: below.noise,
        }
    }
}

/// What a weakened search chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weakened {
    /// The move chosen, its true (not misjudged) score, and a one-move
    /// line. `best_move` is `None` only when there is no legal move. If the
    /// first pass was cut short before it scored any move, the score is the
    /// static evaluation of the position.
    pub outcome: Outcome,
    /// Positions visited, over all the root moves and all the passes.
    pub nodes: u64,
    /// How many plies the scores the choice was made from look ahead: the
    /// weakening's depth, or less if the limits cut the work short.
    pub depth: u32,
}

/// Chooses a move for `pos` at reduced strength.
///
/// `history` holds the hashes of the positions the game went through
/// before `pos`, as for [`Search::with_history`].
///
/// The work is done in passes, like iterative deepening: every root move is
/// scored one ply deep, then every root move two plies deep, and so on up
/// to `weakening.depth`. The choice is made from the **last pass that
/// finished**, so every move has been looked at to the same depth whatever
/// the clock did. The first pass follows the rule of the ordinary search's
/// first depth: the node limit does not apply to it, and `stop` and the
/// deadline are looked at only once per 65,536 nodes
/// (`FIRST_DEPTH_CHECK_INTERVAL`), within each move's search and between
/// moves, so an ordinary first pass always completes and only a very long
/// one is cut short. When it is, the choice is made among the moves it scored, or, if it scored
/// none, is the move the ordinary search tries first (the best capture),
/// with the static evaluation of the position as its score; either way
/// `depth` is 0, since not every move was looked at. `limits` (node limit
/// and deadline, shared by all moves and passes; the depth limit is
/// ignored) and `stop` apply in full to the later passes. `deadline`, if
/// given, is a deadline another thread may set while the passes run (UCI
/// `ponderhit`); the earlier of it and the limits' deadline applies.
///
/// One error is drawn per root move before any searching, in move order,
/// so the random errors are a function of the position and the generator's
/// state alone. Which pass they are applied to depends on the limits;
/// with a depth or node limit that is reproducible, with a clock it
/// is not.
#[allow(clippy::too_many_arguments)]
pub fn weakened_move(
    pos: &Position,
    history: &[u64],
    evaluator: &dyn Evaluator,
    weakening: Weakening,
    limits: Limits,
    stop: &AtomicBool,
    deadline: Option<&DeadlineCell>,
    rng: &mut Rng,
) -> Weakened {
    let moves = legal_moves(pos);
    if moves.is_empty() {
        let score = if pos.in_check() { mated_in(0) } else { DRAW };
        return Weakened {
            outcome: Outcome {
                score,
                best_move: None,
                pv: Vec::new(),
            },
            nodes: 0,
            depth: 0,
        };
    }
    let errors: Vec<Score> = moves.iter().map(|_| error(weakening.noise, rng)).collect();

    let mut keys = history.to_vec();
    keys.push(pos.hash());
    let mut nodes = 0;
    let mut scores: Vec<Score> = Vec::new();
    let mut reached = 0;
    for depth in 1..=weakening.depth.max(1) {
        let mut pass = Vec::with_capacity(moves.len());
        for &mv in &moves {
            let mut next = pos.clone();
            let _undo = next.make_move(mv);
            let budget = Limits {
                depth: None,
                nodes: limits.nodes.map(|limit| limit.saturating_sub(nodes)),
                deadline: limits.deadline,
                mate: None,
            };
            let mut search = Search::new(evaluator)
                .with_history(&keys)
                .with_limits(budget)
                .with_stop_flag(stop);
            if let Some(cell) = deadline {
                search = search.with_deadline_cell(cell);
            }
            if depth == 1 {
                search = search.with_first_depth_rule();
            }
            let score = -search.reply_value(&next, depth - 1);
            let before = nodes;
            nodes += search.nodes();
            if search.was_stopped() {
                break;
            }
            pass.push(score);
            // Each move's search looks at the clock only within itself;
            // across the first pass it is looked at as often as within the
            // ordinary first depth: whenever the count passes a multiple
            // of the interval.
            if depth == 1
                && pass.len() < moves.len()
                && before / FIRST_DEPTH_CHECK_INTERVAL != nodes / FIRST_DEPTH_CHECK_INTERVAL
                && (stop.load(Ordering::Relaxed)
                    || earlier_deadline(limits.deadline, deadline)
                        .is_some_and(|at| Instant::now() >= at))
            {
                break;
            }
        }
        if depth == 1 && pass.len() < moves.len() {
            // A very long first pass cut short: the choice is made among
            // the moves it scored, and there is no pass after it.
            scores = pass;
            break;
        }
        if pass.len() < moves.len() {
            // Cut short: this pass is thrown away, like an interrupted
            // iteration, and the choice is made from the one before.
            break;
        }
        scores = pass;
        reached = depth;
    }

    // The move that looks best once each score is misjudged; the first of
    // equals. Forced mates are judged exactly: a weakened player may miss
    // the best quiet move, but it still takes a mate it has seen and still
    // knows when it is being mated.
    let seen = |index: usize| {
        let score = scores[index];
        if is_mate_score(score) {
            score
        } else {
            score.saturating_add(errors[index])
        }
    };
    if scores.is_empty() {
        // The first pass was cut short in its first move: the move the
        // ordinary search would try first (the best capture), as the
        // ordinary search plays when its first root move is cut short.
        let first = table_move_first(pos, &pseudo_legal_moves(pos), None, Killers::NONE)
            .iter()
            .copied()
            .find(|mv| moves.contains(mv))
            .unwrap_or(moves[0]);
        return Weakened {
            outcome: Outcome {
                score: evaluator.evaluate(pos),
                best_move: Some(first),
                pv: vec![first],
            },
            nodes,
            depth: 0,
        };
    }
    let mut chosen = 0;
    for index in 1..scores.len() {
        if seen(index) > seen(chosen) {
            chosen = index;
        }
    }
    Weakened {
        outcome: Outcome {
            score: scores[chosen],
            best_move: Some(moves[chosen]),
            pv: vec![moves[chosen]],
        },
        nodes,
        depth: reached,
    }
}

/// One error in judging a move: between `-noise` and `+noise`, the sum of
/// two uniform draws, so that small errors are the common ones.
fn error(noise: Score, rng: &mut Rng) -> Score {
    let noise = noise.max(0);
    let span = noise as u64 + 1;
    (rng.next_below(span) + rng.next_below(span)) as Score - noise
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::HandCrafted;
    use crate::rng::DEFAULT_SEED;
    use crate::search::mate_in;

    const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
    const ROOK_ENDGAME: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";

    fn fen(text: &str) -> Position {
        Position::from_fen(text).unwrap()
    }

    fn choose(text: &str, weakening: Weakening, case: u32) -> Weakened {
        let stop = AtomicBool::new(false);
        let mut rng = crate::rng::test_stream(u64::from(case));
        weakened_move(
            &fen(text),
            &[],
            &HandCrafted,
            weakening,
            Limits::NONE,
            &stop,
            None,
            &mut rng,
        )
    }

    const fn exact(depth: u32) -> Weakening {
        Weakening { depth, noise: 0 }
    }

    /// Without noise, scoring the root moves one by one finds exactly what
    /// the ordinary search finds at the same depth: the same move and the
    /// same score.
    #[test]
    fn without_noise_it_is_the_ordinary_search() {
        for (text, depth) in [
            (crate::board::START_FEN, 3),
            (KIWIPETE, 2),
            (ROOK_ENDGAME, 3),
            ("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", 2),
            // Mates, for and against the side to move.
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 4),
            // The fifty-move rule: the mate is too late with the clock at
            // 98, and just in time at 97.
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 98 80", 4),
            ("7k/8/8/8/8/8/R7/1R4K1 w - - 97 80", 4),
            // Every move here reaches the hundredth ply; Black's pawn could
            // reset the clock afterwards, but the game is already drawn.
            ("7k/7p/8/8/8/8/8/K7 w - - 99 80", 2),
            // Mate on the hundredth ply still counts.
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 99 80", 2),
            ("7k/1R6/8/8/8/8/R7/6K1 b - - 0 1", 3),
            ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 2),
        ] {
            let plain = Search::new(&HandCrafted).fixed_depth(&fen(text), depth);
            let weak = choose(text, exact(depth), DEFAULT_SEED);
            assert_eq!(weak.outcome.score, plain.score, "{text}");
            assert_eq!(weak.outcome.best_move, plain.best_move, "{text}");
            assert_eq!(weak.outcome.pv, [plain.best_move.unwrap()]);
            assert_eq!(weak.depth, depth);
        }
        // The two fifty-move cases really differ: a draw and a mate.
        let late = choose("7k/8/8/8/8/8/R7/1R4K1 w - - 98 80", exact(4), 1);
        assert_eq!(late.outcome.score, DRAW);
        let in_time = choose("7k/8/8/8/8/8/R7/1R4K1 w - - 97 80", exact(4), 1);
        assert_eq!(in_time.outcome.score, mate_in(3));
    }

    #[test]
    fn the_same_seed_gives_the_same_move() {
        let noisy = Weakening {
            depth: 2,
            noise: 200,
        };
        for seed in [0, 1, DEFAULT_SEED] {
            assert_eq!(
                choose(crate::board::START_FEN, noisy, seed),
                choose(crate::board::START_FEN, noisy, seed)
            );
        }
    }

    /// With noise the choice varies from seed to seed, which is the point.
    #[test]
    fn noise_varies_the_choice() {
        let noisy = Weakening {
            depth: 2,
            noise: 200,
        };
        let mut seen = Vec::new();
        for seed in 0..40 {
            let mv = choose(crate::board::START_FEN, noisy, seed)
                .outcome
                .best_move
                .unwrap();
            if !seen.contains(&mv) {
                seen.push(mv);
            }
        }
        assert!(seen.len() >= 5, "only {seen:?}");
        // Every one of them is a legal move.
        let legal = legal_moves(&Position::startpos());
        assert!(seen.iter().all(|mv| legal.contains(mv)));
    }

    /// The error is bounded, so a mistake larger than twice the noise is
    /// never made: with 100 centipawns of noise the hanging queen is always
    /// taken, and the reported score is the true one, not the misjudged one.
    #[test]
    fn mistakes_stay_within_the_noise() {
        let text = "4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1";
        let plain = Search::new(&HandCrafted).fixed_depth(&fen(text), 2);
        let noisy = Weakening {
            depth: 2,
            noise: 100,
        };
        for seed in 0..60 {
            let weak = choose(text, noisy, seed);
            assert_eq!(weak.outcome.best_move.unwrap().to_string(), "d1d5");
            assert_eq!(weak.outcome.score, plain.score);
        }
    }

    #[test]
    fn a_mate_is_never_misjudged() {
        let huge = Weakening {
            depth: 2,
            noise: 30_000,
        };
        for seed in 0..40 {
            // Mate in one is played whatever the noise.
            let weak = choose("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", huge, seed);
            assert_eq!(weak.outcome.best_move.unwrap().to_string(), "a1a8");
            assert_eq!(weak.outcome.score, mate_in(1));
        }
    }

    #[test]
    fn errors_are_bounded_and_centred() {
        let mut rng = Rng::default();
        let draws: Vec<Score> = (0..20_000).map(|_| error(50, &mut rng)).collect();
        assert_eq!(draws.iter().min(), Some(&-50));
        assert_eq!(draws.iter().max(), Some(&50));
        let mean = draws.iter().sum::<Score>() / draws.len() as Score;
        assert!(mean.abs() <= 1, "{mean}");
        // Small errors are the common ones: more than half lie within half
        // the range (a triangular spread puts three quarters there).
        let small = draws.iter().filter(|draw| draw.abs() <= 25).count();
        assert!(small > draws.len() * 7 / 10, "{small}");
        // No noise, no error.
        assert!((0..100).all(|_| error(0, &mut rng) == 0));
    }

    /// The numbers drawn do not depend on what the search finds: whether
    /// the position holds a mate in one or nothing at all, the generator
    /// ends exactly one error per legal move further on.
    #[test]
    fn the_generator_advances_once_per_root_move() {
        let noisy = Weakening {
            depth: 2,
            noise: 500,
        };
        let stop = AtomicBool::new(false);
        for text in [
            "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1",
            "6k1/5ppp/8/8/8/8/8/R4K2 w - - 0 1",
            crate::board::START_FEN,
            KIWIPETE,
        ] {
            let pos = fen(text);
            let mut rng = crate::rng::test_stream(7);
            weakened_move(
                &pos,
                &[],
                &HandCrafted,
                noisy,
                Limits::NONE,
                &stop,
                None,
                &mut rng,
            );
            let mut expected = crate::rng::test_stream(7);
            for _ in 0..legal_moves(&pos).len() {
                error(500, &mut expected);
            }
            assert_eq!(rng, expected, "{text}");
        }
    }

    #[test]
    fn no_legal_move() {
        let mated = choose("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1", exact(2), 1);
        assert_eq!(
            (mated.outcome.score, mated.outcome.best_move),
            (mated_in(0), None)
        );
        let stalemate = choose("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", exact(2), 1);
        assert_eq!(
            (stalemate.outcome.score, stalemate.outcome.best_move),
            (DRAW, None)
        );
    }

    /// A queen down, Black can repeat a position from the game. The moves
    /// are scored one by one, so the draw has to be recognised for the
    /// position right after the move.
    #[test]
    fn the_game_history_is_used() {
        let mut pos = fen("7k/8/8/8/8/2K5/8/1Q6 w - - 10 30");
        let mut history = Vec::new();
        for text in ["b1c1", "h8g8", "c1b1"] {
            history.push(pos.hash());
            let mv = pos.parse_move(text).unwrap();
            let _undo = pos.make_move(mv);
        }
        let stop = AtomicBool::new(false);
        let mut rng = Rng::default();
        let weak = weakened_move(
            &pos,
            &history,
            &HandCrafted,
            exact(2),
            Limits::NONE,
            &stop,
            None,
            &mut rng,
        );
        assert_eq!(weak.outcome.score, DRAW);
        assert_eq!(weak.outcome.best_move.unwrap().to_string(), "g8h8");
    }

    /// Black's queen on g5 can be taken for nothing by the bishop on d2.
    const HANGING_QUEEN: &str =
        "r3k2r/p1pp1pb1/bn2pnp1/3PN1q1/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

    fn limited(
        text: &str,
        weakening: Weakening,
        limits: Limits,
        stopped: bool,
        case: u32,
    ) -> Weakened {
        let stop = AtomicBool::new(stopped);
        let mut rng = crate::rng::test_stream(u64::from(case));
        weakened_move(
            &fen(text),
            &[],
            &HandCrafted,
            weakening,
            limits,
            &stop,
            None,
            &mut rng,
        )
    }

    /// Where the first pass is very long (nine queens a side, every move
    /// ending in a long quiescence search: over two minutes in all), `stop`
    /// and a passed deadline end it at the first look, 65,536 positions
    /// in, inside its first move: nothing was scored, so the move is the
    /// one the ordinary search tries first, with the static evaluation and
    /// no depth to report (known issue KI-10 was that the first pass always
    /// completed).
    #[test]
    fn a_very_long_first_pass_can_be_stopped() {
        let queens = "qqqqkqqq/qq6/8/8/8/8/QQ6/QQQQKQQQ w - - 0 1";
        let weakening = Weakening {
            depth: 3,
            noise: 100,
        };
        let by_flag = limited(queens, weakening, Limits::NONE, true, 1);
        let by_clock = limited(queens, weakening, Limits::until(Instant::now()), false, 1);
        for cut in [by_flag, by_clock] {
            assert_eq!(cut.depth, 0, "{cut:?}");
            assert!(cut.nodes >= FIRST_DEPTH_CHECK_INTERVAL, "{cut:?}");
            assert!(cut.nodes <= 2 * FIRST_DEPTH_CHECK_INTERVAL, "{cut:?}");
            let best = cut.outcome.best_move.unwrap();
            assert!(legal_moves(&fen(queens)).contains(&best));
            assert_eq!(cut.outcome.pv, [best]);
            // Here even the first move generated is too long, so nothing
            // was scored: the move played is the one the ordinary search
            // tries first, a capture, not the first generated (a king move).
            let pos = fen(queens);
            let ordered = table_move_first(&pos, &pseudo_legal_moves(&pos), None, Killers::NONE);
            assert_eq!(cut.nodes, FIRST_DEPTH_CHECK_INTERVAL);
            assert_eq!(
                Some(best),
                ordered
                    .iter()
                    .copied()
                    .find(|mv| legal_moves(&pos).contains(mv))
            );
            assert_eq!(cut.outcome.score, HandCrafted.evaluate(&pos));
            assert_ne!(best, legal_moves(&pos)[0]);
        }
    }

    /// Five queens a side: 73 moves, each scored one ply deep in under
    /// 65,536 positions, over 100,000 in all.
    const FIVE_QUEENS: &str = "qq2k1qq/q7/8/8/8/8/Q7/QQ2K1QQ w - - 0 1";

    /// Where the first pass is long but each of its moves is short, `stop`
    /// and a passed deadline end it between moves, after the move that
    /// takes the count past 65,536 positions: the choice is the one the
    /// noise makes among the moves scored so far, with that move's score,
    /// and no depth is reported.
    #[test]
    fn a_long_first_pass_of_short_moves_is_cut_between_moves() {
        let pos = fen(FIVE_QUEENS);
        let moves = legal_moves(&pos);
        let keys = [pos.hash()];
        // The moves the first pass scores before its first look, as each
        // move's own search finds them.
        let mut scores = Vec::new();
        let mut spent = 0;
        for &mv in &moves {
            let mut next = pos.clone();
            let _undo = next.make_move(mv);
            let mut search = Search::new(&HandCrafted).with_history(&keys);
            scores.push(-search.reply_value(&next, 0));
            assert!(search.nodes() < FIRST_DEPTH_CHECK_INTERVAL);
            spent += search.nodes();
            if spent >= FIRST_DEPTH_CHECK_INTERVAL {
                break;
            }
        }
        assert!(spent >= FIRST_DEPTH_CHECK_INTERVAL, "the pass is long");
        assert!(scores.len() > 1 && scores.len() < moves.len());

        let weakening = Weakening {
            depth: 3,
            noise: 100,
        };
        let mut choices = Vec::new();
        for seed in 0..8 {
            // The same errors as the engine draws: one per root move, in
            // move order, before any searching.
            let mut rng = crate::rng::test_stream(u64::from(seed));
            let errors: Vec<Score> = moves
                .iter()
                .map(|_| error(weakening.noise, &mut rng))
                .collect();
            let seen = |index: usize| {
                if is_mate_score(scores[index]) {
                    scores[index]
                } else {
                    scores[index] + errors[index]
                }
            };
            let expected = (1..scores.len()).fold(0, |best, index| {
                if seen(index) > seen(best) {
                    index
                } else {
                    best
                }
            });
            choices.push(expected);

            let by_flag = limited(FIVE_QUEENS, weakening, Limits::NONE, true, seed);
            let late = Limits::until(Instant::now());
            let by_clock = limited(FIVE_QUEENS, weakening, late, false, seed);
            for cut in [by_flag, by_clock] {
                assert_eq!(cut.depth, 0, "{cut:?}");
                assert_eq!(cut.nodes, spent, "cut right after the look");
                assert_eq!(cut.outcome.best_move, Some(moves[expected]), "{seed}");
                assert_eq!(cut.outcome.pv, [moves[expected]]);
                assert_eq!(cut.outcome.score, scores[expected], "a searched score");
            }
        }
        // The noise matters: not every seed picks the same move.
        choices.dedup();
        assert!(choices.len() > 1, "{choices:?}");
    }

    /// However little time there is, every move has been looked at: with
    /// the deadline already passed, or told to stop before it began, the
    /// engine still takes the hanging queen, and the choice is exactly the
    /// one-ply choice for the same seed. It does not fall back on whichever
    /// move happens to be generated first.
    #[test]
    fn out_of_time_it_still_looks_at_every_move() {
        let noisy = Weakening {
            depth: 3,
            noise: 100,
        };
        let one_ply = Weakening {
            depth: 1,
            noise: 100,
        };
        let first_generated = legal_moves(&fen(HANGING_QUEEN))[0];
        for seed in 0..25 {
            let reference = limited(HANGING_QUEEN, one_ply, Limits::NONE, false, seed);
            assert_eq!(reference.depth, 1);
            assert_eq!(reference.outcome.best_move.unwrap().to_string(), "d2g5");
            assert!(reference.outcome.score > 500, "a real score, not a guess");
            assert_ne!(reference.outcome.best_move, Some(first_generated));

            let late = limited(
                HANGING_QUEEN,
                noisy,
                Limits::until(std::time::Instant::now()),
                false,
                seed,
            );
            assert_eq!(late.outcome, reference.outcome, "seed {seed}");
            assert_eq!(late.depth, 1);
            let stopped = limited(HANGING_QUEEN, noisy, Limits::NONE, true, seed);
            assert_eq!(stopped.outcome, reference.outcome, "seed {seed}");
        }
    }

    /// A passed deadline in the cell (`ponderhit` with no time left) cuts
    /// the passes as one in the limits does: the choice is the one-ply
    /// choice for the same seed.
    #[test]
    fn a_passed_deadline_in_the_cell_cuts_the_passes() {
        let noisy = Weakening {
            depth: 3,
            noise: 100,
        };
        let one_ply = Weakening {
            depth: 1,
            noise: 100,
        };
        let cell = DeadlineCell::new();
        cell.set(Some(Instant::now()));
        for seed in 0..5 {
            let reference = limited(HANGING_QUEEN, one_ply, Limits::NONE, false, seed);
            let stop = AtomicBool::new(false);
            let mut rng = crate::rng::test_stream(u64::from(seed));
            let late = weakened_move(
                &fen(HANGING_QUEEN),
                &[],
                &HandCrafted,
                noisy,
                Limits::NONE,
                &stop,
                Some(&cell),
                &mut rng,
            );
            assert_eq!(late.outcome, reference.outcome, "seed {seed}");
            assert_eq!(late.depth, 1);
        }
    }

    /// A pass that the limits cut short is thrown away whole: the answer is
    /// the one the previous pass gives for the same seed, never a mixture
    /// of moves looked at to different depths.
    #[test]
    fn an_interrupted_pass_is_discarded() {
        let noisy = |depth| Weakening { depth, noise: 60 };
        for seed in 0..10 {
            let two = limited(ROOK_ENDGAME, noisy(2), Limits::NONE, false, seed);
            let three = limited(ROOK_ENDGAME, noisy(3), Limits::NONE, false, seed);
            assert_eq!((two.depth, three.depth), (2, 3));
            // A limit that falls in the middle of the third pass, after
            // several of its moves have been scored and before the rest.
            let halfway = two.nodes + (three.nodes - two.nodes) / 2;
            let cut = limited(ROOK_ENDGAME, noisy(3), Limits::nodes(halfway), false, seed);
            assert_eq!(cut.depth, 2, "seed {seed}");
            assert_eq!(cut.outcome, two.outcome, "seed {seed}");
            assert_eq!(cut.nodes, halfway, "the third pass ran up to the limit");
        }
        // The two depths do not always agree, or the test would show
        // nothing: for some seed the full third pass chooses differently.
        assert!((0..10).any(|seed| {
            let two = limited(ROOK_ENDGAME, noisy(2), Limits::NONE, false, seed);
            let three = limited(ROOK_ENDGAME, noisy(3), Limits::NONE, false, seed);
            two.outcome != three.outcome
        }));
        // A node limit smaller than the first pass does not stop the first
        // pass, and nothing after it is begun.
        let one = limited(KIWIPETE, noisy(1), Limits::NONE, false, 3);
        let tiny = limited(KIWIPETE, noisy(3), Limits::nodes(1), false, 3);
        assert_eq!((tiny.depth, &tiny.outcome), (1, &one.outcome));
        assert_eq!(tiny.nodes, one.nodes);
    }

    /// The settings measured in the calibration, as (rating, depth,
    /// noise): written out here rather than read from the table, so that a
    /// change to the table has to change this test too.
    const MEASURED: [(u32, u32, Score); 13] = [
        (730, 2, 300),
        (820, 2, 230),
        (920, 2, 171),
        (1020, 2, 112),
        (1090, 3, 151),
        (1180, 3, 90),
        (1330, 3, 20),
        (1340, 4, 60),
        (1500, 4, 10),
        (1500, 5, 40),
        (1630, 5, 5),
        (1590, 6, 30),
        (1690, 6, 5),
    ];

    #[test]
    fn the_table_is_the_measured_settings_in_groups_by_depth() {
        assert_eq!(CALIBRATION.len(), MEASURED.len());
        for (point, (elo, depth, noise)) in CALIBRATION.iter().zip(MEASURED) {
            assert_eq!((point.elo, point.depth, point.noise), (elo, depth, noise));
        }
        for pair in CALIBRATION.windows(2) {
            assert!(pair[1].depth >= pair[0].depth, "depths rise");
            if pair[1].depth == pair[0].depth {
                assert!(pair[1].elo > pair[0].elo, "ratings rise within a depth");
                assert!(pair[1].noise < pair[0].noise, "and the noise falls");
            }
        }
        // The ends of the range are the first and the last point.
        assert_eq!(CALIBRATION.iter().map(|p| p.elo).min(), Some(ELO_MIN));
        assert_eq!(CALIBRATION.iter().map(|p| p.elo).max(), Some(ELO_MAX));
    }

    #[test]
    fn the_measured_ratings_get_the_measured_weakenings() {
        // The strongest point of four and of five plies lies on or inside
        // the range of the next depth, which takes that rating.
        const TAKEN_OVER: [(u32, u32); 2] = [(1500, 4), (1630, 5)];
        for (elo, depth, noise) in MEASURED {
            if TAKEN_OVER.contains(&(elo, depth)) {
                continue;
            }
            assert_eq!(Weakening::for_elo(elo), Weakening { depth, noise }, "{elo}");
        }
        // 1,500 is the first point of five plies (40).
        assert_eq!(
            Weakening::for_elo(1500),
            Weakening {
                depth: 5,
                noise: 40
            }
        );
        // 40 of the 100 points from 1,590 (30) to 1,690 (5): 20.
        assert_eq!(
            Weakening::for_elo(1630),
            Weakening {
                depth: 6,
                noise: 20
            }
        );
        assert_eq!(ELO_MIN, 730);
        assert_eq!(ELO_MAX, 1690);
        assert_eq!(ELO_DEFAULT, 1100);
        // 10 of the 90 points from 1,090 (151) to 1,180 (90): 144.22,
        // rounded towards more noise.
        assert_eq!(
            Weakening::for_elo(ELO_DEFAULT),
            Weakening {
                depth: 3,
                noise: 145
            }
        );
        // Out of range is clamped.
        assert_eq!(Weakening::for_elo(0), Weakening::for_elo(ELO_MIN));
        assert_eq!(Weakening::for_elo(400), Weakening::for_elo(ELO_MIN));
        assert_eq!(Weakening::for_elo(9_999), Weakening::for_elo(ELO_MAX));
    }

    #[test]
    fn between_the_points_the_misjudgement_is_interpolated() {
        // Halfway from 1,590 (30) to 1,690 (5): 17.5, rounded towards more
        // noise.
        assert_eq!(
            Weakening::for_elo(1640),
            Weakening {
                depth: 6,
                noise: 18
            }
        );
        // 7 of the 100 points from 820 (230) to 920 (171): 225.87,
        // rounded towards more noise.
        assert_eq!(
            Weakening::for_elo(827),
            Weakening {
                depth: 2,
                noise: 226
            }
        );
        // 75 of the 150 points from 1,180 (90) to 1,330 (20).
        assert_eq!(
            Weakening::for_elo(1255),
            Weakening {
                depth: 3,
                noise: 55
            }
        );
    }

    #[test]
    fn where_ranges_overlap_the_deeper_group_takes_the_rating() {
        // Four plies cover 1,340 to 1,500 and five plies 1,500 to 1,630:
        // up to 1,499 it is four plies (159 of the 160 points from 60 to
        // 10: 10.31, rounded towards more noise), from 1,500 five.
        assert_eq!(
            Weakening::for_elo(1499),
            Weakening {
                depth: 4,
                noise: 11
            }
        );
        assert_eq!(Weakening::for_elo(1500).depth, 5);
        // Five plies and six (1,590 to 1,690): 89 of the 130 points from
        // 40 to 5 is 16.04, rounded towards more noise.
        assert_eq!(
            Weakening::for_elo(1589),
            Weakening {
                depth: 5,
                noise: 17
            }
        );
        assert_eq!(Weakening::for_elo(1590).depth, 6);
    }

    #[test]
    fn in_a_gap_between_groups_the_point_below_holds() {
        // No group's range holds the ratings between 1,020 and 1,090, or
        // between 1,330 and 1,340, so they play as the point below rather
        // than as anything unmeasured.
        for elo in 1021..1090 {
            assert_eq!(
                Weakening::for_elo(elo),
                Weakening {
                    depth: 2,
                    noise: 112
                },
                "{elo}"
            );
        }
        for elo in 1331..1340 {
            assert_eq!(
                Weakening::for_elo(elo),
                Weakening {
                    depth: 3,
                    noise: 20
                },
                "{elo}"
            );
        }
        assert_eq!(Weakening::for_elo(1340).depth, 4);
    }

    #[test]
    fn a_higher_rating_never_plays_weaker() {
        // Deeper, or as deep with no more misjudgement. The noise rises
        // at each step to a deeper group (from 112 at 1,089 to 151 at
        // 1,090, from 20 at 1,339 to 60 at 1,340, and so on). The deeper
        // side of each step is a measured setting; the shallower side is
        // a measured one too (1,089 plays as 1,020, 1,339 as 1,330) or
        // lies between two measured ones of its depth, below the deeper
        // setting's rating.
        let mut previous = Weakening::for_elo(ELO_MIN);
        for elo in ELO_MIN..=ELO_MAX {
            let now = Weakening::for_elo(elo);
            assert!(now.depth >= previous.depth, "{elo}");
            if now.depth == previous.depth {
                assert!(now.noise <= previous.noise, "{elo}");
            }
            assert!(now.depth >= 2 && now.noise > 0, "{elo}");
            previous = now;
        }
    }
}
