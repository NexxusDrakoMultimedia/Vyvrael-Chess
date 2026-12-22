// SPDX-License-Identifier: GPL-3.0-or-later AND MIT
// Copyright (C) 2026 Nexxus Drako Multimedia
// Copyright (c) 2013-2018 Ronald de Man
// Copyright (c) 2015 basil00
// Modifications Copyright (c) 2016-2024 by Jon Dart
//
// Ported from Fathom's `tbprobe.c` (MIT; the notice is in
// docs/DEPENDENCIES.md, "Ported code").

//! The number of a position within its table.
//!
//! A table stores one value for each placement of its pieces. Mirroring the
//! board (and, without pawns, turning it over the long diagonal) maps
//! several placements to one, pieces of one kind are not told apart, and
//! what is left is numbered group by group. Each part of a table chooses
//! the order of its pieces and groups for the best compression, so the
//! order is read from the file: a [`Layout`].

use super::material::{MAX_PIECES, Material};
use super::squares::{DIAGONAL, KINGS, LEADING_PAWN, LOWER, PAWN_ORDER, TRIANGLE};
use crate::board::{Color, Piece, PieceKind};

/// Placements of two kings that do not touch, after mirroring.
const KING_PAIRS: u64 = 462;
/// Placements of three different pieces, after mirroring.
const TRIPLES: u64 = 31_332;

/// The number of ways to choose `k` of `n`.
const fn choose(n: u64, k: u64) -> u64 {
    if n < k {
        return 0;
    }
    let (mut top, mut bottom, mut i) = (1, 1, 0);
    while i < k {
        top *= n - i;
        bottom *= i + 1;
        i += 1;
    }
    top / bottom
}

/// For a leading group of `count` pawns with its first pawn on the squares
/// of `file` (0 to 3) numbered below `until`: the placements of the others.
/// With `until` 6, the placements of the whole group on that file.
fn leading_pawns(count: usize, file: usize, until: usize) -> u64 {
    (0..until)
        .map(|rank| {
            let square = (rank + 1) * 8 + file;
            choose(u64::from(PAWN_ORDER[square]), count as u64 - 1)
        })
        .sum()
}

/// How one part of a table orders its pieces, and the size of that part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pieces: [Option<Piece>; MAX_PIECES],
    /// The first piece and the size of each group, in the order of
    /// `pieces`, with what the group's own number is multiplied by.
    groups: Vec<Group>,
    count: usize,
    has_pawns: bool,
    size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Group {
    len: usize,
    factor: u64,
}

/// A piece from its code in the file: 1 to 6 for White's pawn to king, 9 to
/// 14 for Black's.
fn piece_from_code(code: u8) -> Option<Piece> {
    let kind = *PieceKind::ALL.get(usize::from(code & 7).checked_sub(1)?)?;
    let color = if code & 8 == 0 {
        Color::White
    } else {
        Color::Black
    };
    Some(Piece::new(color, kind))
}

impl Layout {
    /// The bytes a layout takes in the file for `material`.
    #[must_use]
    pub fn encoded_len(material: &Material) -> usize {
        1 + usize::from(material.has_pawns() && material.pawn_groups()[1] > 0) + material.pieces()
    }

