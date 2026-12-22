// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Syzygy endgame tablebases (milestone 10).
//!
//! See `docs/ROADMAP.md` ("Milestone 10: endgame tablebases (Syzygy)") for
//! the plan.

pub mod folder;
pub mod index;
pub mod material;
pub mod pairs;
pub mod probe;
mod squares;
pub mod table;

pub use folder::{OpenError, Tables};
pub use probe::Wdl;

#[cfg(test)]
mod file_tests;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod reader_tests;
#[cfg(test)]
mod solver;
