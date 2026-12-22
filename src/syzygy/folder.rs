// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The tables of one or more folders, opened together.

use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use super::material::Material;
use super::pairs::Broken;
use super::table::{Kind, Table};

/// Why no tables could be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    /// A folder cannot be read; with the system's reason.
    Folder(PathBuf, String),
    /// There is no usable WDL file. The names are those of bad files.
    NoTables(Vec<String>),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::Folder(folder, reason) => {
                write!(f, "cannot read the folder {}: {reason}", folder.display())
            }
            OpenError::NoTables(bad) => {
                write!(f, "no usable .rtbw file of 3 to 5 pieces")?;
                if !bad.is_empty() {
                    write!(f, "; not a table: {}", bad.join(", "))?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for OpenError {}

/// A table and whether it failed since it was opened.
struct Slot {
    table: Table,
    failed: AtomicBool,
}

/// The tables of one kind, found by material with either side as White.
#[derive(Default)]
struct Shelf {
    slots: Vec<Slot>,
    by_key: HashMap<u32, usize>,
}

impl Shelf {
    fn get(&self, material: &Material) -> Option<&Slot> {
        let slot = &self.slots[*self.by_key.get(&material.key())?];
        (!slot.failed.load(Ordering::Relaxed)).then_some(slot)
    }

    fn add(&mut self, table: Table) {
        for material in [*table.material(), table.material().flipped()] {
            self.by_key.insert(material.key(), self.slots.len());
        }
        self.slots.push(Slot {
            table,
            failed: AtomicBool::new(false),
        });
    }
}

/// The name of the file with the table of `kind` for `material`.
fn file_name(material: &Material, kind: Kind) -> String {
    format!("{}.{}", material.name(), kind.extension())
}

/// Open tables, to be probed by any number of threads. They never change;
/// one that turns out to be broken is only marked and not used again.
#[derive(Default)]
pub struct Tables {
    wdl: Shelf,
    dtz: Shelf,
    largest: usize,
    bad: Vec<String>,
    failures: Mutex<Vec<String>>,
}

impl fmt::Debug for Tables {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tables")
            .field("wdl", &self.wdl_count())
            .field("dtz", &self.dtz_count())
            .field("largest", &self.largest)
            .finish_non_exhaustive()
    }
}

impl Tables {
    /// Opens every table of 3 to 5 pieces in the folders of `path`, which
    /// are separated as the system separates them: by `;` on Windows and by
    /// `:` elsewhere. Of two files with one name the first is used. A file
    /// that is not a sound table is left out and listed in [`Tables::bad`].
    ///
    /// # Errors
    ///
    /// If a folder cannot be read, or no WDL table is usable.
    pub fn open(path: &str) -> Result<Tables, OpenError> {
        let mut tables = Tables::default();
        for folder in std::env::split_paths(path) {
            if folder.as_os_str().is_empty() {
                continue;
            }
            let refused =
                |error: std::io::Error| OpenError::Folder(folder.clone(), error.to_string());
            let mut files = Vec::new();
            for entry in std::fs::read_dir(&folder).map_err(refused)? {
                files.push(entry.map_err(refused)?.path());
            }
            // The system lists them in any order.
            files.sort();
            for file in files {
                tables.add(&file);
            }
        }
        if tables.wdl.slots.is_empty() {
            return Err(OpenError::NoTables(tables.bad));
        }
        Ok(tables)
    }

    /// Opens `path` if its name is that of a table.
    fn add(&mut self, path: &Path) {
        let part = |part: Option<&std::ffi::OsStr>| part?.to_str().map(str::to_owned);
        let (Some(stem), Some(extension)) = (part(path.file_stem()), part(path.extension())) else {
            return;
        };
        let kinds = [Kind::Wdl, Kind::Dtz];
        let Some(kind) = kinds.into_iter().find(|kind| kind.extension() == extension) else {
            return;
        };
        let Some(material) = Material::from_name(&stem) else {
            return;
        };
        let shelf = match kind {
            Kind::Wdl => &mut self.wdl,
            Kind::Dtz => &mut self.dtz,
        };
        if shelf.by_key.contains_key(&material.key()) {
            return;
        }
        let table = File::open(path).ok().and_then(|file| {
            let len = file.metadata().ok()?.len();
            Table::open(material, kind, Box::new(file), len).ok()
        });
        match table {
            Some(table) => {
                if kind == Kind::Wdl {
                    self.largest = self.largest.max(material.pieces());
                }
                shelf.add(table);
            }
            None => self.bad.push(file_name(&material, kind)),
        }
    }

    /// The number of WDL tables.
    #[must_use]
    pub fn wdl_count(&self) -> usize {
        self.wdl.slots.len()
    }

    /// The number of DTZ tables.
    #[must_use]
    pub fn dtz_count(&self) -> usize {
        self.dtz.slots.len()
    }

    /// The most pieces, kings included, a WDL table was found for.
    #[must_use]
    pub const fn largest(&self) -> usize {
        self.largest
    }

    /// The names of files that were left out because they are not sound.
    #[must_use]
    pub fn bad(&self) -> &[String] {
        &self.bad
    }

    /// The bytes of memory the tables hold.
    #[must_use]
    pub fn memory(&self) -> usize {
        let slots = self.wdl.slots.iter().chain(&self.dtz.slots);
        slots.map(|slot| slot.table.memory()).sum()
    }

    /// The names of tables that failed since the last call: a file that
    /// could not be read any more, or held what it cannot hold.
    pub fn take_failures(&self) -> Vec<String> {
        match self.failures.lock() {
            Ok(mut failures) => std::mem::take(&mut *failures),
            Err(_) => Vec::new(),
        }
    }

    /// Looks something up in the table of `kind` for `material`. `None` if
    /// there is no such table or it fails, now or before.
    #[cfg_attr(not(test), expect(dead_code, reason = "the probes use it"))]
    pub(super) fn look_up<T>(
        &self,
        kind: Kind,
        material: &Material,
        read: impl FnOnce(&Table) -> Result<T, Broken>,
    ) -> Option<T> {
        let slot = match kind {
            Kind::Wdl => self.wdl.get(material),
            Kind::Dtz => self.dtz.get(material),
        }?;
        match read(&slot.table) {
            Ok(value) => Some(value),
            Err(Broken) => {
                if !slot.failed.swap(true, Ordering::Relaxed)
                    && let Ok(mut failures) = self.failures.lock()
                {
                    failures.push(file_name(slot.table.material(), kind));
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{PieceKind, Position};
    use crate::syzygy::fixtures;

    /// A folder of its own for one test, removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let path = std::env::temp_dir().join(format!("vyvrael-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Folder(path)
        }

        fn write(&self, name: &str, bytes: &[u8]) {
            std::fs::write(self.0.join(name), bytes).unwrap();
        }

        fn path(&self) -> &str {
            self.0.to_str().unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn wdl(tables: &Tables, pos: &Position) -> Option<i32> {
        tables.look_up(Kind::Wdl, &Material::of(pos), |table| table.wdl(pos))
    }

    const ROOK_WINS: &str = "8/8/8/4k3/8/8/8/R3K3 w - - 0 1";

    #[test]
    fn missing_and_empty_folders_are_refused() {
        let folder = Folder::new("syzygy-empty");
        assert_eq!(
            Tables::open(folder.path()).unwrap_err(),
            OpenError::NoTables(Vec::new())
        );
        let missing = folder.0.join("missing");
        let error = Tables::open(missing.to_str().unwrap()).unwrap_err();
        assert!(matches!(&error, OpenError::Folder(path, _) if *path == missing));
        assert!(error.to_string().starts_with("cannot read the folder"));
        assert!(Tables::open("").is_err());
    }

    /// Files that are not tables are passed over without a word, bad tables
    /// are named, and the sound ones are used.
    #[test]
    fn a_partial_folder_is_used_as_far_as_it_goes() {
        let folder = Folder::new("syzygy-partial");
        folder.write("KRvK.rtbw", &fixtures::table(PieceKind::Rook, Kind::Wdl));
        folder.write("KQvK.rtbw", b"not a table");
        folder.write("KPvK.rtbz", &[]);
        folder.write("README.txt", b"about these files");
        folder.write("KQQQQvKQQ.rtbw", b"more pieces than are read");
        let tables = Tables::open(folder.path()).unwrap();
        assert_eq!((tables.wdl_count(), tables.dtz_count()), (1, 0));
        assert_eq!(tables.largest(), 3);
        assert_eq!(tables.bad(), ["KPvK.rtbz", "KQvK.rtbw"]);
        let pos = Position::from_fen(ROOK_WINS).unwrap();
        assert_eq!(wdl(&tables, &pos), Some(2));
        // No DTZ file, and no table at all: nothing, but no failure.
        assert!(
            tables
                .look_up(Kind::Dtz, &Material::of(&pos), |t| t.dtz(&pos, 2))
                .is_none()
        );
        let queen = Position::from_fen("8/8/8/4k3/8/8/8/1Q2K3 w - - 0 1").unwrap();
        assert_eq!(wdl(&tables, &queen), None);
        assert!(tables.take_failures().is_empty());
    }

    #[test]
    fn several_folders_are_joined_and_the_first_file_counts() {
        let (first, second) = (Folder::new("syzygy-first"), Folder::new("syzygy-second"));
        first.write("KRvK.rtbw", &fixtures::table(PieceKind::Rook, Kind::Wdl));
        second.write("KRvK.rtbw", b"never opened");
        second.write("KRvK.rtbz", &fixtures::table(PieceKind::Rook, Kind::Dtz));
        let path = std::env::join_paths([&first.0, &second.0]).unwrap();
        let tables = Tables::open(path.to_str().unwrap()).unwrap();
        assert_eq!((tables.wdl_count(), tables.dtz_count()), (1, 1));
        assert!(tables.bad().is_empty());
        let pos = Position::from_fen(ROOK_WINS).unwrap();
        assert!(
            tables
                .look_up(Kind::Dtz, &Material::of(&pos), |t| t.dtz(&pos, 2))
                .is_some()
        );
    }

    /// A table that turns out broken gives nothing, is named once and is
    /// not asked again.
    #[test]
    fn a_table_that_fails_is_switched_off() {
        let folder = Folder::new("syzygy-failing");
        let mut bytes = fixtures::table(PieceKind::Pawn, Kind::Wdl);
        // The symbols for a win now stand for 9, which is no result.
        for at in 0..bytes.len() - 3 {
            if bytes[at..at + 3] == [4, 0xF0, 0xFF] {
                bytes[at] = 9;
            }
        }
        folder.write("KPvK.rtbw", &bytes);
        let tables = Tables::open(folder.path()).unwrap();
        let ending = crate::syzygy::solver::Ending::of(PieceKind::Pawn);
        let positions: Vec<Position> = ending
            .positions(PieceKind::Pawn)
            .map(|(pos, _)| pos)
            .collect();
        assert!(positions.iter().any(|pos| wdl(&tables, pos).is_none()));
        assert_eq!(tables.take_failures(), ["KPvK.rtbw"]);
        assert!(positions.iter().all(|pos| wdl(&tables, pos).is_none()));
        assert!(tables.take_failures().is_empty());
    }
}
