// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Polyglot opening books: the key of a position, the moves and the
//! entries of a book.
//!
//! A Polyglot book finds a position by a 64-bit key made from the fixed
//! numbers of [`RANDOM64`], the same in every book and every program that
//! reads one. It is not Vyvræl's own position hash, which uses keys of its
//! own; only these numbers make a book other programs (lichess-bot among
//! them) can read.

use std::io::{self, Read, Write};

use vyvrael::board::{Color, Move, MoveKind, PieceKind, Position, Square};
use vyvrael::movegen::legal_moves;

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

/// The 16-bit Polyglot form of the legal move `mv`: the destination in
/// bits 0 to 5 and the origin in bits 6 to 11 (each as `8 * rank + file`),
/// and the promotion piece in bits 12 to 14 (1 knight, 2 bishop, 3 rook, 4
/// queen, 0 none). Castling is written as the king taking its own rook:
/// `e1h1`, `e1a1`, `e8h8`, `e8a8`.
#[must_use]
pub fn encode_move(mv: Move) -> u16 {
    let index = |square: Square| u16::from(square.rank()) * 8 + u16::from(square.file());
    let from = mv.from();
    let to = match mv.kind() {
        MoveKind::KingCastle => Square::new(7, from.rank()),
        MoveKind::QueenCastle => Square::new(0, from.rank()),
        _ => mv.to(),
    };
    let promotion = match mv.promotion() {
        Some(PieceKind::Knight) => 1,
        Some(PieceKind::Bishop) => 2,
        Some(PieceKind::Rook) => 3,
        Some(PieceKind::Queen) => 4,
        _ => 0,
    };
    index(to) | index(from) << 6 | promotion << 12
}

/// The legal move of `pos` that the Polyglot move `raw` stands for, if
/// there is one.
#[must_use]
pub fn decode_move(pos: &Position, raw: u16) -> Option<Move> {
    legal_moves(pos)
        .iter()
        .copied()
        .find(|&mv| encode_move(mv) == raw)
}

/// One entry of a Polyglot book: a move from a position, and its weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// The key of the position ([`key`]).
    pub key: u64,
    /// The move ([`encode_move`]).
    pub mv: u16,
    /// How often to play it, relative to the other moves of the position.
    pub weight: u16,
    /// Left for a program's learning; this tool writes 0.
    pub learn: u32,
}

/// The size of an entry in a book file, in bytes.
pub const ENTRY_BYTES: usize = 16;

impl Entry {
    /// The entry as it is stored: its four fields, big-endian.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; ENTRY_BYTES] {
        let mut bytes = [0; ENTRY_BYTES];
        bytes[..8].copy_from_slice(&self.key.to_be_bytes());
        bytes[8..10].copy_from_slice(&self.mv.to_be_bytes());
        bytes[10..12].copy_from_slice(&self.weight.to_be_bytes());
        bytes[12..].copy_from_slice(&self.learn.to_be_bytes());
        bytes
    }

    /// The entry stored in `bytes`.
    #[must_use]
    pub fn from_bytes(bytes: &[u8; ENTRY_BYTES]) -> Entry {
        let field = |range: std::ops::Range<usize>| {
            bytes[range]
                .iter()
                .fold(0u64, |all, &byte| all << 8 | u64::from(byte))
        };
        Entry {
            key: field(0..8),
            mv: field(8..10) as u16,
            weight: field(10..12) as u16,
            learn: field(12..16) as u32,
        }
    }
}

/// Reads every entry of a book.
///
/// # Errors
///
/// An error reading, or [`io::ErrorKind::InvalidData`] if the book's size
/// is not a whole number of entries.
pub fn read_book(mut input: impl Read) -> io::Result<Vec<Entry>> {
    let mut bytes = Vec::new();
    input.read_to_end(&mut bytes)?;
    if bytes.len() % ENTRY_BYTES != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "{} bytes is not a whole number of 16-byte entries",
                bytes.len()
            ),
        ));
    }
    Ok(bytes
        .as_chunks::<ENTRY_BYTES>()
        .0
        .iter()
        .map(Entry::from_bytes)
        .collect())
}

/// Writes the entries, in the order given, as a book.
///
/// # Errors
///
/// An error writing.
pub fn write_book(out: &mut dyn Write, entries: &[Entry]) -> io::Result<()> {
    for entry in entries {
        out.write_all(&entry.to_bytes())?;
    }
    Ok(())
}

