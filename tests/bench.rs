// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The bench's node counts, pinned.
//!
//! A count changes only when what the search does changes: a pure speed
//! change must leave both alone. When a search change is made on purpose,
//! the new counts go here in the same commit, and into
//! `docs/testing/bench-history.md`.

use vyvrael::bench::{
    BENCH_DEPTH, BENCH_POSITIONS, QUICK_DEPTH, QUICK_POSITIONS, bench, quick_bench,
};

/// The count of `vyvrael bench` at the default depth, over the forty
/// positions of queued task 2 (from 2026-11-29).
const BENCH_NODES: u64 = 6_413_409;

/// The count of the quick bench, the seven positions at depth 4 that were
/// the bench until queued task 2. It was 16,611,416 from 2026-11-22 until
/// milestone 7 began to change the search; `docs/testing/bench-history.md`
/// has every value since.
const QUICK_NODES: u64 = 20_290;

#[test]
fn the_bench_node_count_is_pinned() {
    assert_eq!(BENCH_DEPTH, 9);
    assert_eq!(BENCH_POSITIONS.len(), 40);
    assert_eq!(bench(BENCH_DEPTH).nodes, BENCH_NODES);
}

#[test]
fn the_quick_bench_node_count_is_pinned() {
    assert_eq!(QUICK_DEPTH, 4);
    assert_eq!(QUICK_POSITIONS.len(), 7);
    assert_eq!(quick_bench().nodes, QUICK_NODES);
}
