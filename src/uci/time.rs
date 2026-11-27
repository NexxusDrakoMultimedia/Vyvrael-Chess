// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Time management: from what `go` says about the clock to how long the
//! search may think about this move.
//!
//! The scheme is deliberately plain. It gives every move an equal share of
//! the time left plus most of the increment, and never promises more than
//! is on the clock less the overhead: once the clock is within the overhead
//! it plans no time at all, and the move comes from the first search depth.
//! Smarter schemes (stopping early when the best move is stable, thinking
//! longer when the score drops) change how strongly the engine plays, so
//! each needs an SPRT; none is built yet (see "Ideas for later" in
//! `docs/ROADMAP.md`).

use std::time::{Duration, Instant};

use super::GoParams;
use crate::board::Color;
use crate::search::Limits;

/// When the GUI does not say how many moves remain to the next time
/// control, the remaining time is spread over this many.
pub const MOVES_ASSUMED: u64 = 30;

/// How long to think about this move, or `None` when `go` set no clock and
/// no move time (the search then runs to its depth or node limit, or until
/// `stop`).
///
/// `overhead` is the time kept back on every move for what the engine
/// cannot measure: the GUI's own delay, the network, the operating system,
/// and the search noticing its deadline only every thousand positions. It
/// is the UCI option `Move Overhead`.
///
/// - `movetime` is used as given, less the overhead.
/// - With a clock, the overhead comes off first: it is a reserve that is
///   never shared out. The share is `(remaining - overhead) / moves + 3/4
///   increment`, where `moves` is `movestogo` or [`MOVES_ASSUMED`], capped
///   at the clock less the overhead, so the engine cannot plan to lose on
///   time.
/// - That can come to no time at all: with a clock at or below the
///   overhead, or so little above it that a share rounds down to nothing.
///   The search still searches at least its first root move, and nearly
///   always its whole first depth, so there is still a move, found as fast
///   as the engine can, and the reserve is not spent a
///   millisecond at a time (known issue KI-12 was that it was).
/// - A `movetime` at or below the overhead still gets one millisecond.
#[must_use]
pub fn time_for_move(params: &GoParams, side: Color, overhead: Duration) -> Option<Duration> {
    let floor = Duration::from_millis(1);
    if let Some(movetime) = params.movetime {
        let given = Duration::from_millis(movetime);
        return Some(given.saturating_sub(overhead).max(floor));
    }
    let (remaining, increment) = match side {
        Color::White => (params.wtime?, params.winc.unwrap_or(0)),
        Color::Black => (params.btime?, params.binc.unwrap_or(0)),
    };
    let moves = params.movestogo.map_or(MOVES_ASSUMED, u64::from).max(1);
    let on_the_clock = Duration::from_millis(remaining).saturating_sub(overhead);
    let left = u64::try_from(on_the_clock.as_millis()).unwrap_or(u64::MAX);
    let share = (left / moves).saturating_add(increment / 4 * 3);
    Some(Duration::from_millis(share).min(on_the_clock))
}

