// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The engine's UCI options: their names, types, limits and current values.
//!
//! Every option is declared in [`Options::declarations`] and set in
//! [`Options::set`] (or, for a button, recognised by [`Options::button`]),
//! and nowhere else, so the list a GUI is shown and the list the engine
//! accepts cannot drift apart. `docs/UCI.md` documents each.

use std::time::Duration;

use crate::rng::SEED_MAX;
use crate::search::{ELO_DEFAULT, ELO_MAX, ELO_MIN, Tunables, VARIETY_MAX};

/// Default size of the transposition table, in mebibytes.
pub const HASH_DEFAULT: u32 = 16;
/// Largest transposition table that can be asked for, in mebibytes.
pub const HASH_MAX: u32 = 65_536;

/// Most search threads that can be asked for. The search is single-threaded,
/// so the option is offered with one possible value; a match tool that sets
/// `Threads=1` is accepted and one that asks for more is told why not.
pub const THREADS_MAX: u32 = 1;

/// Default of `Move Overhead`, in milliseconds.
pub const MOVE_OVERHEAD_DEFAULT: u32 = 30;
/// Largest `Move Overhead` that can be asked for, in milliseconds.
pub const MOVE_OVERHEAD_MAX: u32 = 5_000;

/// Default of `SyzygyProbeDepth`, in plies.
pub const SYZYGY_PROBE_DEPTH_DEFAULT: u32 = 1;
/// Largest `SyzygyProbeDepth` that can be asked for.
pub const SYZYGY_PROBE_DEPTH_MAX: u32 = 100;
/// Largest `SyzygyProbeLimit`, and its default: the most pieces a table
/// may have here.
pub const SYZYGY_PROBE_LIMIT_MAX: u32 = crate::syzygy::MAX_PIECES as u32;

/// An option of type `button`: it has no value, and sending its name is
/// pressing it. What a press does is the engine's business.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `Clear Hash`: empty the transposition table.
    ClearHash,
}

/// The current value of every option that has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// `Hash`: transposition table size in mebibytes. The engine makes the
    /// table this size when the next search starts.
    pub hash_mb: u32,
    /// `Threads`: number of search threads. Only 1 is possible until there
    /// is a parallel search.
    pub threads: u32,
    /// `Seed`: the seed of strength-affecting randomness, from 1 to
    /// [`SEED_MAX`], or 0 (the default) to take a new one from system
    /// entropy when the engine starts, when `Seed` is set back to 0, and at
    /// every `ucinewgame`.
    pub seed: u32,
    /// `Variety`: in the first 12 full moves, how many centipawns below the
    /// best a move may be and still be played, chosen at random; 0 (the
    /// default) always plays the best move. See `search::varied_move`.
    pub variety: u32,
    /// `UCI_LimitStrength`: whether to play below full strength.
    pub limit_strength: bool,
    /// `UCI_Elo`: the rating to play at when `UCI_LimitStrength` is on.
    /// On the scale of the reference ladder, calibrated provisionally with
    /// the network on (`UseNNUE`, the default); with it off a rating plays
    /// below itself: see `search::Weakening::for_elo`.
    pub elo: u32,
    /// `Move Overhead`: milliseconds set aside for delays the engine cannot
    /// measure (GUI, network, operating system): taken off a `movetime`, and
    /// a cap on what a move may take from the clock.
    pub move_overhead_ms: u32,
    /// `UCI_ShowWDL`: whether `info` lines give chances of a win, a draw
    /// and a loss after the score. They come from a fixed model, not from
    /// measured results: see `uci::wdl`.
    pub show_wdl: bool,
    /// `SearchStats`: whether a full-strength search ends by sending its
    /// statistics as `info string` lines. A diagnostic: the search counts
    /// them in any case and never reads them.
    pub search_stats: bool,
    /// `Ponder`: whether the GUI may let the engine ponder. When on, a
    /// full-strength `bestmove` names the reply its line expects (`bestmove
    /// X ponder Y`) when the line has one; a weakened answer names none,
    /// nor does one while `Variety` applies (the first twelve full moves). Pondering itself (`go ponder`)
    /// works either way, and the option changes nothing about how time is
    /// used.
    pub ponder: bool,
    /// `UseNNUE`: whether to evaluate with the neural network (the one
    /// `EvalFile` names, or the one that comes with the engine). Off, the
    /// hand-crafted evaluation is used.
    pub use_nnue: bool,
    /// `EvalFile`: the path of the net file to load, or empty for no file:
    /// the network that comes with the engine is then the one in use.
    /// The engine loads the file when the option is set to a new value
    /// and puts the old value back if it cannot; setting the value it
    /// already has reads nothing.
    pub eval_file: String,
    /// `SyzygyPath`: the folders with endgame tablebases, separated by `;`
    /// on Windows and `:` elsewhere, or empty (the default) for none. The
    /// engine opens them when the option is set and empties it if they
    /// cannot be used.
    pub syzygy_path: String,
    /// `SyzygyProbeDepth`: the least depth left at which the search probes
    /// positions with as many pieces as are used at all.
    pub syzygy_probe_depth: u32,
    /// `SyzygyProbeLimit`: the most pieces, kings included, for which
    /// tables are used; 0 uses none.
    pub syzygy_probe_limit: u32,
    /// The search's margins, reductions and steps, for full-strength play.
    /// Only a build with the Cargo feature `tune` has options for them, one
    /// each, named as in `Tunables::PARAMETERS`.
    pub tunables: Tunables,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            hash_mb: HASH_DEFAULT,
            threads: 1,
            seed: 0,
            variety: 0,
            limit_strength: false,
            elo: ELO_DEFAULT,
            move_overhead_ms: MOVE_OVERHEAD_DEFAULT,
            show_wdl: false,
            search_stats: false,
            ponder: false,
            use_nnue: true,
            eval_file: String::new(),
            syzygy_path: String::new(),
            syzygy_probe_depth: SYZYGY_PROBE_DEPTH_DEFAULT,
            syzygy_probe_limit: SYZYGY_PROBE_LIMIT_MAX,
            tunables: Tunables::DEFAULT,
        }
    }
}

