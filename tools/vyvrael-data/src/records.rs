// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Training records: the lines `datagen` writes, packed for the trainer
//! and put in a seeded random order.
//!
//! The trainer (`bullet`, see `docs/NNUE.md`) reads a file of 32-byte
//! records, one position each, the layout of its `bulletformat` crate's
//! `ChessBoard`, and reads it from front to back. [`record`] packs one
//! position, [`convert`] a whole file of lines, and [`shuffle`] puts the
//! records in an order drawn from a seed, so that the same lines and the
//! same seed give the same file, byte for byte.
//!
//! A record is always from the point of view of the side to move. For
//! Black to move the board is mirrored top to bottom (every square index
//! XOR 56), the colours are swapped, the score is negated and the result
//! is turned round. Its 32 bytes, numbers little-endian:
//!
//! | Bytes | Field |
//! | --- | --- |
//! | 0 to 7 | the occupied squares, one bit a square (a1 = bit 0, h8 = bit 63) |
//! | 8 to 23 | the pieces in the order of their squares, four bits each, the first of a pair in the low half of its byte: the kind (pawn 0 to king 5), plus 8 for a piece of the side not to move; unused halves are 0 |
//! | 24, 25 | the score in centipawns, signed |
//! | 26 | the result: 2 a win, 1 a draw, 0 a loss |
//! | 27 | the square of the king of the side to move |
//! | 28 | the square of the other king, XOR 56 |
//! | 29 to 31 | zero |

use std::fmt;
use std::io::{self, BufRead};

use vyvrael::board::{FenError, Position, Square};
use vyvrael::rng::Rng;

/// The bytes of one record.
pub const RECORD_BYTES: usize = 32;

/// One position, packed.
pub type Record = [u8; RECORD_BYTES];

/// The most pieces a record holds.
pub const MAX_PIECES: usize = 32;

/// The largest score a record holds, either way. One less than 16 bits
/// allow below zero, so that every score can be negated.
pub const MAX_SCORE: i32 = 32_767;

/// The stream of the seed that orders the records. It lies between the
/// streams of the engine and of its test fixtures (below 2^33) and those
/// of the self-play games (`datagen::GAME_STREAMS`, from 2^48 up), so the
/// order shares its numbers with nothing else.
pub const SHUFFLE_STREAM: u64 = 1 << 47;

/// Why a line is not a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineError {
    /// The line is not three parts separated by ` | `.
    Parts,
    /// The first part is not a FEN the engine reads.
    Fen(FenError),
    /// The second part is not a whole number within [`MAX_SCORE`] of zero.
    Score,
    /// The third part is not `1.0`, `0.5` or `0.0`.
    Result,
    /// A side has no king. The FEN reader refuses such a position, so a
    /// line does not give this; it is here for a position made otherwise.
    NoKing,
    /// The position has more than [`MAX_PIECES`] pieces: as for
    /// [`LineError::NoKing`], the FEN reader refuses it first.
    TooManyPieces,
}

impl fmt::Display for LineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LineError::Parts => write!(f, "expected `FEN | score | result`"),
            LineError::Fen(problem) => write!(f, "the FEN cannot be read: {problem}"),
            LineError::Score => write!(
                f,
                "the score is not a whole number from -{MAX_SCORE} to {MAX_SCORE}"
            ),
            LineError::Result => write!(f, "the result is not 1.0, 0.5 or 0.0"),
            LineError::NoKing => write!(f, "a side has no king"),
            LineError::TooManyPieces => write!(f, "more than {MAX_PIECES} pieces"),
        }
    }
}

