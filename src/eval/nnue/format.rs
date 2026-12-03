// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The net file format: a 44-byte header, then the weights.
//!
//! Every number is little-endian. The header is
//!
//! | Offset | Size | Field |
//! | --- | --- | --- |
//! | 0 | 8 | magic, `VYVNNUE\0` |
//! | 8 | 4 | format version (`u32`), 1 |
//! | 12 | 4 | input features (`u32`), 768 |
//! | 16 | 4 | hidden width (`u32`), 1 to 2048 |
//! | 20 | 4 | activation (`u32`), 1 = SCReLU |
//! | 24 | 4 | `QA` (`u32`), 255 |
//! | 28 | 4 | `QB` (`u32`), 64 |
//! | 32 | 4 | `SCALE` (`u32`), 400 |
//! | 36 | 8 | FNV-1a 64 checksum of the payload (`u64`) |
//!
//! and the payload is `i16` values in this order: the feature weights
//! (768 rows of `hidden`), the feature biases (`hidden`), the output
//! weights (`2 * hidden`, the side to move's half first) and the output
//! bias. A file has exactly that length: nothing may follow.

use std::fmt;

use super::network::{INPUTS, MAX_HIDDEN, Network, QA, QB, SCALE};

/// The first eight bytes of every net file.
pub const MAGIC: [u8; 8] = *b"VYVNNUE\0";

/// The format version this build reads and writes.
pub const FORMAT_VERSION: u32 = 1;

/// The length of the header in bytes.
pub const HEADER_LEN: usize = 44;

/// The activation code for SCReLU, `clamp(x, 0, QA)^2`.
const SCRELU: u32 = 1;

/// Why a net was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetError {
    /// The file is shorter than the header.
    TooShort(usize),
    /// The file does not start with [`MAGIC`]: it is not a net file.
    BadMagic,
    /// The format version is not [`FORMAT_VERSION`].
    UnsupportedVersion(u32),
    /// The number of input features is not 768.
    UnsupportedInputs(u32),
    /// The hidden width is zero or above the largest allowed.
    HiddenOutOfRange(u64),
    /// The activation is not SCReLU.
    UnsupportedActivation(u32),
    /// The quantisation is not the one this build computes with.
    WrongQuantisation {
        /// The file's `QA`.
        qa: u32,
        /// The file's `QB`.
        qb: u32,
        /// The file's `SCALE`.
        scale: u32,
    },
    /// The file's length does not match its header.
    WrongLength {
        /// The length the header implies, in bytes.
        expected: usize,
        /// The length of the file, in bytes.
        found: usize,
    },
    /// The payload does not match the checksum: the file is damaged.
    ChecksumMismatch {
        /// The checksum in the header.
        stored: u64,
        /// The checksum of the payload as read.
        computed: u64,
    },
    /// A hidden unit's sum could leave the range of an `i16`.
    AccumulatorOverflow {
        /// The hidden unit.
        unit: usize,
        /// Its bias plus its 32 largest weights, as magnitudes.
        bound: u32,
    },
    /// A part given to [`Network::from_parts`] has the wrong size.
    WrongPartLength {
        /// Which part.
        part: &'static str,
        /// The number of values it must have.
        expected: usize,
        /// The number of values it has.
        found: usize,
    },
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort(found) => write!(
                f,
                "{found} bytes is too short for a net file (the header is {HEADER_LEN})"
            ),
            Self::BadMagic => write!(f, "not a Vyvrael net file (wrong magic)"),
            Self::UnsupportedVersion(version) => write!(
                f,
                "net format version {version} is not supported (expected {FORMAT_VERSION})"
            ),
            Self::UnsupportedInputs(inputs) => {
                write!(f, "{inputs} input features (expected {INPUTS})")
            }
            Self::HiddenOutOfRange(hidden) => {
                write!(f, "hidden width {hidden} is outside 1 to {MAX_HIDDEN}")
            }
            Self::UnsupportedActivation(code) => {
                write!(f, "activation {code} is not supported (expected {SCRELU})")
            }
            Self::WrongQuantisation { qa, qb, scale } => write!(
                f,
                "quantisation QA {qa}, QB {qb}, scale {scale} (expected {QA}, {QB}, {SCALE})"
            ),
            Self::WrongLength { expected, found } => {
                write!(f, "the file is {found} bytes, its header says {expected}")
            }
            Self::ChecksumMismatch { stored, computed } => write!(
                f,
                "checksum {computed:016x} does not match the header's {stored:016x}"
            ),
            Self::AccumulatorOverflow { unit, bound } => write!(
                f,
                "hidden unit {unit} could reach {bound}, above {}",
                i16::MAX
            ),
            Self::WrongPartLength {
                part,
                expected,
                found,
            } => write!(f, "{found} {part} (expected {expected})"),
        }
    }
}

