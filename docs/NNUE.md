# NNUE

This document describes Vyvræl's neural evaluation: architecture, input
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
and a search given one keeps the accumulators itself, updated move by
move (see "Accumulators in the search"). The UCI options `EvalFile`
(load a net file, `Network::from_file`) and `UseNNUE` (search with the
network in use, on by default) exist; see [UCI.md](UCI.md).
`vyvrael-data datagen` makes self-play training data
([DATA.md](DATA.md)); the pilot of
1,000,000 positions and the full run of 100,000,000 are recorded
there; `vyvrael-data records` packs such a file for the trainer, and
`vyvrael-train train` holds the training configuration (see
"Training"), and `vyvrael-train export` turns the trainer's quantised
network into a net file (see "Export"). The GPU build links and a
one-superbatch trial on the pilot's records trained, exported and
loaded (see "Training"); the full run's records are made
([DATA.md](DATA.md), "Training records"). The first net, `vyvrael-40`,
was trained on them, ending 2026-12-05 (see "Training" and its manifest,
[nets/vyvrael-40.manifest.txt](nets/vyvrael-40.manifest.txt)). It is
accepted: its SPRT against the hand-crafted evaluation of 0.3.0 ended
in H1 (see "Acceptance"). Its file is committed and compiled into the
engine in every build, and `UseNNUE` is on by default, so the engine
searches with it unless told otherwise (see "The embedded network").
0.4.0 is the first release with the net, released on 2026-12-05.
Its build was measured on the
opponent ladder (10th of 46; see "Acceptance"); `UCI_LimitStrength` / `UCI_Elo` are calibrated with
it (930 to 2020 on Ladder Baseline 3's scale; 850 to 2030 when they moved
to Ladder Baseline 4's on 2026-12-10, 830 to 2070 since 0.6.0's search; see "Acceptance"). The sections below marked "planned"
keep their names; what they describe is implemented, as each says.
The decisions behind them are in [ROADMAP.md](ROADMAP.md), "Milestone
9: neural evaluation (NNUE)".

## The embedded network

The accepted net's file is in the repository at
`src/eval/nnue/vyvrael-40.nnue` (197,422 bytes, the file of the
manifest) and is compiled into the engine with `include_bytes!` by
`src/eval/nnue/embedded.rs`, in all three builds (plain, `avx2`,
`pext`). So the engine plays with a network without any file on disk.

- **In the code.** `eval::nnue::EMBEDDED_NAME` is `vyvrael-40`,
  `EMBEDDED_BYTES` is the file byte for byte, and
  `eval::nnue::embedded()` gives the network as an evaluator
  (`Arc<Nnue>`), read from the bytes the first time it is asked for and
  shared from then on. `eval::default_evaluator()` (in
  `src/eval/mod.rs`, an `Arc<dyn Evaluator>`) is the embedded network;
  `vyvrael bench`, `vyvrael search` and `vyvrael suite` search with it.
- **`UseNNUE`** (on by default). On, the search evaluates with the
  network in use: the one `EvalFile` loaded, or, with `EvalFile` empty
  (the default), the embedded one. Off, the hand-crafted evaluation is
  used and play is as it was before the net, down to the node count.
  There is always a network, so `UseNNUE` on never falls back to the
  hand-crafted evaluation.
- **`EvalFile`** names another net file, which then takes the embedded
  network's place. An empty `EvalFile` (or `<empty>`) drops the file's
  network and the embedded one is in use again. A bad file is refused
  as before and the network in use stays. See [UCI.md](UCI.md).
- **`eval`** (the UCI debug command and `vyvrael eval`) prints ten
  lines whether `UseNNUE` is on or off: the seven of the hand-crafted
  evaluation, then three for the network in use, the embedded one
  unless `EvalFile` or `--net` names another. At the start position
  they are `network: 128 hidden units`, `network total for White: +26`
  and `network total for the side to move: +26`.
- **`vyvrael bench --hand-crafted`** searches with the hand-crafted
  evaluation, as with `UseNNUE` off; it cannot be combined with `--net`
  or `--random-net`. The bench (depth 9, 40 positions) counted 4,345,701
  nodes with the embedded network and 5,248,883 with `--hand-crafted`,
  the count of 0.3.0, until milestone 11 changed the search;
  `tests/bench.rs` pins the counts of today.