/// The entries of `book` for `pos`, in the book's order. A book is sorted
/// by key, so they are found by a binary search.
#[must_use]
pub fn entries_for<'a>(book: &'a [Entry], pos: &Position) -> &'a [Entry] {
    let key = key(pos);
    let start = book.partition_point(|entry| entry.key < key);
    let end = start + book[start..].partition_point(|entry| entry.key == key);
    &book[start..end]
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

    /// Moves as Polyglot writes them, each read back as the same move.
    #[test]
    fn moves_and_their_numbers() {
        let start = Position::startpos();
        let e4 = find_legal_move(&start, "e2e4").unwrap();
        assert_eq!(encode_move(e4), 28 | 12 << 6);
        let castles = Position::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
        for (uci, written) in [("e1g1", (7, 4)), ("e1c1", (0, 4))] {
            let mv = find_legal_move(&castles, uci).unwrap();
            assert_eq!(encode_move(mv), written.0 | written.1 << 6, "{uci}");
            assert_eq!(decode_move(&castles, encode_move(mv)), Some(mv));
        }
        let black = Position::from_fen("r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1").unwrap();
        for (uci, written) in [("e8g8", (63, 60)), ("e8c8", (56, 60))] {
            let mv = find_legal_move(&black, uci).unwrap();
            assert_eq!(encode_move(mv), written.0 | written.1 << 6, "{uci}");
            assert_eq!(decode_move(&black, encode_move(mv)), Some(mv));
        }
        let promoting = Position::from_fen("3r3k/4P3/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        for (uci, piece) in [
            ("e7e8n", 1),
            ("e7e8b", 2),
            ("e7e8r", 3),
            ("e7e8q", 4),
            ("e7d8q", 4),
        ] {
            let mv = find_legal_move(&promoting, uci).unwrap();
            assert_eq!(encode_move(mv) >> 12, piece, "{uci}");
            assert_eq!(decode_move(&promoting, encode_move(mv)), Some(mv), "{uci}");
        }
        // Every legal move of a busy position is read back as itself.
        let kiwipete = Position::from_fen(
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        )
        .unwrap();
        for &mv in &legal_moves(&kiwipete) {
            assert_eq!(decode_move(&kiwipete, encode_move(mv)), Some(mv), "{mv}");
        }
        // A number that is no legal move here is none.
        assert_eq!(decode_move(&start, encode_move(e4) | 4 << 12), None);
        assert_eq!(decode_move(&start, 0), None);
    }

    /// Entries are stored big-endian in 16 bytes, read back whole, and found
    /// by position.
    #[test]
    fn entries_and_books() {
        let entry = Entry {
            key: 0x0102_0304_0506_0708,
            mv: 0x090a,
            weight: 0x0b0c,
            learn: 0x0d0e_0f10,
        };
        let bytes = entry.to_bytes();
        assert_eq!(bytes, std::array::from_fn(|i| i as u8 + 1));
        assert_eq!(Entry::from_bytes(&bytes), entry);
        let start = Position::startpos();
        let e4 = find_legal_move(&start, "e2e4").unwrap();
        let d4 = find_legal_move(&start, "d2d4").unwrap();
        let other = Entry {
            key: 1,
            mv: 0,
            weight: 1,
            learn: 0,
        };
        let book = vec![
            other,
            Entry {
                key: key(&start),
                mv: encode_move(e4),
                weight: 3,
                learn: 0,
            },
            Entry {
                key: key(&start),
                mv: encode_move(d4),
                weight: 2,
                learn: 0,
            },
            Entry {
                key: u64::MAX,
                ..other
            },
        ];
        let mut file = Vec::new();
        write_book(&mut file, &book).unwrap();
        assert_eq!(file.len(), 4 * ENTRY_BYTES);
        let read = read_book(file.as_slice()).unwrap();
        assert_eq!(read, book);
        assert_eq!(entries_for(&read, &start), &book[1..3]);
        let after = Position::from_fen("8/8/8/8/8/8/8/K6k w - - 0 1").unwrap();
        assert_eq!(entries_for(&read, &after), []);
        let cut = read_book(&file[..20]).unwrap_err();
        assert_eq!(cut.kind(), io::ErrorKind::InvalidData);
        assert_eq!(read_book(&[][..]).unwrap(), []);
    }
}