/// The search limits for a `go` command received at `now` with `side` to
/// move, keeping `overhead` back from any time limit (see
/// [`time_for_move`]).
///
/// `depth` and `nodes` are passed on as they are. `infinite` switches the
/// clock off: only `stop` (or a depth or node limit sent with it) ends the
/// search.
#[must_use]
pub fn limits_for(params: &GoParams, side: Color, now: Instant, overhead: Duration) -> Limits {
    let deadline = if params.infinite {
        None
    } else {
        time_for_move(params, side, overhead).map(|time| now + time)
    };
    Limits {
        depth: params.depth,
        nodes: params.nodes,
        deadline,
        mate: params.mate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    /// The overhead the tests below were written for, which is also the
    /// default of the `Move Overhead` option.
    const OVERHEAD: Duration = ms(30);

    /// [`super::time_for_move`] with the default overhead.
    fn time_for_move(params: &GoParams, side: Color) -> Option<Duration> {
        super::time_for_move(params, side, OVERHEAD)
    }

    /// [`super::limits_for`] with the default overhead.
    fn limits_for(params: &GoParams, side: Color, now: Instant) -> Limits {
        super::limits_for(params, side, now, OVERHEAD)
    }

    fn clock(wtime: u64, btime: u64, winc: u64, binc: u64) -> GoParams {
        GoParams {
            wtime: Some(wtime),
            btime: Some(btime),
            winc: Some(winc),
            binc: Some(binc),
            ..GoParams::default()
        }
    }

    #[test]
    fn no_clock_means_no_time_limit() {
        let none = GoParams::default();
        assert_eq!(time_for_move(&none, Color::White), None);
        let depth_only = GoParams {
            depth: Some(5),
            ..GoParams::default()
        };
        assert_eq!(time_for_move(&depth_only, Color::Black), None);
        // Only the other side's clock was sent: nothing to go on.
        let white_only = GoParams {
            wtime: Some(1_000),
            ..GoParams::default()
        };
        assert_eq!(time_for_move(&white_only, Color::Black), None);
    }

    #[test]
    fn move_time_is_used_less_the_overhead() {
        let go = |movetime| GoParams {
            movetime: Some(movetime),
            ..GoParams::default()
        };
        assert_eq!(time_for_move(&go(1_000), Color::White), Some(ms(970)));
        assert_eq!(time_for_move(&go(1_000), Color::Black), Some(ms(970)));
        // Shorter than the overhead: still a millisecond to find a move.
        assert_eq!(time_for_move(&go(10), Color::White), Some(ms(1)));
        assert_eq!(time_for_move(&go(0), Color::White), Some(ms(1)));
        // It takes precedence over a clock sent with it.
        let both = GoParams {
            movetime: Some(500),
            ..clock(60_000, 60_000, 0, 0)
        };
        assert_eq!(time_for_move(&both, Color::White), Some(ms(470)));
    }

    /// Sudden death: clocks and no increments at all, which is how many
    /// GUIs send a game without increment.
    #[test]
    fn a_clock_without_increments() {
        let go = GoParams {
            wtime: Some(60_000),
            btime: Some(30_000),
            ..GoParams::default()
        };
        // A thirtieth of the clock less the overhead of 30 ms.
        assert_eq!(time_for_move(&go, Color::White), Some(ms(1_999)));
        assert_eq!(time_for_move(&go, Color::Black), Some(ms(999)));
        // The increment of the other side is not borrowed.
        let lopsided = GoParams {
            winc: Some(9_000),
            ..go
        };
        assert_eq!(time_for_move(&lopsided, Color::Black), Some(ms(999)));
    }

    #[test]
    fn each_side_uses_its_own_clock() {
        let go = clock(300_000, 60_000, 2_000, 1_000);
        // (300 s - 30 ms) / 30 + 3/4 of 2 s.
        assert_eq!(time_for_move(&go, Color::White), Some(ms(11_499)));
        // (60 s - 30 ms) / 30 + 3/4 of 1 s.
        assert_eq!(time_for_move(&go, Color::Black), Some(ms(2_749)));
    }

    #[test]
    fn moves_to_go_divides_the_time() {
        let go = |movestogo| GoParams {
            movestogo: Some(movestogo),
            ..clock(60_000, 60_000, 0, 0)
        };
        assert_eq!(time_for_move(&go(40), Color::White), Some(ms(1_499)));
        assert_eq!(time_for_move(&go(2), Color::White), Some(ms(29_985)));
        // The last move before the control may use all that is left, less
        // the overhead; a GUI that sends 0 is treated the same way.
        assert_eq!(time_for_move(&go(1), Color::White), Some(ms(59_970)));
        assert_eq!(time_for_move(&go(0), Color::White), Some(ms(59_970)));
    }

    #[test]
    fn never_more_than_is_on_the_clock() {
        // Almost no time but a large increment: the increment is not on the
        // clock yet, so it cannot be spent.
        let go = clock(200, 200, 5_000, 5_000);
        assert_eq!(time_for_move(&go, Color::White), Some(ms(170)));
        // No more than the overhead left, or a fallen flag: no time at all,
        // whatever the increment promises.
        for (remaining, increment) in [(30, 0), (20, 0), (20, 5_000), (0, 0)] {
            let go = clock(remaining, remaining, increment, increment);
            assert_eq!(time_for_move(&go, Color::White), Some(ms(0)), "{go:?}");
            assert_eq!(time_for_move(&go, Color::Black), Some(ms(0)), "{go:?}");
        }
        // So little above the overhead that a thirtieth of it is nothing:
        // no time either, unless an increment claims what there is.
        for remaining in [31, 59] {
            let go = clock(remaining, remaining, 0, 0);
            assert_eq!(time_for_move(&go, Color::White), Some(ms(0)), "{go:?}");
        }
        assert_eq!(
            time_for_move(&clock(31, 31, 5_000, 5_000), Color::White),
            Some(ms(1))
        );
        assert_eq!(
            time_for_move(&clock(60, 60, 0, 0), Color::White),
            Some(ms(1))
        );
        // Whatever the numbers, the plan fits the clock.
        for remaining in [1, 29, 30, 31, 500, 60_000, 3_600_000, u64::MAX / 4] {
            for increment in [0, 100, 30_000, u64::MAX / 4] {
                for movestogo in [None, Some(1), Some(40)] {
                    let go = GoParams {
                        movestogo,
                        ..clock(remaining, remaining, increment, increment)
                    };
                    let time = time_for_move(&go, Color::White).unwrap();
                    let note = format!("{remaining} {increment} {movestogo:?}");
                    assert!(time <= ms(remaining).saturating_sub(OVERHEAD), "{note}");
                    if remaining <= 30 {
                        assert_eq!(time, ms(0), "{note}");
                    }
                }
            }
        }
    }

    /// Plays a game without increment against the plan alone: every move
    /// takes exactly the time planned for it plus `overrun`, which stands
    /// for all that the plan cannot see (the GUI, the first depth, the
    /// clock being read only now and then). Returns the move on which the
    /// flag falls, or `None` if it has not fallen after 10,000 moves.
    fn moves_until_the_flag_falls(start: Duration, overrun: Duration) -> Option<u32> {
        let mut left = start;
        for played in 1..=10_000 {
            let whole = u64::try_from(left.as_millis()).unwrap();
            let go = clock(whole, whole, 0, 0);
            let spent = time_for_move(&go, Color::White).unwrap() + overrun;
            if spent >= left {
                return Some(played);
            }
            left -= spent;
        }
        None
    }

    /// Known issue KI-12 was that with no increment the plan itself ran the
    /// clock out, even if nothing ever took longer than planned: a
    /// thirtieth of what is left brought the clock down to the overhead,
    /// and a floor of a millisecond a move then spent the rest (the flag
    /// fell on move 150 from one second and on move 77 from a tenth).
    #[test]
    fn without_an_increment_the_plan_keeps_the_overhead() {
        // One second a side ("1+0"), and a tenth of a second ("0.1+0").
        assert_eq!(moves_until_the_flag_falls(ms(1_000), ms(0)), None);
        assert_eq!(moves_until_the_flag_falls(ms(100), ms(0)), None);
        // What the plan cannot see still comes off the clock. With half a
        // millisecond a move unaccounted for the reserve lasts far longer
        // than it did (123 and 55 moves at first, 162 and 94 with the
        // overhead only a cap): no plan can make a game without increment
        // last for ever.
        let half = Duration::from_micros(500);
        assert_eq!(moves_until_the_flag_falls(ms(1_000), half), Some(220));
        assert_eq!(moves_until_the_flag_falls(ms(100), half), Some(142));
    }

    /// The overhead is whatever the caller says, not a fixed 30 ms.
    #[test]
    fn the_overhead_is_the_one_given() {
        let movetime = GoParams {
            movetime: Some(1_000),
            ..GoParams::default()
        };
        let last_move = GoParams {
            movestogo: Some(1),
            ..clock(60_000, 60_000, 0, 0)
        };
        for (overhead, of_movetime, of_clock) in [
            (0, 1_000, 60_000),
            (30, 970, 59_970),
            (250, 750, 59_750),
            (1_000, 1, 59_000),
            (5_000, 1, 55_000),
            (60_000, 1, 0),
        ] {
            assert_eq!(
                super::time_for_move(&movetime, Color::White, ms(overhead)),
                Some(ms(of_movetime)),
                "{overhead}"
            );
            assert_eq!(
                super::time_for_move(&last_move, Color::Black, ms(overhead)),
                Some(ms(of_clock)),
                "{overhead}"
            );
        }
        // An ordinary share is a share of the clock less the overhead.
        let go = clock(60_000, 60_000, 0, 0);
        for (overhead, share) in [(0, 2_000), (30, 1_999), (5_000, 1_833)] {
            assert_eq!(
                super::time_for_move(&go, Color::White, ms(overhead)),
                Some(ms(share))
            );
        }
        // The deadline moves with it.
        let now = Instant::now();
        assert_eq!(
            super::limits_for(&movetime, Color::White, now, ms(250)).deadline,
            Some(now + ms(750))
        );
        // Without a clock there is nothing to keep it back from.
        assert_eq!(
            super::time_for_move(&GoParams::default(), Color::White, ms(250)),
            None
        );
    }

    #[test]
    fn limits_combine_the_clock_with_depth_and_nodes() {
        let now = Instant::now();
        let go = GoParams {
            depth: Some(7),
            nodes: Some(1_000),
            ..clock(30_000, 30_000, 0, 0)
        };
        assert_eq!(
            limits_for(&go, Color::White, now),
            Limits {
                depth: Some(7),
                nodes: Some(1_000),
                deadline: Some(now + ms(999)),
                mate: None,
            }
        );
        // A mate to find is passed on, with or without other limits.
        let mate = GoParams {
            mate: Some(3),
            ..GoParams::default()
        };
        assert_eq!(limits_for(&mate, Color::White, now), Limits::mate(3));
        // No clock: no deadline.
        let depth_only = GoParams {
            depth: Some(3),
            ..GoParams::default()
        };
        assert_eq!(limits_for(&depth_only, Color::Black, now), Limits::depth(3));
        assert_eq!(
            limits_for(&GoParams::default(), Color::White, now),
            Limits::NONE
        );
    }

    #[test]
    fn infinite_switches_the_clock_off() {
        let now = Instant::now();
        let go = GoParams {
            infinite: true,
            movetime: Some(100),
            depth: Some(9),
            ..clock(1_000, 1_000, 0, 0)
        };
        assert_eq!(limits_for(&go, Color::White, now), Limits::depth(9));
    }
}
