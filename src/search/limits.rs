// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Limits on how long a search may run.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// When a search should stop. Any combination may be set; the search stops
/// at whichever comes first. With nothing set it runs until it is told to
/// stop or reaches the maximum depth.
///
/// For reproducible results use `depth` or `nodes`, never `deadline`: how
/// far a search gets in a given time depends on the machine and on what else
/// it is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Limits {
    /// Search no deeper than this many plies.
    pub depth: Option<u32>,
    /// Visit no more than about this many positions. The search stops at the
    /// first position it would visit beyond the limit.
    pub nodes: Option<u64>,
    /// Stop once this moment has passed. Checked every 1,024 positions, so
    /// the search overruns it slightly.
    pub deadline: Option<Instant>,
    /// Stop once a mate in this many moves or fewer has been found for the
    /// side to move (UCI `go mate`). Looked at after each iteration; a
    /// search with no other limit goes on until it finds one.
    pub mate: Option<u32>,
}

impl Limits {
    /// No limits: search until stopped.
    pub const NONE: Limits = Limits {
        depth: None,
        nodes: None,
        deadline: None,
        mate: None,
    };

    /// Search to exactly this depth.
    #[must_use]
    pub const fn depth(depth: u32) -> Limits {
        Limits {
            depth: Some(depth),
            ..Limits::NONE
        }
    }

    /// Search about this many positions.
    #[must_use]
    pub const fn nodes(nodes: u64) -> Limits {
        Limits {
            nodes: Some(nodes),
            ..Limits::NONE
        }
    }

    /// Search until a mate in `moves` moves or fewer is found.
    #[must_use]
    pub const fn mate(moves: u32) -> Limits {
        Limits {
            mate: Some(moves),
            ..Limits::NONE
        }
    }

    /// Search until `deadline`.
    #[must_use]
    pub const fn until(deadline: Instant) -> Limits {
        Limits {
            deadline: Some(deadline),
            ..Limits::NONE
        }
    }
}

/// A deadline that another thread can set, move or clear while a search
/// runs (see `Search::with_deadline_cell`). This is how a search started
/// without a clock (UCI `go ponder`) is given one later (`ponderhit`).
///
/// It holds the deadline as nanoseconds since the moment it was made, in
/// one atomic word, so it needs no lock.
#[derive(Debug)]
pub struct DeadlineCell {
    /// The moment the stored nanoseconds count from.
    epoch: Instant,
    /// Nanoseconds after `epoch`, or [`DeadlineCell::UNSET`] for none.
    at: AtomicU64,
}

impl DeadlineCell {
    /// The stored value that means no deadline.
    const UNSET: u64 = u64::MAX;

    /// A cell with no deadline.
    #[must_use]
    pub fn new() -> DeadlineCell {
        DeadlineCell {
            epoch: Instant::now(),
            at: AtomicU64::new(DeadlineCell::UNSET),
        }
    }

    /// Sets the deadline, or clears it with `None`. A moment before the cell
    /// was made is stored as that moment: it has passed either way.
    pub fn set(&self, deadline: Option<Instant>) {
        let value = deadline.map_or(DeadlineCell::UNSET, |at| {
            let nanos = at.saturating_duration_since(self.epoch).as_nanos();
            u64::try_from(nanos).map_or(DeadlineCell::UNSET - 1, |n| n.min(DeadlineCell::UNSET - 1))
        });
        self.at.store(value, Ordering::Release);
    }

    /// The deadline, if one is set.
    #[must_use]
    pub fn get(&self) -> Option<Instant> {
        match self.at.load(Ordering::Acquire) {
            DeadlineCell::UNSET => None,
            nanos => self.epoch.checked_add(Duration::from_nanos(nanos)),
        }
    }
}

/// The deadline that applies: the earlier of `fixed` (from the limits) and
/// the one in `cell`, if either is set.
#[must_use]
pub fn earlier_deadline(fixed: Option<Instant>, cell: Option<&DeadlineCell>) -> Option<Instant> {
    let moved = cell.and_then(DeadlineCell::get);
    match (fixed, moved) {
        (Some(fixed), Some(moved)) => Some(fixed.min(moved)),
        (fixed, moved) => fixed.or(moved),
    }
}

impl Default for DeadlineCell {
    fn default() -> DeadlineCell {
        DeadlineCell::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deadline_cell_holds_what_it_is_given() {
        let cell = DeadlineCell::new();
        assert_eq!(cell.get(), None);
        let soon = Instant::now() + Duration::from_millis(250);
        cell.set(Some(soon));
        assert_eq!(cell.get(), Some(soon));
        cell.set(None);
        assert_eq!(cell.get(), None);
        assert_eq!(DeadlineCell::default().get(), None);
    }

    #[test]
    fn the_earlier_deadline_applies() {
        // The cell first: a moment before it was made is stored as that
        // moment (see the next test), which would not be `now`.
        let cell = DeadlineCell::new();
        let now = Instant::now();
        let later = now + Duration::from_secs(1);
        assert_eq!(earlier_deadline(None, None), None);
        assert_eq!(earlier_deadline(None, Some(&cell)), None);
        assert_eq!(earlier_deadline(Some(later), Some(&cell)), Some(later));
        cell.set(Some(now));
        assert_eq!(earlier_deadline(None, Some(&cell)), Some(now));
        assert_eq!(earlier_deadline(Some(later), Some(&cell)), Some(now));
        cell.set(Some(later));
        assert_eq!(earlier_deadline(Some(now), Some(&cell)), Some(now));
        assert_eq!(earlier_deadline(Some(now), None), Some(now));
    }

    #[test]
    fn a_deadline_before_the_cell_was_made_has_passed() {
        let before = Instant::now();
        let cell = DeadlineCell::new();
        cell.set(Some(before));
        let stored = cell.get().expect("a deadline was set");
        assert!(stored <= Instant::now());
        assert!(stored >= before);
    }

    #[test]
    fn constructors_set_one_limit_each() {
        assert_eq!(Limits::default(), Limits::NONE);
        assert_eq!(Limits::depth(5).depth, Some(5));
        assert_eq!(Limits::depth(5).nodes, None);
        assert_eq!(Limits::nodes(1000).nodes, Some(1000));
        assert_eq!(Limits::nodes(1000).deadline, None);
        let soon = Instant::now();
        assert_eq!(Limits::until(soon).deadline, Some(soon));
        assert_eq!(Limits::until(soon).depth, None);
        assert_eq!(Limits::mate(3).mate, Some(3));
        assert_eq!(Limits::mate(3).depth, None);
        assert_eq!(Limits::depth(5).mate, None);
        assert_ne!(Limits::mate(3), Limits::NONE);
    }

    #[test]
    fn limits_can_be_combined() {
        let both = Limits {
            nodes: Some(10),
            ..Limits::depth(3)
        };
        assert_eq!(
            (both.depth, both.nodes, both.deadline),
            (Some(3), Some(10), None)
        );
    }
}
