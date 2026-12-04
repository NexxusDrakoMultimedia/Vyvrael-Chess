// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! NNUE training tooling for Vyvræl (milestone 9; see `docs/NNUE.md`).
//!
//! [`config`] is the training configuration, what the trainer
//! `bullet_lib` (`docs/DEPENDENCIES.md`) is told for a net; [`export`]
//! turns the quantised network the trainer saves into a net file the
//! engine reads; [`cli`] is the command line over both.

pub mod cli;
pub mod config;
pub mod export;
