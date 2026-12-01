// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Polyglot opening books: the key of a position.
//!
//! A Polyglot book finds a position by a 64-bit key made from the fixed
//! numbers of [`RANDOM64`], the same in every book and every program that
//! reads one. It is not Vyvræl's own position hash, which uses keys of its
//! own; only these numbers make a book other programs (lichess-bot among
//! them) can read.

use vyvrael::board::{Color, PieceKind, Position, Square};

use crate::random64::RANDOM64;

/// Where the castling numbers start in [`RANDOM64`].
const CASTLING: usize = 768;
/// Where the en passant numbers start.
const EN_PASSANT: usize = 772;
/// The number for White to move.
const TURN: usize = 780;

/// The Polyglot key of `pos`.
///
/// Each piece adds (by XOR) the number at `64 * kind + 8 * rank + file`,
/// with the kinds in Polyglot's order (black pawn 0, white pawn 1, black
/// knight 2, and so on to white king 11) and rank and file counted from 0;
/// each castling right adds its number; the en passant file adds its
/// number **only when a pawn of the side to move stands beside the pawn
/// that just made the double push**, whether or not the capture would be
/// legal (unlike the engine's own hash, which wants a legal capture); and
/// White to move adds the last number.
#[must_use]
pub fn key(pos: &Position) -> u64 {
    let mut key = 0;
    for square in Square::all() {
        if let Some(piece) = pos.piece_at(square) {
            let kind = match piece.kind {
                PieceKind::Pawn => 0,
                PieceKind::Knight => 1,
                PieceKind::Bishop => 2,
                PieceKind::Rook => 3,
                PieceKind::Queen => 4,
                PieceKind::King => 5,
            };
            let kind = 2 * kind + usize::from(piece.color == Color::White);
            let at = 64 * kind + 8 * usize::from(square.rank()) + usize::from(square.file());
            key ^= RANDOM64[at];
        }
    }
    let rights = pos.castling_rights();
    for (index, right) in [
        vyvrael::board::CastlingRights::kingside(Color::White),
        vyvrael::board::CastlingRights::queenside(Color::White),
        vyvrael::board::CastlingRights::kingside(Color::Black),
        vyvrael::board::CastlingRights::queenside(Color::Black),
    ]
    .into_iter()
    .enumerate()
    {
        if rights.contains(right) {
            key ^= RANDOM64[CASTLING + index];
        }
    }
    if let Some(target) = pos.en_passant() {
        // The pushed pawn stands beside the target, one rank towards the
        // side to move; a capturer would stand on that rank, a file away.
        let mover = pos.side_to_move();
        let forward: i8 = if mover == Color::White { -1 } else { 1 };
        let capturer_beside = [-1, 1].into_iter().any(|side| {
            target.offset(side, forward).is_some_and(|square| {
                pos.piece_at(square)
                    .is_some_and(|piece| piece.color == mover && piece.kind == PieceKind::Pawn)
            })
        });
        if capturer_beside {
            key ^= RANDOM64[EN_PASSANT + usize::from(target.file())];
        }
    }
    if pos.side_to_move() == Color::White {
        key ^= RANDOM64[TURN];
    }
    key
}

#[cfg(test)]
mod tests {
    use super::*;
    use vyvrael::movegen::find_legal_move;

    /// The position after `moves` (UCI notation) from the start.
    fn after(moves: &[&str]) -> Position {
        let mut pos = Position::startpos();
        for text in moves {
            let mv = find_legal_move(&pos, text).unwrap();
            let _undo = pos.make_move(mv);
        }
        pos
    }

