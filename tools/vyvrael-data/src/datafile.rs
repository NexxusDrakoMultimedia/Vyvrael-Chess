// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! A run of self-play games written to a data file, with its manifest,
//! and resumed after an interruption (`vyvrael-data datagen`).
//!
//! The file holds whole games in the order of their numbers, from game 0
//! on, each position one line (see [`crate::datagen`]), and ends with the
//! game that brings it to the number of positions wanted. So the file for
//! a given seed, node count, table size and number of positions is the
//! same, byte for byte, however many threads made it and however often
//! the run was interrupted, and a longer file starts with a shorter one.
//! That holds for one build of the engine and the tool: another search or
//! evaluation plays other games. A run is therefore resumed only by a
//! build that plays the file's first written game as the file has it.
//!
//! The manifest beside the file is rewritten at every checkpoint, after
//! the lines it counts are on disk. It says how far the file is good: a
//! run that was interrupted is resumed from it, and whatever the file
//! holds beyond that point is cut off first.

use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use vyvrael::eval::Evaluator;
use vyvrael::search::TranspositionTable;

use crate::datagen::{
    DRAW_FROM_PLY, DRAW_PLIES, DRAW_SCORE, Dropped, Ending, Game, GameResult, OPENING_LIMIT,
    OPENING_PLIES, SCORE_LIMIT, Settings, WIN_PLIES, WIN_SCORE, play_game, play_games,
};
use crate::manifest::{Manifest, path_for};

/// The games between two checkpoints of a run, unless it is told
/// otherwise.
pub const CHECKPOINT_GAMES: u64 = 256;

/// The offset basis of FNV-1a, 64 bits: the fingerprint of no bytes.
pub const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a, 64 bits, carried on from `hash` over `bytes`.
#[must_use]
pub fn fnv1a(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The endings in the order the manifest lists them, with their names
/// there.
const ENDINGS: [(Ending, &str); 7] = [
    (Ending::Checkmate, "ended by checkmate"),
    (Ending::Stalemate, "ended by stalemate"),
    (Ending::Repetition, "ended by repetition"),
    (Ending::FiftyMoves, "ended by the fifty-move rule"),
    (
        Ending::InsufficientMaterial,
        "ended by insufficient material",
    ),
    (Ending::AdjudicatedWin, "adjudicated as a win"),
    (Ending::AdjudicatedDraw, "adjudicated as a draw"),
];

/// What a run has done so far: the counts its manifest gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    /// The games decided, played or dropped: the number of the next game.
    pub games: u64,
    /// Games dropped because the random moves ended them.
    pub opening_ended: u64,
    /// Games dropped because the opening was lopsided.
    pub opening_lopsided: u64,
    /// Games White won, drawn games and games Black won.
    pub results: [u64; 3],
    /// Games by how they ended, in the order of the manifest.
    pub endings: [u64; 7],
    /// The positions written.
    pub positions: u64,
    /// The bytes written.
    pub bytes: u64,
    /// FNV-1a, 64 bits, of the bytes written.
    pub fingerprint: u64,
}

impl Default for Tally {
    fn default() -> Tally {
        Tally {
            games: 0,
            opening_ended: 0,
            opening_lopsided: 0,
            results: [0; 3],
            endings: [0; 7],
            positions: 0,
            bytes: 0,
            fingerprint: FNV_BASIS,
        }
    }
}

impl Tally {
    /// Counts `game` and returns its lines as the bytes to write.
    fn add(&mut self, game: &Game) -> Vec<u8> {
        self.games += 1;
        match game.outcome {
            Err(Dropped::OpeningEnded) => self.opening_ended += 1,
            Err(Dropped::OpeningLopsided) => self.opening_lopsided += 1,
            Ok((result, ending)) => {
                let slot = match result {
                    GameResult::WhiteWins => 0,
                    GameResult::Draw => 1,
                    GameResult::BlackWins => 2,
                };
                self.results[slot] += 1;
                let slot = ENDINGS
                    .iter()
                    .position(|(known, _)| *known == ending)
                    .expect("every ending is listed");
                self.endings[slot] += 1;
            }
        }
        let mut bytes = Vec::new();
        for line in game.lines() {
            bytes.extend_from_slice(line.as_bytes());
            bytes.push(b'\n');
            self.positions += 1;
        }
        self.bytes += bytes.len() as u64;
        self.fingerprint = fnv1a(self.fingerprint, &bytes);
        bytes
    }
}