/// Packs `pos` with its `score` in centipawns and the game's `result`
/// (2 a win for White, 1 a draw, 0 a win for Black), both from White's
/// point of view as `datagen` writes them. The record holds them from the
/// point of view of the side to move.
///
/// # Errors
///
/// [`LineError::Score`] for a score beyond [`MAX_SCORE`],
/// [`LineError::Result`] for a result above 2, [`LineError::NoKing`] and
/// [`LineError::TooManyPieces`] for a position a record cannot hold.
pub fn record(pos: &Position, score: i32, result: u8) -> Result<Record, LineError> {
    if !(-MAX_SCORE..=MAX_SCORE).contains(&score) {
        return Err(LineError::Score);
    }
    if result > 2 {
        return Err(LineError::Result);
    }
    let us = pos.side_to_move();
    let white = us == vyvrael::board::Color::White;
    // A square as the side to move sees it: mirrored for Black.
    let flip: u8 = if white { 0 } else { 56 };
    let (Some(ours), Some(theirs)) = (pos.king_square(us), pos.king_square(!us)) else {
        return Err(LineError::NoKing);
    };
    let mut packed = [0u8; RECORD_BYTES];
    let mut occupied = 0u64;
    let mut count = 0usize;
    for seen in 0..64u8 {
        let square = Square::from_index(seen ^ flip).expect("a square index below 64");
        let Some(piece) = pos.piece_at(square) else {
            continue;
        };
        if count == MAX_PIECES {
            return Err(LineError::TooManyPieces);
        }
        occupied |= 1 << seen;
        let code = piece.kind.index() as u8 | if piece.color == us { 0 } else { 8 };
        packed[8 + count / 2] |= code << (4 * (count % 2));
        count += 1;
    }
    packed[..8].copy_from_slice(&occupied.to_le_bytes());
    let (score, result) = if white {
        (score, result)
    } else {
        (-score, 2 - result)
    };
    let score = i16::try_from(score).expect("a score within 16 bits");
    packed[24..26].copy_from_slice(&score.to_le_bytes());
    packed[26] = result;
    packed[27] = ours.index() as u8 ^ flip;
    packed[28] = theirs.index() as u8 ^ flip ^ 56;
    Ok(packed)
}

/// Reads one line of `datagen`'s file, `<FEN> | <score> | <result>`, and
/// packs it. The line is taken as it is: no space is trimmed and nothing
/// is guessed.
///
/// # Errors
///
/// Why the line is not a record.
pub fn parse_line(line: &str) -> Result<Record, LineError> {
    let mut parts = line.split(" | ");
    let (Some(fen), Some(score), Some(result), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(LineError::Parts);
    };
    let pos = Position::from_fen(fen).map_err(LineError::Fen)?;
    let score: i32 = score.parse().map_err(|_| LineError::Score)?;
    let result = match result {
        "1.0" => 2,
        "0.5" => 1,
        "0.0" => 0,
        _ => return Err(LineError::Result),
    };
    record(&pos, score, result)
}

/// Puts `records` in a random order drawn from stream [`SHUFFLE_STREAM`]
/// of `seed` (a Fisher-Yates shuffle from the last record down): the same
/// records in the same order and the same seed give the same order.
pub fn shuffle(records: &mut [Record], seed: u32) {
    let mut rng = Rng::stream(seed, SHUFFLE_STREAM);
    for last in (1..records.len()).rev() {
        let other = rng.next_below(last as u64 + 1) as usize;
        records.swap(last, other);
    }
}

/// Why a file of lines was not converted.
#[derive(Debug)]
pub enum ConvertError {
    /// A line is not a record: its number, from 1, and why.
    Line(u64, LineError),
    /// The input could not be read.
    Read(io::Error),
    /// There is no memory to hold the records.
    NoMemory,
}

impl fmt::Display for ConvertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConvertError::Line(number, problem) => write!(f, "line {number}: {problem}"),
            ConvertError::Read(problem) => write!(f, "reading failed: {problem}"),
            ConvertError::NoMemory => write!(f, "no memory to hold the records"),
        }
    }
}

impl std::error::Error for ConvertError {}

