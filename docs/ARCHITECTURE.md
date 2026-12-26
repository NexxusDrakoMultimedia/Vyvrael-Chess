# Architecture

This document describes how Vyvræl is put together and why. It is updated in
the same commit as any structural change. Sections marked *planned* describe
intent for a later milestone, not code that exists.

## Workspace layout

```
Cargo.toml              workspace root + engine package `vyvrael`
src/lib.rs              engine library (all engine logic lives here)
src/main.rs             engine binary (thin wrapper over the library)
tools/vyvrael-data/     data tooling: library and CLI on the engine crate (milestone 8)
tools/vyvrael-train/    NNUE training (milestone 9): library and CLI on the trainer and the engine crate: the training configuration and the export of a network
tests/                  integration tests (public API only)
scripts/                tool installer, match and rating scripts, SPRT recorder, their tests
branding/               brand assets (all rights reserved, not under the GPL)
docs/                   documentation
```

The engine is a library plus a thin binary so that the binary and the
integration tests exercise one implementation, and the tool crates do the
same: `vyvrael-data` is a library and a thin binary on the engine crate
(since milestone 8); `vyvrael-train` is a library and a thin binary too, on the trainer
`bullet_lib` (the workspace's only third-party dependency; see
[DEPENDENCIES.md](DEPENDENCIES.md)) and on the engine crate. It holds
the training configuration (`config.rs`, the command `train`: every
value a run depends on, checked and printed before the trainer starts;
training itself needs the crate's `rocm` feature, see
[NNUE.md](NNUE.md), "Training"), the export of the trainer's quantised network to the engine's net
file (`export.rs`, the command `export` in `cli.rs`; see
[NNUE.md](NNUE.md), "Export"), and tests of the training records and of
the export against the trainer's own code.

**Dependency direction:** the tool crates may depend on the engine crate. The
engine crate must never depend on a tool crate, and aims for zero
dependencies, so the engine binary stays small and builds fast.

## Engine modules

