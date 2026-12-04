// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The `vyvrael-train` command line.

use std::io::{self, Write};
use std::path::Path;

use vyvrael::eval::nnue::{MAX_HIDDEN, Network};

use crate::config::{CAN_TRAIN, RECORD_BYTES, TrainConfig};
use crate::export::{ExportError, from_quantised, quantised_len};

/// What `vyvrael-train help` prints.
pub const USAGE: &str = "\
Usage:
  vyvrael-train export <quantised.bin> --out FILE
                                the trainer's quantised network as a net
                                file the engine reads
  vyvrael-train train <records.bin> --out DIR [--id NAME] [--seed N]
                      [--superbatches N] [--threads N] [--dry-run]
                                train a network on a records file
  vyvrael-train help            show this text

train reads the 32-byte records of `vyvrael-data records`, in the file's
order, over and over, and writes checkpoints DIR/NAME-<superbatch>, each
with the quantised.bin that export reads. It first prints every value the
run depends on. --id is the net's name (default vyvrael); --seed is the
seed of the weights' initial values (default 0x31031996); --superbatches
is the length of the run (default 40, each 100,007,936 positions);
--threads is the threads that prepare batches (default 4). --dry-run
prints the values, checks the files and stops. Checkpoints of the same
name in DIR are never overwritten: the run is refused. DIR and its
parents are made if they are not there. Training needs a
GPU build: cargo build --release -p vyvrael-train --features rocm, with
AMD's HIP SDK installed (docs/NNUE.md).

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
        Some("train") => run_train(&args[1..], out, err),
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
            let value = args
                .next()
                .filter(|value| !value.starts_with("--"))
                .ok_or("--out needs a value")?;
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

/// A whole number from a flag's value, in decimal or after `0x` in
/// hexadecimal.
fn parse_number(flag: &str, text: &str) -> Result<u64, String> {
    let read = match text.strip_prefix("0x") {
        Some(digits) => u64::from_str_radix(digits, 16),
        None => text.parse(),
    };
    read.map_err(|_| format!("{flag} must be a whole number, not {text}"))
}

/// What a `train` command asks for.
struct TrainArguments<'a> {
    records: &'a str,
    output: &'a str,
    config: TrainConfig,
    dry_run: bool,
}

fn train_arguments(args: &[String]) -> Result<TrainArguments<'_>, String> {
    const EXPECTED: &str = "expected one records file and --out DIR";
    let (mut records, mut output, mut dry_run) = (None, None, false);
    let mut config = TrainConfig::first_net();
    let mut seen: Vec<&str> = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let flag = arg.as_str();
        match flag {
            "--dry-run" | "--out" | "--id" | "--seed" | "--superbatches" | "--threads" => {
                if seen.contains(&flag) {
                    return Err(format!("{flag} is given twice"));
                }
                seen.push(flag);
            }
            _ if flag.starts_with("--") => return Err(format!("unknown flag {flag}")),
            _ => {
                if records.replace(flag).is_some() {
                    return Err(EXPECTED.to_owned());
                }
                continue;
            }
        }
        if flag == "--dry-run" {
            dry_run = true;
            continue;
        }
        let value = args
            .next()
            .filter(|value| !value.starts_with("--"))
            .ok_or_else(|| format!("{flag} needs a value"))?
            .as_str();
        match flag {
            "--out" => output = Some(value),
            "--id" => config.net_id = value.to_owned(),
            "--seed" => config.seed = parse_number(flag, value)?,
            _ => {
                let number = usize::try_from(parse_number(flag, value)?)
                    .map_err(|_| format!("{flag} is too large: {value}"))?;
                if flag == "--superbatches" {
                    config.superbatches = number;
                } else {
                    config.threads = number;
                }
            }
        }
    }
    let (records, output) = records.zip(output).ok_or(EXPECTED)?;
    config.check()?;
    Ok(TrainArguments {
        records,
        output,
        config,
        dry_run,
    })
}

/// The first checkpoint of the net `net_id` in the directory `output`,
/// if there is one: an entry named `<net_id>-...`, in either case of
/// letter, as a file system that ignores case would find it.
fn checkpoint_there(output: &str, net_id: &str) -> io::Result<Option<String>> {
    let entries = match std::fs::read_dir(output) {
        Ok(entries) => entries,
        Err(problem) if problem.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(problem) => return Err(problem),
    };
    let start = format!("{net_id}-");
    let mut found: Vec<String> = Vec::new();
    for entry in entries {
        let name = entry?.file_name().to_string_lossy().into_owned();
        let same = name
            .as_bytes()
            .get(..start.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(start.as_bytes()));
        if same {
            found.push(name);
        }
    }
    found.sort();
    Ok(found.into_iter().next())
}

