// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Tuning the search's numbers by self-play (milestone 11, `vyvrael-data
//! tune`). Only in a build with the Cargo feature `tune`, which gives the
//! engine numbers that can be set ([`Tunables`]).
//!
//! The method is SPSA (simultaneous perturbation stochastic approximation,
//! Spall 1992), as chess engines use it. For each pair of games every number
//! is moved a little, up or down at random, all at once; one side plays with
//! the numbers moved so, the other with each moved the opposite way. The two
//! games start from the same opening with colours changed. Then every number
//! goes a small part of its step towards the side that scored more. One pair
//! says next to nothing about one number; over tens of thousands of pairs
//! the moves that did not matter cancel out and the others add up.
//!
//! **The result depends on the [`Settings`] and the build alone.** Signs and
//! openings of a pair come from a stream of the seed that only it uses, and
//! a pair is played with the numbers as they were [`LAG`] pairs before it,
//! whichever thread plays it and however many there are. The schedule uses
//! only arithmetic and square roots, which every machine rounds the same.
//!
//! The file of a run is the list of its results, one line for each pair. The
//! numbers follow from the settings and that list, so a run is carried on by
//! going through the list again.

use std::collections::{BTreeMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError, mpsc};

use vyvrael::bench::{BENCH_DEPTH, bench};
use vyvrael::board::{Color, Position};
use vyvrael::eval::{Evaluator, Score, relative_to};
use vyvrael::rng::{DEFAULT_SEED, Rng};
use vyvrael::search::{Limits, Search, TranspositionTable, Tunables};
use vyvrael::uci::HASH_DEFAULT;

use crate::datafile::{RunError, write_manifest};
use crate::datagen::{
    Adjudicator, DRAW_FROM_PLY, DRAW_PLIES, DRAW_SCORE, GameResult, OPENING_PLIES, WIN_PLIES,
    WIN_SCORE, natural_end, random_opening,
};
use crate::manifest::{Manifest, path_for};

/// The pairs of games of a run, unless it is told otherwise.
pub const PAIRS: u64 = 30_000;

/// The nodes searched for each move, unless a run is told otherwise: about
/// ten plies, enough for singular extensions, which begin at depth 8.
pub const NODES: u64 = 50_000;

/// An opening is used only if the first search scores it within this of
/// zero, in centipawns: a game that is already decided says nothing.
pub const OPENING_LIMIT: Score = 200;

/// A pair is played with the numbers as they were this many pairs before,
/// so that pairs can be played side by side without the outcome depending on
/// which is finished first. It is also the most threads a run can use.
pub const LAG: u64 = 64;

/// The pairs between two checkpoints: the results on disk and the manifest
/// rewritten.
pub const CHECKPOINT_PAIRS: u64 = 100;

/// How far a number goes at the end of a run for each point one side scored
/// more, as a part of its step. Earlier it goes further. The value the
/// engine-testing site Fishtest uses.
pub const RATE: f64 = 0.002;

/// The part of a run's pairs added to the pair number in the schedule, so
/// that the first pairs do not move the numbers too far. Customary.
const STABILITY: f64 = 0.1;

/// The stream index of pair 0; pair `n` takes stream `PAIR_STREAMS + n`,
/// above those of datagen's games (from 2^48 up).
pub const PAIR_STREAMS: u64 = 1 << 49;

/// What a run is. Two runs with the same settings and the same build give
/// the same numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// The base seed of the signs and the openings.
    pub seed: u32,
    /// The pairs of games. The schedule depends on it, so a run cannot be
    /// made longer afterwards.
    pub pairs: u64,
    /// The nodes searched for each move.
    pub nodes: u64,
    /// The size of each side's transposition table, in MiB.
    pub hash_mb: u32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            seed: DEFAULT_SEED,
            pairs: PAIRS,
            nodes: NODES,
            hash_mb: HASH_DEFAULT,
        }
    }
}

/// `x` to the power of 1/8, by square roots alone: `powf` may round
/// differently from one machine to the next, `sqrt` may not.
fn eighth_root(x: f64) -> f64 {
    x.sqrt().sqrt().sqrt()
}

/// How far the numbers are moved for pair `index`, as a multiple of their
/// steps: one at the end of the run, more before.
fn spread(settings: &Settings, index: u64) -> f64 {
    eighth_root(settings.pairs as f64 / (index + 1) as f64)
}

