// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The transposition table: what the search has already found out about
//! positions, kept so that it need not be found out again.
//!
//! The same position is reached by many move orders, and by every iteration
//! of iterative deepening. The table remembers, for a position's hash, how
//! deep it was searched, what came out, and which move was best. A later
//! visit that needs no more depth than that can use the result at once.
//!
//! A result is not always the position's value. Alpha-beta stops looking as
//! soon as it knows enough, so what it knows is often only a bound, and the
//! table says which ([`Bound`]).
//!
//! The table is an array of buckets of four slots, and the low bits of the
//! hash say which bucket a position belongs to. A new result takes the slot
//! its position already has there, or an empty one, or the one that is
//! worth least: the shallowest, where a result counts for less with every
//! search that has begun since it was stored ([`AGE_PENALTY`]). So the deep
//! results of the current search stay, and those of earlier moves give way.
//! Each slot keeps the whole 64-bit hash, so a position is only ever handed
//! its own entry (up to the one-in-2^64 chance of two positions sharing a
//! hash, which the search tolerates like every engine does).

use crate::board::Move;
use crate::eval::Score;

use super::{DECIDED_BOUND, MATE_BOUND, MAX_PLY, TABLEBASE_WIN};

/// What a stored score says about the position's true value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    /// The score is the value: the search looked at everything it needed.
    Exact,
    /// The value is at least the score: a move was good enough to end the
    /// search there (a beta cutoff), and another might be better still.
    Lower,
    /// The value is at most the score: no move reached the lower edge of
    /// the window (alpha), so all that is known is that none is better.
    Upper,
}

/// What the table knows about one position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// How many plies below the position the search went.
    pub depth: u32,
    /// The score, for the side to move, as the node that stored it saw it:
    /// see [`TranspositionTable::store`] about mate scores.
    pub score: Score,
    /// What the score says about the value.
    pub bound: Bound,
    /// The best move found, if one stood out.
    pub best: Option<Move>,
}

/// One slot. Sixteen bytes, so a mebibyte holds 65,536 of them.
#[derive(Clone, Copy)]
struct Slot {
    key: u64,
    data: Data,
}

/// What a slot says about its position, in one 64-bit number: from the
/// lowest bit the move (16 bits, 0 for none), the score (16), the depth (8)
/// and the bound (2), then the age (6): the number of the search that
/// stored it, which starts again from 0 after [`AGES`] searches. The rest
/// is unused.
///
/// The bound is never 0 in a slot that holds something, so 0 marks a slot
/// that holds nothing: a hash of 0 is a hash like any other and cannot
/// serve.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Data(u64);

impl Data {
    const EMPTY: Data = Data(0);

    /// `score` as the table keeps it (see [`to_table`]).
    fn new(best: Option<Move>, score: Score, depth: u8, bound: Bound, age: u8) -> Data {
        let best = best.map_or(0, Move::bits);
        let bound: u64 = match bound {
            Bound::Exact => 1,
            Bound::Lower => 2,
            Bound::Upper => 3,
        };
        Data(
            u64::from(best)
                | u64::from(score as i16 as u16) << 16
                | u64::from(depth) << 32
                | bound << 40
                | u64::from(age) << 42,
        )
    }

    const fn age(self) -> u8 {
        (self.0 >> 42) as u8 & (AGES - 1)
    }

    /// The same result, as if the search numbered `age` had stored it.
    const fn with_age(self, age: u8) -> Data {
        Data(self.0 & !((AGES as u64 - 1) << 42) | (age as u64) << 42)
    }

    /// What the result is worth keeping during the search numbered `now`.
    fn worth(self, now: u8) -> i32 {
        let searches_ago = now.wrapping_sub(self.age()) & (AGES - 1);
        i32::from(self.depth()) - AGE_PENALTY * i32::from(searches_ago)
    }

    const fn best(self) -> Option<Move> {
        Move::from_bits(self.0 as u16)
    }

    fn score(self) -> Score {
        Score::from((self.0 >> 16) as u16 as i16)
    }

    const fn depth(self) -> u8 {
        (self.0 >> 32) as u8
    }

    /// The bound, or `None` for a slot that holds nothing.
    const fn bound(self) -> Option<Bound> {
        match self.0 >> 40 & 3 {
            0 => None,
            1 => Some(Bound::Exact),
            2 => Some(Bound::Lower),
            _ => Some(Bound::Upper),
        }
    }
}

const _: () = assert!(std::mem::size_of::<Slot>() == 16);
// Scores and depths fit the fields they are stored in.
const _: () = assert!(super::INFINITY <= i16::MAX as Score);
const _: () = assert!(MAX_PLY <= u8::MAX as usize);

