# Changelog

All notable changes to Vyvræl are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project follows [Semantic Versioning](https://semver.org/). Before
1.0.0 a minor version may change anything.

## [Unreleased]

### Fixed

- **The website's structured data** describes Nexxus Drako Multimedia in
  full, as nexxusdrako.au does: its description, e-mail address and profiles
  were missing.

## [0.6.0] - 2026-12-27

A stronger search. At 10+0.1 this release scored 71.0% against 0.5.0 over
400 games, a comparison of two builds and not a rating. `UCI_Elo` was
measured again for it and has slightly different numbers.
Release notes: [docs/releases/0.6.0.md](docs/releases/0.6.0.md).

### Added

- **A queue of SPRTs:** `scripts/sprt_queue.py` runs a list of tests one
  after another with the match script of the system. It stops at the first
  test that is not accepted, or on request between two tests, and goes on
  from there when it is started again.
- **A website:** `website/` holds the source of
  <https://vyvrael.nexxusdrako.au/>, with a home page and a results page
  built from the result files in this repository. The build stops if a
  source is missing or has changed (`website/README.md`). Its security policy
  allows Cloudflare's Web Analytics and bot detection scripts, and lets
  Lighthouse read `robots.txt`.
- **A brand guide** in `branding/README.md`: how the name is written, the
  short paragraph, the mark and the colours.
- **A build for tuning** (Cargo feature `tune`, off by default): seventeen
  margins and steps of the search become UCI options. Release builds do not
  have them and play as before.
- **`vyvrael-data tune`** (in such a build only) tunes those numbers by
  self-play. A run can be stopped and carried on, and the same settings give
  the same result at any number of threads.

### Changed

- **The avatar is now Lilith,** in a gold ring on maroon, in place of the
  render of Nexxus Drako.
- **A stronger search (milestone 11):** the changes below, from the
  transposition table to the tuned search, together beat 0.5.0 by 212 wins
  to 44 with 144 draws at 10+0.1, a comparison of two builds and not a
  rating ([results-0.6.0.md](docs/testing/results-0.6.0.md)).
- **The transposition table** keeps four results where it kept one, and
  results of earlier moves give way first. `hashfull` now counts the
  results of the current search only.
- **Late move pruning:** near the end of a search, quiet moves that come
  late in the order are skipped. In an SPRT at 100,000 nodes a move it
  gained 86.9 +/- 24.0 Elo. `UCI_Elo` plays as before.
- **Futility pruning:** near the end of a search, quiet moves are skipped
  when the position is too far behind for them to matter. In an SPRT at
  100,000 nodes a move it gained 53.0 +/- 18.3 Elo. `UCI_Elo` plays as
  before.
- **Pruning by exchange:** near the end of a search, moves that lose too
  much material are skipped, unless they give check. In an SPRT at 100,000
  nodes a move it gained 61.8 +/- 19.9 Elo. `UCI_Elo` plays as before.
- **Improving or not:** the search notices whether a side stands better
  than at its move before, and looks less deeply into late moves where it
  does not. In an SPRT at 100,000 nodes a move it gained 8.5 +/- 6.2 Elo,
  and a second one at 1,000,000 nodes showed no loss. `UCI_Elo` plays as
  before.
- **Singular extensions:** a move that is clearly better than all others is
  searched a ply deeper. In an SPRT at 100,000 nodes a move it gained 13.7
  +/- 8.5 Elo, and a second one at 1,000,000 nodes showed no loss.
  `UCI_Elo` plays as before.
- **Correction history:** the search remembers how far the evaluation was
  off for each pawn structure and corrects it. In an SPRT at 100,000 nodes a
  move it gained 29.0 +/- 13.2 Elo. `UCI_Elo` plays as before.
- **Continuation history:** quiet moves are also ordered by how well they did
  after the two moves before them. In an SPRT at 100,000 nodes a move it
  gained 26.1 +/- 12.4 Elo. `UCI_Elo` plays as before.
- **Tuned search:** seventeen margins and steps of the search were tuned by
  60,000 games of self-play. In an SPRT at 100,000 nodes a move the new
  numbers gained 25.7 +/- 12.3 Elo, and a second one at 1,000,000 nodes showed
  no loss. They change how `UCI_Elo` plays at some of its values.
- **`UCI_Elo` measured again** for the new search, against Ladder Baseline 4:
  it now runs from 830 to 2070 (850 to 2030 before), with 1330 as the
  default (1360 before), which plays exactly as the old default did. Every
  number of 0.5.0 still works and plays close to what it did. Still
  provisional.
- **Training data** from `vyvrael-data datagen` differs from that of 0.5.0,
  since the search has changed. 0.5.0 still makes the recorded data.

## [0.5.0] - 2026-12-23

Endgame tablebases. With a folder of Syzygy tables the engine plays
endings of 3 to 5 pieces by their known results; without one,
full-strength play is the same as in 0.4.0 (the bench still counts
4,345,701 nodes). `UCI_Elo` is now on the scale of a new reference ladder.
Release notes: [docs/releases/0.5.0.md](docs/releases/0.5.0.md).

### Added

- **Syzygy endgame tablebases, the prober (milestone 10):**
  the library module `syzygy` opens folders of 3- to 5-piece tables and
  gives a position's result (WDL) and distance (DTZ). It is a port of
  Fathom's prober, without a dependency or `unsafe`.
- **The options `SyzygyPath`, `SyzygyProbeDepth` and `SyzygyProbeLimit`
  (milestone 10):** with tables the engine keeps to moves
  that hold the result at the root, the fifty-move rule included, and
  probes in the search; `info` lines then give `tbhits`. Not used with
  `UCI_LimitStrength`. Play is unchanged with the default, an empty
  path. An SPRT with bounds [-5, 0] at 10+0.1 showed no loss with the
  tables on (2110 - 2046 - 3159 in 7,315 games); no gain is claimed.
- **Opponents for Ladder Baseline 4 in the engine installer:**
  Inanis 1.6.0, Wahoo 4.0.0, Pounce 3.0.0, Simbelmyne 1.10.0, Svart 6,
  Mantissa 3.7.2, Carp 3.0.1, Black Marlin 9.0 and Koivisto 9.0.
  Full-strength engines near and above Vyvræl 0.4.0, where Ladder
  Baseline 3 was thin (CCRL Blitz rates them from about 3090 to 3630,
  CCRL's ratings and not this ladder's scale). Official Linux and
  Windows downloads, pinned by SHA-256.

### Changed

- **The ladder installer no longer provides the low limited rungs:**
  Arasan 26.1-1500, CT800 1.46-1200, -1500 and -1800, and Nostradamus
  0.4 are retired for Ladder Baseline 4. Four of them fell 143 to 447
  points whenever `UCI_Elo`'s calibration games were added (0.2.0's,
  0.3.0's and 0.4.0's runs), so four games a pairing could not place
  them, and CT800 1.46-1800 rated below CT800 1.46-1500. The controlled
  low rungs stay: Stockfish 19-1320 and -1500 and Rodent IV-1600 and
  -2000. Arasan 26.1 and CT800 1.46 stay at full strength. The names stay
  in their baselines' records; `--only "<name>"` says why.
- **Rustic Alpha 1.5 and 2.4 leave the ladder installer** as duplicate
  rungs: each rated within 30 points of a neighbour in 0.4.0's games and
  neither is a `UCI_Elo` calibration opponent. Rustic Alpha 3.0.6 stays.
- **Ladder Baseline 4 is the reference ladder**, in place of Ladder
  Baseline 3: 46 engines, three rounds, with the four released Vyvræl
  builds from 0.1.0 to 0.4.0 among them. 0.4.0 finished 20th, an
  ordering on the project's own ladder, not an Elo
  (`docs/testing/ladder-Baseline-4.md`).