/// How far a number goes for each point one side scored more in pair
/// `index`, as a multiple of its step. This is SPSA's `a / c` with the
/// exponents 5/8 and 1/8, close to the customary 0.602 and 0.101 and made of
/// square roots.
fn gain(settings: &Settings, index: u64) -> f64 {
    let all = settings.pairs as f64;
    let ratio = (all * STABILITY + all) / all.mul_add(STABILITY, (index + 1) as f64);
    RATE * ratio.sqrt() * eighth_root(ratio) / spread(settings, index)
}

/// Whether each number goes up for the first side in a pair, and the
/// generator the pair's openings are then drawn from.
fn signs(settings: &Settings, index: u64) -> (Vec<bool>, Rng) {
    let mut rng = Rng::stream(settings.seed, PAIR_STREAMS + index);
    let signs = Tunables::PARAMETERS
        .iter()
        .map(|_| rng.next_u64() >> 63 == 1)
        .collect();
    (signs, rng)
}

/// `values`, one for each parameter, as numbers the search can use: rounded,
/// and within their ranges.
#[must_use]
pub fn tunables(values: &[f64]) -> Tunables {
    let mut numbers = Tunables::DEFAULT;
    for (parameter, value) in Tunables::PARAMETERS.iter().zip(values) {
        let value = (value.round() as i32).clamp(parameter.min, parameter.max);
        numbers
            .set(parameter.name, value)
            .expect("the value is within its range");
    }
    numbers
}

/// The result of one pair: what the first side scored in the game it played
/// with White and in the one with Black, in half points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PairResult {
    /// 0, 1 or 2 half points as White, then as Black.
    pub points: [u8; 2],
}

impl PairResult {
    /// How many points more than the other side the first side scored.
    fn lead(self) -> f64 {
        f64::from(self.points[0] + self.points[1]) - 2.0
    }

    /// The pair's line in the file of the run: its number and the two
    /// results of the first side, `win`, `draw` or `loss`.
    fn line(self, index: u64) -> String {
        let [white, black] = self.points.map(|points| RESULTS[usize::from(points)]);
        format!("{index} {white} {black}\n")
    }

    /// Reads the line of pair `index`, without its line end.
    fn parse(line: &str, index: u64) -> Option<PairResult> {
        let points = |word: &str| {
            let at = RESULTS.iter().position(|&known| known == word)?;
            u8::try_from(at).ok()
        };
        let mut words = line.split(' ');
        let number = words.next()?.parse::<u64>().ok()?;
        let result = PairResult {
            points: [points(words.next()?)?, points(words.next()?)?],
        };
        (number == index && words.next().is_none()).then_some(result)
    }
}

/// The words for 0, 1 and 2 half points.
const RESULTS: [&str; 3] = ["loss", "draw", "win"];

/// The numbers of a run and how they move: SPSA without the games.
#[derive(Debug, Clone, PartialEq)]
pub struct Tuner {
    settings: Settings,
    /// The pairs whose results are in the numbers.
    applied: u64,
    /// The numbers after the last `LAG` pairs and before the first of them,
    /// oldest first; the last are the current ones.
    recent: VecDeque<Vec<f64>>,
}

impl Tuner {
    /// The start of a run: the numbers of a normal build.
    #[must_use]
    pub fn new(settings: Settings) -> Tuner {
        let start = Tunables::PARAMETERS
            .iter()
            .map(|parameter| f64::from(parameter.default))
            .collect();
        Tuner {
            settings,
            applied: 0,
            recent: VecDeque::from([start]),
        }
    }

    /// How many pairs have moved the numbers: the number of the next.
    #[must_use]
    pub const fn applied(&self) -> u64 {
        self.applied
    }

    /// The current numbers, one for each parameter, before rounding.
    ///
    /// # Panics
    ///
    /// Never: there is always a set of numbers.
    #[must_use]
    pub fn values(&self) -> &[f64] {
        self.recent.back().expect("there is always one")
    }