    /// Reads the layout from `bytes` ([`Layout::encoded_len`] of them), of
    /// which it takes the four bits above `shift`. `file` is the file of
    /// the leading pawn (0 to 3; 0 without pawns). `None` if the bytes do
    /// not describe a layout of this material.
    #[must_use]
    pub fn read(material: &Material, bytes: &[u8], shift: u32, file: usize) -> Option<Layout> {
        let has_pawns = material.has_pawns();
        let count = material.pieces();
        let more_pawns = has_pawns && material.pawn_groups()[1] > 0;
        if bytes.len() != Layout::encoded_len(material) || count > MAX_PIECES || file > 3 {
            return None;
        }
        let nibble = |at: usize| (bytes[at] >> shift) & 15;
        let mut pieces = [None; MAX_PIECES];
        for (at, piece) in pieces.iter_mut().enumerate().take(count) {
            *piece = Some(piece_from_code(nibble(at + 1 + usize::from(more_pawns)))?);
        }

        // The groups: the leading one, the other side's pawns, then each
        // run of the same piece.
        let mut lens = vec![if has_pawns {
            material.pawn_groups()[0]
        } else if material.only_kings_are_single() {
            2
        } else {
            3
        }];
        if more_pawns {
            lens.push(material.pawn_groups()[1]);
        }
        let numbered_first: usize = lens.iter().sum();
        let mut at = numbered_first;
        while at < count {
            let len = pieces[at..count]
                .iter()
                .take_while(|&&piece| piece == pieces[at])
                .count();
            lens.push(len);
            at += len;
        }
        if !Self::fits(material, &pieces[..count], &lens) {
            return None;
        }

        // The order in which the groups' numbers are combined: the leading
        // group and the other pawns come where the file says, the rest in
        // turn around them.
        let leading_at = nibble(0);
        let pawns_at = if more_pawns { nibble(1) } else { 15 };
        let mut factors = vec![0; lens.len()];
        let mut free = 64 - numbered_first as u64;
        let mut next = if more_pawns { 2 } else { 1 };
        let (mut leading_done, mut pawns_done) = (false, !more_pawns);
        let mut size: u64 = 1;
        for turn in 0..15 {
            let (group, ways) = if turn == leading_at {
                leading_done = true;
                let ways = if has_pawns {
                    leading_pawns(lens[0], file, 6)
                } else if lens[0] == 2 {
                    KING_PAIRS
                } else {
                    TRIPLES
                };
                (0, ways)
            } else if turn == pawns_at {
                pawns_done = true;
                (1, choose(48 - lens[0] as u64, lens[1] as u64))
            } else if next < lens.len() {
                let len = lens[next] as u64;
                let ways = choose(free, len);
                free -= len;
                next += 1;
                (next - 1, ways)
            } else {
                break;
            };
            factors[group] = size;
            size = size.checked_mul(ways)?;
        }
        if !leading_done || !pawns_done || next < lens.len() {
            return None;
        }
        let groups = lens
            .into_iter()
            .zip(factors)
            .map(|(len, factor)| Group { len, factor })
            .collect();
        Some(Layout {
            pieces,
            groups,
            count,
            has_pawns,
            size,
        })
    }

    /// Whether these are the pieces of `material`, grouped as a table is:
    /// each group of one piece only, except a leading one without pawns,
    /// which has the two kings or three pieces there is one of.
    fn fits(material: &Material, pieces: &[Option<Piece>], lens: &[usize]) -> bool {
        for color in Color::ALL {
            for kind in PieceKind::ALL {
                let piece = Some(Piece::new(color, kind));
                let count = pieces.iter().filter(|&&held| held == piece).count();
                if count != material.count(color, kind) {
                    return false;
                }
            }
        }
        let mut at = 0;
        for (group, &len) in lens.iter().enumerate() {
            let held = &pieces[at..at + len];
            at += len;
            let single = |piece: &Option<Piece>| {
                piece.is_some_and(|piece| material.count(piece.color, piece.kind) == 1)
            };
            let pawns = held
                .iter()
                .all(|piece| piece.is_some_and(|piece| piece.kind == PieceKind::Pawn));
            let good = if group == 0 && !material.has_pawns() {
                held.iter().all(single)
            } else {
                let expects_pawns =
                    material.has_pawns() && group < 1 + usize::from(material.pawn_groups()[1] > 0);
                pawns == expects_pawns && held.iter().all(|piece| *piece == held[0])
            };
            if !good {
                return false;
            }
        }
        true
    }

