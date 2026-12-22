// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Syzygy endgame tablebases (milestone 10).
//!
//! See `docs/ROADMAP.md` ("Milestone 10: endgame tablebases (Syzygy)") for
//! the plan.

mod folder;
mod index;
mod material;
mod pairs;
mod probe;
mod squares;
mod table;

pub use folder::{OpenError, Tables};
pub use material::MAX_PIECES;
pub use probe::Wdl;

#[cfg(test)]
mod file_tests;
#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
mod reader_tests;
#[cfg(test)]
mod solver;