- **`UCI_Elo` is on Ladder Baseline 4's scale: it runs from 850 to 2030**
  (was 930 to 2020, on Baseline 3's). The weakenings are 0.4.0's; only
  their numbers moved, measured again with the released 0.4.0 file
  against Baseline 4 (4,880 games, `docs/TESTING.md`). From 1350 up a
  number plays within 50 points of what it did; the two-ply settings
  are 40 to 80 points lower, so a setting from 930 to 1259, or from
  1980 to 2004, now plays a stronger weakening than before. The default stays 1360 (three plies, 147
  centipawns instead of 146). Full-strength play is unchanged.

## [0.4.0] - 2026-12-05

A neural evaluation. The engine now evaluates positions with a small
neural network, `vyvrael-40`, trained on 100,000,043 positions from its
own games and compiled into every build. The hand-crafted evaluation
stays, one option away. Two tools make the training repeatable:
`vyvrael-data` generates the self-play data and `vyvrael-train` trains
and exports a network. Release notes:
[docs/releases/0.4.0.md](docs/releases/0.4.0.md).

- **Full-strength play has changed:** the search evaluates with the
  network by default (`UseNNUE`). The bench counts 4,345,701 nodes, and
  5,248,883 as before with `vyvrael bench --hand-crafted`.
- **Measured, as a comparison of two builds and not as a rating:** the
  network was accepted by an SPRT against 0.3.0 at 10+0.1 with 69 wins,
  1 loss and 4 draws in 74 games
  ([docs/testing/sprt-history.md](docs/testing/sprt-history.md), run
  `63e0b41589cb`).
- **Measured as a whole:** 97.8% against 0.3.0 in 400 games at 10+0.1
  (+655 ± 114 Elo, a result so lopsided that the score says more than
  the Elo); 10th of 46 in one Ordo run with Ladder Baseline 3's games,
  between Orion 1.1 and Rodent IV, an ordering on a stretched scale and
  not a rating to quote
  ([docs/testing/results-0.4.0.md](docs/testing/results-0.4.0.md)).
- **New options:** `UseNNUE` (on by default) and `EvalFile`.
- **Breaking for GUI settings:** `UCI_Elo`, calibrated with the network, runs
  from 930 to 2020 with the default 1360 (730 to 1690 and 1100 in
  0.3.0). A value saved from 0.3.0 now plays a weaker setting, measured
  at about the same strength on the ladder's scale, or is refused below
  930.
- **New tools:** `vyvrael-data datagen` and `records`, and
  `vyvrael-train train` and `export`.
- **Fixed:** the quiescence search keeps its scores out of the range
  kept for mates.

### Added

- The first part of the neural evaluation (milestone 9): the parameters
  of a network (`eval::nnue::Network`) and a net file format of our own,
  with a loader that checks the header, the length and a checksum and
  says why it refuses a file; and the input features with the hidden
  layer's sums for a position, computed from scratch; and the quantised
  output layer that turns them into centipawns, put together as an
  evaluator (`eval::nnue::Nnue`). A search given that evaluator keeps
  the sums itself, one set per ply, and changes only what a move
  changes. A net whose weights could overflow those sums is refused.
- Two UCI options for it: `EvalFile` loads a net file, and says why if
  it refuses one, and `UseNNUE` makes the search evaluate with the
  network in use. With `UseNNUE` off the search uses the hand-crafted
  evaluation and play is as it was before the network, down to the node
  count.
- The first neural network, `vyvrael-40` (768 inputs, a hidden layer
  of 128 units for each side, one output), trained on 2026-12-04 and
  2026-12-05 on 100,000,043 positions of self-play. Its net file
  (197,422 bytes) is compiled into the engine in every build, so the engine needs no file
  beside it. `UseNNUE` is on by default: the search evaluates with this
  network, or with the one `EvalFile` names. An empty `EvalFile` brings
  the engine's own network back, and a net file that is refused leaves
  the network in use where it was. Training on a GPU does not give the
  same bits twice, so the network is identified by its checksums, in
  `docs/nets/vyvrael-40.manifest.txt`. Accepted against the 0.3.0
  release, which plays with the hand-crafted evaluation: SPRT [0, 10],
  alpha 0.05, beta 0.05, 10+0.1: 69 - 1 - 4 in 74 games, Elo 549.7 +/-
  257.1, LLR 2.96 (-2.94, 2.94): H1 accepted. Run 63e0b41589cb in
  `docs/testing/sprt-history.md`. The Elo figure is a rough estimate
  with its margin, not the size of the gain.
- `vyvrael eval` and the UCI loop's `eval` also show what the network in
  use gives for the position, in three lines after the seven of the
  hand-crafted evaluation, whether `UseNNUE` is on or off. The network
  is the engine's own unless `--net FILE` or `EvalFile` names another.
- `vyvrael bench` takes `--net FILE` to search with the network in a
  net file, `--random-net HIDDEN` to search with a stand-in network of
  random weights, for timing a network of another size, and
  `--hand-crafted` to search with the hand-crafted evaluation, as with
  `UseNNUE` off. Only one of the three can be given.
- `vyvrael-data datagen` makes training data by self-play: the engine
  plays itself from seeded random openings at a fixed node count and
  writes a line for each quiet position, with the search's score and the
  game's result. The file is the same at any thread count, comes with a
  manifest that holds its settings, counts and checksum, and an
  interrupted or shorter run is carried on with `--resume`, which first
  plays the file's first game again and refuses a file made with another
  search or evaluation. A file that is there is never overwritten.
- `vyvrael-data records` turns that file into the 32-byte records the
  trainer reads, each from the point of view of the side to move, in a
  random order drawn from a seed, so the same lines and seed give the
  same file. A line it cannot read stops it, with the line's number, and
  a file that is there is never overwritten.
- `vyvrael-train train` holds the training configuration of the first
  network: it prints every value a run depends on, checks the records
  file and refuses to overwrite a checkpoint, and `--dry-run` stops
  there. Training itself needs a build with the `rocm` feature and AMD's
  HIP SDK. The first network, `vyvrael-40`, was trained with it. After a
  run the command checks that the last checkpoint holds its network and
  fails if it does not.
- `vyvrael-train export` turns the quantised network the trainer saves
  into a net file for the `EvalFile` option, with the values unchanged.
  It reads the hidden width from the file's length, refuses a file that
  is not such a network and never overwrites a file.

### Changed

- The engine now plays with the neural network unless told otherwise:
  `UseNNUE` defaults to true (it was false while no trained network
  existed), and there is always a network, so the message that none is
  loaded is gone. Set `UseNNUE` to false for the hand-crafted
  evaluation.
- `vyvrael bench`, `vyvrael search` and `vyvrael suite` now search with
  the engine's own network. The bench counts 4,345,701 nodes, from
  5,248,883, which is still the count of `vyvrael bench --hand-crafted`.
  With the network the `avx2` build searched at about 68% of the
  hand-crafted speed on the Windows workstation (about 3,330,000 nodes a
  second against about 4,930,000, measured 2026-12-05); the plain and
  `pext` builds are not measured with it.
- **`UCI_Elo` is calibrated again, with the network, and its numbers
  changed:** it runs from 930 to 2020 (it was 730 to 1690) and defaults
  to 1360 (it was 1100). The thirteen weakenings are the same; with the
  network each plays 200 to 400 points stronger on the ladder's scale,
  so each has a new number (by plies, 930/1040/1120/1260 |
  1350/1470/1660 | 1680/1780 | 1870/1960 | 1990/2020). The default
  keeps the old default's weakening (three plies, 146 centipawns against
  145), which now plays stronger. All thirteen can now be chosen, as no
  depth's range overlaps the next; 1261 to 1349, 1661 to 1679, 1781 to
  1869 and 1961 to 1989 play as the strongest setting below them. **A
  saved setting from 0.3.0 changes meaning:** 930 to 1690 is accepted
  but plays a weaker setting than it did, measured at about the same
  strength on the ladder's scale (1100 now plays two plies with 186
  centipawns), and 730 to 929 is refused, keeping the old value. With
  `UseNNUE` off a number plays well below itself (not measured). Full
  strength is about 2,590 on the same scale, so nothing can be chosen
  between 2020 and it (known issue KI-14). The measurement is in
  `docs/TESTING.md`, "Calibration of `UCI_Elo` (0.4.0)".
- `vyvrael-data datagen` still plays with the hand-crafted evaluation,
  which it now names itself, so the recorded run of training data can
  still be made again. A test checks that the first game is the
  beginning of the recorded file.
- The training tool `vyvrael-train` now depends on the trainer `bullet`
  (MIT), pinned to one commit, and through it on 64 crates from
  crates.io, two of them under the GPL-3.0 and the AGPL-3.0. The engine
  and the data tool still have no third-party dependency. See
  `docs/DEPENDENCIES.md`.
- The tool installer's lichess-bot steps, `docs/LICHESS.md` and
  `docs/TESTING.md` now say that the bot's systemd user service starts at
  boot only with lingering on (`sudo loginctl enable-linger "$USER"`);
  without it the bot stays down after a reboot until someone logs in.

### Fixed

- The quiescence search no longer reports a score in the range kept for
  mates when it leaves a capture out and the evaluation is very large.
  Only a network's evaluation can be that large, so play with the
  hand-crafted evaluation is unchanged (the count of `vyvrael bench
  --hand-crafted` is the same).
- The bot's systemd user service now restarts lichess-bot after any exit
  (`Restart=always`), not only after a failure: lichess-bot exits with
  status 0 after a fatal error, so a token refused once at boot left the
  bot down. The start limit (three starts in ten minutes) is unchanged.

## [0.3.0] - 2026-12-02

A faster and deeper search, pondering, and open data tools. Speed-ups
made 0.2.0's search about half again as fast in nodes a second (timed in
steps on the bench, before the techniques that followed), and the search
then gained six techniques, each accepted by an SPRT against the search
before it
([docs/testing/sprt-history.md](docs/testing/sprt-history.md)); the
engine can now think on its opponent's time; and a second program,
`vyvrael-data`, builds opening books and test suites from Lichess's open
data. Release notes: [docs/releases/0.3.0.md](docs/releases/0.3.0.md).

- **Full-strength play has changed:** delta pruning in the quiescence
  search, principal variation search, aspiration windows, the history
  heuristic, internal iterative reduction and check extensions, on top
  of speed-ups that left the moves at any fixed depth as they were. The
  bench now searches forty positions at depth 9 (5,248,883 nodes); its
  numbers cannot be compared with 0.2.0's seven positions at depth 4.
- **Measured, as comparisons of two builds and not as ratings:** the
  speed-ups alone scored 59.1% against 0.2.0 at 10+0.1 (+64 ± 28 Elo,
  400 games); the six search techniques together scored +218.5 ± 43.3
  Elo against the search before them at 10+0.1 (244 games).
- **Measured as a whole:** 81.3% against 0.2.0 in 400 games at 10+0.1
  (+255 ± 36 Elo); 17th of 45 in one Ordo run with Ladder Baseline 3's
  games, 236 points above 0.2.0 in the same run, an ordering on a
  stretched scale and not a rating to quote
  ([docs/testing/results-0.3.0.md](docs/testing/results-0.3.0.md)).
