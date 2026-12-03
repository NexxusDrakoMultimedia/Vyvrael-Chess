// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Neural evaluation (NNUE): a small network that scores a position.
//!
//! So far this holds the network's parameters ([`Network`]), the file
//! format they are stored in ([`Network::from_bytes`],
//! [`Network::to_bytes`]), the input features ([`feature_index`]) and the
//! hidden layer's sums for a position ([`Accumulator`]) and the output
//! layer that turns them into a score ([`evaluate`]), and [`Nnue`], which
//! puts them together as an [`Evaluator`](crate::eval::Evaluator). The
//! engine does not use a network yet.
//!
//! See `docs/NNUE.md` for the architecture and the file format.

mod accumulator;
mod evaluator;
mod format;
mod inference;
mod network;

pub use accumulator::{Accumulator, MAX_PIECES, feature_index};
pub use evaluator::Nnue;
pub use format::{FORMAT_VERSION, HEADER_LEN, MAGIC, NetError};
pub use inference::{MAX_EVAL, evaluate};
pub use network::{INPUTS, MAX_HIDDEN, Network, QA, QB, SCALE};