    /// The two sides of pair `index`, which must be among the next [`LAG`]
    /// plus one: the numbers as they were `LAG` pairs before it, moved by
    /// its signs and moved the opposite way.
    fn sides(&self, index: u64) -> [Tunables; 2] {
        let oldest = self.applied + 1 - self.recent.len() as u64;
        let base = &self.recent[(index.saturating_sub(LAG) - oldest) as usize];
        let (signs, _) = signs(&self.settings, index);
        let spread = spread(&self.settings, index);
        [1.0, -1.0].map(|way| {
            let moved: Vec<f64> = Tunables::PARAMETERS
                .iter()
                .zip(base)
                .zip(&signs)
                .map(|((parameter, value), up)| {
                    let sign = if *up { way } else { -way };
                    value + sign * spread * f64::from(parameter.step)
                })
                .collect();
            tunables(&moved)
        })
    }

    /// Moves every number towards the side that scored more in the next
    /// pair, staying within its range.
    fn apply(&mut self, result: PairResult) {
        let index = self.applied;
        let (signs, _) = signs(&self.settings, index);
        let part = gain(&self.settings, index) * result.lead();
        let moved = Tunables::PARAMETERS
            .iter()
            .zip(self.values())
            .zip(&signs)
            .map(|((parameter, value), up)| {
                let sign = if *up { 1.0 } else { -1.0 };
                (value + sign * part * f64::from(parameter.step))
                    .clamp(f64::from(parameter.min), f64::from(parameter.max))
            })
            .collect();
        self.recent.push_back(moved);
        if self.recent.len() as u64 > LAG + 1 {
            self.recent.pop_front();
        }
        self.applied += 1;
    }
}

/// Plays one game from `pos`, reached through the positions with the hashes
/// `keys`, with `players[0]` as White and `players[1]` as Black, each with a
/// table of its own, until the rules or the [`Adjudicator`] end it.
fn play_game(
    evaluator: &dyn Evaluator,
    nodes: u64,
    players: [Tunables; 2],
    mut pos: Position,
    mut keys: Vec<u64>,
    tables: &mut [TranspositionTable; 2],
) -> GameResult {
    for table in tables.iter_mut() {
        table.clear();
    }
    let mut adjudicator = Adjudicator::default();
    loop {
        if let Some((result, _)) = natural_end(&pos, &keys) {
            return result;
        }
        let side = usize::from(pos.side_to_move() == Color::Black);
        let found = Search::new(evaluator)
            .with_tunables(players[side])
            .with_history(&keys)
            .with_limits(Limits::nodes(nodes))
            .with_table(&mut tables[side])
            .iterate(&pos, &mut |_| {});
        let score = relative_to(pos.side_to_move(), found.score);
        if let Some((result, _)) = adjudicator.update(keys.len() as u32, score) {
            return result;
        }
        let best = found
            .best_move
            .expect("a position with a legal move has a best move");
        keys.push(pos.hash());
        let _undo = pos.make_move(best);
    }
}

/// The opening of pair `index`: random legal plies as in datagen, drawn
/// again until the engine, with its usual numbers, scores one within
/// [`OPENING_LIMIT`].
fn opening(
    evaluator: &dyn Evaluator,
    settings: &Settings,
    index: u64,
    table: &mut TranspositionTable,
) -> (Position, Vec<u64>) {
    let (_, mut rng) = signs(settings, index);
    loop {
        let Some((pos, keys)) = random_opening(&mut rng) else {
            continue;
        };
        if natural_end(&pos, &keys).is_some() {
            continue;
        }
        table.clear();
        let found = Search::new(evaluator)
            .with_history(&keys)
            .with_limits(Limits::nodes(settings.nodes))
            .with_table(table)
            .iterate(&pos, &mut |_| {});
        if found.score.abs() <= OPENING_LIMIT {
            return (pos, keys);
        }
    }
}

/// Plays pair `index` between `sides`: the same opening twice, the first
/// side with White and then with Black.
fn play_pair(
    evaluator: &dyn Evaluator,
    settings: &Settings,
    index: u64,
    sides: [Tunables; 2],
    tables: &mut [TranspositionTable; 2],
) -> PairResult {
    let (pos, keys) = opening(evaluator, settings, index, &mut tables[0]);
    let [first, second] = sides;
    let mut play = |players| {
        play_game(
            evaluator,
            settings.nodes,
            players,
            pos.clone(),
            keys.clone(),
            tables,
        )
    };
    let as_white = match play([first, second]) {
        GameResult::WhiteWins => 2,
        GameResult::Draw => 1,
        GameResult::BlackWins => 0,
    };
    let as_black = match play([second, first]) {
        GameResult::WhiteWins => 0,
        GameResult::Draw => 1,
        GameResult::BlackWins => 2,
    };
    PairResult {
        points: [as_white, as_black],
    }
}

