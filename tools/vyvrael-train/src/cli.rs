// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The `vyvrael-train` command line.

use std::io::{self, Write};
use std::path::Path;

use vyvrael::eval::nnue::{MAX_HIDDEN, Network};

use crate::export::{ExportError, from_quantised, quantised_len};

/// What `vyvrael-train help` prints.
pub const USAGE: &str = "\
Usage:
  vyvrael-train export <quantised.bin> --out FILE
                                the trainer's quantised network as a net
                                file the engine reads
  vyvrael-train help            show this text

export reads the quantised.bin the trainer saves in a checkpoint (the
network 768 -> hidden x 2 -> 1 of docs/NNUE.md, bare 16-bit values) and
writes the same values as a net file for the engine's EvalFile option. The
hidden width is read from the file's length. A file that is not such a
network, or whose weights could overflow in the engine, is refused. A file
that is there is never overwritten, and the output's directory must exist. What was read and written is printed.

NNUE training tooling for Vyvrael.
";

/// Exit status for success.
pub const EXIT_OK: u8 = 0;
/// Exit status for a command that was understood and could not be carried
/// out, such as a file that cannot be read.
pub const EXIT_FAILURE: u8 = 1;
/// Exit status for a command line that could not be understood.
pub const EXIT_USAGE: u8 = 2;

/// Runs the command line `args` (without the program name), writing
/// results to `out` and diagnostics to `err`, and returns the process
/// exit status.
///
/// # Errors
///
/// Returns an error only if writing to `out` or `err` fails.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    match args.first().map(String::as_str) {
        None => {
            writeln!(
                err,
                "vyvrael-train {}, on {} {}",
                env!("CARGO_PKG_VERSION"),
                vyvrael::ENGINE_NAME,
                vyvrael::ENGINE_VERSION
            )?;
            write!(err, "{USAGE}")?;
            Ok(EXIT_USAGE)
        }
        Some("help" | "--help" | "-h") => {
            write!(out, "{USAGE}")?;
            Ok(EXIT_OK)
        }
        Some("export") => run_export(&args[1..], out, err),
        Some(other) => {
            writeln!(err, "vyvrael-train: unknown command `{other}`")?;
            write!(err, "{USAGE}")?;
            Ok(EXIT_USAGE)
        }
    }
}

/// The input and the output an `export` command names.
fn export_arguments(args: &[String]) -> Result<(&str, &str), String> {
    let (mut input, mut output) = (None, None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--out" {
            let value = args.next().ok_or("--out needs a value")?;
            if output.replace(value.as_str()).is_some() {
                return Err("--out is given twice".to_owned());
            }
        } else if arg.starts_with("--") {
            return Err(format!("unknown flag {arg}"));
        } else if input.replace(arg.as_str()).is_some() {
            return Err("expected one quantised file and --out FILE".to_owned());
        }
    }
    input
        .zip(output)
        .ok_or_else(|| "expected one quantised file and --out FILE".to_owned())
}