- **Training data is still made with the hand-crafted evaluation.**
  `vyvrael-data datagen` names `HandCrafted` itself and not the default
  evaluator, so another network does not change the data. The search
  does: the recorded run is repeated exactly with 0.5.0 or older
  ([DATA.md](DATA.md)).
- **Tests** (`src/eval/nnue/embedded.rs`): the file is the manifest's
  net (its length, the checksum in its header, a round trip through
  the loader), six pinned scores, the network is shared, and the
  default evaluator is the embedded network.
- **A later net** replaces it under the same rule: its manifest in
  `docs/nets/`, an SPRT against the version before it that shows a
  gain, then its file in `src/eval/nnue/` in place of this one, with
  the name and the `include_bytes!` path in `embedded.rs`, the pinned
  scores and the bench counts changed in the commit that records the
  SPRT. Until then a candidate is tried through `EvalFile`.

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
  This is the numbering of `bullet`'s `Chess768` inputs, which the trainer
  uses (see "Training").
- **Accumulator:** for each perspective, the feature biases plus the
  weight row of every feature that is on: `N` sums of type `i16`
  (`eval::nnue::Accumulator`). It is computed from scratch
  (`from_position`, `refresh`) or from the accumulator of another
  position (`advance_from`).
- **Activation:** SCReLU, `clamp(x, 0, QA)^2` (the maintainer,
  2026-12-03).
- **Hidden size `N`:** 128 for the first net. A net file names its own
  width, from 1 to 2048 (`MAX_HIDDEN`), so a wider net needs no new
  format.

## Planned inference

- Quantised integer inference: implemented for the output layer, in
  `src/eval/nnue/inference.rs` (see "Quantisation scheme").
- Accumulators updated incrementally: implemented, see "Accumulators in
  the search" below.
- Tests: the incremental accumulator always equals a from-scratch recompute;
  network load/save round-trips. Both are in place (TESTING.md).