/// What stands in the way of making the directory `output`, if anything
/// that can be seen without making it: the nearest part of its path that
/// is there is not a directory.
fn output_blocked(output: &str) -> Option<String> {
    let mut path = Path::new(output);
    loop {
        match std::fs::metadata(path) {
            Ok(metadata) if metadata.is_dir() => return None,
            Ok(_) => return Some(format!("{} is not a directory", path.display())),
            Err(_) => match path.parent() {
                // A path with no parent left is relative to this directory.
                Some(parent) if !parent.as_os_str().is_empty() => path = parent,
                _ => return None,
            },
        }
    }
}

/// Checks that a run of `config` left its last network in `output`: the
/// `quantised.bin` of the last checkpoint, of the length its width gives.
/// The trainer only prints a line when it cannot write that file, and
/// goes on.
fn last_network(output: &str, config: &TrainConfig) -> Result<(), String> {
    let file = Path::new(output)
        .join(format!("{}-{}", config.net_id, config.superbatches))
        .join("quantised.bin");
    let expected = quantised_len(config.hidden) as u64;
    match std::fs::metadata(&file) {
        Ok(metadata) if metadata.len() == expected => Ok(()),
        Ok(metadata) => Err(format!(
            "the run ended, but {} is {} bytes, not the {expected} of a network of {} \
             hidden units",
            file.display(),
            metadata.len(),
            config.hidden
        )),
        Err(problem) => Err(format!(
            "the run ended without its last network: {} ({problem}); see the trainer's \
             output above",
            file.display()
        )),
    }
}