impl Options {
    /// The `option` lines sent in reply to `uci`, one per option, in the
    /// order a GUI should show them.
    #[must_use]
    pub fn declarations() -> Vec<String> {
        #[allow(unused_mut, reason = "more are added with the feature `tune`")]
        let mut lines = vec![
            spin("Hash", HASH_DEFAULT, 1, HASH_MAX),
            spin("Threads", 1, 1, THREADS_MAX),
            spin("Seed", 0, 0, SEED_MAX),
            spin("Variety", 0, 0, VARIETY_MAX),
            check("UCI_LimitStrength", false),
            spin("UCI_Elo", ELO_DEFAULT, ELO_MIN, ELO_MAX),
            spin("Move Overhead", MOVE_OVERHEAD_DEFAULT, 0, MOVE_OVERHEAD_MAX),
            check("UCI_ShowWDL", false),
            check("SearchStats", false),
            check("Ponder", false),
            check("UseNNUE", true),
            string("EvalFile", ""),
            string("SyzygyPath", ""),
            spin(
                "SyzygyProbeDepth",
                SYZYGY_PROBE_DEPTH_DEFAULT,
                1,
                SYZYGY_PROBE_DEPTH_MAX,
            ),
            spin(
                "SyzygyProbeLimit",
                SYZYGY_PROBE_LIMIT_MAX,
                0,
                SYZYGY_PROBE_LIMIT_MAX,
            ),
            button("Clear Hash"),
        ];
        #[cfg(feature = "tune")]
        lines.extend(Tunables::PARAMETERS.iter().map(|parameter| {
            let [default, min, max] =
                [parameter.default, parameter.min, parameter.max].map(i32::unsigned_abs);
            spin(parameter.name, default, min, max)
        }));
        lines
    }

    /// The button called `name` (letter case does not matter), if it is
    /// one. A value sent with a button is not looked at.
    #[must_use]
    pub fn button(name: &str) -> Option<Button> {
        match name.to_ascii_lowercase().as_str() {
            "clear hash" => Some(Button::ClearHash),
            _ => None,
        }
    }