- The hand-crafted evaluation stays selectable through the `UseNNUE` UCI
  option so the two can be compared by SPRT. The embedded network is in
  use unless the `EvalFile` option loads another (see "The embedded
  network"). Both are implemented: the engine keeps the network in use
  behind an `Arc`, each search takes its own handle when it starts,
  and so a net replaced or dropped during a search does not disturb it.

## Accumulators in the search

Adding up the whole board for every evaluation is what makes a network
slow; a move changes two to four features of a perspective, so the
search keeps the sums and changes only those.

- **A stack, not make and unmake.** The search plays every move on a
  copy of the position and never takes one back, so it does the same
  with accumulators: `Search` holds one per ply (`MAX_PLY + 2`,
  allocated once), and when a move is played at ply `p` the accumulator
  for ply `p + 1` is worked out from the one at ply `p`. Nothing is
  undone; the next move at ply `p` overwrites slot `p + 1`.
- **The difference of two positions, not the move.**
  `Accumulator::advance_from(net, parent, before, after)` copies the
  parent and compares the piece bitboards of the two positions: the
  weight rows of the pieces that left a square come off, then those of
  the pieces that arrived go on. That covers every kind of move without
  naming one (a capture, castling, en passant, a promotion), and a null
  move, which changes nothing. The pieces that left come off first, so
  no sum passes through more pieces than a position has, and the bound
  of "Quantisation scheme" holds throughout.
- **Where.** `Search` asks its evaluator for a network
  (`Evaluator::network`, `None` by default and for the hand-crafted
  evaluation). With one, the slot of the position a search starts from
  is made from scratch (ply 0 in `search_root`, ply 1 in `reply_value`);
  the child's slot is worked out after a move has passed the legality
  test (and, in the quiescence search, delta pruning) and before
  anything is searched below it, at the root, in the main search, in
  the quiescence search and for the null move; and every static
  evaluation reads the slot of its ply (`Search::evaluate_at`) in place
  of calling the evaluator. Without a network none of this runs. Weakened
  play (`UCI_LimitStrength`) calls the evaluator itself once, outside
  any `Search`, when its first pass is cut short in its first move.
- **The same numbers.** An evaluator that hands over a network promises
  that its own `evaluate` gives what the output layer gives for that
  network and the position's accumulator, so the search finds the same
  tree either way. In test and debug builds every such evaluation
  checks that the slot holds the accumulator its position has.

The update is the plain one: a copy, then one pass over the hidden layer
per changed feature. Fusing the passes and skipping updates for nodes
that are never evaluated are matters for the speed measurements.

## Speed

Measured on 2026-12-04 at `2c5ad46` on the Windows workstation with the
bench's stand-in network of 128 hidden units (`vyvrael bench 6
--random-net 128`, five runs, the median), beside the bench with the
hand-crafted evaluation in the same builds:

| Build | Hand-crafted (nodes/s) | Network (nodes/s) | Network against hand-crafted |
| --- | --: | --: | --: |
| plain | 5,000,457 | 1,599,745 | 32% |
| `avx2` | 5,124,992 | 2,322,020 | 45% |
| `pext` | 5,395,226 | 2,457,191 | 46% |

All three builds count the same 9,079,199 nodes with the network, so
the integer arithmetic is the same in each. The two columns are not the
same workload (depth 9 against depth 6, and a random evaluation makes
another tree), so the last column is a rough cost, not an exact one. A
trained net has to gain more in what it sees than it loses in depth
from searching at a third to a half of the speed; the SPRT decides,
and for the first net it did (see "Acceptance").

The trained net, `vyvrael-40`, was measured on 2026-12-05 on the same
machine with the `avx2` build of commit `6a0a6ae`, at the default
bench depth: 4,345,701 nodes at about 3,332,438 nodes a second (the
median of three runs; a fourth was an outlier at 2,721,099), beside
5,248,883 nodes at about 4,934,000 with the hand-crafted evaluation.
That is about 68% of the hand-crafted speed in this build, with the
same caution: the two counts are different trees. The plain and
`pext` builds are not measured with the trained net. The runs are
under "Training".

The stand-in network's rows, with their spreads, are in
[`testing/bench-history.md`](testing/bench-history.md). Nothing here
is tuned yet: the update is the plain one described above, and the
output layer is the plain form of "Quantisation scheme".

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
exporting one means putting the header in front of it and dropping the
trainer's padding; `vyvrael-train export` does both (see "Export").

The loader checks, in this order, and refuses the file with the first
reason that applies (`eval::nnue::NetError`): at least a header's length,
the magic, the version, the input count, the hidden width, the
activation, the three quantisation constants, the exact length, the
checksum, and that no accumulator can overflow (see "Quantisation
scheme"). The checksum (FNV-1a, 64 bits: offset basis
`cbf29ce484222325`, prime `100000001b3`, over the payload bytes) notices
a damaged or cut-off file; it is not a signature and proves nothing about
where a file came from.

`Network::from_file(path)` reads a file from disk for `EvalFile`
(`src/eval/nnue/file.rs`). It refuses what is not a file (a folder),
and a file longer than `MAX_FILE_LEN` (3,158,062 bytes, the size at
`N` = 2048) without reading it; everything else is `from_bytes`. Its
errors are `LoadError`: `Unreadable`, `TooLong` or `Refused` with the
loader's reason.

`Network::random(hidden, rng)` makes a well-formed net of small random
weights for tests and speed measurements. It plays nonsense.

## Training recipe

- **Trainer:** `bullet` (https://github.com/jw1912/bullet), from
  `tools/vyvrael-train`. Its licence, and that of each crate it brings,
  is checked and recorded in [DEPENDENCIES.md](DEPENDENCIES.md) in the
  commit that adds it.
- **Data:** self-play positions from Vyvræl's `datagen` (position, search
  score, game result), made with `vyvrael-data datagen`; see
  [DATA.md](DATA.md), "Self-play training data". Each game takes its
  generator from `Rng::stream(seed, 2^48 + game_index)`, with the base
  seed `0x31031996` (overridable with `--seed`), one thread a game, so
  the output does not depend on the thread count.
- **Hyperparameters and seeds:** recorded per net in its manifest
  (`docs/nets/`, see "Net manifest format"); the command prints them
  (see "Training").

## Trainer route

Read from the official pages on 2026-12-04, before the first GPU build.
`bullet_lib` is added and builds with no GPU feature; the `rocm` build
has since been made on the Windows workstation with HIP SDK 7.2 and
trained the first net (see "Training"). What follows is the route as it
was worked out, with what the build showed noted where it differs.

- **The card is on AMD's list.** The HIP SDK for Windows 7.2.0 lists the
  Radeon RX 9060 XT as supported for the runtime and the SDK, with the
  LLVM target `gfx1200`, on Windows 11 only
  (<https://rocm.docs.amd.com/projects/install-on-windows/en/latest/reference/system-requirements.html>).
  So the route is bullet's `rocm` feature. Those pages are marked as
  legacy documentation; the SDK installed is 7.2 (see "Training").
- **What bullet needs** (its `docs/2-getting-started.md`): the HIP SDK
  installed, `HIP_PATH` set to its folder (the one holding `bin`, `lib`
  and `include`) and probably `GCN_ARCH_NAME`, as `hipinfo` reports it.
  Its build script links `amdhip64`, `hipblas`, `hiprtc` and `rocblas`
  from `HIP_PATH/lib`, so the installer's "HIP Libraries" and "HIP
  Runtime Compiler" parts are needed.
- **The pinned commit** is `d8a6bee2654fa47c2ac826a5562d72287d703016`
  (2026-11-27); bullet needs Rust 1.87 or newer, and the toolchain here
  is 1.100.0.
- **No CPU trainer.** At that commit bullet has the features `cuda`,
  `rocm` and `metal` only; without one it does not train. A CPU trainer
  is therefore not a setting of bullet's but a tool of our own, and a
  decision for the maintainer if the routes below fail.
- **Linking on Windows** (unproven when this was written; it works,
  see "Training"). The build script has no Windows
  branch for `rocm` and passes `-lstdc++`; no public report was found of
  bullet training through ROCm on Windows, on an RX 9000 card, or built
  with the `x86_64-pc-windows-gnu` toolchain used here. The first build
  was the test, and it linked on 2026-12-04. The fallbacks, not needed:
  the MSVC toolchain for the training tool only; then Linux under WSL2,
  where AMD lists the RX 9060 XT for ROCm 7.2.1 and bullet's build
  script is at home.
- **Licences.** bullet is MIT. `bullet_lib` always brings two copyleft
  crates that the training does not use, `sfbinpack` (GPL-3.0) and
  `montyformat` (AGPL-3.0); every other crate it brings is under a
  permissive licence or offers one. The maintainer accepted both on 2026-12-04, for
  `tools/vyvrael-train` only. Section 13 of each licence allows the
  combination, each part staying under its own licence. The engine
  links neither, and a net is data. `bullet_lib` was added on
  2026-12-04 with no GPU feature, and each crate is recorded in
  [DEPENDENCIES.md](DEPENDENCIES.md). bullet also brings the `rand` crates, for its weight
  initialisation: our own code still draws nothing from them.
- **The shuffle is ours.** `bullet-utils shuffle` and `interleave` seed
  themselves from the clock, with no option, so they are not used. The
  text lines are converted to bullet's 32-byte records
  (`bulletformat::ChessBoard`, relative to the side to move) and
  shuffled by our own tool from a seed: `vyvrael-data records`
  ([DATA.md](DATA.md), "Training records"). bullet reads the file in
  order, without shuffling.
- **Settings read from bullet's `examples/simple.rs`:** `Chess768`
  inputs, both perspectives through one hidden layer, SCReLU, the side
  to move's half first, `QA` 255, `QB` 64, scale 400, AdamW. The target
  is `wdl * result + (1 - wdl) * sigmoid(score / scale)`, so the decided
  0.3 for the result is `ConstantWDL { value: 0.3 }` (the example has
  0.75). The weights' initial values take a seed (`.seed(u64)`). Whether
  a whole run on the GPU repeats bit for bit is not stated anywhere; it
  does not (see "Training").
- **What bullet saves** (`quantised.bin`): little-endian `i16`, the
  feature weights (768 blocks of the hidden size, one for each input),
  the feature biases, the output weights (the side to move's half, then
  the other), the output bias, then padding to a multiple of 64 bytes.
  A feature's index is 384 for the other side's pieces, plus 64 times
  the piece type (pawn 0 to king 5), plus the square (a1 is 0), the
  squares flipped top to bottom for Black's point of view. The export to
  our net file is checked against this by evaluating positions both
  ways.

## Training

`vyvrael-train train <records.bin> --out DIR` trains a network on the
records `vyvrael-data records` wrote ([DATA.md](DATA.md), "Training
records"). The configuration is `TrainConfig` in
`tools/vyvrael-train/src/config.rs`; the first net's is:

| Value | First net | Flag |
| --- | --- | --- |
| Net's name | `vyvrael` | `--id` |
| Network | 768 -> 128 x 2 -> 1, SCReLU, the side to move's half first | |
| Quantisation | `QA` 255, `QB` 64, scale 400 (the engine's constants) | |
| Inputs | bullet's `Chess768` | |
| Optimiser | AdamW with bullet's defaults (decay 0.01, beta1 0.9, beta2 0.999, weights kept within 1.98) | |
| Loss | squared error of `sigmoid(output)` against the target | |
| Target | `0.3 * result + 0.7 * sigmoid(score / 400)` | |
| Seed of the initial weights | `0x31031996` | `--seed` |
| Batch | 16,384 positions | |
| Superbatch | 6,104 batches: 100,007,936 positions, one pass over the full data | |
| Length | 40 superbatches (4,000,317,440 positions read) | `--superbatches` |
| Learning rate | 0.001, times 0.1 every 18 superbatches | |
| Checkpoints | every 10 superbatches and at the end | |
| Threads preparing batches | 4 | `--threads` |

The batch, the superbatch, the length and the learning rate are those of
bullet's own example (`examples/simple.rs`), which its author calls
sensible for this network; only the result's share (0.3, the example has
0.75) and the seed are ours. They are a starting point, not a tuned
schedule: a second net with another schedule is a new SPRT.

- **Order of the data.** The trainer reads the records in the file's
  order, over and over (bullet's `DirectSequentialDataLoader`, which
  does not shuffle and draws no random numbers). The order is the seeded
  shuffle of `vyvrael-data records`. With weights kept within 1.98 a
  feature weight is at most 505 after quantising, so 32 pieces cannot
  overflow an accumulator.
- **What it prints and checks first.** Every value above by name, the
  records file with its size and count, how many passes over it the run
  makes, and the output directory. The records must be a whole number of
  32-byte records. `--dry-run` stops there and makes nothing; it works
  in any build.
- **Checkpoints.** `DIR/<name>-<superbatch>/` holds `quantised.bin` (what
  `export` reads), `raw.bin`, `log.txt` (the loss) and the optimiser's
  state. bullet overwrites what is there, so the command refuses to
  start if `DIR` holds an entry `<name>-...` already, in either case
  of letter. A name has letters, digits, `_` and `.` only. `DIR` and
  its parents are made before training starts (bullet makes only the
  last part and would fail at the first checkpoint, hours in); a `DIR`
  under something that is not a directory is refused, in the dry run
  too. A dry run cannot show that `DIR` can be written to. When the
  trainer returns, the command checks that the last checkpoint holds a
  `quantised.bin` of the length the width gives, and fails if not:
  bullet only prints a line when it cannot write that file.
- **The GPU build.** Training needs
  `cargo build --release -p vyvrael-train --features rocm`, with AMD's
  HIP SDK installed and `HIP_PATH` naming it (see "Trainer route"). A
  build without the feature compiles the trainer on bullet's stand-in
  for a GPU, which holds weights and cannot compute: `train` then prints
  the values and stops with an error. That build is what the tests and
  CI use.
- **Shown on the Windows workstation on 2026-12-04** (Radeon RX 9060
  XT, HIP SDK 7.2, the GNU toolchain; a trial, not a net):
  - The `rocm` build links with the GNU toolchain as it is, in 37
    seconds; no fallback was needed.
  - At run time the SDK's `bin` directory must be on `PATH`, for its
    DLLs; the installer sets `HIP_PATH` and not `PATH`. In PowerShell:
    `$env:PATH = "$env:HIP_PATH\bin;$env:PATH"`.
  - One superbatch on the pilot's 1,000,045 records (100 passes over
    them, so not a net worth playing) took 87 seconds, about 1,210,000
    positions a second, so the first net's 40 superbatches are about an
    hour. The loss ended at 0.00446.
  - Its `quantised.bin` exported to a net file the engine loads; `eval`
    gave +27 for the start position and about +1,160 for a queen up,
    with either side to move.
  - **Training does not repeat bit for bit.** The same command run
    twice gave two `quantised.bin` files that differ in 83,752 of
    197,440 bytes, with final losses of 0.0044620 and 0.0044624. So the
    seed fixes the initial weights and the data's order, not the net: a
    net is identified by its checksums, and reproduced exactly only from
    its file.
- **The first net, `vyvrael-40`** (trained by the maintainer on the
  same machine, ending 2026-12-05; manifest
  [nets/vyvrael-40.manifest.txt](nets/vyvrael-40.manifest.txt)):
  - 40 superbatches over the full run's 100,000,043 records, 40.00
    passes, in about 53.5 minutes, about 1,245,000 positions a second.
    The time comes from the checkpoints' file times; the trainer's last
    lines were not kept.
  - The loss at the end of a superbatch, from the checkpoint's
    `log.txt`: 0.009869 after the first, 0.009547 after 18, 0.009438
    after 19 (the first at a learning rate of 0.0001), 0.009416 after
    36 and 0.009391 after 40. It is twice the trial's because the trial
    read one million positions a hundred times.
  - Exported: 197,422 bytes, `payload fnv1a64: 21d99f3739c0438a`. With
    `eval --net`, for White: +26 at the start position; +1,127 with
    Black's queen missing and White to move, +1,066 with Black to move,
    -1,066 with White's queen missing; +100 for king and pawn against
    king (the hand-crafted evaluation gives +62); +670 for king and
    rook against king (+497).
  - Its speed, on 2026-12-05 with the `avx2` build of commit `6a0a6ae`
    (`vyvrael-dev-6a0a6ae-avx2.exe`, SHA-256
    `241e6a3a2608319dc331cbe19330ff835168fc0d3345e62822dad2cb6c002a69`)
    at the default bench depth: `bench --net nets/vyvrael-40.nnue`
    counts 4,345,701 nodes at 3,332,438, 3,341,562, 3,328,985 and
    2,721,099 nodes a second in four runs (median of the first three
    3,332,438; the fourth is an outlier and kept here); the same build
    without the net counts 5,248,883 nodes, as 0.3.0 does, at
    4,934,000, 4,934,783 and 4,753,867. So the trained net searches at
    about 68% of the hand-crafted speed in this build, above the 45%
    of the stand-in network under "Speed", whose random weights make
    another tree. The two counts are different trees here too.
  - Its SPRT against the hand-crafted evaluation of 0.3.0 ended in
    H1, and the net is accepted and embedded (see "Acceptance" and
    "The embedded network"). The measurements above were made with
    `--net`, before the net was embedded; the bench now counts
    4,345,701 nodes with no flag and 5,248,883 with `--hand-crafted`.

## Export

`vyvrael-train export <quantised.bin> --out FILE.nnue` turns the file
the trainer saves in a checkpoint into a net file for `EvalFile`:

```
mkdir -p nets
cargo run --release -p vyvrael-train -- export checkpoints/NAME/quantised.bin --out nets/NAME.nnue
```

The output's directory must exist; the command does not make it (`nets/`
is git-ignored and not in a fresh clone; in PowerShell:
`New-Item -ItemType Directory -Force nets`).

- The values are not changed: the trainer's order (feature weights by
  feature, feature biases, output weights with the side to move's half
  first, output bias) is the payload's order in our format, and the
  feature index is the same, so the export adds the header and drops the
  padding. The quantisation (`QA` 255, `QB` 64, scale 400) is the
  header's; a net trained with other values must not be exported with
  this command, which cannot tell.
- The hidden width is read from the file's length: 1,542 bytes for each
  hidden unit plus 2, rounded up to a multiple of 64 (197,440 bytes for
  128). A file of another length is refused, and so is one whose padding
  is not the trainer's repeating `bullet`, or whose weights could
  overflow an accumulator (the engine's own check). A file longer than
  the largest width's is refused from its length, without being read.
- The output is read back and compared before the command reports
  success (an output that does not read back is removed), and a file
  that is there is never overwritten. It prints the
  input and its size, the width, the output and its size, and the
  payload's FNV-1a 64 checksum (the one in the header), for the net's
  manifest.
- `tools/vyvrael-train/tests/export.rs` holds the proof that the two sides agree: the
  engine's score on an exported net equals the trainer's documented
  inference on the raw file, with the trainer's own feature indices.

## Reproducing a net

The steps that make a net, in order, with the first net's values. Each
step prints what the next one and the manifest need. Run from the
repository's root; the commands are the same in PowerShell and in a
POSIX shell. The first three steps need no GPU.

1. **Build the tools.**

   ```
   cargo build --release -p vyvrael-data
   cargo build --release -p vyvrael-train --features rocm
   ```

   The second needs AMD's HIP SDK, with `HIP_PATH` naming it (see
   "Trainer route").

2. **Self-play data** ([DATA.md](DATA.md), "Self-play training data").
   About five and a half hours on 12 threads and 6.5 GB for the full
   run, by the pilot's rate. The file does not depend on the thread
   count.

   ```
   target/release/vyvrael-data datagen --out data/selfplay-0x31031996.txt --positions 100000000 --threads 12 --resume
   ```

   The defaults are the decided settings (seed `0x31031996`, 5,000
   nodes a move, 16 MiB). `--resume` carries on a file that is there,
   here the pilot's, whose lines are the beginning of the full run's.
   Without the pilot's file, leave `--resume` out.

3. **Records** ([DATA.md](DATA.md), "Training records").

   ```
   target/release/vyvrael-data records data/selfplay-0x31031996.txt --out data/selfplay-0x31031996-full.bin
   ```

   The default seed gives the order. The pilot's records are at
   `data/selfplay-0x31031996.bin` and are not overwritten, so the full
   run's get another name.

4. **Train**, after a dry run that prints the run and checks the files.

   ```
   target/release/vyvrael-train train data/selfplay-0x31031996-full.bin --out checkpoints --dry-run
   target/release/vyvrael-train train data/selfplay-0x31031996-full.bin --out checkpoints
   ```

   The last checkpoint is `checkpoints/vyvrael-40/`.

5. **Export.**

   ```
   mkdir -p nets
   target/release/vyvrael-train export checkpoints/vyvrael-40/quantised.bin --out nets/vyvrael-40.nnue
   ```

6. **Check** that the engine reads it, and its speed:
   `target/release/vyvrael eval --net nets/vyvrael-40.nnue` and
   `target/release/vyvrael bench --net nets/vyvrael-40.nnue`.

**What must come out the same, and what may not.** Steps 2, 3 and 5
are deterministic: the same commands give the same bytes on any machine,
and the checksums in the manifest are how that is checked (for step 2,
of the same engine version). Step 4 is not: the initial
weights are the seed's, and the data's order is the file's, but two
runs of the same command gave different nets of nearly the same loss
(see "Training"). So
a net is reproduced exactly from its `quantised.bin`, and from the data
only as far as the trainer repeats; the manifest records which was
found. The expected checksums are those of the net's manifest.

## Net manifest format

Each trained net has a manifest: `docs/nets/<name>.manifest.txt`,
committed whether or not the net is accepted, so that a rejected net's
SPRT has something to point to. It is plain text in UTF-8, one
`key: value` a line in the order below, like the manifests of
`vyvrael-data`; a line starting with `#` is a comment. It is put
together by hand from what the commands print: nothing in it is typed
from memory. An accepted net's file is committed too and embedded (see
[ROADMAP.md](ROADMAP.md), decision 5), in the commit that records its
SPRT; no other net is committed.

