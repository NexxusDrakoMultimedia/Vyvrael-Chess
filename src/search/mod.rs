// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Search: looking ahead to choose a move.
//!
//! See `docs/ARCHITECTURE.md` ("Search") for the design.

mod correction;
mod draw;
mod history;
mod limits;
mod negamax;
#[cfg(test)]
mod network_tests;
mod ordering;
mod score;
mod see;
mod stats;
mod tt;
mod tune;
mod variety;
mod weaken;

pub use draw::{fifty_moves_reached, insufficient_material, is_repetition};
pub use limits::{DeadlineCell, Limits, earlier_deadline};
pub use negamax::{Outcome, Report, Search, Tablebases};
pub use score::{
    DECIDED_BOUND, DRAW, INFINITY, MATE, MATE_BOUND, MAX_PLY, TABLEBASE_WIN, is_decided_score,
    is_mate_score, mate_in, mated_in, moves_to_mate, tablebase_win_in,
};
pub use see::{exchange_value, see};
pub use stats::{SearchStats, per_mille, stats_lines};
pub use tt::{Bound, Entry, TranspositionTable};
#[cfg(feature = "tune")]
pub use tune::Parameter;
pub use tune::Tunables;
pub use variety::{
    VARIETY_FULL_MOVES, VARIETY_MAX, Varied, split_deadline, split_limits, varied_move,
    variety_applies,
};
pub use weaken::{ELO_DEFAULT, ELO_MAX, ELO_MIN, Weakened, Weakening, weakened_move};
