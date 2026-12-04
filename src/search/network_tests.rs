// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Tests of the search with a neural network: the accumulators it keeps
//! move by move must change nothing but the speed.
//!
//! Besides what is compared here, every evaluation the search makes with a
//! network checks, in test builds, that the accumulator kept for the node
//! is the one its position has (`Search::evaluate_at`).

use super::{Limits, Search, TranspositionTable};
use crate::board::Position;
use crate::eval::nnue::{Network, Nnue};
use crate::eval::testing::POSITIONS;
use crate::eval::{Evaluator, Score};
use crate::movegen::legal_moves;
use crate::rng::test_stream;

/// The same network, but hidden from the search: it is asked for every
/// evaluation and adds up the whole board each time.
struct FromScratch(Nnue);

impl Evaluator for FromScratch {
    fn evaluate(&self, pos: &Position) -> Score {
        self.0.evaluate(pos)
    }

    fn name(&self) -> &'static str {
        "nnue from scratch"
    }
}

fn evaluators() -> (Nnue, FromScratch) {
    let net = Network::random(16, &mut test_stream(0));
    (Nnue::new(net.clone()), FromScratch(Nnue::new(net)))
}

fn fen(text: &str) -> Position {
    Position::from_fen(text).unwrap()
}

#[test]
fn only_a_network_evaluator_hands_the_search_a_network() {
    let (kept, scratch) = evaluators();
    assert!(Evaluator::network(&kept).is_some());
    assert!(Evaluator::network(&scratch).is_none());
    assert!(Evaluator::network(&crate::eval::HandCrafted).is_none());
    assert_eq!(Search::new(&kept).accumulators.len(), super::MAX_PLY + 2);
    assert!(Search::new(&scratch).accumulators.is_empty());
}

/// The same tree, node for node: the score, the move, the line and the
/// node count.
#[test]
fn a_fixed_depth_search_is_the_same_with_kept_accumulators() {
    let (kept, scratch) = evaluators();
    for text in POSITIONS {
        let pos = fen(text);
        let (mut with, mut without) = (Search::new(&kept), Search::new(&scratch));
        for depth in [1, 4] {
            let outcome = with.fixed_depth(&pos, depth);
            assert_eq!(outcome, without.fixed_depth(&pos, depth), "{text}");
            assert_eq!(with.nodes(), without.nodes(), "{text}");
            assert!(outcome.best_move.is_some(), "{text}");
        }
    }
}

/// With a table and iterative deepening, as the engine searches: one
/// `Search` used for two positions in a row, the second a move on.
#[test]
fn an_iterated_search_with_a_table_is_the_same() {
    let (kept, scratch) = evaluators();
    let run = |evaluator: &dyn Evaluator| {
        let mut table = TranspositionTable::new(1).unwrap();
        let mut search = Search::new(evaluator)
            .with_limits(Limits::depth(5))
            .with_table(&mut table);
        let mut results = Vec::new();
        let mut pos = fen(POSITIONS[1]);
        for _ in 0..2 {
            let outcome = search.iterate(&pos, &mut |_| {});
            let _undo = pos.make_move(outcome.best_move.unwrap());
            results.push((outcome, search.nodes()));
        }
        results
    };
    assert_eq!(run(&kept), run(&scratch));
}

/// A search that starts one move away from the root, as weakened play and
/// `Variety` score the root moves.
#[test]
fn reply_values_are_the_same() {
    let (kept, scratch) = evaluators();
    let pos = fen(POSITIONS[1]);
    let (mut with, mut without) = (Search::new(&kept), Search::new(&scratch));
    let mut replies = 0;
    for &mv in &legal_moves(&pos) {
        let mut next = pos.clone();
        let _undo = next.make_move(mv);
        for depth in [0, 2] {
            assert_eq!(
                with.reply_value(&next, depth),
                without.reply_value(&next, depth),
                "{mv}"
            );
            assert_eq!(with.nodes(), without.nodes(), "{mv}");
        }
        replies += 1;
    }
    assert_eq!(replies, 48);
}

/// A search that a node limit cuts short stops at the same node with the
/// same answer.
#[test]
fn a_search_cut_short_by_a_node_limit_is_the_same() {
    let (kept, scratch) = evaluators();
    let pos = fen(POSITIONS[1]);
    let run = |evaluator: &dyn Evaluator, nodes: u64| {
        let mut search = Search::new(evaluator).with_limits(Limits::nodes(nodes));
        let outcome = search.iterate(&pos, &mut |_| {});
        (outcome, search.nodes(), search.was_stopped())
    };
    for nodes in [1, 500, 20_000] {
        let result = run(&kept, nodes);
        assert_eq!(result, run(&scratch, nodes), "{nodes} nodes");
        assert!(result.0.best_move.is_some(), "{nodes} nodes");
    }
}
