// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The bench's node counts, pinned.
//!
//! A count changes only when what the search does changes: a pure speed
//! change must leave both alone. When a search change is made on purpose,
//! the new counts go here in the same commit, and into
//! `docs/testing/bench-history.md`.

use vyvrael::bench::{
    BENCH_DEPTH, BENCH_POSITIONS, QUICK_DEPTH, QUICK_POSITIONS, bench, bench_positions_with,
    bench_with, quick_bench, random_net,
};
use vyvrael::eval::HandCrafted;
use vyvrael::eval::nnue::Nnue;
use vyvrael::uci::HASH_DEFAULT;

/// The count of `vyvrael bench` at the default depth, over the forty
/// positions of queued task 2 (from 2026-11-29), with the network that
/// comes with the engine, `vyvrael-40` (from 2026-12-05, when it was
/// accepted and `UseNNUE` went on by default).
const BENCH_NODES: u64 = 4_345_701;

/// The same with the hand-crafted evaluation, `vyvrael bench
/// --hand-crafted`: the bench's count until the first net was accepted,
/// and still what the search does with `UseNNUE` off.
const HAND_CRAFTED_BENCH_NODES: u64 = 5_248_883;

/// The count of the quick bench, the seven positions at depth 4 that were
/// the bench until queued task 2, with the network that comes with the
/// engine.
const QUICK_NODES: u64 = 16_317;

/// The same with the hand-crafted evaluation. It was 16,611,416 from
/// 2026-11-22 until milestone 7 began to change the search;
/// `docs/testing/bench-history.md` has every value since.
const HAND_CRAFTED_QUICK_NODES: u64 = 22_887;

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

/// With `UseNNUE` off the search is the one of before the network: the
/// counts the two benches had until 2026-12-05.
#[test]
fn the_hand_crafted_node_counts_are_pinned() {
    let full = bench_with(&HandCrafted, BENCH_DEPTH, HASH_DEFAULT).unwrap();
    assert_eq!(full.nodes, HAND_CRAFTED_BENCH_NODES);
    let quick =
        bench_positions_with(&HandCrafted, &QUICK_POSITIONS, QUICK_DEPTH, HASH_DEFAULT).unwrap();
    assert_eq!(quick.nodes, HAND_CRAFTED_QUICK_NODES);
}

/// The count of the quick bench searched with the bench's stand-in network
/// of 16 hidden units, recorded from this implementation. The network's
/// arithmetic is in whole numbers, so the count must be the same on every
/// machine and in every build; it changes when the search, the stand-in
/// net or the network's arithmetic changes.
const QUICK_NET_NODES: u64 = 158_568;

#[test]
fn the_quick_bench_with_the_stand_in_network_is_pinned() {
    let evaluator = Nnue::new(random_net(16));
    let count = || {
        bench_positions_with(&evaluator, &QUICK_POSITIONS, QUICK_DEPTH, HASH_DEFAULT)
            .unwrap()
            .nodes
    };
    assert_eq!(count(), QUICK_NET_NODES);
    assert_eq!(count(), QUICK_NET_NODES);
}
