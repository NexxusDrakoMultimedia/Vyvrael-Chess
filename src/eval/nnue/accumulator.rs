// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Input features and the accumulator: the hidden layer before its
//! activation, once from each side's point of view.

use super::network::{INPUTS, Network};
use crate::board::{Color, Piece, PieceKind, Position, Square};

/// The most pieces a position can have. The loader's overflow check
/// ([`Network::from_parts`]) counts on it.
pub const MAX_PIECES: usize = 32;

/// The input feature that says `piece` stands on `square`, as seen by
/// `perspective`: a number below [`INPUTS`].
///
/// A perspective sees its own pieces first (features 0 to 383) and the
/// other side's after (384 to 767), six kinds of 64 squares each, pawn to
/// king. Black sees the board flipped top to bottom, so a position and its
/// colour-swapped mirror give each side the features the other had.
#[must_use]
pub const fn feature_index(perspective: Color, piece: Piece, square: Square) -> usize {
    let (theirs, seen) = match perspective {
        Color::White => (matches!(piece.color, Color::Black), square.index()),
        Color::Black => (matches!(piece.color, Color::White), square.index() ^ 56),
    };
    (theirs as usize) * (INPUTS / 2) + piece.kind.index() * Square::COUNT + seen
}

/// The hidden layer's sums for one position, before the activation: one
/// half per perspective, each the feature biases plus the weight row of
/// every feature that is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accumulator {
    halves: [Vec<i16>; Color::COUNT],
}

impl Accumulator {
    /// The accumulator of an empty board: the biases, for both
    /// perspectives.
    #[must_use]
    pub fn new(net: &Network) -> Self {
        Self {
            halves: [net.feature_biases().to_vec(), net.feature_biases().to_vec()],
        }
    }

    /// Computes the accumulator of `pos` from scratch.
    ///
    /// No sum can overflow for a position of at most [`MAX_PIECES`]
    /// pieces, which every position read from a FEN or reached by legal
    /// moves is: [`Network::from_parts`] refuses a net that could.
    #[must_use]
    pub fn from_position(net: &Network, pos: &Position) -> Self {
        let mut accumulator = Self::new(net);
        accumulator.add_pieces(net, pos);
        accumulator
    }

    /// Makes this the accumulator of `pos`, from scratch, without
    /// allocating.
    ///
    /// # Panics
    ///
    /// Panics if this accumulator was made for a network of another width.
    pub fn refresh(&mut self, net: &Network, pos: &Position) {
        for half in &mut self.halves {
            half.copy_from_slice(net.feature_biases());
        }
        self.add_pieces(net, pos);
    }

    /// Makes this the accumulator of `after`, given `parent`, the
    /// accumulator of `before`: a copy of the parent with the weight rows
    /// of the pieces that left a square taken off and those of the pieces
    /// that arrived on one added. It does not allocate.
    ///
    /// The two positions are compared piece by piece, so any pair will do:
    /// a move of any kind (a capture, castling, en passant and a promotion
    /// included), a null move, or positions further apart. The pieces that
    /// left come off first, so no sum passes through a state with more
    /// pieces on than either position has.
    ///
    /// # Panics
    ///
    /// Panics if `parent` or this accumulator was made for a network of
    /// another width.
    pub fn advance_from(
        &mut self,
        net: &Network,
        parent: &Accumulator,
        before: &Position,
        after: &Position,
    ) {
        for (half, from) in self.halves.iter_mut().zip(&parent.halves) {
            half.copy_from_slice(from);
        }
        for arrived in [false, true] {
            for color in Color::ALL {
                for kind in PieceKind::ALL {
                    let (was, is) = (before.pieces_of(color, kind), after.pieces_of(color, kind));
                    let changed = if arrived { is & !was } else { was & !is };
                    for square in changed {
                        self.change(net, Piece::new(color, kind), square, arrived);
                    }
                }
            }
        }
    }

    /// Adds the weight rows of every piece of `pos`.
    fn add_pieces(&mut self, net: &Network, pos: &Position) {
        for color in Color::ALL {
            for kind in PieceKind::ALL {
                for square in pos.pieces_of(color, kind) {
                    self.change(net, Piece::new(color, kind), square, true);
                }
            }
        }
    }

    /// Adds (`arrived`) or takes off the weight rows of one piece on one
    /// square, for both perspectives.
    fn change(&mut self, net: &Network, piece: Piece, square: Square, arrived: bool) {
        let hidden = net.hidden();
        for perspective in Color::ALL {
            let row = feature_index(perspective, piece, square) * hidden;
            let weights = &net.feature_weights()[row..row + hidden];
            let half = &mut self.halves[perspective.index()];
            assert_eq!(half.len(), hidden, "an accumulator of another network");
            if arrived {
                for (sum, weight) in half.iter_mut().zip(weights) {
                    *sum += weight;
                }
            } else {
                for (sum, weight) in half.iter_mut().zip(weights) {
                    *sum -= weight;
                }
            }
        }
    }

