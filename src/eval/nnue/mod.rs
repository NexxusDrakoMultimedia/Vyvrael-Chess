// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Neural evaluation (NNUE): a small network that scores a position.
//!
//! So far this holds the network's parameters ([`Network`]) and the file
//! format they are stored in ([`Network::from_bytes`],
//! [`Network::to_bytes`]). Nothing evaluates with a network yet.
//!
//! See `docs/NNUE.md` for the architecture and the file format.

mod format;
mod network;

pub use format::{FORMAT_VERSION, HEADER_LEN, MAGIC, NetError};
pub use network::{INPUTS, MAX_HIDDEN, Network, QA, QB, SCALE};
