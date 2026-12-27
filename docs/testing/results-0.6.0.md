# Results: Vyvræl 0.6.0

The measurement for the 0.6.0 release, whose search is that of milestone
11: an `avx2` build of the release's engine source played a head to head
against the build of 0.5.0 and a gauntlet against eight engines of
[Ladder Baseline 4](ladder-Baseline-4.md), and both were rated together
with Baseline 4's games.

> **What it shows.** 0.6.0 scored **71.0% against 0.5.0 over 400 games,
> +155.5 ± 28.2 Elo**: a head-to-head result between two builds of one
> engine, not a rating against other engines. On Baseline 4's scale
> (Stockfish 19 = 0) 0.6.0 finished 17th of 47 at -753.9, between
> Inanis 1.6.0 and Wahoo 4.0.0, 158.0 points above 0.4.0 in the same run.
> The error against the anchor is about ±99, so read the placement as an
> ordering, not as an Elo. It is not a Lichess, CCRL or FIDE rating.

- **Build:** `Vyvrael 0.6.0` in the games: an `avx2` build
  (`-C target-cpu=x86-64-v3`, Rust as pinned in `rust-toolchain.toml`,
  local GNU target; the workflow builds for Windows with MSVC) of the
  clean commit `2317f00` on `main`, built by hand on the Windows
  workstation as `vyvrael-0.6.0-avx2-2317f00.exe`, SHA-256
  `532edbc643e0c5e43601e41b8ecaec80e7f711229822ec59762acb5119ae4b55`.
  It was built before the version was changed, so it names itself 0.5.0;
  nothing after `2317f00` touches the engine's source. The bench counts
  1,235,925 nodes. It played with its defaults.
- **Base:** `Vyvrael 0.5.0`, the build of that release's final source
  (`vyvrael-0.5.0-avx2-8ad52ed.exe`, SHA-256
  `2286372758d861b53a0a22526674ab9b2111c1dae2a70bbf4e2386f1c2959f08`).
  At full strength it plays as 0.4.0 does.
- **Run:** the maintainer, 2026-12-27, 08:15 to 09:10 UTC, on the Windows
  workstation, by one script that called `match.ps1` and checked the
  SHA-256 of both builds and of Baseline 4's PGN before starting. The same
  script played the release check and the pondering games first
  ([TESTING.md](../TESTING.md)). The workstation was in light use (video and
  voice) meanwhile. The opponents are places 11 to 18 of
  Baseline 4's table, around where the milestone's SPRT was expected to
  put 0.6.0.
- **Ordo output:**
  [`results-0.6.0-ratings.txt`](results-0.6.0-ratings.txt) (copied,
  with its line endings changed to LF).

## Setup, in short

Baseline 4's fixed settings: 10+0.1, Hash 64 MB, one thread, openings
from `UHO_Lichess_4852_v1.epd` in random order with sides swapped, its
adjudication rules, `cutechess-cli` 1.5.1, six games at a time,
`-Deterministic` (`Seed=822286742`, `Variety=0` for both Vyvræl builds,
everything else at its default). The seeds are those of
[results-0.4.0.md](results-0.4.0.md).

| Run | Games | `-Seed` | PGN SHA-256 (not committed) |
| --- | --: | --- | --- |
| Head to head against `Vyvrael 0.5.0` (`2026-12-27-h2h-Vyvrael-0.6.0-rel060`) | 400 | 20261210 | `b5baaf4c3143507adb4294248b713fac293408312ef16841a5a1f15055a45246` |
| Gauntlet against eight Baseline 4 engines (`2026-12-27-gauntlet-Vyvrael-0.6.0-rel060`) | 320 | 20261211 | `b4f0b4c14c1ecc3685ecbe2a21d7deb66e5afc4fb0592b7fdeb86658149e7a48` |

**Failures:** none. In the 720 games no engine made an illegal move,
crashed, stalled, disconnected or lost on time; every game ended by a draw
rule (203) or adjudication (517), and both notes files say `status: 0` and
`outcome: finished`. The gauntlet's log says once "Terminating process of
engine Vyvrael 0.6.0", between two games: `cutechess-cli` ended a process
that was slow to quit after its game. It prints the same for other engines
now and then, Stockfish 19 among them, and no game was affected.

## Head to head against 0.5.0

| | W | D | L | Score | Elo (`cutechess-cli`) |
| --- | --: | --: | --: | --: | --- |
| `Vyvrael 0.6.0` against `Vyvrael 0.5.0` | 212 | 144 | 44 | 284.0/400 (71.0%) | +155.5 ± 28.2, LOS 100.0% |

By colour: as White 115-70-15 (75.0%), as Black 97-74-29 (67.0%); White
against Black over all 400 games 54.0%. The draw ratio was 36.0%. All 256
decisive games were adjudicated; 126 of the draws came by a draw rule and
18 by adjudication.

