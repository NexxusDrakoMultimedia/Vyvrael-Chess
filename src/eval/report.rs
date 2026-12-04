// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The evaluation of a position written out for a person to read.

use super::nnue::{self, Accumulator, Network};
use super::{Evaluator, HandCrafted, MAX_PHASE, relative_to};
use crate::board::Position;

/// The hand-crafted evaluation of `pos` with its parts, one line of text
/// each: the position, the evaluator's name, the material balance, the
/// piece-square balance for the middlegame and the endgame, the game phase,
/// and the total from White's point of view and from the mover's.
///
/// It evaluates only; nothing is searched. The `eval` command of the binary
/// prints these lines as they are, and the UCI loop sends them as `info
/// string` lines.
#[must_use]
pub fn report(pos: &Position) -> Vec<String> {
    let parts = HandCrafted::breakdown(pos);
    vec![
        format!("position: {pos}"),
        format!("evaluator: {}", HandCrafted.name()),
        format!("material: {:+}", parts.material),
        format!(
            "piece-square: {:+} middlegame, {:+} endgame",
            parts.piece_square.mg, parts.piece_square.eg
        ),
        format!("phase: {} of {MAX_PHASE}", parts.phase),
        format!("total for White: {:+}", parts.total),
        format!(
            "total for the side to move: {:+}",
            HandCrafted.evaluate(pos)
        ),
    ]
}

/// The evaluation of `pos` by the network `net`, three lines of text:
/// the network's hidden width, and its score from White's point of view
/// and from the mover's, in centipawns.
///
/// It evaluates only, from the position's own accumulator; nothing is
/// searched. The `eval` command of the binary and the UCI loop's `eval`
/// print these lines under those of [`report`], for the network in use:
/// the one a net file or `EvalFile` names, or the one that comes with
/// the engine.
#[must_use]
pub fn network_report(net: &Network, pos: &Position) -> Vec<String> {
    let mover = pos.side_to_move();
    let score = nnue::evaluate(net, &Accumulator::from_position(net, pos), mover);
    vec![
        format!("network: {} hidden units", net.hidden()),
        format!("network total for White: {:+}", relative_to(mover, score)),
        format!("network total for the side to move: {score:+}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::nnue::Nnue;
    use crate::eval::testing::POSITIONS;
    use crate::rng::test_stream;

    /// The network's lines give what the network's evaluator gives, from
    /// both points of view, on positions with either side to move.
    #[test]
    fn the_network_report_gives_the_evaluators_score() {
        let net = Network::random(16, &mut test_stream(0));
        let evaluator = Nnue::new(net.clone());
        let number = |line: &str| -> i32 { line.rsplit(' ').next().unwrap().parse().unwrap() };
        let mut movers = [0, 0];
        for fen in POSITIONS {
            let pos = Position::from_fen(fen).unwrap();
            let lines = network_report(&net, &pos);
            assert_eq!(lines.len(), 3);
            assert_eq!(lines[0], "network: 16 hidden units");
            let score = evaluator.evaluate(&pos);
            assert_eq!(
                lines[2],
                format!("network total for the side to move: {score:+}")
            );
            let white = relative_to(pos.side_to_move(), score);
            assert_eq!(lines[1], format!("network total for White: {white:+}"));
            assert_eq!(number(&lines[1]).abs(), number(&lines[2]).abs());
            movers[pos.side_to_move() as usize] += 1;
        }
        assert!(movers[0] > 0 && movers[1] > 0, "{movers:?}");
    }

    #[test]
    fn the_report_has_seven_lines_with_no_line_break_in_them() {
        let lines = report(&Position::startpos());
        assert_eq!(lines.len(), 7);
        assert!(lines.iter().all(|line| !line.contains('\n')));
        assert_eq!(
            lines[0],
            "position: rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        );
        assert_eq!(lines[6], "total for the side to move: +0");
    }

    /// The last two lines differ only by the point of view.
    #[test]
    fn the_totals_are_for_white_and_for_the_mover() {
        let queen_up = "4k3/8/8/8/8/8/8/Q3K3 b - - 0 1";
        let lines = report(&Position::from_fen(queen_up).unwrap());
        let number = |line: &str| -> i32 { line.rsplit(' ').next().unwrap().parse().unwrap() };
        assert!(number(&lines[5]) > 800);
        assert_eq!(number(&lines[6]), -number(&lines[5]));
    }
}