/// A run: what it is played with and how many positions it is to give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// What the games are played with.
    pub settings: Settings,
    /// The positions wanted: the run ends with the game that reaches
    /// this many.
    pub positions: u64,
}

/// The lines of a manifest that say what a file is made of, before the
/// counts: a run can only be resumed if every one of them still holds.
const FIXED: [&str; 14] = [
    "tool",
    "engine",
    "command",
    "seed",
    "nodes a move",
    "hash MiB",
    "opening plies",
    "opening limit",
    "score limit",
    "win score",
    "win plies",
    "draw score",
    "draw plies",
    "draw from ply",
];

impl Run {
    /// The manifest of this run at `tally`: the tool and the engine, the
    /// settings and the limits of [`crate::datagen`], then the counts,
    /// and whether the file has the positions wanted. It names neither
    /// the threads nor the file, so the same run gives the same manifest
    /// wherever and however it was made.
    #[must_use]
    pub fn manifest(&self, tally: &Tally) -> Manifest {
        let mut manifest = Manifest::new("datagen", &[]);
        let arguments = format!(
            "--positions {} --seed 0x{:08x} --nodes {} --hash {}",
            self.positions, self.settings.seed, self.settings.nodes, self.settings.hash_mb
        );
        manifest.set("arguments", arguments);
        manifest.set("seed", format!("0x{:08x}", self.settings.seed));
        manifest.set("nodes a move", self.settings.nodes);
        manifest.set("hash MiB", self.settings.hash_mb);
        manifest.set("opening plies", OPENING_PLIES);
        manifest.set("opening limit", OPENING_LIMIT);
        manifest.set("score limit", SCORE_LIMIT);
        manifest.set("win score", WIN_SCORE);
        manifest.set("win plies", WIN_PLIES);
        manifest.set("draw score", DRAW_SCORE);
        manifest.set("draw plies", DRAW_PLIES);
        manifest.set("draw from ply", DRAW_FROM_PLY);
        manifest.set("positions wanted", self.positions);
        manifest.set("games", tally.games);
        manifest.set("dropped, opening ended", tally.opening_ended);
        manifest.set("dropped, opening lopsided", tally.opening_lopsided);
        manifest.set("white wins", tally.results[0]);
        manifest.set("draws", tally.results[1]);
        manifest.set("black wins", tally.results[2]);
        for ((_, name), count) in ENDINGS.iter().zip(tally.endings) {
            manifest.set(name, count);
        }
        manifest.set("positions written", tally.positions);
        manifest.set("bytes written", tally.bytes);
        manifest.set("fnv1a64", format!("{:016x}", tally.fingerprint));
        let complete = tally.positions >= self.positions;
        manifest.set("complete", if complete { "yes" } else { "no" });
        manifest
    }

    /// The tally an earlier manifest of this run holds.
    ///
    /// # Errors
    ///
    /// The first line that says the file was made another way than this
    /// run would make it, or a count that is missing or not a number.
    fn tally_from(&self, earlier: &Manifest) -> Result<Tally, String> {
        let now = self.manifest(&Tally::default());
        for name in FIXED {
            let (was, is) = (earlier.get(name), now.get(name));
            if was != is {
                return Err(format!(
                    "the file was made with `{name}: {}`, this run has `{name}: {}`",
                    was.unwrap_or("(nothing)"),
                    is.unwrap_or("(nothing)")
                ));
            }
        }
        let count = |name: &str| -> Result<u64, String> {
            earlier
                .get(name)
                .and_then(|text| text.parse().ok())
                .ok_or_else(|| format!("the manifest has no number for `{name}`"))
        };
        let wanted = count("positions wanted")?;
        if wanted > self.positions {
            return Err(format!(
                "the file was made for {wanted} positions, and a run is not made shorter \
                 (this one wants {})",
                self.positions
            ));
        }
        let mut endings = [0; 7];
        for (slot, (_, name)) in endings.iter_mut().zip(ENDINGS) {
            *slot = count(name)?;
        }
        Ok(Tally {
            games: count("games")?,
            opening_ended: count("dropped, opening ended")?,
            opening_lopsided: count("dropped, opening lopsided")?,
            results: [count("white wins")?, count("draws")?, count("black wins")?],
            endings,
            positions: count("positions written")?,
            bytes: count("bytes written")?,
            fingerprint: earlier
                .get("fnv1a64")
                .and_then(|text| u64::from_str_radix(text, 16).ok())
                .ok_or("the manifest has no fingerprint (`fnv1a64`)")?,
        })
    }
}

