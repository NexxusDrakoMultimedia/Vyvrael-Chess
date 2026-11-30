# Bench history

One row per measured build: the node count of `vyvrael bench`, its speed,
and the speed of perft. The node count is a fingerprint of what the search
does and must be the same on every run of a build; a change of it is a
search change. Speeds are for comparing builds measured the same way on the
same machine, nothing else. See "Bench" in [TESTING.md](../TESTING.md).

**From queued task 2 on** (2026-11-29), every timed row follows this
method, so that a speed change can be told from noise. Most earlier rows
are single runs of a bench that took a few milliseconds, which is noise.

- **One kind of build per comparison:** plain, `avx2` (`-C
  target-cpu=x86-64-v3`) or `pext` (`avx2` with the feature `pext`), all
  from the same toolchain (on the Windows workstation the GNU target,
  `x86_64-pc-windows-gnu`; the release workflow builds with MSVC). The row
  names the kind and the `rustc` version.
- **An idle machine:** no match and no build running (`tasklist` shows no
  `cutechess-cli` on the Windows workstation; on the Linux machine, no
  game of the bot in progress).
- **Long enough to time:** a run of a second or more. A shorter workload
  is given a larger depth until it takes that long.
- **Five runs,** reported as the median, with the slowest and fastest in
  the notes. The node count must be the same in all five.

How each row before that was measured, unless its notes say otherwise:

- **Machine:** the Windows workstation (Windows 11, Ryzen 7 5700X), idle (no
  match or build running), as the maintainer confirmed for each row.
- **Build:** `cargo build --release` with the profile in `Cargo.toml`
  (`lto = true`, one codegen unit, `panic = "abort"`), no `target-cpu`
  setting: a plain x86-64 build.
- **Bench:** `vyvrael bench` (seven positions, depth 4), run five times; the
  median speed is given. The node count was the same in all five runs.
- **Perft:** `vyvrael perft 6` from the start position (119,060,324 nodes),
  run three times; the median is given.