    /// `Move Overhead` as a duration: taken off a `movetime`, and a cap on
    /// what a move may take from the clock.
    #[must_use]
    pub fn move_overhead(&self) -> Duration {
        Duration::from_millis(u64::from(self.move_overhead_ms))
    }

    /// Sets the option called `name` (letter case does not matter, as the
    /// protocol says) to `value`.
    ///
    /// # Errors
    ///
    /// Returns a message for the GUI if there is no such option, the
    /// value is missing, of the wrong type or out of range, or the option
    /// is a button, which has no value to set (see [`Options::button`]).
    /// Nothing is changed in that case.
    pub fn set(&mut self, name: &str, value: Option<&str>) -> Result<(), String> {
        match name.to_ascii_lowercase().as_str() {
            "hash" => self.hash_mb = parse_spin("Hash", value, 1, HASH_MAX)?,
            "threads" => self.threads = parse_spin("Threads", value, 1, THREADS_MAX)?,
            "seed" => self.seed = parse_spin("Seed", value, 0, SEED_MAX)?,
            "variety" => self.variety = parse_spin("Variety", value, 0, VARIETY_MAX)?,
            "uci_limitstrength" => {
                self.limit_strength = parse_check("UCI_LimitStrength", value)?;
            }
            "uci_elo" => self.elo = parse_spin("UCI_Elo", value, ELO_MIN, ELO_MAX)?,
            "move overhead" => {
                self.move_overhead_ms = parse_spin("Move Overhead", value, 0, MOVE_OVERHEAD_MAX)?;
            }
            "uci_showwdl" => self.show_wdl = parse_check("UCI_ShowWDL", value)?,
            "searchstats" => self.search_stats = parse_check("SearchStats", value)?,
            "ponder" => self.ponder = parse_check("Ponder", value)?,
            "usennue" => self.use_nnue = parse_check("UseNNUE", value)?,
            "evalfile" => self.eval_file = parse_string("EvalFile", value)?,
            "syzygypath" => self.syzygy_path = parse_string("SyzygyPath", value)?,
            "syzygyprobedepth" => {
                self.syzygy_probe_depth =
                    parse_spin("SyzygyProbeDepth", value, 1, SYZYGY_PROBE_DEPTH_MAX)?;
            }
            "syzygyprobelimit" => {
                self.syzygy_probe_limit =
                    parse_spin("SyzygyProbeLimit", value, 0, SYZYGY_PROBE_LIMIT_MAX)?;
            }
            "clear hash" => return Err("Clear Hash: a button has no value to set".to_string()),
            _ => return self.set_tunable(name, value),
        }
        Ok(())
    }

    /// Sets one of the search's numbers, or says that there is no option
    /// called `name`.
    #[cfg(feature = "tune")]
    fn set_tunable(&mut self, name: &str, value: Option<&str>) -> Result<(), String> {
        let parameter = Tunables::PARAMETERS
            .iter()
            .find(|parameter| parameter.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("unknown option: {name}"))?;
        let [min, max] = [parameter.min, parameter.max].map(i32::unsigned_abs);
        let value = parse_spin(parameter.name, value, min, max)?;
        self.tunables.set(parameter.name, value.cast_signed())
    }

    /// Without the feature `tune` no other option exists.
    #[cfg(not(feature = "tune"))]
    #[allow(clippy::unused_self, clippy::needless_pass_by_ref_mut)]
    fn set_tunable(&mut self, name: &str, _value: Option<&str>) -> Result<(), String> {
        Err(format!("unknown option: {name}"))
    }
}

/// The declaration of a button.
fn button(name: &str) -> String {
    format!("option name {name} type button")
}

/// The declaration of an on/off option.
fn check(name: &str, default: bool) -> String {
    format!("option name {name} type check default {default}")
}

/// Reads the value of an on/off option: `true` or `false`.
fn parse_check(name: &str, value: Option<&str>) -> Result<bool, String> {
    match value {
        Some("true") => Ok(true),
        Some("false") => Ok(false),
        Some(other) => Err(format!("{name}: expected true or false, got `{other}`")),
        None => Err(format!("{name}: expected true or false, got no value")),
    }
}

/// What stands for an empty text in a declaration and may be sent for
/// one, as GUIs do: the protocol cannot show a default of no characters.
const EMPTY: &str = "<empty>";

