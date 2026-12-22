// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Tests of the tablebase options, with small tables written by test code.

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use super::Engine;
use crate::board::PieceKind;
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