    /// The number of positions in this part of the table.
    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }

    /// The pieces, in the order their squares are to be given in.
    pub fn pieces(&self) -> impl Iterator<Item = Piece> + '_ {
        self.pieces.iter().take(self.count).flatten().copied()
    }

    /// How many pawns lead.
    #[must_use]
    pub fn leading_len(&self) -> usize {
        self.groups[0].len
    }

    /// The number of the position with the pieces on these squares (in the
    /// order of [`Layout::pieces`]). `None` for a placement that has none:
    /// touching kings, or a pawn on the first or last rank.
    ///
    /// With pawns, the leading pawn must be first: see
    /// [`put_leading_pawn_first`].
    #[must_use]
    pub fn number(&self, squares: &[usize]) -> Option<u64> {
        let mut held = [0; MAX_PIECES];
        let p = held.get_mut(..self.count)?;
        if squares.len() != p.len() {
            return None;
        }
        p.copy_from_slice(squares);

        // The first piece goes to the left half.
        if p[0] & 4 != 0 {
            p.iter_mut().for_each(|square| *square ^= 7);
        }
        let leading = self.groups[0];
        let mut number = if self.has_pawns {
            p[1..leading.len].sort_unstable_by_key(|&square| u8::MAX - PAWN_ORDER[square]);
            if p[..leading.len]
                .iter()
                .any(|square| !(8..56).contains(square))
            {
                return None;
            }
            // The first pawn's rank order is by square on its file.
            let file = p[0] & 7;
            let mut number = leading_pawns(leading.len, file, (p[0] >> 3) - 1);
            for (i, &square) in p.iter().enumerate().take(leading.len).skip(1) {
                number += choose(u64::from(PAWN_ORDER[square]), (leading.len - i) as u64);
            }
            number
        } else {
            Self::number_without_pawns(p, leading.len)?
        } * leading.factor;

        let mut done = leading.len;
        for (at, group) in self.groups.iter().enumerate().skip(1) {
            // The other side's pawns stand on 48 squares, not 64.
            let below = if self.has_pawns && at == 1 && self.other_pawns() {
                8
            } else {
                0
            };
            let (before, rest) = p.split_at_mut(done);
            let own = &mut rest[..group.len];
            own.sort_unstable();
            let mut sum = 0;
            for (i, &square) in own.iter().enumerate() {
                let skipped = before.iter().filter(|&&other| square > other).count();
                let free = square.checked_sub(skipped + below)?;
                sum += choose(free as u64, i as u64 + 1);
            }
            number += sum * group.factor;
            done += group.len;
        }
        (number < self.size).then_some(number)
    }

    /// Whether the second group is the other side's pawns.
    fn other_pawns(&self) -> bool {
        self.pieces[self.groups[0].len].is_some_and(|piece| piece.kind == PieceKind::Pawn)
    }

    /// The number of the leading group in a table without pawns: `len` is 2
    /// for the kings, 3 for three single pieces. Turns the whole board.
    fn number_without_pawns(p: &mut [usize], len: usize) -> Option<u64> {
        if p[0] & 32 != 0 {
            p.iter_mut().for_each(|square| *square ^= 56);
        }
        // Rank less file: above the long diagonal, on it, or below it.
        let side = |square: usize| (square >> 3).cmp(&(square & 7));
        let off = p.iter().position(|&square| side(square).is_ne());
        if off.is_some_and(|at| at < len && side(p[at]).is_gt()) {
            p.iter_mut()
                .for_each(|square| *square = (*square >> 3) | ((*square & 7) << 3));
        }
        if len == 2 {
            return u64::try_from(KINGS[usize::from(TRIANGLE[p[0]])][p[1]]).ok();
        }
        let on = |square: usize| side(square).is_eq();
        let (first, second, third) = (p[0], p[1], p[2]);
        // A square's number among those the pieces before it left free.
        let after1 = usize::from(second > first);
        let after2 = usize::from(third > first) + usize::from(third > second);
        let triangle = |square: usize| usize::from(TRIANGLE[square]);
        let diagonal = |square: usize| usize::from(DIAGONAL[square]);
        let lower = |square: usize| usize::from(LOWER[square]);
        let number = if !on(first) {
            triangle(first) * 63 * 62 + (second - after1) * 62 + (third - after2)
        } else if !on(second) {
            6 * 63 * 62 + diagonal(first) * 28 * 62 + lower(second) * 62 + (third - after2)
        } else if !on(third) {
            6 * 63 * 62
                + 4 * 28 * 62
                + diagonal(first) * 7 * 28
                + (diagonal(second) - after1) * 28
                + lower(third)
        } else {
            6 * 63 * 62
                + 4 * 28 * 62
                + 4 * 7 * 28
                + diagonal(first) * 7 * 6
                + (diagonal(second) - after1) * 6
                + (diagonal(third) - after2)
        };
        Some(number as u64)
    }
}

