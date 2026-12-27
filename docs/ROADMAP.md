# Roadmap

Milestones are done in order, one branch per milestone. A finished milestone
is reviewed and merged into `main`, and the next one branches from there. At the start of a milestone its chunk
checklist is written here; items are ticked off in the commits that complete
them.

## Status

| # | Milestone | Branch | Status |
| --- | --- | --- | --- |
| 0 | Setup, licence, documentation set | `milestone/0-setup` | done, merged into `main` |
| 1 | Board | `milestone/1-board` | done, merged into `main` |
| 2 | Move generation | `milestone/2-movegen` | done, merged into `main` |
| 3 | Evaluation (hand-crafted) | `milestone/3-eval` | done, merged into `main` |
| 4 | Search core (negamax, alpha-beta, iterative deepening, quiescence) | `milestone/4-search` | done, merged into `main` |
| 5 | UCI | `milestone/5-uci` | done, merged into `main` |
| 6 | Strength testing | `milestone/6-strength-testing` | done, merged into `main` |
| - | Preparation before milestone 7: diagnostics, a suite runner and small UCI features (the [A] items of "Extra features and QoL") | `task/pre-7-tooling-and-qol` | done, merged into `main`; the second half of KI-12 was measured after 0.2.0 and dropped |
| 7 | Search heuristics (move ordering, transposition table, null move, late move reductions), each accepted by SPRT | `milestone/7-search-heuristics` | done, merged into `main` on 2026-11-28; items 4, 7, 8, 11, 12 and 14 to 16 of its checklist were deferred beyond it and taken up in the small search items (row below). Its strength was measured in Ladder Baseline 3 ([results-0.2.0.md](testing/results-0.2.0.md)) and `UCI_Elo` calibrated again on that ladder's scale |
| - | Extra features with and after milestone 7 (the [B] items) | within milestone 7, or a branch each | in progress: `Clear Hash`, `hashfull`, `go mate`, `searchmoves` and reverse futility pruning done in milestone 7; the other search features deferred beyond it and taken up in the small search items (row below); pondering done on `task/pondering`, merged into `main` on 2026-12-01; the `tune` tool not started |
| - | Larger extra features (the [C] items), asked about first | a branch each | not started |
| - | Small search items of milestone 7, tested at a fixed node count | `tooling/fixed-nodes`, then `task/small-search-items` | done, merged into `main` on 2026-12-01: the method decided 2026-11-30; items 4, 8, 11, 7, 14 and 12 kept (H1), items 15 (H0) and 16 (undecided) reverted; confirmed at 10+0.1 against `99f99ad` (+218.5 +/- 43.3 Elo, H1); the review's findings fixed, and one limit recorded as KI-16 |
| - | KI-16: check a mate before deepening stops | `task/ki16-mate-stop` | done, merged into `main` on 2026-12-01: the check of a mate (decided 2026-12-01); SPRT [-5, 0] at 100,000 nodes a move against `b6e4f6e`: H1, 0.0 +/- 4.0 Elo in 19,601 games of near-identical play; the review's findings fixed |
| - | Queued task 2: benchmark and speed up | `task/2-benchmark` | done, merged into `main` on 2026-11-30: the bench about 55% faster with every node count unchanged; 59.1% against 0.2.0 in 400 games at 10+0.1 ([results-dev-9087760.md](testing/results-dev-9087760.md)) |
| - | After 0.2.0: the second half of KI-12 and the rest of KI-10 | `task/ki12-ki10` | done, merged into `main`: KI-10 fixed; the overhead change measured and dropped, KI-12 kept as an accepted limit |
| 8 | Open data tooling | `milestone/8-data` | done, merged into `main` on 2026-12-01 (see "Milestone 8: open data tooling"; KI-2 fixed). The October 2026 game file was downloaded and the Lichess bot's book built from it on 2026-12-01 (see DATA.md, "Artefacts in use", and "Opening book for the Lichess bot (step 11)"); the puzzle suite still waits for the maintainer |
| 9 | Neural evaluation (NNUE) | `milestone/9-nnue` | done, merged into `main` on 2026-12-05 (see "Milestone 9: neural evaluation (NNUE)"): the first net, `vyvrael-40`, accepted by SPRT against 0.3.0 on 2026-12-05 (H1, 69 - 1 - 4 in 74 games) and embedded, `UseNNUE` on by default; 0.4.0, released on 2026-12-05, is the first release with it |
| 10 | Endgame tablebases (optional, needs approval) | `milestone/10-tablebases` | done, merged into `main` on 2026-12-23: 3 to 5 pieces, off by default; SPRT [-5, 0] with the tables on against off: H1, +3.0 +/- 6.0 Elo in 7,315 games, no gain claimed; the speed on the Linux machine is still to be measured; see "Milestone 10: endgame tablebases (Syzygy)" |
| 11 | Search, second pass | `milestone/11-search-second-pass` | done, merged into `main` on 2026-12-26 (see "Milestone 11: search, second pass"): the transposition table, items 1 to 4 and 6 to 8 and the tuned numbers accepted by SPRT, item 5 (history in the reductions) measured and dropped; H1 against 0.5.0 at 10+0.1 |
| - | The website and the branding (requested 2026-12-23) | `tooling/website` | done, merged into `main` on 2026-12-23 and live (see "The website and the branding") |
| 12 | Time management | `milestone/12-time-management` | not started |
| 13 | Parallel search | `milestone/13-parallel-search` | not started |
| 14 | NNUE, second generation | `milestone/14-nnue-2` | not started |
| 15 | Style: measuring "playing for the attack" | `milestone/15-style` | not started; its acceptance rule is decided (2026-12-04) |
| 16 | The road to 1.0.0 | `milestone/16-road-to-1.0.0` | not started |
| - | Smaller features accepted on 2026-12-04 (the table in "Ideas for later") | `tooling/sprt-queue`, `tooling/bot-summary`, `tooling/fuzzing`; the rest within milestones 14 and 16 | the queue of SPRTs done on 2026-12-23; the others not started |

## Order of work

Decided by the maintainer on 2026-11-21. The milestones keep their numbers,
but two tasks and the tooling are done between them, so the order in which
work is actually done is this:

1. **The tooling branch** (`tooling/testing-scripts`): the match and rating
   scripts and the installer. See "Testing tooling (before milestone 6)".
   Done on 2026-11-21.
2. **Queued task 1:** the options `Seed` and `Variety` and the `bench`
   command. See "Queued work". Done on 2026-11-22.
3. **Milestone 6:** strength testing. Done on 2026-11-23.
4. **The preparation branch** (`task/pre-7-tooling-and-qol`, added by the
   maintainer on 2026-11-27; done on 2026-11-27, and KI-12's second half
   was measured after 0.2.0 and dropped): the small items of "Extra features and QoL"
   that need no SPRT, so that milestone 7 has diagnostics and a quick test
   runner to work with.
5. **Milestone 7:** search heuristics. Done on 2026-11-28.

What follows 0.2.0 was confirmed by the maintainer on 2026-11-29:

6. **The leftovers from 0.2.0** (`task/ki12-ki10`): the second half of
   KI-12 and the rest of KI-10. See "After 0.2.0: KI-12 and KI-10". Done
   on 2026-11-29.
7. **Queued task 2:** benchmark and speed up. Planned 2026-11-29: see
   "Queued work", section 2. Done on 2026-11-30.
8. **A pass over the deferred small search items** of milestone 7 (items
   4, 7, 8, 11, 12, 14, 15 and 16). How to test them cheaply is proposed
   first and decided by the maintainer before anything is built: decided
   on 2026-11-30 ([proposals/small-search-items.md](proposals/small-search-items.md);
   checklist under "Small search items (after task 2)"). Every item
   tested, confirmed, reviewed and merged on 2026-12-01. KI-16, found by
   the review, was fixed after it on `task/ki16-mate-stop` (the method
   decided 2026-12-01: a check of the mate with no reductions or pruning
   on a guess), merged on 2026-12-01.
9. **Pondering**, on a branch of its own (`task/pondering`). Planned
   2026-12-01: see "Pondering (after the small search items)". Built and
   checked by real games the same day (both runs pass, TESTING.md
   "Pondering in real games"), reviewed and merged on 2026-12-01.
10. **Milestone 8:** open data tooling, KI-2 first, with a reproducible
    builder of a Polyglot opening book from the Lichess database.
    Planned and built 2026-12-01 (KI-2 fixed by
    `Position::from_fen_repaired`): see "Milestone 8: open data tooling".
    Reviewed and merged on 2026-12-01.
11. **The opening book for the Lichess bot**: documentation and
    configuration only, on a small branch of its own. Planned 2026-12-01:
    see "Opening book for the Lichess bot (step 11)". Built, reviewed and
    merged on 2026-12-01; the bot opens from the book since that night.
