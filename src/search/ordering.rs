// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The order in which the search tries moves: captures first, the most
//! promising of them first.
//!
//! Alpha-beta returns the same value whatever order moves are tried in, but
//! the work it does depends heavily on the order: a good move tried first
//! cuts off the rest. In quiescence search this is not an optimisation but a
//! necessity. Trying captures in generation order, a busy middlegame
//! position takes tens of millions of nodes to resolve; trying the most
//! valuable victim first takes thousands.
//!
//! The main search uses the same order (since milestone 7): captures and
//! promotions by their gain, then the quiet moves. A capture is the
//! likeliest move to refute the opponent's last one, and where it does
//! not, it is cheap to find that out.
//!
//! Among the quiet moves the **killer moves** come first: the quiet moves
//! that last cut off the search in another position at the same distance
//! from the root ([`Killers`]). The rest follow by how well they have done
//! in the search so far, by themselves and after the moves that led to the
//! position ([`QuietScores`]), and as generated where that does not tell
//! them apart.
//!
//! "By their gain" looks only at what is taken. A capture that loses
//! material once the opponent takes back (queen takes defended pawn) is
//! told apart by the static exchange evaluation ([`see`]): the main search
//! tries such captures last, after the quiet moves, and the quiescence
//! search does not try them at all.

use super::history::QuietScores;
use super::see::{exchange_value, see};
use crate::board::{Move, MoveKind, PieceKind, Position, Square};
use crate::movegen::{MoveList, is_pseudo_legal, noisy_moves, quiet_moves};

/// A rank for "how much is this piece worth", used only to compare captures.
const fn worth(kind: PieceKind) -> i32 {
    match kind {
        PieceKind::Pawn => 1,
        PieceKind::Knight => 2,
        PieceKind::Bishop => 3,
        PieceKind::Rook => 4,
        PieceKind::Queen => 5,
        PieceKind::King => 6,
    }
}

/// How early `mv` should be tried: higher is earlier.
///
/// "Most valuable victim, least valuable attacker" (MVV-LVA): capturing a
/// queen comes before capturing a pawn, and among captures of the same
/// piece, the one made by the cheapest attacker comes first, since it risks
/// the least. A promotion counts as winning the difference to a queen.
/// Moves that capture nothing come last.
fn priority(pos: &Position, mv: Move) -> i32 {
    let attacker = pos.piece_at(mv.from()).map_or(0, |piece| worth(piece.kind));
    let victim = match mv.kind() {
        MoveKind::EnPassant => worth(PieceKind::Pawn),
        _ => pos.piece_at(mv.to()).map_or(0, |piece| worth(piece.kind)),
    };
    let promoted = mv
        .promotion()
        .map_or(0, |kind| worth(kind) - worth(PieceKind::Pawn));
    if victim == 0 && promoted == 0 {
        return -1;
    }
    // The victim (and any promotion gain) dominates; the attacker only
    // breaks ties, so it is weighted below the smallest victim difference.
    (victim + promoted) * 8 - attacker
}

/// Whether `mv` loses material on its destination square once the
/// exchange there is played out: a static exchange evaluation below 0.
///
/// Taking a piece worth at least the one that takes cannot lose, since at
/// worst the taker is taken back. That settles most captures without
/// working the exchange out.
pub(super) fn loses_material(pos: &Position, mv: Move) -> bool {
    if mv.promotion().is_none() {
        let worth = |square| {
            pos.piece_at(square)
                .map_or(0, |piece| exchange_value(piece.kind))
        };
        let victim = match mv.kind() {
            MoveKind::EnPassant => exchange_value(PieceKind::Pawn),
            _ => worth(mv.to()),
        };
        if victim >= worth(mv.from()) {
            return false;
        }
    }
    see(pos, mv) < 0
}

/// Whether `mv` loses more than `margin` (0 or more) on its destination
/// square once the exchange there is played out.
///
/// At worst the piece that moves is taken for what it took, a promoted pawn
/// counting as the pawn it was. That settles most moves without working the
/// exchange out. Not on the first and last rank, where the piece that takes
/// back can be a pawn that promotes as well.
pub(super) fn loses_more_than(pos: &Position, mv: Move, margin: i32) -> bool {
    let worth = |square| {
        pos.piece_at(square)
            .map_or(0, |piece| exchange_value(piece.kind))
    };
    let victim = match mv.kind() {
        MoveKind::EnPassant => exchange_value(PieceKind::Pawn),
        _ => worth(mv.to()),
    };
    if !matches!(mv.to().rank(), 0 | 7) && worth(mv.from()) - victim <= margin {
        return false;
    }
    see(pos, mv) < -margin
}

/// The most material `mv` can win at once: the piece it takes, and for a
/// promotion what the new piece is worth more than the pawn. What the
/// opponent takes back is not counted, so this is an upper bound, in the
/// values of the static exchange evaluation.
pub(super) fn gain(pos: &Position, mv: Move) -> i32 {
    let victim = match mv.kind() {
        MoveKind::EnPassant => exchange_value(PieceKind::Pawn),
        _ => pos
            .piece_at(mv.to())
            .map_or(0, |piece| exchange_value(piece.kind)),
    };
    let promoted = mv.promotion().map_or(0, |kind| {
        exchange_value(kind) - exchange_value(PieceKind::Pawn)
    });
    victim + promoted
}

/// Whether `mv` neither captures nor promotes: the kind of move that can be
/// a killer move.
pub(super) fn is_quiet(pos: &Position, mv: Move) -> bool {
    priority(pos, mv) < 0
}

/// The killer moves of one ply: the two quiet moves that most recently cut
/// off the search in a position that many plies from the root, the newer
/// one first.
///
/// A move that refutes one of the opponent's tries often refutes the next
/// one too, because the two positions differ by that one try only: the
/// knight fork is still there whichever pawn was pushed. Captures need no
/// such memory, since they are tried early anyway.
///
/// Two are kept so that one cutoff by another move does not make the
/// search forget a move that has worked many times.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Killers([Option<Move>; 2]);

impl Killers {
    /// No killer moves.
    pub(super) const NONE: Killers = Killers([None; 2]);

    /// Notes that the quiet move `mv` cut off the search. It becomes the
    /// first killer and the first until now becomes the second; if it is
    /// the first already, nothing changes, so the two are never the same
    /// move.
    pub(super) fn remember(&mut self, mv: Move) {
        if self.0[0] != Some(mv) {
            self.0[1] = self.0[0];
            self.0[0] = Some(mv);
        }
    }

