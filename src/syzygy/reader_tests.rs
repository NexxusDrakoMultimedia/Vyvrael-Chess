// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Tests of the reader on the small tables of `fixtures.rs`, sound and
//! damaged. No real file is needed.

use super::fixtures;
use super::material::Material;
use super::solver::{Ending, Solved};
use super::table::{Dtz, Kind, Table};
use crate::board::{Color, PieceKind, Position};

fn material(kind: PieceKind) -> Material {
    let letter = kind.to_char().to_ascii_uppercase();
    Material::from_name(&format!("K{letter}vK")).unwrap()
}

fn open(kind: PieceKind, table: Kind, bytes: Vec<u8>) -> Option<Table> {
    let len = bytes.len() as u64;
    Table::open(material(kind), table, Box::new(bytes), len).ok()
}

/// What was written is read back, for every position: without pawns, and
/// with pawns, whose table has a part for each file.
#[test]
fn fixtures_are_read_back() {
    for kind in [PieceKind::Rook, PieceKind::Pawn] {
        let wdl = open(kind, Kind::Wdl, fixtures::table(kind, Kind::Wdl)).expect("sound");
        let dtz = open(kind, Kind::Dtz, fixtures::table(kind, Kind::Dtz)).expect("sound");
        assert!(wdl.memory() > 0);
        for (pos, solved) in Ending::of(kind).positions(kind) {
            let value = match solved {
                Solved::Win(_) => 2,
                Solved::Loss(_) => -2,
                Solved::Draw | Solved::Illegal => 0,
            };
            assert_eq!(wdl.wdl(&pos), Ok(value), "{}", pos.to_fen());
            match solved {
                Solved::Win(plies) => {
                    assert_eq!(
                        dtz.dtz(&pos, 2),
                        Ok(Dtz::Plies(plies - 1)),
                        "{}",
                        pos.to_fen()
                    );
                }
                Solved::Loss(_) => assert_eq!(dtz.dtz(&pos, -2), Ok(Dtz::OtherSide)),
                Solved::Draw | Solved::Illegal => {}
            }
        }
    }
}

/// A file of another kind, for other pieces or of a wrong length is
/// refused.
#[test]
fn files_that_are_not_the_table_are_refused() {
    let rook = fixtures::table(PieceKind::Rook, Kind::Wdl);
    assert!(open(PieceKind::Rook, Kind::Wdl, rook.clone()).is_some());
    assert!(open(PieceKind::Queen, Kind::Wdl, rook.clone()).is_none());
    assert!(open(PieceKind::Pawn, Kind::Wdl, rook.clone()).is_none());
    assert!(open(PieceKind::Rook, Kind::Dtz, rook.clone()).is_none());
    assert!(open(PieceKind::Rook, Kind::Wdl, Vec::new()).is_none());
    assert!(open(PieceKind::Rook, Kind::Wdl, rook[1..].to_vec()).is_none());
    // Whole blocks missing at the end, or everything after the header.
    for missing in (64..rook.len()).step_by(64) {
        let bytes = rook[..rook.len() - missing].to_vec();
        assert!(
            open(PieceKind::Rook, Kind::Wdl, bytes).is_none(),
            "{missing}"
        );
    }
}

/// A position that is not of the table's material gives nothing.
#[test]
fn other_material_gives_nothing() {
    let kind = PieceKind::Rook;
    let table = open(kind, Kind::Wdl, fixtures::table(kind, Kind::Wdl)).unwrap();
    for fen in [
        "4k3/8/8/8/8/8/8/3QK3 w - - 0 1",
        "4k3/8/8/8/8/8/8/2RRK3 w - - 0 1",
    ] {
        let pos = Position::from_fen(fen).unwrap();
        assert_eq!(pos.side_to_move(), Color::White);
        assert!(table.wdl(&pos).is_err(), "{fen}");
    }
}
