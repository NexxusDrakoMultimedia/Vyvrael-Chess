// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! From the trainer's quantised network to the engine's net file.
//!
//! bullet saves the network of `docs/NNUE.md` (`768 -> hidden x 2 -> 1`)
//! as `quantised.bin`: bare little-endian `i16` values with no header,
//! in the order the training configuration names them,
//!
//! | Values | Part | Stored as |
//! | --- | --- | --- |
//! | `768 * hidden` | the feature weights, the `hidden` weights of feature 0 first | `round(w * QA)` |
//! | `hidden` | the feature biases | `round(b * QA)` |
//! | `2 * hidden` | the output weights, the side to move's half first | `round(w * QB)` |
//! | 1 | the output bias | `round(b * QA * QB)` |
//!
//! then, if that is not a multiple of 64 bytes, the letters `bullet`
//! repeated up to the next one. That is the order and the scaling of the
//! engine's own net file (`vyvrael::eval::nnue`), and bullet's `Chess768`
//! numbers the input features as the engine does, so no value is moved
//! or changed: [`from_quantised`] checks the length and the padding and
//! hands the values to [`Network::from_parts`], which refuses weights
//! that could overflow an accumulator. The hidden width is read from the
//! length, which is different for every width.

use std::fmt;

use vyvrael::eval::nnue::{INPUTS, MAX_HIDDEN, NetError, Network};

/// What bullet pads its file to a multiple of, in bytes.
pub const PAD_TO: usize = 64;

/// The letters bullet pads with, repeated.
pub const PADDING: [u8; 6] = *b"bullet";

/// The values of a network of width `hidden`.
const fn values(hidden: usize) -> usize {
    INPUTS * hidden + hidden + 2 * hidden + 1
}

/// The length in bytes of bullet's quantised file for a network of width
/// `hidden`: two bytes a value, padded to a multiple of [`PAD_TO`].
#[must_use]
pub const fn quantised_len(hidden: usize) -> usize {
    (2 * values(hidden)).next_multiple_of(PAD_TO)
}

/// The width of the network whose quantised file is `len` bytes long, if
/// there is one from 1 to [`MAX_HIDDEN`]. A width adds 1,542 bytes and
/// the padding is under 64, so no two widths share a length.
#[must_use]
pub fn hidden_of(len: usize) -> Option<usize> {
    (1..=MAX_HIDDEN).find(|&hidden| quantised_len(hidden) == len)
}

/// Why a quantised file was not exported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportError {
    /// No width from 1 to [`MAX_HIDDEN`] gives a file of this length.
    WrongLength(usize),
    /// The bytes after the values are not bullet's padding: the offset of
    /// the first that differs.
    WrongPadding(usize),
    /// The engine refuses the network: why.
    Refused(NetError),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportError::WrongLength(len) => write!(
                f,
                "{len} bytes is not the length of a quantised network of 768 inputs and 1 to \
                 {MAX_HIDDEN} hidden units"
            ),
            ExportError::WrongPadding(offset) => write!(
                f,
                "byte {offset} is not the trainer's padding, so this is not such a network"
            ),
            ExportError::Refused(problem) => write!(f, "the engine refuses it: {problem}"),
        }
    }
}

impl std::error::Error for ExportError {}

/// Reads bullet's quantised file into the engine's network.
///
/// # Errors
///
/// [`ExportError::WrongLength`] if the length is that of no network,
/// [`ExportError::WrongPadding`] if what follows the values is not the
/// padding, [`ExportError::Refused`] if the engine refuses the values.
pub fn from_quantised(bytes: &[u8]) -> Result<Network, ExportError> {
    let hidden = hidden_of(bytes.len()).ok_or(ExportError::WrongLength(bytes.len()))?;
    let (payload, padding) = bytes.split_at(2 * values(hidden));
    if let Some(wrong) = padding
        .iter()
        .enumerate()
        .position(|(index, &byte)| byte != PADDING[index % PADDING.len()])
    {
        return Err(ExportError::WrongPadding(payload.len() + wrong));
    }
    let mut numbers = payload
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes(*pair));
    let mut take = |count: usize| -> Vec<i16> { numbers.by_ref().take(count).collect() };
    let feature_weights = take(INPUTS * hidden);
    let feature_biases = take(hidden);
    let output_weights = take(2 * hidden);
    let output_bias = take(1)[0];
    Network::from_parts(
        hidden,
        feature_weights,
        feature_biases,
        output_weights,
        output_bias,
    )
    .map_err(ExportError::Refused)
}

