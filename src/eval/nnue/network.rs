// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The parameters of the network: `768 -> hidden (x2 perspectives) -> 1`.

use super::accumulator::MAX_PIECES;
use super::format::NetError;
use crate::rng::Rng;

/// Input features of one perspective: piece colour x piece kind x square
/// (2 x 6 x 64).
pub const INPUTS: usize = 768;

/// The largest hidden layer a net file may have.
pub const MAX_HIDDEN: usize = 2048;

/// Quantisation of the feature layer: a real weight `w` is stored as
/// `round(w * QA)`, and the activation clips to `0..=QA`.
pub const QA: i32 = 255;

/// Quantisation of the output weights: `round(w * QB)`.
pub const QB: i32 = 64;

/// What the network's output is multiplied by to give centipawns.
pub const SCALE: i32 = 400;

/// A quantised network, as read from a net file.
///
/// The sizes of the four parts always agree with [`Network::hidden`];
/// [`Network::from_parts`] is the only way to make one, and checks them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    hidden: usize,
    feature_weights: Vec<i16>,
    feature_biases: Vec<i16>,
    output_weights: Vec<i16>,
    output_bias: i16,
}

impl Network {
    /// Builds a network from its four parts.
    ///
    /// `feature_weights` holds `INPUTS` rows of `hidden` weights, one row
    /// per input feature; `feature_biases` holds `hidden` values;
    /// `output_weights` holds `2 * hidden` values, the side to move's half
    /// first.
    ///
    /// # Errors
    ///
    /// [`NetError::HiddenOutOfRange`] if `hidden` is zero or above
    /// [`MAX_HIDDEN`], [`NetError::WrongPartLength`] if a part has the
    /// wrong number of values, [`NetError::AccumulatorOverflow`] if a
    /// hidden unit's sum could leave the range of an `i16`: its bias and
    /// its [`MAX_PIECES`] largest weights, as magnitudes, must add up to
    /// at most 32,767.
    pub fn from_parts(
        hidden: usize,
        feature_weights: Vec<i16>,
        feature_biases: Vec<i16>,
        output_weights: Vec<i16>,
        output_bias: i16,
    ) -> Result<Self, NetError> {
        if hidden == 0 || hidden > MAX_HIDDEN {
            return Err(NetError::HiddenOutOfRange(hidden as u64));
        }
        let parts = [
            ("feature weights", feature_weights.len(), INPUTS * hidden),
            ("feature biases", feature_biases.len(), hidden),
            ("output weights", output_weights.len(), 2 * hidden),
        ];
        for (part, found, expected) in parts {
            if found != expected {
                return Err(NetError::WrongPartLength {
                    part,
                    expected,
                    found,
                });
            }
        }
        let mut magnitudes = vec![0_u32; INPUTS];
        for unit in 0..hidden {
            for (feature, magnitude) in magnitudes.iter_mut().enumerate() {
                *magnitude = u32::from(feature_weights[feature * hidden + unit].unsigned_abs());
            }
            magnitudes.sort_unstable_by(|a, b| b.cmp(a));
            let largest: u32 = magnitudes[..MAX_PIECES].iter().sum();
            let bound = largest + u32::from(feature_biases[unit].unsigned_abs());
            if bound > u32::from(i16::MAX.unsigned_abs()) {
                return Err(NetError::AccumulatorOverflow { unit, bound });
            }
        }
        Ok(Self {
            hidden,
            feature_weights,
            feature_biases,
            output_weights,
            output_bias,
        })
    }

    /// A network of small random weights drawn from `rng`, for tests and
    /// speed measurements. It is well-formed and plays nonsense.
    ///
    /// # Panics
    ///
    /// Panics if `hidden` is zero or above [`MAX_HIDDEN`].
    #[must_use]
    pub fn random(hidden: usize, rng: &mut Rng) -> Self {
        let mut draw = |count: usize, bound: i16| -> Vec<i16> {
            (0..count).map(|_| between(rng, bound)).collect()
        };
        let feature_weights = draw(INPUTS * hidden, 32);
        let feature_biases = draw(hidden, 64);
        let output_weights = draw(2 * hidden, 64);
        let output_bias = between(rng, 512);
        Self::from_parts(
            hidden,
            feature_weights,
            feature_biases,
            output_weights,
            output_bias,
        )
        .expect("the parts are sized from `hidden`")
    }