| Date | Commit | Change | Bench nodes | Bench speed (nodes/s) | Perft 6 speed (nodes/s) | Notes |
| --- | --- | --- | --: | --: | --: | --- |
| 2026-11-22 | `f99cf07` | `bench` added (queued task 1) | 16,611,416 | 2,604,889 | 26,942,137 (4,419 ms) | First row. rustc 1.100.0. Before milestone 7: no move ordering in the main search and no transposition table. |
| 2026-11-27 | `db4342c` | The main search tries captures first (MVV-LVA with promotions; milestone 7, item 1) | 459,926 | 2,662,793 | not measured again (move generation is unchanged) | Search change: every pinned score and line is unchanged, only the counts fall. Speed is the median of three runs, not idle-checked, and of little meaning now that the bench takes 0.17 s. Kiwipete at depth 3: 46,307 nodes, from 4,513,442. |
| 2026-11-27 | `573363b` | The transposition table, with its cutoffs in the main search (milestone 7, item 2a) | 394,939 | 3,446,383 | not measured again | Search change. Each bench position gets a new 16 MiB table. Start position at depth 6: 1,297,093 nodes, from 2,403,736. One run of the plain build; the bench is too short for its speed to mean much. |
| 2026-11-27 | `7c396b9` | The table's move tried first, at the root too (milestone 7, item 2b) | 206,097 | 3,317,093 | not measured again | Search change. Start position at depth 6: 235,247 nodes, from 1,297,093; the first move gives 50.5% of the main search's cutoffs there, from 30.9%. |
| 2026-11-27 | `8b4967f` | Captures that lose material by static exchange evaluation: last in the main search, left out of quiescence (milestone 7, item 3) | 77,407 | 2,946,761 | not measured again | Search change. Every pinned score and line is unchanged. Start position at depth 6: 176,611 nodes, from 235,247; the first move gives 55.8% of the main search's cutoffs there, from 50.5%. One run; the bench is now far too short to time. |
| 2026-11-28 | `6a415b2` | Killer moves: two per ply, tried after the captures that do not lose material (milestone 7, item 6) | 61,760 | 3,572,089 | not measured again | Search change. Every pinned score is unchanged; one pinned line is another of the same value. Start position at depth 6: 58,264 nodes, from 176,611; the first move gives 96.0% of the main search's cutoffs there, from 55.8%. One run; the bench is far too short to time. |
| 2026-11-28 | `33056b1` | Null-move pruning: from depth 3, reduction 2 + depth / 4, verified with one piece left (milestone 7, item 9) | 51,272 | 3,768,919 | not measured again | Search change, and the first that is not exact: scores can change, though no pinned score or line does. It starts at depth 3, so the default bench shows little of it: `bench 6` counts 423,014 nodes, from 943,287, and `bench 7` 1,026,110, from 4,598,039. Start position at depth 6: 22,066 nodes, from 58,264. One run; the bench is far too short to time. |
| 2026-11-28 | `ca0a908` | Late move reductions: quiet moves from the fourth on, from depth 3, by `0.75 + ln(depth) * ln(move) / 2.25` plies (milestone 7, item 10) | 41,161 | 3,340,285 | not measured again | Search change, not exact: one pinned score changes (queen against two pawns at depth 4, +689 from +683). The effect grows with depth: `bench 6` counts 200,115 nodes, from 423,014, and `bench 8` 689,789, from 3,030,504. Start position at depth 10: 210,921 nodes, from 1,450,092. One run; the bench is far too short to time. |
| 2026-11-28 | `71db5ab` | Reverse futility pruning: up to depth 6, margin 100 a ply (milestone 7, item 13) | 28,175 | 3,141,200 | not measured again | Search change, not exact; no pinned score or line changes. `bench 6` counts 126,942 nodes, from 200,115, and `bench 8` 406,666, from 689,789. Start position at depth 10: 191,706 nodes, from 210,921 (little, since neither side is ahead there). One run; the bench is far too short to time. |
| 2026-11-28 | `d36ea97` | The verification of a null move searches real moves: no reverse futility pruning at the verified position, and at least one ply | 28,175 | 3,310,888 | not measured again | Search change in endgames with one piece left only, so the default bench is unchanged; `bench 6` counts 126,953 nodes, from 126,942, and `bench 8` 406,707, from 406,666. One pinned count changes (the rook endgame: 2,844 from 2,559), no score or line. Tested together with reverse futility pruning, in that item's SPRT. |
| 2026-11-29 | `8091e2b` | The bench widened to forty positions at depth 9 (queued task 2); the seven old positions kept as the quick bench | 9,129,069 | 3,154,872 | not measured again | A new workload, not a search change: the quick bench still counts 28,175. Plain build, GNU toolchain, rustc 1.100.0, one run of about 2.9 s; the baseline of task 2, timed by the method above, follows in its own row. |
| 2026-11-29 | `8091e2b` | The baseline of queued task 2, by the method above | 9,129,069 | 3,321,445 | 29,683,188 (4,011 ms) | Plain build, GNU toolchain, rustc 1.100.0; no match running (`tasklist`). Bench slowest 3,206,133, fastest 3,369,186. Perft on all the reference positions below. |
| 2026-11-29 | `8091e2b` | The same, `avx2` build | 9,129,069 | 3,486,136 | 30,174,951 (3,945 ms) | `-C target-cpu=x86-64-v3`, GNU toolchain. Bench slowest 3,420,713, fastest 3,538,635: 5% faster than plain. |
| 2026-11-29 | `8091e2b` | The same, `pext` build | 9,129,069 | 3,553,376 | 28,515,313 (4,175 ms) | `avx2` with the feature `pext`, GNU toolchain. Bench slowest 3,505,688, fastest 3,594,852: 7% faster than plain, 2% faster than `avx2`. |
| 2026-11-29 | `a2ca075` | The baseline of queued task 2 on the Linux machine (Ubuntu, Core i7-6700T), plain build | 9,129,069 | 1,752,964 | 16,152,533 (7,371 ms) | Same engine code as `8091e2b`. rustc 1.100.0, `x86_64-unknown-linux-gnu`; lichess-bot running but idle throughout. Bench slowest 1,736,951, fastest 1,756,348. About half the speed of the Windows workstation, as expected from a 2.8 GHz low-power chip. |
| 2026-11-29 | `a2ca075` | The same, `avx2` build, Linux machine | 9,129,069 | 1,795,592 | 16,844,981 (7,068 ms) | Bench slowest 1,780,194, fastest 1,814,128: 2% faster than plain. |
| 2026-11-29 | `a2ca075` | The same, `pext` build, Linux machine | 9,129,069 | 1,812,872 | 17,285,181 (6,888 ms) | Bench slowest 1,809,890, fastest 1,814,833: 3% faster than plain, 1% faster than `avx2`. PEXT is fast on this Intel chip, so `pext` is the best build on both machines. |
| 2026-11-29 | `e4aadc5` | Quiescence out of check sorts only the captures and queen promotions it tries (queued task 2, item 6) | 9,129,069 | 3,992,071 | not measured again (move generation is unchanged) | Pure speed: the same nodes in the bench, the quick bench and every pinned test. Plain build, GNU toolchain, Windows workstation, five runs alternating with the build before (`f190b5c`, the same engine code as `8091e2b`): 3,455,689 before (3,112,734 to 3,471,661), 3,992,071 after (3,602,133 to 4,025,247), 15.5% faster. |
| 2026-11-29 | `051e38f` | The main search tries the table's move before it generates the other moves (queued task 2, item 7) | 9,129,069 | 3,891,269 | not measured again (move generation is unchanged) | Pure speed, kept as groundwork for a staged move picker: the same nodes in the bench, the quick bench and every pinned test. Plain build, GNU toolchain, Windows workstation, five runs alternating with `e4aadc5`: 3,885,840 before (3,811,796 to 3,889,517), 3,891,269 after (3,868,826 to 3,905,204), no measurable gain. Only about 11% of main-search nodes have a table move to try, and at about 9% it cuts off before the other moves are generated (counted with a temporary counter, not committed). |
| 2026-11-29 | `ece3dd9` | A staged move picker: the captures and promotions sorted, and the killers tried, before the quiet moves are generated (queued task 2, item 7b) | 9,129,069 | 4,007,517 | 29,757,642 (4,001 ms) | Pure speed: the same nodes in the bench, the quick bench and every pinned test. Plain build, GNU toolchain, Windows workstation, five runs alternating with `3d1d8f4`, twice: 3,792,638 before (3,787,444 to 3,846,743) against 3,915,581 after (3,815,545 to 4,019,001), +3.2%; then 3,790,364 (3,712,053 to 3,816,839) against 4,007,517 (3,986,173 to 4,034,377), +5.7%, the second with the spreads apart. Perft now goes through the split generator: start position at depth 6, five runs alternating, make/unmake 4,155 ms before and 4,001 ms after; copy-make, seven runs, 3,909 ms against 3,952 ms; Kiwipete at depth 5 with copy-make, 6,255 ms against 6,295 ms. The machine's spread is as large as those differences: no change. |
| 2026-11-29 | `12ef4a8` | Quiescence out of check generates only the captures and promotions, unless the stalemate test generated every move (queued task 2, item 7c) | 9,129,069 | 4,411,595 | not measured again (move generation is unchanged) | Pure speed: the same nodes in the bench, the quick bench and every pinned test. Plain build, GNU toolchain, Windows workstation, five runs alternating with `ece3dd9`, twice: 3,961,600 before (3,852,967 to 4,005,012) against 4,417,393 after (4,336,497 to 4,489,150), +11.5%; then 3,917,412 (3,911,343 to 3,985,588) against 4,411,595 (4,276,913 to 4,483,838), +12.6%. |
| 2026-11-29 | `12ef4a8` | Items 6 to 7c together, on the Linux machine, plain build | 9,129,069 | 2,230,993 | not measured again | rustc 1.100.0, `x86_64-unknown-linux-gnu`; lichess-bot running but idle. Five runs, 2,222,506 to 2,236,465: 27% faster than the baseline on this machine (1,752,964 at `a2ca075`), where the Windows workstation gained about 33%. Not alternated with the baseline, which was measured earlier the same day. |
| 2026-11-29 | `47006bb` | Quiescence hands out its moves one at a time with `QuiescencePicker`, without a sort buffer or a sorted copy (queued task 2, item 8) | 9,129,069 | 5,116,964 | not measured again (move generation is unchanged) | Pure speed: the same nodes in the bench, the quick bench and every pinned test. Plain build, GNU toolchain, Windows workstation, idle (the maintainer confirmed), five runs alternating with `a300359`, twice: 4,748,125 before (4,675,954 to 4,805,601) against 5,107,294 after (5,070,613 to 5,169,807), +7.6%; then 4,755,770 (4,720,347 to 4,839,936) against 5,116,964 (5,064,385 to 5,193,405), +7.6%. The build before runs about 8% faster here than in item 7c's row, which was timed with other programs running: compare only speeds measured side by side. An earlier pair of runs with other programs open gave +9.2% and +9.3%. |
| 2026-11-29 | not committed | The evaluation in one pass (queued task 2, item 11): measured and dropped | 9,129,069 | (see notes) | not measured | Two versions, both giving the same scores (tested against the three separate functions in over 5,000 positions), timed five runs alternating with `47006bb`, twice. A pass over each of the twelve sets of pieces: 5,064,507 against 4,911,652 (-3.0%), then 5,206,871 against 5,127,787 (-1.5%). One walk over the occupied squares with no counting: 5,005,387 against 5,065,312 (+1.2%), then 5,040,265 against 5,017,969 (-0.4%). Within the spread, which was wide (a run of the build before fell to 4,452,280). Neither kept; see the roadmap, item 11. |
| 2026-11-29 | `135028c` | Reverse futility pruning and the null move share one static evaluation (queued task 2, item 12) | 9,129,069 | 5,208,250 | not measured again (move generation is unchanged) | Pure speed: the same nodes in the bench, the quick bench and every pinned test. Plain build, GNU toolchain, Windows workstation, idle, five runs alternating with `1b3534c`, twice: 5,137,229 before (5,030,023 to 5,189,469) against 5,188,197 after (5,071,389 to 5,252,653), +1.0%; then 5,161,400 (5,142,298 to 5,190,289) against 5,208,250 (5,174,487 to 5,225,453), +0.9%. Small, at the edge of the method: the two rounds agree, but the spreads touch. Kept on the maintainer's decision. |
| 2026-11-29 | not committed | The attack test for one side, stopping at the first attacker (queued task 2, item 9): measured and dropped | 9,129,069 | (see notes) | not measured | Same answers, tested against the full attacker set. Five runs alternating with `135028c`, twice: 5,185,632 against 5,164,988 (-0.4%), then 5,200,084 against 5,192,627 (-0.1%). Within the spread; not kept. See the roadmap, item 9. |
| 2026-11-29 | not committed | "In check" worked out once per node (queued task 2, item 10): measured and dropped | 9,129,069 | (see notes) | not measured | Five runs alternating with `1ea25a0`, twice: 5,212,668 against 5,163,833 (-0.9%), then 5,185,481 against 5,081,541 (-2.0%). See the roadmap, item 10. |
| 2026-11-29 | `9087760` | The position keeps the en passant file its hash includes (queued task 2, item 13) | 9,129,069 | 5,174,496 | 33,219,956 (3,584 ms) | Pure speed: the same nodes in the bench, the quick bench, perft and every pinned test. Bench, five runs alternating `1ea25a0` with item 10 (measured the same day and dropped, never committed) against the same build with this item added, twice: 5,150,449 against 5,067,563 (-1.6%), then 5,169,044 against 5,174,496 (+0.1%): unchanged within the spread. Perft, five runs alternating, in the perft table below: 6 to 9% faster. |
| 2026-11-30 | `38ff0d6` | Delta pruning in quiescence, margin 200, captures that give check exempt (small search items, item 4) | 8,655,084 | 5,292,572 | not measured again (move generation is unchanged) | Search change, SPRT [0, 5] at 100,000 nodes a move: H1 accepted (run `07c6ded6c01f`). The quick bench counts 24,588, from 28,175; six pinned counts fall, every pinned score and line unchanged. Bench, five runs alternating with a plain build of `99f99ad`, twice: 5,292,572 against 5,516,227 nodes/s (-4.1%), then 5,295,102 against 5,512,245 (-3.9%); the whole bench takes 1.635 s against 1.655 (-1.2%). A pruned capture is still made, to test its legality and whether it gives check, but is not counted as a node, so the speed per node falls while the time falls less than the nodes. |
| 2026-11-30 | `ce730bf` | Principal variation search, at the root too, not at depth 1 (small search items, item 8) | 7,181,839 | 5,213,272 | not measured again (move generation is unchanged) | Search change, SPRT [0, 5] at 100,000 nodes a move: H1 accepted (run `eb97eeefa678`). The quick bench counts 20,772, from 24,588; five pinned counts change, two of them upwards, every pinned score and line unchanged. Bench, five runs alternating with a plain build of `38ff0d6`, twice: 5,171,475 against 5,076,284 nodes/s (+1.9%), then 5,213,272 against 5,073,683 (+2.8%); the whole bench takes 1.389 s against 1.705 (-18.5%), then 1.378 against 1.706 (-19.2%). |
| 2026-11-30 | `7008257` | Aspiration windows at the root, from depth 4, 25 on each side, widened twice as far each time (small search items, item 11) | 7,188,500 | 5,163,346 | not measured again (move generation is unchanged) | Search change, SPRT [0, 5] at 100,000 nodes a move: H1 accepted (run `d5d6b432f58d`). The quick bench counts 20,699, from 20,772; three pinned counts change, the start position's upwards, every pinned score and line unchanged. Bench, five runs alternating with a plain build of `ce730bf` (the code of `0e215d9`), twice: 5,163,346 against 5,249,927 nodes/s (-1.6%), then 5,092,255 against 5,066,061 (+0.5%); the whole bench takes 1.392 s against 1.368 (+1.8%), then 1.412 against 1.418 (-0.4%): the same within the spread. |
| 2026-11-30 | `beea05e` | The history heuristic: quiet moves that are not killers by their history (small search items, item 7, from `db0d976`) | 6,413,409 | 4,929,087 | not measured again (move generation is unchanged) | Search change, SPRT [0, 5] at 100,000 nodes a move: H1 accepted (run `ec9d077023ec`). The quick bench counts 20,290, from 20,699; four pinned counts fall, and the queen against two pawns is worth +683 by `e1d2 e8e7 e2e4 e7e6`, from +689 (the score and line it had before late move reductions). Bench, five runs alternating with a plain build of `7008257`, twice: 4,892,337 against 5,209,680 nodes/s (-6.1%), then 4,929,087 against 5,132,965 (-4.0%); the whole bench takes 1.311 s against 1.380 (-5.0%), then 1.301 against 1.400 (-7.1%). |
| 2026-11-30 | `5cbb744` | Countermoves: the quiet move that last refuted the move that led here, tried after the killers (small search items, item 15) | 6,752,603 | 4,644,692 | not measured again (move generation is unchanged) | Search change, SPRT [0, 5] at 100,000 nodes a move: H0 accepted (run `263a261f3693`), reverted in `10073ab`, which brings the bench back to 6,413,409 nodes and the quick bench to 20,290. The bench counted 5.3% more nodes; the quick bench 20,198, from 20,290; every pinned search unchanged. Bench, five runs alternating with a plain build of `beea05e`, twice, with a wider spread than usual: 4,644,692 against 4,398,737 nodes/s (+5.6%), then 4,637,727 against 4,665,153 (-0.6%); the whole bench takes 1.454 s against 1.458 (-0.3%), then 1.456 against 1.375 (+5.9%). |

