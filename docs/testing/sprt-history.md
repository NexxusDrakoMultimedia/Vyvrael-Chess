# SPRT history

One row per sequential probability ratio test: what was tested, between
which two builds, on what terms, and how it ended. Every search,
evaluation or network change is accepted only if its row says **H1
accepted** (see [AGENTS.md](../../AGENTS.md) and "Strength matches, SPRT
and ratings" in [TESTING.md](../TESTING.md)).

Rows are appended by `scripts/record_sprt.py` from a run's notes and log,
never typed: `python scripts/record_sprt.py <run>.notes.txt --change
"<what was tested>"` (see "Recording an SPRT result" in TESTING.md).
One exception: in the rows of runs `63e0b41589cb` and `d152567991f5` the
user name in the `EvalFile` or `SyzygyPath` path is replaced by `<user>`;
nothing else in the rows was changed by hand.

How to read a row:

- **Machine:** the Windows workstation, unless the change says otherwise.
  Results from different machines are not compared.
- **Test build, base build:** the names used in the games and the first
  twelve digits of each file's SHA-256, with any options the build was
  given. The test build is the change; the base build is what it is
  measured against.
- **Bounds, alpha, beta:** the two Elo hypotheses and the error rates the
  test was run with. `[0, 5]` asks for a gain; `[-5, 0]` asks only that
  nothing was lost.
- **Conditions:** the time control, the hash size, the number of games at
  once and the round cap.
- **Games, W - L - D, Elo:** the last score `cutechess-cli` printed, from
  the test build's side. The Elo figure is a rough estimate with its
  margin, not the size of the gain.
- **LLR:** the final log-likelihood ratio with the bounds it ran between.
- **Outcome:** **H1 accepted** (the change is kept, unless the row says
  otherwise), H0 accepted (it is
  rejected) or undecided (the round cap came first). **Undecided is not a
  pass:** the round cap is raised and the test run again, or the change is
  dropped.
- **Run:** the first twelve digits of the SHA-256 of the run's PGN, which
  identifies the run. The PGN, log and notes are kept by the maintainer
  and are not committed.

| Date | Change | Test build | Base build | Bounds | alpha, beta | Conditions | Games | W - L - D | Elo | LLR | Outcome | Run |
| --- | --- | --- | --- | --- | --- | --- | --: | --- | --- | --- | --- | --- |
| 2026-11-27 | Captures first in the main search, MVV-LVA with promotions (milestone 7, item 1) | Vyvrael dev-db4342c (`a4958414db72`) | Vyvrael dev-d344d0a (`70c372e180a4`) | [0, 10] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 5000 rounds | 120 | 96 - 12 - 12 | 301.3 +/- 81.5 | 2.97 (-2.94, 2.94) | **H1 accepted** | `f38fad1831cb` |
| 2026-11-27 | Transposition table in the main search (milestone 7, item 2a) | Vyvrael dev-573363b (`f1a140633b97`) | Vyvrael dev-db4342c (`a4958414db72`) | [0, 10] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 5000 rounds | 344 | 183 - 96 - 65 | 89.8 +/- 34.0 | 2.96 (-2.94, 2.94) | **H1 accepted** | `ad16d90abf11` |
| 2026-11-27 | The table's move tried first (milestone 7, item 2b) | Vyvrael dev-7c396b9 (`eed1a7d9b36b`) | Vyvrael dev-573363b (`f1a140633b97`) | [0, 10] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 5000 rounds | 242 | 132 - 53 - 57 | 117.7 +/- 39.9 | 2.96 (-2.94, 2.94) | **H1 accepted** | `9710d85acf32` |
| 2026-11-27 | Losing captures last and out of quiescence, by static exchange evaluation (milestone 7, item 3) | Vyvrael dev-8b4967f (`39431e39af0a`) | Vyvrael dev-a39e327 (`5e67944fddba`) | [0, 10] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 5000 rounds | 1160 | 486 - 392 - 282 | 28.2 +/- 17.4 | 2.95 (-2.94, 2.94) | **H1 accepted** | `9c8de5ceed4c` |
| 2026-11-27 | Delta pruning in quiescence, margin 200, checking captures exempt (milestone 7, item 4) | Vyvrael dev-4bfd377 (`60344aa981c8`) | Vyvrael dev-8b4967f (`39431e39af0a`) | [0, 10] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 5000 rounds | 10000 | 3898 - 3748 - 2354 | 5.2 +/- 5.9 | 0.229 (-2.94, 2.94) | undecided | `d35a397d5e43` |
| 2026-11-28 | Killer moves, two per ply, after the captures that do not lose material (milestone 7, item 6) | Vyvrael dev-6a415b2 (`e5c596054cba`) | Vyvrael dev-3a9fce0 (`f828862c2be4`) | [0, 10] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 5000 rounds | 372 | 185 - 102 - 85 | 78.8 +/- 31.6 | 2.95 (-2.94, 2.94) | **H1 accepted** | `f1b57a770a57` |
| 2026-11-28 | Null-move pruning, from depth 3, reduction 2 + depth / 4, verified with one piece left (milestone 7, item 9) | Vyvrael dev-33056b1 (`2fd2d05a113d`) | Vyvrael dev-a62a1b9 (`68154f14e32c`) | [0, 10] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 5000 rounds | 198 | 117 - 38 - 43 | 146.8 +/- 45.8 | 2.97 (-2.94, 2.94) | **H1 accepted** | `023be622299e` |
| 2026-11-28 | Late move reductions, quiet moves from the fourth on, from depth 3 (milestone 7, item 10) | Vyvrael dev-ca0a908 (`8b59e112bd92`) | Vyvrael dev-33056b1 (`2fd2d05a113d`) | [0, 5] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 5000 rounds | 620 | 309 - 155 - 156 | 88.1 +/- 24.2 | 2.95 (-2.94, 2.94) | **H1 accepted** | `00e8619ba2cf` |
| 2026-11-28 | Reverse futility pruning, up to depth 6, margin 100 a ply, with the null-move verification made to search real moves (milestone 7, item 13) | Vyvrael dev-f2a3124 (`d330663f52b7`) | Vyvrael dev-ca0a908 (`8b59e112bd92`) | [0, 5] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 5000 rounds | 698 | 329 - 178 - 191 | 76.4 +/- 22.3 | 2.95 (-2.94, 2.94) | **H1 accepted** | `25da9526092d` |
| 2026-11-28 | Move Overhead taken off the clock before it is shared out (KI-12), with the first root move and the weakened first pass interruptible (KI-10); a non-regression test of the branch as it then stood (`d696056`, before the revert). The overhead part was reverted afterwards: -181.7 +/- 36.8 Elo at 0.1+0 (TESTING.md) | Vyvrael dev-d696056 (`f1469ffc9f09`) | Vyvrael dev-2412d5f (`4aebfdead2ed`) | [-10, 0] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 5000 rounds | 8410 | 2881 - 2931 - 2598 | -2.1 +/- 6.2 | 2.96 (-2.94, 2.94) | **H1 accepted** | `a0acd2ab4d86` |
| 2026-11-30 | Delta pruning in quiescence, margin 200, captures that give check exempt (small search items, item 4) | Vyvrael dev-38ff0d6 (`b075517904cc`) | Vyvrael dev-9087760 (`a18a8cf7f636`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 8465 | 3204 - 2993 - 2268 | 8.7 +/- 6.3 | 2.95 (-2.94, 2.94) | **H1 accepted** | `07c6ded6c01f` |
| 2026-11-30 | Principal variation search, from depth 2 (small search items, item 8) | Vyvrael dev-ce730bf (`7b2464cebbc8`) | Vyvrael dev-38ff0d6 (`b075517904cc`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 3051 | 1206 - 1034 - 811 | 19.6 +/- 10.6 | 2.94 (-2.94, 2.94) | **H1 accepted** | `eb97eeefa678` |
| 2026-11-30 | Aspiration windows at the root, from depth 4, 25 on each side (small search items, item 11) | Vyvrael dev-7008257 (`81dfb11a995e`) | Vyvrael dev-ce730bf (`7b2464cebbc8`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 3159 | 1252 - 1078 - 829 | 19.2 +/- 10.4 | 2.96 (-2.94, 2.94) | **H1 accepted** | `d5d6b432f58d` |
| 2026-11-30 | The history heuristic: quiet moves that are not killers by their history (small search items, item 7) | Vyvrael dev-beea05e (`b6742f8df412`) | Vyvrael dev-7008257 (`81dfb11a995e`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 971 | 441 - 283 - 247 | 57.0 +/- 19.0 | 2.94 (-2.94, 2.94) | **H1 accepted** | `ec9d077023ec` |
| 2026-11-30 | Countermoves: the quiet move that last refuted the move that led here, tried after the killers (small search items, item 15); reverted in `10073ab` | Vyvrael dev-5cbb744 (`8416b4ee0013`) | Vyvrael dev-beea05e (`b6742f8df412`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 20699 | 7584 - 7586 - 5529 | -0.0 +/- 4.0 | -2.96 (-2.94, 2.94) | H0 accepted | `263a261f3693` |
| 2026-11-30 | Continuation history (small search items, item 16), at 100,000 nodes a move; reverted in `b4f5102` | Vyvrael dev-a12220f (`e59516dc500b`) | Vyvrael dev-beea05e (`b6742f8df412`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 30000 | 11098 - 10757 - 8145 | 3.9 +/- 3.4 | 2.47 (-2.94, 2.94) | undecided | `f20f15927a60` |
| 2026-12-01 | Internal iterative reduction (small search items, item 14), at 100,000 nodes a move | Vyvrael dev-687d9ed (`22ab49f8ef80`) | Vyvrael dev-beea05e (`b6742f8df412`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 2887 | 1111 - 944 - 832 | 20.1 +/- 10.7 | 2.96 (-2.94, 2.94) | **H1 accepted** | `e1633397666a` |
| 2026-12-01 | Check extensions (small search items, item 12), at 100,000 nodes a move | Vyvrael dev-e0265e6 (`e07a54a4337b`) | Vyvrael dev-687d9ed (`22ab49f8ef80`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 4172 | 1533 - 1361 - 1278 | 14.3 +/- 8.8 | 2.95 (-2.94, 2.94) | **H1 accepted** | `1a3c23a2abb1` |
| 2026-12-01 | Confirmation of the small search items (items 4, 8, 11, 7, 14 and 12 kept) against main before the pass (99f99ad), at 10+0.1 | Vyvrael dev-e0265e6 (`e07a54a4337b`) | Vyvrael dev-99f99ad (`3b03434bc2f6`) | [0, 5] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 15000 rounds | 244 | 162 - 26 - 56 | 218.5 +/- 43.3 | 2.95 (-2.94, 2.94) | **H1 accepted** | `1bd5ac913cb9` |
| 2026-12-01 | KI-16: check a mate before deepening stops on it | Vyvrael dev-728834c (`db9f5a5a9d81`) | Vyvrael dev-b6e4f6e (`10e0bffcee2b`) | [-5, 0] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 19601 | 6754 - 6754 - 6093 | 0.0 +/- 4.0 | 2.95 (-2.94, 2.94) | **H1 accepted** | `0b8d140eba6a` |
| 2026-12-04 | The first net, vyvrael-40 (768 -> 128 x 2 -> 1), through EvalFile with UseNNUE on, against the hand-crafted evaluation of 0.3.0 (milestone 9) | Vyvrael dev-6a0a6ae nnue (`241e6a3a2608`), EvalFile=C:\Users\<user>\Vyvrael-Chess\nets\vyvrael-40.nnue; UseNNUE=true | Vyvrael 0.3.0 (`5b58a66c2662`) | [0, 10] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 10000 rounds | 74 | 69 - 1 - 4 | 549.7 +/- 257.1 | 2.96 (-2.94, 2.94) | **H1 accepted** | `63e0b41589cb` |
| 2026-12-22 | Syzygy tablebases of 3 to 5 pieces (milestone 10): one build on both sides, SyzygyPath set against empty | Vyvrael dev-b436bb4 TB (`b38c6e37b256`), SyzygyPath=C:\Users\<user>\Vyvrael-Chess\tablebases\syzygy | Vyvrael dev-b436bb4 (`b38c6e37b256`) | [-5, 0] | 0.05, 0.05 | 10+0.1, Hash 64, 4 at once, cap 15000 rounds | 7315 | 2110 - 2046 - 3159 | 3.0 +/- 6.0 | 2.95 (-2.94, 2.94) | **H1 accepted** | `d152567991f5` |
| 2026-12-23 | Transposition table in buckets of four with ages, Hash 1 (milestone 11) | Vyvrael dev-da74a57 (`b8b5c3d7ecf0`) | Vyvrael dev-74cfab7 (`5cc32b80a9f6`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 1, 14 at once, cap 15000 rounds | 4394 | 1421 - 1264 - 1709 | 12.4 +/- 8.0 | 2.96 (-2.94, 2.94) | **H1 accepted** | `f8d1172a9c46` |
| 2026-12-23 | Transposition table in buckets of four with ages, Hash 64 (milestone 11) | Vyvrael dev-da74a57 (`b8b5c3d7ecf0`) | Vyvrael dev-74cfab7 (`5cc32b80a9f6`) | [-5, 0] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 19573 | 6051 - 6065 - 7457 | -0.2 +/- 3.8 | 2.95 (-2.94, 2.94) | **H1 accepted** | `fd954759a54e` |
| 2026-12-23 | Late move pruning (milestone 11, item 1) | Vyvrael dev-lmp2 (`643c66faa112`) | Vyvrael dev-da74a57 (`b8b5c3d7ecf0`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 559 | 256 - 119 - 184 | 86.9 +/- 24.0 | 2.96 (-2.94, 2.94) | **H1 accepted** | `1d30d9454b34` |
| 2026-12-23 | Futility pruning (milestone 11, item 2) | Vyvrael dev-fut1 (`30b0f4a0a44b`) | Vyvrael dev-d94bcc3 (`7de91d0b6e91`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 905 | 360 - 223 - 322 | 53.0 +/- 18.3 | 2.96 (-2.94, 2.94) | **H1 accepted** | `d399d7c81ff0` |
| 2026-12-23 | Pruning by static exchange evaluation (milestone 11, item 3) | Vyvrael dev-see1 (`9db655a78a0f`) | Vyvrael dev-512b662 (`30b0f4a0a44b`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 750 | 303 - 171 - 276 | 61.8 +/- 19.9 | 2.95 (-2.94, 2.94) | **H1 accepted** | `f7699320c0a4` |
| 2026-12-23 | The "improving" flag (milestone 11, item 4) | Vyvrael dev-imp1 (`4c624a66f40b`) | Vyvrael dev-fcf2067 (`051de7c425a4`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 7190 | 2261 - 2085 - 2844 | 8.5 +/- 6.2 | 2.96 (-2.94, 2.94) | **H1 accepted** | `0e1c14cfcea9` |
| 2026-12-23 | The "improving" flag at 1,000,000 nodes, scaling (milestone 11, item 4) | Vyvrael dev-imp1 (`4c624a66f40b`) | Vyvrael dev-fcf2067 (`051de7c425a4`) | [-5, 0] | 0.05, 0.05 | 1000000 nodes, Hash 64, 14 at once, cap 5000 rounds | 1382 | 398 - 304 - 680 | 23.7 +/- 13.0 | 2.96 (-2.94, 2.94) | **H1 accepted** | `29e42bcde223` |
| 2026-12-24 | History in the reductions (milestone 11, item 5); dropped, never committed | Vyvrael dev-hist1 (`bf1770aa312e`) | Vyvrael dev-imp1 (`4c624a66f40b`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 30000 | 8956 - 8804 - 12240 | 1.8 +/- 3.0 | -1.55 (-2.94, 2.94) | undecided | `795690d76e3a` |
| 2026-12-24 | Singular extensions (milestone 11, item 6) | Vyvrael dev-sing1 (`4d88d5b2086b`) | Vyvrael dev-imp1 (`4c624a66f40b`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 3823 | 1222 - 1071 - 1530 | 13.7 +/- 8.5 | 2.97 (-2.94, 2.94) | **H1 accepted** | `228ae39fd015` |
| 2026-12-24 | Singular extensions at 1,000,000 nodes, scaling (milestone 11, item 6) | Vyvrael dev-sing1 (`4d88d5b2086b`) | Vyvrael dev-imp1 (`4c624a66f40b`) | [-5, 0] | 0.05, 0.05 | 1000000 nodes, Hash 64, 14 at once, cap 5000 rounds | 1211 | 324 - 238 - 649 | 24.7 +/- 13.3 | 2.96 (-2.94, 2.94) | **H1 accepted** | `6eec8bf9393a` |
| 2026-12-24 | Correction history (milestone 11, item 7) | Vyvrael dev-corr1 (`b0c4a6161513`) | Vyvrael dev-pawnkey (`a0ab7730a48e`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 1619 | 557 - 422 - 640 | 29.0 +/- 13.2 | 2.95 (-2.94, 2.94) | **H1 accepted** | `c51f8408ee57` |
| 2026-12-24 | Continuation history, second try (milestone 11, item 8) | Vyvrael dev-cont1 (`6cdcfa21f6b8`) | Vyvrael dev-corr1 (`b0c4a6161513`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 1865 | 646 - 506 - 713 | 26.1 +/- 12.4 | 2.96 (-2.94, 2.94) | **H1 accepted** | `bc2086694478` |
| 2026-12-25 | The search's seventeen numbers, tuned (milestone 11) | Vyvrael dev-tuned1 (`c3117e6874a3`) | Vyvrael dev-cont1 (`6cdcfa21f6b8`) | [0, 5] | 0.05, 0.05 | 100000 nodes, Hash 64, 14 at once, cap 15000 rounds | 1840 | 620 - 484 - 736 | 25.7 +/- 12.3 | 2.96 (-2.94, 2.94) | **H1 accepted** | `9512b3f64d8e` |
| 2026-12-25 | The search's seventeen numbers, tuned, at 1,000,000 nodes, scaling (milestone 11) | Vyvrael dev-tuned1 (`c3117e6874a3`) | Vyvrael dev-cont1 (`6cdcfa21f6b8`) | [-5, 0] | 0.05, 0.05 | 1000000 nodes, Hash 64, 14 at once, cap 5000 rounds | 5476 | 1407 - 1343 - 2726 | 4.1 +/- 6.5 | 2.96 (-2.94, 2.94) | **H1 accepted** | `4a921118604c` |
| 2026-12-26 | Confirmation of milestone 11 (the table, items 1 to 4 and 6 to 8, and the tuned numbers) against release 0.5.0, at 10+0.1 | Vyvrael dev-dd49b4f (`8d632122ed64`) | Vyvrael 0.5.0 (`2286372758d8`) | [0, 5] | 0.05, 0.05 | 10+0.1, Hash 64, 6 at once, cap 15000 rounds | 273 | 142 - 30 - 101 | 151.5 +/- 33.8 | 2.95 (-2.94, 2.94) | **H1 accepted** | `6ae26632729b` |