    /// The two moves, the newer first.
    #[cfg(test)]
    pub(super) const fn moves(self) -> [Option<Move>; 2] {
        self.0
    }

    /// How early `mv` is tried for being a killer: 1 for the first, 0 for
    /// the second. `None` if it is not a killer.
    fn key(self, mv: Move) -> Option<i32> {
        if self.0[0] == Some(mv) {
            Some(1)
        } else if self.0[1] == Some(mv) {
            Some(0)
        } else {
            None
        }
    }
}

/// How far below the quiet moves a losing capture is put.
const LOSING: i32 = 1_000;

/// [`priority`] for the main search: a capture or promotion that loses
/// material comes after the quiet moves, the losing ones among themselves
/// in their usual order.
fn priority_by_exchange(pos: &Position, mv: Move) -> i32 {
    let key = priority(pos, mv);
    if key >= 0 && loses_material(pos, mv) {
        key - LOSING
    } else {
        key
    }
}

/// The moves of `moves`, most promising capture first, by what is taken
/// alone. The order of the quiescence search in check.
pub(super) fn captures_first(pos: &Position, moves: &MoveList) -> MoveList {
    sorted_by(moves.iter().copied(), |mv| priority(pos, mv))
}

/// Whether quiescence search looks at `mv` when not in check: captures (en
/// passant and capturing promotions included) and promotions to a queen.
pub(super) fn is_tactical(mv: Move) -> bool {
    mv.is_capture() || mv.promotion() == Some(PieceKind::Queen)
}

/// The tactical moves of `moves` ([`is_tactical`]) in the order of
/// [`captures_first`], without the others, by a stable sort: the order in
/// which [`QuiescencePicker`] hands out the moves the quiescence search
/// tries out of check, kept for the tests that pin that order. Since the
/// sort is stable, the order is exactly that of [`captures_first`] with
/// the other moves taken out.
#[cfg(test)]
pub(super) fn tactical_first(pos: &Position, moves: &MoveList) -> MoveList {
    sorted_by(moves.iter().copied().filter(|&mv| is_tactical(mv)), |mv| {
        priority(pos, mv)
    })
}

/// The moves of `moves` as the main search tries them when it knows no
/// move to try first: captures and promotions that do not lose material,
/// most promising first, then the quiet moves, then the captures that
/// lose material.
#[cfg(test)]
pub(super) fn losing_captures_last(pos: &Position, moves: &MoveList) -> MoveList {
    main_search_order(pos, moves, Killers::NONE, None)
}

/// The distance between the groups of moves in [`main_search_order`]: far
/// more than any key inside a group, so that no quiet move's score can
/// lift it above a killer or drop it below a losing capture.
const BAND: i32 = 1 << 20;

/// [`losing_captures_last`] with the quiet moves put in order: captures
/// and promotions that do not lose material, then the killers, the newer
/// first, then the other quiet moves, the one with the best of `scores`
/// first and as generated among equals (all of them as generated without
/// `scores`), then the captures that lose material.
///
/// A killer comes from another position. It counts only if this position
/// has it and it is a quiet move here: one that is a capture here keeps
/// its place among the captures.
fn main_search_order(
    pos: &Position,
    moves: &MoveList,
    killers: Killers,
    scores: Option<&QuietScores>,
) -> MoveList {
    sorted_by(moves.iter().copied(), |mv| {
        let key = priority_by_exchange(pos, mv);
        if key >= 0 {
            BAND + key
        } else if key < -1 {
            key - BAND
        } else if let Some(killer) = killers.key(mv) {
            BAND / 2 + killer
        } else {
            scores.map_or(0, |scores| scores.value(pos, mv))
        }
    })
}

/// The moves of `moves`, highest `key` first.
///
/// The sort is stable: moves of equal priority keep their generation order,
/// so the result is fully determined by the position. It is an insertion
/// sort on the stack, which suits the few dozen moves a position has and
/// allocates nothing.
fn sorted_by(moves: impl Iterator<Item = Move>, key: impl Fn(Move) -> i32) -> MoveList {
    sorted_counting(moves, key).0
}

/// [`sorted_by`], and how many of the moves have a key of 0 or more: they
/// are the first ones of the result.
fn sorted_counting(
    moves: impl Iterator<Item = Move>,
    key: impl Fn(Move) -> i32,
) -> (MoveList, usize) {
    let filler = Move::new(Square::A1, Square::A1, MoveKind::Quiet);
    let mut sorted = [(0i32, filler); MoveList::CAPACITY];
    let mut count = 0;
    let mut not_negative = 0;
    for mv in moves {
        let key = key(mv);
        not_negative += usize::from(key >= 0);
        let mut slot = count;
        while slot > 0 && sorted[slot - 1].0 < key {
            sorted[slot] = sorted[slot - 1];
            slot -= 1;
        }
        sorted[slot] = (key, mv);
        count += 1;
    }
    let mut ordered = MoveList::new();
    for &(_, mv) in &sorted[..count] {
        ordered.push(mv);
    }
    (ordered, not_negative)
}

/// The moves of `moves` in the order the main search tries them at the
/// root, where the quiet moves are not ordered by history: `first` before
/// all others, if it is one of them, then the captures and promotions that
/// do not lose material, the `killers`, the other quiet moves as generated
/// and the captures that lose material.
///
/// `first` is the move the transposition table remembers as best for the
/// position. It was best in an earlier, usually shallower, search, which
/// makes it the likeliest move to be best or to cut off now. It is only
/// moved to the front if the position really has it: a table entry of
/// another position that happens to share the hash cannot put a move here
/// that is not in the list.
pub(super) fn table_move_first(
    pos: &Position,
    moves: &MoveList,
    first: Option<Move>,
    killers: Killers,
) -> MoveList {
    ordered_for_search(pos, moves, first, killers, None)
}

/// [`table_move_first`] with the quiet moves that are not killers by their
/// `scores`, the best first: the order in which [`MovePicker::pick`]
/// hands out the moves of the main search.
fn ordered_for_search(
    pos: &Position,
    moves: &MoveList,
    first: Option<Move>,
    killers: Killers,
    scores: Option<&QuietScores>,
) -> MoveList {
    let sorted = main_search_order(pos, moves, killers, scores);
    let Some(first) = first.filter(|mv| sorted.contains(mv)) else {
        return sorted;
    };
    let mut ordered = MoveList::new();
    ordered.push(first);
    for &mv in sorted.iter().filter(|mv| **mv != first) {
        ordered.push(mv);
    }
    ordered
}