| Module | Status | Responsibility |
| --- | --- | --- |
| crate root (`lib.rs`) | implemented | Engine identity constants (`ENGINE_NAME`, `ENGINE_NAME_ASCII`, `ENGINE_AUTHOR`, `ENGINE_VERSION`). |
| `rng` | implemented | The only source of randomness: `Rng` (SplitMix64) with `Rng::new`, `Rng::from_state`, `Rng::stream`, `next_u64`, `next_u32` and `next_below`; `DEFAULT_SEED`; the stream indices in `rng::stream`; `entropy_seed` and `SEED_MAX`; `mix64`. |
| `board` | implemented | Board representation: `Color`, `Square`, `PieceKind`, `Piece`, `Bitboard`, `CastlingRights`, `Move`, `Position`, FEN parsing, validation and serialisation, the opt-in repair mode (`Position::from_fen_repaired`, `Repairs`), Zobrist keys (`board::zobrist`), the position hash, make/unmake, coordinate-notation move parsing and a text diagram (`Position::diagram`). |
| `attacks` | implemented | Attack tables: knight, king and pawn tables, slider attacks by ray scanning, and magic bitboards for bishops, rooks and queens. |
| `movegen` | implemented | Move generation: `MoveList`, `pseudo_legal_moves` (all pieces, pawns and castling), its two parts `noisy_moves` (captures, en passant included, and promotions) and `quiet_moves` (the rest), each in the full list's order, `is_pseudo_legal` (whether one move is among them, its kind included, without generating the rest) and `legal_moves`. `find_legal_move` and `find_san_move` turn outside text (UCI notation, standard algebraic notation) into a legal move or nothing, and `to_san` writes a legal move in standard algebraic notation, with as little of the origin as tells it apart, which `find_san_move` reads back. |
| `cli` | implemented | Command line of the binary: engine identification, `perft`, `eval`, `search`, `bench`, `suite`, `help`. |
| `bench` | implemented | `bench(depth)`, `bench_with_hash`, `bench_positions`, `BenchResult`, `BENCH_POSITIONS`, `BENCH_DEPTH`, and the quick bench (`quick_bench`, `QUICK_POSITIONS`, `QUICK_DEPTH`): fixed full-strength search workloads whose node counts are pinned. |
| `epd` | implemented | `EpdRecord::parse` reads one line of an EPD file (a position and its operations, such as `bm`, `am` and `id`), for test suites. The position is checked as strictly as a FEN; `EpdRecord::parse_repaired` repairs it as `Position::from_fen_repaired` does. `EpdRecord::to_epd` (and `Display`) writes a record as a line that reads back as the same record, unless an operand holds a `"`, which EPD cannot quote and is written as it is. |
| `suite` | implemented | `suite::run` searches every record of an EPD test suite for a depth, a node count or a time (`SuiteLimit`) and reports whether the move played is a `bm` move and not an `am` move; `suite::solve` does one line; `run_repaired` and `solve_repaired` read the positions in the repair mode and count what they repaired. A quick check of the search, not a measure of strength. |
| `perft` | implemented | `perft`, `divide` and `perft_copy_make`: node counting for testing move generation. |
| `eval` | implemented | Static evaluation: the `Evaluator` trait, `Score`, `relative_to`; material (`Material`, `piece_value`, `material_balance`); `game_phase`; `Tapered` scores; piece-square tables (`piece_square`, `piece_square_balance`); the `HandCrafted` evaluator with its `Breakdown`; `default_evaluator` (in `eval/mod.rs`: the network that comes with the engine, as a shared `Arc<dyn Evaluator>`); `report`, the evaluation and its parts as lines of text, and `network_report`, a network's score likewise. `eval::nnue` (milestone 9): the parameters of a neural network (`Network`, with `INPUTS`, `MAX_HIDDEN`, `QA`, `QB`, `SCALE`) and its file format (`Network::to_bytes`, `Network::from_bytes`, `NetError`, `MAGIC`, `FORMAT_VERSION`, `HEADER_LEN`), its input features (`feature_index`) and the hidden layer's sums for a position (`Accumulator`, `MAX_PIECES`), computed from scratch or from another position's (`Accumulator::advance_from`), the quantised output layer (`nnue::evaluate`, `MAX_EVAL`) and `Nnue`, an `Evaluator` that hands the search its network (`Evaluator::network`), so that the search keeps one accumulator per ply and updates it move by move; `Network::from_file` (`LoadError`, `MAX_FILE_LEN`) reads a net file for the `EvalFile` option; `nnue/embedded.rs` holds the network that comes with the engine (`EMBEDDED_NAME`, `vyvrael-40`; `EMBEDDED_BYTES`, the net file `src/eval/nnue/vyvrael-40.nnue` beside it, compiled in with `include_bytes!`; `embedded()`, that network as an `Arc<Nnue>`, read once and shared). With `UseNNUE` on (the default) the search evaluates with the network in use: the one `EvalFile` loaded, or the embedded one when `EvalFile` is empty (the default); with `UseNNUE` off it uses the hand-crafted evaluation (see [NNUE.md](NNUE.md)). |
| `syzygy` | implemented (milestone 10) | Endgame tablebases: which pieces a table is for and what it is called (`Material`), the number of a position within a table (`index`), the compression (`pairs`), and a file opened and looked up in by positioned reads (`table`), and the tables of one or more folders opened together (`Tables`), which any number of threads may share; one that fails later is switched off and named once. `Tables::probe_wdl` gives a position's result: it plays the captures itself, en passant included, because a table ignores en passant and may hold too low a value where a capture is best. `Tables::probe_dtz` gives the distance to the next capture or pawn move; a file holds one side to move only, so for the other it looks one move ahead. `Tables::rank_moves` keeps the moves of the best result, the fifty-move clock included, or gives nothing if it cannot rank them all; `uci::Engine::go` asks it before a search and restricts the root to them. The search (`Search::with_tablebases`) asks `probe_wdl` in `negamax`, below the root, with a fifty-move clock of 0, after the transposition table and never while checking a mate: a draw is exact, a win a lower and a loss an upper bound. Nothing trusts the file: what cannot be right is an error, never a panic. A port of Fathom's prober ([DEPENDENCIES.md](DEPENDENCIES.md), "Ported code"). |
| `search` | implemented | Search core: score constants and mate-score arithmetic; fixed-depth negamax with alpha-beta; draw detection; the principal variation; limits and stopping; iterative deepening; quiescence search with ordered captures; weakened play for `UCI_LimitStrength` (`weakened_move`, `Weakening::for_elo`); the `Variety` choice (`varied_move`, `split_limits`, `split_deadline`); a deadline another thread can set while a search runs (`DeadlineCell`, `Search::with_deadline_cell`, `earlier_deadline`), for UCI `ponderhit`. Since milestone 7: move ordering in the main search (the table's move, captures by MVV-LVA, killer moves, losing captures last), the transposition table (`TranspositionTable`, `Bound`, `Entry`, `Search::with_table`), static exchange evaluation (`see`, `exchange_value`), null-move pruning, late move reductions, reverse futility pruning, search statistics (`SearchStats`, `stats_lines`), a mate limit (`Limits::mate`) and a restriction to some root moves (`Search::with_root_moves`). Since the small search items: the history heuristic (`history.rs`), principal variation search, aspiration windows, delta pruning in the quiescence search, internal iterative reduction and check extensions. |
| `uci` | implemented | The UCI protocol: command parsing, output formatting, time management, options, and the engine session with the search on its own thread. |

## Board representation

Implemented in `src/board/`, one small file per type or concern, re-exported
from `board`.

- **`Color`** (`color.rs`): `White = 0`, `Black = 1`, so it indexes arrays
  directly. `flip()` and `!` give the other side.
- **`Square`** (`square.rs`): a `u8` newtype in `0..64` using little-endian
  rank-file mapping (`a1 = 0`, `h1 = 7`, `a8 = 56`, `h8 = 63`;
  `index = rank * 8 + file`). The index is also the square's bit position in
  a bitboard. Files and ranks are plain `u8` values in `0..8`. `offset` steps
  by files and ranks and returns `None` at the board edge, so it cannot wrap.
- **`PieceKind`** and **`Piece`** (`piece.rs`): `PieceKind` is
  `Pawn = 0 .. King = 5` for array indexing; `Piece` pairs a `Color` with a
  `PieceKind` and converts to and from FEN characters (`PNBRQK` / `pnbrqk`).
- **`Bitboard`** (`bitboard.rs`): a `u64` newtype holding a set of squares,
  bit `i` for square index `i`. It supports the set operators (`&`, `|`, `^`,
  `!`), membership edits, `lsb`/`msb`/`pop_lsb`, and iteration over member
  squares in ascending index order. Its `Debug` output is an 8x8 diagram with
  rank 8 at the top. `Bitboard::file` and `Bitboard::rank` give line masks,
  and the eight one-step shifts (`north`, `south`, `east`, `west` and the four
  diagonals) move a whole set at once; east/west shifts mask the edge file
  first so squares never wrap around the board.
- **`CastlingRights`** (`castling.rs`): four flag bits (`K = 1`, `Q = 2`,
  `k = 4`, `q = 8`), so a value is also an index in `0..16`. A right only
  records that king and rook are still on their home squares and unmoved;
  legality of castling is move generation's concern.
  `CastlingRights::revoked_by(square)` gives the rights lost when any piece
  moves from or to a square, which lets make-move update rights with two
  lookups (origin and destination) and covers king moves, rook moves and rook
  captures alike. Standard chess only: Chess960 castling is not supported.
- **`Move`** and **`MoveKind`** (`mv.rs`): a move is 16 bits: origin square
  (bits 0-5), destination square (bits 6-11) and a 4-bit flag code (bits
  12-15). Flag codes: `0` quiet, `1` double pawn push, `2` king-side castle,
  `3` queen-side castle, `4` capture, `5` en passant, `8-11` promotion to
  knight/bishop/rook/queen, `12-15` capturing promotion to the same four.
  Codes `6` and `7` are unused and cannot be constructed. Castling is encoded
  as the king's move (`e1g1`). A move does not record which piece moves; that
  comes from the position. `Display` gives UCI coordinate notation (`e2e4`,
  `e7e8q`). Sixteen bits keeps move lists and transposition-table entries
  small.
- **`Position`** (`position.rs`): piece placement is stored twice and kept in
  step. Six piece-kind bitboards plus two colour bitboards answer set
  questions ("all white knights") in one AND; a 64-entry `Option<Piece>` array
  (a "mailbox") answers "what is on e4?" without scanning bitboards, which
  make-move needs constantly. The rest of the state is the side to move,
  castling rights, the en passant target square, the halfmove clock and the
  fullmove number. `put_piece` and `remove_piece` are the public tools for
  editing placement; they update every view together and panic on misuse
  (placing on an occupied square, removing from an empty one). Make/unmake
  and the FEN parser change placement through the internal `place` and `lift`
  helpers instead, which also update every view. `is_consistent()` checks
  that the views agree. `Position::empty()` is a building block, not a legal
  position.
- **FEN parsing** (`fen.rs`): `Position::from_fen` (also `FromStr`) and
  `Position::startpos()`. Fields are split on any whitespace. Either all six
  fields or the first four (EPD style) are accepted; with four, the halfmove
  clock is 0 and the fullmove number 1. Parsing is strict about syntax: 8
  ranks of exactly 8 squares, no two digits in a row, `w`/`b`, a valid
  castling field, a valid en passant square or `-`, and counters made only of
  digits that fit in 16 bits (any value `0..=65535` is accepted, including a
  fullmove number of 0, which some tools emit). Errors are reported as a
  `FenError` variant naming the problem.
- **FEN validation** (`fen.rs`): after parsing, a position is accepted only if
  each side has exactly one king, no pawn is on the first or eighth rank, no
  side has more material than a game can produce (pawns plus pieces beyond the
  starting set must not exceed eight), every claimed castling right has its
  king and rook on their home squares, and any en passant square is consistent
  with a double push by the side that just moved (correct rank, target square
  and the pawn's starting square empty, that side's pawn directly beyond the
  target). These are the invariants make/unmake relies on. Rejecting rather
  than repairing is the default, so a bad input is noticed instead of
  silently changed. `Position::from_fen_repaired` is the opt-in repair mode
  for other tools' FENs: it drops a castling right whose king or rook is
  not at home and an en passant square no double push explains, works the
  hash out again, and returns the `Repairs` it made; every other problem
  is an error there too, the same one. A position where
  the side not to move is in check is rejected too
  (`FenError::OpponentInCheck`), since the side to move could capture the king
  and no legal game reaches that. An en passant square is kept whenever a
  double push happened, whether or not a capture is actually possible.
- **FEN serialisation** (`fen.rs`): `Position::to_fen` and `Display` write
  the canonical six-field form (single spaces, castling letters in `KQkq`
  order). A canonical FEN round-trips byte for byte. For any position that
  passes FEN validation (so every position that came from `from_fen`),
  parsing the output gives back an equal position. A hand-built position such
  as `Position::empty()` can serialise to text the parser rejects.
- **Zobrist keys** (`zobrist.rs`): 781 base keys taken in order from stream
  `stream::ZOBRIST` of the default seed: 768 piece keys
  (`[colour][kind][square]`, white first, pawn to king, a1 to h8), 4 castling
  flag keys (`K`, `Q`, `k`, `q`), 8 en passant file keys (a to h) and 1
  side-to-move key (XORed in when Black is to move). The table is a `static`
  built by a `const fn`, so it costs nothing at start-up and needs no lazy
  initialisation or `unsafe`. The key for a castling-rights value is the XOR
  of its flags' keys, so the key for no rights is 0 and losing a right is
  hashed by XORing out just that right's key.
- **Position hash** (`position.rs`): every `Position` stores its Zobrist hash
  and keeps it current. `put_piece` and `remove_piece` XOR the piece key in
  or out and also correct the en passant key whenever the edit changes
  whether an en passant capture is legal (a pawn beside the square, a pinning
  or shielding piece, the king); the FEN parser folds in the state
  fields. Internally they wrap `place` and `lift`, which touch only the piece
  keys and are what make/unmake and the FEN parser use. `Position::hash()` is
  constant time; `compute_hash()` rebuilds it from scratch and exists to
  initialise and to verify (`is_consistent()` compares the two). The hash
  covers placement, side to move, castling rights and the en passant file.
  The halfmove clock and fullmove number are not hashed.
- **Pawn hash** (`position.rs`): beside its hash a position keeps the XOR of
  the piece keys of its pawns alone, both colours, 0 without pawns
  (`Position::pawn_hash()`). It needs no keys of its own. `place` and `lift`
  keep it current, and since nothing but pieces is in it, taking a move back
  restores it without a saved value. `is_consistent()` compares it with
  `compute_pawn_hash()`. The search's correction history goes by it.
- **En passant hashing rule:** the en passant file is hashed only when the
  side to move has a *legal* en passant capture. A double push that cannot be
  answered en passant then hashes the same as the identical position reached
  another way, which is what repetition detection and the transposition table
  need and how the rules of chess define a repeated position. Legality is
  decided without making the move: with the capturing pawn placed on the
  target square and the captured pawn removed from the occupancy, no remaining
  enemy piece may attack the king (`attackers_to` with a custom occupancy).
  That covers pins on either pawn, both pawns leaving the rank at once, and a
  check the capture does not answer. The test only runs when an en passant
  square exists and a pawn stands beside it, so it costs nothing in ordinary
  positions. The position keeps the file its hash includes
  (`hashed_en_passant`), worked out once when the double push is made, so
  that each move made from it takes the key out of the hash without
  deciding legality again; `is_consistent()` checks that the kept file is
  what the rule gives. `Position::en_passant()`
  itself always reports the square after a double push, as FEN does.
- **Make/unmake** (`makemove.rs`): `Position::make_move(mv)` plays a move in
  place and returns an `Undo`; `Position::unmake_move(mv, undo)` takes it
  back and restores the position exactly, including counters and hash. The
  `Undo` holds only what a move destroys and cannot be recomputed: the
  captured piece, the previous castling rights, en passant square and
  halfmove clock, the previous hash, and the en passant file that hash
  included (`hashed_en_passant`). Returning it to the caller (rather
  than keeping a history stack inside `Position`) keeps `Position` a plain
  value with no heap allocation; a caller that unmakes moves keeps its own
  stack. `Undo` is
  `#[must_use]`. Both styles are supported: in-place make/unmake, and
  copy-make (clone the position, about 200 bytes, and make the move on the
  clone). Measured with perft in milestone 2, copy-make was about 5% faster
  (numbers in [TESTING.md](TESTING.md)). Milestone 4 measured both inside the real
  search and copy-make was again 3 to 5% faster, with identical node counts,
  so **the search uses copy-make**. `make_move` and `unmake_move` remain: perft
  uses them, and they are the right tool wherever a move really must be taken
  back on the same position.
  - `make_null_move` passes the turn without a move, for the search's
    null-move pruning: the side to move changes, the en passant square
    goes, the counters advance as for a quiet move and the hash stays
    exact. It has no undo, since the search passes on a copy, and it must
    not be used in check.
  - `make_move` trusts its input: the move must be pseudo-legal for the
    position. It panics on moves that do not fit at all (empty origin square,
    capture with nothing to capture) and checks consistency in debug builds.
    It does not test legality.
  - Hash updates are incremental: old en passant and castling keys out, piece
    keys via `place`/`lift`, new castling key in, side key toggled, then the
    new en passant key if the rule above applies to the new side to move.
    `unmake_move` simply restores the saved hash.
  - Castling rights are updated with `CastlingRights::revoked_by` on the
    origin and destination squares of every move.
  - The halfmove clock resets on pawn moves and captures and otherwise
    saturates at 65535. The fullmove number increases after Black's move
    using wrapping arithmetic, so unmake is exact even at the 16-bit limit.
  - A double push sets the en passant square to the square the pawn passed
    over. An en passant capture removes the pawn standing on the destination
    file and the origin rank, not on the destination square.
  - Castling is given as the king's move. The rook's squares follow from
    the king's destination: g-file means the h-rook goes to the f-file,
    c-file means the a-rook goes to the d-file. The king leaving its home
    square revokes both of that side's rights through the normal rule.
  - A promotion places the promoted piece instead of the pawn; unmake puts
    a pawn back on the origin square. A capturing promotion also saves and
    restores the captured piece.
- **Move parsing** (`notation.rs`): `Position::parse_move("e2e4")` reads UCI
  coordinate notation and works out the `MoveKind` from the board, because
  the notation does not say whether a move is a capture, a double push,
  castling or en passant. Castling is a king moving two files along the rank
  from its home square. It rejects malformed text, an empty or enemy origin
  square, an own piece on the destination, a missing or unexpected promotion
  letter, and a diagonal pawn move to an empty square that is not the en
  passant square. **It does not check piece geometry or legality** (a rook
  moving like a knight parses as a quiet move); where legality matters,
  use `movegen::find_legal_move` instead, which returns a move only if it is
  legal. The UCI layer does.

## Attacks and move generation

`src/attacks/` answers "which squares does a piece
on this square attack?".

- **Leapers** (`attacks/leapers.rs`): knights, kings and pawns attack a fixed
  pattern that does not depend on other pieces, so each has a 64-entry table
  built at compile time from the bitboard shifts (which cannot wrap around the
  board edge).
  - `knight_attacks(square)`.

  - `king_attacks(square)`: the eight neighbouring squares. Castling is a
    move, not an attack, and is not in the table.

  - `pawn_attacks(color, square)`: the two squares diagonally in front.
    It is defined on all 64 squares because it is also used in reverse: the
    pawns of one colour attacking a square stand on the other colour's attack
    set of that square.

- **Sliders by scanning** (`attacks/scan.rs`): `bishop_attacks_by_scan` and
  `rook_attacks_by_scan` walk outwards along each ray until the board edge or
  the first piece, which is included whatever its colour (the caller removes
  its own pieces). This is slow but obviously correct. It is the reference
  the magic-bitboard tables are built from and tested against; it is not used
  during search.

- **Magic bitboards** (`attacks/magic.rs`): constant-time slider attacks by
  table lookup.
  - *Relevant masks.* A slider's attacks depend only on the pieces on its
    rays, and not on the last square of each ray, since nothing stands behind
    it. `bishop_relevant_mask` and `rook_relevant_mask` give those squares
    (5 to 9 for a bishop, 10 to 12 for a rook).
  - *Subsets.* `subsets(mask)` enumerates every arrangement of pieces on a
    mask with the carry-rippler step `next = (current - mask) & mask`.

  - *Magic numbers and tables* (`attacks/sliders.rs`). For each square a
    magic multiplier maps every blocker arrangement to a slot:
    `index = ((occupied & mask) * magic) >> (64 - mask bits)`. Arrangements
    may share a slot only if they give the same attacks. All squares' slices
    live in one shared table of 5,248 bishop plus 102,400 rook entries (about
    841 KiB), "plain" magics with a per-square offset.
  - *Finding the magics.* Candidates are the AND of three outputs of the
    seeded generator (sparse numbers work best), drawn from
    `Rng::stream(DEFAULT_SEED, stream::MAGICS)` for the bishop squares a1 to
    h8 and then the rook squares. A candidate is kept when filling the slice
    from the scanned reference attacks produces no conflicting slot. Because
    the stream is fixed, every run finds the same numbers; a test pins them.
  - *Embedded, not searched for at start-up.* The 128 numbers the search
    finds are constants in `attacks/magics.rs`. The search itself is test
    code: a test runs it and requires exactly the embedded numbers and
    exactly the table the engine builds, so the numbers remain reproducible
    from the seed and cannot be edited by hand unnoticed.
  - *When.* The tables are built on first use behind a `LazyLock`, by
    filling each square's slice from its embedded number, which takes a few
    milliseconds. While filling, each number is checked to be a magic number
    for its mask; a wrong one stops the engine at once instead of giving
    wrong attacks.
  - `bishop_attacks`, `rook_attacks` and `queen_attacks(square, occupied)` are
    the lookups move generation uses.
  - *PEXT instead of the multiplication* (Cargo feature `pext`, since
    milestone 7; off by default). The BMI2 instruction PEXT gathers the
    bits of the occupancy that lie under the mask into the low bits of a
    number, which is a slot of the square's slice directly:
    `index = pext(occupied, mask)`. The tables hold the same attacks in
    that order, the magic numbers are not used, and everything outside
    `Entry::slot` is the same code, so the two builds find the same
    moves and count the same nodes (perft and bench).
    - Build it with
      `RUSTFLAGS="-C target-cpu=x86-64-v3" cargo build --release --features pext`,
      or any other target that has BMI2. Without BMI2 the feature is
      refused at compile time: there is no fallback at run time, and a
      program built with it does not start on a processor without BMI2.
    - It is the engine's one use of `unsafe`: the call of the intrinsic
      `_pext_u64`, sound because the code is compiled only for targets
      that have the instruction.
    - PEXT is fast on Intel from Haswell and on AMD from Zen 3, and
      slow (microcoded) on AMD before that, which is why magic
      multiplication stays the default. On the Windows workstation
      (Zen 3) perft 6 from the start position ran at 33.4 million nodes
      a second with it against 32.0 million for the magic lookup in the
      same `x86-64-v3` build, three runs each: about 4%. The search
      spends most of its time elsewhere and gains less.

- **Attack queries** (`board/attackers.rs`): `Position::attackers_to(square,
  occupied)` returns every piece of either colour attacking a square. It
  works backwards from the target: a knight attacks the square exactly when a
  knight standing on it would attack the knight, and the same holds for the
  other pieces (for pawns with the colours swapped), so six table lookups
  answer the question. The occupancy is a parameter so callers can ask "what
  if this piece were gone?". `is_attacked_by`, `checkers`, `in_check` and
  `can_capture_king` are built on it.

- **`MoveList`** (`movegen/list.rs`): a fixed array of 256 moves on the
  stack with a length, dereferencing to a slice. `as_mut_slice` lends the
  moves for reordering in place and `retain` drops moves in place,
  keeping the order of the rest, so a caller can filter or reorder a list
  without copying it into another. Generation runs millions of
  times per second in search, so it must not allocate. The largest known
  number of legal moves in any position with material a game can produce is
  218; 256 leaves room for pseudo-legal extras. FEN validation rejects
  positions with more material than that (see FEN validation), so a parsed
  position cannot overflow the list. Pushing past the capacity panics rather than
  corrupting memory.

- **Pseudo-legal generation** (`movegen/pseudo.rs`): `pseudo_legal_moves`
  lists every move that follows the pieces' movement rules, without yet
  asking whether it leaves the mover's king attacked. `is_pseudo_legal`
  answers for one move whether `pseudo_legal_moves` would list it, its
  kind included (pawns in `pawns.rs`, castling by generating the castling
  moves), so that the search can try a move from the transposition table
  safely; a test checks the two agree on every encodable move in over
  5,000 positions. Each piece type has its
  own small generator. A move to an enemy-occupied square is a `Capture`,
  otherwise `Quiet`; squares holding the mover's own pieces are masked out
  first. Every piece type, all pawn moves and castling are generated.
  `noisy_moves` and `quiet_moves` generate only the captures and
  promotions, or only the other moves, so that the main search can sort
  the captures before it pays for the quiet moves. Every generator goes
  over the same pieces and squares in the same order whatever it is asked
  for and only leaves out the moves it is not asked for (a piece's
  targets are the enemy pieces, or the empty squares, instead of every
  square but its own pieces'; pawn pushes and castling are quiet, the
  other pawn moves noisy), so each is exactly its part of
  `pseudo_legal_moves` in that list's order, which a test checks in the
  same 5,000 and more positions.

- **Pawns** (`movegen/pawns.rs`) have their own generator because their
  moves depend on colour and they move and capture differently. Pushes are
  computed for all pawns at once with bitboard shifts: a single push is the
  pawn set shifted forward and masked with the empty squares; a double push
  continues those single pushes that landed on the third rank (sixth for
  Black), so both squares must be empty. Captures use the pawn attack table
  per pawn, masked with the enemy pieces. A push or capture onto the last rank
  becomes four moves, one per promotion piece (queen first); under-promotions
  are always generated because they are sometimes the only winning or drawing
  move. En passant is generated for each pawn attacking the position's en
  passant square (found by looking from the square with the other colour's
  attack table); whether the capture is legal is left to the legality filter,
  which matters because en passant removes two pieces from one rank at once.

- **Castling** (`movegen/castling.rs`) is generated only when it is fully
  legal: the right exists, the squares between king and rook are empty, the
  king is not in check, and neither the square it crosses nor the one it
  lands on is attacked. Unlike every other move, this cannot be checked after
  the fact by looking at where the king ended up, so it is done here. When
  castling queenside the b-file square must be empty but may be attacked.
  The four castling options are small constant records, so the generator is
  one loop with no colour-specific code.

- **Legality** (`movegen/legal.rs`): `legal_moves` plays each pseudo-legal
  move on a scratch copy and keeps it unless the opponent could then capture
  the mover's king (`Position::can_capture_king`). This single test covers
  pins, king steps onto attacked squares, unanswered checks and the en
  passant capture that uncovers an attack along the rank, with no special
  cases to get wrong. It costs a make/unmake and an attack query per move;
  a pin-aware generator that avoids this can replace it later behind the
  same function, with perft as the safety net. An empty result means
  checkmate when `in_check()` is true and stalemate otherwise.

- **Perft** (`perft.rs`): `perft(pos, depth)` counts the leaf nodes of the
  legal move tree, and `divide(pos, depth)` gives the count below each first
  move. They walk the pseudo-legal moves with make/unmake on one position and
  skip moves after which the king could be captured, so they exercise move
  generation, make and unmake together. `perft_copy_make` counts the same
  tree by cloning the position for each move, which is the style the search
  uses; the two were measured against each other (see
  [TESTING.md](TESTING.md)).

## Evaluation

`src/eval/` gives a position a score without searching. Milestone 3 covers
material and piece-square tables only; other terms (mobility, king safety,
pawn structure) are candidates for later, each to be accepted by SPRT.

- **Scores** are `eval::Score`, an `i32` in centipawns (100 is about one
  pawn).
- **`Evaluator`** (`eval/mod.rs`) is the trait search calls:
  `evaluate(&self, pos) -> Score` returns the score **from the side to move's
  point of view**, which is what negamax needs, and `name()` identifies the
  evaluator. Search holds it as a trait object, so the hand-crafted evaluation
  and a neural network are interchangeable and can be played against
  each other. Evaluators add up "White minus Black" and convert with
  `eval::relative_to`.
- `Evaluator` requires `Send + Sync`, because search runs on its own thread
  and, with several search threads, they all share one evaluator. An
  evaluator that needs scratch state per search (a network's accumulators)
  must keep it outside the shared object.
- The trait takes the whole position each time and has no hooks for
  moves made or taken back. A network that updates incrementally
  (milestone 9) hands the search its weights through the default method
  `Evaluator::network()` (`None` for every other evaluator, so they do
  not change), and the search keeps the accumulators itself, one per ply
  ([NNUE.md](NNUE.md), "Accumulators in the search").

- **Material** (`eval/material.rs`): `piece_value` gives the conventional
  values in centipawns (pawn 100, knight 320, bishop 330, rook 500, queen 900,
  king 0). `material_balance` is White's total minus Black's, and the
  `Material` evaluator returns just that. It is the simplest sound evaluation
  and the baseline later terms are measured against.

- **Game phase** (`eval/phase.rs`): `game_phase` measures how much attacking
  material is left, from 0 (kings and pawns only) to `MAX_PHASE` = 24 (all
  pieces on). Knights and bishops count 1, rooks 2, queens 4; pawns and kings
  count 0. It is capped at 24 so promoted pieces cannot exceed the opening
  value. This is the usual scheme, chosen because it is cheap and well
  understood.

- **Tapered scores** (`eval/tapered.rs`): a `Tapered` is a pair of values for
  one feature, what it is worth in the middlegame (`mg`) and in the endgame
  (`eg`). `blend(phase)` gives `(mg * phase + eg * (24 - phase)) / 24`, which
  is exactly `mg` with all pieces on and exactly `eg` with none. Features
  change value as pieces come off (a central king is a liability with queens
  on and an asset in a pawn ending), and blending avoids a sudden jump at an
  arbitrary "the endgame starts here" line. The division rounds towards zero,
  so negating a pair negates the result exactly; that keeps the evaluation
  symmetric between the colours.

- **Piece-square tables** (`eval/pst.rs`): a `Tapered` bonus for each piece
  kind on each square, saying where that piece usually stands well.
  `piece_square(piece, square)` looks one up and `piece_square_balance(pos)`
  sums White's minus Black's.
  - The tables are written in the source the way a board is printed (rank 8
    at the top, from White's side) and converted at compile time to
    square-indexed arrays. A black piece uses the same table with the board
    flipped top to bottom, so the two sides are treated identically.
  - Every table is symmetric between the queenside and the kingside; a test
    enforces it.
  - The values were written for this project from general chess principles,
    not copied from another engine, and lean towards the project's style.
    They are untuned (known issue KI-8).
  - **The tables:** pawns (middlegame: take the centre and do not
    leave the d- and e-pawns at home; endgame: each step towards promotion is
    worth more than the last); knights (centre and outposts good, rim and
    corners bad); bishops (long diagonals and active squares good, back rank
    bad); rooks (seventh rank and central files); queens (small middlegame
    values so she is not drawn out early, centralised in the endgame); kings
    (middlegame: g1 and b1 best, both castled squares better than the home
    square, worse with every rank advanced; endgame: centre best).

- **The hand-crafted evaluator** (`eval/handcrafted.rs`): `HandCrafted`
  returns `material + piece_square.blend(phase)`, converted to the side to
  move's view. `HandCrafted::breakdown` exposes the parts (material,
  piece-square pair, phase, total) for inspection. It is the engine's
  baseline: it was the engine's evaluation until the first net was
  accepted (2026-12-05), and it stays as the yardstick and as what the
  search uses with `UseNNUE` off, where play is as before the net, down
  to the node count.
- **The embedded network** (`eval/nnue/embedded.rs`): the net file
  `src/eval/nnue/vyvrael-40.nnue` (197,422 bytes) is committed beside
  the module and compiled into every build (plain, avx2, pext) with
  `include_bytes!` as `EMBEDDED_BYTES`; `EMBEDDED_NAME` is
  `vyvrael-40`. `embedded()` reads it the first time it is asked for
  and hands out shares of the one `Arc<Nnue>` from then on. Its
  manifest is `docs/nets/vyvrael-40.manifest.txt`; a GPU training run
  does not repeat bit for bit, so the net is identified by its
  checksums, and a test checks the file's length and the payload
  checksum in its header against them ([NNUE.md](NNUE.md)).
- **The default evaluator** (`eval/mod.rs`): `eval::default_evaluator()`
  returns the embedded network as an `Arc<dyn Evaluator>`. `vyvrael
  bench`, `vyvrael search` and `vyvrael suite` search with it. What
  must not change when the network does names `HandCrafted` instead:
  the self-play games of `vyvrael-data datagen` and the search's own
  tests.
- **The choice in the UCI loop** is made in one place, `Engine::go`
  (`src/uci/engine.rs`). With `UseNNUE` on (the default) the search
  takes a share of the network in use: the one loaded through
  `EvalFile`, or the embedded one when `EvalFile` is empty (the
  default). With `UseNNUE` off it uses `HandCrafted`. An empty
  `EvalFile` drops the file's network and the embedded one is in use
  again; a file that cannot be used is refused and the network in use
  stays.
- **Symmetry is the main correctness test.** An evaluation has no reference
  answer to compare with, but it must not care which colour it looks at: a
  position and its colour-swapped mirror must score the same for the side to
  move. A sign error, a table read from the wrong side or a term applied to
  one colour only all break that, so the tests check it on a spread of
  positions.

## Search

Implemented in `src/search/`, which looks ahead to choose a move. This is
the core first, and then the heuristics that make a search fast. Milestone
7 added move ordering, a transposition table, null-move pruning, late
move reductions and reverse futility pruning; the small search items
then added the history heuristic, principal variation search,
aspiration windows, delta pruning, internal iterative reduction and
check extensions. Each was added on its own and accepted by an SPRT.

- **Scores** (`search/score.rs`) are the evaluator's `Score` (centipawns)
  extended with checkmate. `MATE` is 31,000 and `INFINITY`, the bound no score
  reaches, is 32,000. A position where the side to move is checkmated `ply`
  plies from the root scores `mated_in(ply) = -MATE + ply`, and the mirror
  image is `mate_in(ply)`. Counting the distance into the score makes the
  search prefer the quickest mate and, when lost, the longest defence, with no
  extra logic. Anything with absolute value at least `MATE_BOUND`
  (`MATE - MAX_PLY`) is a mate score; evaluations stay far below it.
  `moves_to_mate` converts a mate score to the signed move count UCI reports.
  `MAX_PLY` is 128.

- **Negamax with alpha-beta** (`search/negamax.rs`): `Search::fixed_depth`
  searches a position to an exact depth and returns an `Outcome` (score and
  best move). Negamax is minimax written once for both sides: a position is
  worth the best, over its moves, of the negated value of what each move leads
  to. Alpha-beta skips moves that cannot matter: `alpha` is what the side to
  move is already sure of and `beta` what the opponent can already hold it to,
  so once a move reaches `beta` the rest are not examined.
  - The search is **fail-soft**: a result outside the window is a bound on the
    true value. `Search::fixed_depth` searches the root with the full
    window, so its score is exact; iterative deepening may first try an
    aspiration window (below), and reports only a score that lands
    inside it.
  - Moves are the pseudo-legal ones (at the root from
    `pseudo_legal_moves`, below it in stages from `MovePicker`, see
    below), played on a copy of the position, and skipped if they leave
    the king capturable. The search
    never modifies the position it is given ("copy-make"); see the
    make/unmake discussion under "Board representation" for why.
  - A node with no legal move scores `mated_in(ply)` if in check and `DRAW`
    otherwise, so stalemate is never mistaken for a win.
  - At depth 0 the quiescence search takes over (below), so positions are
    not judged in the middle of an exchange.
  - The transposition table's move for the position is searched first, if it
    has one: the move that was best in an earlier, usually shallower, search
    (at the root, the best move of the iteration before). Then captures and
    promotions, most valuable victim first and by the cheapest attacker
    among equals (`ordering.rs`, the order quiescence has used from the
    start); then the quiet moves, the two **killer moves** of the ply first
    and the rest by their **history** and **continuation history** (at the
    root in generation order);
    and last come the captures and
    promotions that lose material by the static exchange evaluation, such as
    queen takes defended pawn. Below the root the moves are handed out in
    stages (`MovePicker` in `search/ordering.rs`): the table's move is tried
    before the other moves are generated, once `is_pseudo_legal` has shown
    the position has it, so a cutoff by it costs no generation or sort. The
    picker then generates and sorts only the captures and promotions
    (`noisy_moves`), tries the killers, each once `is_pseudo_legal` shows it
    is a quiet move of the position, and generates the quiet moves
    (`quiet_moves`) only after both, sorting them by their scores as they
    stand then; a cutoff at any stage saves the later ones. The root
    generates and orders every move first. The order is the same either
    way, for the same scores (a test compares the picker with the full
    sort). Ordering does not change the value alpha-beta returns, only
    how much of the tree it has to look at.
  - **Killer moves** (`Killers` in `ordering.rs`, since milestone 7): for
    each ply the search keeps the two quiet moves that most recently cut
    it off there, the newer first. A move that refutes one of the
    opponent's tries often refutes the next, since the positions differ
    by that try alone. They are kept through the iterations of one
    search and forgotten when the next begins, so a search is still a
    function of the position and the table. A killer counts only in a
    position that has it as a quiet move. The root keeps none, so that
    its move order stays the same from one iteration to the next (it
    cuts off only when an aspiration window fails high), and neither
    does quiescence search. When they were added, the first move tried
    gave 96.0% of the main search's cutoffs from the start position at
    depth 6, from 55.8% (91.9% on 2026-12-01, at `b7826d3`, with the
    pruning and reductions added since).
  - **The history heuristic** (`history.rs`; built in milestone 7,
    deferred with its SPRT undecided, and brought back with the small
    search items) orders the quiet moves that are not killers. For each
    side, origin square and destination square the search keeps a number.
    A quiet move that cuts off gains 19 times the square of the remaining
    depth, at most 1,176; the quiet moves searched before it in that node
    lose as much. Each step is reduced by the share of the limit (16,384)
    the value has already reached, so no value passes the limit and old
    results fade as new ones arrive.
    - Quiet moves are tried highest value first, and as generated where
      the values are equal, always after the killers and before the
      captures that lose material (the sort keys are in bands of
      `BAND`, far wider than any value).
    - The search changes the history below a node while it searches
      that node's moves, so the picker is not given it once: each call
      of `MovePicker::pick` hands it in, and the quiet moves are sorted
      by the values they have when they are generated, after the
      captures and the killers have been searched.
    - Like the killers the table lasts for one search. The root's quiet
      moves stay as generated: an order that changed between iterations
      would change which of two equally good root moves is found first,
      and the root cuts off only when an aspiration window fails high.
  - **Continuation history** (`ContinuationHistory` in `history.rs`, since
    milestone 11; a first try in the small search items was undecided)
    keeps the same kind of number for pairs of moves: how well a quiet move
    has done after an earlier move, each known by the piece that made it
    (colour and kind) and its destination square (`Continuation`). One
    table of 768 by 768 numbers in 16 bits (1.2 MB) serves two earlier
    moves: the opponent's last move and the side's own move before that.
    - A quiet move's score is its history plus its continuation history
      after each of the two (`QuietScores`). It stays within three times
      the limit, far inside its band. There is no earlier move at the
      root, nor for a null move.
    - At a quiet cutoff the move gains after each of the two, as in the
      history, and the quiet moves searched before it lose as much.
    - It lasts for one search, and is emptied only if it was written to.
    - Weakened play does without it: late moves are reduced there too, so
      another order would change its strength. The check of a mate uses
      it, since an order leaves nothing out.
    - The bench counts 1,137,120 nodes with it, from 1,217,496, at about 8%
      fewer nodes a second and in about 2% more time.
  - **Null-move pruning** (`null_move_cutoff` in `negamax.rs`, since
    milestone 7). Before a position's moves are searched, the search
    asks what would happen if the side to move passed
    (`Position::make_null_move`): the opponent gets the move and the
    position is searched `2.12 + 0.29 * depth` plies shallower than a
    move would be, rounded down, with a window of one point at
    beta. If even that comes back at or above beta, the position is cut
    off there: a real move will nearly always do at least as well as
    passing. It is the first part of the search that is **not exact**:
    it can change a score, which the heuristics before it could not.
    The exception to "at least as well as passing" is zugzwang, so it
    is hedged:
    - not in check, not below depth 3, not when beta is a mate score,
      and not straight after another null move;
    - only when the static evaluation is already at or above beta;
    - **not with pawns and king alone**, where zugzwang is common;
    - **with one piece left, only after verification:** the position
      is searched at the reduced depth, at least one ply, with real
      moves only, and is cut off only if that too reaches beta. "Real
      moves only" means no null move at that position and no reverse
      futility pruning either, which would answer from the same
      evaluation that allowed the null move; below it the search is
      the ordinary one.
    A mate score found behind a null move is not passed on: the cutoff
    is then worth beta. The cutoff goes into the table as a lower
    bound. When it was added, `bench 7` (then the seven positions that are
    now the quick bench) counted 1,026,110 nodes with it, from
    4,598,039.
  - **Principal variation search** (`search_later` in `negamax.rs`,
    since the small search items). The first move of a position, the
    root included, is searched with the whole window. Every later move
    is expected not to beat it, so it is first only asked, with a window
    of one point at alpha, whether it does: proving a bound costs less
    than finding the value. If the answer is no, it is final. If the
    move beats alpha without reaching beta, it is searched again with
    the whole window for its value. Outside the principal variation the
    window is already one point wide, so there beating alpha is reaching
    beta and nothing is searched again.
    - Like the rest of the search it is fail-soft: an answer of "no"
      carries a bound, which the table keeps as an upper bound.
    - Asked with a narrower window, the window-dependent prunings
      (null moves, reverse futility pruning, delta pruning) can answer
      differently, so it can change a score. A test compares the
      searches with and without it, with null moves, reverse futility
      pruning and late move reductions off and no table: the scores are
      the same and only the work differs.
    - Not at depth 1 (`PVS_MIN_DEPTH`): there every move leads to a
      quiescence search, where a bound costs hardly less than the value,
      and a move searched twice would make the search visit more
      positions than plain minimax does.
    - The private field `zero_window` of `Search`, set only by the
      tests, switches it off: the search is then the one before it, node
      for node.
  - **Late move reductions** (`search_later` and
    `late_move_reduction` in `negamax.rs`, since milestone 7). The
    moves of a position are tried best first as far as the search can
    tell, so a quiet move far down the list is unlikely to be the best.
    Such a move is first searched less deep, with a window of one point
    at alpha: "does it beat what there is?". Usually it does not, and
    the rest of its subtree is saved. If it does, it is asked again at
    full depth, and then searched with the whole window as above, so a
    good late move costs time but is not missed.
    - The reduction is `0.79 + ln(depth) * ln(moves before it) / 2.19`
      plies, rounded down, and at least one ply is always left: one ply
      for the first late moves at low depth, three for the eleventh move
      at depth 10 (ten moves before it). The logarithms come from a table of whole numbers
      (`LN_THOUSANDTHS`) and not from `ln`, so that the node counts are
      the same on every machine.
    - Not reduced: the first three moves of a position, captures and
      promotions, moves that give check, any move when the side to move
      is in check, anything below depth 3, and the root's moves.
    - Like null-move pruning it is not exact, and it changed the first
      pinned score (see "Pinned search results" in TESTING.md).
    When it was added, `bench 8` (on the seven positions that are now
    the quick bench) counted 689,789 nodes with it, from 3,030,504; a
    depth-10 search of the start position 210,921, from 1,450,092.
  - **Late move pruning** (`may_prune_late` and `late_move_limit` in
    `negamax.rs`, since milestone 11). Up to 6 plies from the horizon, the
    quiet moves of a position are not searched at all once
    `4.91 + 1.5 * depth^2` of its moves have been, rounded down: 6 at
    depth 1, 18 at depth 3, 58 at depth 6.
    - Never skipped: captures, promotions and moves that give check, any
      move when the side to move is in check, the root's moves, and the
      moves of a position that verifies a null move or whose score the
      tablebases limit.
    - Nothing is skipped while the best score so far, or alpha, is a mate
      or tablebase score. While everything tried loses by force, the next
      move may be the one that saves the game; so a skipped move never
      makes a position look like mate, which a test checks on the
      positions of random games.
    - Whether a move gives check is worked out without making it
      (`gives_check`), which is a little quicker than playing every
      skipped move on a copy of the board.
    - It makes a search of a few plies less exact: a quiet defence can be
      missed until the search is deeper (see "Pinned search results" in
      TESTING.md). Weakened play, which searches only a few plies, does
      without it (`searching_every_move`), so the strengths of `UCI_Elo`
      are unchanged by it. The checks of `Variety` use it, since they
      compare a move with the score the search found.
    - It halves the bench's nodes (2,000,080 from 4,249,489). The nodes
      left out are the cheapest ones, so fewer are searched a second, by
      about 28%, and the bench takes about 35% less time.
  - **Futility pruning** (`may_prune_futile` and `futility_margin` in
    `negamax.rs`, since milestone 11). Up to 6 plies from the horizon, a
    quiet move is not searched when the static evaluation and a margin,
    98 points and 67 more for every ply of depth left, do not come above
    alpha: the position is so far behind that a quiet move is not expected
    to make up for it.
    - The conditions are those of late move pruning, and like it weakened
      play does without it (`searching_every_move` switches both off).
    - The evaluation and the margin count as a score of the position, since
      the skipped move was not shown to be worse. That is never above
      alpha, so it only makes the bound the table keeps more careful.
    - The bench counts 1,755,572 nodes with it, from 2,000,080, at about 8%
      fewer nodes a second and in about 4% less time.
  - **Pruning by static exchange evaluation** (`may_prune_losing` and
    `exchange_margin` in `negamax.rs`, `loses_more_than` in `ordering.rs`,
    since milestone 11). Up to 6 plies from the horizon, a move that loses
    more material on its destination square than a margin is not searched:
    a capture or promotion may lose 105 points for every ply of depth
    left, a quiet move 40.
    - The conditions are those of late move pruning: not in check, no move
      that gives check, nothing while the score is decided, and not in
      weakened play.
    - Most moves are settled without working the exchange out: a move
      cannot lose more than the piece that moves is worth, less what it
      takes. On the first and last rank it can, since a pawn that takes
      back promotes as well, so there the exchange is always worked out.
    - The bench counts 1,451,111 nodes with it, from 1,755,572, at about 5%
      fewer nodes a second and in about 13% less time.
  - **The "improving" flag** (`improving` and `eval_to_compare` in
    `negamax.rs`, since milestone 11). Whether the side to move stands
    better, by the static evaluation, than when it was last to move two
    plies before, or four plies before if it was in check then. A side that
    is improving needs 56 points less of a margin for reverse futility
    pruning; for one that is not, late move pruning lets half as many moves
    through and late moves are reduced a ply more, with a ply always left.
    - In check, near the root and after two checks there is nothing to
      compare; the flag is unknown and changes nothing.
    - It needs the evaluation of every position not in check, which before
      was worked out only when a pruning asked for it.
    - Weakened play and the check of a mate do without it.
    - The bench counts 1,141,634 nodes with it, from 1,451,111, at about 9%
      fewer nodes a second and in about 14% less time.
  - **Singular extensions** (`singular_move` and `singular_candidate` in
    `negamax.rs`, since milestone 11). From depth 8 on, the table's move is
    searched a ply deeper if every other move is clearly worse. To find
    out, the position is searched without that move, about half as deep,
    with a window of one point at the table's score less 2.15 points for
    every ply of depth. If the others all stay below, the move is singular; the
    only legal move always is.
    - The table's result must be the value or a lower bound, found at most
      3 plies shallower, and not a mate or tablebase score.
    - The search without the move neither asks the table about the position
      nor writes to it, and leaves out the null move, reverse futility
      pruning and internal iterative reduction there.
    - Not in check, nor for a move that gives check, which the check
      extensions see to; not close to the fifty-move rule; and not from
      twice the root's depth on, so that a line of forced moves ends.
    - Weakened play and the check of a mate do without it.
    - The bench counts 1,265,907 nodes with it, from 1,141,634, at about 1%
      fewer nodes a second and in about 13% more time. It is kept for the
      strength it gains at equal nodes, not for speed.
  - **Correction history** (`correction.rs`, and `corrected` and
    `learn_correction` in `negamax.rs`, since milestone 11). The evaluation
    misjudges some pawn structures again and again. A table of 16,384
    entries for each side to move, found by the pawn hash, keeps the running
    average of how far the search's results were from the evaluation, and
    adds it, at most 32 points either way, wherever the search asks for an
    evaluation: the prunings, the "improving" flag and standing pat in
    quiescence.
    - A result moves the average by its depth plus one, at most 16, in 256
      parts. It is measured against the evaluation without the correction.
    - It learns only from results that contradict the evaluation, not in
      check, not when the best move captures or promotes, and not from a mate
      or a tablebase score.
    - It lasts for one search, so the same search still gives the same
      result, but the evaluation of a position now depends on what was
      searched before it.
    - Weakened play and the check of a mate do without it.
    - On the bench's positions the error it learns from shrinks from about 48
      points to 40. A limit of 64 or 128 left as much of it, and other
      weights made no difference.
    - The bench counts 1,217,496 nodes with it, from 1,265,907, at about 2%
      fewer nodes a second and in about 2% less time.
  - **The numbers to be tuned** (`Tunables` in `tune.rs`, since milestone
    11): seventeen margins, reductions and steps of the heuristics here,
    each with its value, range and step in one list.
    - In a normal build they are constants: `Tunables` is empty, its
      methods return the numbers, and nothing is stored or read.
    - With the Cargo feature `tune` (off by default) each is a value of the
      `Tunables` a search is given (`Search::with_tunables`), so searches
      with different ones can run side by side in one program, as the tuner
      needs. Each is then a UCI option too (see UCI.md, "Options of a
      tuning build"). Until one is changed the build counts the same nodes.
    - Build it in a folder of its own, or it takes the place of the normal
      program: `cargo build --release --features tune --target-dir target/tune`.
      Never use it for a release or a match of strength.
    - Where a whole number would be too coarse a step, the number counts
      hundredths, so that the search still uses whole numbers only.
    - Not in the list: the depths from which or up to which a heuristic
      works, which are too coarse to tune this way, and the numbers of
      correction history, where the calibration found no difference.
    - `Variety` and weakened play always use the numbers of a normal build.
    - **Tuned on 2026-12-25** by `vyvrael-data tune` (30,000 pairs of games
      at 50,000 nodes a move). The run and the seventeen numbers before and
      after it are in [`testing/tune-1.md`](testing/tune-1.md). The formulas
      in this section give today's numbers; the bench counts beside them are
      those of the day each heuristic was added.
    - Weakened play searches with them too, so they changed how it plays at
      some values of `UCI_Elo`; the calibration is run again before the next
      release.
    - The bench counts 1,235,925 nodes with them, from 1,137,120, at about
      5% more nodes a second and in about 3% more time.
  - **Reverse futility pruning** (`reverse_futility_cutoff` in
    `negamax.rs`, since milestone 7). Up to 6 plies from the horizon, a
    position whose static evaluation is at least 101 points above beta
    for every ply of depth left is cut off without being searched, with
    the evaluation less that margin as its score: the side to move is so
    well off that the few moves left are not expected to bring it below
    beta. Not in check and not when beta is a mate score. It is tried
    before the null move, which needs a search to say much the same of
    positions that are less clear, and like it is not exact. When it was
    added, `bench 8` (on the same seven positions) counted 406,707 nodes
    with it, from 689,789. The two share the
    position's static evaluation: whichever needs it first works it out
    and the other reads it (a local `Option<Score>` that lives for one
    node, filled by `Search::static_eval`), so a position is evaluated at most once for both.
  - **Internal iterative reduction** (`internal_reduction` in
    `negamax.rs`, since the small search items). A position 4 or more
    plies from the horizon that the transposition table knows no move
    for is searched a ply shallower: it has not been searched before, or
    its entry was replaced, so its moves are ordered by guesswork alone.
    The shallower search costs less where the order is worst and leaves
    a move in the table, which the next iteration, reaching the position
    a ply deeper, tries first. The reduction comes after the table probe
    and before reverse futility pruning and the null move, which see the
    reduced depth, and the position is stored at the depth it was
    searched to. Without a table nothing is reduced (no position would
    ever have a move from it).
    - The bench counts 4,873,072 nodes with it, from 6,413,409.
    - It ties the depth searched to the table's size: a table too small
      to remember much leaves most positions without a move and so
      searches them shallower. On the bench at depth 8 a table of one
      slot visited two thirds of the nodes of the default 16 MiB when
      this was added (`687d9ed`, before check extensions).
    - A reduced line can hide a shorter mate than the one an iteration
      finds, which is why a mate is checked before deepening stops (see
      "The check of a mate" below).
  - **Check extensions** (`check_extension` in `negamax.rs`, since the
    small search items). A position below the root whose side to move
    is in check is searched a ply deeper (the root is searched to the
    depth asked for). The extension is added on entry to the node,
    before the test for the horizon, so a position in check is never
    left to the quiescence search from the main search, and before the
    table probe, so it is stored at the depth it was searched to.
    - A check leaves few replies and often starts something forcing; at
      the usual depth the line would end a ply short of its point, and
      the quiescence search looks at nothing quiet after the evasion.
    - The depth does not always fall along a run of checks: where every
      evasion gives check as well (cross-checks), every position is
      extended and the depth stays level. What ends the search there is
      `MAX_PLY` and repetition, as anywhere else; where the evasions give
      no check, the side giving the checks still loses a ply every two
      plies.
    - It is not restricted (by the exchange value of the check, say):
      with a queen or rook loose nearly every move can be a check, and
      two pinned endings take four to five times the nodes. The bench
      counts 5,248,883 nodes with it, from 4,873,072.
  - **Correctness is tested against plain minimax**, which has no pruning to
    get wrong: on nine positions, two or three plies deep, the two must return
    the same score, and the move alpha-beta names must lead to that score.

- **Draws** (`search/draw.rs`): inside the tree a position is scored `DRAW`
  at once when it is drawn by rule, which both saves work and stops the
  search walking in circles.
  - *Insufficient material:* bare kings, or one knight or bishop in total.
    Deliberately conservative: wrongly claiming a draw is far worse than
    missing one.
  - *Repetition:* the position's hash already occurred. `Search` keeps the
    hashes of the game so far (given with `with_history`) followed by the
    path from the root. One earlier occurrence counts, although the rules
    need three in all: a position that can be repeated once can be repeated
    again. Only positions with the same side to move and within reach of the
    halfmove clock are compared.
  - *Fifty-move rule:* a halfmove clock of 100, unless the side to move is
    checkmated, because a mate delivered on the hundredth ply still wins.
  - The root is never scored as drawn, since a move must still be returned
    there.

- **Principal variation.** `Outcome::pv` is the line of best play the score
  comes from, starting with the best move. `Search` keeps one line per ply (a
  "triangular" table): a node that finds a new best move stores that move
  followed by its child's line. The line is shorter than the depth when it
  ends in a mate or a draw. It is what UCI reports as `pv`, and it is also a
  check on the search: playing it out must reach a position whose quiescence
  value is the reported score (the line stops where quiescence search takes
  over and does not list the captures played beyond it).

- **Limits and stopping** (`search/limits.rs`). `Limits` holds an optional
  depth, node count, deadline and mate distance (`Limits::mate`, UCI
  `go mate`: stop once an iteration shows a mate in that many moves or
  fewer for the side to move); the search stops at whichever comes first.
  `Search::with_root_moves` restricts the root to some moves (UCI
  `searchmoves`); such a search does not store the root in the table.
  A weakened search uses neither.
  A stop flag (an `AtomicBool` given with `with_stop_flag`) lets another
  thread end a running search, which is how UCI `stop` works. A deadline
  cell (`DeadlineCell`, given with `with_deadline_cell`) lets another
  thread set or move a deadline while the search runs, beside the one in
  `Limits`; the earlier of the two applies (`earlier_deadline`, which the
  weakened search also uses between moves). It holds nanoseconds since it
  was made in one `AtomicU64` (`u64::MAX` for none), so it needs no lock.
  It is how a search started without a clock is given one later (UCI
  `ponderhit`). A search with no cell, or with one never set, visits the
  same nodes as before. The weakened search (`weakened_move`) and the
  checks of `Variety` (`varied_move`) take such a cell too
  (`Option<&DeadlineCell>`), so a deadline set later reaches them;
  `split_deadline` is the ordinary search's
  two thirds of a deadline when `Variety` applies.
  - The node limit is exact: the search stops at the first node beyond it.
    The flag and the clock are read once every 1,024 nodes, because reading
    them at every node would cost more than the search.
  - Once any limit trips, a latch makes every node return immediately. The
    recursion unwinds normally, so the repetition history is restored exactly
    (the position itself is never modified); values returned on the way out
    are ignored.
  - A stopped search is incomplete. `fixed_depth` then reports only the root
    moves it finished. Iterative deepening (next) discards an unfinished
    iteration entirely and keeps the last complete one.
  - Use depth or node limits for anything that must be reproducible. Time
    limits depend on the machine.

- **Iterative deepening.** `Search::iterate` searches depth 1, then 2, and so
  on until a limit is reached, calling a `report` callback with a `Report`
  (depth, selective depth, score, nodes, elapsed time, how full the
  transposition table is, principal variation)
  after each completed depth, and returns the outcome of the deepest one that finished.
  - The selective depth is the deepest ply the iteration visited,
    quiescence included. The search writes it and never reads it, so it
    cannot change what is searched.
  - It looks wasteful, but each level of the tree is many times larger than
    the last, so repeating the shallow levels costs little. In return the
    search can be stopped at any moment and still has a complete answer,
    which is what playing to a clock needs. The earlier iterations
    also feed move ordering, through the transposition table's move
    (since milestone 7).
  - The first iteration is shielded from the limits, so there is always a
    move to play (`Shield` in `negamax.rs`). The node limit does not
    apply to it, and the stop flag and the clock are looked at only once
    per 65,536 nodes (`FIRST_DEPTH_CHECK_INTERVAL`), never before its
    first node: an ordinary first iteration, of some thousands of nodes
    at most, is over before the first look and so always completes, while
    one that takes tens of milliseconds or more (very many captures, all
    played out by quiescence) is cut short. Its outcome is then the best
    of the root moves that were finished; if the first root move itself
    was cut short, it is that move (the first in the ordering: the
    table's move or the best capture) with the static evaluation as its
    score. An interrupted first iteration is not reported.
  - An interrupted later iteration is discarded.
  - **Aspiration windows** (`search_aspirated` in `negamax.rs`, since
    the small search items). From depth 4 (`ASPIRATION_MIN_DEPTH`) an
    iteration expects a score close to the one before, so the root is
    first searched with a window of 23 on each side of it
    (`ASPIRATION_WINDOW`); a narrower window cuts off more. If the score
    falls outside, the side it missed on is widened from the score
    returned, by a step that doubles each time (46, 92, ...), and the
    root is searched again, until the score lands inside the window.
    - A step past 1,000 (`ASPIRATION_MAX_STEP`), or a mate score, opens
      that side completely. After a mate score the next iteration is
      searched with the whole window.
    - The root fails soft like every other node: a search that missed
      low has only an upper bound and its first move, and is not stored
      in the table, whose move from the search before is the better
      guess for the next; one that missed high stops at the move that
      did and stores it as a lower bound, so that move is tried first.
    - Only the search that lands inside the window is reported. A limit
      that stops a widened search discards the iteration, as above.
    - Like principal variation search it can change a score through the
      window-dependent prunings; a test compares the searches with and
      without it, with null moves, reverse futility pruning and late
      move reductions off and no table, and finds the same scores. The
      private field `aspiration` of `Search`, set only by the tests,
      switches it off.
  - It ends early when the root has no legal move, when a forced mate
    has been found within the depth searched and checked (below), since a
    deeper search cannot find a shorter one, and when the mate asked for
    with `go mate` has been found.
  - **The check of a mate** (`check_mate` in `negamax.rs`, since the
    KI-16 fix). A mate within the depth is the shortest only if the
    search was full width, and the reductions and prunings are not:
    internal iterative reduction, late move reductions, the null move,
    reverse futility pruning, late move pruning, futility pruning and
    pruning by exchange can all search a shorter mate's line too shallow
    to see it, or not at all (from `8/3k4/8/3K4/8/8/8/7Q w - - 0 1` deepening
    with a table found a mate in 4 at depth 7 and stopped, where there is
    a mate in 3; that was known issue KI-16). So before deepening stops
    the root is searched once more to the same depth, with the whole
    window and all seven switched off, and the table ordering moves but
    settling none, since its entries come from the searches that pruned
    (a null move's cutoff is stored as a bound at the full depth). That
    search sees every line to the depth, and its value is exact there.
    - If it agrees, the iteration's outcome is kept, move and all, and
      the search ends. If it finds a shorter mate, that outcome is
      reported again for the same depth and taken instead; a mate within
      the depth then ends the search, anything else lets it deepen on.
      If a limit cuts the check short, the iteration's mate stands.
    - It searches only lines that could still beat the best mate in the
      window: a position `ply` plies from the root can at best mate on
      the next ply and at worst be mated now, so a window outside that
      returns at once (mate distance pruning). Once the first root move
      has shown the mate again, that leaves little to search. Only the
      check does this, so the ordinary search is unchanged: the bench
      counts the same 5,248,883 nodes, none of its positions having a
      mate within its depth.
    - Check extensions and principal variation search stay on, being
      exact (an extension only searches deeper). A mating move on the last
      ply is played by the main search at depth 1, and the quiescence
      search scores the mated position: in check it tries every evasion
      and delta pruning leaves them alone.
  - Without a transposition table, iterating to depth N gives exactly the
    result of a direct depth-N search up to depth 3, before aspiration
    windows start; a test relies on that. With a
    table (below) the earlier iterations leave what they found, which is
    the point of iterating, and the node counts differ.
- **Transposition table** (`search/tt.rs`, since milestone 7). The same
  position is reached by many move orders and by every iteration. The
  table keeps, by position hash, how deep a position was searched, the
  score, whether the score is the value or only a lower or an upper
  bound on it, and the best move.
  - The main search asks the table after counting the node. A result at
    least as deep as is needed settles the position if it is the value,
    or a bound that already lies outside the window. The quiescence search does not ask, and the
    root asks only for its move, never for a result. After searching,
    the node stores what it found; the root stores its best move.
  - It is an array of buckets of four 16-byte slots (64 bytes, a cache
    line), and the low bits of the hash choose the bucket. A slot holds the
    whole hash and one 64-bit number with the move, score, depth, bound and
    age, the form that several threads can share without `unsafe`
    (milestone 13).
  - A new result takes the slot its position already has, or an empty one,
    or the one worth least: its depth less 8 for every search begun since
    it was stored (`AGE_PENALTY`; a customary kind of rule, to be tuned at
    the end of milestone 11). The same position searched deeper is not
    displaced; it only counts as this search's from then on. Before
    milestone 11 there was one slot for a hash and no age, so a shallow
    result took the place of a deep one of another position.
  - Mate scores count plies from the root, so they are stored as
    distances from the position and turned back for whoever asks.
  - A stored result ignores how the position was reached. So it is not
    used from 90 half-moves without progress on, where the fifty-move
    rule makes the count matter; repetitions are looked for before the
    table is asked. What remains is the usual small risk of a value
    found on one path being wrong on another.
  - A cutoff from the table ends the line there, so the principal
    variation the engine prints can be shorter than the depth.
  - `Search::with_table` lends a table to a search; without one the
    search is as before. The engine keeps one table for a game (sized by
    `Hash`, emptied by `ucinewgame` and by the button `Clear Hash`) and lends it to every full-strength
    search; `bench`, `search` and `suite` use a new one for each
    position. The weakened search and the checks of a varied move use
    none, so limited-strength play is what it was.
  - A search with a table depends on what the table held, so it is a
    function of the searches before it and no longer of the position
    alone. The same commands in the same order still give the same
    result.
- **Static exchange evaluation** (`search/see.rs`, `search::see`). What a
  move wins or loses on its destination square if both sides go on
  capturing there, cheapest piece first, each free to stop when going on
  would cost it. It is worked out on bitboards without making a move: the
  balance after each capture is noted, then the list is walked back.
  - Sliders behind a piece that has captured join in (x-rays), a pawn
    that captures onto the last rank becomes a queen, en passant removes
    the pawn it takes, and a king captures only what is not defended.
  - Its values are its own (`exchange_value`): knight and bishop are
    equal, so that bishop takes defended knight is an even trade.
  - Pins and checks are not looked at. It is an estimate for ordering
    and pruning, not a search.
- **Statistics** (`search/stats.rs`). The search counts its beta cutoffs
  and how many of them the first move tried gave, in the main search and
  in quiescence, the quiescence positions and those cut off as they
  stood, and the transposition table's probes, hits and cutoffs
  (`SearchStats`, read with `Search::stats`). Like the selective
  depth they are written and never read by the search, so counting them
  cannot move a node count; they are always counted, and shown only when
  asked for. The share of cutoffs given by the first move is the measure
  of move ordering that milestone 7 works on.

- **Quiescence search.** A static evaluation only means something in a quiet
  position. Evaluating at a fixed depth would count a queen that has just
  taken a defended pawn as a pawn won, because the recapture lies beyond the
  horizon. So when the main search runs out of depth it continues with
  captures and queen promotions only, until nothing is left to take.
  - The side to move may always decline to capture, so its static evaluation
    is a floor under its score ("standing pat"). If that floor already
    reaches `beta`, the node is cut off at once.
  - In check there is no standing pat: every legal move is searched, and
    having none is checkmate. This is also why a mate whose last move gives
    check is seen one ply earlier than the nominal depth.
  - It has no depth limit. Captures cannot continue for ever, and a ply cap
    (`MAX_PLY`) is the backstop.
  - Not in check and with no legal move at all, the position is stalemate
    and scores `DRAW`. This is tested before standing pat, because the side
    that cannot move is usually far behind and the evaluation would call the
    position won for the other side. Generating moves at every node only for
    this would cost about a fifth of the search's speed, so a glance at the
    bitboards comes first: when the king is not in check, a pawn or knight
    that shares no rank, file or diagonal with its own king cannot be pinned,
    so one with a square to go to proves there is a legal move. Moves are
    generated for the test only when no such piece exists. Otherwise, out
    of check, only the captures and promotions are generated
    (`noisy_moves`), since only they can be tried; the moves already
    generated for the stalemate test are used as they are. Either way the
    captures and queen promotions come out in the same order, so the
    positions visited are the same.
  - Of the draw rules only insufficient material is checked here, because a
    capture can leave bare kings. Captures cannot repeat a position and they
    restart the fifty-move clock. The quiet moves that get out of a check can
    do neither, and quiescence does not test them for repetition or the
    fifty-move rule; the main search does, one ply deeper.
  - **Captures are tried most valuable victim first** (`search/ordering.rs`),
    with the least valuable attacker breaking ties and promotions counted as
    the material they gain. Alpha-beta returns the same value in any order,
    but the cost differs enormously: with captures in generation order one
    busy middlegame position (Kiwipete) took more than 20 million nodes to
    resolve, against 3,067 with this ordering, for the same value wherever
    both finished. So unlike the move ordering of the main search, which
    milestone 7 added by SPRT, this ordering is part of the core: without
    it the search does not finish. Out of check the moves that are not
    captures or queen promotions are dropped from the list in place, and
    `QuiescencePicker` hands the rest out one at a time: each time the
    first of those left with the highest key, moved to the front of the
    others. That is exactly the order of a stable sort, without filling a
    sort buffer, and a node that cuts off on its first move orders nothing
    more. In check every move is sorted once.
  - **Captures that lose material are left out** when the side to move is
    not in check (since milestone 7): those whose static exchange
    evaluation is below 0. Standing pat already says the position may be
    left as it is, and a capture that loses material is not a way to show
    that it is better than that. A capture of a piece worth at least the
    capturing one cannot lose and is not worked out. In check every move
    is tried, so a check is never mistaken for mate. Unlike ordering,
    this can change the value quiescence returns: an exchange that loses
    on its square can still win elsewhere, by a discovered attack for
    one. That is the price of every such pruning, and its SPRT is the
    judge of it.
  - **Captures that cannot reach alpha are left out** (delta pruning;
    built in milestone 7, deferred with its SPRT undecided, and brought
    back with the small search items). If the standing-pat score, the
    most the capture can win at once (the piece taken, and what a
    promotion adds, in the values of the static exchange evaluation,
    `ordering::gain`) and a margin of 207 (`DELTA_MARGIN`) together do
    not exceed alpha, the capture is not searched, and the position is
    reported as worth no more than that sum, or than the largest score
    that is not a mate (`MATE_BOUND - 1`) if the sum passes it, which
    only a network's evaluation can make it do. The margin is for what a
    capture does beyond the material: the evaluation's piece values and
    piece-square tables differ from the exchange values.
    - A capture that gives check is searched all the same. The reply to
      a check is forced, so such a capture can win a second thing with
      the next move; one of the pinned searches gave another score and
      line until checks were exempt (Position 4, where queen takes
      bishop with check wins the rook in the corner as well).
    - In check there is no standing-pat score and nothing is pruned.
    - The test comes after the move is made, since whether it gives
      check is asked of the position after it; a pruned capture is made
      but not counted as a node.
    - Like the rule above it can change the value quiescence returns: a
      capture can be worth more than its victim and the margin by what
      it threatens. Its SPRT is the judge of that too.
  - No other pruning is used in quiescence: alpha-beta, standing pat
    and these two are all.

### Playing below full strength

`search/weaken.rs`, for the UCI option `UCI_LimitStrength`.

A weakened engine should make plausible mistakes, not random moves.
`weakened_move` therefore:

1. scores **every** root move, each with its own full-window search, to a
   shallow depth (a weaker player sees less far), which gives every move an
   exact score, not only the best one. This is done in passes, like
   iterative deepening: all moves one ply deep, then all moves two plies
   deep, up to the depth of the setting. The first pass follows the rule
   of the ordinary search's first depth (`Search::with_first_depth_rule`): a
   node limit does not apply to it, and the clock and `stop` are looked
   at only once per 65,536 nodes, within each move's search (by that
   move's own count) and between moves (by the pass's count), so an
   ordinary first pass always completes. A very long one (very
   many captures) is cut short, and the choice is then made among the
   moves it scored, or is the move the ordinary search tries first if it
   scored none. The clock, a node limit or `stop` cut a later pass short,
   and a pass cut short is thrown away. So the choice is made from scores
   that all look equally far ahead, however little time there is, except
   where even one ply is too long;
2. adds to each score a random error between minus and plus `noise`
   centipawns, the sum of two uniform draws, so small errors are common and
   large ones rare;
3. plays the move with the best misjudged score, and reports its true score
   and the depth of the pass the choice was made from. A first pass cut
   short reports depth 0, and if it scored no move, the static evaluation
   of the position as the score.

The error is bounded, so a blunder larger than twice the noise cannot
happen: the engine may prefer the second-best quiet move, but it does not
leave a queen hanging unless the noise is that large. Forced mates are
judged exactly, for and against.

`Weakening::for_elo(elo)` maps a rating from `ELO_MIN` (850) to
`ELO_MAX` (2030) to a depth and a noise through a table of thirteen
weakenings measured for 0.4.0 with the network on (`CALIBRATION` in
`search/weaken.rs`). The points are grouped by depth: two plies 850 to
1210, three 1350 to 1690, four 1700 to 1830, five 1880 to 1960, six 1980
to 2030. A rating gets the depth of the deepest group whose range holds
it and a noise interpolated in a straight line between the two points of
that group around it, rounded towards more noise. The deepest-group rule
matters only when ranges overlap, as they did in earlier calibrations (a
deeper search with much noise rating below a shallower one with little);
in this one they do not. Between the ranges (1211 to 1349, 1691 to 1699,
1831 to 1879, 1961 to 1979) no group's range holds the rating, and it
gets the weakening of the point below. A higher rating never gets a
shallower depth, nor more noise at the same depth, and nothing is
extrapolated. `ELO_MIN` and `ELO_MAX` are read from the table;
`ELO_DEFAULT` is 1360 (three plies, 147 centipawns). The ratings are on
the scale of Ladder Baseline 4, the reference ladder (see
[UCI.md](UCI.md), "Limited strength"). **The calibration is
provisional:** the points were chosen for the search of 0.4.0 with the
network `vyvrael-40`, and measured with the released 0.4.0 file against
Baseline 4 (TESTING.md, "Calibration of `UCI_Elo` against Ladder
Baseline 4 (2026-12-08)").
Weakened play searches with the evaluation in use, as the full-strength
search does, so with `UseNNUE` off it uses the hand-crafted evaluation
and plays well below the table's numbers (not measured for 0.4.0).

The generator is handed in by the caller, and one error is drawn from it
per root move before any searching, so the errors are a function of the position and the
seed alone. Which pass they are applied to depends on the limits: with a
node limit, or time that is never used up, a weakened game is reproducible
with a fixed `Seed`; with a clock that cuts passes short it is not.

Scoring the position after a root move uses `Search::reply_value`, which
treats that position as a node inside a search and not as a root: a
position drawn by rule is worth a draw, and a mate is counted from the
position before it.

### Variety in the opening

Implemented in `search/variety.rs`. At full strength the same position
searched to the same depth gives the same move, so self-play and a bot
repeat their games. `varied_move` lets the engine play, in the first 12 full
moves (`VARIETY_FULL_MOVES`), a move within `Variety` centipawns of the best
instead, at random and weighted towards the best. It runs after the
ordinary search, from its outcome and the depth D it reached:

1. **Cheap scores.** Every root move is scored by quiescence search alone
   (`reply_value` at depth 0). A move is worth checking if that is within
   `Variety` plus 100 centipawns of the best cheap score; quiescence
   misjudges quiet moves, so the margin is generous.
2. **The second check.** Each move worth checking, most promising first,
   is searched exactly to the best move's depth (`reply_value` at D − 1
   after the move). It is kept only if that score is within `Variety` of
   the best move's score and is not a mate. Once a limit or `stop` cuts a
   search short, no further move is checked, and an unchecked move is never
   played.
3. **The choice.** Among the best move and the kept ones, each is weighted
   by `(Variety + 1 − loss)²`, so the best move has the largest weight and a
   move exactly `Variety` worse the least. One number is drawn from the
   generator per choice, however many moves were checked.

It is not used when the best score is a mate, for or against, or when
there is no move. `split_limits` shares the move's budget: when `Variety`
applies, the ordinary search gets two thirds of the time and node limit and
the checks the rest, so that a varied move is checked as deeply as the best
one was found; a depth limit stays with the search and the checks then run
to completion, which keeps a fixed-depth run reproducible.

This is strength-affecting randomness, from the same generator as weakened
play (see the randomness table below), and it weakens play on purpose, so
it is off by default and exempt from the SPRT rule.

## UCI

Implemented in `src/uci/`, the protocol layer; every command
and option is listed in [UCI.md](UCI.md).

- **Parsing** (`uci/command.rs`): `parse(line)` turns a line into a
  `Command`. It knows the grammar and nothing about chess, so it is tested
  without an engine. It is forgiving where the protocol asks for it: words
  before the first known command are skipped and unknown `go` words ignored.
- **Output** (`uci/output.rs`): `info_line`, `bestmove_line`,
  `bestmove_ponder_line` (`bestmove X ponder Y`) and `score_text` build the
  lines the engine sends.
- **Win, draw and loss** (`uci/wdl.rs`): `wdl` turns a score into three
  chances per thousand by a fixed model (two logistic curves, constants
  `WDL_HALF` and `WDL_SPREAD`), not fitted to any games. Its exponential
  uses only additions, multiplications and divisions, so the figures are
  the same on every platform.
- **Time management** (`uci/time.rs`): `time_for_move` gives a move an equal
  share of the remaining time (over `movestogo`, or 30 moves) plus three
  quarters of the increment, capped at what is on the clock less the
  overhead, which is the UCI option `Move Overhead` (30 ms by default). A
  clock at or below the overhead gets no time, so the move comes from the
  first depth, which the search completes unless it is a very long one
  (see "Search" above, on the first iteration). `limits_for` combines
  it with `depth`, `nodes`, `mate` and `infinite` into the search's
  `Limits`. A ponder search (`go ponder`) is started with the deadline
  taken out; at `ponderhit` the engine calls `limits_for` again with the
  `go ponder`'s parameters and the moment of the hit, and gives the
  search that deadline through its deadline cells (see "Pondering"
  below). The scheme is deliberately plain: schemes that
  react to the search change playing strength, so each needs an SPRT.
  Milestone 7 added none; see "Ideas for later" in
  [ROADMAP.md](ROADMAP.md).
- **Options** (`uci/options.rs`): `Options` holds the value of every UCI
  option. `Options::declarations()` gives the `option` lines for `uci` and
  `Options::set(name, value)` checks and stores a value. A button
  (`Clear Hash`) has no value: `Options::button(name)` recognises it and
  the engine does what it stands for. An option exists only in that one
  file, so what the GUI is shown and what the engine accepts cannot drift
  apart. A test sets every declared option that has a value to its
  declared default and requires that nothing changes.
- **The engine** (`uci/engine.rs`): `Engine` owns the current position, the
  hashes of the positions the game went through, and the running search.
  `Engine::handle(line)` acts on one line; `run(input, out)` is the loop the
  binary uses.
  - **Two threads.** The thread that calls `handle` reads commands. `go`
    copies the position and history and starts the search on a second
    thread, so `stop`, `ponderhit`, `isready` and `quit` are answered
    while the engine thinks. They share the output, behind a mutex,
    written one whole line at a time and flushed; the transposition
    table, behind a mutex, which a full-strength search holds while it
    runs; the stop flag, an `AtomicBool` the search reads every 1,024
    nodes; the `hold` flag (below); and, for a ponder search, two
    deadline cells that `ponderhit` sets.
  - **One search at a time.** `stop`, `quit`, `ucinewgame`, `position` and a
    second `go` all end the running search and wait for its `bestmove`
    before doing anything else, so there are never two.
  - **Untrusted input.** A move in a `position` command is looked up with
    `movegen::find_legal_move`; an illegal one, or a bad FEN, refuses the
    whole command and leaves the position as it was. Nothing illegal reaches
    `make_move`.
  - **`go infinite`** (and a `go` with no limit at all) answers only after
    `stop`, as the protocol requires, even when the search itself ended at
    once. The search thread holds its `bestmove` while a flag the engine
    shares with it (`hold`) is raised.
  - **Pondering.** `go ponder` starts a search with no clock, with `hold`
    raised and two deadline cells (`search::DeadlineCell`): one for the
    ordinary search, and one for the checks of a varied move and for a
    weakened search, which get the whole of the time.
    `ponderhit` works out the time a plain `go` would get at that moment
    from the `go ponder`'s parameters (kept as `Pondering`), counted from
    the `ponderhit`, sets the cells (the search's to two thirds when
    `Variety` applies), then lowers `hold` unless a plain `go` would also
    hold the answer until `stop` (`infinite`, or no limit at all). Nothing is restarted: the search keeps what it has found. A
    ponder miss is `stop`, then a new `position` and `go`. With the option
    `Ponder` on, a full-strength `bestmove` names the second move of its
    line as the reply to ponder on (`bestmove_ponder_line`), except while
    `Variety` applies.
  - **Limited strength.** With `UCI_LimitStrength` on, `go` runs
    `search::weakened_move` instead of the ordinary search. The engine keeps
    one generator, `Rng::stream(seed, stream::STRENGTH)`, on the command
    thread. Each weakened search gets a generator of its own, seeded by one
    draw from it, so the random sequence of a game depends on the commands
    and not on how far each search got. A `go ponder` draws as a `go` does
    and `ponderhit` draws nothing, so a ponder hit uses the same numbers as
    a plain `go` and a ponder miss (its `go ponder`, then `stop` and a new
    `go`) one draw more; a game with pondering is replayed by the same
    commands, its ponder searches included. Pondering adds no use of
    randomness of its own. Full-strength play draws from it
    only when `Variety` applies, one draw per `go`, for the choice's own
    generator (see "Variety in the opening"); with `Variety` 0 it never
    does. `ucinewgame` restarts the generator and logs its seed: the chosen
    `Seed`, or with `Seed` 0 a new entropy seed. Either way one logged
    number replays one game, including the later games of a session, which
    is how match tools play.
  - **Bytes, not text.** `run` reads lines as bytes and replaces what is
    not valid UTF-8, so a stray byte spoils one line and not the session.
  - **End of input** without `quit` lets a running search finish and report,
    so a script that pipes commands in gets its answer.

## Command line and bench

- **Command line** (`cli.rs`): `cli::run(args, out, err)` implements the
  binary's commands against any pair of writers, so tests run it on in-memory
  buffers and `main.rs` is only a few lines. With no arguments the binary
  does not call it at all: `main.rs` starts the UCI loop instead (see "UCI"
  above). `perft <depth> [--divide | --copy-make] [FEN]` prints node counts
  on stdout and timing on stderr. `eval [--net FILE] [FEN]` prints the hand-crafted
  evaluation and its parts (seven lines), and always under them the
  score of a network (three lines, `eval::network_report`): the
  embedded network's, or with `--net` that of the one in the net file.
  `search <depth> [--stats] [FEN]` runs iterative deepening
  with `eval::default_evaluator()`, the embedded network,
  to a fixed depth and prints one line per depth and the best move, with
  timing on stderr so that stdout is identical on every run; `--stats`
  adds the lines of `search::stats_lines`.
  `bench [depth [threads [hash]]] [--net FILE | --random-net HIDDEN | --hand-crafted]`
  runs `bench::bench_with_hash`, which searches with the embedded
  network, and prints `<nodes> nodes <nps> nps`; the
  hash size is the size of the table each position gets (16 MiB if not
  given), and the threads, of which there is one, change nothing. With
  `--net FILE` or `--random-net HIDDEN` it runs `bench::bench_with` with
  another network as the evaluator: the one in the net file, or the
  stand-in `bench::random_net`. With `--hand-crafted` it runs
  `bench::bench_with` with `HandCrafted`, the search of `UseNNUE` off;
  that flag cannot be combined with the other two. `suite <file>`
  with `--depth`, `--nodes` or `--movetime` reads an EPD file and gives it
  to `suite::run` (to `suite::run_repaired` with `--repair`), which
  searches with the embedded network too. Exit status 2 means the command line was not
  understood, 1 that a file could not be read.

- **Bench** (`bench.rs`): `bench(depth)` searches the fixed positions of
  `BENCH_POSITIONS` to `depth` at full strength with
  `eval::default_evaluator()`, the embedded network, each as a new search with
  iterative deepening, no time limit and a new transposition table of the
  default size (`bench_with_hash` takes another size), and returns the
  nodes visited and the time taken. Nothing random is involved, so the
  node count is a function of the search and the network alone;
  `tests/bench.rs` pins it
  at `BENCH_DEPTH` (9, over forty positions), and also pins the count of
  `quick_bench`: `QUICK_POSITIONS`, the seven positions of the bench
  before queued task 2, at `QUICK_DEPTH` (4). `bench_positions` runs the
  same workload over any list of positions, and `bench_with` and
  `bench_positions_with` run it with an evaluator handed in, which is how
  another network is timed and how `--hand-crafted` searches.
  `random_net(hidden)` is the stand-in network for
  timing, of small random weights from stream `stream::BENCH_NET` of the
  default seed: the same on every run and machine, so the node count
  with it compares the integer arithmetic of two builds. `tests/bench.rs`
  pins the quick bench's count with it at 16 hidden units (50,703).
  - **The counts** since the first net was accepted (2026-12-05): the
    bench counted 4,345,701 nodes with the embedded network and the
    quick bench 16,317; with the hand-crafted evaluation 5,248,883 and
    22,887, as before the net. The table's buckets (milestone 11) made
    the two larger ones 4,249,489 and 5,374,905, and late move pruning
    all four 2,000,080, 7,930, 2,400,248 and 7,544. With futility pruning
    they were 1,755,572, 7,576, 2,133,663 and 7,274, and with pruning by
    exchange 1,451,111, 6,528, 1,874,664 and 6,222. With the "improving"
    flag they were 1,141,634, 5,816, 1,296,110 and 5,711. Singular
    extensions made the two larger ones 1,265,907 and 1,428,722, and left
    the quick ones, too shallow for them. With correction history they were
    1,217,496, 5,801, 1,504,086 and 5,719, with continuation history
    1,137,120, 5,844, 1,503,535 and 5,717, and with the tuned numbers they
    are 1,235,925, 6,361, 1,693,280 and 7,421; `tests/bench.rs` pins all
    four. The counts given under "Search" above are of
    the hand-crafted search, as each was recorded.
  - **Speed** with the trained net, measured 2026-12-05 on the Windows
    workstation with the avx2 build of commit 6a0a6ae: about 3,332,438
    nodes a second, about 68% of the hand-crafted search's (4,934,000).
    The plain and pext builds are not measured with the trained net.

## Data tooling (`vyvrael-data`)

The tool crate of milestone 8, a library (`vyvrael_data`) and a thin
binary on the engine crate. It reads game collections and builds what
the engine and its tools use from them; nothing it writes is committed.
Reading and building use no randomness: every selection is
deterministic. The self-play games of milestone 9 (`datagen.rs`) draw
their openings from streams of a fixed seed, as the tuner of milestone 11
does (`tune.rs`), and the trainer's records (`records.rs`) their order from
another. Either way the same input and
arguments give the same output.

- **Command line** (`cli.rs`): `cli::run(args, input, out, err)` returns
  the exit status, 0, 1 for a command that could not be carried out and
  2 for a command line that was not understood, as the engine's commands
  do. A command given `-` for its input reads standard input, so that
  Lichess's compressed files are piped in (`zstd -dc FILE |
  vyvrael-data ...`).
- **PGN** (`pgn.rs`): `parse_tag` reads a tag pair (`\"` and `\\`
  escapes); `parse_movetext` reads the main line's moves in SAN, as
  written (with their marks, `!`, `?`, `+`, `#`, which `find_san_move`
  reads past), and the result, passing over comments (`{...}`, `;` to the
  end of the line, where Lichess keeps `[%eval]` and `[%clk]`), escape
  lines starting with `%`, variations, annotation glyphs and move numbers
  (`12.`, `12...`, `12.e4`). An unclosed comment, a `}` that closes none,
  unbalanced or too deep variations, a null move (`--`), a token or
  comment over its limit (`MAX_TOKEN`, `MAX_COMMENT`,
  `MAX_VARIATION_DEPTH`), or a move or variation after the result is an
  error for that game; white space and comments after the result are not.
- **Games** (`games.rs`): `GameReader` reads a PGN file as a stream, one
  game in memory at a time. A game is its tag lines and the movetext up to
  the next tag line outside a comment, or up to a blank line after its
  result (so games without tags are told apart too); a comment may hold
  blank lines and a line starting with `[`. Whether a comment is open is
  followed on the raw bytes of every line, readable or not, so a damaged
  game still ends where it should. A game that cannot be read (not UTF-8,
  a line or game over `MAX_LINE` or `MAX_GAME`, a bad tag or movetext) is
  returned as `Skipped`, with the number of the line it starts on and the
  reason, and reading goes on at the next game. `Game::replay(max_plies)` plays the main line
  out from the start position (or a `SetUp` game's `FEN`) with
  `find_san_move`, giving each position and the move played from it; a
  move that is not exactly one legal move is an error at its ply, and
  moves beyond `max_plies` are not looked at.
- **Filters** (`filter.rs`): `Filter::check` keeps a game by its tags
  alone, before any move is played out: rated (`Event` starting `Rated `)
  standard chess from the start position, finished (`1-0`, `0-1` or
  `1/2-1/2`) normally or on time, both players rated at least `min_elo`,
  at one of the `speeds` and, unless `include_bots`, no player titled
  `BOT`. The speed follows Lichess's rule: base time plus 40 times the
  increment, under 30 seconds ultrabullet, 3 minutes bullet, 8 blitz, 25
  rapid, else classical; `-` is correspondence. A game whose result after
  its moves is not its `Result` tag's is turned down too. A missing or
  unreadable `Result`, `Termination`, `Event`, `WhiteElo`, `BlackElo` or
  `TimeControl` tag turns the game down (a missing `Variant` counts as
  standard), with the first `Rejection` that applies. The
  default is the book's (decision 4 of milestone 8): 2000, blitz, rapid
  and classical, no bots.
- **Arguments** (`args.rs`): `Parsed::read` takes positional arguments,
  flags with a value and switches in any order, and refuses an unknown
  flag, one given twice or one without its value; `Parsed::filter` makes
  the game filter from `--min-elo`, `--speed` and `--include-bots`;
  `args::open` opens a file, or standard input for `-`.
- **`pgn-check`** (`check.rs`): reads every game, filters it when a filter
  flag is given, plays it out (to `--max-ply` plies when given, else to its
  end), and prints how many games
  there were, how many were skipped, filtered out or could not be played
  out (each by reason) and how many were played out, with their plies.
  It is the first look at a file, and the way to try a filter on a slice
  before building from it.
- **Polyglot's table** (`random64.rs`): `RANDOM64`, the 781 fixed numbers
  every Polyglot book hashes positions with (768 for the pieces, 4 for
  the castling rights, 8 for the en passant files, 1 for White to move).
  Constants, not randomness; their source and licence are in
  [DEPENDENCIES.md](DEPENDENCIES.md).
- **Polyglot keys** (`polyglot.rs`): `polyglot::key` gives the key a
  Polyglot book finds a position by. It is not the engine's own hash: each
  piece adds `RANDOM64[64 * kind + 8 * rank + file]` with Polyglot's order
  of kinds (black pawn 0, white pawn 1, ... white king 11), each castling
  right its number, White to move the last; the en passant file counts
  only when a pawn of the side to move stands beside the pawn that just
  made the double push, whether or not the capture would be legal (the
  engine's hash wants a legal one, so its rule must not be reused here).
  `encode_move` writes a move in Polyglot's 16 bits (destination, origin,
  promotion piece), castling as the king taking its own rook (`e1h1`);
  `decode_move` finds the legal move a number stands for. An `Entry` is
  16 bytes, big-endian: key, move, weight, learn. `read_book` refuses a
  file that is not a whole number of entries, `write_book` writes them in
  the order given, and `entries_for` finds a position's entries in a
  sorted book by binary search. `vyvrael-data book-probe <book> [FEN]`
  lists them, each with its SAN, UCI move, weight and share.
- **Manifests** (`manifest.rs`): each output gets `<output>.manifest.txt`
  beside it, plain `name: value` lines in a fixed order: the tool and the
  engine version, the command and its arguments, every parameter in
  effect (defaults included), the input and the bytes read from it
  (`Counting` counts them, from a pipe too), the counts of what was kept
  and why the rest was not, and what was written. No time or machine
  name, so the same input and arguments give the same manifest. Outputs
  and manifests are never committed (`/books/`, `/data/`, `*.epd` and
  `*.manifest.txt` are ignored); a document quotes the manifest instead.
- **Books** (`book.rs`, `vyvrael-data book`): `book::build` plays each
  game the filter keeps out to `max_plies` (20) and counts, for each
  move of each position (by Polyglot key and move), the wins, draws and
  losses of the side that played it, in a `BTreeMap`, whose order is
  fixed. A move played in fewer than `min_games` games (5) is left out;
  the rest weigh 2 x wins + draws, as PolyGlot's own `make-book` weighs
  them, scaled within their position to 16 bits when the heaviest is
  over 65,535 (ratios kept), and a move that weighs 0 (it only lost) is
  left out. Entries are written sorted by key, then weight (heaviest
  first), then move, so the same games and arguments give the same book,
  byte for byte. `max_games` stops after that many games used, for a
  trial; `max_entries` (30,000,000) makes a file too large for the
  machine fail instead of being pruned in silence. Nothing is random.
- **Opening positions** (`openings.rs`, `vyvrael-data openings`): the
  different positions the games the filter keeps reach after `--ply`
  plies, counted and written as EPD with `c0 "<count> games"`, the most
  common first and ties in the order of their text, those reached by at
  least `--min-count` games, at most `--limit`. An en passant square is
  kept only where the capture is legal: the engine keeps the square after
  every double push, so without that the same position reached by two
  move orders would be two lines. A game that ends before the ply is
  counted as too short. More than `--max-positions` (30,000,000) different
  positions is a failure, as `book`'s `--max-entries` is, not a silent
  cut.
- **Self-play games** (`datagen.rs`, milestone 9): `play_game` plays
  game `n` of a seed. `opening` makes eight random legal plies from the
  start position, drawn from the game's own stream (`game_rng`); then
  the engine plays itself with the evaluator handed in (`vyvrael-data
  datagen` names `HandCrafted`, not `default_evaluator()`, so the data
  is the same whatever network comes with the engine, and a test checks
  that the first game is still the beginning of the recorded run), a
  new `Search` for each move with the game's
  history, `Limits::nodes` (5,000) and one transposition table, emptied
  before the game. `natural_end` ends it by the rules (mate, stalemate,
  the third occurrence, a hundred plies without progress, too little
  material) and `Adjudicator` by the scores (a win above 2,500 for four
  plies running, a draw within 10 of zero for ten plies running from
  ply 80). An opening the first search scores above 1,000 is dropped.
  `is_written` is the filter: no position in check, none whose best
  move captures or promotes, none scored 3,000 or more. `Game::lines`
  gives `<FEN> | <score> | <result>`, both from White's point of view.
  A game depends on the seed, its number and the `Settings` only.
  `play_games` plays them on several threads, each with a table of its
  own, taking the next number from a shared counter, and hands them to
  the caller in the order of their numbers: a game that finishes early
  waits for the ones before it. So what is written, and where a run
  stops, is the same at any thread count.
- **The data file** (`datafile.rs`, `vyvrael-data datagen`): `generate`
  writes the lines of whole games, in the order of their numbers, until
  the file holds the positions asked for (`Run`), so a shorter run's
  file is the beginning of a longer one's. A `Tally` counts the games,
  the dropped openings, the results, the endings, the positions and the
  bytes, and carries the FNV-1a 64 checksum of what was written. Every
  256 games (`CHECKPOINT_GAMES`) the file is flushed and synced and the
  manifest rewritten (to `.partial`, synced, then renamed), with
  `complete: no` until the end. A new file gets a manifest of no games
  before its first game, so a run stopped at any moment can be carried
  on. `--resume` reads that manifest back
  (`Manifest::parse`, `Run::tally_from`): the fourteen lines that make
  a run (the tool and engine versions, the command, the seed, the
  nodes, the hash and the eight limits) must be the same, the file must be at least as long as the manifest says and
  its counted bytes must give the same checksum, and the file must start
  with the first game that has lines as this build plays it now
  (`check_first_game`: the engine line is a version, which a changed
  search or evaluation need not change; one game is a sample); anything after them
  (written after the last checkpoint) is cut off, and play goes on from
  the next game. A resumed run may ask for more positions, never fewer.
  A file that is there is not overwritten without `--resume`. The
  threads and the file's name are not in the manifest, since neither
  changes a byte of the file.
- **The tuner** (`tune.rs`, `vyvrael-data tune`, milestone 11): SPSA over
  the engine's `Tunables`, only in a build with the feature `tune`, which
  turns the engine's on. It stays off by default because Cargo joins the
  features of one build: a tool that always asked for it would put it into
  the engine built beside it.
  - For pair `n` of games every number is moved up or down at random by its
    step times `(pairs / n)^(1/8)`; one side plays with the numbers so, the
    other with the opposite moves; both games start from one opening, with
    colours changed. Then each number goes towards the side that scored
    more: at the end of a run by 0.002 steps a point (`RATE`), earlier by
    more, with the exponent 5/8. Both exponents are close to the customary
    0.602 and 0.101 and need square roots only, which every machine rounds
    the same (`powf` need not be).
  - A pair is played with the numbers as they were 64 pairs before (`LAG`).
    So the threads seldom wait for one another, and still nothing depends on
    their number or on which pair is finished first.
  - Openings are datagen's random plies, drawn again until the first search
    scores one within 200 of zero; games end as datagen's do; each side has
    its own table; the evaluation is the one the engine comes with.
  - The file of a run is the list of results alone. `--resume` goes through
    it again to find the numbers (`replay`), so nothing half saved can be
    wrong; a line cut short is played again. The manifest must agree in every
    setting, in every parameter's default, range and step, and in the node
    count of the bench, which tells another search or evaluation.
- **Training records** (`records.rs`, `vyvrael-data records`): `convert`
  reads the data file's lines and `record` packs each into the 32 bytes
  the trainer reads (the layout of `bulletformat`'s `ChessBoard`; the
  table is in the module's documentation and in
  [DATA.md](DATA.md)). A record is from the point of view of the side
  to move: for Black to move the board is mirrored, the colours are
  swapped, the score is negated and the result turned round. A line is
  read strictly (three parts, a FEN the engine reads, a score within
  32,767 of zero, a result of `1.0`, `0.5` or `0.0`), and one line that
  is not a record stops the conversion with its number. `shuffle` then
  puts the records in a Fisher-Yates order drawn from the seed, since
  the trainer reads its file from front to back and its own shuffle
  tool is seeded from the clock. All the records are held in memory (32
  bytes each, 3.2 GB for 100,000,000). The command never overwrites a
  file and writes a manifest with the input, its bytes, the seed, the
  count and the FNV-1a 64 checksum of the output. It lives in this
  crate, not in `vyvrael-train`, so that data can be prepared and
  tested without the GPU's SDK.
- **Puzzles** (`puzzles.rs`, `vyvrael-data puzzles`): reads the Lichess
  puzzle CSV, finding its columns (`PuzzleId`, `FEN`, `Moves`, `Rating`,
  `Themes`) by the header's names and reading quoted fields. Each puzzle
  becomes an EPD record of the position after the opponent's first move,
  with the solver's reply as `bm` (every mating move when it mates), the
  `id`, and rating and themes in `c0`. A line with missing fields, a
  rating that is not a number, a FEN or a move that cannot be read is
  skipped and counted by reason; the filter (rating range, themes) and the
  limit keep the file's order. With `--repair` the FEN is read as
  `Position::from_fen_repaired` reads it, and the manifest counts the
  puzzles repaired.

## How search, evaluation and UCI fit together

The UCI layer owns the current position and the option values. On `go` it
hands a copy of the position and the search limits to a search thread, so
the command thread keeps reading stdin and can act on `stop`, and on
`ponderhit`, which gives a running ponder search its deadline. Search calls
the evaluation through a trait, so the hand-crafted evaluation and the NNUE
evaluation are interchangeable and can be compared by SPRT. An evaluator
that is a network also hands the search its weights (`Evaluator::network`),
and the search then keeps the network's accumulators itself, one per ply,
since an evaluator shared between threads may hold no state of a search
(NNUE.md, "Accumulators in the search"). Only the UCI
layer writes to stdout; the other commands of the binary (`perft`, `eval`,
`search`, `bench`, `suite`, `help`) are separate and never run in the same process as the loop.
The loop's own `d` and `eval` reuse `Position::diagram` and `eval::report`
(with `eval::network_report` for the network in use, the embedded one
unless `EvalFile` names another, whether `UseNNUE` is on or off)
and send them as `info string` lines.

## RNG design

Implemented in `src/rng.rs`.

All randomness in the engine goes through one module, `rng`. A tool crate
that needs randomness uses this module through its dependency on the engine
crate (or mirrors it exactly if that dependency is ever undesirable).
`vyvrael-data` depends on the engine and uses its `rng` module: what it
reads and builds from open data uses no randomness, `datagen` draws
each game's opening from a stream of its `--seed` and `records` the
order of its records from another (see the table below). Tools may take a `--seed` argument, which defaults to
`DEFAULT_SEED`.

- **Algorithm:** SplitMix64 (Steele, Lea and Flood, 2014; the reference
  implementation by Sebastiano Vigna is public domain). The state is one
  `u64`. Each output adds the constant `0x9E3779B97F4A7C15` to the state and
  returns a bijective mix of the new state (xor-shift by 30, multiply by
  `0xBF58476D1CE4E5B9`, xor-shift by 27, multiply by `0x94D049BB133111EB`,
  xor-shift by 31). It has a full period of 2^64, passes BigCrush, and is a
  few lines of integer arithmetic with identical results on every platform.
- **Why in-house:** generated tables (Zobrist keys, magic numbers) and test
  fixtures must never change because a dependency was upgraded. Owning the
  dozen lines of PRNG removes that risk and keeps the engine dependency-free.
- **Default seed:** `DEFAULT_SEED: u32 = 0x31031996`, defined once in `rng`
  and referenced by name everywhere. A 32-bit seed is zero-extended to the
  64-bit state.
- **Seed derivation:** independent streams (threads, self-play games,
  subsystems) are created with `Rng::stream(base_seed, index)`, never by
  sharing one generator across threads. Its indices are registered for the
  engine's own uses (below); a test that needs several generators of its
  own draws their states from `Rng::default()` instead, as
  `tests/uci_robustness.rs` does. The stream's starting state is
  `mix64(k ^ mix64(index + 0x9E3779B97F4A7C15))`, where `k` is the first
  output of `Rng::new(base_seed)`. Because `mix64` is a bijection, distinct
  indices always give distinct starting states for the same base seed. Streams
  are different offsets into SplitMix64's single 2^64 cycle; with
  well-mixed offsets, an overlap within any practical run length is
  vanishingly unlikely.
- **Bounded integers:** `next_below(bound)` returns a uniform integer in
  `0..bound` using Lemire's multiply-and-reject method, so there is no modulo
  bias for any bound. Use it for all sampling and shuffling.
- **Stream registry:** `rng::stream` holds one named index per subsystem
  (listed under the randomness table below). Indices are never reused or
  renumbered, so adding a consumer cannot change the numbers an existing one
  receives.
- **Golden tests:** known-answer tests pin the first outputs for seed
  `1234567` (the published SplitMix64 reference vector), seed `0` and
  `DEFAULT_SEED`, plus four derived streams. The `DEFAULT_SEED` and stream
  values were computed with an independent implementation.
- **Compile-time use:** every method is a `const fn`, so tables can be
  generated at compile time with no start-up cost.
- **Ambient entropy:** forbidden everywhere except one path: seeding
  strength-affecting randomness when the UCI option `Seed` is 0, its
  default. `rng::entropy_seed()` is that path and the only code that reads
  system entropy; it takes its randomness from the standard library's
  `RandomState`, so the engine stays free of dependencies, and maps it to a
  seed from 1 to `rng::SEED_MAX` (2147483647). Its caller logs the seed with
  `info string`, so even such a run can be replayed by giving the logged
  value as `Seed`.

### Table of randomness uses

Every use of randomness is listed here and classified. "Strength-affecting"
means the randomness can change how strongly or how differently the engine
plays; such uses are non-deterministic by default (`Seed` 0), with a fixed
`Seed` as the opt-in. Everything else is always deterministic.

| Use | Status | Strength-affecting? | Seed | Justification |
| --- | --- | --- | --- | --- |
| Zobrist keys (`board::zobrist`) | implemented | No | `Rng::stream(DEFAULT_SEED, stream::ZOBRIST)`, stream 0, at compile time | The keys only label positions. Any well-mixed set works equally well, and fixed keys keep hashes, tests and transposition-table behaviour reproducible. |
| Magic-number search (`attacks::sliders`, test code; the engine uses the numbers it found, embedded in `attacks/magics.rs`) | implemented | No | `Rng::stream(DEFAULT_SEED, stream::MAGICS)`, stream 1, in the test that checks the embedded numbers | Any valid magic number gives exactly the same attack sets, so the choice cannot affect play. A fixed stream makes the tables identical in every run. |
| Randomised test inputs (`attacks::sliders` tests: 20,000 random occupancies and squares) | implemented | No | `Rng::default()`, the default seed | The samples only choose which cases a test compares against the scanning reference; a fixed seed makes the test reproducible. |
| Malformed UCI input (`tests/uci_robustness.rs`) | implemented | No | `Rng::default()`, the default seed; each of the eight streams of malformed lines, then each of the four streams of damaged sessions, then the one stream for the binary, gets a generator whose state is the next draw from it; the sessions fix a non-zero `Seed`, so what the strength options draw is the same on every run | The input only exercises the protocol loop; a fixed seed makes a failure replayable from its stream number. |
| Generated input for the parsers (`tests/parser_fuzz.rs`) | implemented | No | `Rng::default()`, the default seed; each of the five tests takes a later draw from it as its generator's state | Test input only; a fixed seed means every run tries the same text and a failure can be reproduced. |
| Generated games for the PGN reader (`tools/vyvrael-data/tests/pgn_fuzz.rs`) | implemented | No | `Rng::default()`, the default seed, in each of its two tests: random legal games, the comments and variations written around their moves, and the damage done to them | Test input only; a fixed seed makes every run read the same games. The PGN reader itself uses no randomness. |
| Seed of strength-affecting randomness (`uci::Engine`) | implemented | **Yes** | `rng::entropy_seed()` (1 to 2147483647) when the engine starts, at every `ucinewgame` while `Seed` is 0, and when `Seed` is set back to 0; or the `Seed` given. Logged with `info string` in reply to `uci`, at every `ucinewgame` and whenever `setoption` changes the seed | This seed decides weakened play and the `Variety` choice, which change how the engine plays, so by the project's rule it is not reproducible unless the user asks. Logging it keeps every run replayable. |
| Weakened move choice (`search::weakened_move`, used when `UCI_LimitStrength` is on) | implemented | **Yes** | A generator handed in by the caller: the UCI layer's, from the seed above and `stream::STRENGTH` | The random error decides which move is played, so it changes playing strength by design. |
| Varied opening move (`search::varied_move`, used when `Variety` is above 0, at full strength, in the first 12 full moves) | implemented | **Yes** | The same as weakened play: one draw from the UCI layer's `stream::STRENGTH` generator per `go` where it applies, giving the choice its own generator | It decides which of the checked moves is played, so it changes how the engine plays by design. With `Variety` 0 nothing is drawn. |
| Weakened-play and `Variety` tests (`search::weaken`, `search::variety`) | implemented | No | `rng::test_stream(case)`: stream `2^32 + case` of `DEFAULT_SEED`, far above the engine's own stream indices; some tests also use `Rng::default()` | The tests only need known, repeatable generators; streams derived from the default seed give each case its own sequence, the same on every run. |
| `uci::engine` tests of the `Seed` option | implemented | No | `Rng::stream(1..=6, stream::STRENGTH)`, the seeds the tests give the option | They check that a chosen `Seed` reproduces the engine's own draws, so they must use the option's values, not the default seed. |
| Test fixtures (golden values in `rng` and `zobrist` tests) | implemented | No | `DEFAULT_SEED` and its streams | Tests must give the same result on every run. |
| Test nets (`eval::nnue::Network::random`, used by the tests of `eval::nnue`, of the search with a network, of the `UseNNUE` and `EvalFile` options and of `vyvrael-train`'s export) | implemented | No | A generator handed in by the caller; the tests give `rng::test_stream(case)`, stream `2^32 + case` of `DEFAULT_SEED` (the engine's tests take the cases below 100, `vyvrael-train`'s 100 and above) | The weights only fill a well-formed net for tests of the file format, the accumulator, the output layer, the search's accumulators and the engine's options; no such net is ever played with outside tests and speed measurements. A fixed stream lets one test pin the file's checksum as a golden value. |
| The bench's stand-in network (`bench::random_net`, used by `vyvrael bench --random-net` and `tests/bench.rs`) | implemented | No | `Rng::stream(DEFAULT_SEED, stream::BENCH_NET)`, stream 3 | It exists to time a network of any width and to compare builds by node count (it was made before a trained net existed), so it must be the same on every run and machine. It is never the engine's evaluation: only the `bench` command, asked for it by name, searches with it. |
| Datagen openings (`vyvrael_data::datagen::opening`: eight random legal plies before each self-play game) | implemented | No | `Rng::stream(seed, 2^48 + game)`, one stream for each game; the seed is `DEFAULT_SEED` unless a run names another | The random moves only make the games differ; the engine then plays at full strength with `Variety` 0 and the hand-crafted evaluation, which `vyvrael-data datagen` names (not the default evaluator), so a new network does not change the data. One stream a game makes a game the same whichever thread plays it and in whatever order, so a data file can be made again exactly. |
| Initial weights of a trained network (`vyvrael_train::config::TrainConfig::seed`, handed to the trainer's own generator) | implemented | No | `DEFAULT_SEED` unless `vyvrael-train train --seed` names another; printed with the run's values | The trainer fills the weights from its own seeded generator (`rand_xoshiro`, its dependency, not our `rng`), so the same seed gives the same initial network: a test pins that the same seed gives the same quantised file and another seed another. It decides which net comes out of training, not how the engine plays a given net; a net is accepted by SPRT only. A whole GPU run does not repeat bit for bit (two runs of one command differed, 2026-12-04; `docs/NNUE.md`, "Training"), so a net is identified by its checksums, not by its seed. |
| The tuner's signs and openings (`vyvrael_data::tune`: which way each number is moved for a pair of games, and the pair's random opening plies) | implemented | No | `Rng::stream(seed, 2^49 + pair)`, one stream for each pair; the seed is `DEFAULT_SEED` unless `--seed` names another | They decide what a tuning run tries, not how the engine plays: the numbers it finds are constants, accepted by SPRT. A fixed seed makes a run repeatable. |
| Training shuffle (`vyvrael_data::records::shuffle`: the order of the records in the trainer's file) | implemented | No | `Rng::stream(seed, 2^47)`; the seed is `DEFAULT_SEED` unless `--seed` names another | The trainer reads its file from front to back, so the order decides which positions share a batch. It changes no position, score or result, and a fixed stream makes the file, and so a training run's input, the same every time. A stream of its own keeps the order apart from the games' openings even with the same seed. |
| Placements for the tablebase numbering test (`syzygy::index` tests) | implemented | No | `rng::test_stream(60)` | They only choose which positions of each table the test numbers. Tests must give the same result on every run. |
| Damage to tables (`syzygy::reader_tests`) | implemented | No | `rng::test_stream(61)` | Test input only: which bytes of a sound table are changed or cut off. A fixed stream makes a failure reproducible. |
| Random games for the accumulator tests (`eval::nnue::accumulator` tests) | implemented | No | `rng::test_stream(5)` | Twenty games of random legal moves check that an accumulator carried along a game equals one made from scratch. Tests must give the same result on every run. |

Stream indices of the default seed are registered in `rng::stream` so that
subsystems never share or shift each other's numbers:

| Stream index | Constant | Used by |
| --- | --- | --- |
| 0 | `stream::ZOBRIST` | Zobrist keys |
| 1 | `stream::MAGICS` | Magic-number search |
| 2 | `stream::STRENGTH` | Strength-affecting randomness. Taken from the seed the UCI option `Seed` selects (system entropy, or the seed given), not necessarily the default seed. |
| 3 | `stream::BENCH_NET` | The weights of the bench's stand-in network (`bench::random_net`) |

Self-play games take stream `2^48 + n` of the seed for game `n`
(`vyvrael_data::datagen::GAME_STREAMS`), above the engine's indices here
and its test fixtures' (from `2^32`), so a game shares its numbers with
nothing. The order of the training records takes stream `2^47`
(`vyvrael_data::records::SHUFFLE_STREAM`), between the two. The tuner's
pairs of games take streams `2^49 + n` (`vyvrael_data::tune::PAIR_STREAMS`),
above the games'.

Planned uses: none at present (each gets a real row when it lands).

## Design decisions

| Decision | Reason |
| --- | --- |
| Library + thin binary | One implementation shared by the binary, integration tests and tools. |
| Zero-dependency engine crate | Small binary, fast builds, no licence or supply-chain surprises, stable generated tables. |
| Tool crates separate from the engine | Heavy dependencies (zstd, trainers) never reach the engine binary. |
| In-house SplitMix64 | Cross-platform, upgrade-proof determinism; see "RNG design". |
| `panic = "abort"` in release | Smaller, faster code; an engine cannot usefully recover from a panic mid-search. |
| `Vyvræl` in UCI, `vyvrael` as crate/binary name | Cargo package names must be ASCII; the UCI name can be UTF-8, with `Vyvrael` as fallback. |