    /// The width of the hidden layer, per perspective.
    #[must_use]
    pub const fn hidden(&self) -> usize {
        self.hidden
    }

    /// The feature layer's weights: `INPUTS` rows of `hidden` values.
    #[must_use]
    pub fn feature_weights(&self) -> &[i16] {
        &self.feature_weights
    }

    /// The feature layer's biases: `hidden` values.
    #[must_use]
    pub fn feature_biases(&self) -> &[i16] {
        &self.feature_biases
    }

    /// The output weights: `2 * hidden` values, the side to move's half
    /// first.
    #[must_use]
    pub fn output_weights(&self) -> &[i16] {
        &self.output_weights
    }

    /// The output bias.
    #[must_use]
    pub const fn output_bias(&self) -> i16 {
        self.output_bias
    }
}

/// A uniform draw from `-bound..=bound`.
fn between(rng: &mut Rng, bound: i16) -> i16 {
    let span = 2 * u64::from(bound.unsigned_abs()) + 1;
    let offset = i64::try_from(rng.next_below(span)).expect("the span fits");
    i16::try_from(offset - i64::from(bound)).expect("within the bound")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::test_stream;

    #[test]
    fn from_parts_checks_every_size() {
        let net = Network::random(4, &mut test_stream(0));
        let parts = |hidden: usize, fw: usize, fb: usize, ow: usize| {
            Network::from_parts(hidden, vec![0; fw], vec![0; fb], vec![0; ow], 0)
        };
        assert!(parts(4, INPUTS * 4, 4, 8).is_ok());
        assert_eq!(parts(0, 0, 0, 0), Err(NetError::HiddenOutOfRange(0)));
        assert_eq!(
            parts(MAX_HIDDEN + 1, 0, 0, 0),
            Err(NetError::HiddenOutOfRange(MAX_HIDDEN as u64 + 1))
        );
        for (fw, fb, ow, part) in [
            (INPUTS * 4 - 1, 4, 8, "feature weights"),
            (INPUTS * 4, 5, 8, "feature biases"),
            (INPUTS * 4, 4, 4, "output weights"),
        ] {
            let error = parts(4, fw, fb, ow).unwrap_err();
            assert!(
                matches!(error, NetError::WrongPartLength { part: p, .. } if p == part),
                "{error}"
            );
        }
        assert_eq!(net.hidden(), 4);
        assert_eq!(net.feature_weights().len(), INPUTS * 4);
        assert_eq!(net.feature_biases().len(), 4);
        assert_eq!(net.output_weights().len(), 8);
    }

    /// The bias and the 32 largest weights of a unit may reach 32,767 and
    /// no more, whatever their signs.
    #[test]
    fn a_net_whose_sums_could_overflow_is_refused() {
        let with = |weight: i16, bias: i16| {
            let mut weights = vec![0_i16; INPUTS * 2];
            // Unit 1 gets 32 large weights, spread over the features.
            for feature in (0..INPUTS).step_by(24) {
                weights[feature * 2 + 1] = weight;
            }
            Network::from_parts(2, weights, vec![0, bias], vec![0; 4], 0)
        };
        assert_eq!(INPUTS / 24, MAX_PIECES);
        assert!(with(1023, 31).is_ok());
        assert!(with(-1023, -31).is_ok());
        for (weight, bias) in [(1023_i16, 32_i16), (-1023, 32), (1023, -32), (-1024, 0)] {
            let bound = 32 * u32::from(weight.unsigned_abs()) + u32::from(bias.unsigned_abs());
            assert_eq!(
                with(weight, bias),
                Err(NetError::AccumulatorOverflow { unit: 1, bound })
            );
        }
    }

    #[test]
    fn random_nets_are_reproducible_and_bounded() {
        let net = Network::random(8, &mut test_stream(1));
        assert_eq!(net, Network::random(8, &mut test_stream(1)));
        assert_ne!(net, Network::random(8, &mut test_stream(2)));
        assert!(net.feature_weights().iter().all(|w| w.abs() <= 32));
        assert!(net.feature_biases().iter().all(|b| b.abs() <= 64));
        assert!(net.output_weights().iter().all(|w| w.abs() <= 64));
        assert!(net.output_bias().abs() <= 512);
        // Both ends of the range are reached, so `between` is not off by one.
        assert!(net.feature_weights().contains(&32));
        assert!(net.feature_weights().contains(&-32));
    }
}
