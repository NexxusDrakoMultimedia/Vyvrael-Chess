// SPDX-License-Identifier: GPL-3.0-or-later AND MIT
// Copyright (C) 2026 Nexxus Drako Multimedia
// Copyright (c) 2013-2018 Ronald de Man
// Copyright (c) 2015 basil00
// Modifications Copyright (c) 2016-2024 by Jon Dart
//
// Ported from Fathom's `tbprobe.c` (MIT; the notice is in
// docs/DEPENDENCIES.md, "Ported code").

//! One Syzygy file: its header, and looking a position up in it.
//!
//! The header, the index and the block lengths are read when the file is
//! opened and stay in memory; a lookup then reads one block.

use std::fs::File;
use std::io;

use super::index::{Layout, put_leading_pawn_first};
use super::material::{MAX_PIECES, Material};
use super::pairs::{Broken, Cursor, Pairs, Stop};
use crate::board::{Bitboard, Color, PieceKind, Position};

/// The two kinds of file used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Win, draw or loss, for both sides to move (`.rtbw`).
    Wdl,
    /// The distance to the next capture or pawn move, for one side to move
    /// (`.rtbz`).
    Dtz,
}

impl Kind {
    /// The extension of the file's name.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Kind::Wdl => "rtbw",
            Kind::Dtz => "rtbz",
        }
    }

    /// The first four bytes of a file of this kind.
    #[must_use]
    pub const fn magic(self) -> [u8; 4] {
        match self {
            Kind::Wdl => [0x71, 0xE8, 0x23, 0x5D],
            Kind::Dtz => [0xD7, 0x66, 0x0C, 0xA5],
        }
    }
}

/// Bytes that can be read at any place, by several threads at once: a file,
/// or a test's bytes in memory.
pub trait ReadAt: Send + Sync {
    /// Fills `buffer` from the bytes at `offset` on.
    ///
    /// # Errors
    ///
    /// When it cannot be filled.
    fn read_at(&self, buffer: &mut [u8], offset: u64) -> io::Result<()>;
}

impl ReadAt for File {
    #[cfg(unix)]
    fn read_at(&self, buffer: &mut [u8], offset: u64) -> io::Result<()> {
        std::os::unix::fs::FileExt::read_exact_at(self, buffer, offset)
    }