| Key | Value | Taken from |
| --- | --- | --- |
| `net` | the net's name with its superbatch, such as `vyvrael-40` | the checkpoint's directory |
| `date` | the day training ended, `YYYY-MM-DD` | |
| `net file bytes`, `net file sha256` | of the exported `.nnue` | the file |
| `payload fnv1a64` | the checksum in the net file's header | `export` |
| `hidden` | the hidden width | `export` |
| `quantised bytes`, `quantised sha256` | of the checkpoint's `quantised.bin` | the file |
| `engine` | the engine's version and commit that made the data | datagen's manifest, `git rev-parse` |
| `data file`, `data bytes`, `data fnv1a64`, `data sha256` | the self-play text | datagen's manifest, the file |
| `data positions`, `data games` | their counts | datagen's manifest |
| `datagen` | the settings in one line: seed, nodes a move, hash, opening plies, and the limits | datagen's manifest |
| `records file`, `records bytes`, `records fnv1a64`, `records sha256` | the trainer's records | records' manifest, the file |
| `records shuffled`, `records seed` | the order | records' manifest |
| `trainer` | `bullet_lib` with its commit | `Cargo.toml` |
| `trainer backend` | `rocm`, the HIP SDK's version, the card, the toolchain (GNU, MSVC or WSL2) | the machine |
| `train commit` | the commit of this repository that trained | `git rev-parse` |
| `train command` | the command line as run | |
| the lines `train` prints, from `net` to `threads` | every value of the configuration, word for word | `train` |
| `passes over the records` | | `train` |
| `training time` | wall-clock time, and the positions a second | the trainer's output |
| `final loss` | the last line of the checkpoint's `log.txt` | the file |
| `repeats` | `yes`, `no` or `not tried`: whether a second run with the same seed gave the same `quantised.bin` (the trial of 2026-12-04 did not) | a second run |
| `sprt` | `not run`, or the summary line of `scripts/record_sprt.py` with the opponent | `docs/testing/sprt-history.md` |
| `accepted` | `yes` or `no`, with the commit that embedded it if yes | |

