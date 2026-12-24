// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The numbers of the search that are to be tuned: margins, reductions and
//! the steps of the history heuristic.
//!
//! In a normal build they are constants: [`Tunables`] is empty and its
//! methods return the numbers written here, so nothing is stored or read.
//! With the Cargo feature `tune` each is a value of its own in every
//! [`Tunables`], which can be set by name, and the engine offers each as a
//! UCI option. The values belong to a search and not to the program, so that
//! searches with different ones can run side by side.
//!
//! All are whole numbers, so that node counts are the same on every machine.
//! Where a whole number would be too coarse a step it counts hundredths.

/// A number that can be tuned: what it is called, what it is and how far it
/// may be moved.
#[cfg(feature = "tune")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parameter {
    /// The name of its UCI option.
    pub name: &'static str,
    /// Its value in a normal build.
    pub default: i32,
    /// The least value it may take, never negative.
    pub min: i32,
    /// The greatest value it may take.
    pub max: i32,
    /// How far a tuner should move it to see a difference in play.
    pub step: i32,
}

/// Declares the numbers: for each a constant with its value, a method of
/// [`Tunables`] that reads it, and with the feature `tune` its
/// [`Parameter`].
macro_rules! tunables {
    ($(
        $(#[$doc:meta])*
        $constant:ident, $field:ident, $name:literal:
            $default:literal in $min:literal..=$max:literal, step $step:literal;
    )*) => {
        $(
            $(#[$doc])*
            pub(super) const $constant: i32 = $default;
            const _: () = assert!(0 <= $min && $min <= $default && $default <= $max);
            const _: () = assert!(0 < $step && $step <= $max - $min);
        )*

        /// The numbers one search works with (see the module's description).
        /// Empty without the feature `tune`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Tunables {
            $(
                #[cfg(feature = "tune")]
                $field: i32,
            )*
        }

        impl Tunables {
            /// The numbers of a normal build.
            pub const DEFAULT: Tunables = Tunables {
                $(
                    #[cfg(feature = "tune")]
                    $field: $constant,
                )*
            };

            /// Every number that can be tuned, in the order of the options.
            #[cfg(feature = "tune")]
            pub const PARAMETERS: &'static [Parameter] = &[
                $(Parameter {
                    name: $name,
                    default: $default,
                    min: $min,
                    max: $max,
                    step: $step,
                },)*
            ];

            $(
                $(#[$doc])*
                #[cfg(not(feature = "tune"))]
                #[inline]
                pub(super) const fn $field(&self) -> i32 {
                    $constant
                }

                $(#[$doc])*
                #[cfg(feature = "tune")]
                #[inline]
                pub(super) const fn $field(&self) -> i32 {
                    self.$field
                }
            )*

            /// The value of the parameter called `name`, exactly as in
            /// [`Tunables::PARAMETERS`], if there is one.
            #[cfg(feature = "tune")]
            #[must_use]
            pub fn get(&self, name: &str) -> Option<i32> {
                match name {
                    $($name => Some(self.$field),)*
                    _ => None,
                }
            }

            /// Sets the parameter called `name`, exactly as in
            /// [`Tunables::PARAMETERS`], to `value`.
            ///
            /// # Errors
            ///
            /// Returns a message, and changes nothing, if there is no such
            /// parameter or the value is outside its range.
            #[cfg(feature = "tune")]
            pub fn set(&mut self, name: &str, value: i32) -> Result<(), String> {
                match name {
                    $($name => {
                        if !($min..=$max).contains(&value) {
                            return Err(format!(
                                "{name}: expected {} to {}, got {value}", $min, $max
                            ));
                        }
                        self.$field = value;
                    })*
                    _ => return Err(format!("no such parameter: {name}")),
                }
                Ok(())
            }
        }
    };
}

tunables! {
    /// Late move reductions: the plies every late quiet move is reduced by
    /// before its depth and place count, in hundredths.
    LMR_BASE, lmr_base, "LmrBase": 75 in 0..=200, step 10;
    /// Late move reductions: what the product of the logarithms is divided
    /// by, in hundredths. A larger number reduces less.
    LMR_DIVISOR, lmr_divisor, "LmrDivisor": 225 in 120..=450, step 15;
    /// Late move pruning: the moves always searched, in hundredths.
    LMP_BASE, lmp_base, "LmpBase": 300 in 100..=800, step 50;
    /// Late move pruning: the moves searched more for the square of the
    /// depth, in hundredths.
    LMP_FACTOR, lmp_factor, "LmpFactor": 100 in 30..=250, step 12;
    /// Futility pruning of moves: the part of the margin that is the same
    /// at every depth, in centipawns.
    FP_BASE, fp_base, "FpBase": 100 in 0..=300, step 15;
    /// Futility pruning of moves: the margin for every ply of depth, in
    /// centipawns.
    FP_MARGIN, fp_margin, "FpMargin": 100 in 30..=250, step 12;
    /// Pruning by exchange: what a quiet move may lose for every ply of
    /// depth, in the values of the exchange evaluation.
    SEE_QUIET, see_quiet, "SeeQuiet": 50 in 10..=150, step 8;
    /// Pruning by exchange: what a capture or promotion may lose for every
    /// ply of depth.
    SEE_NOISY, see_noisy, "SeeNoisy": 100 in 20..=250, step 12;
    /// Reverse futility pruning: how far above beta the evaluation must be
    /// for every ply of depth, in centipawns. About a pawn for each move the
    /// opponent has to change things with.
    RFP_MARGIN, rfp_margin, "RfpMargin": 100 in 30..=220, step 10;
    /// Reverse futility pruning: how much smaller the margin is when the
    /// side to move stands better than at its move before, in centipawns. A
    /// position on the way up is less likely to fall back below beta.
    RFP_IMPROVING, rfp_improving, "RfpImproving": 50 in 0..=150, step 10;
    /// Null-move pruning: how much shallower the search after passing is at
    /// every depth, in hundredths of a ply.
    NULL_BASE, null_base, "NullBase": 200 in 100..=450, step 25;
    /// Null-move pruning: how much shallower it is for every ply of depth,
    /// in hundredths of a ply.
    NULL_SLOPE, null_slope, "NullSlope": 25 in 5..=60, step 4;
    /// Singular extensions: how far below the table's score every other move
    /// must stay for every ply of depth, in hundredths of a centipawn.
    SINGULAR_MARGIN, singular_margin, "SingularMargin": 200 in 25..=600, step 30;
    /// Aspiration windows: how far the first window of an iteration reaches
    /// on each side of the score before, in centipawns.
    ASPIRATION_WINDOW, aspiration_window, "AspirationWindow": 25 in 5..=100, step 4;
    /// Delta pruning in the quiescence search: how much more than the
    /// material it takes a capture is allowed to be worth, by what it does
    /// to the placing of the pieces, before it is given up as unable to
    /// reach alpha, in centipawns. Two pawns is the customary figure.
    DELTA_MARGIN, delta_margin, "DeltaMargin": 200 in 50..=500, step 25;
    /// The history heuristic: what a cutoff adds for the square of the
    /// depth.
    BONUS_FACTOR, bonus_factor, "BonusFactor": 16 in 4..=64, step 3;
    /// The history heuristic: the largest step a single cutoff makes. Far
    /// less than the largest value a move can have.
    BONUS_MAX, bonus_max, "BonusMax": 1_200 in 300..=4_000, step 150;
}

impl Default for Tunables {
    fn default() -> Tunables {
        Tunables::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A normal build stores and reads nothing.
    #[cfg(not(feature = "tune"))]
    #[test]
    fn without_the_feature_there_is_nothing_to_store() {
        assert_eq!(std::mem::size_of::<Tunables>(), 0);
    }

    /// Whatever the build, the numbers start as the constants.
    #[test]
    fn the_defaults_are_the_constants() {
        let numbers = Tunables::default();
        assert_eq!(numbers.lmr_base(), LMR_BASE);
        assert_eq!(numbers.rfp_margin(), RFP_MARGIN);
        assert_eq!(numbers.bonus_max(), BONUS_MAX);
    }

    #[cfg(feature = "tune")]
    #[test]
    fn every_parameter_is_set_by_its_name_and_no_other_moves() {
        for (index, parameter) in Tunables::PARAMETERS.iter().enumerate() {
            assert_eq!(
                Tunables::DEFAULT.get(parameter.name),
                Some(parameter.default)
            );
            for value in [parameter.min, parameter.max] {
                let mut numbers = Tunables::DEFAULT;
                assert_eq!(numbers.set(parameter.name, value), Ok(()));
                for (other, its) in Tunables::PARAMETERS.iter().enumerate() {
                    let expected = if other == index { value } else { its.default };
                    assert_eq!(numbers.get(its.name), Some(expected), "{}", its.name);
                }
            }
            let mut numbers = Tunables::DEFAULT;
            for value in [parameter.min - 1, parameter.max + 1] {
                assert!(numbers.set(parameter.name, value).is_err());
            }
            assert_eq!(numbers, Tunables::DEFAULT);
        }
        assert_eq!(Tunables::DEFAULT.get("Hash"), None);
        assert!(Tunables::default().set("Hash", 1).is_err());
    }

    /// The methods the search calls read the value that was set, each its
    /// own.
    #[cfg(feature = "tune")]
    #[test]
    fn the_search_reads_what_was_set() {
        let mut numbers = Tunables::DEFAULT;
        for (index, parameter) in Tunables::PARAMETERS.iter().enumerate() {
            let value = parameter.min + 1 + i32::try_from(index).unwrap() % 4;
            numbers.set(parameter.name, value).unwrap();
        }
        let read = [
            numbers.lmr_base(),
            numbers.lmr_divisor(),
            numbers.lmp_base(),
            numbers.lmp_factor(),
            numbers.fp_base(),
            numbers.fp_margin(),
            numbers.see_quiet(),
            numbers.see_noisy(),
            numbers.rfp_margin(),
            numbers.rfp_improving(),
            numbers.null_base(),
            numbers.null_slope(),
            numbers.singular_margin(),
            numbers.aspiration_window(),
            numbers.delta_margin(),
            numbers.bonus_factor(),
            numbers.bonus_max(),
        ];
        let set: Vec<i32> = Tunables::PARAMETERS
            .iter()
            .map(|parameter| numbers.get(parameter.name).unwrap())
            .collect();
        assert_eq!(read.to_vec(), set);
    }
}
