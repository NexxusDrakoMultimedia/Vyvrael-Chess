// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Test code: writes small tables in the Syzygy format, with the solver's
//! results, so that the reader and the prober are tested without a real
//! file. Runs of one value become symbols that double in length; the code
//! has two lengths. The real files are packed far better, and the tests
//! against them are in `file_tests.rs`.

use std::path::PathBuf;

use super::index::{Layout, put_leading_pawn_first, tests::plain_bytes};
use super::material::Material;
use super::solver::{Ending, Solved};
use super::table::Kind;
use crate::board::{Color, PieceKind};

/// A block has 2 to this many bytes, an index entry is for 2 to this many
/// positions, and the longest run is 2 to this many values.
const BLOCK_BITS: u8 = 6;
const INDEX_BITS: u8 = 9;
const RUN_BITS: usize = 6;

/// One part, packed: header, index, block lengths and blocks.
struct Packed {
    header: Vec<u8>,
    index: Vec<u8>,
    lengths: Vec<u8>,
    blocks: Vec<u8>,
}

/// Packs `values`; `flags` is the first byte of the header.
fn pack(values: &[u16], flags: u8) -> Packed {
    let mut packed = Packed {
        header: vec![flags],
        index: Vec::new(),
        lengths: Vec::new(),
        blocks: Vec::new(),
    };
    if values.iter().all(|value| *value == values[0]) {
        packed.header = vec![flags | 0x80, values[0] as u8];
        return packed;
    }
    // Symbol `value * runs + k` stands for 2 to the k of that value.
    let runs = RUN_BITS + 1;
    let symbols = (usize::from(*values.iter().max().unwrap()) + 1) * runs;
    let short_len = (symbols - 1).ilog2();
    // So many symbols, the first ones, have a bit more than the others.
    let long = 2 * (symbols - (1 << short_len));
    let code = |symbol: usize| {
        if symbol < long {
            (symbol as u64, short_len + 1)
        } else {
            ((long / 2 + symbol - long) as u64, short_len)
        }
    };

    // Blocks: bits from the top, and the number of values in each.
    let mut starts = Vec::new();
    let (mut bits, mut at) = (Vec::new(), 0);
    starts.push(0);
    while at < values.len() {
        let run = values[at..]
            .iter()
            .take_while(|v| **v == values[at])
            .count();
        let k = (run.ilog2() as usize).min(RUN_BITS);
        let (word, len) = code(usize::from(values[at]) * runs + k);
        if bits.len() + len as usize > 8 << BLOCK_BITS {
            bits.resize(8 << BLOCK_BITS, false);
            starts.push(at);
        }
        let used = bits.len() % (8 << BLOCK_BITS);
        if used == 0 && !bits.is_empty() {
            packed.blocks.extend(bytes_of(&bits));
            bits.clear();
        }
        bits.extend((0..len).rev().map(|bit| word >> bit & 1 != 0));
        at += 1 << k;
    }
    bits.resize(8 << BLOCK_BITS, false);
    packed.blocks.extend(bytes_of(&bits));
    for (i, start) in starts.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(values.len());
        packed
            .lengths
            .extend(((end - start - 1) as u16).to_le_bytes());
    }
    for entry in 0..values.len().div_ceil(1 << INDEX_BITS) {
        let middle = (entry << INDEX_BITS) + (1 << (INDEX_BITS - 1));
        let block = starts.partition_point(|start| *start <= middle) - 1;
        packed.index.extend((block as u32).to_le_bytes());
        packed
            .index
            .extend(((middle - starts[block]) as u16).to_le_bytes());
    }

    let header = &mut packed.header;
    header.extend([BLOCK_BITS, INDEX_BITS, 0]);
    header.extend((starts.len() as u32).to_le_bytes());
    header.extend([short_len as u8 + 1, short_len as u8]);
    header.extend((long as u16).to_le_bytes());
    header.extend(0u16.to_le_bytes());
    header.extend((symbols as u16).to_le_bytes());
    for symbol in 0..symbols {
        let (first, second) = if symbol % runs == 0 {
            (symbol / runs, 0xFFF)
        } else {
            (symbol - 1, symbol - 1)
        };
        header.extend([
            first as u8,
            (first >> 8 | (second & 15) << 4) as u8,
            (second >> 4) as u8,
        ]);
    }
    if symbols % 2 == 1 {
        header.push(0);
    }
    packed
}

fn bytes_of(bits: &[bool]) -> Vec<u8> {
    bits.chunks(8)
        .map(|byte| byte.iter().fold(0, |sum, &bit| sum << 1 | u8::from(bit)))
        .collect()
}