- **Pondering:** `go ponder` and `ponderhit`, and the option `Ponder`
  (off by default), which names the reply the engine expects in
  `bestmove X ponder Y`.
- **Breaking for GUI settings:** `UCI_Elo` runs from 730 to 1690 (it was
  720 to 1670) with the default 1100 (it was 1080), calibrated again for
  this search; 720 to 729 is refused. No option was removed or renamed;
  `Ponder` is the one new option. `go ponder` is now honoured whatever
  `Ponder` says, where 0.2.0 ignored the word.
- **New tool, `vyvrael-data`:** checks PGN files, builds Polyglot opening
  books, opening positions and tactical suites from the Lichess database,
  each reproducibly and with a manifest; `vyvrael suite --repair` reads
  sloppy FENs.
- **Fixed:** the search ends on the shortest mate (KI-16); `stop` and the
  clock reach the very first move of a search (KI-10); FENs from other
  tools can be repaired on request (KI-2).

### Added

- **`vyvrael-data book <pgn|-> --out BOOK.bin`:** builds a Polyglot
  opening book from games, reproducibly: the moves of the first 20 plies
  of each game the filter keeps, those played in at least 5 games,
  weighed 2 x wins + draws for the side that played them, written sorted,
  with a manifest of how it was made beside it. `--max-ply`,
  `--min-games`, `--max-games`, `--max-entries` and the filter flags
  change it. Read by python-chess, which lichess-bot uses: every entry a
  legal move, castling and promotions as they should be.
- **`vyvrael-data openings <pgn|-> --ply N --out FILE.epd`:** the
  different positions the games reach after N plies, as EPD with a count
  of games, the most common first (`--min-count`, `--limit`, the filter
  flags), with a manifest beside the file; more than `--max-positions`
  (30,000,000) different positions fails rather than run out of memory; a position reached by two
  move orders is one line.
- **`vyvrael-data puzzles <csv|-> --out FILE.epd`:** a tactical EPD suite
  from the Lichess puzzle database, for `vyvrael suite`: the position
  after the opponent's move, the solver's reply as `bm` (every mate when
  it mates), the puzzle's id, rating and themes; filtered by rating range
  and themes (`--min-rating`, `--max-rating`, `--themes`), limited
  (`--limit`), with FENs read in the repair mode on `--repair`, and
  written with a manifest.
- **`vyvrael-data book-probe <book> [FEN]`:** the moves a Polyglot book
  gives for a position, each with its SAN, UCI move, weight and share.
- **`vyvrael-data pgn-check`:** reads every game of a PGN file (or of
  standard input, so that Lichess's `.zst` files are piped in through
  `zstd -dc`), plays each out (to N plies with `--max-ply N`), and counts
  what was read, skipped,
  filtered out or could not be played out, by reason. With `--min-elo`,
  `--speed` or `--include-bots` it applies the book's filter of Lichess
  games, from its defaults (2000, blitz, rapid and classical, no bots).
- **`Position::from_fen_repaired` and `board::Repairs` (known issue KI-2,
  fixed):** an opt-in repair mode for FENs from other tools. A castling
  right whose king or rook is not on its home square, and an en passant
  square that no double pawn push explains, are dropped instead of
  refused, and the repairs are reported; every other problem is still an
  error. `Position::from_fen` stays strict and unchanged.
- **`movegen::to_san`:** writes a legal move in standard algebraic
  notation as game scores do (`Nbd2`, `exd8=Q+`, `O-O`, `Ra8#`), with as
  little of the origin as tells it apart; `find_san_move` reads it back
  as the same move.
- **`EpdRecord::to_epd`** (and `Display`): writes an EPD record as a
  line that `EpdRecord::parse` reads back as the same record, quoting an
  operand where it must and for `id` and `c0` to `c9`.
- **`vyvrael suite --repair`**, with `EpdRecord::parse_repaired`,
  `suite::run_repaired` and `suite::solve_repaired`: a suite's positions
  are read in the repair mode, each repaired line says what was dropped,
  and the last line counts them. Without the flag a suite runs exactly as
  before.
- **`go ponder` and `ponderhit`:** the engine searches the position the
  GUI sets up (after the move it expects its opponent to play) without
  the clock, and answers only after `ponderhit` or `stop`. Depth, nodes,
  `mate` and `searchmoves` still limit it. At `ponderhit` the search
  goes on with the time a plain `go` would get at that moment, counted
  from the `ponderhit`; nothing is restarted. With the new option
  `Ponder` (off by default) a full-strength answer names the reply the
  engine expects, the second move of its line: `bestmove X ponder Y`
  (none while `Variety` applies, for `0000` or when the line is one move
  long). Off, the `bestmove` lines are as before and `uci` lists one more
  option; `go ponder` itself works whatever the option says (0.2.0
  ignored the word and searched on the clock). A `ponderhit` with no
  ponder search running is answered with `info string ponderhit: no
  ponder search; ignored`.
- **`search::DeadlineCell`, `search::earlier_deadline`,
  `Search::with_deadline_cell`, `search::split_deadline` and
  `uci::bestmove_ponder_line`:** a deadline another thread can set while
  a search runs (what `ponderhit` uses), the earlier of a fixed deadline
  and a cell's, the part of a deadline `Variety` gives the search, and
  the `bestmove` line naming a reply to ponder on.
- **Matches at a fixed node count:** `match.ps1 -Nodes N` and `match.sh
  --nodes N` (SPRT and head to head) give every move N nodes and no
  clock, may run as many games at once as there are logical processors,
  and say so in the run notes; `record_sprt.py` records "N nodes" as the
  time control.
- **`movegen::is_pseudo_legal`:** whether one move is among the moves
  `pseudo_legal_moves` generates, its kind included, without generating
  them. The main search uses it to try the transposition table's move
  before it generates the other moves; the search is unchanged (the same
  nodes everywhere) and no faster on the bench.
- **`movegen::noisy_moves` and `movegen::quiet_moves`:** the captures (en
  passant included) and promotions, and the other pseudo-legal moves, each
  exactly its part of `pseudo_legal_moves` in that list's order.
- **`MoveList::retain` and `MoveList::as_mut_slice`:** drop moves from a
  list in place, keeping the order of the rest, and reorder its moves in
  place.
- **`bench::quick_bench`, `bench::QUICK_POSITIONS`, `bench::QUICK_DEPTH`
  and `bench::bench_positions`:** the seven positions of the old bench at
  depth 4 (28,175 nodes when added, 22,887 after the small search
  items), and the bench's workload over any list of positions.
- **A `profiling` build profile:** `cargo build --profile profiling` is
  the release build with line tables, for `perf` (binary in
  `target/profiling`); it searches the same nodes.

### Changed

- **`vyvrael-data` is a library and a command-line tool on the engine
  crate** (its only dependency, the allowed direction), with `help` and
  the exit codes of `vyvrael`'s commands; its commands are listed under
  Added.
- **The Lichess bot plays rated games and matchmaking only from 1.0.0.**
  Until the bot runs the 1.0.0 release it accepts casual challenges only
  and sends none of its own; with 1.0.0 the maintainer switches on rated
  games and lichess-bot's matchmaking. The branding and the maintainer's
  open choices (time controls, variants, humans or bots) still come first.
  Decided by the maintainer on 2026-12-01; see `docs/LICHESS.md`.
- **The README carries the studio's three statements**, as Nexxus Drako
  Multimedia's design system words them: the Acknowledgement of Country,
  Queer by design, and the AI usage disclosure in the 0RWX long form
  (EXECUTE, AI:X, naming the Claude models that write the project), in
  that order, before the licence. The disclosure replaces the earlier
  "AI disclosure: 0rwx level X" section, whose point on trust it keeps.
