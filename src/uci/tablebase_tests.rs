// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Tests of the tablebase options, with small tables written by test code.

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use super::Engine;
use crate::board::PieceKind;
use crate::syzygy::Wdl;
use crate::syzygy::fixtures::Folder;

/// An output the test can read back.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A new engine after `lines`, and what it wrote; the last search has
/// ended.
fn after(lines: &[&str]) -> (Engine, Vec<String>) {
    let captured = Captured::default();
    let mut engine = Engine::new(Box::new(captured.clone()));
    for line in lines {
        assert!(engine.handle(line), "{line}");
    }
    engine.wait();
    let bytes = captured.0.lock().unwrap().clone();
    let text = String::from_utf8(bytes).unwrap();
    (engine, text.lines().map(str::to_owned).collect())
}

/// A folder with the tables of king and rook, and of king and queen.
fn folder(name: &str) -> Folder {
    Folder::with_tables(name, &[PieceKind::Rook, PieceKind::Queen])
}

fn set_path(folder: &Folder) -> String {
    format!("setoption name SyzygyPath value {}", folder.path())
}

#[test]
fn a_path_is_opened_and_reported() {
    let folder = folder("uci-opened");
    let set = set_path(&folder);
    // The same path again says nothing, and neither does taking it away.
    let (engine, lines) = after(&[&set, &set, "setoption name SyzygyPath value <empty>"]);
    assert_eq!(
        lines,
        ["info string SyzygyPath: 2 WDL and 2 DTZ tables, up to 3 pieces"]
    );
    assert_eq!(engine.options().syzygy_path, "");
}

#[test]
fn a_path_without_tables_is_refused_with_the_reason() {
    let folder = folder("uci-refused");
    let missing = format!("{}/missing", folder.path());
    let (engine, lines) = after(&[
        &set_path(&folder),
        &format!("setoption name SyzygyPath value {missing}"),
    ]);
    assert_eq!(lines.len(), 2);
    assert!(lines[1].starts_with("info string SyzygyPath: cannot read the folder "));
    assert!(lines[1].ends_with("; no tablebases are used"));
    assert_eq!(engine.options().syzygy_path, "");
}

#[test]
fn bad_and_missing_files_are_named() {
    let folder = Folder::new("uci-partial");
    folder.write_table(PieceKind::Rook, "rtbw");
    folder.write("KQvK.rtbw", b"not a table");
    let (_, lines) = after(&[&set_path(&folder)]);
    assert_eq!(
        lines,
        [
            "info string SyzygyPath: 1 WDL and 0 DTZ tables, up to 3 pieces",
            "info string SyzygyPath: left out, not sound tables: KQvK.rtbw",
            "info string SyzygyPath: DTZ tables are missing; where one is needed, a won ending \
             is not lost but may not make progress",
        ]
    );
}

const ROOK: &str = "position fen 8/8/8/3k4/8/8/2R5/3K4 w - - 0 1";

fn best(lines: &[String]) -> &str {
    lines.last().unwrap().strip_prefix("bestmove ").unwrap()
}

/// A rook beside the enemy king is lost: of the two moves allowed only the
/// other one is searched.
#[test]
fn the_root_keeps_to_moves_that_hold_the_result() {
    let folder = folder("uci-root");
    let set = set_path(&folder);
    let (engine, lines) = after(&[&set, ROOK, "go depth 3 searchmoves c2c4 c2c5 c2c3"]);
    assert_eq!(best(&lines), "c2c3");
    let ranked = engine.rank_root(&[]).unwrap();
    assert_eq!((ranked.result, ranked.by_distance), (Wdl::Win, true));
    assert!(
        ranked
            .best
            .iter()
            .all(|mv| !["c2c4", "c2c5"].contains(&&*mv.to_string()))
    );
}