The SHA-256 sums are made with `sha256sum FILE` (in PowerShell,
`Get-FileHash FILE -Algorithm SHA256`); the FNV-1a 64 sums are the ones
the tools print. Machine names do not go into a manifest: "the Windows
workstation", with the card's and the processor's model.

## Acceptance

A net is adopted only after SPRT shows a gain over the hand-crafted
evaluation or the previous net. The result is recorded in the manifest and in
[`testing/sprt-history.md`](testing/sprt-history.md), written by
`scripts/record_sprt.py` (see [TESTING.md](TESTING.md)).

**The first net, `vyvrael-40`, is accepted.** The maintainer ran the
match on the Windows workstation on 2026-12-05 local time (the
history's row is dated 2026-12-04, the run's start in UTC): the test
build `vyvrael-dev-6a0a6ae-avx2.exe` with `EvalFile` naming the net
and `UseNNUE` on, against the 0.3.0 release build
`vyvrael-0.3.0-avx2-466ea76.exe` with its hand-crafted evaluation, at
10+0.1 with `Hash` 64, 6 games at once and a cap of 10,000 rounds
(20,000 games).

> SPRT [0, 10], alpha 0.05, beta 0.05, 10+0.1: 69 - 1 - 4 in 74 games,
> Elo 549.7 +/- 257.1, LLR 2.96 (-2.94, 2.94): H1 accepted. Run
> 63e0b41589cb in docs/testing/sprt-history.md.

