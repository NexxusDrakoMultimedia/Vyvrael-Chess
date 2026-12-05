# Results: Vyvræl 0.4.0

The measurement for the 0.4.0 release, the first with the neural
evaluation (the net `vyvrael-40`, `UseNNUE` on by default): an `avx2`
build of the release branch played a head to head against the build of
0.3.0 and a gauntlet against eight engines of
[Ladder Baseline 3](ladder-Baseline-3.md), and both were rated together
with Baseline 3's games. It is the measurement the 0.4.0 release notes are
to cite. The same run also played the games that calibrate `UCI_Elo`
again, with all thirteen points, as for 0.2.0 and 0.3.0 (five of them
played extra games later: see "`UCI_Elo`").

> **What it shows.** 0.4.0 scored **97.8% against 0.3.0 over 400 games,
> +655.2 ± 114.0 Elo**. That is a head-to-head result between two builds
> of one engine, and so lopsided that the Elo figure is weakly determined
> (hence the wide error). It is not a rating against other engines. On
> Baseline 3's scale (Stockfish 19 = 0) 0.4.0 finished 10th of 46 at
> -910.3, between Orion 1.1 and Rodent IV. The error against the anchor
> is about ±179, so read the placement as an ordering, not as an Elo. It
> is not a Lichess, CCRL or FIDE rating.

- **Build:** `Vyvrael 0.4.0` in the games: an `avx2` build
  (`-C target-cpu=x86-64-v3`, Rust as pinned in `rust-toolchain.toml`,
  local GNU target; the workflow builds for Windows with MSVC) of the
  clean commit `f350bec` on the branch `release/0.4.0`, built by hand on
  the Windows workstation as `vyvrael-0.4.0-avx2-f350bec.exe`, SHA-256
  `dd8561bf772a77772bb1568cd2b52d3868df3b5c43aeaf927ee1f46f347bb545`.
  The bench counts 4,345,701 nodes. It played with its defaults: the
  embedded net `vyvrael-40`, `UseNNUE` on.
- **Base:** `Vyvrael 0.3.0`, the build measured for that release
  (`vyvrael-0.3.0-avx2-466ea76.exe`, SHA-256
  `5b58a66c26626d643f3966459be97a8b6a99aae3c54ce9842727e5ff7876805b`;
  see [results-0.3.0.md](results-0.3.0.md)), with the hand-crafted
  evaluation, the only one it has.
- **Run:** the maintainer, 2026-12-04, 19:06 to 19:52 UTC for the two
  rating matches (the calibration games followed until 22:08 UTC), on
  the Windows workstation, by one script calling `match.ps1` 27 times
  (local date 2026-12-05 in the file names). The script checked the
  SHA-256 of both builds, of the calibration build and of Baseline 3's
  PGN before starting. The maintainer chose the gauntlet's opponents
  (places 6 to 13 of the table of results-0.3.0.md, 2026-12-05).
- **Ordo output:**
  [`results-0.4.0-ratings.txt`](results-0.4.0-ratings.txt) (copied,
  with its line endings changed to LF).

## Setup, in short

Baseline 3's fixed settings: 10+0.1, Hash 64 MB, one thread, openings
from `UHO_Lichess_4852_v1.epd` in random order with sides swapped, its
adjudication rules, `cutechess-cli` 1.5.1, six games at a time,
`-Deterministic` (`Seed=822286742`, `Variety=0` for both Vyvræl builds,
everything else at its default). The two runs used the seeds of the head
to head and gauntlet of [results-0.3.0.md](results-0.3.0.md); the
gauntlet's opponents differ from that one's, so its pairings and openings
do too.

| Run | Games | `-Seed` | PGN SHA-256 (not committed) |
| --- | --: | --- | --- |
| Head to head against `Vyvrael 0.3.0` (`2026-12-05-h2h-Vyvrael-0.4.0-rel040`) | 400 | 20261210 | `784836463fc9b4f7cdcd7288b4ad6cf8624d9cca1bafa89abb14db996c3d10b3` |
| Gauntlet against eight Baseline 3 engines (`2026-12-05-gauntlet-Vyvrael-0.4.0-rel040`) | 320 | 20261211 | `0bf579cd7af5f1ebab0206c31f04ae4198ad1e8972b9cc4cfe6c2e388df572d5` |

