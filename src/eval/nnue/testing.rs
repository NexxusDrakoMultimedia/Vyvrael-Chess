// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Helpers shared by tests that need a net file on disk.

use std::path::{Path, PathBuf};

/// A file in the temporary folder, removed when the value is dropped.
pub(crate) struct NetFile(PathBuf);

impl NetFile {
    /// Writes `bytes` to a file of its own, named after the process and
    /// `name`, so that tests running side by side do not share one.
    pub(crate) fn new(name: &str, bytes: &[u8]) -> NetFile {
        let file = format!("vyvrael-{}-{name}.nnue", std::process::id());
        let path = std::env::temp_dir().join(file);
        std::fs::write(&path, bytes).unwrap();
        NetFile(path)
    }

    /// Where the file is.
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for NetFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