const EMPTY: Slot = Slot {
    key: 0,
    data: Data::EMPTY,
};

/// How many searches the age of a slot tells apart.
const AGES: u8 = 64;

/// How many plies of depth a result loses in worth with every search that
/// has begun since it was stored.
const AGE_PENALTY: i32 = 8;

/// The slots of a bucket.
const WAYS: usize = 4;

/// The slots a position can be in. Sixty-four bytes on a boundary of 64,
/// so that a look into it touches one cache line.
#[derive(Clone, Copy)]
#[repr(align(64))]
struct Bucket([Slot; WAYS]);

const _: () = assert!(std::mem::size_of::<Bucket>() == 64);

/// The table. See the module's description.
pub struct TranspositionTable {
    buckets: Vec<Bucket>,
    /// The number of the search in progress, below [`AGES`].
    age: u8,
}

impl TranspositionTable {
    /// A table of at most `mebibytes` MiB (and at least one bucket), empty.
    /// The number of slots is a power of two, so a size that is not one is
    /// rounded down.
    ///
    /// Returns `None` if the memory cannot be had, so that asking for more
    /// than the machine has is an answer and not a crash.
    #[must_use]
    pub fn new(mebibytes: u32) -> Option<TranspositionTable> {
        let wanted = (u64::from(mebibytes) << 20) / std::mem::size_of::<Bucket>() as u64;
        let count = usize::try_from(wanted.max(1)).ok()?;
        // The largest power of two that is not more than `count`.
        let count = 1usize << count.ilog2();
        let mut buckets = Vec::new();
        buckets.try_reserve_exact(count).ok()?;
        buckets.resize(count, Bucket([EMPTY; WAYS]));
        Some(TranspositionTable { buckets, age: 0 })
    }

    /// How many positions the table can hold.
    #[must_use]
    pub fn len(&self) -> usize {
        self.buckets.len() * WAYS
    }

    /// Never true: a table has at least one bucket. Here because a type with
    /// `len` is expected to say.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buckets.is_empty()
    }

    /// Forgets everything, as at the start of a new game.
    pub fn clear(&mut self) {
        self.buckets.fill(Bucket([EMPTY; WAYS]));
        self.age = 0;
    }

    /// Notes that a new search begins: what the table holds becomes one
    /// search older, and gives way sooner to what the new one finds.
    pub fn new_search(&mut self) {
        self.age = (self.age + 1) % AGES;
    }

    /// How full the table is, in slots per thousand that hold a result of
    /// the search in progress: the `hashfull` of the protocol. It is counted
    /// over the first thousand slots (all of them in a smaller table), which
    /// is a fair sample because a position's bucket comes from the low bits
    /// of its hash.
    ///
    /// Results of earlier searches are not counted, since they give way: the
    /// figure starts from 0 with every search.
    #[must_use]
    pub fn hashfull(&self) -> u32 {
        let sample = &self.buckets[..self.buckets.len().min(1000 / WAYS)];
        let used = sample
            .iter()
            .flat_map(|bucket| &bucket.0)
            .filter(|slot| slot.data != Data::EMPTY && slot.data.age() == self.age)
            .count();
        (used * 1000 / (sample.len() * WAYS)) as u32
    }

    fn index(&self, key: u64) -> usize {
        // The length is a power of two, so this keeps the low bits.
        (key as usize) & (self.buckets.len() - 1)
    }

    /// What is known about the position with hash `key`, `ply` plies from
    /// the root of the search that asks.
    #[must_use]
    pub fn probe(&self, key: u64, ply: usize) -> Option<Entry> {
        let bucket = &self.buckets[self.index(key)];
        // An empty slot has the key 0, which can be a position's too.
        let data = bucket
            .0
            .iter()
            .find(|slot| slot.key == key && slot.data != Data::EMPTY)?
            .data;
        Some(Entry {
            depth: u32::from(data.depth()),
            score: from_table(data.score(), ply),
            bound: data.bound()?,
            best: data.best(),
        })
    }

    /// Records the result of searching the position with hash `key`
    /// `depth` plies deep, found `ply` plies from the root.
    ///
    /// A mate score counts plies from the root of the search that found it
    /// ("mate in 5 from the root"), which means something else in another
    /// search that meets the position at another distance. So it is stored
    /// as the distance from the position itself and turned back by
    /// [`probe`](Self::probe) for whoever asks. A tablebase score counts
    /// plies in the same way and is treated alike.
    ///
    /// If the table already holds this same position searched deeper, that
    /// result stays, being worth more than the new one, and only becomes as
    /// young as the search in progress.
    pub fn store(
        &mut self,
        key: u64,
        ply: usize,
        depth: u32,
        score: Score,
        bound: Bound,
        best: Option<Move>,
    ) {
        let age = self.age;
        let index = self.index(key);
        let bucket = &mut self.buckets[index].0;
        let depth = depth.min(u32::from(u8::MAX)) as u8;
        // The position's own slot comes first, then an empty one, then the
        // one worth least.
        let slot = match bucket
            .iter()
            .position(|slot| slot.key == key && slot.data != Data::EMPTY)
        {
            Some(own) => &mut bucket[own],
            None => bucket
                .iter_mut()
                .min_by_key(|slot| match slot.data {
                    Data::EMPTY => i32::MIN,
                    data => data.worth(age),
                })
                .expect("a bucket has slots"),
        };
        let known = if slot.key == key {
            slot.data
        } else {
            Data::EMPTY
        };
        if known.depth() > depth {
            slot.data = known.with_age(age);
            return;
        }
        // Keep the move already known for the position when the new result
        // has none to offer.
        let best = best.or(known.best());
        *slot = Slot {
            key,
            data: Data::new(best, to_table(score, ply), depth, bound, age),
        };
    }
}