/// The quantised file bullet would save for `net`: the reverse of
/// [`from_quantised`], for tests and for comparing with a file.
#[must_use]
pub fn to_quantised(net: &Network) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(quantised_len(net.hidden()));
    let numbers = (net.feature_weights().iter().copied())
        .chain(net.feature_biases().iter().copied())
        .chain(net.output_weights().iter().copied())
        .chain(std::iter::once(net.output_bias()));
    for number in numbers {
        bytes.extend_from_slice(&number.to_le_bytes());
    }
    let mut letters = PADDING.iter().cycle();
    while bytes.len() % PAD_TO != 0 {
        bytes.push(*letters.next().expect("a cycle does not end"));
    }
    bytes
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use vyvrael::rng::{DEFAULT_SEED, Rng};

    /// A test's generator: stream `2^32 + case` of the default seed, as
    /// the engine's own test fixtures take theirs. The cases here start
    /// at 100, above the engine's.
    pub(crate) fn test_stream(case: u64) -> Rng {
        Rng::stream(DEFAULT_SEED, (1 << 32) + case)
    }

    #[test]
    fn the_length_names_the_width() {
        // The first net, 128 wide: 98,689 values, 197,378 bytes, padded.
        assert_eq!(quantised_len(128), 197_440);
        assert_eq!(hidden_of(197_440), Some(128));
        // A width of 21 needs no padding: 16,192 values, 32,384 bytes.
        assert_eq!(quantised_len(21), 32_384);
        assert_eq!(2 * values(21), 32_384);
        for hidden in 1..=MAX_HIDDEN {
            assert_eq!(hidden_of(quantised_len(hidden)), Some(hidden));
            assert_eq!(quantised_len(hidden) % PAD_TO, 0);
            if hidden > 1 {
                assert!(quantised_len(hidden) > quantised_len(hidden - 1));
            }
        }
        for len in [0, 1, 64, 197_439, 197_441, 197_504] {
            assert_eq!(hidden_of(len), None, "{len}");
        }
        assert_eq!(hidden_of(quantised_len(MAX_HIDDEN + 1)), None);
    }

    /// Written as bullet writes it and read back, a network is itself,
    /// with padding and without.
    #[test]
    fn a_quantised_file_read_back_is_the_network() {
        for (case, hidden) in [(100, 1), (101, 16), (102, 21), (103, 128)] {
            let net = Network::random(hidden, &mut test_stream(case));
            let bytes = to_quantised(&net);
            assert_eq!(bytes.len(), quantised_len(hidden));
            assert_eq!(from_quantised(&bytes), Ok(net), "{hidden}");
        }
        // The padding is the letters of `bullet`, from the first.
        let bytes = to_quantised(&Network::random(1, &mut test_stream(100)));
        assert_eq!(bytes.len(), 1600);
        assert_eq!(&bytes[1544..1556], b"bulletbullet");
        assert_eq!(&bytes[1596..], b"etbu");
    }

    #[test]
    fn what_is_not_a_quantised_network_is_refused() {
        let net = Network::random(16, &mut test_stream(101));
        let bytes = to_quantised(&net);
        assert_eq!(
            from_quantised(&bytes[..bytes.len() - 1]),
            Err(ExportError::WrongLength(bytes.len() - 1))
        );
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(
            from_quantised(&longer),
            Err(ExportError::WrongLength(bytes.len() + 1))
        );
        assert_eq!(from_quantised(&[]), Err(ExportError::WrongLength(0)));
        // A net file of the engine's is not one: it has a header.
        let file = net.to_bytes();
        assert!(matches!(
            from_quantised(&file),
            Err(ExportError::WrongLength(_))
        ));
        // One padding byte changed, the first and the last.
        let payload = 2 * values(16);
        assert!(payload < bytes.len());
        for offset in [payload, bytes.len() - 1] {
            let mut wrong = bytes.clone();
            wrong[offset] ^= 1;
            assert_eq!(
                from_quantised(&wrong),
                Err(ExportError::WrongPadding(offset))
            );
        }
        // Weights that could overflow an accumulator are the engine's to
        // refuse.
        let mut heavy = bytes.clone();
        for pair in heavy[..2 * INPUTS * 16].as_chunks_mut::<2>().0 {
            *pair = i16::MAX.to_le_bytes();
        }
        assert!(matches!(
            from_quantised(&heavy),
            Err(ExportError::Refused(NetError::AccumulatorOverflow { .. }))
        ));
        assert_eq!(
            ExportError::WrongLength(7).to_string(),
            "7 bytes is not the length of a quantised network of 768 inputs and 1 to 2048 hidden \
             units"
        );
        assert_eq!(
            ExportError::WrongPadding(9).to_string(),
            "byte 9 is not the trainer's padding, so this is not such a network"
        );
    }
}