12. **Release 0.3.0** (the maintainer, 2026-12-01): everything since
    0.2.0 (the speed-ups, the small search items, the KI-16 fix,
    pondering, milestone 8 and the bot's book), prepared with
    `/release-prep` as [RELEASING.md](RELEASING.md) says. Its main work is
    measurement, run by the maintainer: a rating against the ladder,
    complete games in cutechess-cli, and `UCI_Elo` calibrated again
    (KI-8: the calibration predates the small search items). The Lichess
    bot then moves to 0.3.0 with its book.
13. **After 0.3.0, the maintainer chooses** among the three below, with
    0.3.0 as the measured baseline for every gain:
    - **The `tune` tool**: terms it is to tune that do not exist yet (king
      attack, king safety, mobility) are added first, each with its SPRT.
      The reader of Lichess's evaluation database and a labelled-position
      export come with it (moved from milestone 8 on 2026-12-01), in the
      format it needs. Moved after 0.3.0 so that its gains are measured
      apart from the search's.
    - **Chess960**, asked about first: castling rules, perft against the
      published numbers, and Chess960 challenges for the bot.
    - **Milestone 9:** NNUE. Chosen: begun on 2026-12-04 and merged on 2026-12-05 (see
      "Milestone 9: neural evaluation (NNUE)"). The `tune` tool and
      Chess960 keep their places as the maintainer's choices.
14. **Milestone 10:** tablebases, optional; approved by the maintainer on
    2026-12-10, resumed on 2026-12-22 and merged on 2026-12-23.
15. **Milestones 11 to 16**, in numerical order: search second pass,
    time management, parallel search, NNUE second generation, style,
    the road to 1.0.0. Proposed by the agent and accepted by the
    maintainer on 2026-12-04, who left the order to the agent; see
    "Milestones 11 to 16". Milestone 11 was done and merged on 2026-12-26.

An in-engine book reader is not scheduled: only if the maintainer asks.
KI-14 is part of milestone 16; KI-11, KI-13 and KI-15 on a small tooling branch if the maintainer
says yes.

**Where things run** (the maintainer, 2026-11-21): strength is measured on
the Windows workstation, where Ladder Baselines 1 and 2 and the results of
0.1.0-alpha.1 were played, so that later measurements can be compared with
them. lichess-bot runs on the Linux machine only. The scripts and the
installer still work on both systems.

Where the releases fall: **0.1.0-alpha.1** came before step 1, after
milestone 5; **0.1.0-alpha.2** follows step 2; **0.1.0** follows step 3;
**0.2.0** follows step 5; **0.3.0** is step 12; **0.4.0** follows
milestone 9, the choice made in step 13; **0.5.0** follows milestone 10. The
casual-only Lichess bot starts once the maintainer has tagged
0.1.0-alpha.1, so it runs alongside all of the steps above; rated games
and matchmaking start with the 1.0.0 release, not before (the
maintainer, 2026-12-01), once the branding is done and the maintainer's
open choices are made.

## Milestone 0: setup

- [x] Cargo workspace skeleton (engine crate + two tool stubs)
- [x] `.gitignore` and `.gitattributes`
- [x] Toolchain pin and release profile
- [x] GitHub Actions CI
- [x] `LICENSE.md` (verbatim GPLv3)
- [x] `AGENTS.md` and `CLAUDE.md`
- [x] `README.md`
- [x] `CONTRIBUTING.md`
- [x] `CHANGELOG.md`
- [x] `docs/ARCHITECTURE.md`
- [x] `docs/UCI.md`
- [x] `docs/TESTING.md`
- [x] `docs/ROADMAP.md`
- [x] `docs/DEPENDENCIES.md` and `docs/DATA.md`
- [x] `docs/NNUE.md`

## Milestone 1: board

Scope: the `rng` module first, then bitboards, FEN parse/serialise,
make/unmake and Zobrist hashing (keys from the seeded RNG), with unit tests
for FEN round-trips and make/unmake restoring the exact position.

Zobrist hashing is ordered before make/unmake so that make/unmake maintains
the hash incrementally from its first commit and every test can compare it
with a from-scratch recompute.

- [x] `rng`: SplitMix64 generator, `DEFAULT_SEED`, golden-value tests
- [x] `rng`: derived streams (base seed + stream index)
- [x] `rng`: unbiased bounded integers
- [x] `board`: `Color`
- [x] `board`: `Square` with coordinate parsing and display
- [x] `board`: `PieceKind` and `Piece` with FEN characters
- [x] `board`: `Bitboard` type, set operations and bit iteration
- [x] `board`: file/rank masks and directional shifts
- [x] `board`: `CastlingRights`
- [x] `board`: `Move` encoding with coordinate-notation display
- [x] `board`: `Position` piece placement (bitboards + mailbox)
- [x] `board`: FEN parsing (syntax)
- [x] `board`: FEN position validation (kings, pawns, castling, en passant)
- [x] `board`: FEN serialisation and round-trip tests
- [x] `board`: Zobrist keys from the seeded RNG
- [x] `board`: position hash (from scratch + incremental on placement)
- [x] `board`: make/unmake for quiet moves and captures
- [x] `board`: make/unmake for double pawn pushes and en passant
- [x] `board`: make/unmake for castling
- [x] `board`: make/unmake for promotions
- [x] `board`: coordinate-notation move parsing against a position
- [x] `board`: whole-game make/unmake regression test
- [x] End-of-milestone doc drift pass

Added during the milestone: a fix for the hash when pawns are edited beside
an en passant square, and three follow-ups from the end-of-milestone review
(documented and fully tested square constants, missing Black test cases, a
version test that can fail).

What milestone 1 leaves open is recorded under "Known issues" below.

## Known issues

Limitations in the code as it stands, each with what it affects and when it
is due to be fixed. An entry is removed in the commit that fixes it; a
limit that is accepted rather than fixed stays, with no fix planned.
Where the design behind an issue is explained elsewhere, it is in
[ARCHITECTURE.md](ARCHITECTURE.md) (KI-8), [UCI.md](UCI.md)
(KI-12, KI-14, KI-17) or [TESTING.md](TESTING.md) (KI-8, KI-11, KI-12,
KI-13, KI-14).

**Left for after 0.2.0** (the maintainer, 2026-11-29): KI-2, KI-10,
KI-11, KI-12 and KI-13 are not fixed before the release, because a
change to the engine now would un-measure it: the rating and the
calibration hold for the build measured. KI-12 and the rest of KI-10
came first after the release, on `task/ki12-ki10`: KI-10 is fixed there
and its row is gone, and KI-12 is accepted as a limit, with no fix
planned (see "After 0.2.0: KI-12 and KI-10"). KI-14 and KI-15 were recorded while
the release was prepared and wait likewise. KI-16 was found by the
review of the small search items (2026-12-01) and recorded rather than
fixed on that branch (the maintainer's choice); it is fixed on
`task/ki16-mate-stop`, merged into `main`, which checks a mate with a search that neither
reduces nor prunes on a guess before deepening stops, and its row is gone.
KI-2 is fixed in milestone 8 by an opt-in repair mode for FENs, and its
row is gone. KI-17 came with the `EvalFile` option (milestone 9).

| # | Issue | Effect today | Fix planned |
| --- | --- | --- | --- |
| KI-8 | **The hand-crafted evaluation is untuned, and strength is measured for the builds named here only.** Since milestone 9 the evaluation in use by default is the network `vyvrael-40` (`UseNNUE` on, the net embedded); every measurement in this cell is of the hand-crafted evaluation, which `UseNNUE` off still selects, and the next cell gives the network's. The hand-crafted evaluation is tested for correctness (symmetry, material, phase arithmetic); its values and tables are reasoned, not tuned. Milestone 6 measured 0.1.0-alpha.2 on Ladder Baseline 2 (full-strength play did not change from then until milestone 7 began: the bench counted 16,611,416 nodes throughout): between Stockfish 19-1800 and Rodent IV-2000, level with 0.1.0-alpha.1 within the noise ([results-0.1.0-alpha.2.md](testing/results-0.1.0-alpha.2.md)). The same search was measured again for the 0.1.0 release, as an `avx2` build with other openings: level with Rodent IV-2000 and 0.1.0-alpha.2, 56 points lower on the scale, which is the spread between such runs ([results-0.1.0.md](testing/results-0.1.0.md)). After milestone 7 the build of 0.2.0 was measured in Ladder Baseline 3, a round robin of 44 engines with the three earlier builds in it: 19th, level with Tantabus 1.0.2 and Stockfish 19-2400, and it won all twelve games against the earlier builds, which finished level with one another and with Rodent IV-2000 ([results-0.2.0.md](testing/results-0.2.0.md)). That rests on 172 games, four against each opponent, on another ladder's scale than the earlier two measurements. After queued task 2, which changed no node count, an `avx2` build of `9087760` scored 59.1% against that build of 0.2.0 in 400 games (+64 ± 28 Elo, the worth of the speed at 10+0.1), and rated 53 points above it in one Ordo run with Baseline 3's games ([results-dev-9087760.md](testing/results-dev-9087760.md)). | A measurement holds for its build only: any change to search or evaluation makes it out of date. `UCI_Elo` was calibrated again for the search of 0.3.0 on 2026-12-02, on Ladder Baseline 3's scale (730 to 1690, default 1100; TESTING.md, "Calibration of `UCI_Elo` (0.3.0)"), and the build of 0.3.0 was placed 17th of 45 in one Ordo run with Baseline 3's games, 236 points above 0.2.0 in the same run, after scoring 81.3% against it in 400 games ([results-0.3.0.md](testing/results-0.3.0.md)); both are provisional and hold for that search with the hand-crafted evaluation. Neither holds for the engine as it starts since the network is on by default. The build of 0.4.0, with the network, was placed 10th of 46 in one Ordo run with Baseline 3's games, between Orion 1.1 and Rodent IV, after scoring 97.8% against 0.3.0 in 400 games ([results-0.4.0.md](testing/results-0.4.0.md)). `UCI_Elo` was calibrated again with the network on 2026-12-05, for the search of 0.4.0 (930 to 2020, default 1360; TESTING.md, "Calibration of `UCI_Elo` (0.4.0)"), provisional as before; with `UseNNUE` off the same numbers now play well below themselves (not measured). The network's SPRT against the release build of 0.3.0 at 10+0.1 (H1 at [0, 10]: 69 - 1 - 4 in 74 games, Elo 549.7 +/- 257.1, run `63e0b41589cb` in [sprt-history.md](testing/sprt-history.md)) is a rough estimate with its margin, not the size of the gain. 0.4.0 is the first release with the network; its placement and its calibration are provisional and hold for its build. Since 2026-12-08 the reference ladder is Ladder Baseline 4, in which the released file of 0.4.0 finished 20th of 46, between Rodent IV and CT800 1.46 ([ladder-Baseline-4.md](testing/ladder-Baseline-4.md)), and `UCI_Elo` was calibrated against it on 2026-12-10, the same thirteen weakenings played by the released file (850 to 2030, default 1360; TESTING.md, "Calibration of `UCI_Elo` against Ladder Baseline 4 (2026-12-08)"). It was calibrated again on 2026-12-27 for the search of milestone 11 (830 to 2070, default 1330; "Calibration of `UCI_Elo` for 0.6.0 (2026-12-27)"), and its full strength was placed 17th of 47 in one Ordo run with Baseline 4's games, between Inanis 1.6.0 and Wahoo 4.0.0, after scoring 71.0% against 0.5.0 in 400 games ([results-0.6.0.md](testing/results-0.6.0.md)). | Tuning the terms by SPRT follows from milestone 7 on. `UCI_Elo` is calibrated again for each release whose search or evaluation changed (the maintainer runs the matches). |
| KI-12 | **A long game without increment, at a clock of a second or less, can be lost on time.** The plan never spends the `Move Overhead` reserve, but what it cannot see (the first depth, the GUI) still comes off the clock, and without an increment nothing puts time back. | Seen once in the soak test (TESTING.md): 1 of 204 games at 1+0 seconds. None at 3+2 or 60+0 seconds, and none in games with an increment; the Lichess bot's games all have one. | None: an accepted limit (the maintainer, 2026-11-29). A plan keeps the reserve longer only by thinking less on every move; taking the overhead off first did that and cost 181.7 +/- 36.8 Elo at 0.1+0 ("Move Overhead taken off first" in TESTING.md). |
| KI-11 | **The installer does not repair a half-made virtual environment for lichess-bot.** If the first run fails while creating it (seen on the Linux machine when Python's `venv` package was missing), the folder is left without `pip`, and later runs reuse it and fail with "No module named pip". | Installing lichess-bot fails again and again until the folder is removed by hand: delete `venv` inside the lichess-bot folder under the install prefix and run the installer again. Nothing else is lost; `config.yml` is kept elsewhere. | Not scheduled: the maintainer declined a fix for now (2026-11-21). The fix would be to check that `pip` works in an existing environment and recreate it if not. |
| KI-13 | **A failed rating leaves Ordo's empty output files behind.** When Ordo fails (for example on games that are not connected), `rate.ps1` and `rate.sh` stop with Ordo's status, but the text and CSV files Ordo had already created stay in place, empty. | A stray pair of empty `-ratings.txt` and `.csv` files next to the PGNs after a failed rating; the next run with the same `-Out` overwrites them. Seen in the smoke test (TESTING.md). | Not scheduled: the maintainer decides. A fix would remove the two files when Ordo fails, if the script created them. |
| KI-14 | **Nothing can be played between `UCI_Elo` 2070 and full strength.** The weakened search scores every legal move separately to the same depth, which costs far more than the ordinary search: at 10+0.1 a move gets about 0.26 s, six plies took 0.22 to 0.29 s and seven 0.62 to 0.65 s with the hand-crafted evaluation, and the network makes each node slower. So the calibration stops at six plies with 5 centipawns of misjudgement, measured at 2070 on Ladder Baseline 4's scale for the search of 0.6.0 (2030 for 0.4.0), and full strength is about 2,750 for 0.6.0 (2,590 for 0.4.0 and 0.5.0; "Calibration of `UCI_Elo` for 0.6.0 (2026-12-27)" in TESTING.md). | A hole of about 680 points for 0.6.0 (about 560 for 0.4.0 and 0.5.0, about 570 on Baseline 3's scale, about 530 for 0.3.0, about 410 for 0.2.0), in which no strength can be chosen (about 700 before the range was extended from 1380). The six-ply settings also depend on the time for a move: measured at 10+0.1, where with the network they fell back to five or four plies on about one move in five, they play stronger than their number at slower time controls and weaker at faster ones. | Milestone 16 (the road to 1.0.0): another mechanism for the upper levels (the ordinary search with a depth cap), measured and calibrated like the others. |
| KI-15 | **The installer cannot fetch 0.1.0-alpha.1.** `install_tools.py --vyvrael <version>` looks for release files named as they have been since 0.1.0-alpha.2. The files of 0.1.0-alpha.1 follow an older pattern (`vyvrael-0.1.0-alpha.1-windows-x86_64.exe` and the like), which it does not know. | Tools only: that one release cannot be put in place by the installer, for lichess-bot or beside the ladder's engines. Its files can still be downloaded from the release page by hand. No other release is affected. | Not scheduled; after 0.2.0 at the earliest. A fix would teach the installer the older names for that one version. |
| KI-17 | **A path with a run of spaces or tabs cannot be given to `EvalFile` or `SyzygyPath`.** The command reader splits a line at white space and joins a value's words with single spaces, so `my  nets/a.nnue` (two spaces) arrives as `my nets/a.nnue`; so does a path with a tab. Single spaces are kept. | The file or folder is not found and the option is refused with the path as it was read, so the cause is visible. No other option takes free text. | No fix planned unless someone needs it: keep the raw text of a string option's value. Rename the folder or use a path without such a run. |

## Milestone 2: move generation

Scope: attack tables (magic bitboards for sliders, found with the seeded
RNG), legal move generation, and perft against the published reference node
counts. Move generation is not done until every perft test passes. Also due
here: known issues KI-1, KI-4, KI-5 and KI-6.

Approach: generate pseudo-legal moves per piece type, then filter out the
ones that leave the mover's king attacked by making the move and testing.
This is the simplest correct design; a faster pin-aware generator can replace
it later behind the same interface, with perft as the safety net.

- [x] `attacks`: knight attack table
- [x] `attacks`: king attack table
- [x] `attacks`: pawn attack tables
- [x] `attacks`: slider attacks by ray scanning (the reference implementation)
- [x] `attacks`: relevant-occupancy masks and subset enumeration
- [x] `attacks`: magic numbers found with the seeded RNG, bishop and rook tables
- [x] `board`: attackers of a square and in-check detection
- [x] `movegen`: `MoveList`
- [x] `movegen`: pseudo-legal knight moves
- [x] `movegen`: pseudo-legal king moves (without castling)
- [x] `movegen`: pseudo-legal bishop, rook and queen moves
- [x] `movegen`: pawn pushes and double pushes
- [x] `movegen`: pawn captures
- [x] `movegen`: promotions
- [x] `movegen`: en passant
- [x] `movegen`: castling
- [x] `movegen`: legality filter and `legal_moves`
- [x] `perft`: node counting with divide
- [x] `perft`: `perft` subcommand of the binary
- [x] perft test: start position
- [x] perft test: Kiwipete (position 2)
- [x] perft test: position 3
- [x] perft test: position 4 and its mirror
- [x] perft test: position 5
- [x] perft test: position 6
- [x] KI-6: perft-driven consistency check of make/unmake and hashing
- [x] KI-5: FEN rejects positions where the side not to move is in check
- [x] KI-1: hash the en passant file only when the capture is legal
- [x] KI-4: measure make/unmake against copy-make with perft
- [x] End-of-milestone review and doc drift pass

Added during the milestone: known issue KI-7 (start-up cost of the magic
search), and from the end-of-milestone review a FEN check against impossible
material (which could overflow the move list) and several strengthened tests.
The review also ran perft on further published positions beyond the six in
the test suite and found no wrong count.

## Milestone 3: evaluation (hand-crafted)

Scope: a static evaluation of a position in centipawns, material first and
then piece-square tables with tapered middlegame/endgame blending, behind an
interface that a neural network can implement later. The hand-crafted
evaluation stays as fallback and baseline.

Evaluation cannot be judged by SPRT yet: that needs search (milestone 4) and
the match scripts. Until then it is checked for correctness
only (symmetry, known material balances, phase arithmetic), and its strength
was recorded as unmeasured in known issue KI-8 (first measured in
milestone 6).

The piece-square tables are written for this project from general chess
principles (they are not copied from another engine), leaning towards the
project's style: active pieces, advanced pawns and pressure towards the
enemy king. They are a starting point to be tuned once SPRT exists.

- [x] `eval`: `Evaluator` interface and score conventions
- [x] `eval`: material evaluator
- [x] `eval`: game phase
- [x] `eval`: tapered scores (middlegame/endgame pairs and blending)
- [x] `eval`: piece-square table framework with pawn tables
- [x] `eval`: knight and bishop tables
- [x] `eval`: rook and queen tables
- [x] `eval`: king tables
- [x] `eval`: hand-crafted evaluator (material plus tables, tapered)
- [x] `cli`: `eval` subcommand with a breakdown
- [x] End-of-milestone review and doc drift pass

The end-of-milestone review found no defect in the evaluation code. It
strengthened the tests (the blended total is now pinned at phases between
the endpoints) and corrected two comments that overstated what the tables do.

## Milestone 4: search core

Scope: the part of search that everything else depends on. Negamax with
alpha-beta pruning, iterative deepening and quiescence search, plus what a
search needs to be correct in a real game: mate scores, draw detection, a
principal variation, and a way to stop. Move ordering, the transposition
table, null-move pruning and late move reductions are milestone 7, where
each can be accepted by SPRT.

There is no earlier search to compare against, so this milestone is checked
by correctness, not strength: forced mates are found at the right depth,
alpha-beta returns exactly the score of a plain minimax search, draws are
recognised, and fixed-depth node counts are pinned so that any change in
behaviour is noticed.

- [x] `eval`: `Send + Sync` bounds on `Evaluator`
- [x] `search`: score constants and mate-score arithmetic
- [x] `search`: negamax with alpha-beta at fixed depth
- [x] `search`: draw detection (fifty-move rule, repetition, bare material)
- [x] `search`: principal variation
- [x] `search`: limits and stopping (depth, nodes, time, stop flag)
- [x] `search`: iterative deepening with progress reports
- [x] `search`: quiescence search, with captures ordered most valuable victim
  first
- [x] `cli`: `search` subcommand
- [x] `search`: pinned fixed-depth node counts
- [x] `search`: measure make/unmake against copy-make and choose
- [x] End-of-milestone review and doc drift pass

## Milestone 5: UCI

Chunk checklist. One commit per item unless noted.

- [x] `attacks`: embed the magic numbers as constants, with the search kept
  as a test (fixes KI-7)
- [x] `movegen`: find a move given as text among the legal moves (fixes KI-3)
- [x] `uci`: command parsing (`uci`, `isready`, `ucinewgame`, `position`,
  `go`, `stop`, `setoption`, `quit`)
- [x] `uci`: output formatting (`info`, scores, `bestmove`)
- [x] `uci`: time management (from `wtime`, `btime`, increments,
  `movestogo`, `movetime` to a deadline)
- [x] `uci`: the engine session and protocol loop, with the search on its
  own thread; the binary runs it when started without arguments
- [x] `uci`: option `Hash`
- [x] `uci`: option `Threads`
- [x] `rng`: a seed from system entropy and the stream for
  strength-affecting randomness
- [x] `uci`: options `DeterministicRNG` and `RngSeed`
- [x] `search`: weakened move choice for limited strength
- [x] `uci`: option `UCI_LimitStrength`
- [x] `uci`: option `UCI_Elo` (uncalibrated until milestone 6)
- [x] Integration test: drive the binary over stdin and stdout
- [x] End-of-milestone review and doc drift pass

Design decisions taken at the start of the milestone:

- **Illegal input never reaches `make_move`.** A move in a `position`
  command is looked up among the legal moves. If one is not found the whole
  command is refused with an `info string` and the previous position stays.
- **One search thread.** The loop reads commands on the main thread and the
  search runs on a second one, so `stop`, `isready` and `quit` are answered
  while it thinks. `Threads` is offered with a minimum and maximum of 1 until
  a parallel search exists.
- **`Hash` is accepted and stored but has no effect yet.** There is no
  transposition table before milestone 7. The option exists now because
  match tools set it.
- **No pondering, `searchmoves` or `go mate`.** They are not offered;
  unknown `go` words are ignored, as the protocol asks.
- **Weakening (for `UCI_LimitStrength`)**: search every root move to a
  shallow depth that grows with `UCI_Elo`, add random noise that shrinks with
  it to each move's score, and play the best noisy score. Mistakes are then
  moves that looked nearly as good, not random ones. The numbers are
  provisional until calibration in milestone 6.

## Milestones 6 to 10

Scope summaries live in the "Build order" section of
[AGENTS.md](../AGENTS.md). Each milestone's chunk checklist is added here when
that milestone starts, and must include the known issues due in it:

- Milestone 6: calibration of `UCI_Elo` (KI-8 was measured for
  0.1.0-alpha.2).
- Milestone 7: KI-9 (fixed), KI-10 (narrowed, fixed after 0.2.0); KI-8
  measured again.
- The preparation branch before milestone 7: KI-12 (narrowed).
- After 0.2.0, `task/ki12-ki10`: KI-10 (fixed); KI-12 (its second half
  measured and dropped, the entry kept as an accepted limit).
- Milestone 8: KI-2 (fixed).
- Milestone 9: none due; KI-8 rewritten for the network (not measured on
  the ladder, `UCI_Elo` not calibrated for it); KI-17 recorded.
- Not yet scheduled: KI-11, KI-13, KI-15.
- Milestone 16: KI-14.

## Planned features

Committed features that are not a milestone of their own. Each is scheduled
into the milestones named here and added to their chunk checklists.

### Strength limiting with the standard UCI options

Let a GUI or `lichess-bot` make Vyvræl play at a chosen, weaker rating using
the two options defined by the UCI protocol:

- `UCI_LimitStrength` (check, default `false`): when `true`, the engine
  plays at the rating in `UCI_Elo` instead of full strength.
- `UCI_Elo` (spin): the target rating. Its minimum, maximum and default are
  set from measured strength, not guessed.

Plan:

- **Milestone 5 (UCI), done:** both options exist and are wired to the
  weakening mechanism (`search::weakened_move`), uncalibrated.
- **Milestone 6 (strength testing), done (provisional):** calibrated. The
  limited engine played at several `UCI_Elo` settings against opponents of
  known rating, the mapping from setting to measured Elo was fitted, and
  `UCI_Elo` then ran from 1110 to 1630 with a default of 1360 (720 to
  1670 with a default of 1080 from the calibration of 0.2.0, 730 to 1690
  with a default of 1100 from that of 0.3.0, 930 to 2020 with a default
  of 1360 from that of 0.4.0, with the network, and 850 to 2030 with a
  default of 1360 from the calibration against Ladder Baseline 4 on
  2026-12-08, the same weakenings on that ladder's scale, and 830 to 2070
  with a default of 1330 for the search of 0.6.0). The method,
  the opponents and the results are in `TESTING.md` ("Calibration of
  `UCI_Elo`"). The calibration holds for the build measured, on the
  ladder's scale.

Constraints that already apply:

- Weakening is **strength-affecting randomness** (see the randomness rules in
  [AGENTS.md](../AGENTS.md)). It draws from the `rng` module, is seeded from
  system entropy by default, and is reproducible with a fixed `Seed`. It
  gets its own row in the randomness table in
  [ARCHITECTURE.md](ARCHITECTURE.md).
- With `UCI_LimitStrength = false` (the default) play must be unchanged: no
  node, time or Elo difference. This is checked with a fixed-depth node-count
  comparison.
- The weakening mechanism was chosen in milestone 5: search every root move
  to a shallow depth, misjudge each score by a bounded random amount, play
  the best. It is described under "Playing below full strength" in
  [ARCHITECTURE.md](ARCHITECTURE.md). Weak play should still look like
  chess: plausible mistakes rather than random moves.

**The calibration is re-measured.** `UCI_Elo` and the engine's Ordo rating
are measured again after milestone 7 (done on 2026-11-28, on Ladder
Baseline 3's scale: 720 to 1670, default 1080, through thirteen measured
settings of two to six plies) and after queued task 2 (done on
2026-11-29: `UCI_Elo` 1670 rated where it was calibrated, so the table
stands; [results-dev-9087760.md](testing/results-dev-9087760.md)),
because both change the engine's strength, and again for 0.3.0 after the
small search items (done on 2026-12-02: 730 to 1690, default 1100;
TESTING.md, "Calibration of `UCI_Elo` (0.3.0)"). The calibration of 0.1.0
was provisional, and the release notes of 0.2.0 say so; those of 0.2.0
and 0.3.0 are provisional too: each holds for the builds measured.

**What scale `UCI_Elo` is on.** The calibration maps `UCI_Elo` to the scale
of the reference ladder (Ladder Baseline 2 for the calibration of
milestone 6; Ladder Baseline 3 from the next calibration on, the
maintainer's decision of 2026-11-28), and its Ordo anchor (Stockfish 19 = 0), shifted by a
fixed 3,500 points so that every setting is positive (Stockfish 19 =
3,500; the maintainer's decision of 2026-11-22, worded in `TESTING.md`,
"The scale of `UCI_Elo`"), not to Lichess, CCRL or FIDE ratings. That scale is stretched by lopsided results,
most visibly at the low end: the limited-strength engines of the baseline
rate far below the numbers in their names. So documentation and the bot's profile must say which scale a number
refers to, and must not state a Lichess rating that the measurements do not
support.

Decided: there will be no non-standard `Skill Level` option. Strength is
limited only through the two standard options above.

## Releases

Decided by the maintainer on 2026-11-20. Versions follow Semantic
Versioning; before 1.0.0 a minor version may change anything. Tags are
annotated, `vX.Y.Z`, and made by the maintainer only.

| Version | When | What it needs |
| --- | --- | --- |
| 0.1.0-alpha.1 | after milestone 5 | UCI conformance tests; complete games in `cutechess-cli` at 10+0.1 with no illegal move, crash, stall or time loss; KI-3 and KI-7 fixed; `Move Overhead`; `docs/LICHESS.md`. Strength unmeasured. **Released 2026-11-21.** |
| 0.1.0-alpha.2 | after queued task 1 | The options `Seed` and `Variety` and the `bench` command, with their tests and docs; the three gates green; complete games in `cutechess-cli` as for alpha.1. Still an alpha: `UCI_Elo` is not calibrated, and the only measurement is the snapshot of alpha.1, which its notes may cite as such because full-strength play is unchanged. Plain builds made by hand. **Released 2026-11-22.** |
| 0.1.0 | after milestone 6 | The scripts documented and smoke-tested; `UCI_Elo` calibrated; KI-8 measured for the build released; a measured Ordo rating against the ladder in the release notes. The calibration and the rating are provisional: they are for the build measured. The first release with binaries built by a workflow, in the `avx2` primary build and the plain build (see "Release artifacts" and [RELEASING.md](RELEASING.md)). **Released 2026-11-23**, built by the release workflow ([results-0.1.0.md](testing/results-0.1.0.md)). |
| 0.2.0 | after milestone 7 | The search heuristics, each accepted by SPRT. The first release with the optional `pext` build beside `avx2` and plain (see "Release artifacts"). `UCI_Elo` and the Ordo rating measured again, and release notes that say the 0.1.0 calibration was provisional. They were measured once more after queued task 2 ([results-dev-9087760.md](testing/results-dev-9087760.md)). **Released 2026-11-29**, built by the release workflow from the tag `v0.2.0` (six binaries; [results-0.2.0.md](testing/results-0.2.0.md)). |
| 0.3.0 | after milestone 8 and the bot's book (step 12 of the order of work) | Everything since 0.2.0: the KI-10 fix (SPRT for no loss), queued task 2 (speed only, the same node counts; measured head to head against 0.2.0, 59.1% over 400 games), the small search items (each accepted by SPRT), the KI-16 fix (SPRT for no loss), pondering and milestone 8. Measured again by the maintainer before the tag: a rating against the ladder with an `avx2` build of the release branch (`results-0.3.0.md`), `UCI_Elo` calibrated for the current search (KI-8), complete games in `cutechess-cli` at 10+0.1, and the two runs of "Pondering in real games" on the release build. Prepared on `release/0.3.0` from 2026-12-02. **Released 2026-12-02**, built by the release workflow from the tag `v0.3.0` (six binaries; [results-0.3.0.md](testing/results-0.3.0.md)). |
| 0.4.0 | after milestone 9 | The neural evaluation: the first network, `vyvrael-40`, embedded and on by default after its SPRT against the 0.3.0 release; self-play data (`vyvrael-data datagen`, `records`) and the training tool `vyvrael-train`. Measured again by the maintainer before the tag: a rating against the ladder with an `avx2` build of the release branch ([results-0.4.0.md](testing/results-0.4.0.md): 97.8% against 0.3.0 over 400 games, 10th of 46), `UCI_Elo` calibrated with the network (930 to 2020, default 1360; KI-8), complete games in `cutechess-cli` at 10+0.1 with a build of the final source (`36d5e1e`, 260 games, none failed) and the two runs of "Pondering in real games" on it (200 games, none failed). Prepared on `release/0.4.0` from 2026-12-05. **Released 2026-12-05**, built by the release workflow from the tag `v0.4.0` (six binaries; [results-0.4.0.md](testing/results-0.4.0.md)). |
| 0.5.0 | after milestone 10 | Syzygy endgame tablebases of 3 to 5 pieces, off by default, after an SPRT for no loss (run `d152567991f5`), and `UCI_Elo` on Ladder Baseline 4's scale (850 to 2030, default 1360). Full-strength play with default options is 0.4.0's (the bench count is the same), so 0.4.0's place in Ladder Baseline 4 stands and no new rating is needed ([ladder-Baseline-4.md](testing/ladder-Baseline-4.md)). Run by the maintainer before the tag, with a build of the final source (`8ad52ed`): complete games in `cutechess-cli` at 10+0.1 (260 games, none failed) and "Pondering in real games", with a third run that has the tablebases on (300 games, none failed). Prepared on `release/0.5.0` from 2026-12-23. **Released 2026-12-23**, built by the release workflow from the tag `v0.5.0` (six binaries). |
| 0.6.0 | after milestone 11 | The search, second pass: the transposition table in buckets, items 1 to 4 and 6 to 8 and the tuned numbers, each accepted by SPRT and all together again against 0.5.0 (run `6ae26632729b`), and `UCI_Elo` calibrated for that search (830 to 2070, default 1330). Measured by the maintainer before the tag, with an `avx2` build of the final engine source (`2317f00`): a rating against the ladder ([results-0.6.0.md](testing/results-0.6.0.md): 71.0% against 0.5.0 over 400 games, 17th of 47), complete games in `cutechess-cli` at 10+0.1 (260 games, none failed) and the three runs of "Pondering in real games" (300 games, none failed). Prepared on `release/0.6.0` from 2026-12-27. **Released 2026-12-27**, built by the release workflow from the tag `v0.6.0` (six binaries). |

Later minor versions follow milestones 9 to 15; milestone 16 prepares
1.0.0. When 1.0.0 comes, and
whether there are further alphas, is the maintainer's call. The Lichess bot
starts rated games and matchmaking with 1.0.0, not before (see "Playing on
Lichess with lichess-bot" below and [LICHESS.md](LICHESS.md)).

### Release artifacts

Decided by the maintainer (all but the first point on 2026-11-21):

- A release ships binaries for Windows and Linux on x86-64, each with a
  SHA-256 checksum file beside it. 0.1.0-alpha.1 did.
- **Three builds for each system:**

  | Build | Windows file | What it is | Standing |
  | --- | --- | --- | --- |
  | `avx2` | `vyvrael-<version>-avx2.exe` | Built for the `x86-64-v3` level: AVX2 and BMI2, on Intel from Haswell (2013) and AMD from Excavator and Zen. Sliding-piece attacks by magic bitboards, which are fast on all of those. | **The primary build**, and the least the project supports and tests. |
  | `pext` | `vyvrael-<version>-pext.exe` | The same level, with sliding-piece attacks by the BMI2 instruction PEXT instead. Faster where PEXT is fast (Intel, and AMD from Zen 3); slow on AMD Zen 1 and Zen 2, where PEXT is slow. | Optional. |
  | plain | `vyvrael-<version>.exe` | A build for any x86-64 processor, for machines older than the primary build runs on. | Optional, for backward compatibility; not the supported minimum. |

  None is ever built with `target-cpu=native`, and there is no AVX-512
  build.
- **`avx2` is the bare minimum** the project targets: the build to measure,
  to test with and to recommend. The plain build is a courtesy and gets no
  measurements of its own.
- **File names:** `vyvrael-<version>-<build>.exe` for Windows and
  `vyvrael-<version>-<build>` for Linux, where `<build>` is `avx2` or
  `pext`. The plain build has no build word: `vyvrael-<version>.exe` and
  `vyvrael-<version>`. The names are short on purpose; the table above says
  what each means.
- **Every release says which file to take.** Because the file without a
  build word looks like the default download and is not, the release notes
  state near the top that `avx2` is the modern, preferred build, that `pext`
  is for processors where PEXT is fast, and that the plain file is only for
  older machines.
- The files of 0.1.0-alpha.1 were named before this was decided and keep
  their names (`...-windows-x86_64.exe`, `...-linux-x86_64`); they are plain
  builds. 0.1.0-alpha.2 shipped plain builds under the names above.
- The binaries are built by a workflow, not by hand. The maintainer owns
  that workflow, because `.github/workflows` is a protected path that agents
  do not edit: an agent may propose its contents in a document for the
  maintainer to put in place. The workflow was installed on 2026-11-22 and
  passed a trial on the test tag `v0.1.0-rc.0`; see
  [RELEASING.md](RELEASING.md).
- **0.1.0 is the first release with workflow-built binaries**, in the
  `avx2` and plain builds; **the `pext` build joins in 0.2.0**, when
  milestone 7 adds sliding-piece attacks by PEXT. (Amended by the
  maintainer on 2026-11-21; first planned as "0.2.0 for all of it".)
  0.1.0-alpha.1 and 0.1.0-alpha.2 were the last releases with plain builds
  made by hand. The procedure is in [RELEASING.md](RELEASING.md).
- Agents prepare a release; the maintainer tags and publishes it.
- Binaries are attached to the release and never committed.

What the builds depend on:

- The `pext` build needs sliding-piece attacks by PEXT in the
  engine. Milestone 7 added them behind the Cargo feature `pext` (item
  17), with magic bitboards staying the default and perft matching on
  both paths. The release workflow builds it since 2026-11-28 (see
  [`proposals/release-workflow.md`](proposals/release-workflow.md));
  that change ran for the first time with the tag of 0.2.0, on
  2026-11-28 (UTC), and built the two `pext` files of that release.
- The benchmark of queued task 2 measured the three builds on both of the
  maintainer's machines ([testing/bench-history.md](testing/bench-history.md)):
  `pext` is the fastest on both, 7% above plain on the Windows workstation
  and 3% on the Linux machine.

## Testing tooling (before milestone 6)

Decided by the maintainer on 2026-11-20. The match and rating scripts and
the installer work were built on a branch of their own,
`tooling/testing-scripts`, before milestone 6 uses them. **Done: reviewed
and merged into `main` on 2026-11-21.**

- **Scripts, one set per system, same behaviour and flags:**
  `scripts/windows/match.ps1` and `scripts/windows/rate.ps1` (PowerShell),
  `scripts/linux/match.sh` and `scripts/linux/rate.sh` (bash).
- **Match modes:** `sprt` (a test build against a base build), `gauntlet`
  (the build under test against opponents from the ladder) and `h2h` (two
  Vyvræl builds, a fixed number of rounds).
- **Fixed defaults, those of Ladder Baseline 1:** 10+0.1, Hash 64, one
  thread, pondering off, openings from `UHO_Lichess_4852_v1.epd` in random
  order with each played twice, colours swapped; resign after 3 moves at 700
  centipawns, two-sided; draw from move 34 after 10 moves within 20
  centipawns; `-recover`.
- **SPRT bounds, alpha, beta and a round cap are required arguments.** There
  are no silent defaults; `TESTING.md` gives example bounds.
- **No named machine profiles** (the maintainer, 2026-11-21): no machine
  name appears in a script or a flag. Defaults for concurrency, priority and
  tool locations come from a git-ignored local file, of which the
  repository carries an example, and every one can be overridden by an
  argument. Concurrency, confirmed by the maintainer: 6 on the Windows
  workstation, 3 at low priority on the Linux machine, never more than the
  physical cores.
- **No personal paths** in scripts or docs: tools come from `PATH`,
  arguments, environment variables or a git-ignored local file.
- **Installer:** it also installs Linux builds of the ladder opponents and
  both tools on both systems. This replaces the earlier choice of a
  Linux-only installer. Vyvræl itself is not part of the installer.

Chunk checklist (branch `tooling/testing-scripts`, started 2026-11-21). One
commit per item unless noted; tests and docs travel with each.

Part B, the match and rating scripts:

- [x] Local settings: a git-ignored file read by all four scripts, with a
  committed example
- [x] `scripts/linux/match.sh`: arguments, safety checks and `--dry-run`
  for the modes `sprt`, `gauntlet` and `h2h`
- [x] `scripts/linux/match.sh`: run notes (command, names, SHA-256s, tool
  versions, times) and the progress log
- [x] `scripts/linux/rate.sh`: Ordo with an anchor, one or more PGN files
- [x] `scripts/windows/match.ps1`: the same behaviour and flags
- [x] `scripts/windows/rate.ps1`: the same behaviour and flags
- [x] `docs/TESTING.md`: running the scripts, the fixed defaults, example
  SPRT bounds, pitfalls

Part A, the installer:

- [x] The ladder's opponent engines as pins: name, version, official source,
  method, SHA-256, licence
- [x] Install the Linux engines: download or build, `--only`, idempotent
- [x] Write the `engines.json` fragment with the baseline's exact names and
  options
- [x] Verify each installed engine (`uci`, `isready`, `go depth 6`) with
  timeouts
- [x] Install Cute Chess and Ordo on Windows from the official releases
- [x] `docs/TESTING.md` and `docs/DEPENDENCIES.md`: the engine table and the
  Linux and Windows instructions

When this was merged, no agent had run it against a real ladder engine, a
real match or the real Ordo. **The maintainer has since run the tooling on
the Windows workstation with 0.1.0-a1 and confirmed that it works**
(2026-11-21). Which scripts and modes that covered is not recorded. On the
Linux machine the engine installer has been run once (2026-11-21): 12 of
the then 14 engines installed and 21 names passed the check; see "The
ladder's opponent engines" in `docs/TESTING.md` for the three that did
not. One of them, Ethereal 12.75, has since been taken out of the
installer; the other two, Weiss and Princhess, now install and work. The
bash match and rating scripts have made a real run there too: a gauntlet
with `match.sh` and a rating with `rate.sh` (2026-11-21).

## Recording results

SPRT results are not in the files described here: each test is a row of
[`testing/sprt-history.md`](testing/sprt-history.md), appended by
`scripts/record_sprt.py` (TESTING.md, "Recording an SPRT result").

Every measured build gets one file under `docs/testing/`, named after the
build (for example `results-0.1.0-alpha.1.md`), with:

- the build's name as it appears in the games, and its commit;
- the opponents, the number of games and the scores;
- the Ordo rating and its error, with the anchor it is relative to;
- the settings, where they differ from the fixed ones;
- the baseline's caveats: small samples, and a scale stretched by lopsided
  results.

Ordo's text and CSV output may sit beside it. PGN files, logs and run notes
stay out of git.

Results recorded so far:

- [`results-0.1.0-alpha.1.md`](testing/results-0.1.0-alpha.1.md): the first
  alpha against the lower rungs of the ladder, a snapshot from before
  milestone 6.
- [`results-0.1.0-alpha.2.md`](testing/results-0.1.0-alpha.2.md): the
  milestone 6 measurement (KI-8), 1,000 games against Ladder Baseline 2's
  rungs, rated with Baseline 2.
- [`results-0.1.0.md`](testing/results-0.1.0.md): the measurement for the
  0.1.0 release, an `avx2` build of its source, against the same rungs
  (the same search as alpha.2, measured again with other openings).
- [`results-0.2.0.md`](testing/results-0.2.0.md): the measurement for the
  0.2.0 release (KI-8 after milestone 7). Not a gauntlet: the build played
  in Ladder Baseline 3, a round robin of 44 engines
  ([`ladder-Baseline-3.md`](testing/ladder-Baseline-3.md), with its two
  ratings files), 172 games, four against each opponent, rated on that
  ladder's scale.
- [`results-dev-9087760.md`](testing/results-dev-9087760.md): the
  measurement after queued task 2 (KI-8), an `avx2` build of `9087760`:
  a head to head of 400 games against the build of 0.2.0, a gauntlet
  against eight of Baseline 3's engines and a check of `UCI_Elo` 1670,
  rated with Baseline 3's games.
- The `UCI_Elo` calibrations and the check of the first are recorded in
  TESTING.md ("Calibration of `UCI_Elo` (0.1.0-alpha.2, 2026-11-22)" and
  "Calibration of `UCI_Elo` (0.2.0, 2026-11-28)") rather than in a results
  file, with Ordo's output in
  [`calibration-0.1.0-alpha.2-ratings.txt`](testing/calibration-0.1.0-alpha.2-ratings.txt),
  [`calibration-check-a874077-ratings.txt`](testing/calibration-check-a874077-ratings.txt),
  [`calibration-0.2.0-ratings.txt`](testing/calibration-0.2.0-ratings.txt)
  (the run that the numbers of `UCI_Elo` come from: Baseline 3's games
  and both parts of the calibration of 0.2.0, 8,144 games),
  [`calibration-0.2.0-first-ratings.txt`](testing/calibration-0.2.0-first-ratings.txt)
  (the first part by itself, whose numbers were replaced) and
  [`calibration-0.2.0-gauntlets-only-ratings.txt`](testing/calibration-0.2.0-gauntlets-only-ratings.txt)
  (the first part without its head-to-heads).

## Queued work (requested 2026-11-21)

Two tasks asked for by the maintainer. Each gets a branch of its own from
`main` and small commits. Neither task bumps the version, tags or releases
by itself; the first is followed by the release of 0.1.0-alpha.2, prepared
as a separate step (see "Releases"). The first
follows the tooling branch, which is merged, so it is next; the second
waits until milestone 7 is done (the maintainer's decision of 2026-11-21).
See "Order of work". A third group of requests, of 2026-11-27, follows
them as section 3.

### 1. Optional determinism: `Seed`, `Variety`, `bench`

Why: self-play of 0.1.0-a1 repeats games. Investigated on 2026-11-21: at
full strength nothing is random (the search draws no random numbers, there
is no transposition table, and moves are tried in a fixed order), so the
same position searched to the same depth gives the same move. The only
time-dependence is which depth finishes before the deadline: the clock is
read every 1,024 nodes and an interrupted iteration is discarded. In the
release check's 20 self-play games, 3 of 10 opening pairs were identical
move for move and 7 diverged.

Decided by the maintainer:

- [x] **One option `Seed`** replaces `DeterministicRNG` and `RngSeed`: 0
  takes a seed from system entropy (not the clock; the rule against
  time-based seeding stands), anything else is fixed. Spin, 0 to
  2147483647: Cute Chess keeps spin values as signed 32-bit numbers, and
  with today's maximum of 4294967295 its GUI resets `RngSeed` to 0 whenever
  it is edited. Seeds taken from entropy stay in that range so any logged
  seed can be typed back. The seed is logged with `info string` at start
  and at every `ucinewgame`, as now.
- [x] **Option `Variety`** (spin, centipawns, 0 to 100, **default 0**). At
  the root only and only in the first 12 full moves, choose at random among
  the moves within `Variety` of the best, weighted towards the best. Never
  when the best score is a mate, and never a move that a second check shows
  to lose more than `Variety`. With 0 the engine plays exactly the best
  move, so matches and SPRT are untouched. It is exempt from the SPRT rule,
  like `UCI_LimitStrength`, because it weakens play on purpose; say so in
  `AGENTS.md`. The Lichess bot sets it (10) in `docs/LICHESS.md`.
- [x] **`vyvrael bench`**: a fixed set of positions to a fixed depth with
  `Seed` fixed and `Variety` 0, printing `<nodes> nodes <nps> nps`. The
  node count must be the same on every run.
- [x] Once `bench` exists, record the first bench node count and speed and
  the perft speed in `docs/testing/bench-history.md`, so that queued task 2
  has a baseline from before milestone 7.
- [x] Tests: bench twice gives one node count; a fixed-depth search with a
  fixed `Seed` and `Variety` 0 is reproducible; with `Variety` 0 the root
  move is always the best one; the seed line is printed (no test may depend
  on two entropy seeds differing).
- [x] Docs: the deterministic guarantee is one thread, a fixed `Seed` and
  `Variety` 0 (`docs/TESTING.md`, `docs/UCI.md`); the options in the README
  and `docs/LICHESS.md`; the randomness table in `docs/ARCHITECTURE.md`;
  the match scripts' `--deterministic`, which sets the old option; a
  changelog entry.
- [x] Report: what made the engine deterministic, the bench node count
  before and after, the options added.

Chunk order (branch `task/1-seed-variety-bench`, started 2026-11-22), one
commit each with its tests and docs:

1. `bench` first, so that its node count before `Seed` and `Variety` can
   be compared with the count after them: the two must be equal, because
   neither option may change the full-strength search.
2. `rng`: entropy seeds from 1 to 2147483647.
3. `uci`: the option `Seed` in place of `DeterministicRNG` and `RngSeed`,
   and no test that needs two entropy seeds to differ.
4. `search`: the choice of a varied move, on its own and tested.
5. `uci`: the option `Variety`, using it.
6. The match scripts: `--deterministic` / `-Deterministic` set `Seed`.
7. `AGENTS.md`: `Variety` is exempt from the SPRT rule.
8. Docs: README, `UCI.md`, `TESTING.md`, `LICHESS.md`, `ARCHITECTURE.md`'s
   randomness table, the changelog.
9. `docs/testing/bench-history.md`: the first bench and perft figures.

Design decisions taken for it, confirmed by the maintainer on 2026-11-22:

- **Entropy seeds avoid 0.** `Seed` 0 means "take one from entropy", so an
  entropy seed is drawn from 1 to 2147483647: any logged seed can be typed
  back as `Seed` and means the same thing.
- **The second check of `Variety`.** After the ordinary search reaches depth
  D, each other root move is first scored cheaply (quiescence only) and
  kept as a candidate if that is within `Variety` plus a margin of the best;
  each candidate is then searched exactly to the best move's depth (D) and
  kept only if that score is within `Variety` of the best move's. A move
  whose check is cut short by a limit is never played. The pick is weighted
  by the square of `Variety + 1 −` its loss, so the best move is the most
  likely and a move `Variety` worse the least.
- **`Variety` gets a share of the time.** When it applies, the ordinary
  search gets two thirds of the move's time or node budget and the checks
  the rest, so that a varied move has been checked to the same depth as the
  best one. With `go depth` there is no budget to share and the checks run
  to completion, which keeps a fixed-depth run reproducible. With `Variety`
  0 nothing changes: the search gets the whole budget, as now.

### 2. Benchmark and speed up (after milestone 7)

Why: in a 10+0.1 gauntlet 0.1.0-a1 reached only depth 3 to 6 (median 4) at
about 0.28 s a move. Measure before changing anything; do not assume the
cause. **It starts after milestone 7**, so the order is: tooling, task 1,
milestone 6, milestone 7, then this. Task 1 provides `bench`. By then move
ordering, the transposition table and the other search heuristics exist and
have each passed an SPRT, so this task measures and speeds up the search as
it will really be, not one that is slow mainly for lack of them.

- [x] **Baseline, reported before any change:** perft speed on the
  reference positions; `bench` over 30 to 50 positions (opening,
  middlegame, endgame, tactical); the build settings in use (wanted:
  opt-level 3, `lto = "fat"`, one codegen unit, `panic = "abort"`; never
  `target-cpu=native` in committed configuration; the three release builds
  of "Release artifacts" compared, with how to make each described in the
  docs); a profile of `bench` on Linux
  with the ten hottest functions.
- [x] **The usual causes, in this order, as the profile points:**
  allocation or cloning in the hot path; copy-make on a large position;
  move generation; evaluation recomputed at every node instead of updated;
  the transposition table (its size, its replacement rule, how it is
  probed); how often the clock is read;
  quiescence search; debug assertions or bounds checks left in release.
- [x] **One change per commit, with bench nodes and speed before and
  after** in the message. A pure speed change keeps the bench node count
  identical; if the count changes it is a search change: stop and explain.
- [x] **Search changes** (none were made in this task: every commit kept
  the node counts; move ordering, pruning, reductions, evaluation)
  go in separate, clearly labelled commits and are not called stronger.
  The heuristics of milestone 7 are done by then; anything further found
  here follows the same rule, one feature per commit, each accepted only by
  an SPRT.
- [x] `docs/testing/bench-history.md`: a row per commit (commit, change,
  nodes, speed, perft speed). Bench and perft stay fast enough for CI.
- [x] Report: speed before and after, the hotspots and what changed for
  each, which commits are pure speed and which change the search, and what
  to SPRT next.

Chunk order (branch `task/2-benchmark`, planned 2026-11-29 from a
read-only survey of the code; confirmed by the maintainer the same day,
with three decisions: the new bench has **40 hand-picked positions**,
about ten each of opening, middlegame, endgame and tactical, each with its
source noted; **the old seven positions stay** as a quick set, so that
28,175 can still be checked; the profile is taken with **`perf` on the
Linux machine**, from a committed `profiling` profile). One
commit each, with its tests and docs. Every speed commit gives the bench
nodes and speed before and after in its message and adds a row to
`testing/bench-history.md`; if a node count moves, the work stops and the
change is treated as a search change.

**A. Baseline, before any change to the engine:**

1. [x] TESTING.md: the timing method for every row from now on. One build
   kind per comparison (plain, `avx2` or `pext`, and the same toolchain),
   an idle machine (no match running), runs of a second or more, five runs
   with the median and the spread. Most rows so far are single runs of a
   bench that takes about 9 ms, which is noise.
2. [x] A larger bench: 30 to 50 positions (opening, middlegame, endgame,
   tactical), none taking more than about a fifth of the nodes, at a depth
   that takes one to five seconds. It is a new workload, not a search
   change, so it needs no SPRT, but it gives a new pinned node count: the
   commit names the old count (28,175) and the new one, and the docs that
   use the count as the "nothing changed" check say which set they mean.
   The pinned tests stay fast enough for CI.
3. [x] Perft speed on the reference positions (the start position,
   Kiwipete and positions 3 to 5), both with make/unmake and with
   `--copy-make`, which is what the search uses.
4. [x] The three release builds (plain, `avx2`, `pext`) compared on both
   machines, bench and perft, with identical node counts; how to make each
   is written down. Never `target-cpu=native` in committed configuration.
5. [x] A profile of the new bench on the Linux machine (`perf`), with the
   ten hottest functions, and the counts that decide the order of part B:
   quiescence nodes as a share of all nodes, evaluations and check tests
   per node, how often the table's move cuts. Taken from a build with line
   tables (a `profiling` profile that inherits `release`, if the
   maintainer agrees), checked to give the same node counts.

**B. Pure speed changes**, in the order the profile points to. The order
below is what the survey of the code expected; the profile (TESTING.md,
"Profiling") confirms items 6 and 7 first (move ordering is 46% of the
time, `captures_first` alone 34%), then the evaluation (12%, items 11
and 12) and the attack test (6%, item 9). Evaluations and check tests
per node were not counted: the time shares settle the order instead.
The profile taken again after items 6 to 7c sets the order of the rest:
item 8 first (most of `tactical_first`'s 16.7% is filling fixed-size
buffers, not sorting), then the evaluation (16.9%, items 11 and 12, with
the material and phase counts kept rather than recounted as a candidate),
then the attack test (8.0%, item 9). Each
keeps every node count (the new bench, the old 28,175 and perft); a
change of move order also gets a test that pins the order.

6. [x] Quiescence sorts only the captures and promotions it will search,
   not every move (`captures_first`, outside check).
7. [x] The table's move tried before the other moves are generated and
   sorted, once checked to be a move the position allows; the order of
   all moves pinned by a test.
7b. [x] A staged move picker for the main search, on item 7's
    `MovePicker`: after the table's move, the captures and promotions
    are generated and sorted alone, and the quiet moves only if none of
    those cuts off. The order stays exactly that of `table_move_first`
    (generation goes piece by piece, so a captures-only and a quiets-only
    list in the same piece order merge back into it), pinned by the same
    test, and the node counts stay identical. Added 2026-11-29 after item
    7 measured no gain on its own.
7c. [x] Quiescence out of check generates only the captures and
    promotions (`noisy_moves`) where it has not generated every move
    already for the stalemate test; the order of the moves it tries is
    unchanged, pinned by a test. Added 2026-11-29 after item 7b.
8. [x] Quiescence out of check without the extra fixed-size lists: the
   quiet moves are dropped from its list in place and `QuiescencePicker`
   hands out the captures and promotions one at a time in exactly the
   order of the stable sort, pinned by the order test; the node counts
   stay identical. (`tactical_first`'s 16.7% in the profile was mostly
   filling those lists.)
8b. [ ] The main search's `MovePicker` and quiescence in check
    (`sorted_counting`) without the fixed-size buffer they fill and copy,
    if the next profile shows that copying. Added 2026-11-29 after item 8.
9. [x] ~~"Is this square attacked by that side?" answered for one side,
   stopping at the first attacker, instead of building every attacker.~~
   Measured and dropped (2026-11-29): `is_attacked_by` looking at one
   side's pieces, leapers first and stopping at the first attacker, and
   `in_check` through it, gave the same answers (tested against the full
   attacker set on every square in over 4,000 positions) and no gain:
   -0.4% and -0.1% (five runs alternating with `135028c`, twice). After
   a legal move the king is usually not attacked, so every check runs to
   the end and the sliders, the costly part, are looked up anyway. The
   change that would save them is not asking: legality from pins and
   checkers, medium risk, to be asked about first.
10. [x] ~~Whether the side to move is in check worked out once per node
    and passed down, instead of two or three times.~~ Measured and dropped
    (2026-11-29): the same nodes, but 0.9% and 2.0% slower (five runs
    alternating with `1ea25a0`, twice). The test sat last in each
    condition, after the cheap ones, so many nodes never asked it; working
    it out at the start of every node adds that work back.
11. [x] ~~The evaluation in one pass over the pieces instead of three,
    with exactly the same result.~~ Measured and dropped (2026-11-29):
    both ways of doing it gave the same scores and no gain. One pass over
    the twelve sets of pieces was 3.0% and 1.5% slower (five runs
    alternating with `47006bb`, twice); one walk over the occupied squares
    adding each piece's value and phase weight, without counting, was
    1.2% faster and 0.4% slower. What a single pass can save (the counts,
    3.1% of the profile, and part of the board lookups) is about the
    size of the noise; the rest of the evaluation's 16.9% is work any
    recount does. Keeping material, phase and piece-square sums up to
    date move by move is the change that would remove it: medium risk,
    to be asked about first.
12. [x] Evaluated at most once per node: reverse futility pruning and the
    null move share one evaluation.
13. [x] Smaller items only if the profile shows them: bounds checks in the
    attack tables and Zobrist keys, the way the clock is counted, the size
    of a position (208 bytes before this item, copied at every node). Done for the one the
    profile showed, `hashed_en_passant_file` (2.2%): the position keeps the
    en passant file its hash includes, so moves made after a double push
    do not decide its legality again; perft 6 to 9% faster, the bench
    unchanged within its spread. The others did not show in the profile
    and were left alone.

Medium-risk items wait until the profile shows they are needed, each
asked about first: legality by pins and checkers before making a move, and
an evaluation updated move by move. `unsafe`, profile-guided optimisation
and a change to the CI workflow are asked about first too.

**C. Search changes found on the way**, not made here: each later on its
own, accepted only by an SPRT. Candidates so far: buckets of slots in the
transposition table with depth- and age-based replacement; the table
probed in quiescence; another interval for reading the clock (the same
nodes at a fixed depth, but another depth reached in a timed game).

**D. End of the branch:**

14. [x] `UCI_Elo` and the strength measured again, as KI-8 and the
    calibration say (after queued task 2): the matches are the
    maintainer's, the commands given with `-DryRun` first. Done
    2026-11-29 ([results-dev-9087760.md](testing/results-dev-9087760.md)):
    59.1% against 0.2.0 in 400 games, +64 ± 28 Elo; `UCI_Elo` 1670 rated
    where it was calibrated, so the table stays.
15. [x] Docs drift pass, an independent review, the merge into `main`,
    and the report above. Done 2026-11-30: the review of the whole
    branch (six areas, each finding checked by three skeptics) found one
    gap in TESTING.md and nothing in the code.

### 3. Extra features and QoL (requested 2026-11-27)

Asked for by the maintainer, in three groups. **[A]** is small, needs no
SPRT and is done before milestone 7 on the preparation branch below.
**[B]** is done with or after milestone 7 and may need an SPRT or careful
testing. **[C]** is larger: a branch each, asked about first.

**[A], the preparation branch:** the fix for KI-12; search statistics
behind a flag; an EPD test-suite runner; more fuzzing of the UCI parser;
`bench <depth> <threads> <hash>`; a script that records an SPRT result;
`seldepth` and `UCI_ShowWDL` in `info` (`nps` was there already); the
commands `d` and `eval` in UCI mode.

**[B], with and after milestone 7:**

- [x] A `Clear Hash` button option and `hashfull` in `info`, with the
  transposition table (milestone 7, item 2c).
- [ ] Further search features, each its own commit and its own SPRT:
  principal variation search, aspiration windows, reverse futility
  pruning, check extensions, internal iterative reduction, countermove
  and continuation history. They are items 8 and 11 to 16 of milestone
  7's checklist. Reverse futility pruning is done there (item 13); the
  others, and the history heuristic (item 7), are deferred beyond
  milestone 7 (see that checklist).
- [x] `go mate` and `searchmoves`: protocol features with no effect on
  strength, tested in `tests/uci.rs`, bench node count unchanged.
- [x] Pondering (`Ponder`, `go ponder`, `ponderhit`), tested by the
  integration tests and by real games in `cutechess-cli`, then described
  for lichess-bot in `LICHESS.md`. Done on `task/pondering` and merged
  on 2026-12-01: see "Pondering (after the small search items)".
- [ ] A `tune` tool in `tools/` (SPSA or Texel style) for the piece-square
  tables and the evaluation's terms, king-attack terms among them, with
  fixed seeds, recorded parameters and a manifest. Each tuned set needs
  its SPRT. Where it fits (possibly after milestone 8, whose tooling
  provides the data) is the maintainer's to say.

**[C], larger work, asked about first:**

- [ ] Chess960 (`UCI_Chess960`), accepted by perft against the published
  Chess960 counts with standard perft unchanged.
- [ ] A short opening book for the Lichess bot through lichess-bot's
  polyglot support: documentation and configuration only, no book file
  committed.
- Rated play and submission to rating lists stay blocked on the branding.

#### Chunk checklist of the preparation branch

Branch `task/pre-7-tooling-and-qol`, started 2026-11-27 from `main`. One
commit per item unless noted; tests and docs travel with each. **Nothing
here may change what the search does at its default settings: the bench
counts 16,611,416 nodes after every commit.** CI does not run on pushes to
this branch (the workflow names `main` and `milestone/**`), so the three
gates and the script tests are run locally.

Decided by the maintainer on 2026-11-27: the statistics are counted always
and only shown behind a flag; `d` and `eval` answer in `info string`
lines, so the rule that stdout carries protocol output only has no
exception; `UCI_ShowWDL` uses a fixed, documented mapping that is a model
and not a measurement; SPRT results go into
`docs/testing/sprt-history.md`; the suite runner is a command of the
engine binary; `bench` refuses more than one thread.

- [x] This plan, and the `task/` branch prefix in `AGENTS.md`
- [x] Docs: fix the drift found on `main` while planning
- **KI-12** (the maintainer runs the matches on the Windows workstation):
  - [x] A test that plays out a clock without increment against the time
    formula and pins how it runs out today
  - [x] No time is planned once the clock is within `Move Overhead`: the
    move comes from the first depth alone
  - [ ] `Move Overhead` is taken off the clock before it is shared out
    (moves every budget by about a millisecond, so it needs a
    non-regression SPRT). Written on the side branch
    `task/pre-7-ki12-overhead`, not merged here. Measured after 0.2.0 on
    `task/ki12-ki10` (SPRT `[-10, 0]` accepted), then reverted after the
    runs at 0.1+0 and dropped: see "After 0.2.0: KI-12 and KI-10".
  - [x] The runs at 1+0 and 0.1+0 before and after, recorded. Done after
    0.2.0 on `task/ki12-ki10`, where the change was measured and dropped
    and KI-12 kept as an accepted limit: see "After 0.2.0: KI-12 and
    KI-10".
- [x] `bench [depth] [threads] [hash]`
- **`d` and `eval` in UCI mode:**
  - [x] The evaluation's report built in the `eval` module
  - [x] A text diagram of a position
  - [x] The two commands
- **`info` fields:**
  - [x] The search records its selective depth
  - [x] `seldepth` in the `info` lines
  - [x] The score-to-WDL mapping
  - [x] The option `UCI_ShowWDL`
- **Search statistics:**
  - [x] Cutoffs and first-move cutoffs counted in the search
  - [x] `search --stats`: nodes per depth, branching factor, cutoff rates
  - [x] The option `SearchStats` and its `info string` line (the hit rate
    of the transposition table joins in milestone 7)
- **UCI fuzzing** (tests only; a defect found gets a fix commit of its own):
  - [x] A stream that hangs fails the test instead of stalling it
  - [x] Every `bestmove` of a malformed stream is legal
  - [x] The command, FEN, move and option parsers fuzzed directly
  - [x] Streams of mutated real sessions and long games
  - [x] The release binary survives a fuzzed stream over pipes
- **SPRT recorder:**
  - [x] `scripts/record_sprt.py` reads a run's notes and log
  - [x] It appends the result to `docs/testing/sprt-history.md`
  - [x] A test that it reads what the match scripts really write
- **EPD suite runner:**
  - [x] `*.epd` ignored by git
  - [x] A legal move found from its SAN text
  - [x] EPD records read
  - [x] Positions scored by `bm` and `am`
  - [x] The command `suite`
  - [x] `DATA.md`: the WAC and STS suites, confirmed on their official pages
- [x] End-of-branch doc drift pass, with an independent review of the
  branch: no defect in the search, the time management, the protocol or
  the fuzz tests; fixed from it, a byte-order mark at the start of a
  suite file, three gaps in the SPRT recorder and ten slips in the docs

## Milestone 6: strength testing (Cute Chess + Ordo)

Scope as amended by the maintainer on 2026-11-20 and 2026-11-21. The chunk
checklist below was written when the milestone started. Milestone 6 is the
measuring: gauntlets against the ladder, the calibration of `UCI_Elo`, and
known issue KI-8 (the evaluation's strength). The scripts and the installer
it uses are built beforehand and described under "Testing tooling (before
milestone 6)" above.

**Opponent ladder reference:** Ladder Baseline 2 for this milestone;
Ladder Baseline 1 is kept as history. From 2026-11-28 to 2026-12-08 the
reference ladder was Ladder Baseline 3, 44 engines with four Vyvræl
builds among them
([`docs/testing/ladder-Baseline-3.md`](testing/ladder-Baseline-3.md)):
it measured 0.2.0, and gauntlets and the scale of `UCI_Elo` used it from
0.2.0 to 0.4.0. Since 2026-12-08 it is Ladder Baseline 4, 46 engines with
the four releases from 0.1.0 to 0.4.0 among them
([`docs/testing/ladder-Baseline-4.md`](testing/ladder-Baseline-4.md); the
maintainer, 2026-12-08). `UCI_Elo`'s numbers are on its scale since they
were calibrated against it on 2026-12-10. Ladder Baseline 2,
[`docs/testing/ladder-Baseline-2.md`](testing/ladder-Baseline-2.md), is a
round robin of 30 other engines run by the maintainer on 2026-11-21; it
replaced Ladder Baseline 1,
[`docs/testing/ladder-Baseline-1.md`](testing/ladder-Baseline-1.md) (25
engines), against which 0.1.0-alpha.1 was measured. Vyvræl is in neither
of those two.
The reference ladder orders the opponents; Vyvræl's strength (KI-8) and
the `UCI_Elo` calibration are measured by gauntlets against its lower
rungs, in separate results files, with the same time control, hash,
threads and openings.

Matches are run with `cutechess-cli` (from Cute Chess) and ratings computed
with Ordo. Neither tool is vendored into the repository or linked into the
engine: they run as separate programs and are installed by the user.

- **`docs/TESTING.md` sections:** how to read an SPRT result; how to read
  Ordo output; what a sound Elo comparison needs (same machine, same
  settings, enough games); the limits of results from different machines.
- **Acceptance rule:** only accept search and evaluation changes that SPRT
  shows to be a gain, and record the result in the commit message or in
  `docs/TESTING.md`.

Taken into the chunk checklist below:

- Record in `docs/TESTING.md` and `docs/UCI.md` which scale `UCI_Elo` is
  on: the reference ladder, Ladder Baseline 2 (current; Ladder Baseline 1
  is kept as history), and its Ordo anchor, not Lichess, CCRL or FIDE;
  and that the scale is stretched by lopsided results, most visibly at the
  low end.
- Robustness, wanted before 0.2.0 because the bot plays in public:
  - a test that feeds the UCI loop malformed and unexpected input and
    asserts that it never panics. The release profile uses
    `panic = "abort"`, so a panic ends the engine in the middle of a game;
  - a soak test through `cutechess-cli` at several time controls (1+0, 3+2
    and 60+0) with no illegal move, crash, stall or time loss.

Notes for whoever starts it:

- `scripts/install_tools.py` installs pinned versions of Cute Chess, Ordo,
  the matches' opening file and the ladder's opponent engines on Linux and
  Windows, and lichess-bot on Linux; see TESTING.md. The maintainer has installed both tools with it on the Linux
  machine and used them for a real match and rating (2026-11-21).
- The tools' licences and pinned versions are recorded in
  [DEPENDENCIES.md](DEPENDENCIES.md). Re-check them if a pin changes.
- The match settings rely on the UCI options `Hash` and `Threads`.
  Repeatable limited-strength runs also need a fixed seed: the option
  `Seed`.
- Calibrating `UCI_Elo` needs limited Vyvræl entries: since milestone 6
  the match scripts give a build its own options (`--test-option`,
  `--base-option`), or the engine list can hold them.
- Match output (PGN, logs, rating files) is not committed; `.gitignore`
  already covers match output and `*.pgn`.

### Chunk checklist

Branch `milestone/6-strength-testing`, started 2026-11-22. One commit per
item unless noted; tests and docs travel with each. Part A is the agent's;
Part B is measuring, where the maintainer runs the long matches on the
Windows workstation and sends the files, and the agent writes the records.
Results from different machines are not compared.

Part A, documents, tools and tests:

- [x] `ROADMAP.md`: the release plan as amended by the maintainer
  (2026-11-21): 0.1.0, not 0.2.0, is the first release with binaries built
  by a workflow, in the `avx2` and plain builds; the `pext` build joins in
  0.2.0, when milestone 7 adds PEXT attacks. The "Releases" table and
  "Release artifacts" change; the three-build design, the file names and
  "never `target-cpu=native`" do not.
- [x] `docs/proposals/release-workflow.yml` and `release-workflow.md`: the
  proposed release workflow (tag-triggered, gates first, Windows and Linux
  `avx2` and plain builds, SHA-256 files, a smoke test, a **draft** release;
  `contents: write` on one job only; actions pinned by SHA). A proposal: the
  maintainer installs it under `.github/workflows/`, and it is not called
  working until it has run once on a test tag.
- [x] `docs/RELEASING.md`: the release procedure from 0.1.0 on, as a
  checklist (prepare, gates, merge and tag by the maintainer, the workflow's
  draft, checks and publishing, the results file). `docs/prompts/release.md`
  and `AGENTS.md` "Releases" point to it instead of holding the steps.
- [x] `TESTING.md`: how to read an SPRT result.
- [x] `TESTING.md`: how to read Ordo output.
- [x] `TESTING.md`: what a sound Elo comparison needs (same machine, same
  settings, enough games) and the limits of results from different machines.
- [x] `TESTING.md` and `UCI.md`: which scale `UCI_Elo` is on, in the wording
  the maintainer approved (2026-11-22): Ordo ratings on the scale of
  Ladder Baseline 2 with Stockfish 19 as the anchor, **shifted by a fixed
  3,500 points** so that Stockfish 19 is 3,500 and every setting is
  positive; not Lichess, CCRL or FIDE ratings; stretched by lopsided
  results, most visibly at the low end (Stockfish 19-1320 is about 1,530).
- [x] Match scripts, run notes (`match.ps1` and `match.sh` alike, with
  tests): at the start the git commit and whether the working tree is
  clean or dirty (read-only `git` in the repository, as the maintainer
  allowed on 2026-11-22; "unknown" without git or a repository), and a copy
  of the engine list beside the notes; at the end the number of games in
  the PGN and its SHA-256. Nothing written outside the output folder; an
  existing PGN is still refused. (`rate.ps1` and
  `rate.sh` are left alone; a bug found in them is reported, not fixed
  silently.)
- [x] Match scripts: `--test-option NAME=VALUE` (`-TestOption`), and
  `--base-option` (`-BaseOption`) for `sprt` and `h2h`, repeatable, giving
  that build `option.NAME=VALUE` and recorded in the run notes (the
  maintainer's choice, 2026-11-22), so that limited Vyvræl builds
  (`UCI_LimitStrength`, `UCI_Elo`, `Seed`) can be measured.
- [x] Robustness: a test that feeds the UCI loop malformed and unexpected
  input (random bytes, truncated and oversized commands, bad values, odd
  orders, commands during a search) from a seeded generator and asserts
  that it never panics and keeps answering `isready`. Any panic it finds is
  fixed in its own commit.

Part B, measuring (the maintainer plays, the agent records):

- [x] The scripts smoke-tested for real on the Windows workstation (a short
  run of each mode and a rating) and the result recorded in `TESTING.md`.
- [x] KI-8: a gauntlet of the current build against the core opponents of
  Ladder Baseline 2 ("Using the ladder for Vyvræl"), rated together with
  Baseline 2's games in one Ordo run anchored on Stockfish 19, recorded in
  `docs/testing/results-<build>.md` with Ordo's output. KI-8 is updated for
  the build measured.
- [x] `UCI_Elo` calibration: gauntlets of limited builds at several
  settings (for example 400, 800, 1200, 1500 and 1800) with a fixed `Seed`,
  rated with Baseline 2; the mapping in `search::Weakening::for_elo` and the
  option's range and default refitted to the measurements, on the approved
  scale; method, opponents and results recorded in `TESTING.md`. Marked
  provisional: it is measured again after milestone 7 and after queued
  task 2.
- [x] Soak test through `cutechess-cli` at 1+0, 3+2 and 60+0: no illegal
  move, crash, stall or time loss, recorded in `TESTING.md`. One time
  loss at 1+0 seconds, accepted by the maintainer as known issue KI-12,
  deferred (2026-11-22).

Closing:

- [x] End-of-milestone review and doc drift pass, then the report.

The release of 0.1.0 follows as its own step, with `docs/RELEASING.md`.

## Milestone 7: search heuristics (order of work for captures)

Set by the maintainer on 2026-11-20. The chunk checklist is written when the
milestone starts; this fixes the order in which capture ordering and
quiescence pruning are built, so that each step has a clean baseline to be
measured against.

1. **MVV-LVA with promotions.** Simple, and the baseline for everything
   after it. The quiescence search already orders captures this way
   (milestone 4, `search/ordering.rs`); what remains is to use it for the
   captures of the main search as well.
2. **The transposition-table move first**, when the table has one for the
   position. This needs the transposition table, which is also milestone 7.
3. **Static exchange evaluation (SEE)**, compared with the baseline by SPRT
   on the Windows workstation. It is kept only if the SPRT shows a gain.
4. **Delta pruning last**, tested separately by its own SPRT, so that its
   effect is not mixed up with SEE's.

Steps 3 and 4 change which moves the search looks at, so unlike plain
ordering they can change its results. That is why each gets its own SPRT.
The matches run on the Windows workstation with the match scripts;
results from different machines are not compared with each other.

The other milestone 7 heuristics (killer moves, history, null-move pruning,
late move reductions) are ordered when the milestone starts.

Also in milestone 7: sliding-piece attacks by the BMI2 instruction PEXT,
behind a feature, for the optional `pext` release build (see
"Release artifacts"). Magic bitboards stay the default, and perft must give
the same counts on both paths. It is a speed change that leaves the search
tree alone, so it is checked by perft and by an unchanged node count, not by
SPRT.

### Chunk checklist

Branch `milestone/7-search-heuristics`, started 2026-11-27 from `main`.

Items 1 to 4 are the order the maintainer set on 2026-11-20; the rest was
proposed by the agent and confirmed by the maintainer on 2026-11-27, with
the reason for each place. The maintainer also agreed that up to three
features may be built ahead of their SPRTs, each on the one before, and
tested in order: one that fails is dropped and what was built on it is
rebuilt.

How every search change is done:

- **One feature, one commit, one SPRT** against the commit before it, on
  the Windows workstation with `match.ps1 sprt`, both builds `avx2`,
  10+0.1, Hash 64, `alpha` and `beta` 0.05, a cap of 5,000 rounds. Bounds
  `[0, 10]` while changes are worth tens of Elo (items 1 to 9), `[0, 5]`
  after. The agent gives the command and the two builds; the maintainer
  runs it and sends the notes and the log back.
- **The result is a row of
  [`testing/sprt-history.md`](testing/sprt-history.md)**, written by
  `scripts/record_sprt.py`, and its summary line goes into the commit
  message. H1 accepted: the change stays. H0 accepted: it is reverted.
  Undecided is not a pass: the cap is raised and the test run again, or
  the change is dropped.
- **The bench node count moves with every one of them.** The commit
  updates the pin in `tests/bench.rs` and adds a row to
  [`testing/bench-history.md`](testing/bench-history.md). `vyvrael search
  --stats` before and after goes into the commit message: the first-move
  cutoff rate and the branching factor are what these changes are for.
- A change that is not meant to alter the search (a speed change, a
  protocol feature, a diagnostic) keeps the bench count and says so.

**Capture ordering and the table (the maintainer's order):**

- [x] 1. MVV-LVA with promotions for the captures of the main search. The
  baseline for everything after it. SPRT [0, 10]: H1 accepted in 120
  games (run `f38fad1831cb`).
- [x] 2a. The transposition table: the table itself, sized by `Hash`,
  cleared at `ucinewgame`, probed and stored in the main search, with its
  cutoffs. SPRT [0, 10]: H1 accepted in 344 games (run `ad16d90abf11`).
- [x] 2b. The table's move tried first, at the root too. SPRT [0, 10]:
  H1 accepted in 242 games (run `9710d85acf32`).
- [x] 2c. With the table, no SPRT (the bench count did not move, 206,097):
  the button `Clear Hash`, `hashfull` in `info`, the table's hit rate in
  the search statistics, and `bench <depth> <threads> <hash>` using its
  hash size (the bench without arguments keeps a fixed one).
- [x] 3. Static exchange evaluation, for ordering captures and for
  leaving losing ones out of quiescence. Kept only if its SPRT shows a
  gain. SPRT [0, 10]: H1 accepted in 1,160 games (run `9c8de5ceed4c`).
- [ ] 4. Delta pruning in quiescence, last of the four, with its own SPRT.
  **Parked.** Built as `4bfd377` (margin 200, captures that give check
  exempt; bench 64,509 from 77,407) and reverted in `2bdb660`: its SPRT
  [0, 10] was undecided at the cap, 3898 - 3748 - 2354 in 10,000 games,
  LLR 0.229 (run `d35a397d5e43`). The figures point at a gain of about
  5 Elo, which those bounds cannot settle. Deferred beyond this
  milestone with the other small items (see below).

**KI-10, once quiescence is pruned:**

- [x] 5. `stop` and the clock apply once the first root move of depth 1
  is done. Not a change to what a fixed-depth search finds, so the bench
  count stays; tested with the many-queens positions of KI-10. Done with
  two refinements. During the rest of the first depth they are looked at
  only once per 65,536 nodes, so that an ordinary first depth still
  always completes and a move played with no time left is as good as it
  was; and a node limit still never ends the first depth. Nine queens a
  side with 50 ms to move: an answer after about 0.3 s, from 4.8 s.
  KI-10 is not removed but narrowed: the first root move itself (that
  0.3 s) and the weakened search's first pass remain. Both were fixed
  after 0.2.0 (`56617bb`, `d696056`): see "After 0.2.0: KI-12 and KI-10".

**Quiet-move ordering** (before the pruning that relies on it):

- [x] 6. Killer moves: two per ply, kept for one search. SPRT
  [0, 10]: H1 accepted in 372 games (run `f1b57a770a57`).
- [ ] 7. The history heuristic. SPRT.
  **Parked.** Built as `db0d976` (by side, origin and destination, with
  punishment of the quiet moves tried before the one that cut off; kept
  for one search; not used at the root; bench 60,070 from 61,760, and
  899,248 from 943,287 at depth 6) and reverted. Its SPRT [0, 10] was
  stopped by hand after 155 games (57 - 65 - 33, LLR -0.265; PGN
  `33583770c654`), which says nothing either way: it was stopped
  because a saving of about 5% of the nodes means a gain of a few Elo
  at most, which those bounds cannot settle short of the cap, as item 4
  showed. An interrupted run has no row in `sprt-history.md`. Put back
  on top of late move reductions (item 10) and measured, it does not
  save nodes there (the bench at depth 9 takes 9% more), which settles
  nothing since it changes which moves are reduced. Deferred beyond
  this milestone with the other small items (see below).

**Windows, then pruning and reductions.** Principal variation search is
proposed before null move and late move reductions, where the request
listed it after them: reductions are searched with a zero window and
re-searched on a fail high, which is the machinery of principal
variation search, so building it first keeps the reductions' commit to
the reductions.

- [ ] 8. Principal variation search. SPRT. **Deferred**, built and
  measured but not committed: by itself it is a small and uneven gain
  (the bench falls from 51,272 nodes to 47,073 and `bench 7` by 14%,
  but the start position at depth 6 takes 22,549 nodes with it against
  22,066 without, and without a table it costs nodes), which bounds of
  [0, 10] would not settle (see items 4 and 7). Late move reductions
  turned out not to need it: a reduced move is searched with a window
  of one point and searched again in full, which is all of its
  machinery they use. Deferred beyond this milestone with the other
  small items (see below).
- [x] 9. Null-move pruning, with its guards (not in check, not in a pawn
  endgame, a verification where zugzwang threatens). Built before item
  8: it does not need principal variation search, and it is the largest
  gain left, where item 8 alone is a small one that bounds of [0, 10]
  would not settle quickly (see items 4 and 7). From depth 3, reduction
  2 + depth / 4, only with the evaluation at or above beta, verified
  with one piece left. SPRT [0, 10]: H1 accepted in 198 games (run
  `023be622299e`).
- [x] 10. Late move reductions: quiet moves from the fourth on, from
  depth 3, by `0.75 + ln(depth) * ln(move) / 2.25` plies; without
  principal variation search (see item 8) and without history (see
  item 7). SPRT [0, 5]: H1 accepted in 620 games (run `00e8619ba2cf`).
- [ ] 11. Aspiration windows at the root. SPRT. Deferred (see below).
- [ ] 12. Check extensions. SPRT. Deferred (see below).
- [x] 13. Reverse futility pruning: up to depth 6, margin 100 a ply, not
  in check. Built before items 11 and 12, as the largest gain left
  among the items not yet built. With it the verification of a null
  move was made to search real moves (`d36ea97`): reverse
  futility pruning could answer that search from the evaluation alone.
  SPRT [0, 5], of both together: H1 accepted in 698 games (run
  `25da9526092d`).
- [ ] 14. Internal iterative reduction. SPRT. Deferred (see below).
- [ ] 15. The countermove heuristic. SPRT. Deferred (see below).
- [ ] 16. Continuation history. SPRT. Deferred (see below).

**The small items are deferred** (the maintainer's decision, 2026-11-28):
items 4, 7, 8, 11, 12, 14, 15 and 16 are not part of this milestone any
more. Each is expected to be worth a few Elo by itself. The accepted
items were all worth 28 Elo or more and took 120 to 1,160 games to
show it; a change worth about 5 Elo needs some 20,000 games at bounds
of [0, 5], about a day of the Windows workstation each, and item 4
spent eleven hours to stay undecided. They stay on this list, unticked,
for a later pass over the search, where they can be tested at a faster
time control or together. Nothing of them was in the code at the end
of the milestone: the two that were committed (items 4 and 7) were
reverted. The pass in "Small search items (after task 2)" took them up
again, kept 4, 8, 11, 7, 14 and 12 and reverted 15 and 16; its checklist
supersedes the boxes above.

**Not search changes:**

- [x] 17. Sliding-piece attacks by PEXT behind the Cargo feature `pext`.
  Magic bitboards stay the default; perft matches on both paths and the
  bench count is the same. No SPRT. The whole test suite passes on the
  PEXT build. Milestone 7 left the workflows untouched; since 2026-11-28
  CI tests the PEXT build (the `pext` job) and the release workflow
  builds it, from 0.2.0 on.
- [x] 18. `go mate` and `searchmoves` (the [B] list): protocol features,
  bench count unchanged, tested in `tests/uci.rs`. Neither is used by a
  weakened search (`UCI_LimitStrength`).

**At the end:**

- [x] KI-9: the measurement of `TESTING.md` taken again, and the entry
  removed: the first move tried gives 90% to 98% of the main search's
  cutoffs, from 22% when the milestone began ("Search statistics" in
  TESTING.md).
- [x] KI-8: strength and `UCI_Elo` measured again; the maintainer runs
  the matches, and the results are written up under `docs/testing/`.
  Strength: done on 2026-11-28 by Ladder Baseline 3, not by a gauntlet
  against Ladder Baseline 2
  ([results-0.2.0.md](testing/results-0.2.0.md)). `UCI_Elo`: done the
  same day, on Baseline 3's scale ("Calibration of `UCI_Elo` (0.2.0)"
  in TESTING.md), and extended upward the same day on
  `task/uci-elo-upper-range`, to six plies and 1670.
- [x] End-of-milestone doc drift pass, an independent review, the merge
  into `main` (2026-11-28).

Pondering and the `tune` tool of the [B] list are not in this milestone:
pondering touches time management and the search thread and gets a
branch of its own, and the tuner waits for the maintainer's word on
where it fits.

## Small search items (after task 2)

The eight items milestone 7 deferred, tested as decided on 2026-11-30
([proposals/small-search-items.md](proposals/small-search-items.md)):
each its own commit and its own SPRT against the commit before it, at a
fixed 100,000 nodes a move (`-Nodes 100000`), up to 14 games at once on
the Windows workstation, bounds [0, 5], `alpha` and `beta` 0.05, a cap
of 30,000 games; undecided at the cap counts as dropped. Each item also
gets the bench speed check of task 2. The maintainer runs every match;
the agent gives the command with `-DryRun` first.

**Tooling first** (branch `tooling/fixed-nodes`, merged into `main`
before any item is built):

- [x] `-Nodes N` in `match.ps1` and `--nodes N` in `match.sh`:
  `tc=inf nodes=N` for cutechess-cli in place of the clock, written in
  the run notes; with it, `-Concurrency` may go up to the logical
  processors.
- [x] `record_sprt.py` writes the node limit in the time-control column.
- [x] Script tests and docs (TESTING.md, AGENTS.md).
- [x] A short trial run by the maintainer to measure the real speed
  before the first SPRT. Done 2026-11-30: the build of `9087760` against
  itself, `-Nodes 100000 -Concurrency 14`, 200 games in 53 seconds
  (about 225 games a minute, fifteen times the rate at 10+0.1), a median
  depth of 9 and 0.03 s a move, no failures. So 20,000 games take about
  an hour and a half, the cap of 30,000 about two and a quarter. With
  `-Deterministic` the two games of each opening were move for move the
  same with colours swapped (all 100 pairs), so self-play scores exactly
  50% by construction: such a run checks the setup, not the engine.

**The items** (branch `task/small-search-items`), in this order:

- [x] Item 4, delta pruning in quiescence (the revert of `2bdb660`), also
  a check of the method. Built 2026-11-30, ported by hand onto the
  quiescence search of task 2 (the same rule and tests as `4bfd377`):
  bench 8,655,084 nodes from 9,129,069, every pinned score and line
  unchanged, the bench 1.2% faster in time though 4% slower a node
  (`38ff0d6`). SPRT [0, 5] at 100,000 nodes a move: H1 accepted, +8.7
  +/- 6.3 Elo in 8,465 games (run `07c6ded6c01f`), in line with the
  undecided +5 of the deferred SPRT at 10+0.1.
- [x] Item 8, principal variation search. Built 2026-11-30
  (`search_later`, at the root too, not at depth 1): bench 7,181,839
  nodes from 8,655,084, every pinned score and line unchanged, the bench
  about 19% faster in time and 2% faster a node, where in milestone 7
  it was a small and uneven gain (`ce730bf`). SPRT [0, 5] at 100,000
  nodes a move: H1 accepted, +19.6 +/- 10.6 Elo in 3,051 games (run
  `eb97eeefa678`).
- [x] Item 11, aspiration windows at the root. Built 2026-11-30
  (`search_aspirated`, from depth 4, 25 on each side, doubling, opened
  past 1,000 or on a mate score): bench 7,188,500 nodes from 7,181,839,
  every pinned score and line unchanged, the bench the same in time
  within the spread (`7008257`). SPRT [0, 5] at 100,000 nodes a move:
  H1 accepted, +19.2 +/- 10.4 Elo in 3,159 games (run `d5d6b432f58d`),
  though the bench showed no saving: the gain is in the moves chosen,
  not in the nodes counted.
- [x] Item 7, the history heuristic (from `db0d976`). Built 2026-11-30,
  ported onto the staged move picker (the history handed to
  `MovePicker::pick` at each call, the quiet moves sorted by it when
  they are generated): bench 6,413,409 nodes from 7,188,500, the bench
  5 to 7% faster in time though 4 to 6% slower a node. One pinned score
  and line change: the queen against two pawns +683 by
  `e1d2 e8e7 e2e4 e7e6`, as before late move reductions, from +689
  (`beea05e`). SPRT [0, 5] at 100,000 nodes a move: H1 accepted, +57.0
  +/- 19.0 Elo in 971 games (run `ec9d077023ec`), where in milestone 7
  it was undecided: the reductions, principal variation search and
  aspiration windows added since all make the order of the quiet moves
  count for more.
- [x] Item 15, the countermove heuristic. Built 2026-11-30
  (`CounterMoves`, by the piece that moved and its destination, tried
  after the killers): bench 6,752,603 nodes from 6,413,409, 5% more,
  every pinned search unchanged (`5cbb744`). SPRT [0, 5] at 100,000
  nodes a move: H0 accepted, -0.0 +/- 4.0 Elo in 20,699 games (run
  `263a261f3693`), so it was reverted (`10073ab`). With the history
  heuristic in place, a fixed slot after the killers gains nothing; a
  countermove that only adds to a move's history would be a new change
  with an SPRT of its own.
- [x] Item 16, continuation history. Built 2026-11-30
  (`ContinuationHistory`, by piece and destination of each move of a
  pair, after the moves one and two plies before, added to the
  history): bench 7,043,088 nodes from 6,413,409, 10% more, the bench
  13 to 15% slower in time and 3 to 5% slower a node; two pinned node
  counts change, no score or line (`a12220f`). SPRT [0, 5] at 100,000
  nodes a move: undecided at the cap, +3.9 +/- 3.4 Elo in 30,000 games,
  LLR 2.47 (run `f20f15927a60`), so it was dropped and reverted
  (`b4f5102`). The gain in the moves chosen is likely real but small,
  and the time it costs would likely take more than that back at a
  clock; see "Ideas for later".
- [x] Item 14, internal iterative reduction. Built 2026-12-01
  (`internal_reduction`: one ply from depth 4 up when the table gives no
  move, only with a table): bench 4,873,072 nodes from 6,413,409, the
  bench 24% faster in time and the same a node; the quick bench and
  every pinned search unchanged. A test that a table of one slot visits
  more nodes at depth 5 now checks that it visits fewer: with almost no
  move from the table almost every position is reduced (`687d9ed`).
  SPRT [0, 5] at 100,000 nodes a move: H1 accepted, +20.1 +/- 10.7 Elo in 2,887 games (run `e1633397666a`). The search
  needs no more time a node, so the gain should hold at a clock.
- [x] Item 12, check extensions. Built 2026-12-01 (`check_extension`:
  one ply for a position in check, on entry before the horizon test,
  not restricted): bench 5,248,883 nodes from 4,873,072, the bench about
  10% slower in time and 2% slower a node. Two pinned scores and three
  lines change (position 3 +29 from +107, the queen against two pawns
  +686 from +683, position 4 a ply longer), accepted by the maintainer.
  Tests that need the search to stop at its depth (minimax, killers,
  the repetition at three plies) run without the extension; the table
  test checks that the table's move is worth the score, not that it is
  the same move, since moves can tie (`e0265e6`). SPRT [0, 5] at
  100,000 nodes a move: H1 accepted, +14.3 +/- 8.8 Elo in 4,172 games (run `1a3c23a2abb1`), though the
  extension spends nodes on forcing lines that the fixed budget takes
  from everywhere else.
- [x] The confirmation: the build with every kept item against `main`
  from before the pass, SPRT at 10+0.1, bounds [0, 5]. `e0265e6` (the
  code of `726cf28`) against `99f99ad`, Hash 64, 6 games at once:
  H1 accepted, +218.5 +/- 43.3 Elo in 244 games (run `1bd5ac913cb9`). The six items at a fixed node count add up to about +139;
  with a clock the nodes they save also buy depth.
- [x] Docs drift pass, an independent review, the merge into `main`,
  and the report (2026-12-01). The review's five findings were fixed;
  the fifth showed that reductions can make the search stop at a longer
  mate, recorded as KI-16 rather than fixed here.

## Pondering (after the small search items)

Branch `task/pondering`, started 2026-12-01 from `main`; the plan and
its four decisions were confirmed by the maintainer the same day.

**Design.** `go ponder` starts the search on the position after the
move the engine predicted, with the limits of the same `go` except the
clock: depth, nodes, `mate` and `searchmoves` still apply, the deadline
does not. The answer is held until `ponderhit` or `stop`, even if the
search ends by itself. At `ponderhit` the time plan a plain `go` would
get at that moment is worked out from the clocks of the `go ponder`,
counted from the `ponderhit`, and given to the running search through a
deadline it reads while it searches (`Move Overhead` still covers the
message delay); with `infinite`, or no limit at all, the answer stays
held until `stop`. A ponder miss is `stop` (one `bestmove`), then the
real `position` and `go`. `ponderhit` with no ponder search is answered
with an `info string` only. With `Ponder` false and no `go ponder`, the
search, the time plan and every search's output are byte-identical
(the `uci` reply has one more option line), shown by an unchanged bench
node count in every commit.

**Decisions** (the maintainer, 2026-12-01):

1. `bestmove X ponder Y` only when the option `Ponder` is true (it is
   false by default), with Y the second move of the principal
   variation; no ponder move for `0000`.
2. No SPRT: pondering is a protocol feature like `go mate` and
   `searchmoves`, and strength matches run with pondering off, so an
   SPRT could not measure it. Real games check it instead.
3. The real games are a hand-written cutechess-cli command with
   `-each ponder` in TESTING.md, not a switch in the match scripts, so
   that strength matches cannot ponder by accident. The maintainer runs
   them.
4. With `UCI_LimitStrength` or `Variety` on, `go ponder` works but no
   ponder move is named, so GUIs do not ponder those moves; the
   calibration of `UCI_Elo` holds with pondering off only.

Not in this branch: a ponder move from the transposition table when the
principal variation is one move long, rewinding the random generator on
a ponder miss, and counting the time from `go` or adding to it at a
ponder hit (both would change strength and need an SPRT).

- [x] Plan the chunks (this checklist).
- [x] `feat(search)`: a deadline that can be set while a search runs
  (`DeadlineCell` in `limits.rs`, `Search::with_deadline_cell`); with no
  cell nothing changes. The `iterate` stop rule is left alone (KI-16 is
  being fixed on a branch of its own).
- [x] `feat(search)`: the weakened search and the `Variety` checks read
  the same deadline (`split_deadline` factored out of `split_limits`).
- [x] `refactor(uci)`: the answer to an infinite search held by a shared
  flag, so that it can be released while the search runs.
- [x] `feat(uci)`: `go ponder` holds its answer until `stop`.
- [x] `feat(uci)`: `ponderhit` starts the clock (and a `test(uci)`
  commit for the integration tests if it goes over about 300 lines).
- [x] `feat(uci)`: the option `Ponder` and `bestmove X ponder Y`; the
  fuzz test checks Y is legal after X.
- [x] `docs`: real games with pondering in TESTING.md (self-play at
  10+0.1 and a fast-clock stress run, run by the maintainer), and
  lichess-bot's `ponder` in LICHESS.md (documentation only; nothing
  touches Lichess).
- [x] Docs drift pass, an independent review, the merge into `main`,
  and the report (2026-12-01). The review found no bug; its three
  findings were tests that claimed more than they checked, now fixed.

## Milestone 8: open data tooling

Branch `milestone/8-data`, started 2026-12-01 from `main`; the plan and
its four decisions were confirmed by the maintainer the same day. Known
issue due: KI-2, first.

**Scope.** KI-2 (an opt-in FEN repair mode); a SAN writer and an EPD
writer in the engine; and `vyvrael-data` made a library and CLI on the
engine crate, with a streaming PGN reader, filters on Lichess's headers,
a reproducible Polyglot opening book builder, opening EPDs taken from
games, and a tactical EPD suite built from the Lichess puzzle database.
Every output gets a plain-text manifest beside it (the tool, its
version, every parameter, the counts), and nothing it writes is
committed. Milestone 8 uses no randomness: every selection is
deterministic, so it registers no new `rng` stream.

**Decisions** (the maintainer, 2026-12-01):

1. Scope: the book, the opening EPDs and the puzzle suite. The reader
   of Lichess's evaluation database and a labelled-position export move
   to the `tune` tool (step 13 of the order of work, after 0.3.0), which will define
   their format; nothing uses them before it.
2. The SAN writer and the EPD writer go in the engine crate, beside its
   SAN reader and `epd.rs`; PGN, Polyglot and the Lichess formats go in
   `tools/vyvrael-data`, which depends on the engine (never the other
   way round).
3. No zstd crate: Lichess's `.zst` files are piped in (`zstd -dc FILE |
   vyvrael-data book - ...`). The pure-Rust `ruzstd` (MIT) is added
   later, in its own commit, only if piping proves awkward.
4. The book's defaults: standard rated games, both players rated 2000
   or more, blitz, rapid and classical, no BOT games, no abandoned or
   rules-infraction games, the first 20 plies, a move kept when played
   in 5 games or more, weight 2 x wins + draws, one book for both
   colours. A first trial on a slice, then a full month. It fails
   loudly (`--max-entries`) rather than pruning in silence.

**Downloads.** No commit downloads anything. Each file from
database.lichess.org (the puzzle file first, then one month of games)
needs the maintainer's explicit yes, named with its size, and is
checked against Lichess's `sha256sums.txt`; the source, licence and
date go in [DATA.md](DATA.md). No API, no token, no lichess-bot, nothing
in CI.

**Not in this milestone:** the evaluation reader and labelled positions
(decision 1), built-in zstd decoding (decision 3), `--repair` for
`perft`, `eval` and `search` and a UCI option for it (GUIs send canonical
FENs; UCI stays strict), checksums computed by the tool, the bot's book
configuration (step 11), an in-engine book reader (not scheduled),
Chess960 and NNUE.

- [x] Plan the chunks (this checklist).
- [x] `feat(board)`: an opt-in FEN repair mode
  (`Position::from_fen_repaired`, `Repairs`): it drops castling rights
  whose king or rook is not at home and an en passant square no double
  push explains, rehashes, and reports what it changed; everything else
  stays an error. Strict parsing stays the default. Fixes KI-2.
- [x] `test(board)`: fuzz the repair mode against strict parsing.
- [x] `feat(suite)`: `suite --repair` reads inconsistent FENs.
- [x] `feat(movegen)`: write moves in SAN (`to_san`), checked by a round
  trip through the SAN reader.
- [x] `feat(epd)`: write EPD records, checked by a round trip.
- [x] `refactor(data)`: `vyvrael-data` a library and CLI on the engine
  crate.
- [x] `feat(data)`: tokenize PGN tag pairs and movetext.
- [x] `feat(data)`: stream PGN games and replay them to a ply limit.
- [x] `test(data)`: fuzz the PGN reader with generated and mutated games.
- [x] `feat(data)`: filter Lichess games by their headers.
- [x] `feat(data)`: the `pgn-check` command.
- [x] `feat(data)`: Polyglot's Random64 table, its source and licence
  recorded (about 210 lines, a fixed table).
- [x] `feat(data)`: Polyglot position keys, checked against the
  published test keys.
- [x] `feat(data)`: Polyglot moves and book entries, and `book-probe`.
- [x] `feat(data)`: a manifest beside each output.
- [x] `feat(data)`: build Polyglot books from PGN games (`book`).
- [x] `feat(data)`: extract opening EPDs from PGN games (`openings`).
- [x] `feat(data)`: a tactical EPD suite from Lichess puzzles
  (`puzzles`).
- [x] `docs(data)`: the Lichess open database's licence and the book's
  procedure in DATA.md.
- [x] Docs drift pass, an independent review, the merge into `main`,
  and the report (2026-12-01). The review's confirmed findings were
  fixed: a damaged game inside an open comment no longer swallows the
  games after it, games without tags are told apart, a stray `}` and a
  null move are refused, `openings` has a cap, and four tests were made
  to check what their rows say.

## Opening book for the Lichess bot (step 11)

Branch `task/bot-book`, started 2026-12-01 from `main`: documentation
and configuration only, no book file committed. The book is built with
`vyvrael-data book` (milestone 8) and read by lichess-bot through its
own `engine.polyglot` settings; the engine itself has no book.

**Decisions** (the maintainer, 2026-12-01):

1. The book is built on the Windows workstation (32 GB of memory), with
   the official zstd command-line tool installed there by the
   maintainer (`winget install --id Meta.Zstandard --exact`, version
   1.6.0), and copied to the Linux machine by hand.
2. The first book is built from `lichess_db_standard_rated_2026-10.pgn.zst`
   (30,982,323,881 bytes, 95,395,628 games), downloaded once, checked
   against Lichess's `sha256sums.txt`, with milestone 8's default filter
   and settings; first a trial on part of it (`--max-games`), then the
   whole month.

lichess-bot's settings, as its `config.yml.default` at the pinned commit
`06f4f10` has them (read 2026-12-01): `engine.polyglot` with `enabled`,
`book.standard` (a list of files), `min_weight`, `selection`
(`weighted_random`, `uniform_random` or `best_move`), `max_depth` (the
bot's own moves, not plies) and `normalization` (`none`, `sum`, `max`).

- [x] Plan the chunks (this checklist).
- [x] Download and check the game file; build a trial book, then the
  month's book; look at a few positions with `book-probe`.
- [x] `docs(lichess)`: how the book is built, copied and configured
  (`engine.polyglot` values), how it is rebuilt, and that it changes
  nothing in the engine or its strength measures.
- [x] `docs(data)`: the game file and the book as artefacts in DATA.md,
  with the checksum, the exact command and the manifest.
- [x] A review, the merge into `main`, and the report.

## After 0.2.0: KI-12 and KI-10

Branch `task/ki12-ki10`, started 2026-11-29 from `main`; the checklist
was confirmed by the maintainer the same day. The two were planned
together: with the overhead taken off first, a clock barely above it
would plan no time at all, and the move would then come from the first
depth, whose first root move was the part of KI-10 that could not be
interrupted. The overhead change was reverted (see below); the KI-10
fixes stand on their own, since on `main` a clock at or below the
overhead already plans no time.

The side branch `task/pre-7-ki12-overhead` was written before milestone
7 and cannot be measured against the search of 0.2.0, so its one commit
(`d764163`) is carried over to this branch. The side branch was deleted
on the maintainer's word on 2026-11-29, once the change was dropped.

**Nothing here changes what a fixed-depth search finds: the bench counts
28,175 nodes after every commit.**

- [x] This plan
- [x] Docs: fix the drift found on `main` while planning
- **KI-12** (the maintainer runs the matches on the Windows workstation):
  - [x] `Move Overhead` is taken off the clock before it is shared out:
    `d764163` carried over to this branch as `4d7125f`. **Reverted**
    (`5e68b0c`) after the runs below: it passed its SPRT but cost
    181.7 +/- 36.8 Elo at 0.1+0
  - [x] Its non-regression SPRT: bounds `[-10, 0]` (the maintainer,
    2026-11-29; the change moves a budget at 10+0.1 by about a
    millisecond, and `[-5, 0]` would need about 22,000 games), `alpha`
    and `beta` 0.05, 10+0.1, Hash 64, a cap of 5,000 rounds, both builds
    `avx2`. It tested the branch as it then stood, after the two KI-10
    commits (`d696056`, the overhead change included), against `main`
    (`2412d5f`) (the maintainer, 2026-11-29). Recorded in
    `testing/sprt-history.md`; the overhead change is dropped if the SPRT
    does not accept it. H1 accepted after 8,410 games (5 of 8,415
    unplayed), -2.1 +/- 6.2 Elo. After the revert the merged code has no
    SPRT of its own: see the KI-10 items below
  - [x] Matches of 200 rounds at 1+0 and at 0.1+0 between the builds
    before and after, losses on time counted for each; recorded in
    TESTING.md. At 0.1+0 the change lost heavily, so it is reverted (the
    maintainer, 2026-11-29), and KI-12 stays in the table as an accepted
    limit of any plan without increment, with no fix planned
- **KI-10:**
  - [x] The weakened search's first pass gets the ordinary search's
    rule: each move's search, the first included, and the pass between
    moves look at `stop` and the clock every 65,536 nodes; a pass cut
    short chooses among the moves already scored or, if none was scored,
    plays the move the ordinary search tries first with the static
    evaluation, at depth 0; KI-10 removed
  - [x] The first root move of the first depth is looked at every 65,536
    nodes too, with the first move in the ordering as the move to play if
    it is cut short. No SPRT proposed, as for item 5 of milestone 7,
    which changed the same rule. **Accepted without an SPRT of their own**
    (the maintainer, 2026-11-29): they were part of the build that passed
    the SPRT above, measured alone at 0.1+0 they were -12.2 +/- 32.6 Elo
    (noise; TESTING.md), and the bench count is unchanged
- [x] End-of-branch doc drift pass, an independent review, the merge into
  `main`. The review found one gap, two paths of the weakened first pass
  that no test reached (`bb1edf9`), and five small doc drifts
  (`863a527`); the documentation pass fixed the rest (`254c52d` to
  `947ff3c`)

## Milestone 9: neural evaluation (NNUE)

Branch `milestone/9-nnue`, started 2026-12-04 from `main` (`7545e81`).
The baseline for every gain is 0.3.0
([results-0.3.0.md](testing/results-0.3.0.md)); the bench counted
5,248,883 nodes until the net was turned on, and counts 4,345,701
with the embedded net since (5,248,883 still with
`bench --hand-crafted`). No known issue is due in this milestone;
KI-8 is touched (a net makes the measurements of 0.3.0 out of date,
see decision 6). The first net, `vyvrael-40`, was accepted by SPRT
against 0.3.0 on 2026-12-05 and is embedded, with `UseNNUE` on by
default (see "The net" below). The specification of each part goes into
[NNUE.md](NNUE.md) in the commit that builds it.

**Scope.** A second evaluator behind the `Evaluator` interface: a
quantised perspective network read from a file of our own format, with
accumulators updated incrementally on make and unmake; the UCI options
`UseNNUE` and `EvalFile`; self-play data generation (`datagen`);
training with `bullet` from `tools/vyvrael-train`; and one trained net,
accepted by SPRT, committed with its manifest and embedded in every
build. The hand-crafted evaluation stays selectable.

**Decisions** (the maintainer, 2026-12-03; 6 and 7 confirmed
2026-12-04):

1. Trainer: `bullet` (<https://github.com/jw1912/bullet>), MIT, checked
   on the official repository on 2026-12-03. It has no tags: a commit is
   pinned. A git dependency on `bullet_lib` in `tools/vyvrael-train`
   only, never in the engine crate; the licence of each sub-crate and
   transitive dependency is checked before it is added, one dependency
   per commit, recorded in [DEPENDENCIES.md](DEPENDENCIES.md).
2. GPU: the Windows workstation's AMD card, through bullet's `rocm`
   feature (the HIP SDK), if AMD's official list supports the card on
   Windows. If not, the fallback is a small deterministic CPU trainer of
   our own in `vyvrael-train` (pure Rust, no dependencies), which is
   brought to the maintainer as a decision first.
3. Datagen: a pilot of 1,000,000 positions, then 100,000,000. 5,000
   nodes a move, one thread a game, the hash cleared for each game,
   `Variety` 0. Openings are 8 random legal plies from
   `Rng::stream(DEFAULT_SEED, game_index)`, so the output does not
   depend on the thread count; an opening scoring over 1000 cp is
   dropped. Not written: the first 8 plies, positions in check,
   positions whose best move is a capture or a promotion, and
   |score| >= 3000. Adjudication: a win when |score| > 2500 for 4 plies;
   a draw after ply 80 when |score| < 10 for 10 plies. Format: text,
   `<FEN> | <score, white-relative cp> | <1.0/0.5/0.0>`. Training
   target: 0.7 x sigmoid(score / 400) + 0.3 x result. On the Windows
   workstation only, never while a match or a game runs.
4. The first net: 768 -> 128 (x2 perspectives) -> 1, SCReLU, QA 255,
   QB 64, scale 400, i16 accumulators. 256 hidden, output buckets by
   material and retraining on the net's own data are later steps, each
   with its own SPRT.
5. Shipping: the accepted net (about 200 KB) is committed with its
   manifest and embedded with `include_bytes!` in all three builds
   (`avx2`, `pext`, plain); `EvalFile` overrides it. The plain build
   gets portable code written to auto-vectorise, with no `unsafe` to
   start with; the speed of all three builds is measured with `bench`.
   No other net and no training data is committed.
6. `UseNNUE` is off by default until the SPRT commit, so the bench
   count moves only there. Turning the net on makes the calibration of
   `UCI_Elo` out of date: it is calibrated again while 0.4.0 is
   prepared (the maintainer runs the matches). The Lichess bot stays on
   0.3.0.
7. SPRT: the first net against 0.3.0 at [0, 10], later steps at [0, 5];
   alpha = beta = 0.05; 10+0.1 (not a fixed node count, so that the
   net's cost in speed counts); a cap of 20,000 games. An undecided
   SPRT is not a pass.

**Randomness.** Three new uses, all non-strength-affecting and
deterministic from `DEFAULT_SEED` or a derived stream: datagen's
openings, the training shuffle and weight initialisation. Each is
classified in the table in [ARCHITECTURE.md](ARCHITECTURE.md) in the
commit that adds it.

**Downloads.** No commit downloads anything. Each large download (the
HIP SDK, a toolkit) needs the maintainer's explicit yes, named with its
size; source, licence, date, size and checksum go in
[DEPENDENCIES.md](DEPENDENCIES.md) (code) or [DATA.md](DATA.md) (data).

**Not in this milestone:** 256 hidden units, output buckets, king
buckets, retraining on the net's own data (each a later step with its
own SPRT), hand-written SIMD, the recalibration of `UCI_Elo` and the
release of 0.4.0, continuation history tried again (see "Ideas for
later"), and tablebases.

- [x] Plan the chunks (this checklist).

**Inference** (the bench count unchanged throughout):

- [x] `feat(eval)`: the network's parameters and the net file format
  (header, little-endian, layer order), a loader that validates
  (magic, version, sizes, length, a checksum) and a writer, checked by
  a round trip; a tiny net generated from `rng` for tests. Specified in
  NNUE.md. The hidden width is read from the file (1 to 2048), not
  fixed at 128; file reading from a path comes with `EvalFile`.
- [x] `feat(eval)`: feature indices for both perspectives and a
  from-scratch accumulator, checked for mirror symmetry. The bound that
  rules out overflow of an accumulator came with it, checked when a net
  is made or loaded; the output layer's bounds come with inference.
- [x] `feat(eval)`: quantised inference (SCReLU, QA 255, QB 64, scale
  400), checked against a floating-point reference on the test net,
  with the bounds that rule out overflow written down.
- [x] `feat(eval)`: the network as an `Evaluator`, recomputing from
  scratch, with the symmetry tests the hand-crafted evaluation has.
- [x] `feat(uci)`: `UseNNUE` (default off) and `EvalFile`; a bad file
  is refused with an `info string` and the engine keeps the evaluation
  it had. UCI.md. The file is read when the option is set
  (`Network::from_file`); a path with a run of spaces is KI-17.
- [x] `feat(search)`: accumulators updated incrementally (quiet moves,
  captures, castling, en passant, promotions), with a test that they
  equal a from-scratch recompute after every move of perft walks and
  random games. Not "on make and unmake" as planned: the search plays
  every move on a copy and never unmakes one, so it keeps a stack of
  accumulators, one per ply, each worked out from its parent's by
  comparing the two positions (NNUE.md, "Accumulators in the search").
  Done before the UCI options, which wait for the maintainer's word on
  the tests that count the options.
- [x] `feat(cli)`: `eval` reports the network's score when a net is
  given (`eval --net FILE`), and so does the UCI loop's `eval` when one
  is loaded.
- [x] `test`: the bench of all three builds with the test net on,
  node counts equal across builds; speeds recorded in TESTING.md.
  `bench` took `--net` and `--random-net` for it; the speeds are in
  NNUE.md ("Speed") and `testing/bench-history.md`, with a pointer in
  TESTING.md.

**Data:**

- [x] `feat(data)`: `datagen` games: seeded openings, the search at a
  node count, adjudication, the filters; identical output at any
  thread count, with a golden-value test. The randomness table. In
  `tools/vyvrael-data` (`datagen.rs`), on the engine's public search.
  Game `n` takes stream `2^48 + n` of the seed, not stream `n` as
  decision 3 says: streams 0 to 3 are the engine's own, and the
  registry forbids sharing one. "Ply 80" counts from the start
  position, the random plies included.
- [x] `feat(data)`: `datagen`'s output file, its manifest and resuming
  an interrupted run. DATA.md. In two commits, the library
  (`datafile.rs`) and then the command. The checksum in the manifest
  is FNV-1a 64 of the file (the engine's own, no dependency); a
  SHA-256 is taken with the system's tool when a run is recorded. A
  file that is there is never overwritten, and a resumed run cannot
  ask for fewer positions than the run it carries on asked for.
- [x] The pilot of 1,000,000 positions (run with the maintainer's yes);
  its measured speed sets the full run. Recorded in DATA.md: 1,000,045
  positions from 12,453 games in 200 seconds on 12 threads, about 5,000
  positions a second, so the full run is about five and a half hours.
- [x] The full run of 100,000,000 positions; manifest and checksums
  recorded. Run by the maintainer on 2026-12-04: 100,000,043 positions
  from 1,243,855 games, 6,521,658,504 bytes (DATA.md, "Full run").

**Training:**

- [x] `docs`: the GPU checked against AMD's official list; the route
  (rocm, or the CPU trainer as a decision) recorded in NNUE.md
  ("Trainer route"). The card is listed; the route is `rocm`, its
  linking on Windows still to be shown. bullet has no CPU trainer, so
  that fallback would be a tool of our own. `bullet_lib` brings
  `sfbinpack` (GPL-3.0) and `montyformat` (AGPL-3.0), accepted by the
  maintainer on 2026-12-04 for the training tool only. bullet's own
  shuffle is seeded from the clock, so the shuffle is ours.
- [x] `chore(train)`: add `bullet_lib` at a pinned commit, its licence
  and those of what it brings recorded (one dependency per commit):
  commit `d8a6bee`, no GPU feature yet, 64 crates from crates.io, each
  one's licence files read (DEPENDENCIES.md). It builds on the Windows
  workstation with the GNU toolchain. `tests/records.rs` of the
  training tool compares our records with the trainer's own reader.
- [x] `feat(data)`: conversion of the text data to the trainer's
  format and a seeded shuffle (`vyvrael-data records`, `records.rs`).
  The randomness table. In the data tool and not the training tool, so
  that it builds and is tested without the GPU's SDK. The records are
  checked against the documented layout by hand-worked bytes, by
  reading them back and by mirrored positions, and since `bullet_lib`
  was added against `bulletformat`'s own reader (every line of the
  pilot's file agreed on 2026-12-04).
- [x] `feat(train)`: the export of the trainer's quantised network to
  our net file format (`vyvrael-train export`), split from the training
  configuration so that it could be checked without a GPU.
- [x] `feat(train)`: the training configuration (architecture, target,
  schedule, seeds) and the command `vyvrael-train train`, checked as far
  as a build without a GPU can be. With the HIP SDK installed
  (2026-12-04) the `rocm` build links with the GNU toolchain and a
  one-superbatch trial trained, exported and loaded: about 87 seconds a
  superbatch. Two runs of one command do not give the same net.
- [x] `docs(nnue)`: the manifest format (`docs/nets/<name>.manifest.txt`)
  and "Reproducing a net", with the exact commands. The expected
  checksums come with the first net's manifest.

**The net:**

- [x] The trained net with its manifest; `UseNNUE` on by default and
  the net embedded, in the commit that records its SPRT against 0.3.0
  (`scripts/record_sprt.py`, `docs/testing/sprt-history.md`), the
  summary line in the commit message; the bench count pinned anew.
  KI-8 updated. Trained on 2026-12-04 and 2026-12-05 as `vyvrael-40`,
  with its manifest (`docs/nets/vyvrael-40.manifest.txt`). The SPRT
  was run by the maintainer on the Windows workstation on 2026-12-05
  (its row is dated 2026-12-04, the run's start in UTC), the net
  through `EvalFile` against the release build of 0.3.0: SPRT [0, 10],
  alpha 0.05, beta 0.05, 10+0.1: 69 - 1 - 4 in 74 games, Elo 549.7
  +/- 257.1, LLR 2.96 (-2.94, 2.94): H1 accepted. Run `63e0b41589cb`.
  The Elo figure is a rough estimate with its margin, not the size of
  the gain. The net file is `src/eval/nnue/vyvrael-40.nnue` (197,422
  bytes), compiled into all three builds by
  `src/eval/nnue/embedded.rs`; an empty `EvalFile` means the embedded
  net. `UseNNUE` off plays as before the net, down to the node count.
  The bench counts 4,345,701 nodes with the embedded net and still
  5,248,883 with the new `bench --hand-crafted`; both are pinned in
  `tests/bench.rs`. `eval`, `search` and `suite` use the embedded net
  as well; `datagen` names the hand-crafted evaluation, so the
  recorded run can still be reproduced. Speed with the net, measured
  for the `avx2` build only: about 68% of the hand-crafted speed
  (NNUE.md). Not done here: the engine with the net is not measured on
  the ladder, `UCI_Elo` is not calibrated for it (KI-8), no release
  has the net (the version is still 0.3.0), and the Lichess bot stays
  on 0.3.0.
- [x] Docs drift pass, an independent review, the merge into `main`,
  and the report, with a proposal for when to prepare 0.4.0. Done on
  2026-12-05. The review confirmed 26 findings: 23 of documents and
  comments, corrected, and three in the tools, fixed (`--resume` now
  plays the file's first game again; `train` checks the output path
  before reading the directory, and fails when a run ends without its
  last network).

## Milestone 10: endgame tablebases (Syzygy)

Approved by the maintainer on 2026-12-10, planned and put on hold the same
day, **resumed on 2026-12-22**, when the choices below were made, and
**done on 2026-12-23**.
The maintainer said go on 2026-12-22, and approved the download of the 3
to 5 piece files. Any other download needs its own yes.

**Scope:** the engine reads Syzygy WDL and DTZ files of 3 to 5 pieces
through `SyzygyPath`. At the root it keeps to moves that hold the
tablebase result; in the search it takes a result from the tables once few
enough pieces are left. Off by default (`SyzygyPath` empty), and then play
and the bench counts (4,345,701 with the network, 5,248,883 with
`--hand-crafted`) are unchanged.

**Facts checked on 2026-12-22** (these replace the ones of 2026-12-10):

| Fact | Source |
| --- | --- |
| The tables may be freely redistributed; their generator's author also holds them free of copyright under US and EU law | "Terms of use" in the README of <https://github.com/syzygy1/tb> |
| 3 to 5 pieces: 145 WDL files, 379 MiB, and 145 DTZ files, 561 MiB | Listing of <http://tablebase.sesse.net/syzygy/>, added up from rounded sizes; the generator's README gives 378 and 561 MB |
| 6 pieces: 365 WDL files, 72.9 GB, and 365 DTZ files, 87.2 GB; about 160 GB (149 GiB) together | The same listing; the 68.2 and 81.9 GB of the README fit GiB better than GB |
| Fathom is MIT; `probetool`, by the tables' author, may be used without restriction | `LICENSE` of <https://github.com/jdart1/Fathom>; README of <https://github.com/syzygy1/probetool> |
| `shakmaty-syzygy` 0.28.1 is GPL-3.0-or-later, with seven required direct dependencies (`shakmaty` among them) and `libc` on Linux | crates.io and <https://github.com/niklasf/shakmaty> |
| What tables were worth to Stockfish at 10+0.1: 5 pieces about 9 Elo over none (a development version of 10), 6 pieces 2.7 +/- 1.4 (version 15) and -1.26 +/- 1.46 from an SSD (17.1) | "Elo gain using syzygy" in Stockfish's wiki, "Useful data" |

The last row is another engine's measurement. It says what size of effect
to plan a test for, not what Vyvræl will gain.

### Decisions (the maintainer, 2026-12-22)

1. **How to probe:** our own Rust port, after Fathom and `probetool`, with
   Fathom's MIT notice kept. No dependency and no `unsafe`.
2. **Which tables:** 3 to 5 pieces, WDL and DTZ. Before 6 pieces are
   considered: a measured result with 5, the cost of a probe measured on
   both machines, and room for about 160 GB.
3. **Where:** the Lichess bot (the maintainer sets its `SyzygyPath`), the
   match of tablebases on against off, and later the adjudication of
   datagen games (milestone 14). Ladder runs and the calibration of
   `UCI_Elo` stay without tablebases.
4. **Options:** `SyzygyPath`, `SyzygyProbeDepth` and `SyzygyProbeLimit`.
   No `Syzygy50MoveRule`: the fifty-move rule always counts.
5. **Acceptance:** an SPRT for no loss, [-5, 0]. It needs an exception in
   AGENTS.md, the first chunk below.
6. **Independent check:** a retrograde solver for the 3-piece endings in
   test code, and a list of positions with results from python-chess.

### Design

**Options.**

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `SyzygyPath` | string | `<empty>` | Folders with the files, separated by `;` on Windows and `:` elsewhere, as other engines do |
| `SyzygyProbeDepth` | spin, 1 to 100 | 1 | The least remaining depth at which the search probes positions of the largest piece count in use; smaller ones are probed at any depth |
| `SyzygyProbeLimit` | spin, 0 to 5 | 5 | The most pieces, kings included, for which tables are used, at the root and in the search; 0 uses none |

- A change to any of them empties the transposition table before the next
  search, because its scores may come from other tables.
- With `UCI_LimitStrength` on, no table is probed anywhere: a weakened
  engine must not play perfect endings.
- `Variety` does not vary a move when the root was decided by the tables,
  and never offers a move with a tablebase score, as with mates.
- KI-17 (a run of spaces in a path arrives as one) applies to
  `SyzygyPath` too. Its row in "Known issues" is widened in the commit
  that adds the option.

**When a position may be probed.** Never with castling rights, which the
tables do not know, nor with more pieces than `SyzygyProbeLimit` or the
largest table found. In the search also only:

- away from the root, after the draw checks and the transposition table;
- with a halfmove clock of 0, because WDL assumes a fresh count;
- outside the quiescence search and the check of a mate (KI-16's
  `check_mate`), which must find a real mate.

**What a probe must do beyond the lookup.** The tables ignore en passant,
and may hold any convenient value where a capture is best. So a WDL probe
tries the captures itself, en passant included, and takes the best of them
and the stored value. DTZ files hold one side to move only: for the other
side the probe looks one move ahead. DTZ may be one ply off where the file
rounds, so the root never relies on the last ply of the fifty moves.

**Cursed wins and blessed losses** (a win or loss the fifty-move rule
turns into a draw) score as draws in the search. At the root a cursed win
ranks above a plain draw and a blessed loss below one, since an opponent
may still go wrong.

**Scores.** Evaluations end at 30,000 (`MAX_EVAL`) and mates begin at
30,872 (`MATE_BOUND`). A tablebase win is 30,871 less the distance from
the root, so at least 30,743, and a loss is its negative. Compile-time
checks keep the three ranges apart.

- `info score` gives it as `cp`, never as `mate`: the tables know the
  result, not the distance to mate. A mate the search finds outranks it.
- In the transposition table it is counted from the position, as mates
  are. A win is stored as a lower bound (a mate may be better), a loss as
  an upper bound, a draw as exact.
- The prunings that stand aside for mate scores (null move, reverse
  futility, the aspiration window) stand aside for these too. No such
  score exists without tables, so the bench cannot move.
- **To watch:** delta pruning may report up to 30,871 for a capture it
  leaves out, when the evaluation is itself near 30,000, and a test pins
  that figure. It is only an upper bound there. If the work shows that it
  must stop below the tablebase scores, the changed assertion goes to the
  maintainer first.
- **A limit shared by engines of this kind:** the table's key leaves out
  the halfmove clock, so a win stored at clock 0 can be read later at a
  higher clock, where it may be only a draw. `FIFTY_MOVE_GUARD` bounds
  this, and the root filter, which knows the real clock, protects the
  move played.

**The root.** Every legal move (or every one in `searchmoves`) is ranked,
and only the best rank is searched:

- **With DTZ:** a win counts as safe when its DTZ and the clock together
  stay within 99 plies. If no position has been repeated since the last
  capture or pawn move, all safe wins rank equal and the search chooses
  among them. Otherwise only the wins with the smallest DTZ stay, so that
  progress is made. In a lost position the longest resistance is kept, and beside it
  every capture or pawn move that loses too: it has no distance to
  compare, and it may win a piece.
- **With WDL files only:** moves are ranked by WDL. The result is not
  thrown away by a single move, but nothing guarantees progress, and with
  a clock above 0 a win may already be cursed. The engine says so with
  `info string` when the path is set.
- **If any table needed is missing or fails,** no move is filtered. A
  ranking of some moves only could drop the best one.

**Loading and bad files.** Setting the path opens the files, checks their
names, sizes, first bytes and headers, and answers with one `info string`:
how many WDL and DTZ files, up to how many pieces. A folder that does not
exist, or holds no usable file, is refused with the reason, and the search
goes on as without tables. A bad file is left out and named.

- The release build aborts on a panic, so nothing may panic on what a
  file holds: every offset, length and symbol is checked, and a probe that
  fails gives no result. The table is then switched off with one
  `info string`, and the position is searched normally.
- **What this cannot catch:** a file with a sound structure and altered
  data gives a wrong result. Finding that means reading all 940 MiB, too
  slow at start-up, so the files' checksums are compared when they are
  fetched (DATA.md).

**Reading and memory.** Files are read at given positions with the
standard library (`read_exact_at` on Unix, `seek_read` on Windows), not
mapped into memory: the standard library has no mapping, and one would
need a dependency and `unsafe`. The engine keeps only headers and decoding
tables; their size is measured and recorded. File data stays in the
system's cache, which gives it back under pressure: at most 379 MiB of WDL
data, which the 7 GB machine has room for. If a probe proves too slow,
reading the WDL files into memory is the next step, still without
`unsafe`.

**Threads, `Hash`, `ucinewgame`.** The tables are read-only once loaded
and shared by reference, and a positioned read needs no lock, so milestone
13 can use them from several threads. They take nothing from `Hash`.
`ucinewgame` and `Clear Hash` leave them open.

**Reporting.** `tbhits` appears in `info` lines only while tables are
loaded, so output without them is unchanged. It counts the probes that
gave a result, the root's included.

**Datagen later (not in this milestone).** The prober is a public module
of the engine library that takes a `Position` and knows nothing of the
search. In milestone 14 `vyvrael-data` can open the same folder and end a
game once a position has few enough pieces, no castling rights and a clock
of 0. The tables would then belong in the run's manifest.

**Randomness:** none is added, except seeded test cases, which go into the
table in ARCHITECTURE.md.

### Testing

- **Without any file (CI):** the numbering of positions (every index in
  range, no two different positions sharing one); headers and decoding on
  small fixtures made for the project by an encoder in test code;
  truncated and corrupted fixtures from seeded changes, none of which may
  panic; score ranges and the transposition table; the root's ranking with
  made-up results; the options; both bench pins.
- **The solver:** works out win, draw or loss and DTZ for all five
  3-piece endings by retrograde analysis, using only the engine's move
  generator. At most 524,288 placements an ending (64 x 64 x 64 x 2), so
  it is meant to take seconds. In CI it is checked against published
  facts: the longest wins of KQvK (10 moves) and KRvK (16), and the
  number of won positions of KPvK. It takes under two seconds.
- **With files:** tests read the folder named by `VYVRAEL_SYZYGY_PATH`
  and are skipped with a message without it. They compare every 3-piece
  position with the solver, and a committed list of 4- and 5-piece
  positions with the results of python-chess (2.0.0, installed on the
  Windows workstation): ordinary wins and
  draws, en passant, cursed wins, blessed losses, captures that decide.
  The list records how it was made. python-chess is a tool here, not a
  dependency.
- **No tablebase file enters the repository, ever.**

### Acceptance

One build plays itself, `SyzygyPath` set against empty, with the 3 to 5
piece tables: SPRT [-5, 0], alpha and beta 0.05, 10+0.1, `Hash` 64, at
most 15,000 rounds. The clock is needed: a fixed node count would hide
what probing costs. The maintainer runs it. It covers the root filter and
the search probes together.

- **H1:** kept, off by default. No gain is claimed.
- **H0:** probing in the search is taken out, and probing at the root
  alone goes to the maintainer as a new decision.
- **Undecided:** not a pass; the maintainer decides what follows.

### Chunk checklist

Each is one commit, green, with its tests and docs.

- [x] `docs(agents)`: the exception for this kind of option (approved by
      the maintainer, 2026-12-22).
- [x] Test code: the 3-piece solver, checked against published facts.
- [x] `syzygy` module: piece sets, file names and the numbering of
      positions; Fathom's notice recorded in DEPENDENCIES.md.
- [x] Reading a file: headers and decoding, with the fixture encoder.
- [x] Fuzzing of the reader with truncated and corrupted fixtures.
- [x] Opening a folder: missing, partial and bad files, and the report.
- [x] **Ask the maintainer for the download:** the 3 to 5 piece files,
      290 files, 940 MiB, with the source and where its checksums come
      from. Then the entry in DATA.md.
- [x] WDL probe, captures and en passant included, against the solver.
- [x] DTZ probe, against the solver.
- [x] The committed list of 4- and 5-piece results from python-chess.
- [x] Tablebase scores: their range, the transposition table, the
      prunings that stand aside. Bench unchanged.
- [x] The three options, with UCI.md, KI-17's row and the robustness
      tests; no effect on play yet.
- [x] The root filter, with `UCI_LimitStrength`, `Variety` and
      `searchmoves`.
- [x] Probes in the search and `tbhits`. Bench unchanged with the path
      empty.
- [x] Speed: the bench with no path, and the cost of a probe and the
      memory used with one, in TESTING.md, on the Windows workstation.
- [ ] The same on the Linux machine, once it runs again (it does not
      start reliably, 2026-12-22).
- [x] Independent review of the code, before the SPRT so that a fix does
      not make a second one necessary; its two findings are fixed.
- [x] The SPRT, run by the maintainer, recorded in `sprt-history.md`: H1
      after 7,315 games, 2110 - 2046 - 3159 (run `d152567991f5`), so the
      feature is kept, off by default. No gain is claimed: +3.0 +/- 6.0
      Elo.
- [x] LICHESS.md (the bot's `SyzygyPath`), README.md, and a last look at
      ARCHITECTURE.md and CHANGELOG.
- [x] Documentation pass, a review of what changed since the first one,
      merge.

## Milestone 11: search, second pass

Planned on 2026-12-23, and the six decisions below made by the maintainer
the same day, all as recommended. The scope is that of "11. Search, second pass" under "Milestones 11 to 16".

**What the search has today:** table move, captures by static exchange
evaluation (SEE), killers and history for the order of moves; null move,
reverse futility pruning, late move reductions, internal iterative
reduction, check extensions, principal variation search and aspiration
windows in the main search; delta pruning and SEE in quiescence. Bench
4,345,701 nodes with the network, 5,248,883 with `--hand-crafted`.

### Decisions (the maintainer, 2026-12-23)

1. **Heuristics first, the tuner last.** The scope lists the tuner first.
   Each new heuristic changes what the best values of the others are, so
   constants tuned first would have to be tuned again. So: the
   table, then the heuristics with customary values, then one tuning of
   everything.
2. **SPRTs at 100,000 nodes a move,** as for the small search items:
   bounds [0, 5], `alpha` and `beta` 0.05, at most 30,000 games, undecided
   counts as dropped, and a bench speed check for each item, since a fixed
   node count hides what an item costs in time.
3. **The scaling rule by nodes instead of a slower clock.** The scope asks
   for a slower time control for items that work by depth. It is
   1,000,000 nodes a move instead, bounds [-5, 0], at most 10,000 games,
   for the items marked "scaling" below. That is ten times the search of
   the first test, and other use of the computer cannot change the result.
   A clock stays the judge of the whole milestone at the end.
4. **Mate distance pruning left out.** It only shortens searches that
   already see a mate, so an SPRT for a gain would very likely end
   undecided, and `check_mate` (KI-16) has it where it matters.
5. **The tuner plays its games inside one program,** in `vyvrael-data`,
   with the self-play code of datagen, and not through cutechess-cli:
   no dependency, one process for all threads, and a run
   that can be repeated from its seed.
6. **Pinned numbers.** Every item that is kept changes the bench counts,
   and may change `tests/search_pins.rs` and the pinned first games of
   datagen. **Node counts and the datagen fingerprint** are approved for
   updating in the commit of an item whose SPRT passed. A
   changed **score or line** is still shown to the maintainer first.

### What the tests cost

Measured on the Windows workstation:

| Test | Speed | Source |
| --- | --- | --- |
| 100,000 nodes a move, 14 games at once | about 225 games a minute | the trial run of 2026-11-30, before the network |
| 10+0.1, 4 games at once | about 9 games a minute | run `d152567991f5`, 7,315 games in 14 hours |
| 100,000 nodes a move, 14 games at once, with the network | about 110 games a minute | run `fd954759a54e`, 19,573 games in 3 hours, the computer in use beside it |

So a test at 100,000 nodes takes at most about 4 hours 30 minutes, twice
what was planned from the figure of before the network.
At 1,000,000 nodes ten times fewer games fit in the same time: 10,000 games
are an estimated 15 hours. A test at a fixed node count can
run beside other work on the computer: it takes longer, but its result is
the same.

### Design

**Common to every item.**

- Each gets a switch in `Search`, as null moves and reductions have, so
  that the tests which compare with plain minimax can turn it off.
- None applies in `check_mate` (KI-16), which must find a real mate, or
  when the side to move is in check.
- None prunes when alpha or beta is a mate or tablebase score
  (`DECIDED_BOUND`), nor before one legal move has been searched: a
  position must never look like mate because its moves were skipped.
- Whole numbers only, so that node counts are the same on every machine.

**The transposition table.** Buckets of four entries, 64 bytes, and an age
that goes up with every search. The entry to replace is the one with the
least depth after a deduction for age; the position's own entry still
comes first. An entry's data (move, score, depth, bound, age) is packed
into 64 bits beside the 64-bit key, the form milestone 13 needs for
sharing it between threads without `unsafe`. An entry stays 16 bytes, so
`Hash` holds as many as before. `hashfull` then counts the entries of the
current search only, which UCI.md must say.

A fixed 100,000 nodes a move hardly fill 64 MiB (4,194,304 entries), so
the test for a gain runs at `Hash` 1 (65,536 entries), and a second one
for no loss, [-5, 0], at `Hash` 64.

**The heuristics,** in this order, each against the commit before it:

| # | Item | What it does | Scaling |
| --- | --- | --- | --- |
| 1 | Late move pruning | At low depth, quiet moves after the first few are not searched at all | no |
| 2 | Futility pruning | At low depth, quiet moves are skipped when the evaluation and a margin stay below alpha | no |
| 3 | Pruning by SEE | At low depth, moves that lose more material than a margin that grows with depth are skipped | no |
| 4 | "Improving" flag | Whether the evaluation is better than two plies ago; it moves the margins of reverse futility, late move pruning and the reductions | yes |
| 5 | History in the reductions | Late moves with a good history are reduced less, with a bad one more | yes |
| 6 | Singular extensions | If every other move falls short of the table move's score by a margin, the table move is searched a ply deeper | yes |
| 7 | Correction history | The evaluation is corrected by how far it was wrong before with the same pawns | no |
| 8 | Continuation history, second try | Quiet moves are also ordered by the move that came before; +3.9 +/- 3.4 Elo, undecided, at the first try | no |

- Item 4 needs the evaluation of every position not in check, which today
  is worked out only when a pruning asks. The network's cost makes its
  speed check matter most.
- Item 6 searches a position again without its table move. That search
  must not write to the table under the position's own key, and its
  extensions need a limit along a line, tested with positions full of
  forced moves.
- Item 7 needs a key for the pawns alone, kept up to date by make and
  unmake, with a test against working it out from nothing.

**The tuner** (SPSA). It plays pairs of games between two copies of the
engine whose constants are moved a little in opposite directions, and
moves the constants towards the winner.

- A Cargo feature `tune`, off by default, turns the constants into values
  read while running, and into UCI options of that build only. Without the
  feature they stay constants, and the bench count shows that nothing
  changed.
- `vyvrael-data` gets a feature of the same name that turns the engine's
  on. It must stay off by default: Cargo joins the features of a workspace
  build, and a tool that always asked for `tune` would put it into the
  engine built beside it.
- The command `tune`: the seed from `DEFAULT_SEED` (a derived stream, a
  row in ARCHITECTURE.md's table), a fixed node count, checkpoints and
  `--resume`, and a manifest with every parameter's range, step and
  result.
- The tuned set is one commit with one SPRT, plus the scaling test.

**What it does to `UCI_Elo`.** The weakened play uses the same search at a
fixed depth, so an item that applies there moves its strength. As built,
the new heuristics are off in weakened play, and only the tuned numbers
change it. The calibration is run again before the next release, not after
every item.

### Chunk checklist

**Before the milestone** (branch `tooling/sprt-queue`):

- [x] A queue of SPRTs over `match.ps1` and `match.sh`: a list of tests
      run one after another from one command, `-DryRun` first. It stops
      when a test does not end in H1, since the next one builds on it, can
      be told to stop after the test in progress, and never starts a test
      that already has a result.
- [x] Its tests and documentation, an independent review, the merge.

**The milestone** (branch `milestone/11-search-second-pass`):

- [x] TESTING.md: the scaling rule as decided, and how to run it.
- [x] The table's entry packed into 64 bits. The bench is unchanged.
- [x] Buckets and ageing. Two SPRTs, both H1 on 2026-12-23: `Hash` 1
      [0, 5], +12.4 +/- 8.0 Elo in 4,394 games (run `f8d1172a9c46`);
      `Hash` 64 [-5, 0], -0.2 +/- 3.8 in 19,573 (run `fd954759a54e`).
- [x] Item 1, late move pruning. SPRT: H1 on 2026-12-23, +86.9 +/- 24.0
      Elo in 559 games. Weakened play does without it.
- [x] Item 2, futility pruning. SPRT: H1 on 2026-12-23, +53.0 +/- 18.3
      Elo in 905 games. Weakened play does without it.
- [x] Item 3, pruning by SEE. SPRT: H1 on 2026-12-23, +61.8 +/- 19.9
      Elo in 750 games. Weakened play does without it.
- [x] Item 4, the "improving" flag. Two SPRTs, both H1 on 2026-12-23:
      100,000 nodes [0, 5], +8.5 +/- 6.2 Elo in 7,190 games; 1,000,000
      nodes [-5, 0], +23.7 +/- 13.0 in 1,382. Weakened play does without
      it.
- [x] Item 5, history in the reductions: dropped. A late quiet move was
      reduced a ply less or more for every 4,096 points of its history.
      SPRT [0, 5] at 100,000 nodes on 2026-12-24: undecided at the cap,
      +1.8 +/- 3.0 Elo in 30,000 games, LLR -1.55 (run `795690d76e3a`).
      The code was never committed, and the scaling test was not run.
- [x] Item 6, singular extensions. Two SPRTs, both H1 on 2026-12-24:
      100,000 nodes [0, 5], +13.7 +/- 8.5 Elo in 3,823 games; 1,000,000
      nodes [-5, 0], +24.7 +/- 13.3 in 1,211. Weakened play does without
      it.
- [x] The pawn key in the board. The bench is unchanged.
- [x] Item 7, correction history. SPRT: H1 on 2026-12-24, +29.0 +/- 13.2
      Elo in 1,619 games. Weakened play does without it.
- [x] Item 8, continuation history. SPRT: H1 on 2026-12-24, +26.1 +/- 12.4
      Elo in 1,865 games. Weakened play does without it.
- [x] The feature `tune`: the constants as values and options. The bench
      is unchanged without it. Seventeen numbers, in `src/search/tune.rs`.
- [x] The `tune` command, with its tests, checkpoints and manifest.
- [x] The tuning run (the maintainer's, 2026-12-25), then the tuned set.
      Two SPRTs, both H1: 100,000 nodes [0, 5] on 2026-12-25, +25.7 +/- 12.3
      Elo in 1,840 games; 1,000,000 nodes [-5, 0] on 2026-12-26, +4.1 +/- 6.5
      in 5,476. Weakened play uses the numbers too. Record:
      [`testing/tune-1.md`](testing/tune-1.md).
- [x] Independent review of the code, before the last measurement
      (2026-12-26). It found nothing that changes play: only comments and
      documents that still described the search before the tuning.
- [x] The confirmation: the finished build (`dd49b4f`) against 0.5.0 at
      10+0.1. SPRT [0, 5]: H1 on 2026-12-26, 142 - 30 - 101 in 273 games,
      +151.5 +/- 33.8 Elo (run `6ae26632729b`), no crash and no loss on
      time. A test that stops as soon as it is sure tends to show more than
      the true gain, so the figure is a rough one.
- [x] Documentation pass, the merge, the report.

An item that ends H0 or undecided is reverted, and its line here says so.

## The website and the branding

Requested by the maintainer on 2026-12-23: a small static results site at
<https://vyvrael.nexxusdrako.au/>, and Vyvræl's branding under the Nexxus
Drako Multimedia design system, ahead of milestone 16. The plan was accepted
the same day. How it works is in [`website/README.md`](../website/README.md).

**Decisions (the maintainer, 2026-12-23):**

- An assets-only Cloudflare Worker, built by a standard-library Python
  generator from the result files in this repository. A source that is
  missing or has changed stops the build.
- **Lilith** is the engine's face in place of Nexxus Drako, as head and
  shoulders on maroon in a gold ring. She is from Team Vyktory, an expansion
  of the VTuber roster that is on hold.
- Where the design system and the older branding notes differ, the design
  system wins: gold is `#ffd900`, and the fractal is a texture, not the
  source of the palette.
- The fonts are served by the site itself. The site was planned with no
  analytics and no cookies; later the same day the maintainer decided to
  allow the two scripts that Cloudflare adds, Web Analytics and bot
  detection, which can set a cookie.
- The maintainer reviews and merges the branch, deploys, and changes DNS.

Chunk checklist (branch `tooling/website`):

- [x] The avatar and the brand guide
- [x] Reading the results, with tests of every failure
- [x] The pages, the crawlers' files and the headers, with tests
- [x] Wrangler's configuration and the deploy guide
- [x] The share image, once the maintainer has seen it
- [x] The other documents

## Decisions for milestones 4 to 6

Decided by the maintainer on 2026-11-20.

**Milestones are done in numerical order.** The search heuristics were
first recorded as "milestone 4b", which read as if it came before milestone
5; on 2026-11-20 it was renumbered to milestone 7. The milestones after it
therefore sit one higher than in the original brief: open data tooling is 8,
NNUE is 9 and tablebases are 10.

- **One ordering heuristic had to come early.** Approved by the maintainer
  on 2026-11-20. Quiescence search orders captures most valuable victim first
  in milestone 4, not milestone 7.
  Measured without it, one test position needed more than 20 million nodes
  where 3,067 suffice, so the search did not finish. Ordering captures does
  not change the value the search returns, only its cost, so there is
  nothing for SPRT to compare beyond "finishes" and "does not". Move
  ordering in the main search still waits for milestone 7.
- **Search is split in two so that heuristics can be proven.** The project
  rule is that a search change is accepted only if SPRT shows a gain, but
  SPRT needs the match script (before milestone 6), which needs UCI
  (milestone 5).
  So milestone 4 builds only the core that everything else depends on:
  negamax with alpha-beta, iterative deepening and quiescence search. UCI and
  the match script follow. Milestone 7 then adds move ordering (hash move,
  MVV-LVA, killers, history), the transposition table, null-move pruning and
  late move reductions, one feature per commit, each with a recorded SPRT
  result. The core has nothing to be compared against, so it is checked by
  correctness tests (mates found, known node counts at fixed depth).
- **`Evaluator` gets `Send + Sync` bounds** (done) as the first chunk of milestone 4,
  so the evaluator can be handed to the search thread. A later network
  evaluator must therefore keep any mutable per-search state outside the
  trait object.
- **Make/unmake or copy-make is chosen by measuring search** (done: the
  search uses copy-make). Milestone 4 started with make/unmake, measured both
  styles in the real search loop and kept the faster. Copy-make was 3 to 5%
  faster with identical node counts; the numbers are in TESTING.md.
- **KI-7 was fixed in milestone 5**, before the UCI loop, so the engine
  answers `isready` without a start-up delay.
- **Milestone 6 uses Cute Chess and Ordo** (the maintainer's choice, also
  2026-11-20). The full scope is under "Milestone 6: strength testing"
  above.

### Branding, required before rated play

Required by the maintainer (2026-11-20, amended the same day): Vyvræl gets
its branding before it plays rated games on Lichess or is entered in a
rating list. **Rated play is blocked until this is done.** The first alpha
release and the casual-only bot do not wait for it: they use what is already
decided (the name, the tagline and the avatar below).

Vyvræl is an **Australian** engine and is to be presented as one wherever a
country is asked for or shown: the Lichess bot profile's flag, rating lists
and engine directories that record a nationality, and the project's own
description.

What the branding has to cover is the maintainer's to decide. The list below
is a starting point, not a commitment:

- Name and spelling rules: `Vyvræl`, with `Vyvrael` only where ASCII is
  required, and how the name is written in prose and in file names.
- A logo or avatar (the dragon theme), in the sizes the places it appears
  need, with its licence stated.
- A one-line description and a short paragraph, used consistently in the
  README, the bot profile and any listing. The one line is decided
  (2026-11-20): "A dragon-flavoured UCI chess engine in Rust, built with AI
  and playing for the attack." It states a style goal, not a strength.
- The bot profile itself: name, flag, bio, links.
- What the engine says about itself over UCI (`id name`, `id author`).
- Credit and the 0rwx level X disclosure, which belongs wherever the engine
  is presented, not only in the README.

Assets offered by the maintainer for the branding (2026-11-20). Both are
Nexxus Drako Multimedia's own work, not third-party material:

- **The NXD fractal background** (`NXDFractal.svg`): a 500 by 500 low-poly
  field of triangles running from dark red (`#7f0000`) through orange to gold
  (`#f3c601`). It is a texture; the palette is the design system's (decided
  2026-12-23).
- **Renders of Nexxus Drako**, the dragon VTuber who owns Nexxus Drako
  Multimedia (red hair, red wings). The avatar shows the engine's maker as
  well as the engine. Among them are a square render already set on the fractal
  background and a round one with a gold ring on dark red, which are the
  shapes an avatar needs.

**Licence (decided by the maintainer, 2026-11-20): all rights reserved.** The
brand assets are not covered by the code's GPL-3.0-or-later. They live in
their own directory, `branding/`, with a notice saying so, and the README's
licence section makes clear that the GPL covers the code only.

**Avatar (decided by the maintainer, 2026-12-23): Lilith, head and shoulders
on maroon in a gold ring** (`branding/vyvrael-avatar.png`). It is the image
for the bot profile and wherever else one picture stands for the engine. It
replaces the square render of Nexxus Drako chosen on 2026-11-20.

The name's spelling, the one line, the short paragraph, the mark and the
colours are written down in [`branding/README.md`](../branding/README.md).
Still open from the list above: putting the new avatar and the links on the
bot's profile, which only the maintainer does.

Artwork and other brand assets follow the project's rules for third-party
material: nothing is used without a clear licence, and its source and licence
are recorded.

### Playing on Lichess with lichess-bot

Wanted by the maintainer (2026-11-20). Run Vyvræl as a Lichess bot account
through `lichess-bot`, the bridge program that connects a UCI engine to the
Lichess API.

What it needs:

- **A working UCI engine.** `lichess-bot` speaks UCI to the engine, so this
  cannot start before milestone 5.
- **`lichess-bot` itself**, installed and run by the maintainer as a separate
  program. Like Cute Chess and Ordo it is not vendored, not linked and not a
  Cargo dependency. Its pinned version and licence (AGPL-3.0) are recorded
  in [DEPENDENCIES.md](DEPENDENCIES.md).
- **A Lichess bot account and API token**, created and held by the
  maintainer. The token is a secret: it is never committed, never written
  into a tracked file and never handled by an AI agent. The repository
  carries no lichess-bot configuration and no token placeholder: the
  maintainer's `config.yml` is copied from lichess-bot's own
  `config.yml.default`, lives outside this repository, and is git-ignored
  here in case it ever lands in it.
- **Documentation:** [LICHESS.md](LICHESS.md) holds the policy, the
  maintainer's checklist and the anti-abuse rules.

Plan, as amended by the maintainer on 2026-11-20. It replaces the earlier
plan of a private test first and a public bot only after milestone 7:

- **After the maintainer tagged 0.1.0-alpha.1: a casual-only bot.** The
  maintainer upgraded the account `Vyvrael-Chess` to BOT and ran
  lichess-bot on the Linux machine, accepting casual challenges only.
  Casual games cost nobody rating points, and they show whether the engine
  plays complete games over the real protocol without losing on time,
  crashing or making illegal moves.
- **Rated play: not before 0.2.0 (milestone 7)**, which follows milestone
  6, **and not before the branding above is done**, so a bot that plays for
  rating has a measured strength and SPRT-accepted search. The maintainer
  decides when, and re-reads the Lichess Terms of Service and Bot API
  documentation first. **Decided on 2026-11-28:** the bot stays casual
  with 0.2.0. Rated play is taken up later, as a separate step, after
  the branding and the open choices below. **Decided on 2026-12-01:**
  rated games and matchmaking start with the 1.0.0 release and not
  before. Until then the bot accepts casual challenges only and sends
  none of its own.
- Before the upgrade nobody played a game on the account, because one game
  would have made the upgrade impossible.
- A bot that loses on time is worse than no bot: the option `Move Overhead`
  exists for this, and LICHESS.md gives a starting value.
- `UCI_LimitStrength` and `UCI_Elo` (above) let the bot offer weaker play
  now that they are calibrated (provisionally, on the ladder's scale); on a
  rated account that would have to be said in the profile.

What the bot has played with each build is recorded in
[lichess-history.md](lichess-history.md).

**KI-10 applies to the casual bot while it runs 0.2.0**: milestone 7
narrowed it, and the rest is fixed on `task/ki12-ki10`, for the next
release. Until then, in a position with very many captures, the engine
can overrun its time for the move ("The first depth" in
[UCI.md](UCI.md)); the mitigation is in [LICHESS.md](LICHESS.md), "Move
overhead".

Still open for the maintainer, before rated play and matchmaking start
with 1.0.0: the rest of the branding
(see above), which time controls and variants to accept, and whether to
accept challenges from humans, other bots or both.

## Milestones 11 to 16

Proposed by the agent on 2026-12-04 at the maintainer's request and
**accepted by the maintainer the same day**, all six, with the order
left to the agent and the open question of milestone 15 answered with
yes. They are in the build order of [AGENTS.md](../AGENTS.md). What is
written below is each milestone's scope; its chunk checklist is written
when it starts, as for every milestone. The rules that hold today hold
for all of them: one feature per commit, a search or evaluation change
only with its SPRT, the maintainer runs every match, and no gain is
claimed that was not measured. No Elo figure is given below for that
reason.

The order is the numerical one. Milestone 11 comes first because a net
changes what a node costs, so the search's constants, chosen for the
hand-crafted evaluation, are the cheapest gain once milestone 9 is
merged. Milestone 13 comes after 11 and 12 because games on several
threads take several cores each and so cost the most to test.
Chess960 and the `tune` tool keep their places as the maintainer's
choices of step 13 in "Order of work"; neither is renumbered here.

### 11. Search, second pass

Planned on 2026-12-23: see "Milestone 11: search, second pass". What
follows is the scope as accepted.

The heuristics that were left out of milestone 7 and the small search
items, and the constants of those that are in.

- A tuner for the search's constants (SPSA): the margins, reductions
  and depths of null move, late move reductions, reverse futility
  pruning, delta pruning and the aspiration window become options of a
  build made with a Cargo feature (`tune`), never of a release build.
  This is the `tune` tool of the [B] list, turned to the search first:
  with a net the hand-crafted terms matter less than they did. Fixed
  seeds, recorded parameters, a manifest; a tuned set is one commit
  with one SPRT.
- New heuristics, each its own commit and SPRT: late move pruning,
  futility pruning, pruning by static exchange evaluation, singular
  extensions, an "improving" flag for the margins, history in the
  reduction formula, continuation history again (see "Ideas for
  later"), correction history, mate distance pruning.
- The transposition table: entries in buckets with ageing, so that an
  old search's entries give way. Its SPRT is run at a small `Hash`
  too, where replacement matters.
- A rule for scaling, written into TESTING.md first: a change accepted
  at 10+0.1 that works by depth (extensions, reductions) is confirmed
  at a slower time control before it is merged.

Done when: every item is kept or reverted with its row in
`sprt-history.md`, the bench count is pinned anew, and the build is
measured against the one before the milestone.

### 12. Time management

Today a move's time is planned before the search and not changed by
what the search finds.

- A soft and a hard limit: the soft one ends deepening, the hard one
  stops a search in progress.
- The soft limit moved by the search: less time when the best move has
  been the same for several depths or takes most of the nodes, more
  when the score has just fallen.
- Tested by SPRT at two time controls, one with and one without an
  increment, with the time losses counted in both: KI-12 must not get
  worse, and stays an accepted limit unless the maintainer reopens it.
- Not a change to a fixed-depth or fixed-node search: the bench count
  stays.

### 13. Parallel search

`Threads` has had a minimum and a maximum of 1 since milestone 5.

- Lazy SMP: every thread searches the same position and they share the
  transposition table. Each helper has its own killers, history and
  accumulator stack.
- The shared table without `unsafe`: an entry as two atomic 64-bit
  words, the key stored combined with the data so that an entry torn
  by two writers is detected and ignored. Measured against the table
  as it is on one thread first; the bench count on one thread must not
  move.
- `Threads` from 1 to a maximum the maintainer sets; `nodes` and `nps`
  summed over the threads; `bench <depth> <threads>` already takes the
  count.
- Accepted by an SPRT of the build on several threads against itself
  on one, and by a table of speed against threads on both machines.
  Play on several threads is not reproducible, as TESTING.md says.
- The Lichess bot's `Threads` on the Linux machine is the
  maintainer's choice afterwards (LICHESS.md).

### 14. NNUE, second generation

The steps decision 4 of milestone 9 left for later, each with its own
SPRT against the net before it.

- 256 hidden units, then output buckets by material.
- Retraining on data made by the net itself, as a loop that is written
  down: datagen, records, training, SPRT, manifest.
- Datagen: openings from the opening EPDs of milestone 8 beside the
  random plies; games adjudicated by tablebases if milestone 10 is
  done.
- Hand-written AVX2 code for the accumulator and the output layer in
  the `avx2` and `pext` builds, only if `bench` shows a gain over the
  auto-vectorised code, with every `unsafe` commented and the plain
  build kept as the reference in the tests.
- King buckets or horizontal mirroring last, as the largest change to
  the file format (a new format version in NNUE.md).

### 15. Style: measuring "playing for the attack"

The tagline states a style goal, and nothing measures it. A change of
style that neither gains nor loses Elo has no way in under today's
rule.

- A style report in `vyvrael-data`, from PGN files alone: decisive
  games, game length, sacrifices (material given up that the search
  judged sound), captures and checks near the enemy king, pawn storms,
  draws by repetition from a better position. Run on the ladder's
  games it also places Vyvræl beside the other engines.
- **Decided by the maintainer on 2026-12-04:** a change may be
  accepted when it moves the report in the wanted direction and an
  SPRT with non-regression bounds shows no loss. It is a rule of
  [AGENTS.md](../AGENTS.md). What is still to be written, in
  TESTING.md and before the first such change: which figures of the
  report count and by how much they must move, on how many games, and
  the bounds of the SPRT. The maintainer confirms those.
- Candidates under that rule: a `Contempt`-like preference
  against draws, training data chosen or weighted for attacking games,
  the result's weight in the training target.

### 16. The road to 1.0.0

What 1.0.0 needs is the maintainer's call ("Releases"); this collects
what the roadmap already ties to it and what a first stable release
usually has.

- The branding finished and the maintainer's open choices made
  ("Branding, required before rated play", "Playing on Lichess with
  lichess-bot").
- KI-14: strengths between the top of `UCI_Elo` and full strength, by
  the ordinary search with a depth or node cap, calibrated like the
  others.
- `MultiPV` for analysis in a GUI, and the other features that "Ideas
  for later" places here: `info currmove`, `currmovenumber` and
  `go perft`, the fitted `UCI_ShowWDL` model, a second and slower time
  control for the rating, and builds for 64-bit ARM.
- A soak test at three time controls on both machines, and the
  rating and the calibration measured for the release build.
- Submission to rating lists, if the maintainer wants it.
- A statement of what is stable from 1.0.0 on: the UCI options' names,
  the net file format's version, the command-line tools' arguments.

## Ideas for later

Not commitments; candidates to evaluate (each needs SPRT evidence):

- Aggression tuning: king-safety and king-attack terms, mobility, initiative.
- Search: singular extensions, futility pruning, SEE-based pruning,
  continuation history (aspiration windows, principal variation search
  and reverse futility pruning are in the search since milestone 7 and
  the small search items). Continuation history was tried in the small
  search items (item 16, 2026-11-30): +3.9 +/- 3.4 Elo at 100,000 nodes
  a move, undecided after 30,000 games, and 13 to 15% more bench time,
  so it was reverted. The second try, in milestone 11, passed.
- Lazy SMP for `Threads > 1`.
- Time management tuned by self-play.
- Chess960 (Fischer random) support.
- Larger or bucketed NNUE architectures; training-data selection favouring
  attacking play.
- Opening book support for match play.
- Ladder Baseline 3: the round robin run again with Vyvræl builds in it.
  **Run on 2026-11-28:**
  [`testing/ladder-Baseline-3.md`](testing/ladder-Baseline-3.md). What
  was planned, kept as the record:
  (Ladder Baseline 2, run on 2026-11-21, has none.) It is run once
  milestone 7 is done and 0.2.0 is ready, not before (the maintainer,
  2026-11-22). Vyvræl 0.1.0 and 0.2.0 go in, beside 0.1.0-alpha.1 and
  0.1.0-alpha.2. Without
  Arasan 26.1-1800, retired from the installer on 2026-11-22; Ladder
  Baseline 2's record keeps it. With eleven new engines, in the installer
  since 2026-11-22 (`NEW_IN_BASELINE_3` in `scripts/ladder_engines.py`):
  Blunder 4.0.0, 5.0.0, 7.1.0 and 7.6.0, MinimalChess 0.4.1, 0.5 and 0.6,
  Velvet 1.0.0, Inanis 1.0.1, and Tantabus 1.0.2 and 2.0.0. Of them only Inanis has a move-overhead
  option, so the others play with their own margin; the run's notes must
  say so. The run is `match.ps1 roundrobin` (or `match.sh roundrobin`)
  with the installer's engine list and `-Build` for the four Vyvræl builds,
  on the Windows workstation, where every engine of the list installs (see
  "Round robin" in TESTING.md).
- Submitting Vyvræl to rating lists. Blocked on the branding, like rated
  play.
- Non-regression SPRT bounds for pure refactorings and speed work, beside
  the bounds for a gain, written up in `docs/TESTING.md`. (It already gives
  example bounds for "no loss"; what is missing is the rule for when they
  apply.)

Taken up by "Milestones 11 to 16" (2026-12-04): the search ideas
(milestone 11), time management (12), Lazy SMP (13), larger or bucketed
nets (14), training data favouring attacking play (15) and the rating
lists (16). Still open above: aggression tuning (with the `tune` tool),
Chess960 (asked about first), an opening book for match play, and the
rule for non-regression bounds, which milestone 15's rule needs too.

Added on 2026-12-04 with "Milestones 11 to 16", smaller than a
milestone, and **accepted by the maintainer the same day**, all ten.
Where each is done is in the table after the list:

- `MultiPV`: the best N root moves, each with its line, for analysis.
  A protocol feature: with the default of 1 the bench count stays.
- `info currmove` and `currmovenumber` at the root in long searches,
  and `go perft <depth>` in UCI mode beside the `perft` command.
- The win, draw and loss figures of `UCI_ShowWDL` fitted to the
  engine's own games at the release's time control, with the fit and
  its data recorded like a calibration.
- A summary of the Lichess bot's games from the PGN the maintainer
  exports (results by time control and opponent, time losses, book
  exits), as a `vyvrael-data` command for
  [lichess-history.md](lichess-history.md). It reads a file only: the
  rule against touching Lichess stands.
- Chess960 challenges for the bot, once Chess960 exists.
- Fuzzing by coverage of the FEN, PGN, EPD and net file readers. The
  usual tool needs a nightly toolchain and a dependency, so it would
  live outside the workspace and is asked about first.
- Builds for 64-bit ARM (Linux, perhaps macOS), with NEON code only
  if milestone 14's SIMD work is done. What the hosted runners offer,
  and at what cost, is to be checked before it is proposed in earnest.
- A queue for SPRTs, so that several tests run one after another
  overnight from one command instead of one start each. The maintainer
  still starts it; it is a script over `match.ps1` and `match.sh`, not
  a test framework.
- A second, slower time control for confirming a release's rating,
  beside 10+0.1.
- Datagen writing the trainer's records directly, without the text
  file between, once the text format has served its purpose of being
  readable while the pipeline was new.

| Feature | Where | Still needed first |
| --- | --- | --- |
| A queue for SPRTs | `tooling/sprt-queue`, before milestone 11, which runs the most tests | done on 2026-12-23: `scripts/sprt_queue.py` (TESTING.md, "A queue of SPRTs") |
| A summary of the bot's games | `tooling/bot-summary`, any time after milestone 9 | a PGN export from the maintainer to build it against |
| Coverage fuzzing of the readers | `tooling/fuzzing`, before milestone 16 | the tool's licence checked and recorded (the dependency rule), and the maintainer's yes to that tool by name |
| Datagen writing records directly | milestone 14, with its datagen work | nothing |
| `MultiPV` | milestone 16 | nothing |
| `info currmove`, `currmovenumber`, `go perft` | milestone 16 | nothing |
| The fitted `UCI_ShowWDL` model | milestone 16, with the release's calibration | games played by the maintainer |
| A second, slower time control | milestone 16, for the rating of 1.0.0; milestone 11's scaling rule may use the same one | the time control chosen by the maintainer |
| Builds for 64-bit ARM | milestone 16 | what the hosted runners offer and cost, checked and reported; the workflow is the maintainer's to change |
| Chess960 challenges for the bot | after Chess960, which is still asked about first | Chess960 itself |

Still not scheduled, as decided: an in-engine book reader (only if the
maintainer asks), a `Skill Level` option (strength is limited through
`UCI_LimitStrength` and `UCI_Elo` only) and an AVX-512 build.
