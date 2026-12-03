# NNUE

This document will describe Vyvræl's neural evaluation: architecture, input
features, quantisation, file format, training recipe and how to reproduce a
net. It is updated in the same commit as any network-related change.

## Current status

**In progress (milestone 9).** The engine has the network's parameters
and its file format (`eval::nnue::Network`, in `src/eval/nnue/`): a net
file can be written, read back and checked. It also has the input
features (`feature_index`) and the hidden layer's sums for a position,
computed from scratch (`Accumulator::from_position`), and the quantised
output layer that turns them into centipawns (`eval::nnue::evaluate`).
`eval::nnue::Nnue` puts them together as an `Evaluator` named `nnue`,
recomputing the accumulator for every position. The engine does not use
a network yet: there is no `UseNNUE` or `EvalFile`
option, no datagen, no trainer code and no trained net. The sections
below marked "planned" are the plan of record, replaced by exact
specifications as each part lands. The decisions behind them are in
[ROADMAP.md](ROADMAP.md), "Milestone 9: neural evaluation (NNUE)".

## Planned architecture

- A single-hidden-layer perspective network: `768 -> N (x2 perspectives) -> 1`.
- **Input features (768):** one input per (piece colour, piece type, square)
  = 2 x 6 x 64, computed once from each side's perspective. Implemented
  as `eval::nnue::feature_index(perspective, piece, square)`:

  `384 * theirs + 64 * kind + square`

  where `theirs` is 0 for the perspective's own piece and 1 for the
  other side's, `kind` is 0 to 5 for pawn, knight, bishop, rook, queen,
  king, and `square` is 0 to 63 from a1, b1 to h8 as White sees the
  board; Black sees it flipped top to bottom (`square ^ 56`). So White's
  pawn on a2 is feature 8 for White and 432 for Black. A position and
  its colour-swapped mirror give each side the features the other had.
  This is the numbering of `bullet`'s `Chess768` inputs (to be confirmed
  when the trainer is set up).
- **Accumulator:** for each perspective, the feature biases plus the
  weight row of every feature that is on: `N` sums of type `i16`
  (`eval::nnue::Accumulator`). So far it is computed from scratch;
  incremental updates on make and unmake follow.
- **Activation:** SCReLU, `clamp(x, 0, QA)^2` (the maintainer,
  2026-12-03).
- **Hidden size `N`:** 128 for the first net. A net file names its own
  width, from 1 to 2048 (`MAX_HIDDEN`), so a wider net needs no new
  format.

## Planned inference

- Quantised integer inference: implemented for the output layer, in
  `src/eval/nnue/inference.rs` (see "Quantisation scheme").
- Accumulators updated incrementally on make/unmake.
- Tests: the incremental accumulator always equals a from-scratch recompute;
  network load/save round-trips.
- The hand-crafted evaluation stays selectable through the `UseNNUE` UCI
  option so the two can be compared by SPRT. The network is loaded through the
  `EvalFile` option.

## Quantisation scheme

The constants are fixed in `eval::nnue` and written into every net file,
which is refused if they differ:

| Constant | Value | Meaning |
| --- | --- | --- |
| `QA` | 255 | A feature-layer weight or bias `w` is stored as `round(w * QA)`; the activation clips to `0..=QA`. |
| `QB` | 64 | An output weight `w` is stored as `round(w * QB)`. |
| `SCALE` | 400 | The network's output times `SCALE` is centipawns. |

Every stored parameter is an `i16`, and so is every sum of an
accumulator. **No accumulator can overflow:** a position has at most 32
pieces (the FEN parser allows no more), so at most 32 features of a
perspective are on, and a net is refused when it is made or loaded
(`NetError::AccumulatorOverflow`) unless, for every hidden unit, the
magnitude of its bias plus its 32 largest weight magnitudes is at most
32,767. A net trained with weights clipped to 1.98 (505 when quantised)
passes with room to spare: 33 x 505 = 16,665.

**The output layer** (`eval::nnue::evaluate`). In real numbers the
network computes `SCALE * (sum of screlu(a) * w + bias)` over both
halves, the side to move's half first, with
`screlu(a) = clamp(a, 0, 1)^2`. The output bias is stored scaled by
`QA * QB`. In integers, with `v = clamp(a, 0, QA)` for each accumulator
value `a`:

