// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The history heuristic: which quiet moves have been cutting the search
//! off, wherever in the tree they were played.
//!
//! A quiet move that refutes many of the opponent's tries is probably a
//! good move in general in the position being searched: the knight
//! belongs on that outpost in most of the lines. The killer moves
//! remember two such moves per ply; the history table remembers all of
//! them, by the side that moves and the squares moved between, with a
//! number that says how well the move has done. The main search tries the
//! quiet moves that are not killers in the order of that number.
//!
//! **Continuation history** ([`ContinuationHistory`]) keeps the same kind
//! of number for pairs of moves: how well a quiet move has done after a
//! given earlier move, each move known by the piece that made it and its
//! destination square. A move that answers a knight landing on d5 well
//! is likely to answer it well wherever in the tree the knight lands
//! there. The main search adds, to a quiet move's history, its
//! continuation history after the move one ply before (the opponent's
//! last move) and after the move two plies before (its own move before
//! that) ([`QuietScores`]).

use super::Tunables;
use crate::board::{Color, Move, PieceKind, Position};

/// No history value ever leaves `-HISTORY_MAX..=HISTORY_MAX`.
pub(super) const HISTORY_MAX: i32 = 16_384;

/// How much a cutoff at `depth` plies from the horizon counts: more the
/// deeper it is, because a deep cutoff saved a large subtree and came from
/// a search that saw more. At most [`Tunables::bonus_max`].
pub(super) fn bonus(tunables: &Tunables, depth: u32) -> i32 {
    let depth = i32::try_from(depth).unwrap_or(i32::MAX);
    depth
        .saturating_mul(depth)
        .saturating_mul(tunables.bonus_factor())
        .min(tunables.bonus_max())
}

/// How well each quiet move has done in the current search: one number per
/// side to move, origin square and destination square (the "butterfly"
/// table).
///
/// It belongs to one search, through all its iterations, and is emptied
/// when the next begins, as the killer moves are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct History {
    values: Box<[[[i32; 64]; 64]; 2]>,
}

impl History {
    /// A table that knows nothing: every move is worth 0.
    pub(super) fn new() -> History {
        History {
            values: Box::new([[[0; 64]; 64]; 2]),
        }
    }

    /// Forgets everything.
    pub(super) fn clear(&mut self) {
        *self.values = [[[0; 64]; 64]; 2];
    }

    /// How well `mv` has done for `side`: positive for a move that cuts
    /// off, negative for one that was tried before the move that did.
    pub(super) fn value(&self, side: Color, mv: Move) -> i32 {
        self.values[side.index()][mv.from().index()][mv.to().index()]
    }

    /// Notes that `mv` cut off the search for `side`, by `step` (see
    /// [`bonus`]).
    pub(super) fn reward(&mut self, side: Color, mv: Move, step: i32) {
        self.add(side, mv, step);
    }

    /// Notes that `mv` was tried for `side` and did not cut off where a
    /// later quiet move did, by `step`.
    pub(super) fn punish(&mut self, side: Color, mv: Move, step: i32) {
        self.add(side, mv, -step);
    }

    /// Moves the value towards `HISTORY_MAX` (or its negative) by `step`,
    /// less the further it has already gone ("history gravity"): the value
    /// can approach the limit but not pass it, and what was learned long
    /// ago fades as new results come in.
    fn add(&mut self, side: Color, mv: Move, step: i32) {
        let value = &mut self.values[side.index()][mv.from().index()][mv.to().index()];
        *value = moved(*value, step);
    }
}

/// `value` moved towards `HISTORY_MAX` (or its negative) by `step`, less
/// the further it has already gone (see [`History`]).
fn moved(value: i32, step: i32) -> i32 {
    value + step - value * step.abs() / HISTORY_MAX
}

/// How many different [`Continuation`]s there are: a piece of either
/// colour, of any kind, on any square.
const CONTINUATIONS: usize = 2 * PieceKind::COUNT * 64;

/// A move as continuation history knows it: the piece that made it, its
/// colour and kind, and its destination square. Where it came from does
/// not count, and a promotion counts as a pawn move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Continuation(u16);