    /// The nine test positions of the format's description and their keys.
    /// They cover the start position, pieces of both colours, an en passant
    /// square with a pawn beside it (`f7f5` after `e4e5`) and one without
    /// (after `e2e4`), castling rights lost by king moves, and a rook move.
    #[test]
    fn the_published_keys() {
        for (moves, expected) in [
            (&[][..], 0x463b_9618_1691_fc9c),
            (&["e2e4"], 0x823c_9b50_fd11_4196),
            (&["e2e4", "d7d5"], 0x0756_b944_61c5_0fb0),
            (&["e2e4", "d7d5", "e4e5"], 0x662f_afb9_65db_29d4),
            (&["e2e4", "d7d5", "e4e5", "f7f5"], 0x22a4_8b5a_8e47_ff78),
            (
                &["e2e4", "d7d5", "e4e5", "f7f5", "e1e2"],
                0x652a_607c_a3f2_42c1,
            ),
            (
                &["e2e4", "d7d5", "e4e5", "f7f5", "e1e2", "e8f7"],
                0x00fd_d303_c946_bdd9,
            ),
            (
                &["a2a4", "b7b5", "h2h4", "b5b4", "c2c4"],
                0x3c81_23ea_7b06_7637,
            ),
            (
                &["a2a4", "b7b5", "h2h4", "b5b4", "c2c4", "b4c3", "a1a3"],
                0x5c3f_9b82_9b27_9560,
            ),
        ] {
            assert_eq!(key(&after(moves)), expected, "{moves:?}");
        }
    }

    /// The en passant file counts only with a capturer beside the pushed
    /// pawn, on either side, and even when the capture would be illegal.
    #[test]
    fn en_passant_counts_only_with_a_pawn_beside() {
        let with_and_without = |with: &str, without: &str| {
            let with = Position::from_fen(with).unwrap();
            let without = Position::from_fen(without).unwrap();
            key(&with) ^ key(&without)
        };
        // A white pawn on e5 beside the black pawn that went to d5.
        let d = with_and_without(
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
            "4k3/8/8/3pP3/8/8/8/4K3 w - - 0 2",
        );
        assert_eq!(d, RANDOM64[EN_PASSANT + 3]);
        // Beside on the a-file and the h-file, from either side.
        assert_eq!(
            with_and_without(
                "4k3/8/8/pP6/8/8/8/4K3 w - a6 0 2",
                "4k3/8/8/pP6/8/8/8/4K3 w - - 0 2"
            ),
            RANDOM64[EN_PASSANT]
        );
        assert_eq!(
            with_and_without(
                "4k3/8/8/8/6pP/8/8/4K3 b - h3 0 2",
                "4k3/8/8/8/6pP/8/8/4K3 b - - 0 2"
            ),
            RANDOM64[EN_PASSANT + 7]
        );
        // No pawn beside, or one of the wrong colour: nothing.
        for (with, without) in [
            (
                "4k3/8/8/3p4/8/8/8/4K3 w - d6 0 2",
                "4k3/8/8/3p4/8/8/8/4K3 w - - 0 2",
            ),
            (
                "4k3/8/8/2pp4/8/8/8/4K3 w - d6 0 2",
                "4k3/8/8/2pp4/8/8/8/4K3 w - - 0 2",
            ),
        ] {
            assert_eq!(with_and_without(with, without), 0, "{with}");
        }
        // The white pawn on e5 may not take (both pawns would leave the
        // fifth rank and the rook on a5 would check the king on h5): the
        // file still counts.
        assert_eq!(
            with_and_without(
                "4k3/8/8/r2pP2K/8/8/8/8 w - d6 0 2",
                "4k3/8/8/r2pP2K/8/8/8/8 w - - 0 2"
            ),
            RANDOM64[EN_PASSANT + 3]
        );
    }

    /// Whole keys as python-chess 1.11.2, a second implementation of the
    /// format, gives them, with and without a capture that is not legal.
    #[test]
    fn keys_as_python_chess_gives_them() {
        for (fen, expected) in [
            ("4k3/8/8/r2pP2K/8/8/8/8 w - d6 0 2", 0x6a40_b345_73bd_36b6),
            ("4k3/8/8/r2pP2K/8/8/8/8 w - - 0 2", 0x76d9_6d96_4f05_a617),
            ("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2", 0x5f44_2aad_0405_88ec),
            ("4k3/8/8/3pP3/8/8/8/4K3 w - - 0 2", 0x43dd_f47e_38bd_184d),
        ] {
            assert_eq!(key(&Position::from_fen(fen).unwrap()), expected, "{fen}");
        }
    }
}
