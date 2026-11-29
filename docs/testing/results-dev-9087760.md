# Results: Vyvræl after queued task 2 (`9087760`)

The measurement after queued task 2 (benchmark and speed-up), as known
issue KI-8 and the calibration of `UCI_Elo` ask for: an `avx2` build of
commit `9087760` on `task/2-benchmark` played a head to head against the
build of 0.2.0, a gauntlet against eight of its neighbours in
[Ladder Baseline 3](ladder-Baseline-3.md), and a gauntlet at `UCI_Elo`
1670, the top setting. All three were rated together with Baseline 3's
games.

> **What it shows.** Task 2 changed no node count: at a fixed depth this
> build plays exactly the moves of 0.2.0, only faster (about 55% more
> nodes a second on the bench). At 10+0.1 that speed scored **59.1%
> against 0.2.0 over 400 games, +64 ± 28 Elo**. It is a head-to-head
> result between two builds of one engine, not a rating against other
> engines. On Baseline 3's scale the new build is about 53 points above
> 0.2.0 in the same Ordo run; the error against the anchor is about
> ±190, so read that as an ordering. `UCI_Elo` 1670 rated where it did
> before (2 points apart), so the calibration still holds.

- **Build:** `Vyvrael dev-9087760` in the games: an `avx2` build
  (`RUSTFLAGS="-C target-cpu=x86-64-v3"`, Rust as pinned in
  `rust-toolchain.toml`, local GNU target) of the clean commit `9087760`
  on `task/2-benchmark`, built by hand on the Windows workstation as
  `vyvrael-dev-9087760-avx2.exe`, SHA-256
  `a18a8cf7f636ce2d881b35fb16439986fdb8cf1ccca974ea373706847eb5a5af`.
  The bench counts 9,129,069 nodes, as for 0.2.0's source. Its `id name`
  still reads `Vyvræl 0.2.0`: the version was not raised. Besides task 2
  it carries only the fix of KI-10, merged after 0.2.0 (a very long first
  depth can be cut short), which leaves ordinary searches unchanged.
- **Base:** `Vyvrael 0.2.0`, the build measured in Ladder Baseline 3
  (`vyvrael-0.2.0-avx2.exe`, SHA-256
  `347a54f1fde36398a9d7d35181970963bf80fa3b7cbb2268cb131686567e095c`;
  see [results-0.2.0.md](results-0.2.0.md)).
- **Run:** the maintainer, 2026-11-29, 13:51 to 14:54 UTC, on the
  Windows workstation, by one script calling `match.ps1` three times and
  `rate.ps1` once (local dates in the file names: the run crossed local
  midnight). The script checked the SHA-256 of both builds and of
  Baseline 3's PGN before starting.
- **Ordo output:**
  [`results-dev-9087760-ratings.txt`](results-dev-9087760-ratings.txt)
  (copied, with its line endings changed to LF).

## Setup, in short

Baseline 3's fixed settings: 10+0.1, Hash 64 MB, one thread, openings
from `UHO_Lichess_4852_v1.epd` in random order with sides swapped, its
adjudication rules, `cutechess-cli` 1.5.1, six games at a time,
`-Deterministic` (`Seed=822286742`, `Variety=0` for every Vyvræl build).
Ordo as for Baseline 3: `-a 0 -A "Stockfish 19" -W -s 500`, over
Baseline 3's 3,784 games and the 1,040 new ones.

| Run | Games | `-Seed` | PGN SHA-256 (not committed) |
| --- | --: | --- | --- |
| Head to head against `Vyvrael 0.2.0` (`2026-11-29-h2h-Vyvrael-dev-9087760-task2`) | 400 | 20261210 | `fcbaec0bb4cafde779b9367df19655231ba265adb22394c3ef9603d205cfbe01` |
| Gauntlet against eight Baseline 3 neighbours (`2026-11-30-gauntlet-Vyvrael-dev-9087760-task2`) | 320 | 20261211 | `72ed5e885c59c4e229fe2a68004cacc752646641b7894c9a975aee47fd2f3b7a` |
| `UCI_Elo` 1670 against the opponents of 0.2.0's D6N5 gauntlet (`2026-11-30-gauntlet-Vyvrael-dev-9087760-D6N5-task2-cal`) | 320 | 20261204 | `bf8771324ddec93125b4bf0977ddc7bad4d13aa804212f4043706c969f66b3c2` |

The third run used the seed of 0.2.0's D6N5 gauntlet in the calibration,
so it played the same openings against the same opponents.