    /// The sums as `perspective` sees the position: `hidden` values.
    #[must_use]
    pub fn half(&self, perspective: Color) -> &[i16] {
        &self.halves[perspective.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::test_stream;

    const POSITIONS: [&str; 6] = [
        crate::board::START_FEN,
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        "rnbqkbnr/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3",
        "8/8/8/4k3/8/8/4P3/K7 b - - 3 40",
    ];

    fn fen(text: &str) -> Position {
        Position::from_fen(text).unwrap()
    }

    fn flipped(square: Square) -> Square {
        Square::new(square.file(), 7 - square.rank())
    }

    /// The pieces of `pos` with the colours swapped and the board flipped
    /// top to bottom. Only the pieces matter to an accumulator.
    fn swap_colours(pos: &Position) -> Position {
        let mut swapped = Position::empty();
        for square in Square::all() {
            if let Some(piece) = pos.piece_at(square) {
                swapped.put_piece(flipped(square), Piece::new(piece.color.flip(), piece.kind));
            }
        }
        swapped
    }

    /// A net of one hidden unit with the given weight for each feature.
    fn one_unit(weight: impl Fn(usize) -> i16, bias: i16) -> Network {
        let weights = (0..INPUTS).map(weight).collect();
        Network::from_parts(1, weights, vec![bias], vec![0, 0], 0).unwrap()
    }

    #[test]
    fn feature_indices_are_the_documented_ones() {
        let at = |text: &str| text.parse::<Square>().unwrap();
        let white_pawn = Piece::new(Color::White, PieceKind::Pawn);
        let black_king = Piece::new(Color::Black, PieceKind::King);
        assert_eq!(feature_index(Color::White, white_pawn, at("a1")), 0);
        assert_eq!(feature_index(Color::White, white_pawn, at("a2")), 8);
        assert_eq!(feature_index(Color::Black, white_pawn, at("a2")), 384 + 48);
        assert_eq!(
            feature_index(Color::White, black_king, at("e8")),
            384 + 320 + 60
        );
        assert_eq!(feature_index(Color::Black, black_king, at("e8")), 320 + 4);
        assert_eq!(feature_index(Color::White, black_king, at("h8")), 767);
    }

    #[test]
    fn each_perspective_numbers_every_feature_once() {
        for perspective in Color::ALL {
            let mut seen = [false; INPUTS];
            for color in Color::ALL {
                for kind in PieceKind::ALL {
                    for square in Square::all() {
                        let piece = Piece::new(color, kind);
                        let index = feature_index(perspective, piece, square);
                        assert!(!seen[index], "{perspective:?} {piece:?} {square:?}");
                        seen[index] = true;
                        // The other side sees the mirrored piece the same way.
                        let mirrored = Piece::new(color.flip(), kind);
                        assert_eq!(
                            index,
                            feature_index(perspective.flip(), mirrored, flipped(square))
                        );
                    }
                }
            }
            assert!(seen.iter().all(|&used| used));
        }
    }

    #[test]
    fn an_empty_board_is_the_biases() {
        let net = Network::random(8, &mut test_stream(0));
        let accumulator = Accumulator::from_position(&net, &Position::empty());
        assert_eq!(accumulator.half(Color::White), net.feature_biases());
        assert_eq!(accumulator.half(Color::Black), net.feature_biases());
    }

    /// With a weight of 1 for an own piece and 100 for one of the other
    /// side's, the sum counts both.
    #[test]
    fn each_half_tells_its_own_pieces_from_the_others() {
        let net = one_unit(|feature| if feature < 384 { 1 } else { 100 }, 7);
        let count = |text: &str| {
            let accumulator = Accumulator::from_position(&net, &fen(text));
            (
                accumulator.half(Color::White)[0],
                accumulator.half(Color::Black)[0],
            )
        };
        assert_eq!(count(POSITIONS[0]), (7 + 16 + 1600, 7 + 16 + 1600));
        // White has two pieces, Black one.
        assert_eq!(count(POSITIONS[5]), (7 + 2 + 100, 7 + 1 + 200));
    }

    /// A weight that names its feature picks out single pieces: the sum
    /// for one piece is its feature's number.
    #[test]
    fn a_piece_turns_on_its_own_feature() {
        let net = one_unit(|feature| i16::try_from(feature).unwrap(), 0);
        for color in Color::ALL {
            for kind in PieceKind::ALL {
                for square in Square::all() {
                    let piece = Piece::new(color, kind);
                    let mut pos = Position::empty();
                    pos.put_piece(square, piece);
                    let accumulator = Accumulator::from_position(&net, &pos);
                    for perspective in Color::ALL {
                        let feature = feature_index(perspective, piece, square);
                        assert_eq!(
                            usize::try_from(accumulator.half(perspective)[0]),
                            Ok(feature)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_colour_swapped_mirror_exchanges_the_halves() {
        let net = Network::random(16, &mut test_stream(1));
        for text in POSITIONS {
            let pos = fen(text);
            let accumulator = Accumulator::from_position(&net, &pos);
            let mirrored = Accumulator::from_position(&net, &swap_colours(&pos));
            assert_eq!(
                accumulator.half(Color::White),
                mirrored.half(Color::Black),
                "{text}"
            );
            assert_eq!(
                accumulator.half(Color::Black),
                mirrored.half(Color::White),
                "{text}"
            );
            assert_ne!(
                accumulator.half(Color::White),
                net.feature_biases(),
                "{text}"
            );
        }
    }

    /// Walks the legal moves `depth` plies deep as the search does, each
    /// move on a copy, and checks every child's accumulator, worked out
    /// from its parent's, against one made from scratch. Returns the
    /// number of moves checked.
    fn walk(net: &Network, pos: &Position, parent: &Accumulator, depth: u32) -> u64 {
        let mut checked = 0;
        let mut child = Accumulator::new(net);
        for &mv in &crate::movegen::legal_moves(pos) {
            let mut next = pos.clone();
            let _undo = next.make_move(mv);
            child.advance_from(net, parent, pos, &next);
            assert_eq!(
                child,
                Accumulator::from_position(net, &next),
                "{mv} in {}",
                pos.to_fen()
            );
            checked += 1;
            if depth > 1 {
                checked += walk(net, &next, &child, depth - 1);
            }
        }
        checked
    }

    /// Every kind of move: the walks reach captures, double pushes, en
    /// passant, castling on both sides for both colours and promotions
    /// with and without a capture.
    #[test]
    fn an_advanced_accumulator_equals_one_made_from_scratch() {
        let net = Network::random(16, &mut test_stream(3));
        let roots = [
            (crate::board::START_FEN, 3),
            (
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                3,
            ),
            (
                "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
                3,
            ),
            (
                "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
                3,
            ),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 4),
            ("r3k2r/8/8/3pP3/8/8/8/R3K2R w KQkq d6 0 2", 3),
            ("4k3/P6P/8/8/8/8/p6p/R3K2R b KQ - 0 1", 3),
        ];
        let mut checked = 0;
        for (text, depth) in roots {
            let pos = fen(text);
            checked += walk(&net, &pos, &Accumulator::from_position(&net, &pos), depth);
        }
        assert!(checked > 150_000, "only {checked} moves checked");
    }

    /// Long random games, so that an error which only shows after many
    /// updates on top of one another would be seen: the accumulator is
    /// never made afresh along the way.
    #[test]
    fn accumulators_stay_right_over_whole_random_games() {
        let net = Network::random(16, &mut test_stream(4));
        let mut rng = test_stream(5);
        let mut plies = 0;
        for _game in 0..20 {
            let mut pos = Position::startpos();
            let mut current = Accumulator::from_position(&net, &pos);
            let mut child = Accumulator::new(&net);
            for _ply in 0..300 {
                let moves = crate::movegen::legal_moves(&pos);
                let count = moves.into_iter().count() as u64;
                if count == 0 {
                    break;
                }
                let pick = rng.next_below(count) as usize;
                let mv = *moves.into_iter().nth(pick).unwrap();
                let before = pos.clone();
                let _undo = pos.make_move(mv);
                child.advance_from(&net, &current, &before, &pos);
                std::mem::swap(&mut current, &mut child);
                assert_eq!(
                    current,
                    Accumulator::from_position(&net, &pos),
                    "{}",
                    pos.to_fen()
                );
                plies += 1;
            }
        }
        assert!(plies > 2_000, "only {plies} plies played");
    }

    #[test]
    fn a_null_move_and_a_refresh_leave_the_right_sums() {
        let net = Network::random(16, &mut test_stream(6));
        let pos = fen(POSITIONS[1]);
        let parent = Accumulator::from_position(&net, &pos);
        let mut passed = pos.clone();
        passed.make_null_move();
        let mut child = Accumulator::new(&net);
        child.advance_from(&net, &parent, &pos, &passed);
        assert_eq!(child, parent);
        // Any two positions will do, however far apart.
        let other = fen(POSITIONS[5]);
        child.advance_from(&net, &parent, &pos, &other);
        assert_eq!(child, Accumulator::from_position(&net, &other));
        child.refresh(&net, &pos);
        assert_eq!(child, parent);
    }

    /// The sums against a second way of adding them up: unit by unit,
    /// square by square, in 32-bit arithmetic.
    #[test]
    fn the_sums_match_a_square_by_square_reference() {
        let net = Network::random(16, &mut test_stream(2));
        for text in POSITIONS {
            let pos = fen(text);
            let accumulator = Accumulator::from_position(&net, &pos);
            for perspective in Color::ALL {
                for unit in 0..net.hidden() {
                    let mut sum = i32::from(net.feature_biases()[unit]);
                    for square in Square::all() {
                        if let Some(piece) = pos.piece_at(square) {
                            let feature = feature_index(perspective, piece, square);
                            sum += i32::from(net.feature_weights()[feature * 16 + unit]);
                        }
                    }
                    assert_eq!(
                        i32::from(accumulator.half(perspective)[unit]),
                        sum,
                        "{text}"
                    );
                }
            }
        }
    }
}