**Failures:** none. In the 720 rating games no engine made an illegal
move, crashed, stalled, disconnected or lost on time; every game ended by
mate, a draw rule or adjudication (673 adjudicated), and both notes files
say `status: 0` and `outcome: finished`. Neither log has a "Destroyed
while process is still running" line, a process ended by force or any
other warning. The run script's transcript shows `TerminatingError():
"The pipeline has been stopped."` once after each match's header, as in
the run of results-0.3.0.md; every match still finished, so it is an
artefact of the transcript, not a match failure.

## Head to head against 0.3.0

| | W | D | L | Score | Elo (`cutechess-cli`) |
| --- | --: | --: | --: | --: | --- |
| `Vyvrael 0.4.0` against `Vyvrael 0.3.0` | 387 | 8 | 5 | 391.0/400 (97.8%) | +655.2 ± 114.0, LOS 100.0% |

By colour, from the log: as White 196-3-1 (98.8%), as Black 191-5-4
(96.8%); White against Black over all 400 games 200-192-8 (51.0%). The
draw ratio was 2.0%. All 387 of 0.4.0's wins were adjudicated, as were
0.3.0's five; seven of the eight draws came by a draw rule (five by
repetition, one by the fifty-move rule, one by insufficient material).

With nine points of 400 on the other side, the Elo figure rests on very
few games: one more or one fewer draw moves it by tens of points. The
score is the firm part.

## On Baseline 3's scale

Ratings are relative to Stockfish 19 = 0. Ordo over Baseline 3's 3,784
games and the 720 new ones (4,504 games). Rows near the Vyvræl builds
(the full table is in the ratings file):

| # | Engine | Rating | Error | Points | Games |
|--:|---|--:|--:|--:|--:|
| 5 | Stash 37.0 | -492.1 | 178.8 | 188.0 | 212 |
| 6 | Ethereal 12.75 | -514.9 | 191.6 | 150.5 | 172 |
| 7 | Princhess 0.22.0 | -551.8 | 183.8 | 184.5 | 212 |
| 8 | Weiss 2.0 | -627.0 | 181.2 | 179.5 | 212 |
| 9 | Orion 1.1 | -780.4 | 180.3 | 167.0 | 212 |
| 10 | **Vyvrael 0.4.0** | **-910.3** | **178.9** | **536.5** | **720** |
| 11 | Rodent IV | -927.0 | 186.8 | 152.5 | 212 |
| 12 | Inanis 1.0.1 | -1138.8 | 182.8 | 130.0 | 212 |
| 13 | Fruit 2.1 | -1157.7 | 184.4 | 128.0 | 212 |
| 14 | CT800 1.46 | -1195.7 | 179.7 | 124.0 | 212 |
| ... | | | | | |
| 20 | **Vyvrael 0.2.0** | **-1479.6** | **186.8** | **92.5** | **172** |
| ... | | | | | |
| 25 | **Vyvrael 0.3.0** | **-1571.3** | **190.8** | **9.0** | **400** |
| ... | | | | | |
| 36 | **Vyvrael 0.1.0** | **-2034.6** | **196.6** | **41.5** | **172** |

- **0.4.0 is 10th of 46 with -910.3 ± 178.9,** from 536.5 of 720
  points (391.0 in the head to head, 145.5 in the gauntlet). On the scale
  `UCI_Elo` is calibrated on (Ordo + 3,500) that is about 2,590.
- **0.3.0 is at -1571.3 here and was at -1283.3 in its own run.** Its
  only games in this run are the 400 of the head to head, of which it
  scored 2.3% (9.0 points); they pull it down by 288.0, below 0.2.0,
  which has only Baseline 3's games here. That order of the two older
  releases is an artefact of this run: results-0.3.0.md, where they met
  over 400 games, has 0.3.0 well ahead. Compare builds inside one run
  only: here 0.4.0 is 661.0 points above 0.3.0, in line with the head to
  head's +655.2.
- **The gauntlet, not the head to head, places 0.4.0 among the other
  engines.** It scored between its neighbours' results in it: 12.0 of 40
  against Orion 1.1 above, 22.0 of 40 against Rodent IV below.
- **The ladder engines moved too** with the new games, against
  Baseline 3's own table: the gauntlet's opponents by 0.2 to 87.4 points
  (Stash 37.0 from -544.3 to -492.1, past Ethereal 12.75 and
  Princhess 0.22.0; Inanis 1.0.1 from -1051.4 to -1138.8). Engines with
  no new games below the gauntlet moved by about 60 to 61 (Tantabus 1.0.2
  from -1428.9 to -1489.7, Vyvrael 0.1.0 from -1973.7 to -2034.6), those
  above it by 7.4 or less (Ethereal 12.75 from -507.5 to -514.9).

## The gauntlet against eight engines

Places 6 to 13 of the table of results-0.3.0.md, the eight engines from
Princhess 0.22.0 down to CT800 1.46, forty games each. In that order:

| Opponent | W | D | L | Score /40 |
|---|--:|--:|--:|--:|
| Princhess 0.22.0 | 3 | 4 | 33 | 5.0 |
| Stash 37.0 | 0 | 2 | 38 | 1.0 |
| Weiss 2.0 | 2 | 8 | 30 | 6.0 |
| Orion 1.1 | 9 | 6 | 25 | 12.0 |
| Rodent IV | 17 | 10 | 13 | 22.0 |
| Inanis 1.0.1 | 30 | 7 | 3 | 33.5 |
| Fruit 2.1 | 28 | 6 | 6 | 31.0 |
| CT800 1.46 | 32 | 6 | 2 | 35.0 |
| **Total** | 121 | 49 | 150 | 145.5/320 (45.5%) |

By colour: as White 67-27-66, as Black 54-22-84. Of the 121 wins, 120
were adjudicated and one was a mate.

The opponents were chosen around where the head to head was expected to
put 0.4.0, four above and four below, so that the score would sit near
the middle and place the build well. 0.3.0's gauntlet shared the lower
four (Rodent IV, Inanis 1.0.1, Fruit 2.1 and CT800 1.46) and scored 30.5
of 160 against them; 0.4.0 scored 121.5 of 160 here, with other openings.

## Depth and time a move

From the move comments of the two PGNs:

| Build, games | Moves | Median depth | Mean depth | Median time a move |
|---|--:|--:|--:|--:|
| Vyvrael 0.4.0, head to head | 15,860 | 14 | 14.68 | 0.26 s |
| Vyvrael 0.4.0, gauntlet | 17,464 | 14 | 15.35 | 0.22 s |
| Vyvrael 0.4.0, both | 33,324 | 14 | 15.03 | 0.24 s |
| Vyvrael 0.3.0, head to head | 16,052 | 15 | 15.34 | 0.26 s |

In the head to head 0.4.0 searched about 0.7 plies less deep on average
than 0.3.0 in the same time a move, and won all the same: the network
costs more time a node than the hand-crafted evaluation and judges
positions better by more than that costs. Its games were also short,
about 40 moves a side, because most were adjudicated early.

## How the ratings were made

The run script rated the games itself after the last match, through
`scripts/windows/rate.ps1` with its usual options (`-a 0 -A "Stockfish
19" -W -s 500`, Ordo 1.2.6, as for Baseline 3):

