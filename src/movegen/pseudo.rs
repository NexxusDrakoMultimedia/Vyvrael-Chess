// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Pseudo-legal move generation: every move the pieces can make by the rules
//! of movement, without yet asking whether it leaves the mover's own king
//! attacked.

use super::MoveList;
use super::castling::castling_moves;
use super::pawns::{is_pawn_move, pawn_moves};
use crate::attacks::{bishop_attacks, king_attacks, knight_attacks, queen_attacks, rook_attacks};
use crate::board::{Bitboard, Move, MoveKind, PieceKind, Position, Square};

/// Which of the pseudo-legal moves a generator adds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Wanted {
    /// Every one.
    All,
    /// Captures (en passant included) and promotions: [`noisy_moves`].
    Noisy,
    /// The others: [`quiet_moves`].
    Quiet,
}

impl Wanted {
    /// The squares a piece of the side to move may move to for these
    /// moves, out of those it attacks.
    fn targets(self, pos: &Position) -> Bitboard {
        let us = pos.side_to_move();
        match self {
            Wanted::All => !pos.occupied_by(us),
            Wanted::Noisy => pos.occupied_by(us.flip()),
            Wanted::Quiet => !pos.occupied(),
        }
    }
}

/// Adds a move from `from` to each square in `targets`: a capture where an
/// enemy piece stands, a quiet move otherwise. `targets` must not contain
/// squares occupied by the mover's own pieces.
fn push_piece_moves(list: &mut MoveList, from: Square, targets: Bitboard, enemies: Bitboard) {
    for to in targets {
        let kind = if enemies.contains(to) {
            MoveKind::Capture
        } else {
            MoveKind::Quiet
        };
        list.push(Move::new(from, to, kind));
    }
}

fn knight_moves(pos: &Position, list: &mut MoveList, wanted: Wanted) {
    let us = pos.side_to_move();
    let targets = wanted.targets(pos);
    let enemies = pos.occupied_by(us.flip());
    for from in pos.pieces_of(us, PieceKind::Knight) {
        push_piece_moves(list, from, knight_attacks(from) & targets, enemies);
    }
}

/// King steps to the eight neighbouring squares. Castling is generated
/// separately.
fn king_moves(pos: &Position, list: &mut MoveList, wanted: Wanted) {
    let us = pos.side_to_move();
    let targets = wanted.targets(pos);
    let enemies = pos.occupied_by(us.flip());
    for from in pos.pieces_of(us, PieceKind::King) {
        push_piece_moves(list, from, king_attacks(from) & targets, enemies);
    }
}

/// Bishop, rook and queen moves: slide until the edge or the first piece,
/// capturing it if it is an enemy.
fn slider_moves(pos: &Position, list: &mut MoveList, wanted: Wanted) {
    type Attacks = fn(Square, Bitboard) -> Bitboard;
    const SLIDERS: [(PieceKind, Attacks); 3] = [
        (PieceKind::Bishop, bishop_attacks),
        (PieceKind::Rook, rook_attacks),
        (PieceKind::Queen, queen_attacks),
    ];
    let us = pos.side_to_move();
    let targets = wanted.targets(pos);
    let enemies = pos.occupied_by(us.flip());
    let occupied = pos.occupied();
    for (kind, attacks) in SLIDERS {
        for from in pos.pieces_of(us, kind) {
            push_piece_moves(list, from, attacks(from, occupied) & targets, enemies);
        }
    }
}

/// Adds the pseudo-legal moves of the side to move that are `wanted`, in
/// the order of [`pseudo_legal_moves`]: each generator goes over the same
/// pieces and squares in the same order whatever is wanted, and only
/// leaves out the moves that are not, so [`noisy_moves`] and
/// [`quiet_moves`] are exactly the two parts of the full list, each in
/// its order.
fn generate(pos: &Position, wanted: Wanted) -> MoveList {
    let mut list = MoveList::new();
    pawn_moves(pos, &mut list, wanted);
    knight_moves(pos, &mut list, wanted);
    king_moves(pos, &mut list, wanted);
    if wanted != Wanted::Noisy {
        castling_moves(pos, &mut list);
    }
    slider_moves(pos, &mut list, wanted);
    list
}

