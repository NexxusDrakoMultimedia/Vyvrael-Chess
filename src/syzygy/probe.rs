// SPDX-License-Identifier: GPL-3.0-or-later AND MIT
// Copyright (C) 2026 Nexxus Drako Multimedia
// Copyright (c) 2013-2018 Ronald de Man
// Copyright (c) 2015 basil00
// Modifications Copyright (c) 2016-2024 by Jon Dart
//
// Ported from Fathom's `tbprobe.c` (MIT; the notice is in
// docs/DEPENDENCIES.md, "Ported code").

//! The result of a position, from the tables.
//!
//! A table does not know en passant, and where a capture is best it may
//! hold a value that is too low, whichever compressed best. So a probe
//! plays the captures itself and takes the best of them and the table.

use super::folder::Tables;
use super::material::Material;
use super::table::Kind;
use crate::board::{MoveKind, Position};
use crate::movegen::{legal_moves, noisy_moves};

/// The result of a position for the side to move, both sides playing
/// perfectly, with the fifty-move rule counted from a capture or pawn move
/// just played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Wdl {
    /// Lost.
    Loss = -2,
    /// Lost but for the fifty-move rule, which makes it a draw.
    BlessedLoss = -1,
    /// Drawn.
    Draw = 0,
    /// Won but for the fifty-move rule, which makes it a draw.
    CursedWin = 1,
    /// Won.
    Win = 2,
}

impl Wdl {
    fn new(value: i32) -> Wdl {
        match value {
            i32::MIN..=-2 => Wdl::Loss,
            -1 => Wdl::BlessedLoss,
            0 => Wdl::Draw,
            1 => Wdl::CursedWin,
            2.. => Wdl::Win,
        }
    }
}

/// The positions after each legal capture, with whether it was en passant.
fn captures(pos: &Position) -> impl Iterator<Item = (Position, bool)> + '_ {
    let moves = noisy_moves(pos);
    (0..moves.as_slice().len()).filter_map(move |i| {
        let mv = moves.as_slice()[i];
        if !mv.is_capture() {
            return None;
        }
        let mut next = pos.clone();
        let _ = next.make_move(mv);
        (!next.can_capture_king()).then_some((next, mv.kind() == MoveKind::EnPassant))
    })
}

impl Tables {
    /// The result of `pos`. `None` if the tables cannot tell: too many
    /// pieces, castling rights, or a table that is missing or fails.
    #[must_use]
    pub fn probe_wdl(&self, pos: &Position) -> Option<Wdl> {
        if !self.covers(pos) {
            return None;
        }
        self.resolved_wdl(pos).map(|(value, _)| Wdl::new(value))
    }

    /// Whether `pos` is one that tables of this size can hold.
    fn covers(&self, pos: &Position) -> bool {
        pos.occupied().count() as usize <= self.largest() && pos.castling_rights().is_empty()
    }

    /// The value the table holds for `pos`, -2 to 2.
    fn stored_wdl(&self, pos: &Position) -> Option<i32> {
        let material = Material::of(pos);
        if material.pieces() == 2 {
            return Some(0);
        }
        self.look_up(Kind::Wdl, &material, |table| table.wdl(pos))
    }

    /// The value of `pos`, which has no en passant capture, between `alpha`
    /// and `beta`.
    fn alpha_beta(&self, pos: &Position, mut alpha: i32, beta: i32) -> Option<i32> {
        for (next, _) in captures(pos) {
            let value = -self.alpha_beta(&next, -beta, -alpha)?;
            if value >= beta {
                return Some(value);
            }
            alpha = alpha.max(value);
        }
        Some(self.stored_wdl(pos)?.max(alpha))
    }

    /// The value of `pos`, and whether a capture is known to reach it: one
    /// that wins (cursed or not), or an en passant capture that is the only
    /// best move. Such a position has no distance of its own in the tables.
    fn resolved_wdl(&self, pos: &Position) -> Option<(i32, bool)> {
        const NONE: i32 = -3;
        let (mut best, mut best_en_passant) = (NONE, NONE);
        for (next, en_passant) in captures(pos) {
            let value = -self.alpha_beta(&next, -2, -best)?;
            if value == 2 {
                return Some((2, true));
            }
            if en_passant {
                best_en_passant = best_en_passant.max(value);
            } else {
                best = best.max(value);
            }
        }
        let stored = self.stored_wdl(pos)?;
        if best_en_passant > best {
            if best_en_passant > stored {
                return Some((best_en_passant, true));
            }
            best = best_en_passant;
        }
        if best >= stored {
            return Some((best, best > 0));
        }
        // The table may say draw because it sees a stalemate, while the en
        // passant capture is a legal move and so forced.
        if best_en_passant > NONE
            && stored == 0
            && !pos.in_check()
            && legal_moves(pos)
                .as_slice()
                .iter()
                .all(|mv| mv.kind() == MoveKind::EnPassant)
        {
            return Some((best_en_passant, true));
        }
        Some((stored, false))
    }
}
