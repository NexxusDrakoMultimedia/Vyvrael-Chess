# Results: Vyvræl 0.3.0

The measurement for the 0.3.0 release: an `avx2` build of the release
branch played a head to head against the build of 0.2.0 and a gauntlet
against the eight engines directly above 0.2.0 in
[Ladder Baseline 3](ladder-Baseline-3.md), and both were rated together
with Baseline 3's games. It is the measurement the 0.3.0 release notes are
to cite. The same run also calibrated `UCI_Elo` again, with all thirteen
points, as for 0.2.0; that part is in "Calibration of `UCI_Elo` (0.3.0)"
in [TESTING.md](../TESTING.md).

> **What it shows.** 0.3.0 scored **81.3% against 0.2.0 over 400 games,
> +254.7 ± 35.8 Elo**. That is a head-to-head result between two builds
> of one engine, not a rating against other engines. On Baseline 3's
> scale (Stockfish 19 = 0) 0.3.0 finished 17th of 45 at -1283.3, between
> Velvet 1.0.0 and Blunder 7.1.0, and 236.2 points above 0.2.0 in the same
> Ordo run. The error against the anchor is about ±193, so read the
> placement as an ordering, not as an Elo. It is not a Lichess, CCRL or
> FIDE rating.

- **Build:** `Vyvrael 0.3.0` in the games: an `avx2` build
  (`-C target-cpu=x86-64-v3`, Rust as pinned in `rust-toolchain.toml`,
  local GNU target; the workflow builds for Windows with MSVC) of the
  clean commit `466ea76` on the branch `release/0.3.0`, built by hand on
  the Windows workstation as `vyvrael-0.3.0-avx2-466ea76.exe`, SHA-256
  `5b58a66c26626d643f3966459be97a8b6a99aae3c54ce9842727e5ff7876805b`.
  The bench counts 5,248,883 nodes. It is the same search and build level
  as the `avx2` release file, not the workflow's binary itself: the
  release's source differs from it only in the calibration of `UCI_Elo`
  (its table, range and default), fitted afterwards from this run, which leaves
  full strength and the bench unchanged.
- **Base:** `Vyvrael 0.2.0`, the build measured in Ladder Baseline 3
  (`vyvrael-0.2.0-avx2.exe`, SHA-256
  `347a54f1fde36398a9d7d35181970963bf80fa3b7cbb2268cb131686567e095c`;
  see [results-0.2.0.md](results-0.2.0.md)).
- **Run:** the maintainer, 2026-12-01, 15:05 to 15:54 UTC for the two
  rating matches (the calibration games followed until 18:04 UTC), on
  the Windows workstation, by one script calling `match.ps1` 27 times
  (local date 2026-12-02 in the file names). The script checked the
  SHA-256 of both builds, of the calibration build and of Baseline 3's
  PGN before starting. The maintainer chose the gauntlet's opponents (the
  higher window, the eight engines above 0.2.0, 2026-12-02).
- **Ordo output:**
  [`results-0.3.0-ratings.txt`](results-0.3.0-ratings.txt) (copied,
  with its line endings changed to LF).

## Setup, in short

Baseline 3's fixed settings: 10+0.1, Hash 64 MB, one thread, openings
from `UHO_Lichess_4852_v1.epd` in random order with sides swapped, its
adjudication rules, `cutechess-cli` 1.5.1, six games at a time,
`-Deterministic` (`Seed=822286742`, `Variety=0` for both Vyvræl builds,
everything else at its default). The two runs used the seeds of the head
to head and gauntlet of [results-dev-9087760.md](results-dev-9087760.md);
the gauntlet's opponents differ from that one's, so its pairings and
openings do too.

| Run | Games | `-Seed` | PGN SHA-256 (not committed) |
| --- | --: | --- | --- |
| Head to head against `Vyvrael 0.2.0` (`2026-12-02-h2h-Vyvrael-0.3.0-rel030`) | 400 | 20261210 | `50a07a6de777de48b7719b0e6d234bdbb5364015a9fef9cad660c268034136f9` |
| Gauntlet against eight Baseline 3 engines (`2026-12-02-gauntlet-Vyvrael-0.3.0-rel030`) | 320 | 20261211 | `f5323b945f70c44c25faa394b869f516f8a2d05bd909f3298fc69fa9809be2f1` |

