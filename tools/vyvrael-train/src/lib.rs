// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! NNUE training tooling for Vyvræl (milestone 9; see `docs/NNUE.md`).
//!
//! So far: [`export`], which turns the quantised network the trainer
//! saves into a net file the engine reads, and the command line over it.
//! The trainer, `bullet_lib`, is a dependency (`docs/DEPENDENCIES.md`);
//! the training configuration that calls it comes next.

// Linked before anything here calls it, so that every build shows the
// trainer compiles and links on this machine and toolchain.
use bullet_lib as _;

pub mod cli;
pub mod export;
