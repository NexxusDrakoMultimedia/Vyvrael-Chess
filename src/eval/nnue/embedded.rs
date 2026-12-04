// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The network that comes with the engine.
//!
//! The net file `vyvrael-40.nnue` beside this source file is compiled into
//! the binary, so the engine plays with a network without any file on
//! disk. `docs/nets/vyvrael-40.manifest.txt` says how it was made and
//! gives its checksums.

use std::sync::{Arc, OnceLock};

use super::evaluator::Nnue;
use super::network::Network;

/// The name of the embedded network: the trainer's net and its
/// superbatch, as in its manifest.
pub const EMBEDDED_NAME: &str = "vyvrael-40";

/// The embedded net file, byte for byte.
pub const EMBEDDED_BYTES: &[u8] = include_bytes!("vyvrael-40.nnue");

/// The network that comes with the engine, as an evaluator. It is read
/// from [`EMBEDDED_BYTES`] the first time it is asked for, and shared
/// from then on.
///
/// # Panics
///
/// Panics if the embedded file is not a net file the engine reads. A test
/// reads it, so a build that passes its tests does not panic here.
#[must_use]
pub fn embedded() -> Arc<Nnue> {
    static NET: OnceLock<Arc<Nnue>> = OnceLock::new();
    Arc::clone(NET.get_or_init(|| {
        let net = Network::from_bytes(EMBEDDED_BYTES).expect("the embedded net file is valid");
        Arc::new(Nnue::new(net))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Position;
    use crate::eval::testing::POSITIONS;
    use crate::eval::{Evaluator, HandCrafted};

    /// The file is the one of the manifest: its length, its hidden width
    /// and the payload's checksum in its header.
    #[test]
    fn the_embedded_file_is_the_net_of_the_manifest() {
        assert_eq!(EMBEDDED_BYTES.len(), 197_422);
        assert_eq!(
            u64::from_le_bytes(EMBEDDED_BYTES[36..44].try_into().unwrap()),
            0x21d9_9f37_39c0_438a
        );
        let net = embedded();
        assert_eq!(net.network().hidden(), 128);
        assert_eq!(net.network().to_bytes(), EMBEDDED_BYTES);
    }

    /// Pinned scores, as `vyvrael eval` printed them when the net was
    /// accepted: they change only if the file or the inference does.
    #[test]
    fn the_embedded_network_scores_as_recorded() {
        let net = embedded();
        for (fen, score) in [
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                26,
            ),
            (
                "rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                1127,
            ),
            (
                "rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1",
                -1066,
            ),
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNB1KBNR w KQkq - 0 1",
                -1066,
            ),
            ("8/8/8/4k3/8/8/4P3/4K3 w - - 0 1", 100),
            ("4k3/8/8/8/8/8/8/4KR2 w - - 0 1", 670),
        ] {
            let pos = Position::from_fen(fen).unwrap();
            assert_eq!(net.evaluate(&pos), score, "{fen}");
        }
    }

    #[test]
    fn the_embedded_network_is_shared() {
        assert!(Arc::ptr_eq(&embedded(), &embedded()));
    }

    /// Since the first net was accepted (2026-12-05) the default evaluator
    /// is the embedded network, not the hand-crafted evaluation.
    #[test]
    fn the_default_evaluator_is_the_embedded_network() {
        let evaluator = crate::eval::default_evaluator();
        let net = embedded();
        assert_eq!(evaluator.name(), "nnue");
        assert_eq!(evaluator.network(), Some(net.network()));
        let mut differs = false;
        for position in POSITIONS {
            let pos = Position::from_fen(position).unwrap();
            assert_eq!(evaluator.evaluate(&pos), net.evaluate(&pos), "{position}");
            differs |= evaluator.evaluate(&pos) != HandCrafted.evaluate(&pos);
        }
        assert!(differs);
    }
}