/// Why a run could not be made or carried on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    /// The data file or its manifest is there already, and the run was
    /// not told to resume.
    Exists(PathBuf),
    /// The run was told to resume and cannot: the reason.
    CannotResume(String),
    /// There is no memory for the tables.
    NoMemory,
    /// A file could not be read or written: the file and the reason.
    File(PathBuf, String),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Exists(path) => write!(
                f,
                "{} is there already; it is not overwritten (use --resume to carry it on, or \
                 another name)",
                path.display()
            ),
            RunError::CannotResume(reason) => write!(f, "cannot resume: {reason}"),
            RunError::NoMemory => write!(f, "no memory for the transposition tables"),
            RunError::File(path, reason) => write!(f, "{}: {reason}", path.display()),
        }
    }
}

impl std::error::Error for RunError {}

/// How a run is made, beyond what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct How {
    /// The threads playing games.
    pub threads: usize,
    /// Carry on the file that is there, instead of starting one.
    pub resume: bool,
    /// The games between two checkpoints.
    pub checkpoint_games: u64,
}

/// Checks that `file`, whose first `tally.bytes` bytes are the games
/// below `tally.games`, starts with the first of those games that has
/// lines, as `evaluator` and this build play it now. The manifest names
/// the engine by its version only, so this is what tells a build with
/// another search or evaluation from the one that made the file. It is a
/// sample: a change that leaves that one game as it was is not seen.
fn check_first_game(
    evaluator: &dyn Evaluator,
    run: &Run,
    file: &mut File,
    tally: &Tally,
    path: &Path,
) -> Result<(), RunError> {
    if tally.bytes == 0 {
        return Ok(());
    }
    let mut table = TranspositionTable::new(run.settings.hash_mb).ok_or(RunError::NoMemory)?;
    let mut played = Vec::new();
    for index in 0..tally.games {
        for line in play_game(evaluator, &run.settings, index, &mut table).lines() {
            played.extend_from_slice(line.as_bytes());
            played.push(b'\n');
        }
        if !played.is_empty() {
            break;
        }
    }
    let failed = |problem: io::Error| RunError::File(path.to_owned(), problem.to_string());
    let same = !played.is_empty() && played.len() as u64 <= tally.bytes && {
        let mut start = vec![0; played.len()];
        file.seek(SeekFrom::Start(0)).map_err(failed)?;
        file.read_exact(&mut start).map_err(failed)?;
        start == played
    };
    if same {
        Ok(())
    } else {
        Err(RunError::CannotResume(format!(
            "{} does not start with the first game this build plays: it was made with \
             another search or evaluation",
            path.display()
        )))
    }
}