It agrees with the SPRT that confirmed the milestone (+151.5 ± 33.8 over
273 games, run `6ae26632729b` in [sprt-history.md](sprt-history.md)),
which played the same search with other openings.

## On Baseline 4's scale

Ratings are relative to Stockfish 19 = 0. Ordo over Baseline 4's 6,210
games and the 720 new ones (6,930 games). Rows near the Vyvræl builds
(the full table is in the ratings file):

| # | Engine | Rating | Error | Points | Games |
|--:|---|--:|--:|--:|--:|
| 11 | Weiss 2.0 | -566.1 | 103.2 | 234.5 | 310 |
| 12 | Pounce 3.0.0 | -637.3 | 104.1 | 222.5 | 310 |
| 13 | Svart 6 | -645.9 | 105.3 | 221.0 | 310 |
| 14 | Mantissa 3.7.2 | -657.3 | 104.5 | 219.0 | 310 |
| 15 | Simbelmyne 1.10.0 | -674.3 | 105.3 | 216.0 | 310 |
| 16 | Inanis 1.6.0 | -730.2 | 103.4 | 206.0 | 310 |
| 17 | **Vyvrael 0.6.0** | **-753.9** | **99.3** | **416.5** | **720** |
| 18 | Wahoo 4.0.0 | -783.1 | 106.3 | 196.5 | 310 |
| 19 | Orion 1.1 | -825.3 | 105.4 | 189.0 | 310 |
| 20 | Rodent IV | -878.8 | 114.7 | 166.5 | 270 |
| 21 | **Vyvrael 0.4.0** | **-911.9** | **112.3** | **162.5** | **270** |
| 22 | **Vyvrael 0.5.0** | **-912.1** | **103.2** | **116.0** | **400** |
| 23 | CT800 1.46 | -1146.5 | 110.6 | 133.5 | 270 |

- **0.6.0 is 17th of 47 with -753.9 ± 99.3,** from 416.5 of 720 points
  (284.0 in the head to head, 132.5 in the gauntlet). On the scale
  `UCI_Elo` is calibrated on (Ordo + 3,500) that is about 2,750.
- **0.4.0 and 0.5.0 come out level,** 0.2 points apart, as they should:
  they play the same moves. Ordo did not know that, and they share no
  games: 0.4.0 has only Baseline 4's, 0.5.0 only the head to head.
- **0.6.0 did not play the round robin.** It met eight engines near its
  own strength and one earlier build, not all 46 entries, so its place is
  less well tested against engines far above and below it.

## The gauntlet against eight engines

Forty games each, strongest opponent first:

| Opponent | W | D | L | Score /40 |
|---|--:|--:|--:|--:|
| Weiss 2.0 | 7 | 9 | 24 | 11.5 |
| Pounce 3.0.0 | 9 | 11 | 20 | 14.5 |
| Svart 6 | 9 | 12 | 19 | 15.0 |
| Mantissa 3.7.2 | 7 | 15 | 18 | 14.5 |
| Simbelmyne 1.10.0 | 9 | 11 | 20 | 14.5 |
| Inanis 1.6.0 | 14 | 14 | 12 | 21.0 |
| Wahoo 4.0.0 | 13 | 11 | 16 | 18.5 |
| Orion 1.1 | 16 | 14 | 10 | 23.0 |
| **Total** | 84 | 97 | 139 | 132.5/320 (41.4%) |

By colour: as White 52-50-58, as Black 32-47-81.

## Depth and time a move

From the move comments of the two PGNs:

| Build, games | Moves | Median depth | Mean depth | Median time a move |
|---|--:|--:|--:|--:|
| Vyvrael 0.6.0, head to head | 22,596 | 15 | 16.27 | 0.22 s |
| Vyvrael 0.6.0, gauntlet | 18,999 | 15 | 15.44 | 0.21 s |
| Vyvrael 0.5.0, head to head | 22,688 | 14 | 14.95 | 0.22 s |

In the same time a move 0.6.0 looks about 1.3 plies deeper on average than
0.5.0, though it searches fewer positions a second: it skips more moves
that are unlikely to matter.

## How to read this

- **The head to head is the measurement of the release:** a direct
  comparison over 400 games. The gain between two builds of one engine is
  usually larger than the gain against other engines; here the ladder's
  figure is of the same size (158.0), with a wider error.
- **Use the order, not the magnitudes.** The scale is stretched by
  lopsided results. Inanis 1.6.0, 0.6.0 and Wahoo 4.0.0 lie within 53
  points; which of them is "really" ahead this run does not say.
- **Not an Elo to quote.** Neither the +155.5 of the head to head nor the
  2,750 on the calibration scale is a Lichess, CCRL or FIDE rating.
- **Not an SPRT.** This is a fixed number of games, read with its error
  bar.
- **Not comparable with results from another machine or other settings.**
- **`UCI_Elo`** was calibrated separately on the same day: see
  "Calibration of `UCI_Elo` for 0.6.0 (2026-12-27)" in
  [TESTING.md](../TESTING.md).