The Elo figure is a rough estimate with its margin, not the size of
the gain: a test that stops after 74 games shows that there is a gain
and little about how large it is.

The net that was tested is the net that is embedded: SHA-256
`269fe06934bb52a99f210c5074624c7e9bc74805d4b9d808cfd3992b07f3c2ba`,
`payload fnv1a64: 21d99f3739c0438a`. Training on the GPU does not
repeat bit for bit (see "Training"), so these checksums, not the
recipe, say which net it is.

What the acceptance leaves open:

- **`UCI_LimitStrength` / `UCI_Elo`.** Calibrated again with the
  network on, for 0.4.0 (2026-12-05): 930 to 2020, default 1360, every
  setting 200 to 400 above its number with the hand-crafted evaluation
  of 0.3.0 (730 to 1690). With `UseNNUE` off the same numbers play well
  below themselves. See [TESTING.md](TESTING.md), "Calibration of
  `UCI_Elo` (0.4.0)", and known issue KI-8 in [ROADMAP.md](ROADMAP.md).
- **The ladder.** The build of 0.4.0 was measured for its release
  (2026-12-05): 97.8% against 0.3.0 over 400 games (+655.2 ± 114.0, a
  comparison of two builds), and 10th of 46 in one Ordo run with Ladder
  Baseline 3's games, between Orion 1.1 and Rodent IV, about 2,590 on
  the scale of `UCI_Elo`. An ordering, not a Lichess, CCRL or FIDE
  rating; see [testing/results-0.4.0.md](testing/results-0.4.0.md).
- **Releases and the bot.** 0.4.0 is the first release with the net,
  released on 2026-12-05. The Lichess bot stays on 0.3.0
  until the maintainer changes it.
