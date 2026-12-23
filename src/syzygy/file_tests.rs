// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Tests against real tables, which are never in the repository. They read
//! the folder named by `VYVRAEL_SYZYGY_PATH` and are skipped, with a
//! message, without it.

use super::folder::Tables;
use super::probe::Wdl;
use super::solver::{Ending, Solved};
use crate::board::{Color, PieceKind, Position};
use crate::movegen::legal_moves;

/// The real tables, or `None` with a message.
fn tables() -> Option<Tables> {
    let Ok(path) = std::env::var("VYVRAEL_SYZYGY_PATH") else {
        eprintln!("skipped: VYVRAEL_SYZYGY_PATH names no folder of Syzygy tables");
        return None;
    };
    Some(Tables::open(&path).expect("VYVRAEL_SYZYGY_PATH must hold tables"))
}

/// The position with the colours exchanged and turned upside down.
fn mirrored(pos: &Position) -> Position {
    let fen = pos.to_fen();
    let mut fields = fen.split(' ');
    let swap = |c: char| {
        if c.is_ascii_uppercase() {
            c.to_ascii_lowercase()
        } else {
            c.to_ascii_uppercase()
        }
    };
    let board: Vec<String> = fields
        .next()
        .unwrap()
        .split('/')
        .rev()
        .map(|rank| rank.chars().map(swap).collect())
        .collect();
    let side = if fields.next() == Some("w") { "b" } else { "w" };
    Position::from_fen(&format!("{} {side} - - 0 1", board.join("/"))).unwrap()
}

const KINDS: [PieceKind; 5] = [
    PieceKind::Pawn,
    PieceKind::Knight,
    PieceKind::Bishop,
    PieceKind::Rook,
    PieceKind::Queen,
];

/// Calls `check` for every position of the five 3-piece endings, with
/// either side holding the piece, one thread for each ending.
fn every_position(check: impl Fn(&Position, Solved) + Sync) {
    std::thread::scope(|scope| {
        for kind in KINDS {
            let check = &check;
            scope.spawn(move || {
                for (pos, solved) in Ending::of(kind).positions(kind) {
                    check(&pos, solved);
                    check(&mirrored(&pos), solved);
                }
            });
        }
    });
}

/// Every position of the five 3-piece endings has the result the solver
/// works out from the rules, with either side holding the piece.
#[test]
fn wdl_of_every_three_piece_position_is_the_solvers() {
    let Some(tables) = tables() else { return };
    every_position(|pos, solved| {
        let expected = match solved {
            Solved::Win(_) => Wdl::Win,
            Solved::Loss(_) => Wdl::Loss,
            Solved::Draw | Solved::Illegal => Wdl::Draw,
        };
        assert_eq!(tables.probe_wdl(pos), Some(expected), "{}", pos.to_fen());
    });
    assert!(tables.take_failures().is_empty());
}

/// The distance is the solver's, exactly: no 3-piece table counts in moves.
/// A checkmate on the board is -1 by convention.
#[test]
fn dtz_of_every_three_piece_position_is_the_solvers() {
    let Some(tables) = tables() else { return };
    every_position(|pos, solved| {
        let expected = match solved {
            Solved::Win(plies) => i32::from(plies),
            Solved::Loss(plies) => -i32::from(plies.max(1)),
            Solved::Draw | Solved::Illegal => 0,
        };
        assert_eq!(tables.probe_dtz(pos), Some(expected), "{}", pos.to_fen());
    });
    assert!(tables.take_failures().is_empty());
}

/// Results of python-chess, a prober written by others, for the committed
/// list: some positions of each table of 4 and 5 pieces, among them en
/// passant captures, cursed wins and blessed losses. It needs all 290
/// files.
#[test]
fn known_results_of_four_and_five_pieces_are_the_same() {
    let Some(tables) = tables() else { return };
    if (tables.wdl_count(), tables.dtz_count()) != (145, 145) {
        eprintln!("skipped: VYVRAEL_SYZYGY_PATH does not hold all tables of 3 to 5 pieces");
        return;
    }
    compare(&tables, include_str!("known_results.txt"));
}

/// Results of python-chess for a longer list made
/// outside the repository: `VYVRAEL_SYZYGY_LIST` names a file of lines
/// `FEN;wdl;dtz`.
#[test]
fn results_of_a_named_list_are_the_same() {
    let Some(tables) = tables() else { return };
    let Ok(list) = std::env::var("VYVRAEL_SYZYGY_LIST") else {
        eprintln!("skipped: VYVRAEL_SYZYGY_LIST names no list of results");
        return;
    };
    compare(
        &tables,
        &std::fs::read_to_string(list).expect("a readable list"),
    );
}

/// Checks the tables' results against lines of `FEN;wdl;dtz`.
fn compare(tables: &Tables, list: &str) {
    for line in list.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split(';').collect();
        let pos = Position::from_fen(fields[0]).expect(line);
        let wdl = tables.probe_wdl(&pos).map(|wdl| wdl as i32);
        assert_eq!(wdl, fields[1].parse().ok(), "{line}");
        assert_eq!(tables.probe_dtz(&pos), fields[2].parse().ok(), "{line}");
    }
    assert!(tables.take_failures().is_empty());
}

/// A lost side may take a rook though that loses too: such a move has no
/// distance to compare, so it is kept beside the longest defence. The
/// 4-piece tables are needed.
#[test]
fn a_lost_side_may_still_capture() {
    let Some(tables) = tables() else { return };
    if tables.largest() < 4 {
        eprintln!("skipped: VYVRAEL_SYZYGY_PATH holds no tables of 4 pieces");
        return;
    }
    let pos = Position::from_fen("8/8/8/7R/8/1k6/1R6/6K1 b - - 0 1").unwrap();
    let moves = legal_moves(&pos);
    let ranked = tables.rank_moves(&pos, moves.as_slice(), false).unwrap();
    assert_eq!((ranked.result, ranked.by_distance), (Wdl::Loss, true));
    let captures = ranked.best.iter().filter(|mv| mv.is_capture()).count();
    assert_eq!(captures, 1, "{:?}", ranked.best);
    assert!(ranked.best.len() > 1 && ranked.best.len() < moves.as_slice().len());
}

/// Castling rights and too many pieces are refused.
#[test]
fn positions_outside_the_tables_give_nothing() {
    let Some(tables) = tables() else { return };
    let castling = Position::from_fen("4k3/8/8/8/8/8/8/4K2R w K - 0 1").unwrap();
    assert_eq!(castling.side_to_move(), Color::White);
    assert_eq!(tables.probe_wdl(&castling), None);
    assert_eq!(tables.probe_dtz(&castling), None);
    let start = Position::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
    assert_eq!(tables.probe_wdl(&start.unwrap()), None);
}