impl Continuation {
    /// `mv` as a move of `pos`, the position it is played from. `None` if
    /// no piece stands on its origin square, which a move of the position
    /// never has.
    pub(super) fn of(pos: &Position, mv: Move) -> Option<Continuation> {
        let piece = pos.piece_at(mv.from())?;
        let index =
            (piece.color.index() * PieceKind::COUNT + piece.kind.index()) * 64 + mv.to().index();
        // Fewer than `CONTINUATIONS`, 768, so it fits.
        Some(Continuation(index as u16))
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// How well each quiet move has done after each earlier move, both known
/// as [`Continuation`]s: one number per pair, kept like those of
/// [`History`], within `-HISTORY_MAX..=HISTORY_MAX` and with the same
/// gravity.
///
/// One table serves both earlier moves the search looks back to, the one
/// a ply before and the one two plies before. Like the history it belongs
/// to one search, through all its iterations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ContinuationHistory {
    /// `values[earlier * CONTINUATIONS + now]`, 768 by 768 numbers (about
    /// 1.2 MB), allocated on the heap at once: built on the stack first,
    /// as `Box::new` of an array would, they could overflow it. In 16 bits,
    /// which hold `HISTORY_MAX`, so that more of them fit in the
    /// processor's cache; the moves of one position are looked up in the
    /// same two rows of 1.5 kB.
    values: Box<[i16]>,
    /// Whether anything was noted since the table was last empty: a table
    /// nobody wrote to need not be emptied, which weakened play, a search
    /// for every root move, would notice.
    used: bool,
}

// Checked when the crate is compiled: every value fits in 16 bits.
const _: () = assert!(HISTORY_MAX <= i16::MAX as i32);

impl ContinuationHistory {
    /// A table that knows nothing: every pair is worth 0.
    pub(super) fn new() -> ContinuationHistory {
        ContinuationHistory {
            values: vec![0; CONTINUATIONS * CONTINUATIONS].into_boxed_slice(),
            used: false,
        }
    }

    /// Forgets everything.
    pub(super) fn clear(&mut self) {
        if self.used {
            self.values.fill(0);
            self.used = false;
        }
    }

    fn slot(earlier: Continuation, now: Continuation) -> usize {
        earlier.index() * CONTINUATIONS + now.index()
    }

    /// How well the move `now` has done after the move `earlier`.
    pub(super) fn value(&self, earlier: Continuation, now: Continuation) -> i32 {
        i32::from(self.values[Self::slot(earlier, now)])
    }

    /// Notes that the move `now` cut off the search after the move
    /// `earlier`, by `step` (see [`bonus`]).
    pub(super) fn reward(&mut self, earlier: Continuation, now: Continuation, step: i32) {
        self.add(earlier, now, step);
    }

    /// Notes that the move `now` was tried after the move `earlier` and
    /// did not cut off where a later quiet move did, by `step`.
    pub(super) fn punish(&mut self, earlier: Continuation, now: Continuation, step: i32) {
        self.add(earlier, now, -step);
    }

    fn add(&mut self, earlier: Continuation, now: Continuation, step: i32) {
        let value = &mut self.values[Self::slot(earlier, now)];
        // Never past `HISTORY_MAX`, so it fits.
        *value = moved(i32::from(*value), step) as i16;
        self.used = true;
    }
}

/// What the main search orders a position's quiet moves by: the history
/// of each move, plus its continuation history after each of the earlier
/// moves given (the moves one and two plies before; none at the root,
/// and none for a null move).
#[derive(Clone, Copy, Debug)]
pub(super) struct QuietScores<'a> {
    history: &'a History,
    continuation: Option<(&'a ContinuationHistory, [Option<Continuation>; 2])>,
}

impl<'a> QuietScores<'a> {
    /// The history and the continuation history after the moves `earlier`.
    pub(super) fn new(
        history: &'a History,
        continuation: &'a ContinuationHistory,
        earlier: [Option<Continuation>; 2],
    ) -> QuietScores<'a> {
        QuietScores {
            history,
            continuation: Some((continuation, earlier)),
        }
    }