**Failures:** none. In the 1,040 games no engine made an illegal move,
crashed, stalled, disconnected or lost on time, and `cutechess-cli`
printed no "Destroyed while process is still running" line. It ended two
processes by force between games in the third run (`Vyvrael
dev-9087760-D6N5` and Blunder 4.0.0, the pair of game 245, after its
result was recorded), as it has done a few times in earlier runs (see
[results-0.1.0-alpha.2.md](results-0.1.0-alpha.2.md), "Engine terminated
after a game"); no result was affected.

## Head to head against 0.2.0

| | W | D | L | Score | Elo (`cutechess-cli`) |
| --- | --: | --: | --: | --: | --- |
| `Vyvrael dev-9087760` against `Vyvrael 0.2.0` | 171 | 131 | 98 | 236.5/400 (59.1%) | +64.1 ± 28.2, LOS 100.0% |

Both builds took a median 0.23 s a move and reached a median depth of
13; the mean depth was 14.52 for the new build and 14.20 for 0.2.0
(20,729 and 20,769 moves). A third of a ply on average, in the same
time, is what the speed buys.

## On Baseline 3's scale

Ratings are relative to Stockfish 19 = 0. Rows near the Vyvræl builds
(the full table is in the ratings file):

| # | Engine | Rating | Error | Points | Games |
|--:|---|--:|--:|--:|--:|
| 18 | MinimalChess 0.6 | -1352.7 | 192.4 | 124.5 | 212 |
| 19 | Stockfish 19-2400 | -1425.7 | 192.4 | 113.5 | 212 |
| 20 | Tantabus 1.0.2 | -1429.0 | 192.3 | 113.0 | 212 |
| 21 | **Vyvrael dev-9087760** | **-1440.0** | **190.3** | **328.5** | **720** |
| 22 | Stockfish 19-2200 | -1468.6 | 197.5 | 88.5 | 172 |
| 23 | MinimalChess 0.5 | -1483.8 | 200.8 | 87.0 | 172 |
| 24 | **Vyvrael 0.2.0** | **-1493.1** | **191.3** | **256.0** | **572** |
| ... | | | | | |
| 34 | **Vyvrael dev-9087760-D6N5** | **-1827.8** | **193.4** | **135.5** | **320** |

- **0.2.0 is at -1493.1 here and was at -1418.8 in Baseline 3 alone.**
  The 400 games of the head to head, of which it scored 40.9%, pull it
  down and the new build up. Compare the two builds inside this one run
  (53 points apart, in line with the head to head), not with Baseline 3's
  own table.
- **The ladder engines moved a little too** with the new games: the
  sixteen opponents of the two gauntlets by 0 to 45 points (Stockfish
  19-2000 from -1554.1 to -1599.1, Rodent IV-2000 from -1967.0 to
  -2008.3; Tantabus 1.0.2 did not move).

## The gauntlet against eight neighbours

Forty games each. In the order of Baseline 3:

| Opponent | W | D | L | Score /40 |
|---|--:|--:|--:|--:|
| Fruit 2.1 | 3 | 0 | 37 | 3.0 |
| Blunder 7.6.0 | 7 | 5 | 28 | 9.5 |
| Tantabus 2.0.0 | 6 | 3 | 31 | 7.5 |
| Velvet 1.0.0 | 4 | 5 | 31 | 6.5 |
| Blunder 7.1.0 | 13 | 6 | 21 | 16.0 |
| MinimalChess 0.6 | 8 | 11 | 21 | 13.5 |
| Tantabus 1.0.2 | 16 | 5 | 19 | 18.5 |
| Stockfish 19-2400 | 17 | 1 | 22 | 17.5 |
| **Total** | 74 | 36 | 210 | 92.0/320 (28.8%) |

The opponents were chosen above and around 0.2.0, so a low score was
expected; it places the build without a head to head. 0.2.0 scored 10.0
of 32 against the same eight in Baseline 3, four games each: too few to
compare with.

## `UCI_Elo` 1670 (six plies, 5 centipawns)

| Build | Score /320 | Rating | On the scale (rating + 3,500) | Six plies reached |
| --- | --: | --: | --: | --- |
| 0.2.0-D6N5, the calibration (merged run) | 130.0 | -1830.1 | 1,670 | 13,493 of 13,941 moves (96.8%) |
| dev-9087760-D6N5 (this run) | 135.5 | -1827.8 | 1,672 | 13,175 of 13,230 moves (99.6%) |

| Opponent | 0.2.0-D6N5 | dev-9087760-D6N5 |
|---|--:|--:|
| Stockfish 19-1500 | 28.0 | 34.0 |
| Rodent IV-2000 | 34.5 | 31.5 |
| Blunder 4.0.0 | 16.0 | 15.5 |
| Stockfish 19-1800 | 15.5 | 15.0 |
| Rustic Alpha 3.0.6 | 10.0 | 11.5 |
| MinimalChess 0.4.1 | 6.0 | 7.5 |
| Vice 1.1 | 7.0 | 8.5 |
| Stockfish 19-2000 | 13.0 | 12.0 |
| **Total** | 130.0 | 135.5 |

- **The setting plays as it was calibrated.** 5.5 points of 320 and 2.3
  rating points are well inside the noise. The speed shows only in the
  moves where the six-ply pass did not fit before (3.2% of moves then,
  0.4% now) and in the time a move takes (a median 0.05 s against 0.08 s).
- **The two runs are not on one Ordo scale.** The calibration's number
  comes from its own merged run of 8,144 games
  ([calibration-0.2.0-ratings.txt](calibration-0.2.0-ratings.txt)); this
  one from Baseline 3 and the 1,040 new games. Both are anchored the
  same way on the same ladder, and the opponents' points agree with the
  ratings, but a few points between them mean nothing.
- **Only the top setting was played.** The lower settings search fewer
  plies and reached their depth in nearly every move already, so the
  speed changes them less still. The table of `UCI_Elo` is left as it
  is.

## How to read this

- **The head to head is the measurement of task 2.** 400 games with
  one engine at two speeds is a direct comparison; the ladder numbers
  around it carry Baseline 3's ±190.
- **Speed is all it measures.** The evaluation and the search decisions
  are those of 0.2.0 (the fix of KI-10 only lets a very long first depth
  be cut short); the gain is what more nodes in the same time are
  worth at 10+0.1. At longer time controls it is usually smaller.
- **Not an SPRT.** Task 2's changes kept every node count and need none;
  this is a fixed number of games, read with its error bar.
- **Not comparable with results from another machine or other
  settings.**