impl std::error::Error for NetError {}

/// The FNV-1a 64-bit hash of `bytes`: enough to notice a damaged file,
/// and simple enough for any tool to compute.
const fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut index = 0;
    while index < bytes.len() {
        hash ^= bytes[index] as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        index += 1;
    }
    hash
}

/// The number of payload bytes of a net with `hidden` hidden units.
pub(super) const fn payload_len(hidden: usize) -> usize {
    2 * (INPUTS * hidden + hidden + 2 * hidden + 1)
}

/// Reads the `u32` at `offset`. The caller has checked the length.
fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    let mut field = [0; 4];
    field.copy_from_slice(&bytes[offset..offset + 4]);
    u32::from_le_bytes(field)
}

impl Network {
    /// Writes the network as a net file.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut payload = Vec::with_capacity(payload_len(self.hidden()));
        let values = (self.feature_weights().iter().copied())
            .chain(self.feature_biases().iter().copied())
            .chain(self.output_weights().iter().copied())
            .chain(std::iter::once(self.output_bias()));
        for value in values {
            payload.extend_from_slice(&value.to_le_bytes());
        }
        let header = [
            FORMAT_VERSION,
            INPUTS as u32,
            u32::try_from(self.hidden()).expect("at most MAX_HIDDEN"),
            SCRELU,
            QA.unsigned_abs(),
            QB.unsigned_abs(),
            SCALE.unsigned_abs(),
        ];
        let mut bytes = Vec::with_capacity(HEADER_LEN + payload.len());
        bytes.extend_from_slice(&MAGIC);
        for field in header {
            bytes.extend_from_slice(&field.to_le_bytes());
        }
        bytes.extend_from_slice(&fnv1a(&payload).to_le_bytes());
        bytes.extend_from_slice(&payload);
        bytes
    }

    /// Reads a net file, checking everything the header promises.
    ///
    /// # Errors
    ///
    /// A [`NetError`] naming the first thing that is wrong: the length,
    /// the magic, the version, a size, the activation, the quantisation,
    /// the checksum, or weights large enough to overflow an accumulator.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, NetError> {
        if bytes.len() < HEADER_LEN {
            return Err(NetError::TooShort(bytes.len()));
        }
        if bytes[..8] != MAGIC {
            return Err(NetError::BadMagic);
        }
        let version = u32_at(bytes, 8);
        if version != FORMAT_VERSION {
            return Err(NetError::UnsupportedVersion(version));
        }
        let inputs = u32_at(bytes, 12);
        if inputs as usize != INPUTS {
            return Err(NetError::UnsupportedInputs(inputs));
        }
        let hidden = u32_at(bytes, 16) as usize;
        if hidden == 0 || hidden > MAX_HIDDEN {
            return Err(NetError::HiddenOutOfRange(hidden as u64));
        }
        let activation = u32_at(bytes, 20);
        if activation != SCRELU {
            return Err(NetError::UnsupportedActivation(activation));
        }
        let (qa, qb, scale) = (u32_at(bytes, 24), u32_at(bytes, 28), u32_at(bytes, 32));
        if (qa, qb, scale) != (QA.unsigned_abs(), QB.unsigned_abs(), SCALE.unsigned_abs()) {
            return Err(NetError::WrongQuantisation { qa, qb, scale });
        }
        let expected = HEADER_LEN + payload_len(hidden);
        if bytes.len() != expected {
            return Err(NetError::WrongLength {
                expected,
                found: bytes.len(),
            });
        }
        let mut stored = [0; 8];
        stored.copy_from_slice(&bytes[36..HEADER_LEN]);
        let stored = u64::from_le_bytes(stored);
        let payload = &bytes[HEADER_LEN..];
        let computed = fnv1a(payload);
        if stored != computed {
            return Err(NetError::ChecksumMismatch { stored, computed });
        }
        let (pairs, _) = payload.as_chunks::<2>();
        let mut values = pairs.iter().map(|pair| i16::from_le_bytes(*pair));
        let mut take = |count: usize| -> Vec<i16> { values.by_ref().take(count).collect() };
        let feature_weights = take(INPUTS * hidden);
        let feature_biases = take(hidden);
        let output_weights = take(2 * hidden);
        let output_bias = take(1)[0];
        Self::from_parts(
            hidden,
            feature_weights,
            feature_biases,
            output_weights,
            output_bias,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::test_stream;

    fn sample() -> Network {
        Network::random(8, &mut test_stream(0))
    }

    /// Writes `value` at `offset` and makes nothing else wrong.
    fn with_field(offset: usize, value: u32) -> Vec<u8> {
        let mut bytes = sample().to_bytes();
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        bytes
    }

    #[test]
    fn fnv1a_matches_the_published_values() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn a_net_survives_the_round_trip() {
        for (case, hidden) in [1, 8, 128].into_iter().enumerate() {
            let net = Network::random(hidden, &mut test_stream(case as u64));
            let bytes = net.to_bytes();
            assert_eq!(bytes.len(), HEADER_LEN + payload_len(hidden));
            assert_eq!(Network::from_bytes(&bytes), Ok(net));
        }
    }

    /// A golden value: the generator, the draw and the layout give the
    /// same file on every platform.
    #[test]
    fn the_test_net_is_the_same_everywhere() {
        let bytes = sample().to_bytes();
        let mut stored = [0; 8];
        stored.copy_from_slice(&bytes[36..HEADER_LEN]);
        assert_eq!(u64::from_le_bytes(stored), 0xc7b8_783b_fa66_7dcf);
        assert_eq!(fnv1a(&bytes), 0xf9a9_f159_b051_4221);
    }

    #[test]
    fn the_layout_is_the_documented_one() {
        let net = sample();
        let bytes = net.to_bytes();
        assert_eq!(&bytes[..8], b"VYVNNUE\0");
        let fields: Vec<u32> = (8..36).step_by(4).map(|at| u32_at(&bytes, at)).collect();
        assert_eq!(fields, [1, 768, 8, 1, 255, 64, 400]);
        let first = net.feature_weights()[0].to_le_bytes();
        assert_eq!(bytes[HEADER_LEN..HEADER_LEN + 2], first);
        let last = net.output_bias().to_le_bytes();
        assert_eq!(bytes[bytes.len() - 2..], last);
        // 128 hidden units: the size of the first net, about 200 KB.
        assert_eq!(HEADER_LEN + payload_len(128), 197_422);
    }

    #[test]
    fn a_bad_header_is_refused_with_its_reason() {
        let good = sample().to_bytes();
        assert_eq!(Network::from_bytes(&[]), Err(NetError::TooShort(0)));
        assert_eq!(
            Network::from_bytes(&good[..HEADER_LEN - 1]),
            Err(NetError::TooShort(HEADER_LEN - 1))
        );
        let mut magic = good.clone();
        magic[0] = b'X';
        assert_eq!(Network::from_bytes(&magic), Err(NetError::BadMagic));
        let refused = |offset, value| Network::from_bytes(&with_field(offset, value)).unwrap_err();
        assert_eq!(refused(8, 2), NetError::UnsupportedVersion(2));
        assert_eq!(refused(12, 769), NetError::UnsupportedInputs(769));
        assert_eq!(refused(16, 0), NetError::HiddenOutOfRange(0));
        assert_eq!(refused(16, 2049), NetError::HiddenOutOfRange(2049));
        assert_eq!(refused(20, 0), NetError::UnsupportedActivation(0));
        for (offset, qa, qb, scale) in [(24, 181, 64, 400), (28, 255, 32, 400), (32, 255, 64, 1)] {
            let value = [qa, qb, scale][(offset - 24) / 4];
            assert_eq!(
                refused(offset, value),
                NetError::WrongQuantisation { qa, qb, scale }
            );
        }
    }

    #[test]
    fn a_wrong_length_is_refused() {
        let good = sample().to_bytes();
        let wrong = |found| NetError::WrongLength {
            expected: good.len(),
            found,
        };
        let mut long = good.clone();
        long.push(0);
        assert_eq!(Network::from_bytes(&long), Err(wrong(good.len() + 1)));
        let short = &good[..good.len() - 1];
        assert_eq!(Network::from_bytes(short), Err(wrong(good.len() - 1)));
        // A header naming another width does not match the payload either.
        assert!(matches!(
            Network::from_bytes(&with_field(16, 9)),
            Err(NetError::WrongLength { .. })
        ));
    }

    #[test]
    fn any_damaged_payload_byte_is_noticed() {
        let good = sample().to_bytes();
        for index in (HEADER_LEN..good.len()).step_by(97) {
            let mut damaged = good.clone();
            damaged[index] ^= 0x10;
            assert!(
                matches!(
                    Network::from_bytes(&damaged),
                    Err(NetError::ChecksumMismatch { .. })
                ),
                "byte {index}"
            );
        }
        let mut checksum = good.clone();
        checksum[36] ^= 1;
        assert!(matches!(
            Network::from_bytes(&checksum),
            Err(NetError::ChecksumMismatch { .. })
        ));
    }

    #[test]
    fn every_error_says_what_is_wrong() {
        let error = Network::from_bytes(&with_field(16, 4096)).unwrap_err();
        assert_eq!(error.to_string(), "hidden width 4096 is outside 1 to 2048");
        let error = Network::from_bytes(b"not a net").unwrap_err();
        assert!(error.to_string().contains("too short"), "{error}");
        // Every message, word for word, with a different number in each
        // field so that two fields swapped would show.
        let messages = [
            (
                NetError::TooShort(9),
                "9 bytes is too short for a net file (the header is 44)",
            ),
            (NetError::BadMagic, "not a Vyvrael net file (wrong magic)"),
            (
                NetError::UnsupportedVersion(7),
                "net format version 7 is not supported (expected 1)",
            ),
            (
                NetError::UnsupportedInputs(40_960),
                "40960 input features (expected 768)",
            ),
            (
                NetError::HiddenOutOfRange(0),
                "hidden width 0 is outside 1 to 2048",
            ),
            (
                NetError::UnsupportedActivation(2),
                "activation 2 is not supported (expected 1)",
            ),
            (
                NetError::WrongQuantisation {
                    qa: 181,
                    qb: 32,
                    scale: 300,
                },
                "quantisation QA 181, QB 32, scale 300 (expected 255, 64, 400)",
            ),
            (
                NetError::WrongLength {
                    expected: 100,
                    found: 90,
                },
                "the file is 90 bytes, its header says 100",
            ),
            (
                NetError::ChecksumMismatch {
                    stored: 0x1,
                    computed: 0xab,
                },
                "checksum 00000000000000ab does not match the header's 0000000000000001",
            ),
            (
                NetError::AccumulatorOverflow {
                    unit: 3,
                    bound: 40_000,
                },
                "hidden unit 3 could reach 40000, above 32767",
            ),
            (
                NetError::WrongPartLength {
                    part: "feature biases",
                    expected: 8,
                    found: 7,
                },
                "7 feature biases (expected 8)",
            ),
        ];
        for (error, text) in messages {
            assert_eq!(error.to_string(), text);
        }
    }
}
