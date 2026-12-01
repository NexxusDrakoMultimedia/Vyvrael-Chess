// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Open data tooling for Vyvræl (milestone 8): reading game collections and
//! building what the engine and its tools use from them. It depends on the
//! engine crate, never the other way round, and uses no randomness: every
//! selection it makes is deterministic.
//!
//! See `docs/ROADMAP.md`, "Milestone 8: open data tooling", and
//! `docs/DATA.md`.

pub mod args;
pub mod book;
pub mod check;
pub mod cli;
pub mod filter;
pub mod games;
pub mod manifest;
pub mod openings;
pub mod pgn;
pub mod polyglot;
pub mod puzzles;
pub mod random64;