- **Rating** (this file): over Baseline 3's PGN
  (`2026-11-28-roundrobin-baseline3`) and the two PGNs above: 4,504
  games, none discarded. Ordo put the white advantage at 4.75 ± 5.17.
- **Calibration:** over the same three PGNs and the 25 calibration PGNs
  (8,864 games). It rates 0.4.0 at -910.6 (± 186.7). It is not the basis
  of the numbers in the code: see the next section.

## `UCI_Elo`

Every Vyvræl build in the two rating runs played at full strength. The
weakened levels were played in the same run with a second build of the
same source, `vyvrael-0.4.0-cal-avx2.exe` (SHA-256
`3b62bd27c80229cd3f8ccd2a8038a4598232d007d165768fc5c9265efd357534`,
the same bench of 4,345,701 nodes), which carries a temporary change,
not committed, so that two points 0.3.0's table could not select
(4 plies 10 cp, 5 plies 5 cp) could be reached with `UCI_Elo` 1021 and
1022.

Five points then played 1,360 extra games in a second run, with a build
of commit `0d9e7ac` (2026-12-04 23:23 to 2026-12-05 00:23 UTC). The
numbers in the code (930 to 2020, default 1360) come from one Ordo run
over both runs' games, 10,224 in all, not from the 8,864-game run
above; see "Calibration of `UCI_Elo` (0.4.0, 2026-12-05)" in
[TESTING.md](../TESTING.md).

## How to read this

- **The head to head is the measurement of the release,** and this time
  its score says more than its Elo: 97.8% over 400 games is a direct
  comparison, but so one-sided that the +655.2 carries ±114.
- **Use the order, not the magnitudes.** The scale is stretched by
  lopsided results; the ±179 is the error against the far-off anchor.
  0.4.0 and Rodent IV lie 16.7 rating points apart; which of them is
  "really" ahead this run does not say.
- **Not an Elo to quote.** Neither the +655.2 of the head to head nor
  the 2,590 on the calibration scale is a Lichess, CCRL or FIDE rating,
  and the head-to-head gain between two builds of one engine is usually
  larger than the gain against other engines.
- **Not an SPRT.** The net's own acceptance is in
  [sprt-history.md](sprt-history.md); this is a fixed number of games,
  read with its error bar.
- **Not comparable with results from another machine or other
  settings.**