    #[cfg(windows)]
    fn read_at(&self, mut buffer: &mut [u8], mut offset: u64) -> io::Result<()> {
        while !buffer.is_empty() {
            match std::os::windows::fs::FileExt::seek_read(self, buffer, offset) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(read) => {
                    buffer = &mut buffer[read..];
                    offset += read as u64;
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

impl ReadAt for Vec<u8> {
    fn read_at(&self, buffer: &mut [u8], offset: u64) -> io::Result<()> {
        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        let bytes = start
            .checked_add(buffer.len())
            .and_then(|end| self.get(start..end))
            .ok_or(io::ErrorKind::UnexpectedEof)?;
        buffer.copy_from_slice(bytes);
        Ok(())
    }
}

/// One part of a table: for one side to move, and with pawns for one file
/// of the leading pawn.
#[derive(Debug, Clone)]
struct Part {
    layout: Layout,
    pairs: Pairs,
    /// DTZ only: bit 0 is the side to move, 1 says the values go through
    /// `map`, 2 and 3 that a win and a loss are counted in plies and not in
    /// moves, 4 that the map has 16-bit entries.
    flags: u8,
    /// DTZ only: the distances by win, loss, cursed win and blessed loss.
    map: [Vec<u16>; 4],
}

/// What a DTZ lookup found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dtz {
    /// The distance in plies, without a sign.
    Plies(u16),
    /// The table holds the other side to move only.
    OtherSide,
}

/// A table file, open and checked.
pub struct Table {
    material: Material,
    file: Box<dyn ReadAt>,
    /// WDL: White's part and, unless the sides are the same, Black's, for
    /// each file of the leading pawn. DTZ: one for each file.
    parts: Vec<Part>,
    sides: usize,
}

/// How much of a file is read first for its header; if that is too little,
/// twice as much, and so on.
const HEAD: u64 = 1 << 14;

impl Table {
    /// Opens the table of `kind` for `material` in `file`, which has `len`
    /// bytes.
    ///
    /// # Errors
    ///
    /// [`Broken`] if the file cannot be read or is not such a table.
    pub fn open(
        material: Material,
        kind: Kind,
        file: Box<dyn ReadAt>,
        len: u64,
    ) -> Result<Table, Broken> {
        // Blocks of 64 bytes, then 16 bytes of checksum.
        if len % 64 != 16 || material.pieces() > MAX_PIECES {
            return Err(Broken);
        }
        let mut wanted = HEAD;
        loop {
            let mut head = vec![0; usize::try_from(wanted.min(len)).map_err(|_| Broken)?];
            file.read_at(&mut head, 0).map_err(|_| Broken)?;
            let mut cursor = Cursor::new(&head);
            match Self::header(material, kind, &mut cursor) {
                Ok((parts, sides)) => {
                    let mut table = Table {
                        material,
                        file,
                        parts,
                        sides,
                    };
                    table.sections(cursor.at() as u64, len)?;
                    return Ok(table);
                }
                Err(Stop::Short) if wanted < len => wanted *= 2,
                Err(_) => return Err(Broken),
            }
        }
    }

    /// Reads everything before the index: the parts and the number of sides
    /// to move.
    fn header(
        material: Material,
        kind: Kind,
        cursor: &mut Cursor<'_>,
    ) -> Result<(Vec<Part>, usize), Stop> {
        if cursor.take(4)? != kind.magic() {
            return Err(Stop::Broken);
        }
        let flags = cursor.byte()?;
        // Bit 0: the sides differ. Bit 1: there are pawns.
        if (flags & 2 != 0) != material.has_pawns()
            || (kind == Kind::Wdl && (flags & 1 == 0) != material.is_symmetric())
        {
            return Err(Stop::Broken);
        }
        let sides = if kind == Kind::Wdl && flags & 1 != 0 {
            2
        } else {
            1
        };
        let files = if material.has_pawns() { 4 } else { 1 };

        let mut layouts = Vec::new();
        for file in 0..files {
            let bytes = cursor.take(Layout::encoded_len(&material))?;
            for side in 0..sides {
                let layout = Layout::read(&material, bytes, 4 * side as u32, file);
                layouts.push(layout.ok_or(Stop::Broken)?);
            }
        }
        cursor.align(2)?;
        let mut parts = Vec::new();
        for layout in layouts {
            let (flags, pairs) = Pairs::read(cursor, layout.size(), kind == Kind::Wdl)?;
            parts.push(Part {
                layout,
                pairs,
                flags,
                map: Default::default(),
            });
        }
        if kind == Kind::Dtz {
            for part in &mut parts {
                Self::map(cursor, part)?;
            }
            cursor.align(2)?;
        }
        Ok((parts, sides))
    }

    /// Reads the distances a part's values stand for, if it lists them.
    fn map(cursor: &mut Cursor<'_>, part: &mut Part) -> Result<(), Stop> {
        if part.flags & 2 == 0 {
            return Ok(());
        }
        let wide = part.flags & 16 != 0;
        if wide {
            cursor.align(2)?;
        }
        for map in &mut part.map {
            let count = if wide {
                cursor.u16()?
            } else {
                u16::from(cursor.byte()?)
            };
            for _ in 0..count {
                map.push(if wide {
                    cursor.u16()?
                } else {
                    u16::from(cursor.byte()?)
                });
            }
        }
        Ok(())
    }

    /// Reads the index and the block lengths, which follow the header at
    /// `at`, and works out where the blocks are.
    fn sections(&mut self, mut at: u64, len: u64) -> Result<(), Broken> {
        let mut sections: Vec<[Vec<u8>; 2]> = vec![Default::default(); self.parts.len()];
        for section in 0..2 {
            for (part, read) in self.parts.iter().zip(&mut sections) {
                let bytes = part.pairs.section_lens()[section];
                let end = at.checked_add(bytes).filter(|&end| end <= len);
                let end = end.ok_or(Broken)?;
                read[section] = vec![0; usize::try_from(bytes).map_err(|_| Broken)?];
                self.file
                    .read_at(&mut read[section], at)
                    .map_err(|_| Broken)?;
                at = end;
            }
        }
        for (part, [index, lengths]) in self.parts.iter_mut().zip(sections) {
            at = at.next_multiple_of(64);
            let bytes = part.pairs.section_lens()[2];
            part.pairs.set_sections(index, lengths, at);
            at = at
                .checked_add(bytes)
                .filter(|&end| end <= len - 16)
                .ok_or(Broken)?;
        }
        Ok(())
    }

    /// The table's material, as its name gives it.
    #[must_use]
    pub const fn material(&self) -> &Material {
        &self.material
    }

    /// The bytes of memory it holds.
    #[must_use]
    pub fn memory(&self) -> usize {
        self.parts.iter().map(|part| part.pairs.memory()).sum()
    }

    /// The part for `pos` and the position's number in it. `flip` says that
    /// the colours of the board are exchanged against the table's.
    fn locate(&self, pos: &Position, flip: bool, side: usize) -> Result<(&Part, u64), Broken> {
        let pieces = |color: Color, kind: PieceKind| -> Bitboard {
            pos.pieces_of(if flip { color.flip() } else { color }, kind)
        };
        // The colours exchanged, a pawn moves the other way.
        let mirror = if flip && self.material.has_pawns() {
            56
        } else {
            0
        };
        let first = self.parts.first().ok_or(Broken)?;
        let mut file = 0;
        let mut leading = [0; MAX_PIECES];
        let leading_len = first.layout.leading_len();
        if self.material.has_pawns() {
            let pawn = first.layout.pieces().next().ok_or(Broken)?;
            let mut count = 0;
            for square in pieces(pawn.color, pawn.kind) {
                *leading.get_mut(count).ok_or(Broken)? = square.index() ^ mirror;
                count += 1;
            }
            if count != leading_len {
                return Err(Broken);
            }
            file = put_leading_pawn_first(&mut leading[..count]).ok_or(Broken)?;
        }
        let part = self.parts.get(file * self.sides + side).ok_or(Broken)?;

        let mut squares = [0; MAX_PIECES];
        let mut done = 0;
        if self.material.has_pawns() {
            squares[..leading_len].copy_from_slice(&leading[..leading_len]);
            done = leading_len;
        }
        // Pieces of one kind follow one another, so each kind is filled in
        // when its first piece comes.
        for (at, piece) in part.layout.pieces().enumerate() {
            if at < done {
                continue;
            }
            for square in pieces(piece.color, piece.kind) {
                *squares.get_mut(done).ok_or(Broken)? = square.index() ^ mirror;
                done += 1;
            }
        }
        if done != self.material.pieces() {
            return Err(Broken);
        }
        let number = part.layout.number(&squares[..done]).ok_or(Broken)?;
        Ok((part, number))
    }

    /// Whether the colours must be exchanged to look `pos` up, and which
    /// side to move of the table it then has.
    fn view(&self, pos: &Position) -> (bool, usize) {
        let white_to_move = pos.side_to_move() == Color::White;
        if self.material.is_symmetric() {
            // The table is for White to move.
            return (!white_to_move, 0);
        }
        let flip = Material::of(pos) != self.material;
        (flip, usize::from(white_to_move == flip))
    }

    /// The value stored for `pos` in a WDL table: -2 (loss) to 2 (win) for
    /// the side to move. Where a capture is best it may be too low.
    ///
    /// # Errors
    ///
    /// [`Broken`] if the file does not hold a value for it.
    pub fn wdl(&self, pos: &Position) -> Result<i32, Broken> {
        let (flip, side) = self.view(pos);
        let (part, number) = self.locate(pos, flip, side)?;
        let value = self.value(part, number)?;
        match value {
            0..=4 => Ok(i32::from(value) - 2),
            _ => Err(Broken),
        }
    }

    /// The distance stored for `pos`, whose result is `wdl` (not 0), in a
    /// DTZ table.
    ///
    /// # Errors
    ///
    /// [`Broken`] if the file does not hold a value for it.
    pub fn dtz(&self, pos: &Position, wdl: i32) -> Result<Dtz, Broken> {
        let (flip, side) = self.view(pos);
        let (part, number) = self.locate(pos, flip, 0)?;
        if usize::from(part.flags & 1) != side && !self.material.is_symmetric() {
            return Ok(Dtz::OtherSide);
        }
        // By result: the list in the map, and the flag for plies.
        let (list, in_plies) = match wdl {
            2 => (0, part.flags & 4 != 0),
            -2 => (1, part.flags & 8 != 0),
            1 => (2, false),
            -1 => (3, false),
            _ => return Err(Broken),
        };
        let mut value = self.value(part, number)?;
        if part.flags & 2 != 0 {
            value = *part.map[list].get(usize::from(value)).ok_or(Broken)?;
        }
        let plies = if in_plies {
            Some(value)
        } else {
            value.checked_mul(2)
        };
        plies.map(Dtz::Plies).ok_or(Broken)
    }

    fn value(&self, part: &Part, number: u64) -> Result<u16, Broken> {
        part.pairs
            .value(number, |buffer, at| self.file.read_at(buffer, at))
    }
}