- **The Lichess bot can open from a book instead of `Variety`.**
  `docs/LICHESS.md`, "The opening book", says how to build a Polyglot
  book from a month of Lichess games with `vyvrael-data book`, copy it to
  the Linux machine and turn it on in lichess-bot's `engine: polyglot:`
  settings (`weighted_random`, `max_depth: 10`, an absolute path); with
  the book on, `Variety` is taken out of the bot's options, so the book
  varies its openings and the engine plays at full strength (the
  maintainer's choice, 2026-12-01). The engine is unchanged.
- **`search::weakened_move` and `search::varied_move` take a deadline
  cell** (`Option<&DeadlineCell>`, after `stop`), so that a deadline set
  while they run reaches them; `None` keeps them as they were.
- **The small search items, confirmed together:** the search with the
  history heuristic, internal iterative reduction, check extensions and
  the other kept items of the pass (4, 8, 11, 7, 14 and 12) against
  `main` from before it, SPRT [0, 5] at 10+0.1: H1 accepted, +218.5 +/-
  43.3 Elo in 244 games (run `1bd5ac913cb9`). They change the weakened
  levels of `UCI_Elo` too, whose calibration has not been measured
  again for them.
- **Check extensions:** a position whose side to move is in check is
  searched a ply deeper, so a line of checks no longer stops a ply short
  and a position in check is never left to the quiescence search from
  the main search; `seldepth` counts the plies added this way, so it
  reads higher than before. The bench counts 5,248,883 nodes, from 4,873,072, and
  takes about 10% more time; the quick bench counts 22,887, from 20,290;
  two pinned scores and three lines change (position 3 +29 from +107,
  the queen against two pawns +686 from +683). SPRT [0, 5] at 100,000
  nodes a move against the search before it: H1 accepted, +14.3 +/- 8.8 Elo in 4,172 games (run `1a3c23a2abb1`).
- **Internal iterative reduction:** a position four or more plies from
  the horizon that the transposition table knows no move for is searched
  a ply shallower. The bench counts 4,873,072 nodes, from 6,413,409, and
  takes 24% less time; the quick bench and every pinned search are
  unchanged (they search too shallow, or without a table). With a very
  small Hash the search is shallower, since few positions then have a
  move from the table. SPRT [0, 5] at 100,000 nodes a move against the
  search before it: H1 accepted, +20.1 +/- 10.7 Elo in 2,887 games (run `e1633397666a`).
- **The history heuristic:** the main search tries the quiet moves that
  are not killers by how often each, by side and squares, has cut the
  search off, the best first (built in milestone 7 and deferred, brought
  back onto today's staged move picker). The bench counts 6,413,409
  nodes, from 7,188,500, and takes 5 to 7% less time; the quick bench
  counts 20,290, from 20,699. One pinned score changes back to what it
  was before late move reductions: the queen against two pawns is worth
  +683 by `e1d2 e8e7 e2e4 e7e6`, from +689. SPRT [0, 5] at 100,000
  nodes a move against the search before it: H1 accepted, +57.0 +/- 19.0
  Elo in 971 games (run `ec9d077023ec`).
- **Aspiration windows:** from depth 4, each iteration first searches
  the root with a window of 25 on each side of the score of the
  iteration before, and widens the side that missed, twice as far each
  time, until the score lands inside; a mate score, or a step past
  1,000, opens that side completely. The bench counts 7,188,500 nodes,
  from 7,181,839, and the quick bench 20,699, from 20,772, with every
  pinned score and line unchanged; the bench takes the same time within
  the spread. SPRT [0, 5] at 100,000 nodes a move against the search
  before it: H1 accepted, +19.2 +/- 10.4 Elo in 3,159 games (run
  `d5d6b432f58d`).
- **Principal variation search:** every move after the first of a
  position, the root's included, is first only asked with a window of one
  point whether it beats the best so far, and searched again with the
  whole window only if it does without reaching beta; not at depth 1,
  where every move leads to a quiescence search. The bench counts
  7,181,839 nodes, from 8,655,084, and takes about 19% less time; the
  quick bench counts 20,772, from 24,588, with every pinned score and
  line unchanged. SPRT [0, 5] at 100,000 nodes a move against the search
  before it: H1 accepted, +19.6 +/- 10.6 Elo in 3,051 games (run
  `eb97eeefa678`).
- **Delta pruning in quiescence:** out of check, a capture that could not
  lift the score to alpha even if what it takes were won for nothing,
  with a margin of two pawns to spare, is not tried; captures that give
  check are tried all the same. The bench counts 8,655,084 nodes, from
  9,129,069, and the quick bench 24,588, from 28,175, with every pinned
  score and line unchanged. SPRT [0, 5] at 100,000 nodes a move against
  the search before it: H1 accepted, +8.7 +/- 6.3 Elo in 8,465 games
  (run `07c6ded6c01f`).
- **`vyvrael bench` searches forty positions at depth 9** (ten each of
  openings, middlegames, endgames and tactical positions), where it
  searched seven at depth 4: about three seconds on the Windows
  workstation when widened, instead of 9 ms, long enough to time a speed
  change. It counted 9,129,069 nodes then (5,248,883, about a second,
  after the small search items). The seven old positions stay in the
  library as the quick bench, whose count is pinned too.
- **Faster quiescence search:** out of check it generates only the
  captures and promotions (unless the test for stalemate has already
  generated every move), and hands out the captures and queen promotions
  it tries one at a time in their order, instead of sorting every move.
  The bench runs about 40% faster on the Windows workstation (15%, 12%
  and 8% in three steps); the search is unchanged (the same nodes
  everywhere).
- **Faster main search, with a staged move picker:** after the table's
  move it generates and sorts only the captures and promotions, then
  tries the killers, and generates the quiet moves only if none of those
  cuts off. The bench runs about 5% faster on the Windows workstation;
  the search is unchanged (the same nodes everywhere).
- **Faster moves after a double pawn push:** the position keeps the en
  passant file its hash includes, so a move made from it no longer works
  out again whether the en passant capture is legal. Perft runs 6 to 9%
  faster on the Windows workstation; the bench is unchanged within its
  spread, and so is every node count.
- **Reverse futility pruning and the null move share one evaluation** of
  the position instead of evaluating it each. About 1% faster on the
  bench, at the edge of what the timing method can tell; the search is
  unchanged (the same nodes everywhere).
- **Measured:** together, the speed-ups above scored 59.1% against 0.2.0
  in 400 games at 10+0.1 (+64 ± 28 Elo), with the same moves at any fixed
  depth. `UCI_Elo` 1670 rated where it was calibrated, so the table was
  left unchanged (measured on `9087760`, before the small search items)
  ([docs/testing/results-dev-9087760.md](docs/testing/results-dev-9087760.md)).

- **`UCI_Elo` is calibrated again for this search, on the same scale:**
  730 to 1690 (it was 720 to 1670), default 1100 (it was 1080). The
  thirteen settings of 0.2.0's calibration were measured again with a
  calibration build of the release's source and given the numbers they
  rated at: most moved by 0 to 60 points (two plies and 300 centipawns
  from 720 to 730, six plies and 5 from 1670 to 1690), five plies and 40
  by 90. The default keeps the play of the old one (three plies, 145
  centipawns, against 143). From 1021 to 1089 the engine plays as 1020,
  and from 1331 to 1339 as 1330; four plies with 10 centipawns and five
  with 5 are measured but not chosen, their ratings belonging to the
  next depth. **Breaking for GUI settings:** 720 to 729 is now refused,
  the old value staying, and a number kept from 0.2.0 plays as the new
  table says. Full strength rated about 2,220 on the same scale, so
  about 530 points above 1690 cannot be chosen (KI-14). See
  `docs/TESTING.md`, "Calibration of `UCI_Elo` (0.3.0)". Bench unchanged
  (5,248,883).

### Fixed

- **The search ends on the shortest mate (known issue KI-16).** Iterative
  deepening stopped as soon as a mate fitted inside the depth and took it
  as the shortest, but a reduction could hide a shorter one: from
  `8/3k4/8/3K4/8/8/8/7Q w - - 0 1` it stopped at a mate in 4 where there
  is a mate in 3, and `go mate N` could answer with a longer mate than one
  in N that existed. Now the mate is first checked by a search of the
  same depth that neither reduces nor prunes on a guess and does not
  trust the transposition table's values; if it finds a shorter mate,
  that one is reported for the same depth and played. The ordinary
  search is unchanged: the bench counts the same 5,248,883 nodes. SPRT
  [-5, 0] at 100,000 nodes a move against the search before it: H1
  accepted, 6754 - 6754 - 6093 in 19,601 games, Elo 0.0 +/- 4.0 (the two
  builds played near-identical games: a mate seldom comes inside the
  depth before resign adjudication, so this shows no loss, not a gain).
- **`seldepth` covers the whole iteration again.** Since aspiration
  windows, an iteration whose window missed reported the selective depth
  of its last root search only; it now reports the deepest ply of all of
  them, as `info` and `Report` describe. The search is unchanged (the
  bench counts the same nodes).
- **`stop`, `quit` and the clock now reach the first root move of the
  first search depth** too, once every 65,536 positions, as they reach the
  rest of that depth. So do `position`, `go` and `ucinewgame`, which end a
  running search the same way. In a position with very many captures (nine queens a
  side) the first root move took about 0.3 s that nothing could interrupt;
  with `go movetime 50` the answer now comes after about 35 ms. If that
  move is cut short it is played unfinished, as the first move the search
  tries. Searches to a fixed depth or node count are unchanged.
- **The same for the first pass of the weakened search**
  (`UCI_LimitStrength`), which always completed: over two minutes in that
  position, about 35 ms now. If it is cut short the move is chosen among
  those it scored, or is the move the ordinary search tries first, and
  the `info` line says depth 0. This fix leaves ordinary weakened play
  unchanged. With the entry above this fixes known issue
  KI-10.

## [0.2.0] - 2026-11-29

The search heuristics of milestone 7: a transposition table, move
ordering, null-move pruning, late move reductions and reverse futility
pruning, each accepted by an SPRT against the search before it
([docs/testing/sprt-history.md](docs/testing/sprt-history.md)). The first
release with a `pext` build beside `avx2` and plain. Release notes:
[docs/releases/0.2.0.md](docs/releases/0.2.0.md).

- **Full-strength play has changed**, for the first time since
  0.1.0-alpha.1: the bench counts 28,175 nodes, from 16,611,416, at the
  same depth.
- **`Hash` now has an effect:** it is the size of the transposition
  table, and `Clear Hash` empties it.
- **New in the protocol:** `go mate`, `go searchmoves`, `hashfull`,
  `seldepth`, `UCI_ShowWDL`, and `d` and `eval` in UCI mode.
- **Breaking for GUI settings:** `UCI_Elo` now runs from 720 to 1670 (it
  was 1110 to 1630), with a default of 1080 (it was 1360), and a value
  outside the range is refused. It is mapped through thirteen measured
  weakenings of two to six plies (seven of two and three plies before);
  the numbers are new, because the scale is now that of Ladder
  Baseline 3. A number kept from 0.1.0 plays stronger than it did.
- **CI tests the `pext` build** on Linux and on Windows, and runs on
  `release/**` branches too.
- **Measured:** in Ladder Baseline 3, a round robin of 44 engines, the
  build of 0.2.0 finished 19th and won all twelve games against 0.1.0
  and its two alphas, which finished 34th to 36th. An ordering on the
  project's own ladder, not an Elo
  ([docs/testing/results-0.2.0.md](docs/testing/results-0.2.0.md)).
  `UCI_Elo` was measured again, with the same build and a second one of
  the same source, and fitted to the new scale
  ([docs/TESTING.md](docs/TESTING.md), "Calibration of `UCI_Elo`
  (0.2.0)").
- **Fixed:** `stop` and the clock now reach a long first search depth
  (known issue KI-10, narrowed), and a clock within `Move Overhead` is
  no longer spent a millisecond at a time (the first half of KI-12).

### Added

- **A transposition table** (milestone 7, item 2a). The search remembers
  what it found for each position (depth, score, bound, best move) and
  uses it when the position comes up again by another move order or in
  the next iteration. `Hash` now sizes it, `ucinewgame` empties it. The
  bench counts 394,939 nodes, from 459,926. SPRT against the search
  before it: H1 accepted (run `ad16d90abf11` in
  `docs/testing/sprt-history.md`).
- **The table's move is tried first** (item 2b), at the root too, where
  it is the best move of the iteration before. The bench counts 206,097
  nodes. SPRT: H1 accepted (run `9710d85acf32`).

- **Static exchange evaluation** (milestone 7, item 3):
  `search::see(position, move)` gives what a move wins or loses on its
  square if both sides keep capturing there, with x-rays, promotions and
  en passant. The search uses it for captures that lose material (queen
  takes defended pawn): the main search tries them last, after the quiet
  moves, and the quiescence search leaves them out unless the side to
  move is in check. The bench counts 77,407 nodes, from 206,097, with
  every pinned score and line unchanged. SPRT against the search before
  it: H1 accepted (run `9c8de5ceed4c`).
- **Killer moves** (milestone 7, item 6): for each distance from the root
  the search remembers the two quiet moves that last cut it off there and
  tries them before the other quiet moves, after the captures that do
  not lose material. The bench counts 61,760 nodes, from 77,407, and a
  depth-6 search of the start position 58,264, from 176,611, with every
  pinned score unchanged. SPRT against the search before it: H1
  accepted (run `f1b57a770a57`).
- **The Cargo feature `pext`** (milestone 7, item 17): slider attacks by
  the BMI2 instruction PEXT instead of magic multiplication, for
  processors where it is fast (Intel from Haswell, AMD from Zen 3).
  Off by default; it needs a target with BMI2 and is refused at compile
  time without one. Same moves and node counts as the default build;
  perft about 4% faster on the Windows workstation.
- **`go mate`** (milestone 7, item 18): `go mate N` searches until it
  has found a mate in N moves or fewer for the side to move, and then
  answers by itself. It combines with the other limits, and with none
  of them it searches until that mate, a proved forced mate of any
  length, or `stop`. Play is unchanged.
- **`go searchmoves`** (milestone 7, item 18): the search can be
  restricted to some moves of the position, as analysis GUIs ask. Words
  that are no legal moves are reported and left out. Full-strength play
  is unchanged (the bench still counts 28,175 nodes).
- **Reverse futility pruning** (milestone 7, item 13): up to six plies
  from the horizon, a position whose evaluation is at least a pawn above
  beta for every ply left is cut off without being searched. Not in
  check, and not at a position that is being searched to verify a null
  move. The bench counts 28,175 nodes, from 41,161, and at depth 8
  406,707, from 689,789, with every pinned score and line unchanged.
  SPRT against the search before it: H1 accepted (run `25da9526092d`).
- **Late move reductions** (milestone 7, item 10): a quiet move that
  comes late in a position's list is first searched less deep, and
  searched again in full only if it turns out better than expected. Not
  for captures, promotions, checks, moves out of check or the first
  three moves. The bench counts 41,161 nodes, from 51,272, and at depth
  8 689,789, from 3,030,504. One pinned score changes (queen against
  two pawns at depth 4: +689, from +683). SPRT against the search
  before it: H1 accepted (run `00e8619ba2cf`).
- **Null-move pruning** (milestone 7, item 9): where the side to move
  already stands at or above beta, the search first lets it pass and
  looks shallower; if the opponent cannot bring the score below beta
  even then, the position is cut off. Not in check, not with pawns and
  king alone, and with one piece left only after a verification search,
  because the idea fails in zugzwang. The bench counts 51,272 nodes,
  from 61,760, and at depth 7 1,026,110, from 4,598,039; every pinned
  score and line is unchanged. SPRT against the search before it: H1
  accepted (run `023be622299e`).
- **`Position::make_null_move`**: passes the turn without a move, with the
  hash kept exact, for the null-move pruning of milestone 7.
- **`Clear Hash`** (item 2c): a button option that empties the
  transposition table without starting a new game. It applies from the
  next search on. The library gains `uci::Button` and
  `Options::button`.
- **The table in the search statistics** (item 2c): `search --stats` and
  the option `SearchStats` end with a line `stats table probes <n> hits
  <n> (<share>) cutoffs <n> (<share>)`: how often the main search asked
  the table, how often it knew the position, and how often that settled
  it. `SearchStats` (the type) gains `table_probes`, `table_hits` and
  `table_cutoffs`. The bench count is unchanged.
- **`hashfull` in `info`** (item 2c): how full the transposition table
  is, in slots per thousand, between `nps` and `time`. Nothing in the
  table ages yet, so it rises through a game. `Report` gains the field
  `hashfull`, `None` for a search without a table. The bench count is
  unchanged.
- **`vyvrael suite <file>`** runs an EPD test suite at a fixed depth, node
  count or time and reports which positions were solved (`bm`, `am`). It
  is a quick check of the search after a change, not a measure of
  strength. Behind it: `movegen::find_san_move` reads moves in standard
  algebraic notation, and the modules `epd` and `suite`. Suite files are
  not part of the repository.
- **`scripts/record_sprt.py`** appends the result of an SPRT run to
  `docs/testing/sprt-history.md` from the run's notes and log: the
  builds, the terms of the test, the score, the LLR and the outcome, the
  same way every time. Undecided runs are recorded as undecided.
- **More fuzzing of the UCI loop:** the robustness test now fails on a
  hang instead of waiting, checks that every `bestmove` of a malformed
  stream is legal, plays through damaged real sessions and games of more
  than a thousand plies, and gives a malformed stream to the real binary
  over pipes; `tests/parser_fuzz.rs` feeds the command, FEN, move and
  option parsers directly. No defect was found.
- **Search statistics:** `vyvrael search <depth> --stats` prints, after
  the best move, the nodes each depth took, the effective branching
  factor, and how often the first move tried gave the cutoff, in the main
  search and in quiescence. The search counts them always and never reads
  them, so play and the bench node count are unchanged. In UCI mode the
  option `SearchStats` (check, off by default) sends the same lines as
  `info string` before `bestmove`.
- **`UCI_ShowWDL`** (check, off by default): with it on, `info` lines give
  `wdl <win> <draw> <loss>` after the score. The numbers come from a
  fixed, documented model of the score and are not a measured win rate
  (`docs/UCI.md`, "Win, draw and loss"). `info_line` takes the switch as
  a second argument.
- **`seldepth` in `info`:** each `info` line of a search gives the
  selective depth, the deepest ply that iteration reached with the
  captures played out. `Report`, the library's progress record, gains the
  field `seldepth`.
- **`d` and `eval` in UCI mode:** `d` shows the current position (board,
  FEN, hash key, checking pieces) and `eval` its static evaluation with
  its parts. Both answer in `info string` lines, so standard output stays
  protocol output, and neither disturbs a running search.
- **`bench <depth> <threads> <hash>`:** the bench accepts the threads (1
  only) and a hash size after the depth, in the form other engines use.
  The hash size is the size of the transposition table each position
  gets; `bench` alone uses 16 MiB, and its count is the one that is
  pinned.
- **A round-robin mode for baselines:** `match.sh roundrobin` and
  `match.ps1 roundrobin` play every engine of the engine list (or those
  named with `--opponent`) and any Vyvræl builds given with `--build
  NAME=PATH` against each other, with Ladder Baseline 2's fixed settings;
  the run notes list every engine's SHA-256 and keep a copy of the engine
  list.
- **`install_tools.py --vyvrael VERSION`** puts a released Vyvræl binary in
  place for lichess-bot on Linux. It downloads the release's Linux file
  (`--vyvrael-build avx2` by default, or `plain`), checks it against its
  `.sha256` file and its `id name`, and points the engine path of
  `config.yml` at it with a symbolic link. An upgrade no longer means
  editing `config.yml`, and going back means re-pointing the link.
  On Windows it downloads the release's `.exe` instead, makes the same
  checks and keeps it in `<prefix>\engines\vyvrael-VERSION\`, beside the
  ladder's engines, for matches; nothing is linked there.
- **The installer fetches the opening file:** `install_tools.py
  --openings` downloads `UHO_Lichess_4852_v1.epd.zip` from the Stockfish
  books repository at a pinned commit, checks the zip and the `.epd` by
  SHA-256 (the `.epd` is the file of Ladder Baselines 1 and 2), puts it
  under the install prefix and prints the `OPENINGS=` line.

### Changed

- **`UCI_Elo` is calibrated on the scale of Ladder Baseline 3 and
  reaches further up** (breaking for GUI settings). The range is 720 to
  1670 (was 1110 to 1630) and the default 1080 (was 1360), which plays
  nearly as the old default did: three plies and 143 centipawns of
  misjudgement, where the old default had 141. The table holds thirteen
  measured settings of the weakening: the seven of 0.1.0, of two and
  three plies, measured again, and six new ones of four, five and six
  plies. All take their numbers from one rating run on the new scale
  (the thirteen are tabled in `docs/TESTING.md`, "Calibration of
  `UCI_Elo` (0.2.0)"; what the engine plays at a rating is in
  `docs/UCI.md`, "Limited strength"). The settings do
  not line up by depth, because misjudgement costs more than a ply
  gains, so the rating ranges of the depths overlap; a rating is played
  by the deepest depth whose measured range holds it, with the
  misjudgement interpolated between the two measured settings of that
  depth around it. A higher rating never looks less far. A number kept
  from 0.1.0 plays stronger than it did; a value outside the range is
  refused. From 991 to 1069 the engine plays as 990. The six-ply
  settings are measured at 10+0.1 and depend on the time for a move: a
  little stronger than their number with more time, weaker with less.
  Between 1670 and full strength (about 2,080 on the same scale) nothing
  can be played (known issue KI-14). Still provisional; full-strength
  play is not affected, and the bench count is unchanged at 28,175
  (`docs/TESTING.md`, "Calibration of `UCI_Elo` (0.2.0)").
- **Ladder Baseline 3 is the reference ladder**, in place of Ladder
  Baseline 2: 44 engines with four Vyvræl builds among them, the ladder
  that gauntlets and the scale of `UCI_Elo` use from 0.2.0 on
  (`docs/testing/ladder-Baseline-3.md`).
- **CI tests the `pext` build**: a second job lints, tests, builds and
  starts it on Linux and on Windows, and CI also runs on pushes to
  `release/**` branches.
- **The release workflow builds a `pext` file** for Windows and Linux,
  beside `avx2` and plain, and runs the engine's tests on that build
  before it does. Six binaries in a release, from four.
- The `help` text for `search --stats` names all the statistics it
  prints: the quiescence share and the transposition table line were
  missing.
- **The main search tries captures first** (milestone 7, item 1): captures
  and promotions by most valuable victim and least valuable attacker, as
  quiescence always has, then the quiet moves. The value found is the
  same; the tree is far smaller (the bench counts 459,926 nodes, from
  16,611,416). SPRT against the search before it: H1 accepted (run
  `f38fad1831cb` in `docs/testing/sprt-history.md`).

### Fixed

- **Known issue KI-9 is closed**: the search is no longer slow for lack
  of move ordering. The first move tried gives 90% to 98% of the main
  search's cutoffs, from 22% before milestone 7.
- **`stop` and the clock reach a long first depth** (milestone 7, item 5;
  known issue KI-10, now narrowed). The first search depth used to be
  completed whatever happened, which in positions with very many
  captures could take seconds. Now only its first root move is
  guaranteed; after that `stop` and the clock are looked at once every
  65,536 positions, and a first depth still running then is cut short
  and the best move so far is played. An ordinary first depth is over
  long before that and completes as before, and a node limit never cuts
  it short. With nine queens a side and 50 ms to move the answer comes
  after about 0.3 s, from 4.8 s. Fixed-depth searching is unchanged (the
  bench still counts 77,407 nodes). The weakened search
  (`UCI_LimitStrength`) is not covered: its first pass still completes.
- **A clock within `Move Overhead` is no longer spent a millisecond at a
  time** (known issue KI-12, narrowed). Once the clock is at or below the
  overhead the engine plans no time and plays from the first search depth,
  where before every move got at least a millisecond and a long game
  without increment ran the clock out. Play with more than the overhead on
  the clock is unchanged.

## [0.1.0] - 2026-11-23

The first release built by the release workflow, in an `avx2` build and a
plain build for Windows and Linux. It measures the engine for the first
time and calibrates `UCI_Elo`, both provisionally. Release notes:
[docs/releases/0.1.0.md](docs/releases/0.1.0.md).

- **Breaking for GUI settings:** `UCI_Elo` now runs from 1110 to 1630 (it
  was 400 to 1800); a value outside the range is refused.
- **Full-strength play is unchanged:** the bench node count is the same as
  in 0.1.0-alpha.2.
- **Known limitation:** a long game with no increment and a tiny clock can
  be lost on time (known issue KI-12), seen once in 204 games at one second
  a side. Games with an increment are not affected.

### Added

- **Eleven opponents for Ladder Baseline 3 in the engine installer:**
  Blunder 4.0.0, 5.0.0, 7.1.0 and 7.6.0, MinimalChess 0.4.1, 0.5 and 0.6,
  Velvet 1.0.0, Inanis 1.0.1, and Tantabus 1.0.2 and 2.0.0: full-strength
  engines rated from about 1600 to 2700 on the CCRL Blitz list (CCRL's
  ratings of them, not a scale Vyvræl has been measured on). They add
  full-strength rungs around and above the entries 0.1.0-alpha.2 placed
  between on Ladder Baseline 2, for when milestone 7 moves it. All are
  official Linux and Windows downloads under MIT, GPL-3.0 or MPL-2.0
  licences, pinned by SHA-256.
- **The match scripts' run notes say more.** `match.ps1` and `match.sh`
  record the repository's commit and whether its working tree was clean or
  dirty, the number of games in the PGN and its SHA-256; a gauntlet also
  keeps a copy of the engine list it read beside the notes.
- **The match scripts can give a build UCI options:** `--test-option
  NAME=VALUE` and `--base-option` in `match.sh`, `-TestOption` and
  `-BaseOption` in `match.ps1`, recorded in the run notes. Limited Vyvræl
  builds (`UCI_LimitStrength`, `UCI_Elo`) can now be measured.
- **A robustness test for the UCI loop:** seeded streams of malformed and
  unexpected input (random bytes, broken FENs, oversized and truncated
  lines, odd option values, commands during a search). It found no panic.
- **A first measurement of strength** (known issue KI-8): 1,000 games of
  0.1.0-alpha.2 against Ladder Baseline 2's rungs, rated with Baseline 2.
  It places Vyvræl between Stockfish 19-1800 and Rodent IV-2000 on that
  ladder's own scale, which is not an Elo (`docs/testing/results-0.1.0-alpha.2.md`).
- **The measurement for this release:** 1,000 games of an `avx2` build of
  0.1.0's source against the same rungs. It places Vyvræl level with
  Rodent IV-2000 and 0.1.0-alpha.2, 56 points below the first measurement
  of the same search, which is the spread between such runs
  (`docs/testing/results-0.1.0.md`).

### Changed

- **The ladder installer no longer provides Arasan 26.1-1800.** It scored
  13.5 of 116 in Ladder Baseline 2, too weak to tell Vyvræl builds apart,
  and it is not an opponent in the `UCI_Elo` calibration. CT800 1.46-1200
  and Arasan 26.1-1500 stay, as the calibration's lowest rungs. The name
  stays in Baseline 2's record and is left out from Ladder Baseline 3 on;
  `--only "Arasan 26.1-1800"` says why.
- **`UCI_Elo` is calibrated, provisionally.** Its numbers are now ratings
  on the scale of the reference ladder, measured for seven settings of the
  weakening: the range is 1110 to 1630 (was 400 to 1800, labels only), and
  the default 1360 (was 1200) plays exactly as the old default did.
  A GUI that sets a value outside the new range gets it refused, as for
  any out-of-range value. Ratings below 1110 cannot be played yet.
  Full-strength play is unchanged.
- **The Rust toolchain is pinned to 1.100.0** in `rust-toolchain.toml`
  (was the moving `stable`), so local builds, CI and release binaries use
  the same compiler. CI and the release workflow install the pinned
  version before building.
- **CI pins `actions/checkout` to a commit** (v7.0.1, as the release
  workflow does) instead of the moving tag `v4`.

### Fixed

- **The match scripts refuse a build name with a line break.** The
  plain-ASCII check let line breaks through (in `match.ps1` only one at
  the end).

## [0.1.0-alpha.2] - 2026-11-22

The second alpha: games that no longer repeat, a reproducible bench, and
the tools to measure the engine on Windows and Linux. Release notes:
[docs/releases/0.1.0-alpha.2.md](docs/releases/0.1.0-alpha.2.md).

- **Breaking for scripts and GUI settings:** the options `DeterministicRNG`
  and `RngSeed` are replaced by `Seed`.
- **Full-strength play is unchanged** with the new options at their
  defaults: the bench node count is the same before and after them.
- **Strength is still unmeasured** and `UCI_Elo` is still not calibrated
  (milestone 6).

### Changed

- **The UCI option `Seed` replaces `DeterministicRNG` and `RngSeed`.** It is
  a spin from 0 to 2147483647, default 0. With 0 the seed of
  strength-affecting randomness comes from system entropy when the engine
  starts and at every `ucinewgame`, as with `DeterministicRNG` off before;
  any other value is the seed, as `RngSeed` with `DeterministicRNG` on was.
  The largest value is the largest signed 32-bit number, because Cute Chess
  stores spin values that way and reset `RngSeed` (up to 4294967295) to 0
  whenever it was edited. Entropy seeds now stay from 1 to 2147483647, so a
  logged seed can always be given back as `Seed`. The seed is logged with
  `info string` in reply to `uci` and now at every `ucinewgame`, also when
  it was given. A GUI or script that sets the old options gets "unknown
  option" for them.
- The match scripts' `--deterministic` (`-Deterministic`) now sets
  `Seed=822286742` and `Variety=0` on the Vyvræl builds instead of the old
  `DeterministicRNG=true`.

### Added

- UCI option `Variety` (spin, 0 to 100 centipawns, default 0). In the first
  12 full moves, at full strength, the engine plays at random among its
  best move and the moves a second search checks to be within `Variety` of
  it, weighted towards the best, so that its games do not repeat. Never
  when the best score is a mate; a move that could not be checked in time
  is never played; the search keeps two thirds of the move's budget. An
  `info string` says when a move other than the best was played. With 0,
  the default, play is exactly as before. It weakens play on purpose and is
  exempt from the SPRT rule; it must be 0 in strength matches.
- `vyvrael bench [depth]`: searches seven fixed positions to depth 4 (or the
  depth given) at full strength and prints `<nodes> nodes <nps> nps`. The
  node count is the same on every run of a build (16,611,416 for this one)
  and changes only when what the search does changes; the speed is for
  comparing builds on one machine.
- `scripts/local.env.example`: the settings the match and rating scripts
  read from a git-ignored `scripts/local.env` (tool locations, the opening
  file, the engine list, concurrency, priority).
- `scripts/linux/match.sh`: runs a `cutechess-cli` match in one of three
  modes, `sprt`, `gauntlet` or `h2h`, with the ladder's fixed settings.
  SPRT bounds and a round cap are required; `--dry-run` prints the command.
  Beside the PGN it writes a log of the progress and run notes (the exact
  command, engine names with the SHA-256 of each binary, the tool's
  version, start and end times), and it ends an SPRT by saying which
  hypothesis was accepted and at what LLR.
- `scripts/windows/match.ps1`: the same match script for Windows
  PowerShell 5.1 and PowerShell 7, with the same modes, checks and defaults
  (`-Rounds` for `--rounds`, and so on); low priority is BelowNormal.
- `scripts/linux/rate.sh`: runs Ordo over one or more PGN files with an
  anchor engine (by default "Stockfish 19" at 0, as in Ladder Baseline 1),
  writes a text table and a CSV, and prints the order with a reminder of
  what the numbers do not say.
- `scripts/windows/rate.ps1`: the same rating script for Windows.
- `scripts/install_tools.py` on Windows installs Cute Chess 1.5.1 and Ordo
  1.2.6 from their official zip archives, checked by SHA-256, without
  administrator rights, and prints the two lines to put in
  `scripts/local.env`. It reports a missing Visual C++ runtime and never
  installs it. lichess-bot is not installed on Windows.
- `scripts/ladder_engines.py`: the sources of the opponent engines of
  Ladder Baseline 2, the reference ladder, pinned for Linux and Windows.
  On Windows 17 official programs cover all 30 names, each the file of
  Ladder Baseline 2 by SHA-256 in the `pext` build (Stash aside). On Linux
  14 programs cover 27 names: Orion 1.1 exists for Windows only, Ethereal
  12.75's source crashes when built with a current compiler, and
  Nostradamus 0.4 is a Python program with a PyTorch model, which the
  installer does not set up.
- Two builds of the ladder's engines: `avx2` by default and `pext` with
  `--engine-build pext`, `VYVRAEL_ENGINE_BUILD` or `ENGINE_BUILD` in
  `scripts/local.env`, for the engines that offer a PEXT build (Arasan,
  Stash, Weiss, and Ethereal on Windows).
- `scripts/install_tools.py --engines` installs those engines on Linux and
  Windows under `<prefix>/engines`, each in a directory of its own: an
  official binary where there is one, otherwise (Linux only) a build from
  the official source (a tar.gz or zip archive). On Windows it also reads
  Rodent IV's 7-Zip archive with Windows' own `tar`, and fetches that one
  file over plain HTTP, which is all the author's site serves, with its
  digest checked.
  `--only "<name>"` installs one. It never uses sudo, names a missing build
  tool and carries on with the other engines, and leaves nothing behind of
  an engine whose download or build failed. It then writes
  `<prefix>/engines/engines.json`, the list of what is installed under the
  ladder's names, the limited entries (such as "Stockfish 19-1500")
  included, with Hash 64, one thread, the strength settings and the rest
  of Ladder Baseline 2's settings (books and tablebases off, 30 ms of move
  overhead where the engine has the option). Last, it
  starts every installed engine under each of its names, sends `uci`, its
  options, `isready` and `go depth 6`, and prints PASS or FAIL; every wait
  has a time limit. `--verify` runs that check alone.

## [0.1.0-alpha.1] - 2026-11-21

The first release: a complete UCI chess engine, in alpha. Release notes:
[docs/releases/0.1.0-alpha.1.md](docs/releases/0.1.0-alpha.1.md).

- **Strength is unmeasured** (known issue KI-8). No rating is claimed.
- **`UCI_Elo` is not calibrated**: its settings are ordered, not measured.
- **A casual-only Lichess bot is planned**; rated play waits for 0.2.0.
- **Built under the 0rwx X scale**: written by AI coding agents and curated
  by the maintainer, with trust resting on tests, documentation and small
  commits.

Entries marked "found before any release" describe defects that never
shipped; they are kept as a record of what the reviews caught.

### Changed

- The project's tagline is now "A dragon-flavoured UCI chess engine in Rust,
  built with AI and playing for the attack." It replaces "Dragon-flavoured,
  aggressive, vibecoded UCI-compatible chess engine written in Rust." in the
  README, the package description and the crate documentation. "Playing for
  the attack" is a style goal; the engine's strength is not measured yet.
- The time kept back on every move is no longer a fixed 30 ms: it is the
  new option `Move Overhead`. The constant `uci::MOVE_OVERHEAD` is gone;
  `uci::MOVE_OVERHEAD_DEFAULT` and `uci::MOVE_OVERHEAD_MAX` give the
  option's default and limit in milliseconds, and `uci::time_for_move` and
  `uci::limits_for` take the overhead as an argument. With the default,
  play is as before.
- The Lichess plan: a casual-only bot account (`Vyvrael-Chess`) after the
  first alpha release, and rated play only after 0.2.0. It replaces the
  earlier plan of a private test first. The branding requirement now gates
  rated play, not the first release.

### Fixed

- A line of input that was not valid UTF-8 ended the engine silently, with
  no `bestmove` for a running search. Such a line is now handled like any
  other line that is not understood. Found in the milestone 5 review, before
  any release.

- A limited-strength game played with an entropy seed could not be replayed
  from the logged seed after the first game of a session. Every
  `ucinewgame` now takes and logs a seed of its own when no seed was chosen.
  Found in the milestone 5 review, before any release.

- Limited-strength play under a clock looked only at the first root moves
  in generation order, and with very little time played the first move
  unsearched with a made-up score of 0. It now scores every move in passes
  of increasing depth and chooses from the last pass that finished. Found in
  the milestone 5 review, before any release.

- A stalemate at the search horizon was scored as the static evaluation, so
  a one-ply search could play a stalemating move and report a won position.
  Quiescence search now scores stalemate as a draw. Found in the milestone 4
  review, before any release.

- A `Search` that had been stopped by a limit could not be used again:
  `iterate` panicked and `fixed_depth` returned no move. Each call now starts
  a new search. Found in the milestone 4 review, before any release.

- `Position::from_fen` accepted positions with more material than a game can
  produce (for example 26 queens), which could generate more than 256 moves
  and abort in `MoveList`. Such positions are now rejected with
  `FenError::ImpossibleMaterial`. Found before any release.

- `Position::put_piece` and `remove_piece` left a stale hash when a pawn was
  added or removed beside an en passant square. Found before any release.

- `scripts/install_tools.py`: the lichess-bot service it writes restarted
  the bot for ever, every ten seconds, whatever went wrong. It now restarts
  only after a failure, 30 seconds apart, and gives up after three failed
  starts in ten minutes, so a broken bot cannot abort game after game.

- `scripts/install_tools.py`: the next steps printed after installing
  lichess-bot no longer tell the user to enable the service at once. They
  now say to set `config.yml` up as `docs/LICHESS.md` describes before the
  first start, and to enable the service only after clean games from a
  terminal.

- `scripts/install_tools.py`: a `$` in the install path is now escaped in the
  systemd unit's `ExecStart`, where systemd would have expanded it.

- `scripts/install_tools.py`: the token file written with `--systemd` no
  longer sets an empty `LICHESS_BOT_TOKEN`, which lichess-bot would have used
  in place of a token kept in `config.yml`. The line is commented out.

- `scripts/install_tools.py`: a download that is redirected away from HTTPS
  is now refused; only the first address was checked before.

- `scripts/install_tools.py`: archive extraction now refuses paths that go
  through a link inside the archive, which closes an escape through chained
  symlinks on Python versions without `tarfile.data_filter`.

- `scripts/install_tools.py`: a reinstall interrupted while swapping
  directories no longer costs the previous install (and its `config.yml`) on
  the next run; it is restored from the `.old` directory first.

- `scripts/install_tools.py`: the `vyvrael-lichess-bot` launcher now changes
  into lichess-bot's directory first, so it finds `config.yml` from anywhere.

- `scripts/install_tools.py`: reinstalling lichess-bot no longer deletes the
  user's own top-level files, and the default engine path is now
  `<prefix>/engines/vyvrael`, outside the directory a reinstall replaces.

- `scripts/install_tools.py`: `--dry-run` now reports an already installed
  tool as such, as a real run does, instead of saying it would install it.

- `scripts/install_tools.py`: a re-run over an installed tool now rewrites
  its launchers and honours `--bin-dir` and `--systemd`, says when `--engine`
  was not applied, and no longer counts a tool as installed when its files
  are gone or the pinned commit or digest changed.

- `scripts/install_tools.py`: a tool that cannot be started by its
  post-install check (it cannot be run, times out, or exits with 126 or 127)
  is no longer recorded as installed and the run now exits with an error;
  Cute Chess is refused up front on machines that are not x86_64.

### Added

- Cargo workspace: engine crate `vyvrael` (library + binary) and stub tool
  crates `vyvrael-data` and `vyvrael-train`.
- Engine identity constants (`Vyvræl`, ASCII fallback `Vyvrael`).
- Stable toolchain pin, release profile (LTO, one codegen unit,
  `panic = "abort"`), `.gitignore` and `.gitattributes`.
- GitHub Actions CI running `cargo fmt --check`, `cargo clippy -D warnings`
  and `cargo test --release`.
- GPL-3.0-or-later licence (`LICENSE.md`).
- `rng` module: in-house SplitMix64 generator, `DEFAULT_SEED = 0x31031996`
  and golden-value tests.
- `Rng::stream`: deterministic derived streams from a base seed and an index.
- `Rng::next_below`: unbiased bounded integers.
- `board` module with primitive types: `Color`, `Square`, `PieceKind`,
  `Piece`, `Bitboard` (with file/rank masks and directional shifts),
  `CastlingRights`, `Move` (16-bit encoding with UCI display).
- `Position`: piece placement as bitboards plus a square array, with the
  game-state fields and accessors.
- FEN parsing: `Position::from_fen`, `Position::startpos`, `FenError`, with
  validation of king counts, pawn ranks, castling rights and the en passant
  square.
- FEN serialisation: `Position::to_fen` and `Display`, with round-trip tests.
- Zobrist keys (`board::zobrist`), generated at compile time from stream
  `rng::stream::ZOBRIST` of the default seed.
- `Position::hash`: Zobrist hash maintained incrementally, with
  `compute_hash` as the from-scratch reference. The en passant file is hashed
  only when an en passant capture is legal.
- `Position::make_move` / `unmake_move` with an `Undo` token, for every move
  kind: quiet moves, captures, double pawn pushes, en passant, castling and
  promotions.
- `Position::parse_move`: reads UCI coordinate notation and infers the move
  kind from the position.
- Whole-game regression tests (`tests/board_games.rs`).
- Documentation set: `README.md`, `AGENTS.md`, `CLAUDE.md`,
  `CONTRIBUTING.md`, this changelog and `docs/` (architecture, UCI, testing,
  roadmap, dependencies, data, NNUE).
- `attacks` module: knight attack table.
- King attack table.
- Pawn attack tables for both colours.
- Slider attacks by ray scanning (`bishop_attacks_by_scan`,
  `rook_attacks_by_scan`), the reference for the magic tables.
- Relevant-occupancy masks and subset enumeration for magic bitboards.
- Magic bitboards: `bishop_attacks`, `rook_attacks`, `queen_attacks`, with
  magic numbers found by the seeded RNG (`rng::stream::MAGICS`).
- `Position::attackers_to`, `is_attacked_by`, `checkers` and `in_check`.
- `movegen` module with `MoveList`, a fixed-capacity stack-allocated list.
- `pseudo_legal_moves`: knight, bishop, rook, queen and king moves, all pawn
  moves (pushes, captures, promotions, en passant) and castling.
- `legal_moves` and `Position::can_capture_king`.
- `perft` module: `perft` and `divide`.
- `perft` subcommand of the binary, with `--divide`, and a `help` command.
- Perft acceptance tests against published node counts (`tests/perft.rs`).
- Tree-walking consistency test of make/unmake, hashing and FEN
  (`tests/consistency.rs`).
- FEN validation rejects positions where the side not to move is in check
  (`FenError::OpponentInCheck`).
- `perft_copy_make` and `perft --copy-make`, with a recorded speed comparison
  against make/unmake.
- `eval` module: the `Evaluator` trait, `Score` and `relative_to`.
- Material evaluation: `piece_value`, `material_balance` and the `Material`
  evaluator.
- Game phase (`game_phase`, 0 to 24).
- `Tapered` middlegame/endgame score pairs with phase blending.
- Piece-square tables (`piece_square`, `piece_square_balance`), for all six piece kinds.
- `HandCrafted` evaluator (material plus tapered piece-square tables), its
  `Breakdown`, and `default_evaluator`.
- `eval` subcommand of the binary, printing the evaluation and its parts.
- `scripts/install_tools.py`: a Linux installer for pinned versions of Cute
  Chess, Ordo and lichess-bot, with offline tests. Not yet run end to end.
- `Evaluator` now requires `Send + Sync`, so it can be used from the search
  thread.
- `search` module: score constants and mate-score arithmetic.
- Fixed-depth negamax search with alpha-beta pruning (`search::Search`).
- Draw detection in search: insufficient material, repetition (with game
  history through `Search::with_history`) and the fifty-move rule.
- The principal variation (`Outcome::pv`).
- Search limits (`Limits`: depth, nodes, deadline) and an external stop flag.
- Iterative deepening (`Search::iterate`) with a progress `Report` per depth.
- Quiescence search: captures and queen promotions are played out before a
  position is evaluated, most valuable victim first.
- `search` subcommand of the binary: fixed-depth search with a line per depth.
- Pinned fixed-depth search results (`tests/search_pins.rs`).
- The search plays moves on copies of the position (copy-make) after
  measuring it 3 to 5% faster than make/unmake in the search loop.
- Brand assets in `branding/`: the engine's avatar and the NXD fractal
  background, all rights reserved and outside the code's GPL.
- The 128 magic numbers are embedded as constants (`attacks/magics.rs`), so
  the engine no longer searches for them at start-up. A test proves they are
  exactly what the seeded search finds.
- `movegen::find_legal_move`: turns a move written in UCI notation into a
  move only if it is legal. This is the entry point for input that is not
  trusted; `Position::parse_move` stays for trusted input such as recorded
  games.
- `uci`: parsing of UCI command lines into commands (`uci::parse`).
- `uci`: formatting of `info` and `bestmove` lines and of scores
  (`cp` and `mate`).
- `uci`: time management. A move gets an equal share of the remaining time
  (over `movestogo` or 30 moves) plus three quarters of the increment, never
  more than is on the clock less a 30 ms overhead.
- **The engine speaks UCI.** Started without arguments, the binary reads
  UCI commands (`uci`, `isready`, `ucinewgame`, `position`, `go`, `stop`,
  `quit`) and searches on its own thread.
- UCI option `Hash` (spin, default 16, 1 to 65536 MiB). It is accepted and
  stored but has no effect until there is a transposition table
  (milestone 7).
- UCI option `Threads` (spin, default 1, minimum 1, maximum 1): the search
  is single-threaded, so 1 is the only value accepted.
- `rng::entropy_seed`, the one permitted reader of system entropy, and
  `rng::stream::STRENGTH`, the stream for randomness that affects playing
  strength, used by the UCI layer.
- UCI options `DeterministicRNG` (check, default `false`) and `RngSeed`
  (spin, default 822286742, which is `0x31031996`). The seed of
  strength-affecting randomness comes from system entropy unless
  `DeterministicRNG` is on, and is logged with `info string` in reply to
  `uci`, at every `ucinewgame` without a chosen seed, and whenever an
  option changes it.
- `search::weakened_move`: chooses a move at reduced strength by searching
  every root move to a shallow depth and misjudging each score by a bounded
  random amount. Used when `UCI_LimitStrength` is on.
- UCI option `UCI_LimitStrength` (check, default `false`). When on, `go`
  plays a weakened move at the level set by `UCI_Elo`. When off, play is
  exactly as before.
- UCI option `UCI_Elo` (spin, default 1200, 400 to 1800): the rating to play
  at when `UCI_LimitStrength` is on. **Not calibrated**: the settings are
  ordered, but what rating each really plays at is measured in milestone 6.
- Integration tests that drive the engine binary over pipes
  (`tests/uci.rs`).
- Added Ladder Baseline 1 reference results (docs/testing/)
- `docs/LICHESS.md`: the Lichess bot policy, the facts and rules it rests
  on, a checklist for the maintainer, and the anti-abuse rules.
- UCI option `Move Overhead` (spin, default 30, 0 to 5000 ms): time kept
  back from every time limit for delays the engine cannot measure, such as
  the network between a Lichess game and the engine.

[Unreleased]: https://github.com/NexxusDrakoMultimedia/Vyvrael-Chess/compare/v0.6.0...HEAD
[0.6.0]: https://github.com/NexxusDrakoMultimedia/Vyvrael-Chess/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/NexxusDrakoMultimedia/Vyvrael-Chess/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/NexxusDrakoMultimedia/Vyvrael-Chess/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/NexxusDrakoMultimedia/Vyvrael-Chess/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/NexxusDrakoMultimedia/Vyvrael-Chess/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/NexxusDrakoMultimedia/Vyvrael-Chess/compare/v0.1.0-alpha.2...v0.1.0
[0.1.0-alpha.2]: https://github.com/NexxusDrakoMultimedia/Vyvrael-Chess/compare/v0.1.0-alpha.1...v0.1.0-alpha.2
[0.1.0-alpha.1]: https://github.com/NexxusDrakoMultimedia/Vyvrael-Chess/releases/tag/v0.1.0-alpha.1