/// Nothing is ranked at limited strength, above the piece limit, without a
/// path, or in a position no table covers.
#[test]
fn when_the_root_is_not_ranked() {
    let folder = folder("uci-unranked");
    let set = set_path(&folder);
    let ranked = |more: &[&str]| {
        let mut lines = vec![set.as_str(), ROOK];
        lines.extend(more);
        after(&lines).0.rank_root(&[]).is_some()
    };
    assert!(ranked(&[]));
    assert!(ranked(&["setoption name SyzygyProbeLimit value 3"]));
    assert!(!ranked(&["setoption name SyzygyProbeLimit value 2"]));
    assert!(!ranked(&["setoption name UCI_LimitStrength value true"]));
    assert!(!ranked(&["setoption name SyzygyPath value <empty>"]));
    assert!(!ranked(&["position startpos"]));
    assert!(!ranked(&["position fen 8/8/8/3k4/8/2P5/8/3K4 w - - 0 1"]));
}

/// After a repetition only the fastest wins are left, so that the game goes
/// forward.
#[test]
fn a_repetition_in_the_game_asks_for_progress() {
    let folder = folder("uci-repeated");
    let set = set_path(&folder);
    let count = |moves: &str| {
        let position = format!("{ROOK} moves {moves}");
        after(&[&set, &position])
            .0
            .rank_root(&[])
            .unwrap()
            .best
            .len()
    };
    let once = count("c2b2 d5d4 b2c2 d4d5");
    let twice = count("c2b2 d5d4 b2b3 d4d5 b3c3 d5d4 c3c2 d4d5");
    // Both have the start position twice; neither game has it once only.
    assert_eq!(once, twice);
    let fresh = after(&[&set, ROOK]).0.rank_root(&[]).unwrap().best.len();
    assert!(once < fresh, "{once} of {fresh}");
}

/// `Variety` leaves a move the tables chose alone, though the move number
/// would allow it.
#[test]
fn variety_does_not_touch_a_ranked_root() {
    let folder = folder("uci-variety");
    let set = set_path(&folder);
    for seed in 1..=5 {
        let seed = format!("setoption name Seed value {seed}");
        let (_, lines) = after(&[
            &seed,
            "setoption name Variety value 100",
            &set,
            ROOK,
            "go depth 2",
        ]);
        assert!(
            lines.iter().all(|line| !line.contains("variety")),
            "{lines:?}"
        );
    }
}
/// Taking the knight leads to a won table: the score says so, as `cp`, and
/// `tbhits` counts. Without tables no `tbhits` appears.
#[test]
fn the_search_probes_after_a_capture() {
    let folder = folder("uci-search");
    let set = set_path(&folder);
    let knight = "position fen 8/8/8/3k4/8/8/2R1n3/3K4 w - - 0 1";
    let info = |lines: &[&str]| -> String {
        let lines = after(lines).1;
        let found = lines.iter().rfind(|line| line.starts_with("info depth"));
        found.unwrap().clone()
    };
    let with = info(&[&set, knight, "go depth 4"]);
    assert!(with.contains(" score cp 30870 "), "{with}");
    assert!(with.contains(" tbhits "), "{with}");
    assert!(!info(&[knight, "go depth 4"]).contains("tbhits"));
    // Not used at limited strength, nor with the limit at 0.
    for off in [
        "setoption name UCI_LimitStrength value true",
        "setoption name SyzygyProbeLimit value 0",
    ] {
        assert!(
            !info(&[&set, off, knight, "go depth 4"]).contains("tbhits"),
            "{off}"
        );
    }
}

/// A mate outranks a tablebase win.
#[test]
fn a_mate_is_preferred_to_a_table_win() {
    let folder = folder("uci-mate");
    let set = set_path(&folder);
    let (_, lines) = after(&[
        &set,
        "position fen 7k/5Q2/6K1/8/8/8/5n2/8 w - - 0 1",
        "go depth 5",
    ]);
    assert!(
        lines.iter().any(|line| line.contains(" score mate 1 ")),
        "{lines:?}"
    );
    assert!(best(&lines).starts_with("f7"));
}
