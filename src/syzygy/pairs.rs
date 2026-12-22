// SPDX-License-Identifier: GPL-3.0-or-later AND MIT
// Copyright (C) 2026 Nexxus Drako Multimedia
// Copyright (c) 2013-2018 Ronald de Man
// Copyright (c) 2015 basil00
// Modifications Copyright (c) 2016-2024 by Jon Dart
//
// Ported from Fathom's `tbprobe.c` (MIT; the notice is in
// docs/DEPENDENCIES.md, "Ported code").

//! The compression of a Syzygy table: pairs of values replaced by symbols,
//! again and again, and the symbols written in a canonical Huffman code, in
//! blocks that can each be read alone.
//!
//! Nothing here trusts the file. The release build aborts on a panic, so
//! every offset, length and symbol is checked, and what does not hold is a
//! [`Broken`], not a crash.

/// The file does not hold what its format says it must.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Broken;

/// Reads values from the start of a file's bytes, one after another.
#[derive(Debug, Clone, Copy)]
pub struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

/// More of the file is needed to go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// The bytes given end too early; with more of the file it may go on.
    Short,
    /// The file is broken.
    Broken,
}

impl From<Broken> for Stop {
    fn from(_: Broken) -> Stop {
        Stop::Broken
    }
}

impl<'a> Cursor<'a> {
    /// A cursor at the start of `bytes`.
    #[must_use]
    pub const fn new(bytes: &'a [u8]) -> Cursor<'a> {
        Cursor { bytes, at: 0 }
    }

    /// How far it has read.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// The next `len` bytes.
    ///
    /// # Errors
    ///
    /// [`Stop::Short`] if there are not that many.
    pub fn take(&mut self, len: usize) -> Result<&'a [u8], Stop> {
        let end = self.at.checked_add(len).ok_or(Stop::Broken)?;
        let taken = self.bytes.get(self.at..end).ok_or(Stop::Short)?;
        self.at = end;
        Ok(taken)
    }

    /// The next byte.
    ///
    /// # Errors
    ///
    /// As [`Cursor::take`].
    pub fn byte(&mut self) -> Result<u8, Stop> {
        Ok(self.take(1)?[0])
    }

    /// The next two bytes, the low one first.
    ///
    /// # Errors
    ///
    /// As [`Cursor::take`].
    pub fn u16(&mut self) -> Result<u16, Stop> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Skips to the next multiple of `step`.
    ///
    /// # Errors
    ///
    /// As [`Cursor::take`].
    pub fn align(&mut self, step: usize) -> Result<(), Stop> {
        self.take(self.at.next_multiple_of(step) - self.at)?;
        Ok(())
    }
}

/// The longest code word the format is read with, in bits. A block's bits
/// are kept in 64, of which at least 32 are always filled.
const MAX_CODE_LEN: u8 = 32;
/// Symbols are numbered in 12 bits; the last number marks a single value.
const MAX_SYMBOLS: usize = 4095;
/// The largest block, as a power of two of bytes.
const MAX_BLOCK_BITS: u8 = 15;

/// How one part of a table is compressed.
#[derive(Debug, Clone)]
pub enum Pairs {
    /// Every position has this value.
    Constant(u8),
    /// The values are in blocks.
    Blocks(Blocks),
}

/// The decoding tables of a part stored in blocks.
#[derive(Debug, Clone)]
pub struct Blocks {
    /// A block holds 2 to this many bytes.
    block_bits: u8,
    /// An index entry is for 2 to this many positions.
    index_bits: u8,
    /// The number of blocks stored, and of block lengths (the file adds a
    /// few empty ones at the end).
    stored: u32,
    listed: u32,
    /// The number of index entries.
    entries: u64,
    min_len: u8,
    /// For each code length from `min_len`: the first code word, moved to
    /// the top of 64 bits, and its symbol.
    base: Vec<u64>,
    first_symbol: Vec<u16>,
    /// For each symbol, its two halves (or its value and `MAX_SYMBOLS`) in
    /// three bytes, and the number of values it stands for less one.
    halves: Vec<[u8; 3]>,
    values: Vec<u8>,
    /// Where in the file the index, the block lengths and the blocks are.
    index: Vec<u8>,
    lengths: Vec<u8>,
    data_at: u64,
}

/// The two halves of a symbol. A symbol that stands for one value holds it
/// in the first 12 bits.
fn halves_of(entry: [u8; 3]) -> (usize, usize) {
    let [low, middle, high] = entry.map(usize::from);
    ((middle & 15) << 8 | low, high << 4 | middle >> 4)
}