/// The declaration of a text option.
fn string(name: &str, default: &str) -> String {
    let default = if default.is_empty() { EMPTY } else { default };
    format!("option name {name} type string default {default}")
}

/// Reads the value of a text option: the text as sent, or nothing for an
/// empty value or [`EMPTY`].
fn parse_string(name: &str, value: Option<&str>) -> Result<String, String> {
    match value {
        Some(EMPTY) => Ok(String::new()),
        Some(text) => Ok(text.to_string()),
        None => Err(format!("{name}: expected a text or {EMPTY}, got no value")),
    }
}

/// The declaration of a whole-number option.
fn spin(name: &str, default: u32, min: u32, max: u32) -> String {
    format!("option name {name} type spin default {default} min {min} max {max}")
}

/// Reads the value of a whole-number option, which must lie in `min..=max`.
fn parse_spin(name: &str, value: Option<&str>, min: u32, max: u32) -> Result<u32, String> {
    let problem =
        |got: &str| format!("{name}: expected a whole number from {min} to {max}, got {got}");
    let text = value.ok_or_else(|| problem("no value"))?;
    text.parse::<u32>()
        .ok()
        .filter(|number| (min..=max).contains(number))
        .ok_or_else(|| problem(&format!("`{text}`")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many options for tuning follow the usual ones: none in a normal
    /// build.
    #[cfg(not(feature = "tune"))]
    const TUNING: usize = 0;
    #[cfg(feature = "tune")]
    const TUNING: usize = Tunables::PARAMETERS.len();

    /// Every declared option, as (name, type) pairs read back from the
    /// declarations. A name may be several words: it runs up to `type`.
    fn declared() -> Vec<(String, String)> {
        Options::declarations()
            .iter()
            .map(|line| {
                let words: Vec<&str> = line.split(' ').collect();
                assert_eq!((words[0], words[1]), ("option", "name"));
                let at = words.iter().position(|&word| word == "type").unwrap();
                assert!(at > 2, "{line}");
                (words[2..at].join(" "), words[at + 1].to_string())
            })
            .collect()
    }

    /// The default written in a declaration.
    fn declared_default(name: &str) -> String {
        let line = Options::declarations()
            .into_iter()
            .find(|line| line.starts_with(&format!("option name {name} ")))
            .unwrap();
        let words: Vec<&str> = line.split(' ').collect();
        let at = words.iter().position(|&word| word == "default").unwrap();
        words[at + 1].to_string()
    }

    /// The declared options that have a value: all but the buttons.
    fn valued() -> Vec<(String, String)> {
        declared()
            .into_iter()
            .filter(|(_, kind)| kind != "button")
            .collect()
    }

    #[test]
    fn every_declared_option_can_be_set_to_its_default() {
        for (name, _) in valued() {
            let default = declared_default(&name);
            let mut options = Options::default();
            assert_eq!(options.set(&name, Some(&default)), Ok(()), "{name}");
            // Setting the declared default changes nothing: the declaration
            // and the real default agree.
            assert_eq!(options, Options::default(), "{name}");
        }
    }

    /// The search's numbers are options of a build for tuning only.
    #[cfg(not(feature = "tune"))]
    #[test]
    fn a_normal_build_has_no_options_for_tuning() {
        assert_eq!(declared().last().unwrap().0, "Clear Hash");
        assert_eq!(
            Options::default().set("LmrBase", Some("75")),
            Err("unknown option: LmrBase".to_string())
        );
    }

    #[cfg(feature = "tune")]
    #[test]
    fn a_build_for_tuning_has_an_option_for_every_number() {
        let lines = Options::declarations();
        assert!(lines.contains(&"option name LmrBase type spin default 79 min 0 max 200".into()));
        for parameter in Tunables::PARAMETERS {
            let mut options = Options::default();
            let value = parameter.max.to_string();
            assert_eq!(options.set(parameter.name, Some(&value)), Ok(()));
            assert_eq!(options.tunables.get(parameter.name), Some(parameter.max));
            let beyond = (parameter.max + 1).to_string();
            for bad in [Some(beyond.as_str()), Some("-1"), Some("x"), None] {
                assert!(options.set(parameter.name, bad).is_err(), "{bad:?}");
            }
            assert_eq!(options.tunables.get(parameter.name), Some(parameter.max));
        }
    }

    #[test]
    fn option_names_ignore_letter_case() {
        let mut options = Options::default();
        for name in ["Hash", "hash", "HASH", "hAsH"] {
            assert_eq!(options.set(name, Some("32")), Ok(()), "{name}");
        }
        assert_eq!(options.hash_mb, 32);
        // Every option, in three spellings, accepts its declared default,
        // and every button is recognised.
        for (name, kind) in declared() {
            let default = if kind == "button" {
                String::new()
            } else {
                declared_default(&name)
            };
            let alternating: String = name
                .chars()
                .enumerate()
                .map(|(index, letter)| {
                    if index % 2 == 0 {
                        letter.to_ascii_uppercase()
                    } else {
                        letter.to_ascii_lowercase()
                    }
                })
                .collect();
            for spelling in [name.to_uppercase(), name.to_lowercase(), alternating] {
                let mut options = Options::default();
                if kind == "button" {
                    assert!(Options::button(&spelling).is_some(), "{spelling}");
                } else {
                    assert_eq!(Options::button(&spelling), None, "{spelling}");
                    assert_eq!(options.set(&spelling, Some(&default)), Ok(()), "{spelling}");
                }
            }
        }
    }

    /// Names must match in full, and values are not as forgiving as names:
    /// `true` and `false` are lower case, as GUIs send them.
    #[test]
    fn near_misses_are_refused() {
        let mut options = Options::default();
        for name in [
            "elo",
            "limitstrength",
            "seeds",
            "Hash ",
            " Hash",
            "Hash1",
            "UCI_",
            // The options `Seed` replaced are gone.
            "DeterministicRNG",
            "RngSeed",
        ] {
            assert_eq!(
                options.set(name, Some("1")),
                Err(format!("unknown option: {name}")),
                "{name:?}"
            );
        }
        for name in ["UCI_LimitStrength"] {
            for value in ["TRUE", "FALSE", "False", "True", "1", "0", " true"] {
                assert!(options.set(name, Some(value)).is_err(), "{name} {value:?}");
            }
        }
        assert_eq!(options, Options::default());
    }

    #[test]
    fn an_unknown_option_is_refused() {
        let mut options = Options::default();
        assert_eq!(
            options.set("Nonsense", Some("1")),
            Err("unknown option: Nonsense".to_string())
        );
        assert_eq!(options.set("", None), Err("unknown option: ".to_string()));
        assert_eq!(options, Options::default());
    }

    #[test]
    fn hash() {
        assert_eq!(
            Options::declarations()[0],
            "option name Hash type spin default 16 min 1 max 65536"
        );
        let mut options = Options::default();
        assert_eq!(options.hash_mb, 16);
        for (text, value) in [("1", 1), ("64", 64), ("65536", 65_536)] {
            assert_eq!(options.set("Hash", Some(text)), Ok(()));
            assert_eq!(options.hash_mb, value);
        }
        // Out of range, not a number, or missing: refused, value kept.
        for bad in ["0", "65537", "-1", "16.5", "lots", "", " 8", "99999999999"] {
            assert_eq!(
                options.set("Hash", Some(bad)),
                Err(format!(
                    "Hash: expected a whole number from 1 to 65536, got `{bad}`"
                )),
                "{bad}"
            );
        }
        assert_eq!(
            options.set("Hash", None),
            Err("Hash: expected a whole number from 1 to 65536, got no value".to_string())
        );
        assert_eq!(options.hash_mb, 65_536);
    }

    /// The tablebase options: none are used by default, the limits are
    /// kept, and a refused value changes nothing.
    #[test]
    fn syzygy_options() {
        let declared = Options::declarations();
        for line in [
            "option name SyzygyPath type string default <empty>",
            "option name SyzygyProbeDepth type spin default 1 min 1 max 100",
            "option name SyzygyProbeLimit type spin default 5 min 0 max 5",
        ] {
            assert!(declared.iter().any(|known| known == line), "{line}");
        }
        let mut options = Options::default();
        for (name, bad) in [
            ("SyzygyProbeDepth", "0"),
            ("SyzygyProbeDepth", "101"),
            ("SyzygyProbeLimit", "6"),
            ("SyzygyProbeLimit", "-1"),
        ] {
            assert!(options.set(name, Some(bad)).is_err(), "{name} {bad}");
        }
        assert!(options.set("SyzygyPath", None).is_err());
        assert_eq!(options, Options::default());
        assert_eq!(options.set("SyzygyProbeLimit", Some("0")), Ok(()));
        assert_eq!(options.set("SyzygyProbeDepth", Some("100")), Ok(()));
        assert_eq!(options.set("SyzygyPath", Some("a b;c")), Ok(()));
        assert_eq!(options.syzygy_path, "a b;c");
        assert_eq!(
            (options.syzygy_probe_depth, options.syzygy_probe_limit),
            (100, 0)
        );
    }

    #[test]
    fn threads() {
        assert_eq!(
            Options::declarations()[1],
            "option name Threads type spin default 1 min 1 max 1"
        );
        let mut options = Options::default();
        assert_eq!(options.threads, 1);
        assert_eq!(options.set("Threads", Some("1")), Ok(()));
        assert_eq!(options.threads, 1);
        for bad in ["0", "2", "8", "many"] {
            assert_eq!(
                options.set("threads", Some(bad)),
                Err(format!(
                    "Threads: expected a whole number from 1 to 1, got `{bad}`"
                ))
            );
        }
        assert_eq!(options, Options::default());
    }

    /// `Seed`: 0 by default, meaning a seed from entropy; any value up to the
    /// largest signed 32-bit number, which Cute Chess can still store.
    #[test]
    fn seed() {
        assert_eq!(
            Options::declarations()[2],
            "option name Seed type spin default 0 min 0 max 2147483647"
        );
        let mut options = Options::default();
        assert_eq!(options.seed, 0, "a seed from entropy unless asked");
        for (text, value) in [
            ("1", 1),
            ("822286742", crate::rng::DEFAULT_SEED),
            ("2147483647", SEED_MAX),
            ("0", 0),
        ] {
            assert_eq!(options.set("Seed", Some(text)), Ok(()));
            assert_eq!(options.seed, value);
        }
        assert_eq!(options.set("seed", Some("77")), Ok(()));
        for bad in ["-1", "2147483648", "4294967295", "0x31031996", "seed", ""] {
            assert_eq!(
                options.set("Seed", Some(bad)),
                Err(format!(
                    "Seed: expected a whole number from 0 to 2147483647, got `{bad}`"
                )),
                "{bad}"
            );
        }
        assert_eq!(options.seed, 77);
    }

    /// `Variety`: 0 by default, so the best move is always played unless a
    /// user asks otherwise; up to 100 centipawns.
    #[test]
    fn variety() {
        assert_eq!(
            Options::declarations()[3],
            "option name Variety type spin default 0 min 0 max 100"
        );
        let mut options = Options::default();
        assert_eq!(options.variety, 0, "the best move unless asked");
        for (text, value) in [("10", 10), ("100", 100), ("0", 0), ("1", 1)] {
            assert_eq!(options.set("Variety", Some(text)), Ok(()));
            assert_eq!(options.variety, value);
        }
        for bad in ["101", "-1", "10cp", "0.5", ""] {
            assert_eq!(
                options.set("variety", Some(bad)),
                Err(format!(
                    "Variety: expected a whole number from 0 to 100, got `{bad}`"
                )),
                "{bad}"
            );
        }
        assert_eq!(options.variety, 1);
    }

    #[test]
    fn limit_strength() {
        assert_eq!(
            Options::declarations()[4],
            "option name UCI_LimitStrength type check default false"
        );
        let mut options = Options::default();
        assert!(!options.limit_strength, "full strength unless asked");
        assert_eq!(options.set("UCI_LimitStrength", Some("true")), Ok(()));
        assert!(options.limit_strength);
        assert_eq!(options.set("uci_limitstrength", Some("false")), Ok(()));
        assert!(!options.limit_strength);
        assert!(options.set("UCI_LimitStrength", Some("1")).is_err());
        assert!(options.set("UCI_LimitStrength", None).is_err());
    }

    #[test]
    fn elo() {
        assert_eq!(
            Options::declarations()[5],
            "option name UCI_Elo type spin default 1330 min 830 max 2070"
        );
        let mut options = Options::default();
        assert_eq!(options.elo, 1330);
        for (text, value) in [("830", 830), ("2070", 2070), ("1100", 1100)] {
            assert_eq!(options.set("UCI_Elo", Some(text)), Ok(()));
            assert_eq!(options.elo, value);
        }
        // The lower ends of the earlier ranges (400 up to 0.1.0, 720 in
        // 0.2.0, 730 in 0.3.0) lie outside this one and are refused.
        for bad in ["829", "2071", "730", "720", "400", "0", "2800", "strong"] {
            assert_eq!(
                options.set("uci_elo", Some(bad)),
                Err(format!(
                    "UCI_Elo: expected a whole number from 830 to 2070, got `{bad}`"
                ))
            );
        }
        assert_eq!(options.elo, 1100);
        // Setting the rating does not switch limiting on.
        assert!(!options.limit_strength);
    }

    /// The whole list, in order: what a GUI is shown.
    #[test]
    fn the_declared_options() {
        let names: Vec<String> = declared().into_iter().map(|(name, _)| name).collect();
        assert_eq!(
            names[..names.len() - TUNING],
            [
                "Hash",
                "Threads",
                "Seed",
                "Variety",
                "UCI_LimitStrength",
                "UCI_Elo",
                "Move Overhead",
                "UCI_ShowWDL",
                "SearchStats",
                "Ponder",
                "UseNNUE",
                "EvalFile",
                "SyzygyPath",
                "SyzygyProbeDepth",
                "SyzygyProbeLimit",
                "Clear Hash"
            ]
        );
    }

    /// `Clear Hash` is a button: declared without a default, recognised by
    /// its name in any letter case and in full only, and not something
    /// that can be set.
    #[test]
    fn clear_hash_is_a_button() {
        assert_eq!(
            Options::declarations()[15],
            "option name Clear Hash type button"
        );
        let buttons: Vec<(String, String)> = declared()
            .into_iter()
            .filter(|(_, kind)| kind == "button")
            .collect();
        assert_eq!(buttons, [("Clear Hash".to_string(), "button".to_string())]);
        for name in ["Clear Hash", "clear hash", "CLEAR HASH"] {
            assert_eq!(Options::button(name), Some(Button::ClearHash), "{name}");
        }
        for name in [
            "ClearHash",
            "Clear",
            "Hash",
            "Clear Hash ",
            "Clear  Hash",
            "",
        ] {
            assert_eq!(Options::button(name), None, "{name:?}");
        }
        let mut options = Options::default();
        for value in [None, Some("true"), Some("1")] {
            assert_eq!(
                options.set("Clear Hash", value),
                Err("Clear Hash: a button has no value to set".to_string())
            );
        }
        assert_eq!(options, Options::default());
    }

    #[test]
    fn use_nnue() {
        assert_eq!(
            Options::declarations()[10],
            "option name UseNNUE type check default true"
        );
        let mut options = Options::default();
        assert!(options.use_nnue);
        assert_eq!(options.set("UseNNUE", Some("false")), Ok(()));
        assert!(!options.use_nnue);
        assert_eq!(options.set("usennue", Some("true")), Ok(()));
        assert!(options.use_nnue);
        assert_eq!(options.set("UseNNUE", Some("false")), Ok(()));
        assert!(!options.use_nnue);
        for bad in [Some("1"), Some("on"), Some("True"), Some(""), None] {
            assert!(options.set("UseNNUE", bad).is_err(), "{bad:?}");
            assert!(!options.use_nnue);
        }
    }

    /// A text option: the value is kept as sent, spaces and all; an empty
    /// value and `<empty>` both mean none; no value at all is refused.
    #[test]
    fn eval_file() {
        assert_eq!(
            Options::declarations()[11],
            "option name EvalFile type string default <empty>"
        );
        let mut options = Options::default();
        assert_eq!(options.eval_file, "");
        assert_eq!(options.set("EvalFile", Some("nets/first net.nnue")), Ok(()));
        assert_eq!(options.eval_file, "nets/first net.nnue");
        assert_eq!(options.set("evalfile", Some("<empty>")), Ok(()));
        assert_eq!(options.eval_file, "");
        assert_eq!(options.set("EVALFILE", Some(r"C:\nets\a.nnue")), Ok(()));
        assert_eq!(options.eval_file, r"C:\nets\a.nnue");
        assert_eq!(options.set("EvalFile", Some("")), Ok(()));
        assert_eq!(options.eval_file, "");
        assert_eq!(
            options.set("EvalFile", None),
            Err("EvalFile: expected a text or <empty>, got no value".to_string())
        );
        assert_eq!(options, Options::default());
    }

    #[test]
    fn show_wdl() {
        assert_eq!(
            Options::declarations()[7],
            "option name UCI_ShowWDL type check default false"
        );
        assert_eq!(Options::declarations().len(), 16 + TUNING);
        let mut options = Options::default();
        assert!(!options.show_wdl);
        assert_eq!(options.set("UCI_ShowWDL", Some("true")), Ok(()));
        assert!(options.show_wdl);
        assert_eq!(options.set("uci_showwdl", Some("false")), Ok(()));
        assert!(!options.show_wdl);
        for bad in [Some("1"), Some("on"), Some("True"), None] {
            assert!(options.set("UCI_ShowWDL", bad).is_err(), "{bad:?}");
            assert!(!options.show_wdl);
        }
    }

    #[test]
    fn ponder() {
        assert_eq!(
            Options::declarations()[9],
            "option name Ponder type check default false"
        );
        let mut options = Options::default();
        assert!(!options.ponder);
        assert_eq!(options.set("Ponder", Some("true")), Ok(()));
        assert!(options.ponder);
        assert_eq!(options.set("ponder", Some("false")), Ok(()));
        assert!(!options.ponder);
        for bad in [Some("1"), Some("on"), Some("True"), None] {
            assert!(options.set("Ponder", bad).is_err(), "{bad:?}");
            assert!(!options.ponder);
        }
    }

    #[test]
    fn search_stats() {
        assert_eq!(
            Options::declarations()[8],
            "option name SearchStats type check default false"
        );
        let mut options = Options::default();
        assert!(!options.search_stats);
        assert_eq!(options.set("searchstats", Some("true")), Ok(()));
        assert!(options.search_stats);
        assert!(options.set("SearchStats", Some("yes")).is_err());
        assert!(options.search_stats);
        assert_eq!(options.set("SearchStats", Some("false")), Ok(()));
        assert!(!options.search_stats);
    }

    #[test]
    fn move_overhead() {
        assert_eq!(
            Options::declarations()[6],
            "option name Move Overhead type spin default 30 min 0 max 5000"
        );
        let mut options = Options::default();
        assert_eq!(options.move_overhead_ms, 30);
        assert_eq!(options.move_overhead(), Duration::from_millis(30));
        for (text, value) in [("0", 0), ("250", 250), ("5000", 5_000)] {
            assert_eq!(options.set("Move Overhead", Some(text)), Ok(()));
            assert_eq!(options.move_overhead_ms, value);
            assert_eq!(
                options.move_overhead(),
                Duration::from_millis(u64::from(value))
            );
        }
        for bad in ["-1", "5001", "30ms", "0.5", "", "lots"] {
            assert_eq!(
                options.set("move overhead", Some(bad)),
                Err(format!(
                    "Move Overhead: expected a whole number from 0 to 5000, got `{bad}`"
                )),
                "{bad}"
            );
        }
        assert_eq!(
            options.set("Move Overhead", None),
            Err("Move Overhead: expected a whole number from 0 to 5000, got no value".to_string())
        );
        assert_eq!(options.move_overhead_ms, 5_000);
        // The name is two words with one space: nothing else will do.
        for name in [
            "MoveOverhead",
            "Move  Overhead",
            "Move_Overhead",
            "Overhead",
        ] {
            assert_eq!(
                options.set(name, Some("100")),
                Err(format!("unknown option: {name}")),
                "{name:?}"
            );
        }
    }
}