/// The moves the quiescence search tries, handed out one at a time: in
/// check every move, in the order of [`captures_first`]; out of check the
/// tactical moves alone ([`is_tactical`]), in the order of
/// `tactical_first` (a stable sort, kept for the tests).
///
/// Out of check the other moves are dropped from the list in place, and
/// each move handed out is the first of those left with the highest
/// [`priority`], moved to the front of the rest so that the others keep
/// their order. That is exactly the order of the stable sort, without its
/// buffer of [`MoveList::CAPACITY`] entries, and a search that stops after
/// the first move or two, as it usually does, never orders the rest. The
/// keys are worked out again at each pick: they are two board lookups,
/// and the lists are short. In check, where every pseudo-legal move is
/// generated, they are sorted once with [`captures_first`].
pub(super) struct QuiescencePicker<'a> {
    pos: &'a Position,
    moves: MoveList,
    /// How many moves have been handed out: they are the first ones.
    next: usize,
    /// Whether `moves` is sorted already (in check).
    sorted: bool,
}

impl<'a> QuiescencePicker<'a> {
    /// A picker for `moves`, the moves of `pos` (all of them, or out of
    /// check at least its tactical ones, in generation order).
    pub(super) fn new(pos: &'a Position, mut moves: MoveList, in_check: bool) -> Self {
        if in_check {
            moves = captures_first(pos, &moves);
        } else {
            moves.retain(is_tactical);
        }
        QuiescencePicker {
            pos,
            moves,
            next: 0,
            sorted: in_check,
        }
    }
}

impl Iterator for QuiescencePicker<'_> {
    type Item = Move;

    fn next(&mut self) -> Option<Move> {
        let pos = self.pos;
        let rest = self.moves.as_mut_slice().get_mut(self.next..)?;
        let (&first, others) = rest.split_first()?;
        if !self.sorted {
            let mut best = 0;
            let mut best_key = priority(pos, first);
            for (index, &mv) in others.iter().enumerate() {
                let key = priority(pos, mv);
                // Strictly higher: among equals the first one wins.
                if key > best_key {
                    (best, best_key) = (index + 1, key);
                }
            }
            rest[..=best].rotate_right(1);
        }
        let mv = rest[0];
        self.next += 1;
        Some(mv)
    }
}

/// The moves of a position in exactly the order of [`ordered_for_search`]
/// ([`table_move_first`] with the quiet moves by their history), produced
/// in stages as the search asks for them: the main search's move
/// order.
///
/// 1. **The table's move**, once [`is_pseudo_legal`] has shown that the
///    position has it, before anything is generated.
/// 2. **The captures and promotions that do not lose material**, most
///    promising first: only the captures and promotions are generated
///    ([`noisy_moves`]) and sorted, the losing ones kept for the end.
/// 3. **The killer moves**, the newer first, each once it is shown to be
///    a quiet move the position has, still without generating the quiet
///    moves.
/// 4. **The other quiet moves**, now generated ([`quiet_moves`]), the
///    best score first and in generation order among equals (all in
///    generation order without scores).
/// 5. **The captures and promotions that lose material.**
///
/// A move handed out at one stage is passed over at the later ones. The
/// order is that of `ordered_for_search` because its keys keep these
/// groups apart (in bands of [`BAND`]: the captures and promotions that do
/// not lose material, the killers, the other quiet moves by their scores,
/// and those that lose material), each group is sorted the same way (the
/// quiet moves by a stable sort on their scores when they are generated),
/// and the two generators give the moves in the order of the
/// full list. A cutoff in one stage saves the generating and sorting of
/// the later ones.
///
/// The killer moves are fixed when the picker is made, as the order
/// before it fixed them. The search changes a ply's killers only at a
/// cutoff at that ply, which ends its loop (the verification of a null
/// move, at the same ply, is over before the loop begins), so they cannot
/// change while the picker is in use. The history and continuation history
/// are not fixed: the search changes them below this position, so they
/// are handed to [`MovePicker::pick`] at each call ([`QuietScores`]), and
/// the quiet moves are put in the order of their scores as they stand
/// when the quiet moves are generated, after the captures and killers
/// have been searched.
pub(super) struct MovePicker<'a> {
    pos: &'a Position,
    /// The table's move, if the position has it.
    first: Option<Move>,
    killers: Killers,
    stage: Stage,
    /// The captures and promotions, sorted, and how many of them come
    /// first (those that do not lose material), once they are needed.
    noisy: Option<(MoveList, usize)>,
    /// The quiet moves, once they are needed.
    quiets: Option<MoveList>,
    /// How far the current stage has got.
    index: usize,
}

/// The stages of a [`MovePicker`], in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Table,
    Good,
    Killers,
    Quiets,
    Losing,
    Done,
}

/// Whether `mv` captures or promotes: a move of [`noisy_moves`].
fn is_noisy(mv: Move) -> bool {
    mv.is_capture() || mv.promotion().is_some()
}

impl<'a> MovePicker<'a> {
    /// A picker for the moves of `pos`, `first` (the table's move) first
    /// if the position has it, then the order of [`main_search_order`].
    pub(super) fn new(pos: &'a Position, first: Option<Move>, killers: Killers) -> Self {
        MovePicker {
            pos,
            first: first.filter(|&mv| is_pseudo_legal(pos, mv)),
            killers,
            stage: Stage::Table,
            noisy: None,
            quiets: None,
            index: 0,
        }
    }
}

impl Iterator for MovePicker<'_> {
    type Item = Move;

    /// The next move, the quiet moves that are not killers as generated.
    fn next(&mut self) -> Option<Move> {
        self.pick(None)
    }
}