    /// The history alone.
    #[cfg(test)]
    pub(super) fn history_only(history: &'a History) -> QuietScores<'a> {
        QuietScores {
            history,
            continuation: None,
        }
    }

    /// What the quiet move `mv` of `pos` is worth: the higher, the earlier
    /// it is tried. Within three times `HISTORY_MAX` either way.
    pub(super) fn value(&self, pos: &Position, mv: Move) -> i32 {
        let mut value = self.history.value(pos.side_to_move(), mv);
        if let Some((table, earlier)) = self.continuation
            && let Some(now) = Continuation::of(pos, mv)
        {
            for before in earlier.into_iter().flatten() {
                value += table.value(before, now);
            }
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::super::tune::BONUS_MAX;
    use super::*;
    use crate::board::{MoveKind, Square};

    /// The bonus with the numbers of a normal build.
    fn bonus(depth: u32) -> i32 {
        super::bonus(&Tunables::DEFAULT, depth)
    }

    fn quiet(from: Square, to: Square) -> Move {
        Move::new(from, to, MoveKind::Quiet)
    }

    /// A pair of moves is known by the pieces that made them, their
    /// colours and their destinations, not by where they came from; it
    /// counts in the order given; and its values stay within the limit
    /// as the history's do.
    #[test]
    fn a_continuation_is_a_piece_on_a_square_after_another() {
        let start = Position::startpos();
        let named = |pos: &Position, text: &str| {
            Continuation::of(pos, pos.parse_move(text).unwrap()).unwrap()
        };
        let knight = named(&start, "g1f3");
        let mut after = start.clone();
        let _undo = after.make_move(start.parse_move("g1f3").unwrap());
        let reply = named(&after, "d7d5");
        let mut table = ContinuationHistory::new();
        assert_eq!(table.value(knight, reply), 0);
        table.reward(knight, reply, 400);
        assert_eq!(table.value(knight, reply), 400);
        // Not the other way round, and not after a pawn to f3.
        assert_eq!(table.value(reply, knight), 0);
        assert_eq!(table.value(named(&start, "f2f3"), reply), 0);
        // Another white knight to f3, from d2, is the same move.
        let other = Position::from_fen("4k3/8/8/8/8/8/3N4/4K3 w - - 0 1").unwrap();
        assert_eq!(named(&other, "d2f3"), knight);
        // A black knight to f3 is not.
        let black = Position::from_fen("4k3/8/8/8/8/8/3n4/4K3 b - - 0 1").unwrap();
        assert_ne!(named(&black, "d2f3"), knight);
        // A promotion is a pawn move; an empty origin square is no move.
        // (A queen on h2 can also reach b8, and that is another move.)
        let promotes = Position::from_fen("4k3/1P6/8/8/8/8/7Q/4K3 w - - 0 1").unwrap();
        assert_eq!(named(&promotes, "b7b8q"), named(&promotes, "b7b8n"));
        assert_ne!(named(&promotes, "b7b8q"), named(&promotes, "h2b8"));
        assert_eq!(
            Continuation::of(&start, quiet(Square::E4, Square::E5)),
            None
        );
        // Gravity, as for the history.
        table.punish(knight, reply, 400);
        assert_eq!(table.value(knight, reply), -9);
        for _ in 0..1_000 {
            table.reward(knight, reply, BONUS_MAX);
        }
        let top = table.value(knight, reply);
        assert!(top > HISTORY_MAX - BONUS_MAX && top <= HISTORY_MAX, "{top}");
        table.clear();
        assert_eq!(table, ContinuationHistory::new());
    }

    /// A quiet move is worth its history plus its continuation history
    /// after each earlier move given, and nothing more.
    #[test]
    fn quiet_scores_add_the_continuation_history_to_the_history() {
        let start = Position::startpos();
        let e4 = start.parse_move("e2e4").unwrap();
        let mut after = start.clone();
        let _undo = after.make_move(e4);
        let c5 = after.parse_move("c7c5").unwrap();
        let e5 = after.parse_move("e7e5").unwrap();
        let (earlier, reply) = (
            Continuation::of(&start, e4).unwrap(),
            Continuation::of(&after, c5).unwrap(),
        );
        let older = Continuation::of(&start, start.parse_move("d2d4").unwrap()).unwrap();
        let mut history = History::new();
        history.reward(Color::Black, c5, 100);
        let mut table = ContinuationHistory::new();
        table.reward(earlier, reply, 1_000);
        table.reward(older, reply, 30);
        let only = QuietScores::history_only(&history);
        assert_eq!(only.value(&after, c5), 100);
        let none = QuietScores::new(&history, &table, [None, None]);
        assert_eq!(none.value(&after, c5), 100);
        let one = QuietScores::new(&history, &table, [Some(earlier), None]);
        assert_eq!(one.value(&after, c5), 1_100);
        let two = QuietScores::new(&history, &table, [Some(earlier), Some(older)]);
        assert_eq!(two.value(&after, c5), 1_130);
        // Only the second earlier move, as after a null move.
        let skipped = QuietScores::new(&history, &table, [None, Some(older)]);
        assert_eq!(skipped.value(&after, c5), 130);
        // Another move gets nothing from this pair.
        assert_eq!(two.value(&after, e5), 0);
    }

    #[test]
    fn the_bonus_grows_with_depth_up_to_its_limit() {
        assert_eq!(bonus(0), 0);
        assert_eq!(bonus(1), 16);
        assert_eq!(bonus(2), 64);
        assert_eq!(bonus(5), 400);
        assert_eq!(bonus(8), 1_024);
        assert_eq!(bonus(9), BONUS_MAX);
        assert_eq!(bonus(64), BONUS_MAX);
        assert_eq!(bonus(u32::MAX), BONUS_MAX);
    }

    #[test]
    fn a_move_is_known_by_side_and_squares() {
        let mut history = History::new();
        let mv = quiet(Square::G1, Square::F3);
        assert_eq!(history.value(Color::White, mv), 0);
        history.reward(Color::White, mv, 64);
        assert_eq!(history.value(Color::White, mv), 64);
        // Not the other side's move, the move back, or another move.
        assert_eq!(history.value(Color::Black, mv), 0);
        assert_eq!(
            history.value(Color::White, quiet(Square::F3, Square::G1)),
            0
        );
        assert_eq!(
            history.value(Color::White, quiet(Square::G1, Square::H3)),
            0
        );
        history.punish(Color::Black, mv, 64);
        assert_eq!(history.value(Color::Black, mv), -64);
        assert_eq!(history.value(Color::White, mv), 64);
        history.clear();
        assert_eq!(history, History::new());
    }

    #[test]
    fn a_reward_and_a_punishment_nearly_cancel() {
        let mut history = History::new();
        let mv = quiet(Square::E2, Square::E4);
        history.reward(Color::White, mv, 400);
        assert_eq!(history.value(Color::White, mv), 400);
        // 400 - 400 - 400 * 400 / 16384: the punishment weighs a little
        // more on a move that stood well.
        history.punish(Color::White, mv, 400);
        assert_eq!(history.value(Color::White, mv), -9);
    }

    /// However often a move is rewarded or punished, its value stays
    /// within the limit, and it gets there.
    #[test]
    fn values_approach_the_limit_and_never_pass_it() {
        let mut history = History::new();
        let (good, bad) = (quiet(Square::B1, Square::C3), quiet(Square::A2, Square::A3));
        let mut last = 0;
        for _ in 0..1_000 {
            history.reward(Color::White, good, BONUS_MAX);
            history.punish(Color::White, bad, BONUS_MAX);
            let value = history.value(Color::White, good);
            assert!(value >= last && value <= HISTORY_MAX);
            assert_eq!(history.value(Color::White, bad), -value);
            last = value;
        }
        assert!(last > HISTORY_MAX - BONUS_MAX, "{last}");
        // A move at the top can still come down.
        history.punish(Color::White, good, BONUS_MAX);
        assert!(history.value(Color::White, good) < last - BONUS_MAX);
    }
}
