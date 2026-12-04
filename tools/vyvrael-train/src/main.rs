// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! `vyvrael-train`: NNUE training tooling for Vyvræl.
//!
//! It does nothing yet: training itself is milestone 9 (see
//! `docs/ROADMAP.md`). The trainer, `bullet_lib`, is already a dependency
//! (`docs/DEPENDENCIES.md`), and `tests/records.rs` checks the training
//! records against its reader.

// Linked before anything here calls it, so that every build shows the
// trainer compiles and links on this machine and toolchain.
use bullet_lib as _;

fn main() {
    eprintln!("vyvrael-train: not implemented yet; see docs/ROADMAP.md (milestone 9).");
}
