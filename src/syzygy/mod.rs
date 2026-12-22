// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Syzygy endgame tablebases (milestone 10).
//!
//! See `docs/ROADMAP.md` ("Milestone 10: endgame tablebases (Syzygy)") for
//! the plan.

pub mod index;
pub mod material;
mod squares;

#[cfg(test)]
mod solver;