fn run_export(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    let (input, output) = match export_arguments(args) {
        Ok(named) => named,
        Err(problem) => {
            writeln!(err, "vyvrael-train export: {problem}")?;
            write!(err, "{USAGE}")?;
            return Ok(EXIT_USAGE);
        }
    };
    let mut fail = |problem: String| -> io::Result<u8> {
        writeln!(err, "vyvrael-train export: {problem}")?;
        Ok(EXIT_FAILURE)
    };
    // A file too long for any width is refused from its length, not read:
    // the data files beside a checkpoint are gigabytes.
    match std::fs::metadata(input) {
        Ok(metadata) if !metadata.is_file() => {
            return fail(format!("cannot read {input}: it is not a file"));
        }
        Ok(metadata) if metadata.len() > quantised_len(MAX_HIDDEN) as u64 => {
            let length = usize::try_from(metadata.len()).unwrap_or(usize::MAX);
            return fail(format!("{input}: {}", ExportError::WrongLength(length)));
        }
        Ok(_) => {}
        Err(problem) => return fail(format!("cannot read {input}: {problem}")),
    }
    let bytes = match std::fs::read(input) {
        Ok(bytes) => bytes,
        Err(problem) => return fail(format!("cannot read {input}: {problem}")),
    };
    let net = match from_quantised(&bytes) {
        Ok(net) => net,
        Err(problem) => return fail(format!("{input}: {problem}")),
    };
    let file = net.to_bytes();
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .and_then(|mut new| new.write_all(&file).and_then(|()| new.sync_all()));
    match written {
        Ok(()) => {}
        Err(problem) if problem.kind() == io::ErrorKind::AlreadyExists => {
            return fail(format!("{output} is there already; it is not overwritten"));
        }
        Err(problem) => {
            // A file this run made is not left half written.
            let _ = std::fs::remove_file(output);
            return fail(format!("cannot write {output}: {problem}"));
        }
    }
    // Read back as the engine reads it, it must be the network exported.
    // A file this run made that is not is not left behind.
    match Network::from_file(Path::new(output)) {
        Ok(read) if read == net => {}
        Ok(_) => {
            let _ = std::fs::remove_file(output);
            return fail(format!(
                "{output} does not read back as the network written"
            ));
        }
        Err(problem) => {
            let _ = std::fs::remove_file(output);
            return fail(format!("{output} does not read back: {problem}"));
        }
    }
    let checksum = u64::from_le_bytes(file[36..44].try_into().expect("eight bytes"));
    writeln!(out, "input: {input}")?;
    writeln!(out, "input bytes: {}", bytes.len())?;
    writeln!(out, "hidden: {}", net.hidden())?;
    writeln!(out, "output: {output}")?;
    writeln!(out, "output bytes: {}", file.len())?;
    writeln!(out, "payload fnv1a64: {checksum:016x}")?;
    Ok(EXIT_OK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::tests::test_stream;
    use crate::export::to_quantised;

    /// Runs `args` and returns the status, what was written to standard
    /// output and to standard error.
    fn run_with(args: &[&str]) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|&arg| arg.to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run(&args, &mut out, &mut err).unwrap();
        (
            status,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn temp(end: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("vyvrael-train-{}-{end}", std::process::id()))
    }

    #[test]
    fn help_and_what_is_not_a_command() {
        for word in ["help", "--help", "-h"] {
            assert_eq!(
                run_with(&[word]),
                (EXIT_OK, USAGE.to_owned(), String::new())
            );
        }
        let (status, out, err) = run_with(&[]);
        assert_eq!(status, EXIT_USAGE);
        assert!(out.is_empty());
        assert!(err.starts_with("vyvrael-train "));
        assert!(err.ends_with(USAGE));
        let (status, out, err) = run_with(&["train"]);
        assert_eq!(status, EXIT_USAGE);
        assert!(out.is_empty());
        assert!(err.starts_with("vyvrael-train: unknown command `train`\n"));
    }

    /// A quantised file exported from the command line: the net file the
    /// engine loads as the same network, what is printed, and no
    /// overwriting.
    #[test]
    fn export_writes_a_net_file_the_engine_reads() {
        let net = Network::random(16, &mut test_stream(110));
        let (input, output) = (temp("export.bin"), temp("export.nnue"));
        let _ = std::fs::remove_file(&output);
        std::fs::write(&input, to_quantised(&net)).unwrap();
        let (from, to) = (input.to_str().unwrap(), output.to_str().unwrap());

        let (status, out, err) = run_with(&["export", from, "--out", to]);
        assert_eq!(status, EXIT_OK, "{err}");
        assert!(err.is_empty());
        let file = std::fs::read(&output).unwrap();
        assert_eq!(file, net.to_bytes());
        assert_eq!(Network::from_file(&output).unwrap(), net);
        let checksum = u64::from_le_bytes(file[36..44].try_into().unwrap());
        assert_eq!(
            out,
            format!(
                "input: {from}\ninput bytes: 24704\nhidden: 16\noutput: {to}\noutput bytes: \
                 24718\npayload fnv1a64: {checksum:016x}\n"
            )
        );

        // The same command again, flags first this time, leaves the file.
        let (status, out, err) = run_with(&["export", "--out", to, from]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert_eq!(
            err,
            format!("vyvrael-train export: {to} is there already; it is not overwritten\n")
        );
        assert_eq!(std::fs::read(&output).unwrap(), file);
        std::fs::remove_file(&output).unwrap();

        // What is not a quantised network leaves no file.
        std::fs::write(&input, &file).unwrap();
        let (status, out, err) = run_with(&["export", from, "--out", to]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert_eq!(
            err,
            format!(
                "vyvrael-train export: {from}: 24718 bytes is not the length of a quantised \
                 network of 768 inputs and 1 to 2048 hidden units\n"
            )
        );
        assert!(!output.exists());

        // Nor does a file too long for any width, refused by its length.
        let long = quantised_len(MAX_HIDDEN) + 1;
        std::fs::write(&input, vec![0; long]).unwrap();
        let (status, out, err) = run_with(&["export", from, "--out", to]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert_eq!(
            err,
            format!(
                "vyvrael-train export: {from}: {long} bytes is not the length of a quantised \
                 network of 768 inputs and 1 to 2048 hidden units\n"
            )
        );
        assert!(!output.exists());
        std::fs::remove_file(&input).unwrap();

        // Nor a directory.
        std::fs::create_dir(&input).unwrap();
        let (status, _, err) = run_with(&["export", from, "--out", to]);
        assert_eq!(status, EXIT_FAILURE);
        assert_eq!(
            err,
            format!("vyvrael-train export: cannot read {from}: it is not a file\n")
        );
        assert!(!output.exists());
        std::fs::remove_dir(&input).unwrap();

        // Nor does an input that is not there.
        let (status, _, err) = run_with(&["export", from, "--out", to]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(
            err.starts_with(&format!("vyvrael-train export: cannot read {from}: ")),
            "{err}"
        );
        assert!(!output.exists());
    }

    #[test]
    fn export_rejects_bad_command_lines() {
        for (args, problem) in [
            (
                &["export"][..],
                "expected one quantised file and --out FILE",
            ),
            (
                &["export", "a.bin"],
                "expected one quantised file and --out FILE",
            ),
            (
                &["export", "--out", "x"],
                "expected one quantised file and --out FILE",
            ),
            (
                &["export", "a.bin", "b.bin", "--out", "x"],
                "expected one quantised file and --out FILE",
            ),
            (&["export", "a.bin", "--out"], "--out needs a value"),
            (
                &["export", "a.bin", "--out", "x", "--out", "y"],
                "--out is given twice",
            ),
            (
                &["export", "a.bin", "--out", "x", "--hidden", "128"],
                "unknown flag --hidden",
            ),
        ] {
            let (status, out, err) = run_with(args);
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            assert!(
                err.starts_with(&format!("vyvrael-train export: {problem}\n")),
                "{args:?}: {err}"
            );
            assert!(err.ends_with(USAGE));
        }
        assert!(!Path::new("x").exists());
    }
}
