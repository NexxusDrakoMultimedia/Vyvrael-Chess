// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Which pieces are on the board, and what a table for them is called.

use crate::board::{Color, PieceKind, Position};

/// The most pieces, kings included, a table may have here.
pub const MAX_PIECES: usize = 5;

/// The letters of a table's name and the kinds they stand for, in the order
/// the names use.
const LETTERS: [(char, PieceKind); 5] = [
    ('Q', PieceKind::Queen),
    ('R', PieceKind::Rook),
    ('B', PieceKind::Bishop),
    ('N', PieceKind::Knight),
    ('P', PieceKind::Pawn),
];

/// The pieces of both sides beside the kings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Material {
    /// How many of each kind, by side and [`PieceKind::index`].
    counts: [[u8; 5]; 2],
}

impl Material {
    /// The material of `pos`.
    #[must_use]
    pub fn of(pos: &Position) -> Material {
        let mut counts = [[0; 5]; 2];
        for color in Color::ALL {
            for (_, kind) in LETTERS {
                // At most 63 pieces of a kind fit beside a king.
                counts[color.index()][kind.index()] = pos.pieces_of(color, kind).count() as u8;
            }
        }
        Material { counts }
    }

    /// Reads a table's name, such as `KRPvKR`: White's pieces, then
    /// Black's, each side with its king first and then in the order `QRBNP`.
    /// `None` for anything else, for bare kings and for more than
    /// [`MAX_PIECES`] pieces.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Material> {
        let (white, black) = name.split_once('v')?;
        let mut counts = [[0u8; 5]; 2];
        for (side, letters) in [white, black].into_iter().enumerate() {
            let mut order = 0;
            for letter in letters.strip_prefix('K')?.chars() {
                let place = LETTERS.iter().position(|&(known, _)| known == letter)?;
                if place < order {
                    return None;
                }
                order = place;
                let count = &mut counts[side][LETTERS[place].1.index()];
                *count = count.checked_add(1)?;
            }
        }
        let material = Material { counts };
        (3..=MAX_PIECES)
            .contains(&material.pieces())
            .then_some(material)
    }

    /// The name of the table for this material, White's pieces first.
    #[must_use]
    pub fn name(&self) -> String {
        let side = |counts: &[u8; 5]| {
            let mut out = String::from("K");
            for (letter, kind) in LETTERS {
                for _ in 0..counts[kind.index()] {
                    out.push(letter);
                }
            }
            out
        };
        format!("{}v{}", side(&self.counts[0]), side(&self.counts[1]))
    }

    /// The same with the colours exchanged.
    #[must_use]
    pub const fn flipped(&self) -> Material {
        Material {
            counts: [self.counts[1], self.counts[0]],
        }
    }

    /// The number of pieces, both kings included.
    #[must_use]
    pub fn pieces(&self) -> usize {
        2 + self
            .counts
            .iter()
            .flatten()
            .map(|&count| usize::from(count))
            .sum::<usize>()
    }

    /// How many pieces of `kind` that side has: one king, always.
    #[must_use]
    pub const fn count(&self, color: Color, kind: PieceKind) -> usize {
        match kind {
            PieceKind::King => 1,
            _ => self.counts[color.index()][kind.index()] as usize,
        }
    }

    /// Whether either side has a pawn.
    #[must_use]
    pub const fn has_pawns(&self) -> bool {
        self.count(Color::White, PieceKind::Pawn) + self.count(Color::Black, PieceKind::Pawn) > 0
    }

    /// Whether both sides have the same pieces.
    #[must_use]
    pub fn is_symmetric(&self) -> bool {
        self.counts[0] == self.counts[1]
    }

    /// Whether the kings are the only pieces there is just one of. Such a
    /// table numbers its positions by the two kings first.
    #[must_use]
    pub fn only_kings_are_single(&self) -> bool {
        self.counts.iter().flatten().all(|&count| count != 1)
    }

    /// How many pawns the leading group of a table with pawns has, and how
    /// many the other side's pawns are: the side with fewer pawns leads,
    /// White if they are equal, unless that side has none.
    #[must_use]
    pub const fn pawn_groups(&self) -> [usize; 2] {
        let white = self.count(Color::White, PieceKind::Pawn);
        let black = self.count(Color::Black, PieceKind::Pawn);
        if black > 0 && (white == 0 || white > black) {
            [black, white]
        } else {
            [white, black]
        }
    }

    /// A number for the material, distinct for all that have a table.
    #[must_use]
    pub fn key(&self) -> u32 {
        self.counts
            .iter()
            .flatten()
            .fold(0, |key, &count| key << 3 | u32::from(count.min(7)))
    }
}