impl MovePicker<'_> {
    /// The next move, the quiet moves that are not killers by `scores`,
    /// as they stand when the quiet moves are generated, the best first.
    pub(super) fn pick(&mut self, scores: Option<&QuietScores>) -> Option<Move> {
        let pos = self.pos;
        loop {
            match self.stage {
                Stage::Table => {
                    self.stage = Stage::Good;
                    if self.first.is_some() {
                        return self.first;
                    }
                }
                Stage::Good => {
                    let (noisy, good) = self.noisy.get_or_insert_with(|| {
                        sorted_counting(noisy_moves(pos).iter().copied(), |mv| {
                            priority_by_exchange(pos, mv)
                        })
                    });
                    if let Some(&mv) = noisy.as_slice()[..*good].get(self.index) {
                        self.index += 1;
                        if Some(mv) != self.first {
                            return Some(mv);
                        }
                    } else {
                        (self.stage, self.index) = (Stage::Killers, 0);
                    }
                }
                Stage::Killers => {
                    if let Some(&killer) = self.killers.0.get(self.index) {
                        self.index += 1;
                        if let Some(mv) = killer
                            && Some(mv) != self.first
                            && !is_noisy(mv)
                            && is_pseudo_legal(pos, mv)
                        {
                            return Some(mv);
                        }
                    } else {
                        (self.stage, self.index) = (Stage::Quiets, 0);
                    }
                }
                Stage::Quiets => {
                    let quiets = self.quiets.get_or_insert_with(|| {
                        let generated = quiet_moves(pos);
                        match scores {
                            Some(scores) => {
                                sorted_by(generated.iter().copied(), |mv| scores.value(pos, mv))
                            }
                            None => generated,
                        }
                    });
                    if let Some(&mv) = quiets.as_slice().get(self.index) {
                        self.index += 1;
                        if Some(mv) != self.first && self.killers.key(mv).is_none() {
                            return Some(mv);
                        }
                    } else {
                        (self.stage, self.index) = (Stage::Losing, 0);
                    }
                }
                Stage::Losing => {
                    if let Some((noisy, good)) = &self.noisy
                        && let Some(&mv) = noisy.as_slice()[*good..].get(self.index)
                    {
                        self.index += 1;
                        if Some(mv) != self.first {
                            return Some(mv);
                        }
                    } else {
                        self.stage = Stage::Done;
                    }
                }
                Stage::Done => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::history::{Continuation, ContinuationHistory, History};
    use super::*;
    use crate::movegen::pseudo_legal_moves;

    #[test]
    fn the_table_move_goes_to_the_front_and_nothing_else_moves() {
        // The queen can take a queen, a rook or a pawn; a quiet king move
        // is the table's move.
        let pos = Position::from_fen("4k3/8/1q3r2/8/3Q4/8/1p6/4K3 w - - 0 1").unwrap();
        let moves = pseudo_legal_moves(&pos);
        let plain = losing_captures_last(&pos, &moves);
        let quiet = *plain.iter().find(|mv| mv.to_string() == "e1e2").unwrap();
        let ordered = table_move_first(&pos, &moves, Some(quiet), Killers::NONE);
        assert_eq!(ordered.len(), plain.len());
        assert_eq!(ordered.as_slice()[0], quiet);
        let rest: Vec<Move> = plain.iter().copied().filter(|mv| *mv != quiet).collect();
        assert_eq!(ordered.as_slice()[1..], rest[..]);
        // The move that is first anyway stays first, once.
        let best = plain.as_slice()[0];
        assert_eq!(
            table_move_first(&pos, &moves, Some(best), Killers::NONE),
            plain
        );
        // No move, or a move the position does not have: the plain order.
        assert_eq!(table_move_first(&pos, &moves, None, Killers::NONE), plain);
        let foreign = Move::new(Square::A1, Square::H8, MoveKind::Quiet);
        assert_eq!(
            table_move_first(&pos, &moves, Some(foreign), Killers::NONE),
            plain
        );
    }

    #[test]
    fn killers_remember_the_two_newest_and_never_one_move_twice() {
        let mv = |from, to| Move::new(from, to, MoveKind::Quiet);
        let (a, b, c) = (
            mv(Square::A1, Square::A2),
            mv(Square::B1, Square::B2),
            mv(Square::C1, Square::C2),
        );
        let mut killers = Killers::NONE;
        assert_eq!(killers, Killers::default());
        assert_eq!(killers.key(a), None);
        killers.remember(a);
        assert_eq!(killers, Killers([Some(a), None]));
        killers.remember(a);
        assert_eq!(killers, Killers([Some(a), None]), "no move twice");
        killers.remember(b);
        assert_eq!(killers, Killers([Some(b), Some(a)]));
        assert_eq!(
            (killers.key(b), killers.key(a), killers.key(c)),
            (Some(1), Some(0), None)
        );
        // The second killer cutting off again changes places with the first.
        killers.remember(a);
        assert_eq!(killers, Killers([Some(a), Some(b)]));
        killers.remember(c);
        assert_eq!(
            killers,
            Killers([Some(c), Some(a)]),
            "the oldest is forgotten"
        );
    }

    /// The killers go between the captures that do not lose material and
    /// the other quiet moves, the newer first, and nothing else moves.
    #[test]
    fn killers_come_after_the_good_captures_and_before_the_other_quiet_moves() {
        // The queen can take a rook safely or a defended pawn at a loss.
        let pos = Position::from_fen("4k3/2p5/1p3r2/8/3Q4/8/8/4K3 w - - 0 1").unwrap();
        let moves = pseudo_legal_moves(&pos);
        let plain = losing_captures_last(&pos, &moves);
        let named = |text: &str| *plain.iter().find(|mv| mv.to_string() == text).unwrap();
        let (wins, loses) = (named("d4f6"), named("d4b6"));
        assert_eq!(plain.as_slice()[0], wins);
        assert_eq!(plain.as_slice()[plain.len() - 1], loses);
        let (older, newer) = (named("e1e2"), named("d4h4"));
        let mut killers = Killers::NONE;
        killers.remember(older);
        killers.remember(newer);
        let ordered = table_move_first(&pos, &moves, None, killers);
        assert_eq!(ordered.as_slice()[..3], [wins, newer, older]);
        let rest: Vec<Move> = plain
            .iter()
            .copied()
            .filter(|mv| ![wins, newer, older].contains(mv))
            .collect();
        assert_eq!(ordered.as_slice()[3..], rest[..]);
        // The table's move still comes before everything, also when it is
        // a killer as well, and then it is tried once.
        let both = table_move_first(&pos, &moves, Some(older), killers);
        assert_eq!(both.as_slice()[..3], [older, wins, newer]);
        assert_eq!(both.len(), plain.len());
    }

    /// A killer comes from another position: it counts only where it is a
    /// quiet move of this one.
    #[test]
    fn a_killer_that_is_no_quiet_move_here_changes_nothing() {
        let pos = Position::from_fen("4k3/2p5/1p3r2/8/3Q4/8/8/4K3 w - - 0 1").unwrap();
        let moves = pseudo_legal_moves(&pos);
        let plain = losing_captures_last(&pos, &moves);
        let mut killers = Killers::NONE;
        // A move this position does not have (no piece stands on a1), and
        // the same squares as the losing capture, which another position
        // had as a quiet move: here the move is a capture, another move.
        killers.remember(Move::new(Square::A1, Square::H8, MoveKind::Quiet));
        killers.remember(Move::new(Square::D4, Square::B6, MoveKind::Quiet));
        assert_eq!(table_move_first(&pos, &moves, None, killers), plain);
        // Quiet means neither a capture nor a promotion.
        let named = |text: &str| *plain.iter().find(|mv| mv.to_string() == text).unwrap();
        assert!(is_quiet(&pos, named("e1e2")));
        assert!(!is_quiet(&pos, named("d4f6")));
        assert!(!is_quiet(&pos, named("d4b6")));
        let promotes = Position::from_fen("7k/2P5/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        for mv in &pseudo_legal_moves(&promotes) {
            assert_eq!(is_quiet(&promotes, *mv), mv.promotion().is_none(), "{mv}");
        }
    }

    fn ordered(fen: &str) -> Vec<String> {
        let pos = Position::from_fen(fen).unwrap();
        captures_first(&pos, &pseudo_legal_moves(&pos))
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn most_valuable_victim_first() {
        // The queen on d4 can take a queen, a rook or a pawn.
        let moves = ordered("4k3/8/1q3r2/8/3Q4/8/1p6/4K3 w - - 0 1");
        let captures: Vec<&str> = moves.iter().take(3).map(String::as_str).collect();
        assert_eq!(captures, ["d4b6", "d4f6", "d4b2"]);
    }

    #[test]
    fn least_valuable_attacker_breaks_ties() {
        // A pawn, a knight and a queen can all take the rook on d5.
        let moves = ordered("4k3/8/8/3r4/2P2N2/8/8/3QK3 w - - 0 1");
        let captures: Vec<&str> = moves.iter().take(3).map(String::as_str).collect();
        assert_eq!(captures, ["c4d5", "f4d5", "d1d5"]);
    }

    #[test]
    fn promotions_and_en_passant_have_their_place() {
        // Taking the knight and promoting to a queen wins the most, so it
        // comes first. A queen promotion comes before the lesser promotions
        // on the same square, and every promotion before the king's moves.
        let moves = ordered("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1");
        let place = |text: &str| moves.iter().position(|mv| mv == text).unwrap();
        assert_eq!(place("a7b8q"), 0);
        assert!(place("a7b8q") < place("a7b8r") && place("a7b8r") < place("a7b8n"));
        assert!(place("a7a8q") < place("a7a8r") && place("a7a8r") < place("a7a8n"));
        assert!(place("a7a8n") < place("e1e2"));
        // En passant is a pawn capture and is not left among the quiet moves.
        let moves = ordered("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2");
        assert_eq!(moves[0], "e5d6");
    }

    /// The main search's order: the queen takes the queen first, then come
    /// the quiet moves, and last the two captures that lose the queen (the
    /// rook and the pawn are both defended by the black queen), the rook
    /// before the pawn.
    #[test]
    fn captures_that_lose_material_come_last() {
        let pos = Position::from_fen("4k3/8/1q3r2/8/3Q4/8/1p6/4K3 w - - 0 1").unwrap();
        let moves = pseudo_legal_moves(&pos);
        let ordered: Vec<String> = losing_captures_last(&pos, &moves)
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(ordered.len(), moves.len());
        assert_eq!(ordered[0], "d4b6");
        assert_eq!(ordered[ordered.len() - 2..], ["d4f6", "d4b2"]);
        let quiet = &ordered[1..ordered.len() - 2];
        let by_victim = captures_first(&pos, &moves);
        let generated: Vec<String> = by_victim.as_slice()[3..]
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(quiet, generated);
        // Without the black queen nothing is defended and nothing loses:
        // the order is that of the victims.
        let free = Position::from_fen("4k3/8/5r2/8/3Q4/8/1p6/4K3 w - - 0 1").unwrap();
        let moves = pseudo_legal_moves(&free);
        assert_eq!(
            losing_captures_last(&free, &moves),
            captures_first(&free, &moves)
        );
    }

    /// The short cut never changes the answer: it is that of the exchange
    /// evaluation for every move of seeded random games, whatever the
    /// margin.
    #[test]
    fn losing_more_than_a_margin_is_what_the_exchange_says() {
        let mut rng = crate::rng::test_stream(0x534545);
        let (mut losing, mut fine) = (0, 0);
        for start in [
            crate::board::START_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "3r2k1/2P1P3/8/8/8/8/1p2p3/R2R2K1 w - - 0 1",
        ] {
            for _ in 0..20 {
                let mut pos = Position::from_fen(start).unwrap();
                for _ in 0..60 {
                    let moves = crate::movegen::legal_moves(&pos);
                    if moves.is_empty() {
                        break;
                    }
                    for &mv in &moves {
                        for margin in [0, 50, 100, 200, 300, 400, 600] {
                            let loses = loses_more_than(&pos, mv, margin);
                            let fen = pos.to_fen();
                            assert_eq!(loses, see(&pos, mv) < -margin, "{fen} {mv} {margin}");
                            *(if loses { &mut losing } else { &mut fine }) += 1;
                        }
                    }
                    let index = rng.next_below(moves.len() as u64) as usize;
                    let _undo = pos.make_move(moves[index]);
                }
            }
        }
        assert!(
            losing > 1_000 && fine > 10_000,
            "{losing} losing, {fine} fine"
        );
    }

    #[test]
    fn losing_material_is_a_matter_of_the_whole_exchange() {
        let loses = |fen: &str, text: &str| {
            let pos = Position::from_fen(fen).unwrap();
            let moves = pseudo_legal_moves(&pos);
            let mv = *moves.iter().find(|mv| mv.to_string() == text).unwrap();
            loses_material(&pos, mv)
        };
        // Rook takes a defended pawn, and the same pawn undefended.
        assert!(loses("4k3/8/4p3/3p4/8/8/8/3RK3 w - - 0 1", "d1d5"));
        assert!(!loses("4k3/8/8/3p4/8/8/8/3RK3 w - - 0 1", "d1d5"));
        // An even trade and a winning one do not lose, defended or not.
        assert!(!loses("4k3/8/4p3/3n4/8/5B2/8/4K3 w - - 0 1", "f3d5"));
        assert!(!loses("4k3/8/4p3/3r4/8/4N3/8/4K3 w - - 0 1", "e3d5"));
        // A second attacker behind the first makes the capture good.
        assert!(!loses("4k3/8/4p3/3p4/4P3/5B2/8/4K3 w - - 0 1", "e4d5"));
        // A promotion on a square where the new queen is simply taken.
        assert!(loses("1r6/3P4/8/8/8/8/8/k3K3 w - - 0 1", "d7d8q"));
        assert!(!loses("8/3P4/8/8/8/8/8/k3K3 w - - 0 1", "d7d8q"));
        // En passant met by a recapture is even.
        assert!(!loses("4k3/2p5/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6"));
        // A quiet move is not asked about by the search, but has an answer.
        assert!(loses("4k3/8/4p3/8/8/8/8/3RK3 w - - 0 1", "d1d5"));
    }

    #[test]
    fn gain_is_what_is_taken_and_what_a_promotion_adds() {
        let gain_of = |fen: &str, text: &str| {
            let pos = Position::from_fen(fen).unwrap();
            let moves = pseudo_legal_moves(&pos);
            let mv = *moves.iter().find(|mv| mv.to_string() == text).unwrap();
            gain(&pos, mv)
        };
        let busy = "4k3/8/1q3r2/8/3Q4/8/1p6/4K3 w - - 0 1";
        assert_eq!(gain_of(busy, "d4b6"), 1_000);
        assert_eq!(gain_of(busy, "d4f6"), 500);
        assert_eq!(gain_of(busy, "d4b2"), 100);
        assert_eq!(gain_of(busy, "e1e2"), 0);
        // Whether the piece is defended does not enter into it.
        assert_eq!(gain_of("4k3/8/4p3/3n4/8/5B2/8/4K3 w - - 0 1", "f3d5"), 325);
        // En passant takes a pawn that is not on the destination square.
        assert_eq!(gain_of("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6"), 100);
        // Promotions, with and without a capture, to a queen and a knight.
        let last_rank = "1r5k/2P5/8/8/8/8/8/4K3 w - - 0 1";
        assert_eq!(gain_of(last_rank, "c7c8q"), 900);
        assert_eq!(gain_of(last_rank, "c7c8n"), 225);
        assert_eq!(gain_of(last_rank, "c7b8q"), 1_400);
        assert_eq!(gain_of(last_rank, "c7b8n"), 725);
    }

    #[test]
    fn it_only_reorders() {
        for fen in [
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        ] {
            let pos = Position::from_fen(fen).unwrap();
            let generated = pseudo_legal_moves(&pos);
            let sorted = captures_first(&pos, &generated);
            assert_eq!(sorted.len(), generated.len());
            assert!(generated.iter().all(|mv| sorted.contains(mv)));
            let by_exchange = losing_captures_last(&pos, &generated);
            assert_eq!(by_exchange.len(), generated.len());
            assert!(generated.iter().all(|mv| by_exchange.contains(mv)));
            // Captures come before every quiet move.
            let first_quiet = sorted.iter().position(|mv| priority(&pos, *mv) < 0);
            if let Some(index) = first_quiet {
                assert!(sorted[index..].iter().all(|mv| priority(&pos, *mv) < 0));
            }
        }
        // With nothing to capture the generation order is kept exactly.
        let start = Position::startpos();
        let generated = pseudo_legal_moves(&start);
        assert_eq!(captures_first(&start, &generated), generated);
        assert_eq!(losing_captures_last(&start, &generated), generated);
    }

    /// The quiescence search's order out of check is exactly that of
    /// `captures_first` with the moves that are not tactical left out,
    /// whether it starts from every move or from `noisy_moves` alone, and
    /// `QuiescencePicker` hands the moves out in that order (in check, in
    /// that of `captures_first`), so the search visits the same positions
    /// in the same order. The picker is collected with a bound, so that
    /// one that never ends fails here instead of hanging.
    #[test]
    fn the_tactical_order_is_the_capture_order_without_the_rest() {
        for fen in [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
            // Promotions with and without a capture, and en passant.
            "1n2k3/2P5/8/3pP3/8/8/8/4K3 w - d6 0 1",
            // Many captures of equal key, which must keep their order: the
            // queens of both sides facing each other, and pawn chains.
            "k7/pp6/8/3QQ3/3qq3/8/PP6/K7 w - - 0 1",
            "rnbqkbnr/8/8/pppppppp/PPPPPPPP/8/8/RNBQKBNR w KQkq - 0 1",
        ] {
            let pos = Position::from_fen(fen).unwrap();
            let moves = pseudo_legal_moves(&pos);
            let expected: Vec<Move> = captures_first(&pos, &moves)
                .iter()
                .copied()
                .filter(|&mv| is_tactical(mv))
                .collect();
            assert_eq!(
                tactical_first(&pos, &moves).as_slice(),
                &expected[..],
                "{fen}"
            );
            // The same from the captures and promotions alone, as the
            // quiescence search generates them when it can.
            assert_eq!(
                tactical_first(&pos, &noisy_moves(&pos)).as_slice(),
                &expected[..],
                "{fen}"
            );
            // And the quiescence search's picker gives that order from
            // either list, and in check that of `captures_first`.
            for list in [moves.clone(), noisy_moves(&pos)] {
                let picked: Vec<Move> = QuiescencePicker::new(&pos, list, false)
                    .take(MoveList::CAPACITY + 1)
                    .collect();
                assert_eq!(picked, expected, "{fen}");
            }
            let all: Vec<Move> = QuiescencePicker::new(&pos, moves.clone(), true)
                .take(MoveList::CAPACITY + 1)
                .collect();
            assert_eq!(all[..], captures_first(&pos, &moves)[..], "{fen}");
        }
    }

    /// Whether `picker` has generated the position's captures and
    /// promotions yet, and its quiet moves.
    fn generated(picker: &MovePicker) -> (bool, bool) {
        (picker.noisy.is_some(), picker.quiets.is_some())
    }

    /// The picker hands out exactly the moves of `table_move_first`, in
    /// its order, whatever the table's move: none, each generated move
    /// (legal or not), a move of another position, and a move with the
    /// right squares but the wrong kind. With and without killers.
    #[test]
    fn the_picker_gives_the_order_of_table_move_first() {
        let positions = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "4k3/8/1q3r2/8/3Q4/8/1p6/4K3 w - - 0 1",
        ];
        for fen in positions {
            let pos = Position::from_fen(fen).unwrap();
            let moves = pseudo_legal_moves(&pos);
            // Killers as the search keeps them, and killers from other
            // positions: a capture here, a move with the wrong kind, a move
            // the position does not have.
            let quiet: Vec<Move> = moves
                .iter()
                .copied()
                .filter(|mv| is_quiet(&pos, *mv))
                .collect();
            let noisy: Vec<Move> = moves
                .iter()
                .copied()
                .filter(|mv| !is_quiet(&pos, *mv))
                .collect();
            let foreign = Move::new(Square::A1, Square::H8, MoveKind::Quiet);
            let mut candidates = vec![foreign];
            candidates.extend(quiet.first().copied());
            candidates.extend(quiet.last().copied());
            candidates.extend(noisy.first().copied());
            candidates.extend(
                quiet
                    .first()
                    .map(|mv| Move::new(mv.from(), mv.to(), MoveKind::Capture)),
            );
            let mut killer_sets = vec![Killers::NONE];
            for &older in &candidates {
                for &newer in &candidates {
                    let mut killers = Killers::NONE;
                    killers.remember(older);
                    killers.remember(newer);
                    killer_sets.push(killers);
                }
            }
            let mut firsts: Vec<Option<Move>> = vec![None];
            firsts.extend(moves.iter().map(|&mv| Some(mv)));
            firsts.push(Some(Move::new(Square::A1, Square::H8, MoveKind::Quiet)));
            for &mv in moves.iter() {
                let other = match mv.kind() {
                    MoveKind::Quiet => MoveKind::Capture,
                    _ => MoveKind::Quiet,
                };
                firsts.push(Some(Move::new(mv.from(), mv.to(), other)));
            }
            for &killers in &killer_sets {
                for &first in &firsts {
                    let picked: Vec<Move> = MovePicker::new(&pos, first, killers).collect();
                    let expected = table_move_first(&pos, &moves, first, killers);
                    assert_eq!(picked[..], expected[..], "{fen}, first {first:?}");
                }
            }
        }
    }

    /// The quiet moves that are not killers go by their history, the best
    /// first, and those the history does not tell apart stay as generated.
    /// No history value moves a quiet move out of its place between the
    /// killers and the captures that lose material.
    #[test]
    fn the_other_quiet_moves_go_by_their_history() {
        use super::super::history::HISTORY_MAX;
        let pos = Position::from_fen("4k3/2p5/1p3r2/8/3Q4/8/8/4K3 w - - 0 1").unwrap();
        let moves = pseudo_legal_moves(&pos);
        let plain = losing_captures_last(&pos, &moves);
        let named = |text: &str| *plain.iter().find(|mv| mv.to_string() == text).unwrap();
        let (wins, loses) = (named("d4f6"), named("d4b6"));
        let (killer, good, better, bad) =
            (named("e1e2"), named("d4h4"), named("d4a1"), named("e1d1"));
        let mut killers = Killers::NONE;
        killers.remember(killer);
        let side = pos.side_to_move();
        let mut history = History::new();
        // As far up and down as history goes.
        for _ in 0..1_000 {
            history.reward(side, better, 1_200);
            history.punish(side, bad, 1_200);
            // The killer and the captures are not ordered by history.
            history.punish(side, killer, 1_200);
            history.punish(side, wins, 1_200);
            history.reward(side, loses, 1_200);
        }
        history.reward(side, good, 16);
        assert!(history.value(side, better) > HISTORY_MAX - 1_200);
        // The other side's history does not count.
        history.reward(side.flip(), bad, 1_200);

        let scores = QuietScores::history_only(&history);
        let ordered = ordered_for_search(&pos, &moves, None, killers, Some(&scores));
        let last = ordered.len() - 1;
        assert_eq!(ordered.as_slice()[..4], [wins, killer, better, good]);
        assert_eq!(ordered.as_slice()[last - 1..], [bad, loses]);
        // Everything between has no history and stands as generated.
        let untouched: Vec<Move> = plain
            .iter()
            .copied()
            .filter(|mv| ![wins, killer, better, good, bad, loses].contains(mv))
            .collect();
        assert_eq!(ordered.as_slice()[4..last - 1], untouched[..]);
        // Without a history the quiet moves stand as generated.
        let unsorted = table_move_first(&pos, &moves, None, killers);
        let rest: Vec<Move> = plain
            .iter()
            .copied()
            .filter(|mv| ![wins, killer].contains(mv))
            .collect();
        assert_eq!(unsorted.as_slice()[2..], rest[..]);
        // The picker hands them out in the same order.
        let mut picker = MovePicker::new(&pos, None, killers);
        let picked: Vec<Move> = std::iter::from_fn(|| picker.pick(Some(&scores))).collect();
        assert_eq!(picked[..], ordered[..]);
    }

    /// The continuation history adds to the history: a quiet move with a
    /// poor history but a good continuation after the earlier moves can
    /// go first, and a killer or a capture is not moved by it.
    #[test]
    fn the_continuation_history_adds_to_the_history() {
        let pos = Position::from_fen("4k3/2p5/1p3r2/8/3Q4/8/8/4K3 w - - 0 1").unwrap();
        let moves = pseudo_legal_moves(&pos);
        let plain = losing_captures_last(&pos, &moves);
        let named = |text: &str| *plain.iter().find(|mv| mv.to_string() == text).unwrap();
        let (wins, loses) = (named("d4f6"), named("d4b6"));
        let (killer, by_history, by_both) = (named("e1e2"), named("d4h4"), named("d4a1"));
        let mut killers = Killers::NONE;
        killers.remember(killer);
        // Black's last move, c7c6 say, and White's before it, whatever
        // they were: any two continuations will do.
        let before = Position::from_fen("4k3/2p5/1p3r2/8/3Q4/8/8/4K3 b - - 0 1").unwrap();
        let last = Continuation::of(&before, before.parse_move("c7c6").unwrap()).unwrap();
        let earlier = Continuation::of(&pos, named("e1d1")).unwrap();
        let side = pos.side_to_move();
        let mut history = History::new();
        history.reward(side, by_history, 500);
        history.punish(side, by_both, 300);
        let mut table = ContinuationHistory::new();
        table.reward(last, Continuation::of(&pos, by_both).unwrap(), 600);
        table.reward(earlier, Continuation::of(&pos, by_both).unwrap(), 400);
        for mv in [killer, wins, loses] {
            table.punish(last, Continuation::of(&pos, mv).unwrap(), 1_200);
        }
        // -300 + 600 + 400 = 700 beats 500.
        let scores = QuietScores::new(&history, &table, [Some(last), Some(earlier)]);
        let ordered = ordered_for_search(&pos, &moves, None, killers, Some(&scores));
        assert_eq!(ordered.as_slice()[..4], [wins, killer, by_both, by_history]);
        assert_eq!(ordered.as_slice()[ordered.len() - 1], loses);
        // After the last move alone, -300 + 600 = 300 does not.
        let scores = QuietScores::new(&history, &table, [Some(last), None]);
        let ordered = ordered_for_search(&pos, &moves, None, killers, Some(&scores));
        assert_eq!(ordered.as_slice()[..3], [wins, killer, by_history]);
        // The picker hands them out in the same order.
        let mut picker = MovePicker::new(&pos, None, killers);
        let picked: Vec<Move> = std::iter::from_fn(|| picker.pick(Some(&scores))).collect();
        assert_eq!(picked[..], ordered[..]);
    }

    /// With a history, alone or with a continuation history after two
    /// earlier moves, the picker hands out the order of the full sort,
    /// whatever the table's move and the killers, on positions where the
    /// tables have been filled by a search-like mix of rewards and
    /// punishments, some of them for moves the position does not have.
    #[test]
    fn the_picker_orders_the_quiet_moves_by_history_as_the_full_sort_does() {
        let positions = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "4k3/8/1q3r2/8/3Q4/8/1p6/4K3 w - - 0 1",
        ];
        for fen in positions {
            let pos = Position::from_fen(fen).unwrap();
            let moves = pseudo_legal_moves(&pos);
            let side = pos.side_to_move();
            let mut history = History::new();
            for (n, &mv) in moves.iter().enumerate() {
                match n % 3 {
                    0 => history.reward(side, mv, 16 * (n as i32 + 1)),
                    1 => history.punish(side, mv, 16 * (n as i32 + 1)),
                    _ => {}
                }
            }
            history.reward(
                side,
                Move::new(Square::A1, Square::H8, MoveKind::Quiet),
                1_200,
            );
            // A continuation history filled the same way after two
            // earlier moves, the second one also rewarded after itself.
            let mut table = ContinuationHistory::new();
            let earlier: Vec<Continuation> = moves
                .iter()
                .take(2)
                .filter_map(|&mv| Continuation::of(&pos, mv))
                .collect();
            for (n, &mv) in moves.iter().enumerate() {
                let now = Continuation::of(&pos, mv).unwrap();
                for (k, &before) in earlier.iter().enumerate() {
                    match (n + k) % 4 {
                        0 => table.reward(before, now, 40 * (n as i32 + 1)),
                        1 => table.punish(before, now, 24 * (n as i32 + 1)),
                        _ => {}
                    }
                }
            }
            let with_continuation = QuietScores::new(
                &history,
                &table,
                [earlier.first().copied(), earlier.get(1).copied()],
            );
            let alone = QuietScores::history_only(&history);
            let quiet: Vec<Move> = moves
                .iter()
                .copied()
                .filter(|mv| is_quiet(&pos, *mv))
                .collect();
            let mut killers = Killers::NONE;
            if let (Some(&a), Some(&b)) = (quiet.first(), quiet.last()) {
                killers.remember(a);
                killers.remember(b);
            }
            let mut firsts: Vec<Option<Move>> = vec![None];
            firsts.extend(moves.iter().map(|&mv| Some(mv)));
            for scores in [alone, with_continuation] {
                for killers in [Killers::NONE, killers] {
                    for &first in &firsts {
                        let mut picker = MovePicker::new(&pos, first, killers);
                        let picked: Vec<Move> =
                            std::iter::from_fn(|| picker.pick(Some(&scores))).collect();
                        let expected =
                            ordered_for_search(&pos, &moves, first, killers, Some(&scores));
                        assert_eq!(picked[..], expected[..], "{fen}, first {first:?}");
                    }
                }
            }
        }
    }

    /// The table's move, when the position has it, comes before anything
    /// is generated; a move it does not have makes the picker generate at
    /// once.
    #[test]
    fn the_table_move_comes_before_generation() {
        let pos = Position::startpos();
        let e4 = pos.parse_move("e2e4").unwrap();
        let mut picker = MovePicker::new(&pos, Some(e4), Killers::NONE);
        assert_eq!(generated(&picker), (false, false));
        assert_eq!(picker.next(), Some(e4));
        assert_eq!(generated(&picker), (false, false));
        assert_ne!(picker.next(), Some(e4));
        assert_eq!(generated(&picker), (true, true));
        assert!(picker.all(|mv| mv != e4));

        let foreign = Move::new(Square::E2, Square::E4, MoveKind::Quiet);
        let mut picker = MovePicker::new(&pos, Some(foreign), Killers::NONE);
        assert!(picker.next().is_some());
        assert_eq!(generated(&picker), (true, true));
    }

    /// The captures come before the quiet moves are generated, and the
    /// killers too; the quiet moves are generated only after both.
    #[test]
    fn the_quiet_moves_are_generated_last() {
        // The queen can take a queen, a rook or a pawn.
        let pos = Position::from_fen("4k3/8/1q3r2/8/3Q4/8/1p6/4K3 w - - 0 1").unwrap();
        let mut picker = MovePicker::new(&pos, None, Killers::NONE);
        assert_eq!(picker.next().map(|mv| mv.to_string()), Some("d4b6".into()));
        assert_eq!(generated(&picker), (true, false));

        // A killer, after the captures (none here), before generation.
        let start = Position::startpos();
        let knight = start.parse_move("g1f3").unwrap();
        let mut killers = Killers::NONE;
        killers.remember(knight);
        let mut picker = MovePicker::new(&start, None, killers);
        assert_eq!(picker.next(), Some(knight));
        assert_eq!(generated(&picker), (true, false));
        assert_ne!(picker.next(), Some(knight));
        assert_eq!(generated(&picker), (true, true));
        assert!(picker.all(|mv| mv != knight));
    }
}