/// Opens the data file at `path` for a run: a new file, or with `resume`
/// the one that is there, checked against its manifest and against the
/// first game `evaluator` plays ([`check_first_game`]), and cut back to
/// what the manifest counts.
fn open(
    evaluator: &dyn Evaluator,
    run: &Run,
    path: &Path,
    resume: bool,
) -> Result<(File, Tally), RunError> {
    let failed = |at: &Path| {
        let at = at.to_owned();
        move |problem: io::Error| RunError::File(at, problem.to_string())
    };
    let beside = path_for(path);
    if !resume {
        if beside.exists() {
            return Err(RunError::Exists(beside));
        }
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|problem| match problem.kind() {
                io::ErrorKind::AlreadyExists => RunError::Exists(path.to_owned()),
                _ => failed(path)(problem),
            })?;
        return Ok((file, Tally::default()));
    }
    let text = std::fs::read_to_string(&beside).map_err(|problem| {
        RunError::CannotResume(format!("no manifest at {} ({problem})", beside.display()))
    })?;
    let earlier = Manifest::parse(&text)
        .ok_or_else(|| RunError::CannotResume(format!("{} is not a manifest", beside.display())))?;
    let tally = run.tally_from(&earlier).map_err(RunError::CannotResume)?;
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(failed(path))?;
    let length = file.metadata().map_err(failed(path))?.len();
    if length < tally.bytes {
        return Err(RunError::CannotResume(format!(
            "{} is {length} bytes, its manifest counts {}",
            path.display(),
            tally.bytes
        )));
    }
    // The part the manifest counts must be what was written.
    let mut fingerprint = FNV_BASIS;
    let mut left = tally.bytes;
    let mut buffer = vec![0; 1 << 20];
    while left > 0 {
        let want = buffer
            .len()
            .min(usize::try_from(left).unwrap_or(usize::MAX));
        let read = file.read(&mut buffer[..want]).map_err(failed(path))?;
        if read == 0 {
            break;
        }
        fingerprint = fnv1a(fingerprint, &buffer[..read]);
        left -= read as u64;
    }
    if left > 0 || fingerprint != tally.fingerprint {
        return Err(RunError::CannotResume(format!(
            "the first {} bytes of {} are not what its manifest counts (fnv1a64 \
             {fingerprint:016x}, not {:016x})",
            tally.bytes,
            path.display(),
            tally.fingerprint
        )));
    }
    check_first_game(evaluator, run, &mut file, &tally, path)?;
    // Whatever was written after the last checkpoint is played again.
    file.set_len(tally.bytes).map_err(failed(path))?;
    file.seek(SeekFrom::End(0)).map_err(failed(path))?;
    Ok((file, tally))
}

/// Writes `manifest` beside `path`, by way of a second file that takes
/// the manifest's place only when it is whole and on disk. A failure
/// names the manifest, not the data file.
pub(crate) fn write_manifest(manifest: &Manifest, path: &Path) -> Result<(), RunError> {
    let beside = path_for(path);
    let mut partial = beside.clone().into_os_string();
    partial.push(".partial");
    let written = (|| {
        let mut text = Vec::new();
        manifest.write(&mut text)?;
        let mut file = File::create(&partial)?;
        file.write_all(&text)?;
        // On disk before it takes the place of the one that is there:
        // a renamed file whose bytes were lost would end the run.
        file.sync_all()?;
        drop(file);
        std::fs::rename(&partial, &beside)
    })();
    written.map_err(|problem: io::Error| RunError::File(beside, problem.to_string()))
}