**Failures:** none. In the 720 rating games no engine made an illegal
move, crashed, stalled, disconnected or lost on time; every game ended by
mate, a draw rule or adjudication (615 adjudicated), and every notes file
says `status: 0` and `outcome: finished`. Neither log has a "Destroyed
while process is still running" line, a process ended by force or any
other warning. The run script's transcript shows `TerminatingError():
"The pipeline has been stopped."` once after each match's header, as in
the run of results-dev-9087760.md; every match still finished, so it is
an artefact of the transcript, not a match failure. The process warnings
of the calibration games are in TESTING.md, with that section.

## Head to head against 0.2.0

| | W | D | L | Score | Elo (`cutechess-cli`) |
| --- | --: | --: | --: | --: | --- |
| `Vyvrael 0.3.0` against `Vyvrael 0.2.0` | 284 | 82 | 34 | 325.0/400 (81.3%) | +254.7 ± 35.8, LOS 100.0% |

By colour, from the log: as White 147-14-39 (83.3%), as Black 137-20-43
(79.2%); White against Black over all 400 games 167-151-82 (52.0%). The
draw ratio was 20.5%. Of 0.3.0's 284 wins, 283 were adjudicated and one
was a mate.

## On Baseline 3's scale

Ratings are relative to Stockfish 19 = 0. Ordo over Baseline 3's 3,784
games and the 720 new ones (4,504 games). Rows near the Vyvræl builds
(the full table is in the ratings file):

| # | Engine | Rating | Error | Points | Games |
|--:|---|--:|--:|--:|--:|
| 15 | Tantabus 2.0.0 | -1205.0 | 198.9 | 137.5 | 212 |
| 16 | Velvet 1.0.0 | -1245.7 | 198.7 | 132.0 | 212 |
| 17 | **Vyvrael 0.3.0** | **-1283.3** | **193.0** | **421.0** | **720** |
| 18 | Blunder 7.1.0 | -1313.0 | 195.9 | 122.5 | 212 |
| 19 | MinimalChess 0.6 | -1382.0 | 204.6 | 98.0 | 172 |
| 20 | Tantabus 1.0.2 | -1451.2 | 202.8 | 91.5 | 172 |
| 21 | Stockfish 19-2400 | -1456.4 | 203.1 | 91.0 | 172 |
| 22 | Stockfish 19-2200 | -1482.3 | 202.0 | 88.5 | 172 |
| 23 | MinimalChess 0.5 | -1497.7 | 198.5 | 87.0 | 172 |
| 24 | **Vyvrael 0.2.0** | **-1519.5** | **192.3** | **167.5** | **572** |
| ... | | | | | |
| 35 | **Vyvrael 0.1.0** | **-2000.7** | **209.2** | **41.5** | **172** |

- **0.3.0 is 17th of 45 with -1283.3 ± 193.0,** from 421.0 of 720
  points (325.0 in the head to head, 96.0 in the gauntlet). On the scale
  `UCI_Elo` is calibrated on (Ordo + 3,500) that is about 2,217.
- **0.2.0 is at -1519.5 here and was at -1418.8 in Baseline 3 alone.**
  The 400 games of the head to head, of which it scored 18.8% (75.0
  points), pull it down by 100.7 and the new build up. Compare the two
  builds inside this one run (236.2 points apart, in line with the head
  to head's +254.7), not 0.3.0 here with 0.2.0 in Baseline 3's own table
  (135.5 apart, a mix of two runs).
- **Not the same Ordo run as results-dev-9087760.md.** There
  dev-9087760 was 53.1 points above 0.2.0; here 0.3.0 is 236.2 above it.
  Only the gaps inside each run compare, not the absolute numbers.
- **The ladder engines moved a little too** with the new games: the
  eight opponents of the gauntlet by 0.6 to 26.3 points (Blunder 7.1.0
  from -1286.7 to -1313.0, Velvet 1.0.0 from -1269.9 to -1245.7), and
  engines with no new games by about 20 to 27 (Tantabus 1.0.2 from
  -1428.9 to -1451.2, Vyvrael 0.1.0 from -1973.7 to -2000.7).

## The gauntlet against eight engines

The eight engines directly above 0.2.0 in Baseline 3 (places 10 to 17 of
its table), forty games each. In the order of Baseline 3:

| Opponent | W | D | L | Score /40 |
|---|--:|--:|--:|--:|
| Rodent IV | 1 | 3 | 36 | 2.5 |
| Inanis 1.0.1 | 5 | 8 | 27 | 9.0 |
| Fruit 2.1 | 6 | 5 | 29 | 8.5 |
| CT800 1.46 | 9 | 3 | 28 | 10.5 |
| Blunder 7.6.0 | 10 | 9 | 21 | 14.5 |
| Tantabus 2.0.0 | 10 | 8 | 22 | 14.0 |
| Velvet 1.0.0 | 13 | 3 | 24 | 14.5 |
| Blunder 7.1.0 | 18 | 9 | 13 | 22.5 |
| **Total** | 72 | 48 | 200 | 96.0/320 (30.0%) |

The opponents were chosen above 0.2.0, so a low score was expected; it
places the build without the head to head. 0.2.0 scored 6.0 of 32
against the same eight in Baseline 3, four games each: too few to
compare with. dev-9087760's gauntlet shared five of them (Fruit 2.1,
Blunder 7.6.0, Tantabus 2.0.0, Velvet 1.0.0 and Blunder 7.1.0) and scored
42.5 of 200 against those five; 0.3.0 scored 74.0 of 200 against them
here, with other openings.

## Depth and time a move

From the move comments of the two PGNs:

| Build, games | Moves | Median depth | Mean depth | Median time a move |
|---|--:|--:|--:|--:|
| Vyvrael 0.3.0, head to head | 19,456 | 15 | 15.97 | 0.24 s |
| Vyvrael 0.3.0, gauntlet | 17,383 | 14 | 15.33 | 0.22 s |
| Vyvrael 0.3.0, both | 36,839 | 15 | 15.67 | 0.23 s |
| Vyvrael 0.2.0, head to head | 19,581 | 13 | 13.61 | 0.23 s |

In the head to head 0.3.0 searched about 2.4 plies deeper on average than
0.2.0 in the same time a move. In dev-9087760's head to head both builds
reached a median depth of 13 (means 14.52 and 14.20).

## How the ratings were made

The run script was to rate the games with `rate.ps1` after the last
match; that step stopped with exit code 2, from a fault in how the script
passed the list of PGN files, which its dry run could not show. None of
the matches was affected. Ordo was then run by hand, through
`scripts/windows/rate.ps1` with its usual options (`-a 0 -A "Stockfish
19" -W -s 500`, Ordo 1.2.6, as for Baseline 3):