/// Reads every line of `input` and packs it, in the order read. A line
/// ends with a line feed, with or without a carriage return before it;
/// the last line may go without. One line that is not a record stops the
/// conversion: nothing is skipped.
///
/// # Errors
///
/// The first line that is not a record, an error reading, or no memory.
pub fn convert(input: &mut dyn BufRead) -> Result<Vec<Record>, ConvertError> {
    let mut records: Vec<Record> = Vec::new();
    let mut line = String::new();
    let mut number = 0u64;
    loop {
        line.clear();
        if input.read_line(&mut line).map_err(ConvertError::Read)? == 0 {
            return Ok(records);
        }
        number += 1;
        let text = line.strip_suffix('\n').unwrap_or(&line);
        let text = text.strip_suffix('\r').unwrap_or(text);
        let packed = parse_line(text).map_err(|problem| ConvertError::Line(number, problem))?;
        if records.len() == records.capacity() {
            records.try_reserve(1).map_err(|_| ConvertError::NoMemory)?;
        }
        records.push(packed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datagen::opening;
    use vyvrael::board::{Color, Piece, PieceKind};
    use vyvrael::rng::DEFAULT_SEED;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    fn hex(packed: &Record) -> String {
        packed
            .iter()
            .map(|byte| format!("{byte:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// A record's pieces: the square as the side to move sees it, whether
    /// the piece is its own, and the kind's index.
    type Pieces = Vec<(u8, bool, usize)>;

    /// What a record holds, read back without the packing code: the
    /// pieces by the square the side to move sees them on, with whether
    /// each is its own, then the score, the result and the two king
    /// bytes.
    fn unpack(packed: &Record) -> (Pieces, i16, u8, u8, u8) {
        let occupied = u64::from_le_bytes(packed[..8].try_into().unwrap());
        let mut pieces = Vec::new();
        let mut halves = packed[8..24].iter().flat_map(|byte| [byte & 15, byte >> 4]);
        for seen in 0..64u8 {
            if occupied >> seen & 1 == 1 {
                let code = halves.next().unwrap();
                pieces.push((seen, code < 8, usize::from(code & 7)));
            }
        }
        assert!(halves.all(|half| half == 0), "an unused half is not 0");
        assert_eq!(packed[29..], [0, 0, 0]);
        (
            pieces,
            i16::from_le_bytes([packed[24], packed[25]]),
            packed[26],
            packed[27],
            packed[28],
        )
    }

    /// `fen` with the colours swapped and the board turned top to bottom,
    /// without castling rights or an en passant square.
    fn mirrored(fen: &str) -> String {
        let mut fields = fen.split(' ');
        let board: Vec<String> = fields
            .next()
            .unwrap()
            .split('/')
            .rev()
            .map(|rank| {
                rank.chars()
                    .map(|c| {
                        if c.is_ascii_uppercase() {
                            c.to_ascii_lowercase()
                        } else {
                            c.to_ascii_uppercase()
                        }
                    })
                    .collect()
            })
            .collect();
        let side = if fields.next().unwrap() == "w" {
            "b"
        } else {
            "w"
        };
        format!("{} {side} - - 0 1", board.join("/"))
    }

    /// Positions of both sides to move, from random openings and by hand.
    fn fens() -> Vec<String> {
        let mut fens: Vec<String> = (0..40)
            .filter_map(|index| opening(DEFAULT_SEED, index))
            .map(|(pos, _)| pos.to_fen())
            .collect();
        assert!(fens.len() > 30);
        fens.extend(
            [
                START,
                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1",
                "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
                "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 b - - 0 1",
                "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1",
                "7k/8/8/8/8/8/8/K7 w - - 0 1",
                "Q7/7k/8/8/8/8/K7/7q b - - 12 80",
            ]
            .map(str::to_owned),
        );
        fens
    }

    /// Two records worked out by hand from the layout `bulletformat`
    /// documents, one for each side to move.
    #[test]
    fn records_match_the_layout_byte_for_byte() {
        let line = format!("{START} | 25 | 0.5");
        assert_eq!(
            hex(&parse_line(&line).unwrap()),
            "FF FF 00 00 00 00 FF FF 13 42 25 31 00 00 00 00 \
             88 88 88 88 9B CA AD B9 19 00 01 04 04 00 00 00"
        );
        assert_eq!(
            hex(&parse_line("4k3/8/8/8/8/8/4P3/4K3 b - - 0 1 | 100 | 1.0").unwrap()),
            "10 00 00 00 00 00 10 10 85 0D 00 00 00 00 00 00 \
             00 00 00 00 00 00 00 00 9C FF 00 04 04 00 00 00"
        );
    }

    /// Read back, a record gives the position it was packed from: every
    /// piece on its square with its colour and kind, both kings, and the
    /// score and result seen from the side to move.
    #[test]
    fn a_record_read_back_is_the_position() {
        for (number, fen) in fens().iter().enumerate() {
            let pos = Position::from_fen(fen).unwrap();
            let us = pos.side_to_move();
            let flip = if us == Color::White { 0 } else { 56 };
            let score = number as i32 * 37 - 400;
            let result = (number % 3) as u8;
            let packed = record(&pos, score, result).unwrap();
            let (pieces, held_score, held_result, ours, theirs) = unpack(&packed);
            let mut board = [None; 64];
            for (seen, own, kind) in pieces {
                let kinds = [
                    PieceKind::Pawn,
                    PieceKind::Knight,
                    PieceKind::Bishop,
                    PieceKind::Rook,
                    PieceKind::Queen,
                    PieceKind::King,
                ];
                let color = if own { us } else { !us };
                board[usize::from(seen ^ flip)] = Some(Piece {
                    color,
                    kind: kinds[kind],
                });
            }
            for index in 0..64u8 {
                let square = Square::from_index(index).unwrap();
                assert_eq!(board[usize::from(index)], pos.piece_at(square), "{fen}");
            }
            let king = |color| pos.king_square(color).unwrap().index() as u8;
            assert_eq!(ours ^ flip, king(us), "{fen}");
            assert_eq!(theirs ^ 56 ^ flip, king(!us), "{fen}");
            let sign = if us == Color::White { 1 } else { -1 };
            assert_eq!(i32::from(held_score), sign * score, "{fen}");
            let expected = if us == Color::White {
                result
            } else {
                2 - result
            };
            assert_eq!(held_result, expected, "{fen}");
        }
    }

    /// A position and its mirror image with the colours swapped are the
    /// same to the side to move, so with the score negated and the result
    /// turned round they give the same record.
    #[test]
    fn a_mirrored_position_gives_the_same_record() {
        for fen in fens() {
            let pos = Position::from_fen(&fen).unwrap();
            let mirror = Position::from_fen(&mirrored(&fen)).unwrap();
            assert_ne!(pos.side_to_move(), mirror.side_to_move());
            for (score, result) in [(321, 2), (-45, 1), (0, 0)] {
                assert_eq!(
                    record(&pos, score, result).unwrap(),
                    record(&mirror, -score, 2 - result).unwrap(),
                    "{fen}"
                );
            }
        }
    }

    #[test]
    fn the_limits_of_a_record() {
        let pos = Position::from_fen(START).unwrap();
        let black = Position::from_fen(&mirrored(START)).unwrap();
        for score in [MAX_SCORE, -MAX_SCORE] {
            let (_, held, ..) = unpack(&record(&pos, score, 1).unwrap());
            assert_eq!(i32::from(held), score);
            let (_, held, ..) = unpack(&record(&black, score, 1).unwrap());
            assert_eq!(i32::from(held), -score);
        }
        assert_eq!(record(&pos, MAX_SCORE + 1, 1), Err(LineError::Score));
        assert_eq!(record(&pos, -MAX_SCORE - 1, 1), Err(LineError::Score));
        assert_eq!(record(&pos, 0, 3), Err(LineError::Result));
    }

    #[test]
    fn a_line_that_is_not_a_record_is_refused() {
        let bad = |line: &str| parse_line(line).unwrap_err();
        assert_eq!(bad(""), LineError::Parts);
        assert_eq!(bad(START), LineError::Parts);
        assert_eq!(bad(&format!("{START} | 25")), LineError::Parts);
        assert_eq!(bad(&format!("{START} | 25 | 0.5 | x")), LineError::Parts);
        assert_eq!(bad(&format!("{START}| 25 | 0.5")), LineError::Parts);
        assert!(matches!(bad("nonsense | 25 | 0.5"), LineError::Fen(_)));
        for score in ["", "x", "2.5", " 25", "32768", "-32768", "99999999999"] {
            assert_eq!(
                bad(&format!("{START} | {score} | 0.5")),
                LineError::Score,
                "{score}"
            );
        }
        for result in ["", "1", "0", "1.00", "0.5 ", "1/2-1/2", "2.0"] {
            assert_eq!(
                bad(&format!("{START} | 25 | {result}")),
                LineError::Result,
                "{result}"
            );
        }
        // The FEN reader already refuses more pieces than a side can have
        // and a side without its king.
        assert!(matches!(
            bad("rnbqkbnr/pppppppp/8/8/7Q/8/PPPPPPPP/RNBQKBNR w - - 0 1 | 25 | 0.5"),
            LineError::Fen(_)
        ));
        assert!(matches!(
            bad(&format!("{START} | 25 | 0.5").replace("RNBQKBNR", "RNBQ1BNR")),
            LineError::Fen(_)
        ));
        assert_eq!(
            LineError::Score.to_string(),
            "the score is not a whole number from -32767 to 32767"
        );
        assert_eq!(
            LineError::Parts.to_string(),
            "expected `FEN | score | result`"
        );
    }

    fn numbered(count: usize) -> Vec<Record> {
        (0..count)
            .map(|number| {
                let mut packed = [0u8; RECORD_BYTES];
                packed[..8].copy_from_slice(&(number as u64).to_le_bytes());
                packed
            })
            .collect()
    }

    fn order(records: &[Record]) -> Vec<u64> {
        records
            .iter()
            .map(|packed| u64::from_le_bytes(packed[..8].try_into().unwrap()))
            .collect()
    }

    /// The shuffle keeps every record, depends on the seed and nothing
    /// else, and its order for the default seed is pinned.
    #[test]
    fn the_shuffle_is_a_seeded_permutation() {
        let mut records = numbered(1000);
        shuffle(&mut records, DEFAULT_SEED);
        let shuffled = order(&records);
        assert_ne!(shuffled, (0..1000).collect::<Vec<u64>>());
        let mut sorted = shuffled.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..1000).collect::<Vec<u64>>());

        let mut again = numbered(1000);
        shuffle(&mut again, DEFAULT_SEED);
        assert_eq!(order(&again), shuffled);
        let mut other = numbered(1000);
        shuffle(&mut other, DEFAULT_SEED + 1);
        assert_ne!(order(&other), shuffled);

        let mut few = numbered(12);
        shuffle(&mut few, DEFAULT_SEED);
        assert_eq!(order(&few), GOLDEN_ORDER);
        assert_eq!(SHUFFLE_STREAM, 140_737_488_355_328);

        let mut none = numbered(0);
        shuffle(&mut none, DEFAULT_SEED);
        let mut one = numbered(1);
        shuffle(&mut one, DEFAULT_SEED);
        assert_eq!(order(&one), [0]);
    }

    /// The order the default seed gives twelve records.
    const GOLDEN_ORDER: [u64; 12] = [8, 4, 10, 7, 6, 0, 5, 1, 9, 3, 2, 11];

    #[test]
    fn a_file_of_lines_is_converted_in_order() {
        let text = format!(
            "{START} | 25 | 0.5\n4k3/8/8/8/8/8/4P3/4K3 b - - 0 1 | 100 | 1.0\r\n{START} | -7 | 0.0"
        );
        let records = convert(&mut text.as_bytes()).unwrap();
        assert_eq!(records.len(), 3);
        assert_eq!(
            records[0],
            parse_line(&format!("{START} | 25 | 0.5")).unwrap()
        );
        assert_eq!(
            records[1],
            parse_line("4k3/8/8/8/8/8/4P3/4K3 b - - 0 1 | 100 | 1.0").unwrap()
        );
        assert_eq!(
            records[2],
            parse_line(&format!("{START} | -7 | 0.0")).unwrap()
        );
        assert!(convert(&mut "".as_bytes()).unwrap().is_empty());
    }

    #[test]
    fn a_bad_line_stops_the_conversion_with_its_number() {
        let text = format!("{START} | 25 | 0.5\n\n{START} | 25 | 0.5\n");
        let problem = convert(&mut text.as_bytes()).unwrap_err();
        assert!(matches!(problem, ConvertError::Line(2, LineError::Parts)));
        assert_eq!(
            problem.to_string(),
            "line 2: expected `FEN | score | result`"
        );
        let text = format!("{START} | 25 | 0.5\n{START} | 25 | 0.5 \n");
        let problem = convert(&mut text.as_bytes()).unwrap_err();
        assert_eq!(
            problem.to_string(),
            "line 2: the result is not 1.0, 0.5 or 0.0"
        );
        let problem = convert(&mut &b"\xff\xfe\n"[..]).unwrap_err();
        assert!(matches!(problem, ConvertError::Read(_)));
    }
}