impl Pairs {
    /// Reads the header of a part of `size` positions: its flags, and what
    /// is needed to decode it. `keep_constant` says whether the byte of a
    /// part with one value is the value (WDL) or not used (DTZ).
    ///
    /// # Errors
    ///
    /// [`Stop::Short`] if the bytes end too early, [`Stop::Broken`] if they
    /// cannot be right.
    pub fn read(
        cursor: &mut Cursor<'_>,
        size: u64,
        keep_constant: bool,
    ) -> Result<(u8, Pairs), Stop> {
        let flags = cursor.byte()?;
        let block_bits = cursor.byte()?;
        if flags & 0x80 != 0 {
            let value = if keep_constant { block_bits } else { 0 };
            return Ok((flags, Pairs::Constant(value)));
        }
        let index_bits = cursor.byte()?;
        let padding = cursor.byte()?;
        let stored = cursor.take(4)?;
        let stored = u32::from_le_bytes([stored[0], stored[1], stored[2], stored[3]]);
        let listed = stored.checked_add(u32::from(padding)).ok_or(Stop::Broken)?;
        let max_len = cursor.byte()?;
        let min_len = cursor.byte()?;
        if block_bits > MAX_BLOCK_BITS
            || !(1..=40).contains(&index_bits)
            || min_len == 0
            || min_len > max_len
            || max_len > MAX_CODE_LEN
            || stored == 0
        {
            return Err(Stop::Broken);
        }
        let first_symbol: Vec<u16> = (min_len..=max_len)
            .map(|_| cursor.u16())
            .collect::<Result<_, _>>()?;
        let symbols = usize::from(cursor.u16()?);
        if symbols == 0 || symbols > MAX_SYMBOLS {
            return Err(Stop::Broken);
        }
        let halves: Vec<[u8; 3]> = cursor.take(3 * symbols)?.as_chunks().0.to_vec();
        cursor.take(symbols & 1)?;
        let values = Self::values(&halves)?;
        let base = Self::bases(&first_symbol, min_len)?;
        Ok((
            flags,
            Pairs::Blocks(Blocks {
                block_bits,
                index_bits,
                stored,
                listed,
                entries: size.div_ceil(1 << index_bits),
                min_len,
                base,
                first_symbol,
                halves,
                values,
                index: Vec::new(),
                lengths: Vec::new(),
                data_at: 0,
            }),
        ))
    }

    /// The first code word of each length, moved to the top of 64 bits.
    fn bases(first_symbol: &[u16], min_len: u8) -> Result<Vec<u64>, Broken> {
        let mut base = vec![0u64; first_symbol.len()];
        for i in (0..first_symbol.len().saturating_sub(1)).rev() {
            let next = base[i + 1] + u64::from(first_symbol[i]);
            base[i] = next
                .checked_sub(u64::from(first_symbol[i + 1]))
                .ok_or(Broken)?
                / 2;
        }
        for (base, len) in base.iter_mut().zip(u32::from(min_len)..) {
            // A code word must fit its length.
            if *base >> len != 0 {
                return Err(Broken);
            }
            *base <<= 64 - len;
        }
        Ok(base)
    }

    /// How many values each symbol stands for, less one. Refuses halves
    /// that do not exist, a symbol that contains itself, and one that
    /// stands for more than 256 values.
    fn values(halves: &[[u8; 3]]) -> Result<Vec<u8>, Broken> {
        let mut values: Vec<Option<u8>> = vec![None; halves.len()];
        let mut open = vec![false; halves.len()];
        let mut stack = Vec::new();
        for symbol in 0..halves.len() {
            stack.push(symbol);
            while let Some(&symbol) = stack.last() {
                if values[symbol].is_some() {
                    stack.pop();
                    continue;
                }
                let (first, second) = halves_of(halves[symbol]);
                if second == MAX_SYMBOLS {
                    values[symbol] = Some(0);
                    stack.pop();
                    continue;
                }
                let first_values = *values.get(first).ok_or(Broken)?;
                let second_values = *values.get(second).ok_or(Broken)?;
                if let (Some(first), Some(second)) = (first_values, second_values) {
                    let sum = u16::from(first) + u16::from(second) + 1;
                    values[symbol] = Some(u8::try_from(sum).map_err(|_| Broken)?);
                    stack.pop();
                    continue;
                }
                // Seen before and still not known: it contains itself.
                if std::mem::replace(&mut open[symbol], true) {
                    return Err(Broken);
                }
                for (half, known) in [(first, first_values), (second, second_values)] {
                    if known.is_none() {
                        stack.push(half);
                    }
                }
            }
        }
        values
            .into_iter()
            .collect::<Option<Vec<u8>>>()
            .ok_or(Broken)
    }

    /// The bytes of the index, the block lengths and the blocks.
    #[must_use]
    pub fn section_lens(&self) -> [u64; 3] {
        match self {
            Pairs::Constant(_) => [0; 3],
            Pairs::Blocks(blocks) => [
                6 * blocks.entries,
                2 * u64::from(blocks.listed),
                u64::from(blocks.stored) << blocks.block_bits,
            ],
        }
    }

    /// Takes the index, the block lengths, and where the blocks begin.
    pub fn set_sections(&mut self, index: Vec<u8>, lengths: Vec<u8>, data_at: u64) {
        if let Pairs::Blocks(blocks) = self {
            blocks.index = index;
            blocks.lengths = lengths;
            blocks.data_at = data_at;
        }
    }