/// The table of `table` kind for king and `kind` against king, as a file.
/// A DTZ table is for White to move, its distances listed in a map.
pub(super) fn table(kind: PieceKind, table: Kind) -> Vec<u8> {
    let letter = kind.to_char().to_ascii_uppercase();
    let material = Material::from_name(&format!("K{letter}vK")).unwrap();
    let files = if material.has_pawns() { 4 } else { 1 };
    let sides = if table == Kind::Wdl { 2 } else { 1 };
    let layout_bytes = plain_bytes(&material);
    let layouts: Vec<Layout> = (0..files)
        .map(|file| Layout::read(&material, &layout_bytes, 0, file).unwrap())
        .collect();

    // Draws are 2 in a WDL table; where nothing is asked, 0 does.
    let mut values: Vec<Vec<u16>> = Vec::new();
    for layout in &layouts {
        for _ in 0..sides {
            let blank = if table == Kind::Wdl { 2 } else { 0 };
            values.push(vec![blank; layout.size() as usize]);
        }
    }
    let mut distances: Vec<u16> = vec![0];
    for (pos, solved) in Ending::of(kind).positions(kind) {
        let side = pos.side_to_move().index();
        let mut squares: Vec<usize> = layouts[0]
            .pieces()
            .map(|piece| {
                pos.pieces_of(piece.color, piece.kind)
                    .lsb()
                    .unwrap()
                    .index()
            })
            .collect();
        let file = if material.has_pawns() {
            put_leading_pawn_first(&mut squares[..1]).unwrap()
        } else {
            0
        };
        let number = layouts[file].number(&squares).unwrap() as usize;
        match (table, solved) {
            (Kind::Wdl, Solved::Win(_)) => values[file * 2 + side][number] = 4,
            (Kind::Wdl, Solved::Loss(_)) => values[file * 2 + side][number] = 0,
            (Kind::Dtz, Solved::Win(plies)) if pos.side_to_move() == Color::White => {
                let plies = plies - 1;
                let place = distances.iter().position(|known| *known == plies);
                values[file][number] = place.unwrap_or_else(|| {
                    distances.push(plies);
                    distances.len() - 1
                }) as u16;
            }
            _ => {}
        }
    }

    let split = table == Kind::Dtz || !material.is_symmetric();
    let mut out = table.magic().to_vec();
    out.push(u8::from(split) | u8::from(material.has_pawns()) << 1);
    for _ in 0..files {
        out.extend(&layout_bytes);
    }
    align(&mut out, 2);
    // DTZ: the values are places in the map (2), and count plies (4).
    let flags = if table == Kind::Dtz { 2 | 4 } else { 0 };
    let parts: Vec<Packed> = values.iter().map(|values| pack(values, flags)).collect();
    for part in &parts {
        out.extend(&part.header);
    }
    if table == Kind::Dtz {
        for _ in 0..files {
            out.push(distances.len() as u8);
            out.extend(distances.iter().map(|plies| *plies as u8));
            out.extend([0; 3]);
        }
        align(&mut out, 2);
    }
    for part in &parts {
        out.extend(&part.index);
    }
    for part in &parts {
        out.extend(&part.lengths);
    }
    for part in &parts {
        align(&mut out, 64);
        out.extend(&part.blocks);
    }
    align(&mut out, 64);
    // Where a real file has its checksum.
    out.extend([0; 16]);
    out
}

fn align(out: &mut Vec<u8>, step: usize) {
    out.resize(out.len().next_multiple_of(step), 0);
}

/// A folder of its own for one test, removed at the end.
pub(crate) struct Folder(pub(super) PathBuf);

impl Folder {
    pub(crate) fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("vyvrael-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    /// A folder with both tables of king and each of `kinds` against king.
    pub(crate) fn with_tables(name: &str, kinds: &[PieceKind]) -> Folder {
        let folder = Folder::new(name);
        for &kind in kinds {
            for extension in ["rtbw", "rtbz"] {
                folder.write_table(kind, extension);
            }
        }
        folder
    }

    /// Writes the table of king and `kind` against king with that
    /// extension.
    pub(crate) fn write_table(&self, kind: PieceKind, extension: &str) {
        let which = if extension == Kind::Wdl.extension() {
            Kind::Wdl
        } else {
            Kind::Dtz
        };
        let letter = kind.to_char().to_ascii_uppercase();
        self.write(&format!("K{letter}vK.{extension}"), &table(kind, which));
    }

    pub(crate) fn write(&self, name: &str, bytes: &[u8]) {
        std::fs::write(self.0.join(name), bytes).unwrap();
    }

    pub(crate) fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
