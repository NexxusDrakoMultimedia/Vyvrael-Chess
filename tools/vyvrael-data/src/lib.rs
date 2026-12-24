// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Open data tooling for Vyvræl (milestone 8): reading game collections and
//! building what the engine and its tools use from them, and (milestone 9)
//! self-play games for training data, and (milestone 11, with the Cargo
//! feature `tune`) the tuning of the search's numbers. It depends on the engine crate, never
//! the other way round. Reading and building use no randomness; the
//! self-play games draw their openings from streams of a fixed seed, and
//! the trainer's records their order from another. Either way the same
//! input and arguments give the same output.
//!
//! See `docs/ROADMAP.md`, "Milestone 8: open data tooling", and
//! `docs/DATA.md`.

pub mod args;
pub mod book;
pub mod check;
pub mod cli;
pub mod datafile;
pub mod datagen;
pub mod filter;
pub mod games;
pub mod manifest;
pub mod openings;
pub mod pgn;
pub mod polyglot;
pub mod puzzles;
pub mod random64;
pub mod records;
#[cfg(feature = "tune")]
pub mod tune;