    /// The bytes of memory it holds, for the record.
    #[must_use]
    pub fn memory(&self) -> usize {
        match self {
            Pairs::Constant(_) => 0,
            Pairs::Blocks(blocks) => {
                blocks.index.len() + blocks.lengths.len() + 4 * blocks.halves.len()
            }
        }
    }

    /// The value of position `number`: 12 bits as stored. `read_at` fills
    /// a buffer from a place in the file.
    ///
    /// # Errors
    ///
    /// [`Broken`] if the file cannot be read there or what it holds cannot
    /// be right.
    pub fn value(
        &self,
        number: u64,
        read_at: impl FnOnce(&mut [u8], u64) -> std::io::Result<()>,
    ) -> Result<u16, Broken> {
        let blocks = match self {
            Pairs::Constant(value) => return Ok(u16::from(*value)),
            Pairs::Blocks(blocks) => blocks,
        };
        let (block, value) = blocks.find(number)?;
        let len = 1usize << blocks.block_bits;
        let at = blocks.data_at + (u64::from(block) << blocks.block_bits);
        // Nearly every block is this small.
        let mut small = [0; 1024];
        let mut large;
        let bytes = if len <= small.len() {
            &mut small[..len]
        } else {
            large = vec![0; len];
            &mut large[..]
        };
        read_at(bytes, at).map_err(|_| Broken)?;
        blocks.decode(bytes, value)
    }
}

impl Blocks {
    /// The number of values in `block`, less one.
    fn length(&self, block: u32) -> Result<i64, Broken> {
        let at = 2 * block as usize;
        let bytes = self.lengths.get(at..at + 2).ok_or(Broken)?;
        Ok(i64::from(u16::from_le_bytes([bytes[0], bytes[1]])))
    }

    /// The block that holds the value of position `number`, and the place
    /// of the value in it.
    fn find(&self, number: u64) -> Result<(u32, u32), Broken> {
        // Each index entry tells the block and place of the position in the
        // middle of its range; from there it is a walk over the lengths.
        let entry = usize::try_from(number >> self.index_bits).map_err(|_| Broken)?;
        let bytes = entry
            .checked_mul(6)
            .and_then(|at| self.index.get(at..at + 6))
            .ok_or(Broken)?;
        let mut block = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let middle = 1i64 << (self.index_bits - 1);
        let within = (number & ((1 << self.index_bits) - 1)) as i64;
        let mut place = i64::from(u16::from_le_bytes([bytes[4], bytes[5]])) + within - middle;
        while place < 0 {
            block = block.checked_sub(1).ok_or(Broken)?;
            place += self.length(block)? + 1;
        }
        loop {
            let length = self.length(block)?;
            if place <= length {
                break;
            }
            place -= length + 1;
            block += 1;
        }
        if block >= self.stored {
            return Err(Broken);
        }
        Ok((block, u32::try_from(place).map_err(|_| Broken)?))
    }

    /// The value at `place` in the block with these bytes.
    fn decode(&self, bytes: &[u8], mut place: u32) -> Result<u16, Broken> {
        // The next bits of the block, from the top. Past its end come zeros
        // the code never needs.
        let mut words = bytes.as_chunks::<4>().0.iter();
        let mut word = || {
            words.next().map_or(0, |b| {
                u64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
            })
        };
        let mut bits = word() << 32 | word();
        let mut empty = 0;
        // Each symbol takes a bit at least, so a block has no more symbols
        // than bits.
        for _ in 0..=8 * bytes.len() {
            let at = self
                .base
                .iter()
                .position(|&base| bits >= base)
                .ok_or(Broken)?;
            let len = u32::from(self.min_len) + at as u32;
            let symbol = u64::from(self.first_symbol[at]) + ((bits - self.base[at]) >> (64 - len));
            let symbol = usize::try_from(symbol).map_err(|_| Broken)?;
            let values = u32::from(*self.values.get(symbol).ok_or(Broken)?);
            if place <= values {
                return self.expand(symbol, place);
            }
            place -= values + 1;
            bits <<= len;
            empty += len;
            if empty >= 32 {
                empty -= 32;
                bits |= word() << empty;
            }
        }
        Err(Broken)
    }

    /// The value at `place` among those `symbol` stands for. The symbols
    /// were checked when they were read: a half exists and is smaller.
    fn expand(&self, mut symbol: usize, mut place: u32) -> Result<u16, Broken> {
        while self.values[symbol] != 0 {
            let (first, second) = halves_of(self.halves[symbol]);
            let values = u32::from(self.values[first]);
            if place <= values {
                symbol = first;
            } else {
                place -= values + 1;
                symbol = second;
            }
        }
        u16::try_from(halves_of(self.halves[symbol]).0).map_err(|_| Broken)
    }
}