## Perft on the reference positions

The speed of move generation with make/unmake (`perft`) and with
copy-make (`perft --copy-make`, what the search does), by the method
above: five runs, the median, and the slowest and fastest. Each depth is
chosen to take a second or more, except position 4, where depth 6 would
take half a minute.

| Date | Commit | Build | Position, depth | Nodes | Make/unmake (nodes/s) | Copy-make (nodes/s) |
| --- | --- | --- | --- | --: | --: | --: |
| 2026-11-29 | `8091e2b` | plain, GNU | Start position, 6 | 119,060,324 | 29,683,188 (29,090,527 to 30,164,574) | 30,847,048 (30,102,725 to 30,888,819) |
| 2026-11-29 | `8091e2b` | plain, GNU | Kiwipete, 5 | 193,690,690 | 30,998,413 (30,726,483 to 31,064,813) | 29,993,971 (28,705,499 to 30,390,337) |
| 2026-11-29 | `8091e2b` | plain, GNU | Position 3, 7 | 178,633,661 | 27,068,655 (26,761,379 to 27,553,636) | 26,296,418 (23,438,210 to 27,685,628) |
| 2026-11-29 | `8091e2b` | plain, GNU | Position 4, 5 (about 0.5 s) | 15,833,292 | 29,346,382 (29,198,019 to 29,617,951) | 29,849,676 (29,151,486 to 30,157,060) |
| 2026-11-29 | `8091e2b` | plain, GNU | Position 5, 5 | 89,941,194 | 29,684,987 (29,572,787 to 29,855,674) | 30,808,131 (29,936,918 to 31,154,820) |
| 2026-11-29 | `8091e2b` | `avx2`, GNU | Start position, 6 | 119,060,324 | 30,174,951 (30,070,984 to 30,904,778) | 32,601,396 (31,549,959 to 33,240,198) |
| 2026-11-29 | `8091e2b` | `avx2`, GNU | Kiwipete, 5 | 193,690,690 | 30,508,692 (29,628,832 to 30,904,132) | 35,079,628 (34,618,648 to 36,215,871) |
| 2026-11-29 | `8091e2b` | `avx2`, GNU | Position 3, 7 | 178,633,661 | 27,211,290 (26,226,142 to 27,441,947) | 30,120,488 (27,037,769 to 31,260,763) |
| 2026-11-29 | `8091e2b` | `avx2`, GNU | Position 4, 5 (about 0.5 s) | 15,833,292 | 27,887,430 (27,493,857 to 29,241,444) | 33,369,763 (33,045,458 to 33,951,834) |
| 2026-11-29 | `8091e2b` | `avx2`, GNU | Position 5, 5 | 89,941,194 | 29,301,703 (28,787,038 to 29,752,241) | 34,339,367 (28,485,940 to 34,491,831) |
| 2026-11-29 | `8091e2b` | `pext`, GNU | Start position, 6 | 119,060,324 | 28,515,313 (28,029,269 to 29,751,452) | 33,811,301 (33,665,147 to 34,050,260) |
| 2026-11-29 | `8091e2b` | `pext`, GNU | Kiwipete, 5 | 193,690,690 | 30,395,512 (29,551,848 to 30,951,059) | 33,376,020 (32,627,638 to 34,423,730) |
| 2026-11-29 | `8091e2b` | `pext`, GNU | Position 3, 7 | 178,633,661 | 25,022,940 (24,632,946 to 25,889,630) | 30,307,932 (29,683,938 to 30,502,063) |
| 2026-11-29 | `8091e2b` | `pext`, GNU | Position 4, 5 (about 0.5 s) | 15,833,292 | 27,746,478 (26,963,690 to 28,321,538) | 33,579,771 (32,204,187 to 34,344,582) |
| 2026-11-29 | `8091e2b` | `pext`, GNU | Position 5, 5 | 89,941,194 | 28,506,163 (27,386,476 to 28,891,389) | 32,371,575 (28,486,716 to 33,450,367) |
| 2026-11-29 | `a2ca075` | plain, Linux | Start position, 6 | 119,060,324 | 16,152,533 (16,009,187 to 16,249,532) | 19,135,378 (19,077,123 to 19,274,781) |
| 2026-11-29 | `a2ca075` | plain, Linux | Kiwipete, 5 | 193,690,690 | 17,284,552 (17,044,235 to 17,413,530) | 20,211,905 (19,869,788 to 20,279,624) |
| 2026-11-29 | `a2ca075` | plain, Linux | Position 3, 7 | 178,633,661 | 15,396,799 (15,330,730 to 15,463,440) | 17,470,285 (16,612,449 to 17,501,093) |
| 2026-11-29 | `a2ca075` | plain, Linux | Position 4, 5 (about 1 s) | 15,833,292 | 16,107,113 (15,785,934 to 16,156,420) | 18,849,157 (18,715,475 to 18,871,623) |
| 2026-11-29 | `a2ca075` | plain, Linux | Position 5, 5 | 89,941,194 | 16,418,619 (16,261,290 to 16,430,616) | 19,067,457 (19,007,015 to 19,164,968) |
| 2026-11-29 | `a2ca075` | `avx2`, Linux | Start position, 6 | 119,060,324 | 16,844,981 (16,603,029 to 16,880,806) | 21,207,753 (21,083,819 to 21,336,976) |
| 2026-11-29 | `a2ca075` | `avx2`, Linux | Kiwipete, 5 | 193,690,690 | 17,959,267 (17,878,040 to 18,026,123) | 21,967,868 (21,540,335 to 22,108,286) |
| 2026-11-29 | `a2ca075` | `avx2`, Linux | Position 3, 7 | 178,633,661 | 16,049,745 (16,019,519 to 16,056,958) | 19,068,495 (18,967,261 to 19,152,317) |
| 2026-11-29 | `a2ca075` | `avx2`, Linux | Position 4, 5 (about 1 s) | 15,833,292 | 16,772,555 (16,719,421 to 16,808,166) | 20,456,450 (20,195,526 to 20,589,456) |
| 2026-11-29 | `a2ca075` | `avx2`, Linux | Position 5, 5 | 89,941,194 | 17,089,340 (17,044,001 to 17,112,099) | 20,950,662 (20,839,016 to 20,989,777) |
| 2026-11-29 | `a2ca075` | `pext`, Linux | Start position, 6 | 119,060,324 | 17,285,181 (17,242,625 to 17,297,737) | 21,789,957 (21,514,334 to 21,849,940) |
| 2026-11-29 | `a2ca075` | `pext`, Linux | Kiwipete, 5 | 193,690,690 | 18,265,814 (18,253,764 to 18,274,431) | 22,454,288 (22,420,499 to 22,524,792) |
| 2026-11-29 | `a2ca075` | `pext`, Linux | Position 3, 7 | 178,633,661 | 16,388,409 (16,279,382 to 16,404,965) | 19,450,529 (19,345,209 to 19,495,107) |
| 2026-11-29 | `a2ca075` | `pext`, Linux | Position 4, 5 (about 1 s) | 15,833,292 | 17,043,371 (16,684,185 to 17,080,142) | 20,999,061 (20,915,841 to 21,082,945) |
| 2026-11-29 | `a2ca075` | `pext`, Linux | Position 5, 5 | 89,941,194 | 17,366,517 (17,269,815 to 17,403,482) | 21,358,631 (21,343,425 to 21,475,930) |
| 2026-11-29 | `9087760` | plain, GNU, before (`1ea25a0` with the uncommitted item 10) | Start position, 6 | 119,060,324 | 31,021,450 (30,364,786 to 31,464,145) | 31,919,658 (31,834,311 to 32,388,554) |
| 2026-11-29 | `9087760` | plain, GNU, after (the same with item 13 added) | Start position, 6 | 119,060,324 | 33,219,956 (32,187,165 to 33,575,951) | 34,925,293 (34,380,688 to 35,245,803) |
| 2026-11-29 | `9087760` | plain, GNU, before (`1ea25a0` with the uncommitted item 10) | Kiwipete, 5 | 193,690,690 | 31,638,466 (28,462,996 to 32,083,931) | 32,817,806 (32,640,831 to 32,968,628) |
| 2026-11-29 | `9087760` | plain, GNU, after (the same with item 13 added) | Kiwipete, 5 | 193,690,690 | 33,586,040 (32,052,075 to 33,797,014) | 35,031,776 (34,624,721 to 35,513,511) |

On the Windows workstation's plain build copy-make is as fast as
make/unmake, within the spread. With `avx2` and `pext`, copy-make, the
search's path, is 8 to 21% faster than make/unmake there, and
make/unmake no faster than on the plain build. On the Linux machine
copy-make is faster on every build: by 13 to 18% on the plain build and
19 to 26% on `avx2` and `pext`. The bench gains less from the newer
instructions than perft does (2 to 7% against up to 17%), since most of
its time is spent outside move generation. Every build counts the same
nodes everywhere.