/// Every material of 3 to [`MAX_PIECES`] pieces, each once, not counting
/// the same with the colours exchanged.
#[cfg(test)]
pub(super) fn all_tables() -> Vec<Material> {
    let mut found: Vec<Material> = Vec::new();
    let mut sides = vec![String::from("K")];
    let mut from = 0;
    for _ in 0..MAX_PIECES - 2 {
        let until = sides.len();
        for i in from..until {
            for (letter, _) in LETTERS {
                sides.push(format!("{}{letter}", sides[i]));
            }
        }
        from = until;
    }
    for white in &sides {
        for black in &sides {
            if let Some(material) = Material::from_name(&format!("{white}v{black}")) {
                let same = |known: &Material| *known == material || *known == material.flipped();
                if !found.iter().any(same) {
                    found.push(material);
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read_and_written() {
        for name in ["KQvK", "KRPvKR", "KBNvKP", "KNNvKP", "KvKQ", "KPPPvK"] {
            assert_eq!(Material::from_name(name).unwrap().name(), name);
        }
        for bad in [
            "", "v", "KvK", "KQ", "QvK", "KQvQ", "KPRvK", "KQvKv", "kqvk", "KKvK", "KQQvKRR",
            "KQvK ", "KXvK", "KvKPR",
        ] {
            assert_eq!(Material::from_name(bad), None, "{bad}");
        }
    }

    /// 5 endings of three pieces, 30 of four and 110 of five.
    #[test]
    fn there_are_145_tables_of_up_to_five_pieces() {
        let all = all_tables();
        let of = |pieces| all.iter().filter(|m| m.pieces() == pieces).count();
        assert_eq!((of(3), of(4), of(5)), (5, 30, 110));
        let mut keys: Vec<u32> = all
            .iter()
            .flat_map(|m| [m.key(), m.flipped().key()])
            .collect();
        keys.sort_unstable();
        keys.dedup();
        let symmetric = all.iter().filter(|m| m.is_symmetric()).count();
        assert_eq!(keys.len(), 2 * all.len() - symmetric, "keys are distinct");
    }

    #[test]
    fn material_of_a_position() {
        let pos = Position::from_fen("8/8/4k3/3r4/8/2P5/1K1R4/8 w - - 0 1").unwrap();
        let material = Material::of(&pos);
        assert_eq!(material.name(), "KRPvKR");
        assert_eq!(material.flipped().name(), "KRvKRP");
        assert_eq!(material.pieces(), 5);
        assert!(material.has_pawns() && !material.is_symmetric());
        assert_eq!(material.pawn_groups(), [1, 0]);
    }

    #[test]
    fn pawn_groups_and_single_pieces() {
        let of = |name| Material::from_name(name).unwrap();
        assert_eq!(of("KPPvKP").pawn_groups(), [1, 2]);
        assert_eq!(of("KPvKP").pawn_groups(), [1, 1]);
        assert_eq!(of("KPvKPP").pawn_groups(), [1, 2]);
        assert_eq!(of("KQvKP").pawn_groups(), [1, 0]);
        assert!(of("KQQvK").only_kings_are_single());
        assert!(!of("KQvK").only_kings_are_single());
        assert!(!of("KQvKQ").only_kings_are_single());
    }
}