/// A score as the table keeps it: a mate or tablebase score counted from
/// the position instead of from the root. A tablebase score never becomes
/// a mate by it.
const fn to_table(score: Score, ply: usize) -> Score {
    let distance = if score.abs() >= MATE_BOUND {
        ply as Score
    } else if score.abs() >= DECIDED_BOUND {
        let room = TABLEBASE_WIN - score.abs();
        if room < ply as Score {
            room
        } else {
            ply as Score
        }
    } else {
        0
    };
    score + score.signum() * distance
}

/// The reverse of [`to_table`] for a search that is `ply` plies from its
/// root.
const fn from_table(score: Score, ply: usize) -> Score {
    if score >= DECIDED_BOUND {
        score - ply as Score
    } else if score <= -DECIDED_BOUND {
        score + ply as Score
    } else {
        score
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{MoveKind, Square};
    use crate::search::{mate_in, mated_in};

    fn mv(from: Square, to: Square) -> Move {
        Move::new(from, to, MoveKind::Quiet)
    }

    /// Tablebase scores move with the distance like mates; a bound of
    /// that size which counts no plies comes back at most as large as a
    /// tablebase win, never as a mate.
    #[test]
    fn tablebase_scores_count_from_the_position() {
        use super::super::{is_mate_score, tablebase_win_in};
        for (stored, asked) in [(0, 0), (3, 9), (20, 4), (MAX_PLY, 0)] {
            let win = to_table(tablebase_win_in(stored), stored);
            assert_eq!(from_table(win, asked), tablebase_win_in(asked));
            let loss = to_table(-tablebase_win_in(stored), stored);
            assert_eq!(from_table(loss, asked), -tablebase_win_in(asked));
        }
        for score in DECIDED_BOUND..MATE_BOUND {
            for ply in [0, 1, 10, MAX_PLY] {
                assert!(!is_mate_score(to_table(score, ply)));
                assert!(!is_mate_score(to_table(-score, ply)));
                assert!(!is_mate_score(from_table(to_table(score, ply), 0)));
            }
        }
    }

    #[test]
    fn data_comes_back_as_it_was_packed() {
        let moves = [
            None,
            Some(mv(Square::A1, Square::B1)),
            Some(mv(Square::H8, Square::G8)),
            Some(Move::new(
                Square::H7,
                Square::G8,
                MoveKind::PromotionCapture(crate::board::PieceKind::Queen),
            )),
        ];
        let scores = [-super::super::INFINITY, -1, 0, 1, super::super::INFINITY];
        for best in moves {
            for score in scores {
                for depth in [0, 1, MAX_PLY as u8, u8::MAX] {
                    for bound in [Bound::Exact, Bound::Lower, Bound::Upper] {
                        let data = Data::new(best, score, depth, bound, 0);
                        for data in [data, data.with_age(AGES - 1), data.with_age(5).with_age(2)] {
                            assert_eq!(
                                (data.best(), data.score(), data.depth(), data.bound()),
                                (best, score, depth, Some(bound))
                            );
                            assert!(data != Data::EMPTY);
                        }
                        assert_eq!(data.age(), 0);
                        assert_eq!(data.with_age(AGES - 1).age(), AGES - 1);
                        assert_eq!(data.with_age(5).with_age(2).age(), 2);
                    }
                }
            }
        }
        assert_eq!(Data::EMPTY.bound(), None);
    }

    #[test]
    fn sizes() {
        // 65,536 slots to the mebibyte, and a power of two always.
        assert_eq!(TranspositionTable::new(1).unwrap().len(), 65_536);
        assert_eq!(TranspositionTable::new(16).unwrap().len(), 1 << 20);
        assert_eq!(TranspositionTable::new(3).unwrap().len(), 2 * 65_536);
        // Nothing asked for is still a table, of one bucket.
        let least = TranspositionTable::new(0).unwrap();
        assert_eq!(least.len(), 4);
        assert!(!least.is_empty());
        // More than any machine has is refused, not died of.
        assert!(TranspositionTable::new(u32::MAX).is_none());
    }

    #[test]
    fn what_is_stored_is_found_and_nothing_else() {
        let mut table = TranspositionTable::new(1).unwrap();
        assert_eq!(table.probe(42, 0), None);
        // A hash of 0 is not mistaken for an empty slot, nor found in one.
        assert_eq!(table.probe(0, 0), None);
        let best = Some(mv(Square::E2, Square::E4));
        table.store(42, 3, 5, 17, Bound::Lower, best);
        let entry = Entry {
            depth: 5,
            score: 17,
            bound: Bound::Lower,
            best,
        };
        assert_eq!(table.probe(42, 9), Some(entry));
        table.store(0, 0, 1, -3, Bound::Exact, None);
        assert_eq!(table.probe(0, 0).unwrap().score, -3);
        // Another position that wants the same bucket is not given this one.
        let same_slot = 42 + table.len() as u64;
        assert_eq!(table.probe(same_slot, 0), None);
        table.clear();
        assert_eq!(table.probe(42, 0), None);
        assert_eq!(table.probe(0, 0), None);
    }

    #[test]
    fn hashfull_counts_used_slots_per_thousand() {
        let mut table = TranspositionTable::new(1).unwrap();
        assert_eq!(table.hashfull(), 0);
        // One slot in each of the first 250 buckets, which are the first
        // thousand slots.
        for key in 0..250 {
            table.store(key, 0, 1, 0, Bound::Exact, None);
        }
        assert_eq!(table.hashfull(), 250);
        // The same positions again fill nothing more, and slots beyond the
        // sample are not counted.
        for key in (0..250).chain(1_000..2_000) {
            table.store(key, 0, 2, 0, Bound::Exact, None);
        }
        assert_eq!(table.hashfull(), 250);
        for bucket in 0..250 {
            for key in rivals(&table, bucket).take(WAYS) {
                table.store(key, 0, 1, 0, Bound::Exact, None);
            }
        }
        assert_eq!(table.hashfull(), 1000);
        // For the next search all of it is old, until it is met again.
        table.new_search();
        assert_eq!(table.hashfull(), 0);
        for key in 0..125 {
            table.store(key, 0, 1, 0, Bound::Exact, None);
        }
        assert_eq!(table.hashfull(), 125);
        table.clear();
        assert_eq!(table.hashfull(), 0);
        // A table smaller than the sample: all of it is counted.
        let mut least = TranspositionTable::new(0).unwrap();
        assert_eq!(least.hashfull(), 0);
        least.store(9, 0, 1, 0, Bound::Upper, None);
        assert_eq!(least.hashfull(), 250);
    }

    #[test]
    fn replacement() {
        let mut table = TranspositionTable::new(1).unwrap();
        let (first, second) = (mv(Square::E2, Square::E4), mv(Square::D2, Square::D4));
        table.store(7, 0, 6, 10, Bound::Exact, Some(first));
        // The same position searched less deep does not displace it.
        table.store(7, 0, 4, 99, Bound::Upper, Some(second));
        assert_eq!(table.probe(7, 0).unwrap().score, 10);
        // As deep or deeper does, and a result without a move keeps the
        // move that was known.
        table.store(7, 0, 6, 20, Bound::Upper, None);
        let entry = table.probe(7, 0).unwrap();
        assert_eq!(
            (entry.score, entry.bound, entry.best),
            (20, Bound::Upper, Some(first))
        );
        table.store(7, 0, 8, 30, Bound::Lower, Some(second));
        assert_eq!(table.probe(7, 0).unwrap().best, Some(second));
        // Another position with the same bucket takes a slot of its own and
        // does not inherit the move.
        let other = 7 + table.len() as u64;
        table.store(other, 0, 1, -5, Bound::Exact, None);
        assert_eq!(table.probe(7, 0).unwrap().best, Some(second));
        assert_eq!(table.probe(other, 0).unwrap().best, None);
    }

    /// The hashes of positions that share the bucket of `first`.
    fn rivals(table: &TranspositionTable, first: u64) -> impl Iterator<Item = u64> + use<> {
        let step = (table.len() / WAYS) as u64;
        (0..).map(move |n| first + n * step)
    }

    /// Four positions share a bucket in peace; a fifth takes the place of
    /// the one searched least deep, wherever it is.
    #[test]
    fn a_full_bucket_gives_up_its_shallowest_result() {
        let mut table = TranspositionTable::new(1).unwrap();
        let keys: Vec<u64> = rivals(&table, 7).take(5).collect();
        for (&key, depth) in keys.iter().zip([6, 9, 3, 8]) {
            table.store(key, 0, depth, 10, Bound::Exact, None);
        }
        for &key in &keys[..4] {
            assert!(table.probe(key, 0).is_some());
        }
        // Even a result shallower than all of them is taken in: it is what
        // the search is working on.
        table.store(keys[4], 0, 1, 10, Bound::Exact, None);
        let left: Vec<bool> = keys
            .iter()
            .map(|&key| table.probe(key, 0).is_some())
            .collect();
        assert_eq!(left, [true, true, false, true, true]);
    }

    /// A result loses worth with every search begun since: a deep one of an
    /// earlier search gives way before a shallow one of this search, and one
    /// that this search has come upon again counts as its own.
    #[test]
    fn old_results_give_way_first() {
        let mut table = TranspositionTable::new(1).unwrap();
        let keys: Vec<u64> = rivals(&table, 7).take(6).collect();
        table.store(keys[0], 0, 10, 1, Bound::Exact, None);
        table.store(keys[1], 0, 10, 1, Bound::Exact, None);
        table.new_search();
        table.new_search();
        table.store(keys[2], 0, 2, 1, Bound::Exact, None);
        table.store(keys[3], 0, 2, 1, Bound::Exact, None);
        // Met again, less deep: the deep result stays and is young again.
        table.store(keys[0], 0, 4, 99, Bound::Upper, None);
        let entry = table.probe(keys[0], 0).unwrap();
        assert_eq!((entry.depth, entry.score), (10, 1));
        table.store(keys[4], 0, 2, 1, Bound::Exact, None);
        assert_eq!(table.probe(keys[1], 0), None);
        for key in [keys[0], keys[2], keys[3], keys[4]] {
            assert!(table.probe(key, 0).is_some());
        }
    }

    /// The number of the search starts again from 0 after 64: the result of
    /// the search before is still one search old there, not 63 young.
    #[test]
    fn ages_go_round() {
        let mut table = TranspositionTable::new(1).unwrap();
        for _ in 0..AGES - 1 {
            table.new_search();
        }
        let data = Data::new(None, 0, 20, Bound::Exact, table.age);
        assert_eq!(data.worth(table.age), 20);
        table.new_search();
        assert_eq!(table.age, 0);
        assert_eq!(data.worth(table.age), 20 - AGE_PENALTY);
    }

    /// A position whose hash is 0 shares its key with the empty slots.
    #[test]
    fn the_hash_0_has_one_slot_like_any_other() {
        let mut table = TranspositionTable::new(1).unwrap();
        table.store(0, 0, 5, 1, Bound::Exact, None);
        table.store(0, 0, 6, 2, Bound::Exact, None);
        assert_eq!(table.probe(0, 0).unwrap().score, 2);
        assert_eq!(
            table.buckets[0]
                .0
                .iter()
                .filter(|slot| slot.data != Data::EMPTY)
                .count(),
            1
        );
    }

    /// A mate found three plies below a position that is four plies from
    /// the root is a mate seven plies from the root. Met again two plies
    /// from another root, it is a mate five plies from that one.
    #[test]
    fn mate_scores_are_kept_as_distances_from_the_position() {
        let mut table = TranspositionTable::new(1).unwrap();
        table.store(1, 4, 9, mate_in(7), Bound::Exact, None);
        assert_eq!(table.probe(1, 4).unwrap().score, mate_in(7));
        assert_eq!(table.probe(1, 2).unwrap().score, mate_in(5));
        table.store(2, 4, 9, mated_in(8), Bound::Exact, None);
        assert_eq!(table.probe(2, 10).unwrap().score, mated_in(14));
        // Ordinary scores are not touched, and the deepest ply fits.
        table.store(3, MAX_PLY, MAX_PLY as u32, -250, Bound::Upper, None);
        let entry = table.probe(3, 0).unwrap();
        assert_eq!((entry.score, entry.depth), (-250, MAX_PLY as u32));
        table.store(4, MAX_PLY, 1, mated_in(MAX_PLY), Bound::Exact, None);
        assert_eq!(table.probe(4, MAX_PLY).unwrap().score, mated_in(MAX_PLY));
    }
}