/// Puts the pawn that leads first among `pawns`, the squares of a table's
/// leading group, and returns its file counted from the nearer edge. The
/// part of the table to look in depends on that file.
pub fn put_leading_pawn_first(pawns: &mut [usize]) -> Option<usize> {
    for i in 1..pawns.len() {
        if LEADING_PAWN[pawns[0]] > LEADING_PAWN[pawns[i]] {
            pawns.swap(0, i);
        }
    }
    let file = pawns.first()? & 7;
    Some(file.min(7 - file))
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::rng::test_stream;
    use crate::syzygy::material::all_tables;

    /// The bytes of a layout that lists the pieces plainly: the leading
    /// group, the other side's pawns, then the rest by side and kind. Both
    /// halves of each byte are the same.
    pub(in crate::syzygy) fn plain_bytes(material: &Material) -> Vec<u8> {
        let code = |color: Color, kind: PieceKind| (kind.index() + 1 + 8 * color.index()) as u8;
        let mut pieces = Vec::new();
        for color in Color::ALL {
            for kind in PieceKind::ALL {
                for _ in 0..material.count(color, kind) {
                    pieces.push((color, kind));
                }
            }
        }
        let mut order = vec![0];
        if material.has_pawns() {
            let [leading, others] = material.pawn_groups();
            let leader = if material.count(Color::White, PieceKind::Pawn) == leading {
                Color::White
            } else {
                Color::Black
            };
            pieces.sort_by_key(|&(color, kind)| (kind != PieceKind::Pawn, color != leader));
            if others > 0 {
                order.push(1);
            }
        } else {
            let kings_only = material.only_kings_are_single();
            pieces.sort_by_key(|&(color, kind)| {
                let leads = if kings_only {
                    kind == PieceKind::King
                } else {
                    material.count(color, kind) == 1
                };
                !leads
            });
        }
        order.extend(pieces.iter().map(|&(color, kind)| code(color, kind)));
        order.iter().map(|nibble| nibble << 4 | nibble).collect()
    }

    /// The least of the placement's mirror images, pieces of one kind in
    /// order: equal for two placements only if they are the same position.
    fn canonical(pieces: &[Piece], squares: &[usize], has_pawns: bool) -> Vec<usize> {
        let turns = if has_pawns { 2 } else { 8 };
        (0..turns)
            .map(|turn| {
                let mut placed: Vec<(usize, usize)> = pieces
                    .iter()
                    .zip(squares)
                    .map(|(piece, &square)| {
                        let mut square = square;
                        if turn & 1 != 0 {
                            square ^= 7;
                        }
                        if turn & 2 != 0 {
                            square ^= 56;
                        }
                        if turn & 4 != 0 {
                            square = square >> 3 | (square & 7) << 3;
                        }
                        (piece.color.index() * 8 + piece.kind.index(), square)
                    })
                    .collect();
                placed.sort_unstable();
                placed.into_iter().map(|(_, square)| square).collect()
            })
            .min()
            .unwrap()
    }

    /// In every table each number is in range and stands for one position,
    /// up to mirroring. Tried on random placements, two pieces of each then
    /// moved over the whole board.
    #[test]
    fn no_two_positions_share_a_number() {
        let mut rng = test_stream(60);
        for material in all_tables() {
            let bytes = plain_bytes(&material);
            let files = if material.has_pawns() { 4 } else { 1 };
            let layouts: Vec<Layout> = (0..files)
                .map(|file| Layout::read(&material, &bytes, 0, file).expect("a sound layout"))
                .collect();
            let pieces: Vec<Piece> = layouts[0].pieces().collect();
            let mut seen: HashMap<(usize, u64), Vec<usize>> = HashMap::new();
            let mut numbered = 0;
            for _ in 0..4 {
                let mut base: Vec<usize> =
                    pieces.iter().map(|_| rng.next_below(64) as usize).collect();
                let first = rng.next_below(pieces.len() as u64) as usize;
                let second = rng.next_below(pieces.len() as u64) as usize;
                for both in 0..64 * 64 {
                    base[first] = both / 64;
                    base[second] = both % 64;
                    let mut squares = base.clone();
                    let twice = (1..squares.len()).any(|i| squares[..i].contains(&squares[i]));
                    let edge = |(piece, square): (&Piece, &usize)| {
                        piece.kind == PieceKind::Pawn && !(8..56).contains(square)
                    };
                    if twice || pieces.iter().zip(&squares).any(edge) {
                        continue;
                    }
                    let expected = canonical(&pieces, &squares, material.has_pawns());
                    let file = if material.has_pawns() {
                        let leading = layouts[0].leading_len();
                        put_leading_pawn_first(&mut squares[..leading]).unwrap()
                    } else {
                        0
                    };
                    // Touching kings have no number where the kings lead.
                    let Some(number) = layouts[file].number(&squares) else {
                        assert!(material.only_kings_are_single() && !material.has_pawns());
                        continue;
                    };
                    assert!(number < layouts[file].size());
                    numbered += 1;
                    let known = seen
                        .entry((file, number))
                        .or_insert_with(|| expected.clone());
                    assert_eq!(*known, expected, "{} number {number}", material.name());
                }
            }
            assert!(numbered > 1000, "{}", material.name());
        }
    }

    /// Mirroring a position does not change its number, except where the
    /// leading pieces all stand on a line of symmetry.
    #[test]
    fn a_mirrored_position_has_the_same_number() {
        let material = Material::from_name("KRvK").unwrap();
        let layout = Layout::read(&material, &plain_bytes(&material), 0, 0).unwrap();
        let number = layout.number(&[1, 34, 12]).unwrap();
        for turn in [7, 56, 63] {
            assert_eq!(
                layout.number(&[1 ^ turn, 34 ^ turn, 12 ^ turn]),
                Some(number)
            );
        }
        assert_eq!(layout.size(), TRIPLES);
    }

    /// Bytes that do not list the material's pieces are refused.
    #[test]
    fn unsound_layouts_are_refused() {
        let of = |name| Material::from_name(name).unwrap();
        let material = of("KRPvKP");
        let bytes = plain_bytes(&material);
        assert!(Layout::read(&material, &bytes, 0, 0).is_some());
        assert!(Layout::read(&material, &bytes, 0, 4).is_none());
        assert!(Layout::read(&material, &bytes[1..], 0, 0).is_none());
        assert!(Layout::read(&of("KRPvKN"), &bytes, 0, 0).is_none());
        for (at, value) in [
            (0, 0x99),
            (1, 0x00),
            (2, 0x99),
            (3, 0x77),
            (4, 0x00),
            (5, 0xFF),
        ] {
            let mut bad = bytes.clone();
            bad[at] = value;
            assert!(
                Layout::read(&material, &bad, 0, 0).is_none(),
                "{at}: {value}"
            );
        }
    }
}