- **Rating** (this file): `rate.ps1 -Out <match folder>\rel030-rating`
  over Baseline 3's PGN (`2026-11-28-roundrobin-baseline3`) and the two
  PGNs above: 4,504 games, none discarded. Ordo put the white advantage
  at 13.29 ± 6.50.
- **Calibration:** `rate.ps1 -Out <match folder>\rel030-calibration` over
  the same three PGNs and the 25 calibration PGNs (8,864 games). It
  rates 0.3.0 at the same -1283.3 (± 198.4) and is the basis of the
  calibration in TESTING.md.

## `UCI_Elo`

Every Vyvræl build in the two rating runs played at full strength. The
weakened levels were played the same day with a second build of the same
source, `vyvrael-0.3.0-cal-avx2.exe` (SHA-256
`9813864ca19a6b1c0670e61d1fcac907cdb1812d204e7c72b88713f976414b37`,
the same bench of 5,248,883 nodes), which carries a temporary change,
not committed, so that three points the old table could not select
(3 plies 20 cp, 4 plies 10 cp, 5 plies 5 cp) could be reached with
`UCI_Elo` 1001, 1002 and 1003. All thirteen points were measured and
fitted on this run's scale; the refit table runs from 730 to 1690 with
the default at 1100, and full strength is about 2,220 in that run,
about 530 points above the highest setting (known issue KI-14). See
"Calibration of `UCI_Elo` (0.3.0)" in [TESTING.md](../TESTING.md).

## How to read this

- **The head to head is the measurement of the release.** 400 games of
  one engine against its previous release are a direct comparison; the
  ladder numbers around it carry Baseline 3's ±193.
- **Use the order, not the magnitudes.** The scale is stretched by
  lopsided results; the ±193 is the error against the far-off anchor.
  0.3.0, Velvet 1.0.0 and Blunder 7.1.0 lie within 67.3 rating points;
  which of them is "really" ahead this run does not say.
- **Not an Elo to quote.** Neither the +254.7 of the head to head nor
  the 2,217 on the calibration scale is a Lichess, CCRL or FIDE rating,
  and the head-to-head gain between two builds of one engine is usually
  larger than the gain against other engines.
- **Not an SPRT.** Each change in 0.3.0 that needed one has its own
  entry in [sprt-history.md](sprt-history.md); this is a fixed number of
  games, read with its error bar.
- **Not comparable with results from another machine or other
  settings.**