```text
sum   = sum of v * v * w              (scaled by QA * QA * QB)
score = (sum / QA + bias) * SCALE / (QA * QB)
```

Both divisions round towards zero, and the division by `QA` is done
once, after the sum, so the result is within `1 + 400 / 16,320`
centipawns of the real-number value. The score is from the side to
move's point of view and is limited to `MAX_EVAL`, 30,000 either way,
below the scores the search keeps for mates.

Bounds: one term `v * v * w` is at most 255^2 x 32,768 = 2,130,739,200
in magnitude and fits an `i32`; the sum of up to 4,096 terms does not,
so it is an `i64` (below 8.8 x 10^12), and so is everything up to the
final limit (below 1.4 x 10^13). No accepted net can overflow it. This
is the plain form, written for correctness; a faster form with the same
results is a matter for the speed measurements.

## Binary file format

Version 1, implemented in `src/eval/nnue/format.rs`
(`Network::to_bytes`, `Network::from_bytes`). Every number is
little-endian. A file is a 44-byte header followed by the payload, with
no padding and nothing after it.

| Offset | Size | Field | Value |
| --- | --- | --- | --- |
| 0 | 8 | magic | the bytes `VYVNNUE` and a zero byte |
| 8 | 4 | format version (`u32`) | 1 |
| 12 | 4 | input features (`u32`) | 768 |
| 16 | 4 | hidden width `N` (`u32`) | 1 to 2048 |
| 20 | 4 | activation (`u32`) | 1 (SCReLU) |
| 24 | 4 | `QA` (`u32`) | 255 |
| 28 | 4 | `QB` (`u32`) | 64 |
| 32 | 4 | `SCALE` (`u32`) | 400 |
| 36 | 8 | checksum of the payload (`u64`) | FNV-1a 64 |

The payload is `i16` values in this order:

1. the feature weights: 768 rows of `N`, one row per input feature;
2. the feature biases: `N`;
3. the output weights: `2 * N`, the side to move's half first;
4. the output bias: 1.

So a file is `44 + 2 * (771 * N + 1)` bytes: 197,422 bytes at `N` = 128.
The payload is in the order `bullet` writes a net of this shape, so
exporting one means putting the header in front of it (to be confirmed
when the trainer is set up).

The loader checks, in this order, and refuses the file with the first
reason that applies (`eval::nnue::NetError`): at least a header's length,
the magic, the version, the input count, the hidden width, the
activation, the three quantisation constants, the exact length, the
checksum, and that no accumulator can overflow (see "Quantisation
scheme"). The checksum (FNV-1a, 64 bits: offset basis
`cbf29ce484222325`, prime `100000001b3`, over the payload bytes) notices
a damaged or cut-off file; it is not a signature and proves nothing about
where a file came from.

`Network::random(hidden, rng)` makes a well-formed net of small random
weights for tests and speed measurements. It plays nonsense.

## Training recipe

- **Trainer:** `bullet` (https://github.com/jw1912/bullet), from
  `tools/vyvrael-train`. Its licence must be checked and recorded in
  [DEPENDENCIES.md](DEPENDENCIES.md) before it is added.
- **Data:** self-play positions from Vyvræl's `datagen` (position, search
  score, game result), with per-game and per-thread seeds derived from the
  base seed `0x31031996` (overridable with `--seed`).
- **Hyperparameters and seeds:** recorded per net in its manifest.

## Reproducing a net

To be written with the first net: the exact datagen command, training
command, seeds and expected checksums.

## Net manifest format

Each trained net gets a manifest committed next to its documentation (the
net file itself is not committed unless it is small and the maintainer
approves). The manifest will record at least: net name and checksum,
architecture, activation, quantisation, trainer version, dataset description
and size, datagen parameters, all hyperparameters, all seeds, and the SPRT
result that justified adopting the net. The concrete format is specified when
the first net is trained.

## Acceptance

A net is adopted only after SPRT shows a gain over the hand-crafted
evaluation or the previous net. The result is recorded in the manifest and in
[TESTING.md](TESTING.md).