/// Plays the pairs `tuner` has not had yet, `threads` at a time, and applies
/// each in the order of their numbers, telling `sink` its number, its result
/// and the tuner after it, until there are none left or `sink` returns
/// `false`. Returns `false`, having played nothing, if there is no memory
/// for the tables.
///
/// # Panics
///
/// Panics if `threads` is 0 or more than [`LAG`].
pub fn play(
    evaluator: &dyn Evaluator,
    tuner: &mut Tuner,
    threads: usize,
    sink: &mut dyn FnMut(u64, PairResult, &Tuner) -> bool,
) -> bool {
    assert!(threads > 0 && threads as u64 <= LAG, "1 to {LAG} threads");
    let settings = tuner.settings;
    let new_table = || TranspositionTable::new(settings.hash_mb);
    let tables: Option<Vec<[TranspositionTable; 2]>> = (0..threads)
        .map(|_| Some([new_table()?, new_table()?]))
        .collect();
    let Some(mut tables) = tables else {
        return false;
    };
    let stop = AtomicBool::new(false);
    let (send_job, jobs) = mpsc::channel::<(u64, [Tunables; 2])>();
    let jobs = Mutex::new(jobs);
    let (send, results) = mpsc::channel::<(u64, PairResult)>();
    std::thread::scope(|scope| {
        for tables in &mut tables {
            let send = send.clone();
            let (jobs, stop) = (&jobs, &stop);
            scope.spawn(move || {
                loop {
                    // Held while waiting: the next job goes to one thread.
                    let job = jobs.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok((index, sides)) = job else { break };
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let result = play_pair(evaluator, &settings, index, sides, tables);
                    if send.send((index, result)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(send);
        let mut next = tuner.applied();
        let mut early = BTreeMap::new();
        'pairs: while tuner.applied() < settings.pairs {
            // Every pair whose numbers are known can be played.
            while next < settings.pairs && next <= tuner.applied() + LAG {
                if send_job.send((next, tuner.sides(next))).is_err() {
                    break 'pairs;
                }
                next += 1;
            }
            let Ok((index, result)) = results.recv() else {
                break;
            };
            early.insert(index, result);
            while let Some(result) = early.remove(&tuner.applied()) {
                let index = tuner.applied();
                tuner.apply(result);
                if !sink(index, result, tuner) {
                    break 'pairs;
                }
            }
        }
        // Threads finish the pair they are at; the ones waiting are dropped.
        stop.store(true, Ordering::Relaxed);
        drop(send_job);
    });
    true
}

/// The lines of a manifest that say what a run is: it can be carried on only
/// if each still holds, and each parameter's line too.
const FIXED: [&str; 15] = [
    "tool",
    "engine",
    "command",
    "engine bench nodes",
    "seed",
    "pairs wanted",
    "nodes a move",
    "hash MiB",
    "opening plies",
    "opening limit",
    "rate",
    "lag in pairs",
    "win score and plies",
    "draw score and plies",
    "draw from ply",
];

/// The nodes the engine's bench counts: another count means another search
/// or evaluation, which would play other games.
fn bench_nodes() -> u64 {
    static NODES: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *NODES.get_or_init(|| bench(BENCH_DEPTH).nodes)
}

/// The manifest of the run `tuner` is at, with what every number started
/// from, may be and is now. It names neither the threads nor the file.
#[must_use]
pub fn manifest(tuner: &Tuner) -> Manifest {
    let settings = &tuner.settings;
    let mut manifest = Manifest::new("tune", &[]);
    manifest.set(
        "arguments",
        format!(
            "--pairs {} --seed 0x{:08x} --nodes {} --hash {}",
            settings.pairs, settings.seed, settings.nodes, settings.hash_mb
        ),
    );
    manifest.set("engine bench nodes", bench_nodes());
    manifest.set("seed", format!("0x{:08x}", settings.seed));
    manifest.set("pairs wanted", settings.pairs);
    manifest.set("nodes a move", settings.nodes);
    manifest.set("hash MiB", settings.hash_mb);
    manifest.set("opening plies", OPENING_PLIES);
    manifest.set("opening limit", OPENING_LIMIT);
    manifest.set("rate", RATE);
    manifest.set("lag in pairs", LAG);
    manifest.set("win score and plies", format!("{WIN_SCORE}, {WIN_PLIES}"));
    manifest.set(
        "draw score and plies",
        format!("{DRAW_SCORE}, {DRAW_PLIES}"),
    );
    manifest.set("draw from ply", DRAW_FROM_PLY);
    for parameter in Tunables::PARAMETERS {
        manifest.set(
            &format!("parameter {}", parameter.name),
            format!(
                "{} in {} to {}, step {}",
                parameter.default, parameter.min, parameter.max, parameter.step
            ),
        );
    }
    manifest.set("pairs played", tuner.applied());
    for (parameter, value) in Tunables::PARAMETERS.iter().zip(tuner.values()) {
        manifest.set(
            &format!("value {}", parameter.name),
            format!("{} ({value:.3})", value.round()),
        );
    }
    let complete = tuner.applied() >= settings.pairs;
    manifest.set("complete", if complete { "yes" } else { "no" });
    manifest
}

/// Goes through the results in `text`, from the first pair on, and returns
/// the tuner after them and how many bytes they are. A last line without its
/// end was being written when the run was interrupted, and is left out.
///
/// # Errors
///
/// The first line that is not the next pair's result, or a file with more
/// pairs than the run has.
fn replay(settings: Settings, text: &str) -> Result<(Tuner, u64), String> {
    let mut tuner = Tuner::new(settings);
    let whole = text.rfind('\n').map_or(0, |at| at + 1);
    for line in text[..whole].lines() {
        let index = tuner.applied();
        let result = PairResult::parse(line, index)
            .filter(|_| index < settings.pairs)
            .ok_or_else(|| format!("line {} is not the result of pair {index}", index + 1))?;
        tuner.apply(result);
    }
    Ok((tuner, whole as u64))
}

/// Opens the file of a run: a new one, or with `resume` the one that is
/// there, whose manifest must be of the same run.
fn open(settings: Settings, path: &Path, resume: bool) -> Result<(File, Tuner), RunError> {
    let failed = |problem: io::Error| RunError::File(path.to_owned(), problem.to_string());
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
                _ => failed(problem),
            })?;
        return Ok((file, Tuner::new(settings)));
    }
    let text = std::fs::read_to_string(&beside).map_err(|problem| {
        RunError::CannotResume(format!("no manifest at {} ({problem})", beside.display()))
    })?;
    let earlier = Manifest::parse(&text)
        .ok_or_else(|| RunError::CannotResume(format!("{} is not a manifest", beside.display())))?;
    let now = manifest(&Tuner::new(settings));
    let parameters = Tunables::PARAMETERS
        .iter()
        .map(|parameter| format!("parameter {}", parameter.name));
    for name in FIXED.iter().map(ToString::to_string).chain(parameters) {
        let (was, is) = (earlier.get(&name), now.get(&name));
        if was != is {
            return Err(RunError::CannotResume(format!(
                "the run was started with `{name}: {}`, this one has `{name}: {}`",
                was.unwrap_or("(nothing)"),
                is.unwrap_or("(nothing)")
            )));
        }
    }
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(failed)?;
    let mut text = String::new();
    file.read_to_string(&mut text).map_err(failed)?;
    let (tuner, bytes) = replay(settings, &text)
        .map_err(|problem| RunError::CannotResume(format!("{}: {problem}", path.display())))?;
    // The manifest is written after the results it counts.
    let counted = earlier
        .get("pairs played")
        .and_then(|count| count.parse::<u64>().ok());
    if counted.is_none_or(|count| count > tuner.applied()) {
        return Err(RunError::CannotResume(format!(
            "{} has {} pairs, fewer than its manifest counts",
            path.display(),
            tuner.applied()
        )));
    }
    file.set_len(bytes).map_err(failed)?;
    file.seek(SeekFrom::End(0)).map_err(failed)?;
    Ok((file, tuner))
}

/// Makes or carries on the run at `path`: plays the pairs with `evaluator`,
/// writes each result as its turn comes, and returns the final manifest,
/// which is also beside the file. `progress` is told the tuner a run starts
/// from, and then at every checkpoint.
///
/// # Errors
///
/// See [`RunError`]. A file that is there is never overwritten.
///
/// # Panics
///
/// As [`play`].
pub fn run(
    evaluator: &dyn Evaluator,
    settings: Settings,
    threads: usize,
    path: &Path,
    resume: bool,
    progress: &mut dyn FnMut(&Tuner),
) -> Result<Manifest, RunError> {
    let (mut file, mut tuner) = open(settings, path, resume)?;
    let take_away = |file: File| {
        // Nothing is lost: the file was made just now and is empty.
        drop(file);
        if !resume {
            let _ = std::fs::remove_file(path);
            let _ = std::fs::remove_file(path_for(path));
        }
    };
    if !resume && let Err(problem) = write_manifest(&manifest(&tuner), path) {
        take_away(file);
        return Err(problem);
    }
    progress(&tuner);
    let mut failure = None;
    let played = play(
        evaluator,
        &mut tuner,
        threads,
        &mut |index, result, tuner| {
            let step = file
                .write_all(result.line(index).as_bytes())
                .and_then(|()| {
                    let checkpoint = tuner.applied().is_multiple_of(CHECKPOINT_PAIRS);
                    if checkpoint { file.sync_data() } else { Ok(()) }.map(|()| checkpoint)
                })
                .map_err(|problem| RunError::File(path.to_owned(), problem.to_string()))
                .and_then(|checkpoint| {
                    if checkpoint {
                        write_manifest(&manifest(tuner), path)?;
                        progress(tuner);
                    }
                    Ok(())
                });
            match step {
                Ok(()) => true,
                Err(problem) => {
                    failure = Some(problem);
                    false
                }
            }
        },
    );
    if !played {
        take_away(file);
        return Err(RunError::NoMemory);
    }
    if let Some(problem) = failure {
        return Err(problem);
    }
    file.sync_data()
        .map_err(|problem| RunError::File(path.to_owned(), problem.to_string()))?;
    let made = manifest(&tuner);
    write_manifest(&made, path)?;
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vyvrael::eval::HandCrafted;

    /// A run small enough for a test.
    const SMALL: Settings = Settings {
        seed: DEFAULT_SEED,
        pairs: 80,
        nodes: 60,
        hash_mb: 1,
    };

    fn pair(white: u8, black: u8) -> PairResult {
        PairResult {
            points: [white, black],
        }
    }

    #[test]
    fn the_schedule_ends_at_the_step_and_the_rate() {
        let settings = Settings::default();
        let last = settings.pairs - 1;
        assert!((spread(&settings, last) - 1.0).abs() < 1e-12);
        assert!((gain(&settings, last) - RATE).abs() < 1e-12);
        for index in 1..settings.pairs {
            assert!(spread(&settings, index) < spread(&settings, index - 1));
        }
        // Close to the customary exponents.
        assert!((eighth_root(256.0) - 2.0).abs() < 1e-12);
        let customary = (settings.pairs as f64).powf(0.101);
        assert!((spread(&settings, 0) / customary - 1.0).abs() < 0.3);
        // No pair moves a number by more than a small part of its step.
        for index in 0..settings.pairs {
            assert!(gain(&settings, index) * 2.0 < 0.03, "{index}");
        }
    }

    #[test]
    fn the_two_sides_are_moved_opposite_ways() {
        let tuner = Tuner::new(SMALL);
        let mut ups = 0;
        for index in 0..=LAG {
            let [first, second] = tuner.sides(index);
            for parameter in Tunables::PARAMETERS {
                let (up, down) = (
                    first.get(parameter.name).unwrap(),
                    second.get(parameter.name).unwrap(),
                );
                assert_ne!(up, down, "{}", parameter.name);
                ups += u32::from(up > down);
                let far = |value: i32| (value - parameter.default).abs();
                let inside = |value: i32| value > parameter.min && value < parameter.max;
                if inside(up) && inside(down) {
                    assert!(far(up).abs_diff(far(down)) <= 1, "{}", parameter.name);
                }
                assert!((parameter.min..=parameter.max).contains(&up));
                assert!((parameter.min..=parameter.max).contains(&down));
            }
        }
        // About half of the 65 times 17 signs are up.
        assert!((450..=655).contains(&ups), "{ups}");
    }

    #[test]
    fn every_number_goes_towards_the_side_that_scored_more() {
        let start = Tuner::new(SMALL);
        let (signs, _) = signs(&SMALL, 0);
        for (result, way) in [(pair(2, 1), 1.0), (pair(0, 1), -1.0)] {
            let mut tuner = start.clone();
            tuner.apply(result);
            assert_eq!(tuner.applied(), 1);
            for ((now, before), up) in tuner.values().iter().zip(start.values()).zip(&signs) {
                let sign = if *up { way } else { -way };
                assert!((now - before) * sign > 0.0);
            }
        }
        // A win each, or two draws, says nothing.
        for level in [pair(2, 0), pair(0, 2), pair(1, 1)] {
            let mut tuner = start.clone();
            tuner.apply(level);
            assert_eq!(tuner.values(), start.values());
        }
    }

    /// The numbers stay within their ranges however one-sided the results.
    #[test]
    fn no_number_leaves_its_range() {
        let settings = Settings { pairs: 40, ..SMALL };
        let mut tuner = Tuner::new(settings);
        for index in 0..40 {
            let (signs, _) = signs(&settings, index);
            // Always the side whose first number is higher.
            tuner.apply(if signs[0] { pair(2, 2) } else { pair(0, 0) });
        }
        assert!(tuner.values()[0] > Tuner::new(settings).values()[0]);
        let far = tunables(&[1e9; 17]);
        let near = tunables(&[-1e9; 17]);
        assert_eq!(Tunables::PARAMETERS.len(), 17);
        for parameter in Tunables::PARAMETERS {
            assert_eq!(far.get(parameter.name), Some(parameter.max));
            assert_eq!(near.get(parameter.name), Some(parameter.min));
        }
    }

    /// The method finds a best value: with results that favour the side
    /// closer to a target, the numbers go there, in the time a run has.
    #[test]
    fn the_numbers_find_a_target() {
        let settings = Settings {
            pairs: 30_000,
            ..SMALL
        };
        let target: Vec<f64> = Tunables::PARAMETERS
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                let way = if index % 2 == 0 { 3.0 } else { -3.0 };
                f64::from(parameter.default) + way * f64::from(parameter.step)
            })
            .collect();
        let distance = |values: &[f64]| -> f64 {
            Tunables::PARAMETERS
                .iter()
                .zip(values.iter().zip(&target))
                .map(|(parameter, (value, target))| {
                    ((value - target) / f64::from(parameter.step)).powi(2)
                })
                .sum()
        };
        let as_values = |numbers: Tunables| -> Vec<f64> {
            Tunables::PARAMETERS
                .iter()
                .map(|parameter| f64::from(numbers.get(parameter.name).unwrap()))
                .collect()
        };
        let mut tuner = Tuner::new(settings);
        let start = distance(tuner.values());
        // Noise of its own, not the pairs' streams.
        let mut noise = Rng::stream(DEFAULT_SEED, (1 << 32) + 62);
        for index in 0..settings.pairs {
            let [first, second] = tuner.sides(index);
            // The chance to win a game: even, and up to 10% for the side
            // that is much closer.
            let edge = (distance(&as_values(second)) - distance(&as_values(first))) / 500.0;
            let chance = 0.5 + edge.clamp(-0.1, 0.1);
            let mut game = || {
                let draw = noise.next_below(1_000_000) as f64 / 1e6;
                if draw < chance { 2 } else { 0 }
            };
            let result = pair(game(), game());
            tuner.apply(result);
        }
        let end = distance(tuner.values());
        assert!(end < start / 3.0, "from {start} to {end}");
    }

    #[test]
    fn a_line_is_read_back_and_nothing_else_is() {
        for (index, white, black) in [(0, 0, 0), (7, 2, 1), (29_999, 1, 2)] {
            let result = pair(white, black);
            let line = result.line(index);
            let line = line.strip_suffix('\n').unwrap();
            assert_eq!(PairResult::parse(line, index), Some(result));
            assert_eq!(PairResult::parse(line, index + 1), None);
        }
        for bad in ["", "0", "0 win", "0 win lost", "0 win win win", "x win win"] {
            assert_eq!(PairResult::parse(bad, 0), None, "{bad}");
        }
    }

    /// Every result and the numbers after them, at 1 and at 5 threads.
    #[test]
    fn threads_do_not_change_the_run() {
        let made = [1, 5].map(|threads| {
            let mut tuner = Tuner::new(SMALL);
            let mut results = Vec::new();
            assert!(play(
                &HandCrafted,
                &mut tuner,
                threads,
                &mut |index, result, _| {
                    assert_eq!(index, results.len() as u64);
                    results.push(result);
                    true
                }
            ));
            (results, tuner)
        });
        assert_eq!(made[0].0.len(), 80);
        assert_eq!(made[0], made[1]);
        // Something was played for.
        assert_ne!(made[0].1.values(), Tuner::new(SMALL).values());
    }

    /// A file for a test, in a folder of its own that is emptied first.
    fn file(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("vyvrael-tune-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder.join("run.txt")
    }

    /// A run cut off anywhere, even inside a line, goes on to the same file
    /// and the same numbers.
    #[test]
    fn an_interrupted_run_is_carried_on_to_the_same_end() {
        let path = file("resume");
        let go = |resume| run(&HandCrafted, SMALL, 3, &path, resume, &mut |_| {});
        let whole = go(false).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 80);
        assert_eq!(whole.get("complete"), Some("yes"));
        assert_eq!(go(false), Err(RunError::Exists(path_for(&path))));

        let start = manifest(&Tuner::new(SMALL));
        for bytes in [0, 5, text.len() / 2, text.len() - 1] {
            std::fs::write(&path, &text[..bytes]).unwrap();
            write_manifest(&start, &path).unwrap();
            assert_eq!(go(true).as_ref(), Ok(&whole), "{bytes}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "{bytes}");
        }
        // A finished run has nothing left to play.
        assert_eq!(go(true), Ok(whole));

        // Fewer results than the manifest counts, or a damaged one.
        std::fs::write(&path, &text[..text.len() / 2]).unwrap();
        assert!(matches!(go(true), Err(RunError::CannotResume(_))));
        std::fs::write(&path, text.replacen("\n1 ", "\n2 ", 1)).unwrap();
        assert!(matches!(go(true), Err(RunError::CannotResume(_))));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_run_is_carried_on_only_as_it_was_started() {
        let path = file("settings");
        std::fs::write(&path, "").unwrap();
        write_manifest(&manifest(&Tuner::new(SMALL)), &path).unwrap();
        for other in [
            Settings { seed: 1, ..SMALL },
            Settings { pairs: 81, ..SMALL },
            Settings { nodes: 61, ..SMALL },
            Settings {
                hash_mb: 2,
                ..SMALL
            },
        ] {
            let opened = open(other, &path, true);
            assert!(matches!(opened, Err(RunError::CannotResume(_))));
        }
        // Another engine, or a parameter with another range.
        let good = std::fs::read_to_string(path_for(&path)).unwrap();
        for (was, is) in [
            ("engine bench nodes: ", "engine bench nodes: 1"),
            ("parameter LmrBase: 79", "parameter LmrBase: 80"),
        ] {
            assert!(good.contains(was));
            std::fs::write(path_for(&path), good.replacen(was, is, 1)).unwrap();
            assert!(open(SMALL, &path, true).is_err(), "{is}");
        }
        std::fs::write(path_for(&path), good).unwrap();
        assert!(open(SMALL, &path, true).is_ok());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// Which side a pair's numbers belong to: a side that is badly crippled
    /// loses, with either colour.
    #[test]
    fn a_pair_is_scored_for_its_first_side() {
        let settings = Settings {
            nodes: 2_000,
            ..SMALL
        };
        let good = Tunables::DEFAULT;
        let mut bad = Tunables::DEFAULT;
        // Prunes nearly everything it should look at.
        for (name, value) in [
            ("LmpBase", 100),
            ("LmpFactor", 30),
            ("FpBase", 0),
            ("FpMargin", 30),
            ("RfpMargin", 30),
            ("RfpImproving", 150),
            ("SeeNoisy", 20),
            ("SeeQuiet", 10),
            ("DeltaMargin", 50),
            ("LmrBase", 200),
            ("LmrDivisor", 120),
            ("NullBase", 450),
        ] {
            bad.set(name, value).unwrap();
        }
        let table = || TranspositionTable::new(1).unwrap();
        let mut tables = [table(), table()];
        let mut points = [0, 0];
        for index in 0..12 {
            for (side, sides) in [[good, bad], [bad, good]].into_iter().enumerate() {
                let result = play_pair(&HandCrafted, &settings, index, sides, &mut tables);
                points[side] += u32::from(result.points[0] + result.points[1]);
            }
        }
        // Of 48 half points each: the good side first, then the bad one.
        assert!(points[0] > 28 && points[1] < 20, "{points:?}");
        // The same games seen from the other side.
        assert_eq!(points[0] + points[1], 48);
    }
}