/// Makes or carries on the data file at `path`: plays games with
/// `evaluator` until the file holds the positions `run` wants, writing
/// each game's lines in the order of the games, and returns the final
/// manifest, which is also beside the file. A new file gets a manifest
/// at once, of no games, so that a run stopped at any moment can be
/// carried on. `progress` is told the tally the run starts from; then at
/// every checkpoint (every `how.checkpoint_games` games, and at the end)
/// the lines are put on disk, then the manifest, and `progress` is told
/// the tally.
///
/// # Errors
///
/// See [`RunError`]. A file that is there is never overwritten: without
/// `how.resume` the run is refused, and with it the file must agree with
/// its manifest and start with the first game `evaluator` plays.
///
/// # Panics
///
/// Panics if `how.threads` or `how.checkpoint_games` is 0.
pub fn generate(
    evaluator: &dyn Evaluator,
    run: &Run,
    how: &How,
    path: &Path,
    progress: &mut dyn FnMut(&Tally),
) -> Result<Manifest, RunError> {
    assert!(how.checkpoint_games > 0, "at least one game a checkpoint");
    let (file, mut tally) = open(evaluator, run, path, how.resume)?;
    if !how.resume
        && let Err(problem) = write_manifest(&run.manifest(&tally), path)
    {
        // Without a manifest the file just made could be neither
        // resumed nor started again.
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(problem);
    }
    progress(&tally);
    let mut out = BufWriter::new(file);
    let mut failure = None;
    let data = |problem: io::Error| RunError::File(path.to_owned(), problem.to_string());
    let mut checkpoint = |out: &mut BufWriter<File>, tally: &Tally| -> Result<(), RunError> {
        out.flush().map_err(data)?;
        out.get_ref().sync_data().map_err(data)?;
        write_manifest(&run.manifest(tally), path)?;
        progress(tally);
        Ok(())
    };
    if tally.positions < run.positions {
        let first = tally.games;
        let played = play_games(evaluator, &run.settings, first, how.threads, &mut |game| {
            let bytes = tally.add(&game);
            let mut step = out.write_all(&bytes).map_err(data);
            let done = tally.positions >= run.positions;
            if step.is_ok() && !done && (tally.games - first).is_multiple_of(how.checkpoint_games) {
                step = checkpoint(&mut out, &tally);
            }
            match step {
                Ok(()) => !done,
                Err(problem) => {
                    failure = Some(problem);
                    false
                }
            }
        });
        if !played {
            // Nothing was played: a file just made is taken away again
            // with its manifest, so that the run can be started anew.
            drop(out);
            if !how.resume {
                let _ = std::fs::remove_file(path);
                let _ = std::fs::remove_file(path_for(path));
            }
            return Err(RunError::NoMemory);
        }
    }
    match failure {
        Some(problem) => return Err(problem),
        None => checkpoint(&mut out, &tally)?,
    }
    Ok(run.manifest(&tally))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vyvrael::eval::HandCrafted;
    use vyvrael::rng::DEFAULT_SEED;

    /// Few nodes a move, so that the tests play whole runs quickly.
    const QUICK: Settings = Settings {
        seed: DEFAULT_SEED,
        nodes: 300,
        hash_mb: 1,
    };

    const fn run(positions: u64) -> Run {
        Run {
            settings: QUICK,
            positions,
        }
    }

    const fn how(threads: usize, resume: bool) -> How {
        How {
            threads,
            resume,
            checkpoint_games: 2,
        }
    }

    /// A data file in the temporary folder, removed with its manifest
    /// when the value is dropped.
    struct DataFile(PathBuf);

    impl DataFile {
        fn new(name: &str) -> DataFile {
            let file = format!("vyvrael-data-{}-{name}.txt", std::process::id());
            let data = DataFile(std::env::temp_dir().join(file));
            data.remove();
            data
        }

        fn remove(&self) {
            let _ = std::fs::remove_file(&self.0);
            let _ = std::fs::remove_file(path_for(&self.0));
        }

        fn bytes(&self) -> Vec<u8> {
            std::fs::read(&self.0).unwrap()
        }

        fn manifest(&self) -> String {
            std::fs::read_to_string(path_for(&self.0)).unwrap()
        }

        /// Makes the file with `run`, and returns the manifest as text.
        fn make(&self, run: &Run, how: &How) -> Result<String, RunError> {
            let manifest = generate(&HandCrafted, run, how, &self.0, &mut |_| {})?;
            let mut text = Vec::new();
            manifest.write(&mut text).unwrap();
            Ok(String::from_utf8(text).unwrap())
        }
    }

    impl Drop for DataFile {
        fn drop(&mut self) {
            self.remove();
        }
    }

    #[test]
    fn fnv1a_carries_on() {
        assert_eq!(fnv1a(FNV_BASIS, b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(FNV_BASIS, b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a(FNV_BASIS, b"foobar"), 0x8594_4171_f739_67e8);
        assert_eq!(
            fnv1a(fnv1a(FNV_BASIS, b"foo"), b"bar"),
            0x8594_4171_f739_67e8
        );
    }

    /// A run gives whole games from game 0 on, as many as reach the
    /// positions wanted, and a manifest that counts what the file holds.
    #[test]
    fn a_run_writes_whole_games_and_counts_them() {
        let data = DataFile::new("counts");
        let mut seen = Vec::new();
        let manifest = generate(
            &HandCrafted,
            &run(300),
            &how(1, false),
            &data.0,
            &mut |tally| {
                seen.push((tally.games, tally.positions));
            },
        )
        .unwrap();
        let bytes = data.bytes();
        let text = String::from_utf8(bytes.clone()).unwrap();
        let number = |name: &str| -> u64 { manifest.get(name).unwrap().parse().unwrap() };
        assert!(text.ends_with('\n'));
        assert_eq!(number("positions written"), text.lines().count() as u64);
        assert_eq!(number("bytes written"), bytes.len() as u64);
        assert_eq!(
            manifest.get("fnv1a64").unwrap(),
            format!("{:016x}", fnv1a(FNV_BASIS, &bytes))
        );
        assert!(number("positions written") >= 300);
        assert_eq!(manifest.get("complete"), Some("yes"));
        assert_eq!(manifest.get("seed"), Some("0x31031996"));
        assert_eq!(
            manifest.get("arguments"),
            Some("--positions 300 --seed 0x31031996 --nodes 300 --hash 1")
        );
        // The games are those of `play_games`, the last one whole, and
        // without it the file would be short of what was wanted.
        let mut lines = Vec::new();
        let mut games = Vec::new();
        play_games(&HandCrafted, &QUICK, 0, 1, &mut |game| {
            lines.extend(game.lines());
            games.push(game);
            lines.len() < 300
        });
        assert_eq!(text.lines().collect::<Vec<_>>(), lines);
        assert!(lines.len() - games.last().unwrap().records.len() < 300);
        assert_eq!(number("games"), games.len() as u64);
        let played = number("white wins") + number("draws") + number("black wins");
        let dropped = number("dropped, opening ended") + number("dropped, opening lopsided");
        assert_eq!(played + dropped, number("games"));
        let ended: u64 = ENDINGS.iter().map(|(_, name)| number(name)).sum();
        assert_eq!(ended, played);
        // The start, then a checkpoint every two games, the last at the
        // end; each one further on, and the manifest on disk is the one
        // returned.
        assert_eq!(seen[0], (0, 0));
        assert!(seen.len() >= 2, "{seen:?}");
        assert!(seen.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert_eq!(
            seen.last(),
            Some(&(number("games"), number("positions written")))
        );
        let mut returned = Vec::new();
        manifest.write(&mut returned).unwrap();
        assert_eq!(data.manifest().into_bytes(), returned);
    }

    /// The file and the manifest are the same at any thread count, and a
    /// longer run starts with a shorter one.
    #[test]
    fn a_run_is_the_same_at_any_thread_count() {
        let one = DataFile::new("threads-1");
        let manifest = one.make(&run(400), &how(1, false)).unwrap();
        for threads in [2, 7] {
            let more = DataFile::new(&format!("threads-{threads}"));
            assert_eq!(
                more.make(&run(400), &how(threads, false)).unwrap(),
                manifest
            );
            assert_eq!(more.bytes(), one.bytes(), "{threads} threads");
        }
        let short = DataFile::new("threads-short");
        short.make(&run(120), &how(3, false)).unwrap();
        assert!(short.bytes().len() < one.bytes().len());
        assert!(one.bytes().starts_with(&short.bytes()));
    }

    #[test]
    fn a_file_that_is_there_is_not_overwritten() {
        let data = DataFile::new("exists");
        data.make(&run(50), &how(1, false)).unwrap();
        let before = data.bytes();
        assert_eq!(
            data.make(&run(50), &how(1, false)),
            Err(RunError::Exists(path_for(&data.0)))
        );
        // The data file alone, without its manifest, is refused too.
        std::fs::remove_file(path_for(&data.0)).unwrap();
        let refused = data.make(&run(50), &how(1, false)).unwrap_err();
        assert_eq!(refused, RunError::Exists(data.0.clone()));
        assert!(refused.to_string().ends_with(
            "is there already; it is not overwritten (use --resume to carry it on, or another \
             name)"
        ));
        assert_eq!(data.bytes(), before);
    }

    /// A run carried on gives the file a single run gives: after a run
    /// that was complete, and after one that was cut off between two
    /// checkpoints, whose lines beyond the manifest are thrown away.
    #[test]
    fn a_resumed_run_gives_the_same_file() {
        let whole = DataFile::new("resume-whole");
        let manifest = whole.make(&run(500), &how(2, false)).unwrap();

        let data = DataFile::new("resume");
        let first = data.make(&run(150), &how(2, false)).unwrap();
        assert!(first.contains("\ncomplete: yes\n"));
        assert_eq!(data.make(&run(500), &how(3, true)).unwrap(), manifest);
        assert_eq!(data.bytes(), whole.bytes());
        // Resuming a run that is complete changes nothing.
        assert_eq!(data.make(&run(500), &how(1, true)).unwrap(), manifest);
        assert_eq!(data.bytes(), whole.bytes());

        // Cut off: the manifest of a checkpoint, and a file that goes on
        // past it with half a line.
        let cut = DataFile::new("resume-cut");
        let mut early = None;
        generate(
            &HandCrafted,
            &run(500),
            &how(1, false),
            &cut.0,
            &mut |tally| {
                // The first checkpoint, not the start.
                if early.is_none() && tally.games > 0 {
                    early = Some((cut.manifest(), tally.bytes));
                }
            },
        )
        .unwrap();
        let (early, bytes) = early.unwrap();
        assert!(early.contains("\ncomplete: no\n"));
        let mut partial = whole.bytes()[..bytes as usize + 300].to_vec();
        partial.extend_from_slice(b"rnbqkbnr/pp");
        std::fs::write(&cut.0, partial).unwrap();
        std::fs::write(path_for(&cut.0), early).unwrap();
        assert_eq!(cut.make(&run(500), &how(4, true)).unwrap(), manifest);
        assert_eq!(cut.bytes(), whole.bytes());
    }

    /// A new file has a manifest before its first game, so a run stopped
    /// before its first checkpoint is carried on too, from game 0.
    #[test]
    fn a_run_stopped_before_its_first_checkpoint_is_resumed() {
        let whole = DataFile::new("start-whole");
        let manifest = whole.make(&run(200), &how(1, false)).unwrap();

        let data = DataFile::new("start");
        let mut start = None;
        generate(
            &HandCrafted,
            &run(200),
            &how(1, false),
            &data.0,
            &mut |tally| {
                if start.is_none() {
                    start = Some((data.manifest(), *tally, data.bytes().len()));
                }
            },
        )
        .unwrap();
        let (start, tally, length) = start.unwrap();
        assert_eq!((tally, length), (Tally::default(), 0));
        for line in [
            "games: 0\n",
            "positions written: 0\n",
            "bytes written: 0\n",
            "fnv1a64: cbf29ce484222325\n",
            "complete: no\n",
        ] {
            assert!(start.contains(line), "{line}: {start}");
        }
        // Stopped there, with some lines in the file and half a line.
        let mut partial = whole.bytes()[..400].to_vec();
        partial.extend_from_slice(b"rnbqkbnr/pp");
        std::fs::write(&data.0, partial).unwrap();
        std::fs::write(path_for(&data.0), start).unwrap();
        // Still not overwritten by a new run, and carried on by --resume.
        assert_eq!(
            data.make(&run(200), &how(1, false)),
            Err(RunError::Exists(path_for(&data.0)))
        );
        assert_eq!(data.make(&run(200), &how(2, true)).unwrap(), manifest);
        assert_eq!(data.bytes(), whole.bytes());
    }

    /// A manifest that cannot be written is named, not the data file,
    /// and a new run leaves no data file behind.
    #[test]
    fn a_manifest_that_cannot_be_written_is_named() {
        let data = DataFile::new("manifest-path");
        let mut partial = path_for(&data.0).into_os_string();
        partial.push(".partial");
        let partial = PathBuf::from(partial);
        std::fs::create_dir(&partial).unwrap();
        let problem = data.make(&run(10), &how(1, false)).unwrap_err();
        std::fs::remove_dir(&partial).unwrap();
        assert!(
            matches!(&problem, RunError::File(at, _) if *at == path_for(&data.0)),
            "{problem}"
        );
        assert!(!data.0.exists());
        assert!(data.make(&run(10), &how(1, false)).is_ok());
    }

    #[test]
    fn a_run_is_not_resumed_on_a_file_it_did_not_make() {
        let data = DataFile::new("refused");
        let message = |problem: RunError| -> String {
            assert!(matches!(problem, RunError::CannotResume(_)), "{problem}");
            problem.to_string()
        };
        // Nothing to resume.
        let problem = message(data.make(&run(100), &how(1, true)).unwrap_err());
        assert!(
            problem.starts_with("cannot resume: no manifest at "),
            "{problem}"
        );
        data.make(&run(100), &how(1, false)).unwrap();
        let (bytes, manifest) = (data.bytes(), data.manifest());
        // Other nodes, another seed, another table size.
        for (settings, line) in [
            (
                Settings {
                    nodes: 301,
                    ..QUICK
                },
                "nodes a move: 300",
            ),
            (Settings { seed: 7, ..QUICK }, "seed: 0x31031996"),
            (
                Settings {
                    hash_mb: 2,
                    ..QUICK
                },
                "hash MiB: 1",
            ),
        ] {
            let other = Run {
                settings,
                positions: 200,
            };
            let problem = message(data.make(&other, &how(1, true)).unwrap_err());
            assert!(
                problem.starts_with(&format!("cannot resume: the file was made with `{line}`")),
                "{problem}"
            );
        }
        let unchanged = || {
            assert_eq!(
                (data.bytes(), data.manifest()),
                (bytes.clone(), manifest.clone())
            )
        };
        unchanged();
        // Fewer positions than the file was made for.
        let problem = message(data.make(&run(99), &how(1, true)).unwrap_err());
        assert_eq!(
            problem,
            "cannot resume: the file was made for 100 positions, and a run is not made shorter \
             (this one wants 99)"
        );
        unchanged();
        // A byte changed, and a file shorter than its manifest counts.
        let mut changed = bytes.clone();
        changed[10] ^= 1;
        std::fs::write(&data.0, &changed).unwrap();
        let problem = message(data.make(&run(200), &how(1, true)).unwrap_err());
        assert!(
            problem.contains("are not what its manifest counts"),
            "{problem}"
        );
        assert_eq!((data.bytes(), data.manifest()), (changed, manifest.clone()));
        std::fs::write(&data.0, &bytes[..bytes.len() - 1]).unwrap();
        let problem = message(data.make(&run(200), &how(1, true)).unwrap_err());
        assert!(problem.contains("its manifest counts"), "{problem}");
        assert_eq!(data.bytes(), &bytes[..bytes.len() - 1]);
        assert_eq!(data.manifest(), manifest);
        // A manifest that is not one, and one without a count.
        std::fs::write(&data.0, &bytes).unwrap();
        std::fs::write(path_for(&data.0), "no manifest here\n").unwrap();
        let problem = message(data.make(&run(200), &how(1, true)).unwrap_err());
        assert!(problem.ends_with("is not a manifest"), "{problem}");
        let without = manifest.replace("\ndraws: ", "\ndrawn: ");
        std::fs::write(path_for(&data.0), without).unwrap();
        let problem = message(data.make(&run(200), &how(1, true)).unwrap_err());
        assert_eq!(
            problem,
            "cannot resume: the manifest has no number for `draws`"
        );
        // Neither refusal touched the file, and the real manifest still
        // resumes.
        assert_eq!(data.bytes(), bytes);
        std::fs::write(path_for(&data.0), manifest).unwrap();
        assert!(data.make(&run(200), &how(1, true)).is_ok());
    }

    /// The manifest names the engine by its version, which a changed
    /// search or evaluation need not change: the first game tells.
    #[test]
    fn a_run_is_not_resumed_with_another_evaluation() {
        struct Level;
        impl Evaluator for Level {
            fn evaluate(&self, _: &vyvrael::board::Position) -> vyvrael::eval::Score {
                0
            }

            fn name(&self) -> &'static str {
                "level"
            }
        }

        let data = DataFile::new("other-evaluation");
        data.make(&run(100), &how(1, false)).unwrap();
        let (bytes, manifest) = (data.bytes(), data.manifest());
        let problem = generate(&Level, &run(200), &how(1, true), &data.0, &mut |_| {}).unwrap_err();
        assert_eq!(
            problem.to_string(),
            format!(
                "cannot resume: {} does not start with the first game this build plays: it \
                 was made with another search or evaluation",
                data.0.display()
            )
        );
        // The refusal touched nothing, and the evaluation that made the
        // file still carries it on.
        assert_eq!((data.bytes(), data.manifest()), (bytes, manifest));
        assert!(data.make(&run(200), &how(1, true)).is_ok());
    }

    #[test]
    fn a_run_without_memory_for_its_tables_says_so() {
        let data = DataFile::new("memory");
        let huge = Run {
            settings: Settings {
                hash_mb: u32::MAX,
                ..QUICK
            },
            positions: 10,
        };
        let problem = data.make(&huge, &how(1, false)).unwrap_err();
        assert_eq!(problem, RunError::NoMemory);
        assert_eq!(
            problem.to_string(),
            "no memory for the transposition tables"
        );
        // The file it made is gone with its manifest, so the run can be
        // started again.
        assert!(!data.0.exists());
        assert!(!path_for(&data.0).exists());
        assert!(data.make(&run(10), &how(1, false)).is_ok());
    }
}