fn run_train(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    let TrainArguments {
        records,
        output,
        config,
        dry_run,
    } = match train_arguments(args) {
        Ok(asked) => asked,
        Err(problem) => {
            writeln!(err, "vyvrael-train train: {problem}")?;
            write!(err, "{USAGE}")?;
            return Ok(EXIT_USAGE);
        }
    };
    let mut fail = |problem: String| -> io::Result<u8> {
        writeln!(err, "vyvrael-train train: {problem}")?;
        Ok(EXIT_FAILURE)
    };
    let bytes = match std::fs::metadata(records) {
        Ok(metadata) if !metadata.is_file() => {
            return fail(format!("cannot read {records}: it is not a file"));
        }
        Ok(metadata) => metadata.len(),
        Err(problem) => return fail(format!("cannot read {records}: {problem}")),
    };
    if bytes == 0 || bytes % RECORD_BYTES != 0 {
        return fail(format!(
            "{records}: {bytes} bytes is not a whole number of {RECORD_BYTES}-byte records, \
             or is none"
        ));
    }
    // Before the directory is read: below a file, reading it fails in a
    // way that differs between systems.
    if let Some(problem) = output_blocked(output) {
        return fail(format!("cannot make {output}: {problem}"));
    }
    match checkpoint_there(output, &config.net_id) {
        Ok(None) => {}
        Ok(Some(name)) => {
            return fail(format!(
                "{output} holds {name} already; checkpoints are not overwritten \
                 (name another --out or --id)"
            ));
        }
        Err(problem) => return fail(format!("cannot read {output}: {problem}")),
    }
    let positions = bytes / RECORD_BYTES;
    for (name, value) in config.describe() {
        writeln!(out, "{name}: {value}")?;
    }
    writeln!(out, "records: {records}")?;
    writeln!(out, "records bytes: {bytes}")?;
    writeln!(out, "records positions: {positions}")?;
    // Hundredths, in whole numbers, so the figure is the same everywhere.
    let passes = u128::from(config.positions()) * 100 / u128::from(positions);
    writeln!(
        out,
        "passes over the records: {}.{:02}",
        passes / 100,
        passes % 100
    )?;
    writeln!(out, "output: {output}")?;
    if dry_run {
        writeln!(out, "dry run: nothing trained")?;
        return Ok(EXIT_OK);
    }
    if !CAN_TRAIN {
        return fail(
            "this build cannot train: it has no GPU backend. Build with \
             `cargo build --release -p vyvrael-train --features rocm` (AMD's HIP SDK; \
             see docs/NNUE.md)"
                .to_owned(),
        );
    }
    // The trainer makes only the last part of the path and does not say
    // when it cannot, until the first checkpoint, hours in.
    if let Err(problem) = std::fs::create_dir_all(output) {
        return fail(format!("cannot make {output}: {problem}"));
    }
    out.flush()?;
    config.train(records, output);
    match last_network(output, &config) {
        Ok(()) => Ok(EXIT_OK),
        Err(problem) => fail(problem),
    }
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
        let (status, out, err) = run_with(&["tune"]);
        assert_eq!(status, EXIT_USAGE);
        assert!(out.is_empty());
        assert!(err.starts_with("vyvrael-train: unknown command `tune`\n"));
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
                &["export", "a.bin", "--out", "--other"],
                "--out needs a value",
            ),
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

    #[test]
    fn a_run_must_leave_its_last_network() {
        let dir = temp("last-network");
        let _ = std::fs::remove_dir_all(&dir);
        let config = TrainConfig::first_net();
        let to = dir.to_str().unwrap();
        let checkpoint = dir.join(format!("{}-{}", config.net_id, config.superbatches));
        let file = checkpoint.join("quantised.bin");

        let problem = last_network(to, &config).unwrap_err();
        assert!(
            problem.starts_with(&format!(
                "the run ended without its last network: {} (",
                file.display()
            )),
            "{problem}"
        );
        std::fs::create_dir_all(&checkpoint).unwrap();
        std::fs::write(&file, [0; 10]).unwrap();
        assert_eq!(
            last_network(to, &config).unwrap_err(),
            format!(
                "the run ended, but {} is 10 bytes, not the {} of a network of {} hidden units",
                file.display(),
                quantised_len(config.hidden),
                config.hidden
            )
        );
        std::fs::write(&file, vec![0; quantised_len(config.hidden)]).unwrap();
        assert_eq!(last_network(to, &config), Ok(()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn train_prints_the_run_and_checks_its_files() {
        let records = temp("train.bin");
        let dir = temp("train-out");
        let _ = std::fs::remove_file(&records);
        let _ = std::fs::remove_dir_all(&dir);
        let (from, to) = (records.to_str().unwrap(), dir.to_str().unwrap());
        std::fs::write(&records, vec![0; 32 * 1000]).unwrap();

        let (status, out, err) = run_with(&["train", from, "--out", to, "--dry-run"]);
        assert_eq!((status, err.as_str()), (EXIT_OK, ""));
        let described: String = TrainConfig::first_net()
            .describe()
            .iter()
            .map(|(name, value)| format!("{name}: {value}\n"))
            .collect();
        assert_eq!(
            out,
            format!(
                "{described}records: {from}\nrecords bytes: 32000\nrecords positions: 1000\n\
                 passes over the records: 4000317.44\noutput: {to}\n\
                 dry run: nothing trained\n"
            )
        );
        // A dry run makes nothing.
        assert!(!dir.exists());

        // The flags are the run's.
        let (status, out, _) = run_with(&[
            "train",
            "--id",
            "trial_1",
            "--seed",
            "0x2a",
            "--superbatches",
            "2",
            "--threads",
            "3",
            "--dry-run",
            "--out",
            to,
            from,
        ]);
        assert_eq!(status, EXIT_OK);
        for line in [
            "net: trial_1\n",
            "seed: 0x2a\n",
            "superbatches: 2\n",
            "positions read: 200015872\n",
            "threads: 3\n",
            "passes over the records: 200015.87\n",
        ] {
            assert!(out.contains(line), "{line} in {out}");
        }
        let (_, decimal, _) = run_with(&["train", from, "--out", to, "--seed", "42", "--dry-run"]);
        assert!(decimal.contains("seed: 0x2a\n"));

        // A build without a GPU says so, after the values, and trains nothing.
        if !CAN_TRAIN {
            let (status, out, err) = run_with(&["train", from, "--out", to]);
            assert_eq!(status, EXIT_FAILURE);
            assert!(out.ends_with(&format!("output: {to}\n")), "{out}");
            assert!(
                err.starts_with("vyvrael-train train: this build cannot train"),
                "{err}"
            );
            assert!(!dir.exists());
        }

        // Checkpoints of the same name are not overwritten; another name's are
        // not in the way.
        std::fs::create_dir_all(dir.join("vyvrael-10")).unwrap();
        let (status, out, err) = run_with(&["train", from, "--out", to, "--dry-run"]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert_eq!(
            err,
            format!(
                "vyvrael-train train: {to} holds vyvrael-10 already; checkpoints are not \
                 overwritten (name another --out or --id)\n"
            )
        );
        let (status, _, _) = run_with(&["train", from, "--out", to, "--id", "other", "--dry-run"]);
        assert_eq!(status, EXIT_OK);
        // Nor in another case of letter, which Windows takes for the same name.
        let (status, _, err) =
            run_with(&["train", from, "--out", to, "--id", "VYVRAEL", "--dry-run"]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(err.contains("holds vyvrael-10 already"), "{err}");
        std::fs::remove_dir_all(&dir).unwrap();

        // An output that could not be made is refused before anything else:
        // a part of its path is a file. One whose parents are missing is fine.
        let under = records.join("a").join("b");
        let (status, out, err) =
            run_with(&["train", from, "--out", under.to_str().unwrap(), "--dry-run"]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(out.is_empty());
        assert_eq!(
            err,
            format!(
                "vyvrael-train train: cannot make {}: {from} is not a directory\n",
                under.display()
            )
        );
        let deep = dir.join("a").join("b");
        let (status, _, _) =
            run_with(&["train", from, "--out", deep.to_str().unwrap(), "--dry-run"]);
        assert_eq!(status, EXIT_OK);
        assert!(!dir.exists());

        // Records that are not whole, none, a directory, or not there.
        for length in [0, 31, 33] {
            std::fs::write(&records, vec![0; length]).unwrap();
            let (status, out, err) = run_with(&["train", from, "--out", to, "--dry-run"]);
            assert_eq!(status, EXIT_FAILURE);
            assert!(out.is_empty());
            assert_eq!(
                err,
                format!(
                    "vyvrael-train train: {from}: {length} bytes is not a whole number of \
                     32-byte records, or is none\n"
                )
            );
        }
        std::fs::remove_file(&records).unwrap();
        let (status, _, err) = run_with(&["train", from, "--out", to, "--dry-run"]);
        assert_eq!(status, EXIT_FAILURE);
        assert!(
            err.starts_with(&format!("vyvrael-train train: cannot read {from}: ")),
            "{err}"
        );
        std::fs::create_dir(&records).unwrap();
        let (status, _, err) = run_with(&["train", from, "--out", to, "--dry-run"]);
        assert_eq!(status, EXIT_FAILURE);
        assert_eq!(
            err,
            format!("vyvrael-train train: cannot read {from}: it is not a file\n")
        );
        std::fs::remove_dir(&records).unwrap();
        assert!(!dir.exists());
    }

    #[test]
    fn train_rejects_bad_command_lines() {
        for (args, problem) in [
            (&["train"][..], "expected one records file and --out DIR"),
            (
                &["train", "a.bin"],
                "expected one records file and --out DIR",
            ),
            (
                &["train", "--out", "d"],
                "expected one records file and --out DIR",
            ),
            (
                &["train", "a.bin", "b.bin", "--out", "d"],
                "expected one records file and --out DIR",
            ),
            (&["train", "a.bin", "--out"], "--out needs a value"),
            (
                &["train", "a.bin", "--out", "--dry-run"],
                "--out needs a value",
            ),
            (
                &["train", "a.bin", "--out", "d", "--seed", "--dry-run"],
                "--seed needs a value",
            ),
            (
                &[
                    "train",
                    "a.bin",
                    "--out",
                    "d",
                    "--superbatches",
                    "200000000000",
                ],
                "the superbatches 200000000000 are too many: the positions read do not fit",
            ),
            (
                &["train", "a.bin", "--out", "d", "--out", "e"],
                "--out is given twice",
            ),
            (
                &["train", "a.bin", "--out", "d", "--dry-run", "--dry-run"],
                "--dry-run is given twice",
            ),
            (
                &["train", "a.bin", "--out", "d", "--fast"],
                "unknown flag --fast",
            ),
            (
                &["train", "a.bin", "--out", "d", "--seed", "x"],
                "--seed must be a whole number, not x",
            ),
            (
                &["train", "a.bin", "--out", "d", "--seed", "-1"],
                "--seed must be a whole number, not -1",
            ),
            (
                &["train", "a.bin", "--out", "d", "--superbatches", "0"],
                "the superbatches must be at least 1",
            ),
            (
                &["train", "a.bin", "--out", "d", "--threads", "0"],
                "the threads must be at least 1",
            ),
            (
                &["train", "a.bin", "--out", "d", "--threads", "256"],
                "the threads must be at most 255",
            ),
            (
                &["train", "a.bin", "--out", "d", "--id", "a-b"],
                "the net's name `a-b` must be letters, digits, `_` and `.` (no `-`, which \
                 separates the name from the superbatch)",
            ),
        ] {
            let (status, out, err) = run_with(args);
            assert_eq!(status, EXIT_USAGE, "{args:?}");
            assert!(out.is_empty());
            assert_eq!(
                err,
                format!("vyvrael-train train: {problem}\n{USAGE}"),
                "{args:?}"
            );
        }
    }
}
