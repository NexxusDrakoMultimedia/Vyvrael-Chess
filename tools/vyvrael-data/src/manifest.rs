// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The manifest written beside each output: what made it.
//!
//! An output of this tool (a book, an EPD file) is never committed; its
//! manifest is what a document quotes to say how it was made. It is plain
//! text, one `name: value` per line in a fixed order: the tool and the
//! engine it was built on, the command line, every parameter in effect
//! (defaults included), the input and how many bytes were read from it,
//! the counts of what was kept and why the rest was not, and what was
//! written. It holds no time or machine name, so the same input and
//! arguments give the same manifest, byte for byte.

use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};

/// The manifest of one output.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    lines: Vec<(String, String)>,
}

impl Manifest {
    /// A manifest for `command` run with `args`, starting with the tool's
    /// version and the engine's.
    #[must_use]
    pub fn new(command: &str, args: &[String]) -> Manifest {
        let mut manifest = Manifest::default();
        manifest.set(
            "tool",
            format!("vyvrael-data {}", env!("CARGO_PKG_VERSION")),
        );
        manifest.set(
            "engine",
            format!("{} {}", vyvrael::ENGINE_NAME, vyvrael::ENGINE_VERSION),
        );
        manifest.set("command", command);
        manifest.set("arguments", args.join(" "));
        manifest
    }

    /// Adds a line. Names are written in the order they are first set; a
    /// name set again keeps its place and takes the new value.
    pub fn set(&mut self, name: &str, value: impl ToString) {
        let value = value.to_string();
        match self.lines.iter_mut().find(|(known, _)| known == name) {
            Some(line) => line.1 = value,
            None => self.lines.push((name.to_owned(), value)),
        }
    }

    /// The value of a line, if it was set.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.lines
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, value)| value.as_str())
    }

    /// Reads a manifest back from the text [`Manifest::write`] gives:
    /// `name: value` lines. `None` if a line is not of that form or the
    /// text has no line.
    #[must_use]
    pub fn parse(text: &str) -> Option<Manifest> {
        let mut manifest = Manifest::default();
        for line in text.lines() {
            let (name, value) = line.split_once(": ")?;
            manifest.set(name, value);
        }
        (!manifest.lines.is_empty()).then_some(manifest)
    }

    /// Writes the manifest as text.
    ///
    /// # Errors
    ///
    /// An error writing.
    pub fn write(&self, out: &mut dyn Write) -> io::Result<()> {
        for (name, value) in &self.lines {
            writeln!(out, "{name}: {value}")?;
        }
        Ok(())
    }

    /// Writes the manifest into its own file beside `output` (see
    /// [`path_for`]).
    ///
    /// # Errors
    ///
    /// An error creating or writing the file.
    pub fn write_beside(&self, output: &Path) -> io::Result<()> {
        let mut text = Vec::new();
        self.write(&mut text)?;
        std::fs::write(path_for(output), text)
    }
}

/// The manifest's file for `output`: its name with `.manifest.txt` added.
#[must_use]
pub fn path_for(output: &Path) -> PathBuf {
    let mut name = output.as_os_str().to_owned();
    name.push(".manifest.txt");
    PathBuf::from(name)
}

/// A reader that counts the bytes read through it.
pub struct Counting<R> {
    inner: R,
    count: u64,
}

impl<R> Counting<R> {
    /// Counts what is read from `inner`.
    pub const fn new(inner: R) -> Counting<R> {
        Counting { inner, count: 0 }
    }

    /// The bytes read so far.
    pub const fn count(&self) -> u64 {
        self.count
    }
}

impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buf)?;
        self.count += read as u64;
        Ok(read)
    }
}

impl<R: BufRead> BufRead for Counting<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.inner.fill_buf()
    }

    fn consume(&mut self, amount: usize) {
        self.count += amount as u64;
        self.inner.consume(amount);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_in_order() {
        let args: Vec<String> = ["-", "--out", "x.bin"]
            .iter()
            .map(|&a| a.to_owned())
            .collect();
        let mut manifest = Manifest::new("book", &args);
        manifest.set("max ply", 20);
        manifest.set("games read", 3);
        manifest.set("max ply", 16);
        assert_eq!(manifest.get("max ply"), Some("16"));
        assert_eq!(manifest.get("nothing"), None);
        let mut text = Vec::new();
        manifest.write(&mut text).unwrap();
        let text = String::from_utf8(text).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            format!("tool: vyvrael-data {}", env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(
            lines[1],
            format!(
                "engine: {} {}",
                vyvrael::ENGINE_NAME,
                vyvrael::ENGINE_VERSION
            )
        );
        assert_eq!(
            lines[2..],
            [
                "command: book",
                "arguments: - --out x.bin",
                "max ply: 16",
                "games read: 3"
            ]
        );
        assert_eq!(
            path_for(Path::new("books/a.bin")),
            Path::new("books/a.bin.manifest.txt")
        );
        // Read back, it is the same manifest.
        assert_eq!(Manifest::parse(&text), Some(manifest.clone()));
        assert_eq!(Manifest::parse(""), None);
        assert_eq!(Manifest::parse("tool: x\nno colon here\n"), None);
        // Written beside its output, the same text.
        let output =
            std::env::temp_dir().join(format!("vyvrael-data-{}-m.bin", std::process::id()));
        manifest.write_beside(&output).unwrap();
        let written = std::fs::read_to_string(path_for(&output)).unwrap();
        std::fs::remove_file(path_for(&output)).unwrap();
        assert_eq!(written, text);
    }

    #[test]
    fn counting_what_is_read() {
        let text = "one\ntwo\nthree\n";
        let mut lines = Counting::new(text.as_bytes());
        let mut line = String::new();
        lines.read_line(&mut line).unwrap();
        assert_eq!(lines.count(), 4);
        let mut rest = Vec::new();
        lines.read_to_end(&mut rest).unwrap();
        assert_eq!(lines.count(), text.len() as u64);
    }
}