/// Generates the pseudo-legal moves of the side to move.
///
/// Pseudo-legal means each move follows the piece's movement rules on this
/// board, but it may leave the mover's own king attacked. Use the legal move
/// generator when only legal moves are wanted.
///
/// Castling is the exception: its conditions (not in check, no attacked
/// square on the king's path) are fully checked during generation, so a
/// generated castling move is always legal.
#[must_use]
pub fn pseudo_legal_moves(pos: &Position) -> MoveList {
    generate(pos, Wanted::All)
}

/// The pseudo-legal captures (en passant included) and promotions of the
/// side to move, in the order of [`pseudo_legal_moves`]: the moves of
/// that list for which [`Move::is_capture`] holds or that promote.
#[must_use]
pub fn noisy_moves(pos: &Position) -> MoveList {
    generate(pos, Wanted::Noisy)
}

/// The other pseudo-legal moves of the side to move (quiet moves, double
/// pushes and castling), in the order of [`pseudo_legal_moves`]. With
/// [`noisy_moves`] they make up that list.
#[must_use]
pub fn quiet_moves(pos: &Position) -> MoveList {
    generate(pos, Wanted::Quiet)
}

/// Whether `mv` is one of the moves [`pseudo_legal_moves`] generates in
/// `pos`, worked out for that one move without generating the others.
///
/// The move must match in every respect, its kind included: a capture
/// onto an empty square, a quiet move onto a piece or a move of a piece the
/// side to move does not have is not one of them. That makes it safe to
/// try a move that comes from elsewhere, such as the transposition table,
/// whose entry may belong to another position with the same hash.
#[must_use]
pub fn is_pseudo_legal(pos: &Position, mv: Move) -> bool {
    if matches!(mv.kind(), MoveKind::KingCastle | MoveKind::QueenCastle) {
        // Rare, and every condition of castling is checked when it is
        // generated: generate it and look.
        let mut castles = MoveList::new();
        castling_moves(pos, &mut castles);
        return castles.contains(&mv);
    }
    let us = pos.side_to_move();
    let from = mv.from();
    let Some(piece) = pos.piece_at(from).filter(|piece| piece.color == us) else {
        return false;
    };
    let occupied = pos.occupied();
    let targets = match piece.kind {
        PieceKind::Pawn => return is_pawn_move(pos, mv),
        PieceKind::Knight => knight_attacks(from),
        PieceKind::King => king_attacks(from),
        PieceKind::Bishop => bishop_attacks(from, occupied),
        PieceKind::Rook => rook_attacks(from, occupied),
        PieceKind::Queen => queen_attacks(from, occupied),
    } & !pos.occupied_by(us);
    let to = mv.to();
    targets.contains(to)
        && match mv.kind() {
            MoveKind::Quiet => !occupied.contains(to),
            MoveKind::Capture => occupied.contains(to),
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pseudo-legal moves made by pieces of `kind`, as sorted UCI
    /// strings with `x` appended to captures and `+` to double pushes, so
    /// that expected lists are easy to read and the move kind is checked
    /// too.
    fn moves_of(fen: &str, kind: PieceKind) -> Vec<String> {
        let pos = Position::from_fen(fen).unwrap();
        let mut moves: Vec<String> = pseudo_legal_moves(&pos)
            .iter()
            .filter(|mv| pos.piece_at(mv.from()).unwrap().kind == kind)
            .map(|mv| match mv.kind() {
                MoveKind::Quiet => mv.to_string(),
                MoveKind::Capture => format!("{mv}x"),
                MoveKind::DoublePush => format!("{mv}+"),
                MoveKind::EnPassant => format!("{mv}ep"),
                MoveKind::KingCastle => format!("{mv}:O-O"),
                MoveKind::QueenCastle => format!("{mv}:O-O-O"),
                MoveKind::Promotion(_) => mv.to_string(),
                MoveKind::PromotionCapture(_) => format!("{mv}x"),
            })
            .collect();
        moves.sort();
        moves
    }

    #[test]
    fn knights_in_the_start_position() {
        let white = moves_of(crate::board::START_FEN, PieceKind::Knight);
        assert_eq!(white, ["b1a3", "b1c3", "g1f3", "g1h3"]);
        let black = moves_of(
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
            PieceKind::Knight,
        );
        assert_eq!(black, ["b8a6", "b8c6", "g8f6", "g8h6"]);
    }

    #[test]
    fn knight_captures_enemies_and_avoids_own_pieces() {
        // Knight e3: d5 holds a black pawn, f5 a white pawn.
        let moves = moves_of("4k3/8/8/3p1P2/8/4N3/8/4K3 w - - 0 1", PieceKind::Knight);
        assert_eq!(
            moves,
            ["e3c2", "e3c4", "e3d1", "e3d5x", "e3f1", "e3g2", "e3g4"]
        );
    }

    #[test]
    fn king_steps() {
        let alone = moves_of("4k3/8/8/8/8/8/8/4K3 w - - 0 1", PieceKind::King);
        assert_eq!(alone, ["e1d1", "e1d2", "e1e2", "e1f1", "e1f2"]);
        let black = moves_of("4k3/8/8/8/8/8/8/4K3 b - - 0 1", PieceKind::King);
        assert_eq!(black, ["e8d7", "e8d8", "e8e7", "e8f7", "e8f8"]);
        // d2 holds a black pawn, e2 a white pawn.
        let crowded = moves_of("4k3/8/8/8/8/8/3pP3/4K3 w - - 0 1", PieceKind::King);
        assert_eq!(crowded, ["e1d1", "e1d2x", "e1f1", "e1f2"]);
        let centre = moves_of("4k3/8/8/8/4K3/8/8/8 w - - 0 1", PieceKind::King);
        assert_eq!(centre.len(), 8);
    }

    /// Pseudo-legal on purpose: stepping onto an attacked square is still
    /// generated here and removed later by the legality filter.
    #[test]
    fn king_steps_ignore_attacks() {
        let moves = moves_of("4k3/8/8/8/8/8/8/r3K3 w - - 0 1", PieceKind::King);
        assert!(moves.contains(&"e1d1".to_owned()));
    }

    #[test]
    fn bishop_slides_and_stops_at_pieces() {
        // Bishop b2; a black pawn on c3 can be captured and blocks beyond.
        let moves = moves_of("4k3/8/8/8/8/2p5/1B6/4K3 w - - 0 1", PieceKind::Bishop);
        assert_eq!(moves, ["b2a1", "b2a3", "b2c1", "b2c3x"]);
    }

    #[test]
    fn rook_slides_and_stops_at_pieces() {
        // Rook a2; its own pawn on d2 blocks the rank from d2 on.
        let moves = moves_of("4k3/8/8/8/8/8/R2P4/4K3 w - - 0 1", PieceKind::Rook);
        assert_eq!(
            moves,
            [
                "a2a1", "a2a3", "a2a4", "a2a5", "a2a6", "a2a7", "a2a8", "a2b2", "a2c2"
            ]
        );
        let black = moves_of("r3k3/8/8/8/8/8/8/R3K3 b - - 0 1", PieceKind::Rook);
        assert_eq!(
            black,
            [
                "a8a1x", "a8a2", "a8a3", "a8a4", "a8a5", "a8a6", "a8a7", "a8b8", "a8c8", "a8d8"
            ]
        );
    }

    #[test]
    fn queen_moves_like_bishop_and_rook_together() {
        // Queen a1: 7 up the file, 3 along the rank before its own king, 7
        // on the long diagonal.
        let moves = moves_of("4k3/8/8/8/8/8/8/Q3K3 w - - 0 1", PieceKind::Queen);
        assert_eq!(moves.len(), 17);
        for expected in ["a1a8", "a1d1", "a1h8", "a1b2"] {
            assert!(moves.contains(&expected.to_owned()), "{expected}");
        }
        assert!(!moves.iter().any(|mv| mv.starts_with("a1e1")));
    }

    #[test]
    fn sliders_are_boxed_in_at_the_start() {
        for kind in [PieceKind::Bishop, PieceKind::Rook, PieceKind::Queen] {
            assert!(moves_of(crate::board::START_FEN, kind).is_empty());
        }
    }

    #[test]
    fn pawn_pushes_in_the_start_position() {
        let white = moves_of(crate::board::START_FEN, PieceKind::Pawn);
        assert_eq!(white.len(), 16);
        assert_eq!(white.iter().filter(|mv| mv.ends_with('+')).count(), 8);
        assert!(white.contains(&"e2e3".to_owned()));
        assert!(white.contains(&"e2e4+".to_owned()));
        let black = moves_of(
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
            PieceKind::Pawn,
        );
        assert_eq!(black.len(), 16);
        assert!(black.contains(&"e7e6".to_owned()));
        assert!(black.contains(&"e7e5+".to_owned()));
    }

    #[test]
    fn pawn_pushes_need_empty_squares() {
        // Blocked directly in front: no push at all.
        let blocked = moves_of("4k3/8/8/8/8/4p3/4P3/4K3 w - - 0 1", PieceKind::Pawn);
        assert!(blocked.is_empty());
        // Second square blocked: single push only.
        let half = moves_of("4k3/8/8/8/4p3/8/4P3/4K3 w - - 0 1", PieceKind::Pawn);
        assert_eq!(half, ["e2e3"]);
        // The same for Black.
        let black = moves_of("4k3/4p3/8/4P3/8/8/8/4K3 b - - 0 1", PieceKind::Pawn);
        assert_eq!(black, ["e7e6"]);
        let black_blocked = moves_of("4k3/4p3/4P3/8/8/8/8/4K3 b - - 0 1", PieceKind::Pawn);
        assert!(black_blocked.is_empty());
    }

    #[test]
    fn only_pawns_on_their_starting_rank_double_push() {
        let white = moves_of("4k3/8/8/8/8/4P3/P7/4K3 w - - 0 1", PieceKind::Pawn);
        assert_eq!(white, ["a2a3", "a2a4+", "e3e4"]);
        let black = moves_of("4k3/7p/4p3/8/8/8/8/4K3 b - - 0 1", PieceKind::Pawn);
        assert_eq!(black, ["e6e5", "h7h5+", "h7h6"]);
    }

    #[test]
    fn pawn_captures_go_diagonally_forward() {
        let white = moves_of("4k3/8/8/3p1p2/4P3/8/8/4K3 w - - 0 1", PieceKind::Pawn);
        assert_eq!(white, ["e4d5x", "e4e5", "e4f5x"]);
        let black = moves_of("4k3/8/8/4p3/3P1P2/8/8/4K3 b - - 0 1", PieceKind::Pawn);
        assert_eq!(black, ["e5d4x", "e5e4", "e5f4x"]);
    }

    #[test]
    fn pawns_do_not_capture_own_pieces_forwards_or_around_the_edge() {
        // d5 and f5 hold White's own pawns; e5 holds a black pawn dead ahead.
        let own = moves_of("4k3/8/8/3PpP2/4P3/8/8/4K3 w - - 0 1", PieceKind::Pawn);
        assert_eq!(own, ["d5d6", "f5f6"]);
        // Edge pawns must not capture "around" the board. The bait stands on
        // the exact square a wrapping shift would land on: one bit position
        // away in the wrong direction.
        let white_a = moves_of("4k3/8/8/8/1p6/P6p/8/4K3 w - - 0 1", PieceKind::Pawn);
        assert_eq!(white_a, ["a3a4", "a3b4x"], "bait on h3");
        let white_h = moves_of("4k3/8/8/p7/6p1/7P/8/4K3 w - - 0 1", PieceKind::Pawn);
        assert_eq!(white_h, ["h3g4x", "h3h4"], "bait on a5");
        let black_h = moves_of("4k3/8/P6p/6P1/8/8/8/4K3 b - - 0 1", PieceKind::Pawn);
        assert_eq!(black_h, ["h6g5x", "h6h5"], "bait on a6");
        let black_a = moves_of("4k3/8/p7/1P6/7P/8/8/4K3 b - - 0 1", PieceKind::Pawn);
        assert_eq!(black_a, ["a6a5", "a6b5x"], "bait on h4");
    }

    #[test]
    fn promotions_offer_all_four_pieces() {
        let white = moves_of("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1", PieceKind::Pawn);
        assert_eq!(
            white,
            [
                "a7a8b", "a7a8n", "a7a8q", "a7a8r", "a7b8bx", "a7b8nx", "a7b8qx", "a7b8rx"
            ]
        );
        let black = moves_of("4k3/8/8/8/8/8/7p/4K1N1 b - - 0 1", PieceKind::Pawn);
        assert_eq!(
            black,
            [
                "h2g1bx", "h2g1nx", "h2g1qx", "h2g1rx", "h2h1b", "h2h1n", "h2h1q", "h2h1r"
            ]
        );
    }

    #[test]
    fn a_blocked_pawn_cannot_promote() {
        let blocked = moves_of("n3k3/P7/8/8/8/8/8/4K3 w - - 0 1", PieceKind::Pawn);
        assert!(blocked.is_empty());
    }

    /// A pawn on the seventh rank makes promotions only: no plain push or
    /// plain capture is generated alongside them.
    #[test]
    fn last_rank_moves_are_always_promotions() {
        let pos = Position::from_fen("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        let pawn_moves = pseudo_legal_moves(&pos);
        let pawn_moves = pawn_moves.iter().filter(|mv| mv.from() == Square::A7);
        assert!(pawn_moves.clone().count() == 8);
        assert!(pawn_moves.clone().all(|mv| mv.promotion().is_some()));
    }

    #[test]
    fn en_passant_captures_onto_the_en_passant_square() {
        let white = moves_of("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2", PieceKind::Pawn);
        assert_eq!(white, ["e5d6ep", "e5e6"]);
        let black = moves_of("4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1", PieceKind::Pawn);
        assert_eq!(black, ["d4d3", "d4e3ep"]);
    }

    #[test]
    fn two_pawns_can_capture_en_passant() {
        let moves = moves_of("4k3/8/8/2PpP3/8/8/8/4K3 w - d6 0 2", PieceKind::Pawn);
        assert_eq!(moves, ["c5c6", "c5d6ep", "e5d6ep", "e5e6"]);
    }

    #[test]
    fn no_en_passant_without_the_square_or_a_capturer() {
        // Same pawns, but the en passant right has lapsed.
        let lapsed = moves_of("4k3/8/8/3pP3/8/8/8/4K3 w - - 0 2", PieceKind::Pawn);
        assert_eq!(lapsed, ["e5e6"]);
        // An en passant square nobody attacks (after 1. e4).
        let pos = Position::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1")
            .unwrap();
        let any = pseudo_legal_moves(&pos)
            .iter()
            .any(|mv| mv.kind() == MoveKind::EnPassant);
        assert!(!any);
        // A pawn on the far edge must not capture by wrapping. For target a6
        // a wrapping shift lands on h4; for target h3 it lands on a5.
        let edge = moves_of("4k3/8/8/p7/7P/8/8/4K3 w - a6 0 2", PieceKind::Pawn);
        assert_eq!(edge, ["h4h5"]);
        let black_edge = moves_of("4k3/8/8/p7/7P/8/8/4K3 b - h3 0 1", PieceKind::Pawn);
        assert_eq!(black_edge, ["a5a4"]);
    }

    /// The castling moves among the king's moves, as "O-O" / "O-O-O".
    fn castles(fen: &str) -> Vec<String> {
        moves_of(fen, PieceKind::King)
            .into_iter()
            .filter_map(|mv| mv.split_once(':').map(|(_, castle)| castle.to_owned()))
            .collect()
    }

    #[test]
    fn castling_both_ways_for_both_colours() {
        let white = moves_of("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", PieceKind::King);
        assert_eq!(
            white,
            [
                "e1c1:O-O-O",
                "e1d1",
                "e1d2",
                "e1e2",
                "e1f1",
                "e1f2",
                "e1g1:O-O"
            ]
        );
        let black = moves_of("r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1", PieceKind::King);
        assert!(black.contains(&"e8c8:O-O-O".to_owned()));
        assert!(black.contains(&"e8g8:O-O".to_owned()));
    }

    #[test]
    fn castling_needs_the_right() {
        assert!(castles("r3k2r/8/8/8/8/8/8/R3K2R w kq - 0 1").is_empty());
        assert_eq!(castles("r3k2r/8/8/8/8/8/8/R3K2R w Kkq - 0 1"), ["O-O"]);
        assert_eq!(castles("r3k2r/8/8/8/8/8/8/R3K2R w Qkq - 0 1"), ["O-O-O"]);
        assert_eq!(castles("r3k2r/8/8/8/8/8/8/R3K2R b KQq - 0 1"), ["O-O-O"]);
        assert!(castles("r3k2r/8/8/8/8/8/8/R3K2R b KQ - 0 1").is_empty());
    }

    #[test]
    fn castling_needs_empty_squares_between_king_and_rook() {
        // A knight on b1 blocks queenside castling even though the king
        // never touches b1.
        assert_eq!(castles("r3k2r/8/8/8/8/8/8/RN2K2R w KQkq - 0 1"), ["O-O"]);
        assert_eq!(castles("r3k2r/8/8/8/8/8/8/R2QK2R w KQkq - 0 1"), ["O-O"]);
        assert_eq!(castles("r3k2r/8/8/8/8/8/8/R3KB1R w KQkq - 0 1"), ["O-O-O"]);
        assert_eq!(castles("r3k2r/8/8/8/8/8/8/R3K1NR w KQkq - 0 1"), ["O-O-O"]);
        assert_eq!(castles("r3k1nr/8/8/8/8/8/8/R3K2R b KQkq - 0 1"), ["O-O-O"]);
        // An enemy piece in between blocks just the same.
        assert_eq!(castles("r3k2r/8/8/8/8/8/8/R3Kn1R w KQkq - 0 1"), ["O-O-O"]);
    }

    #[test]
    fn no_castling_out_of_check() {
        assert!(castles("r3k2r/8/8/8/8/8/4r3/R3K2R w KQ - 0 1").is_empty());
        assert!(castles("r3k2r/8/8/8/8/5n2/8/R3K2R w KQ - 0 1").is_empty());
    }

    /// A black rook on the seventh rank attacks one first-rank square.
    #[test]
    fn no_castling_through_or_into_an_attacked_square() {
        let f1_crossed = castles("4k3/5r2/8/8/8/8/8/R3K2R w KQ - 0 1");
        assert_eq!(f1_crossed, ["O-O-O"]);
        let g1_destination = castles("4k3/6r1/8/8/8/8/8/R3K2R w KQ - 0 1");
        assert_eq!(g1_destination, ["O-O-O"]);
        let d1_crossed = castles("4k3/3r4/8/8/8/8/8/R3K2R w KQ - 0 1");
        assert_eq!(d1_crossed, ["O-O"]);
        let c1_destination = castles("4k3/2r5/8/8/8/8/8/R3K2R w KQ - 0 1");
        assert_eq!(c1_destination, ["O-O"]);
        // b1 may be attacked: the king does not cross it.
        let b1_attacked = castles("4k3/1r6/8/8/8/8/8/R3K2R w KQ - 0 1");
        assert_eq!(b1_attacked, ["O-O-O", "O-O"]);
    }

    #[test]
    fn black_castling_respects_attacks_too() {
        assert_eq!(castles("r3k2r/8/8/8/8/8/5R2/4K3 b kq - 0 1"), ["O-O-O"]);
        assert_eq!(castles("r3k2r/8/8/8/8/8/3R4/4K3 b kq - 0 1"), ["O-O"]);
        assert_eq!(
            castles("r3k2r/8/8/8/8/8/1R6/4K3 b kq - 0 1"),
            ["O-O-O", "O-O"]
        );
        assert!(castles("r3k2r/8/8/8/8/8/4R3/4K3 b kq - 0 1").is_empty());
        // The destination squares g8 and c8.
        assert_eq!(castles("r3k2r/8/8/8/8/8/6R1/4K3 b kq - 0 1"), ["O-O-O"]);
        assert_eq!(castles("r3k2r/8/8/8/8/8/2R5/4K3 b kq - 0 1"), ["O-O"]);
    }

    #[test]
    fn knight_in_the_corner() {
        let moves = moves_of("4k3/8/8/8/8/8/8/N3K3 w - - 0 1", PieceKind::Knight);
        assert_eq!(moves, ["a1b3", "a1c2"]);
    }

    /// Every move of every kind between every pair of squares, as a move
    /// from elsewhere (the transposition table) could be.
    fn every_move() -> Vec<Move> {
        let mut kinds = vec![
            MoveKind::Quiet,
            MoveKind::DoublePush,
            MoveKind::KingCastle,
            MoveKind::QueenCastle,
            MoveKind::Capture,
            MoveKind::EnPassant,
        ];
        for piece in [
            PieceKind::Queen,
            PieceKind::Rook,
            PieceKind::Bishop,
            PieceKind::Knight,
        ] {
            kinds.push(MoveKind::Promotion(piece));
            kinds.push(MoveKind::PromotionCapture(piece));
        }
        let mut moves = Vec::new();
        for from in Square::all() {
            for to in Square::all() {
                for &kind in &kinds {
                    moves.push(Move::new(from, to, kind));
                }
            }
        }
        moves
    }

    /// Positions up to two plies from the reference positions and from
    /// positions chosen for castling, en passant and promotions, for both
    /// sides: over 5,000 of them.
    fn positions_near_the_roots() -> Vec<Position> {
        let roots = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
            // Castling through, into and out of attack; en passant by two
            // pawns; promotions with and without a capture, for both sides.
            "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1",
            "r3k2r/8/8/8/8/5b2/8/R3K2R w KQkq - 0 1",
            "4k3/8/8/2PpP3/8/8/8/4K3 w - d6 0 1",
            "4k3/8/8/8/2pPp3/8/8/4K3 b - d3 0 1",
            "1n2k1n1/2P3P1/8/8/8/8/2p3p1/1N2K1N1 w - - 0 1",
            "1n2k1n1/2P3P1/8/8/8/8/2p3p1/1N2K1N1 b - - 0 1",
        ];
        let mut positions = Vec::new();
        for fen in roots {
            let root = Position::from_fen(fen).unwrap();
            positions.push(root.clone());
            for &first in &pseudo_legal_moves(&root) {
                let mut once = root.clone();
                let _undo = once.make_move(first);
                if once.can_capture_king() {
                    continue;
                }
                positions.push(once.clone());
                for &second in &pseudo_legal_moves(&once) {
                    let mut twice = once.clone();
                    let _undo = twice.make_move(second);
                    if !twice.can_capture_king() {
                        positions.push(twice);
                    }
                }
            }
        }
        assert!(positions.len() > 5_000, "{}", positions.len());
        positions
    }

    /// `is_pseudo_legal` says yes to exactly the generated moves: every
    /// encodable move is asked about in every position of
    /// [`positions_near_the_roots`].
    #[test]
    fn is_pseudo_legal_agrees_with_the_generator() {
        let candidates = every_move();
        for pos in &positions_near_the_roots() {
            let generated = pseudo_legal_moves(pos);
            let mut accepted = 0;
            for &mv in &candidates {
                if is_pseudo_legal(pos, mv) {
                    assert!(generated.contains(&mv), "{mv:?} in {}", pos.to_fen());
                    accepted += 1;
                }
            }
            // The candidates are all different, so as many accepted as
            // generated means every generated move was accepted too.
            assert_eq!(accepted, generated.len(), "{}", pos.to_fen());
        }
    }

    /// `noisy_moves` and `quiet_moves` are the two parts of the full list,
    /// each in its order, in every position near the roots.
    #[test]
    fn noisy_and_quiet_moves_split_the_full_list_in_order() {
        let noisy = |mv: &Move| mv.is_capture() || mv.promotion().is_some();
        for pos in &positions_near_the_roots() {
            let all = pseudo_legal_moves(pos);
            let expected: Vec<Move> = all.iter().copied().filter(noisy).collect();
            assert_eq!(
                noisy_moves(pos).as_slice(),
                &expected[..],
                "{}",
                pos.to_fen()
            );
            let expected: Vec<Move> = all.iter().copied().filter(|mv| !noisy(mv)).collect();
            assert_eq!(
                quiet_moves(pos).as_slice(),
                &expected[..],
                "{}",
                pos.to_fen()
            );
        }
    }
}
