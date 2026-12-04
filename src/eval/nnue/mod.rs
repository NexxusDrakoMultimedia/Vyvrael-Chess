// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Neural evaluation (NNUE): a small network that scores a position.
//!
//! So far this holds the network's parameters ([`Network`]), the file
//! format they are stored in ([`Network::from_bytes`],
//! [`Network::to_bytes`], [`Network::from_file`]), the input features
//! ([`feature_index`]), the hidden layer's sums for a position
//! ([`Accumulator`]), the output layer that turns them into a score
//! ([`evaluate`]), and [`Nnue`], which puts them together as an
//! [`Evaluator`](crate::eval::Evaluator). The UCI options `UseNNUE` and
//! `EvalFile` choose it. One network comes with the engine, compiled into
//! it ([`embedded`]): the search plays with it unless `EvalFile` names
//! another or `UseNNUE` is off.
//!
//! See `docs/NNUE.md` for the architecture and the file format.

mod accumulator;
mod embedded;
mod evaluator;
mod file;
mod format;
mod inference;
mod network;
#[cfg(test)]
pub(crate) mod testing;

pub use accumulator::{Accumulator, MAX_PIECES, feature_index};
pub use embedded::{EMBEDDED_BYTES, EMBEDDED_NAME, embedded};
pub use evaluator::Nnue;
pub use file::{LoadError, MAX_FILE_LEN};
pub use format::{FORMAT_VERSION, HEADER_LEN, MAGIC, NetError};
pub use inference::{MAX_EVAL, evaluate};
pub use network::{INPUTS, MAX_HIDDEN, Network, QA, QB, SCALE};
