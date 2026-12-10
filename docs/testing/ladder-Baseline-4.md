# Ladder Baseline 4

Fourth opponent-ladder measurement for Vyvræl testing: 42 ladder entries
and four released Vyvræl builds (0.1.0, 0.2.0, 0.3.0 and 0.4.0) in one
round robin of three rounds. It replaces [Ladder Baseline 3](ladder-Baseline-3.md)
as the reference ladder from 2026-12-08 (the maintainer, 2026-12-08):
gauntlets of the next builds are played against its rungs and rated with
its games. The numbers of `UCI_Elo` are on this ladder's scale since they
were calibrated against it on 2026-12-10 (see "What comes next"). The
plan, its removals and its additions are in
[`proposals/baseline-4.md`](../proposals/baseline-4.md), accepted on
2026-12-05.

> **Read this as an ordering, not a rating.** The Ordo numbers below are
> relative to the anchor engine (Stockfish 19 = 0) on a scale stretched by
> lopsided results. They are not CCRL, Lichess or FIDE Elo, and they are not
> on the same scale as Ladder Baseline 3's numbers. Each pairing is six
> games, each engine 270, and the error bars are about ±100 to ±175: close
> neighbours are not separated.

- **Date / host:** 2026-12-05 20:38 to 2026-12-06 02:41 UTC (6 hours 2 minutes), the Windows workstation (Windows 11, Ryzen 7 5700X); `scripts/windows/match.ps1 roundrobin` from the clean commit `c90869a` on `main`, started by a local run script that also installed the engines and rated the games
- **Raw games:** `2026-12-06-roundrobin-baseline4.pgn` (6,210 games, 13,867,014 bytes, **not committed**: `*.pgn` is git-ignored; kept locally)
- **SHA-256 of the PGN:** `a781ca411a43b9db92cd3a6c353859992deff8ea1235d34d33aa840ef27aa222` (the same value is in the run notes)
- **Run record kept locally, not committed:** the run notes (the full `cutechess-cli` command, tool version, SHA-256 of every engine binary, start and end), the log, and a copy of the engine list as it was for the run
- **Ordo output:** [`ladder-Baseline-4-ratings.txt`](ladder-Baseline-4-ratings.txt) (line endings changed to LF) and [`ladder-Baseline-4-ratings.csv`](ladder-Baseline-4-ratings.csv), otherwise copied unchanged

## What changed since Baseline 3

- **Nine engines added:** Inanis 1.6.0, Wahoo 4.0.0, Pounce 3.0.0, Simbelmyne 1.10.0, Svart 6 and Mantissa 3.7.2 near Vyvræl 0.4.0, and Carp 3.0.1, Black Marlin 9.0 and Koivisto 9.0 higher up, where Baseline 3 had gaps of about 130 to 250 points.
- **Seven entries retired** (the maintainer, 2026-12-05): the low limited settings Arasan 26.1-1500 and CT800 1.46-1200, -1500 and -1800, and Nostradamus 0.4, four of which fell 143 to 447 points whenever `UCI_Elo`'s calibration games were added (CT800 1.46-1800 rated below its own 1500 setting), and Rustic Alpha 1.5 and 2.4 as duplicate rungs. The controlled low rungs stay: Stockfish 19-1320 and -1500 and Rodent IV-1600 and -2000. Baseline 3's record keeps the retired names.
- **The Vyvræl builds are the four releases from 0.1.0 to 0.4.0,** all their released `avx2` files. The two 0.1.0 alphas left (the same strength as 0.1.0), and 0.2.0 is now its released file where Baseline 3 had a hand build.
- **Three rounds instead of two:** six games a pairing and 270 an engine, against four and 172. The error bars are about two fifths smaller (±101 to ±176 against ±170 to ±260); the extra games account for about half of that, the retired low rungs for the rest.
- **46 engines** in all (42 ladder entries from 34 engine versions, and 4 Vyvræl): 1,035 pairings, 6,210 games.
- **Every engine kept from Baseline 3 is the same file,** by SHA-256, except Vyvræl 0.2.0 (see above).
- **Move overhead:** of the nine new engines Inanis 1.6.0 and Mantissa 3.7.2 (`Move Overhead`), Wahoo 4.0.0 (`Overhead`) and Koivisto 9.0 (`MoveOverhead`) have the option and got 30 ms; the other five play with their own margin. None of them lost on time.

## Setup

| Item | Value |
|---|---|
| Format | Round robin, 3 rounds, 2 games per encounter with sides swapped, each opening played twice |
| Games | 6,210 (46 engines, 1,035 pairings, 6 games per pairing, 270 games per engine) |
| Command | `match.ps1 roundrobin -Build "Vyvrael 0.1.0=...","Vyvrael 0.2.0=...","Vyvrael 0.3.0=...","Vyvrael 0.4.0=..." -Rounds 3 -Seed 20261206 -Deterministic -Label baseline4`; the full `cutechess-cli` command is in the run notes |
| Time control | 10+0.1, pondering off |
| Openings | `UHO_Lichess_4852_v1.epd` (SHA-256 `7a7f6470615a69c6cf23d565417701d38732876f480af90d67b42abade35644a`), random order fixed by `-srand 20261206`, EPD positions; 3,105 openings, each played twice; no book, no tablebases |
| Draw adjudication | move 34, 10 moves, within 20 cp |
| Resign adjudication | 3 moves, 700 cp, two-sided |
| Engine options | Hash 64 MB for every engine (`-each`; Blunder 4.0.0 and MinimalChess 0.4.1 have no such option), Threads 1 where the engine has it, a move overhead of 30 ms where the engine list has the option (Stockfish, Arasan, Reckless, Stash, Ethereal, both Inanis, Wahoo `Overhead`, Mantissa, Koivisto, Rodent `TimeBuffer`, CT800 `Move Overhead [ms]`), books and tablebases off |
| Vyvræl options | Threads 1, Hash 64 MB, `Seed=822286742` and `Variety=0` (`-Deterministic`), everything else at its default (0.4.0 with its network, `UseNNUE` on) |
| Concurrency | 6 games at once on 8 physical cores |
| Tools | `cutechess-cli` 1.5.1; Ordo 1.2.6 (`ordo-win64.exe`, SHA-256 `219be7081e63653c403ac4a0d8c0eecbab31116f4f67028d9d817b8290c9c6eb`) |
| Outcomes | 2,961 White wins, 2,821 Black wins, 428 draws; 5,639 games ended by adjudication (5,522 wins, 117 draws), 259 by mate, 311 by a normal draw (206 repetition, 52 insufficient material, 50 fifty moves, 3 stalemate), 1 on time |
| Failures | One loss on time: MinimalChess 0.6 as Black against Velvet 1.0.0, game 5,888, counted as played. No illegal move, crash or stall. No Vyvræl build lost on time. `cutechess-cli` printed "Destroyed while process is still running" 103 times and ended five engine processes itself ("Terminating process") between games, with no result affected, as in earlier runs |

Strength-limited entries are one binary with a nominal `UCI_Elo` equal to the name suffix and `UCI_LimitStrength` on: Stockfish 19-1320/1500/1800/2000/2200/2400 and Rodent IV-1600/2000. The number is a label, not a measured rating.

## The Vyvræl builds

| Name in the games | File | Search | Median depth a move here |
|---|---|---|--:|
| Vyvrael 0.1.0 | the released `avx2` file of 0.1.0 | the plain search of before milestone 7 | 4 |
| Vyvrael 0.2.0 | the released `avx2` file of 0.2.0 | milestone 7's search, hand-crafted evaluation | 13 |
| Vyvrael 0.3.0 | the released `avx2` file of 0.3.0 | 0.2.0's search made faster, with six more techniques each accepted by an SPRT; hand-crafted evaluation | 15 |
| Vyvrael 0.4.0 | the released `avx2` file of 0.4.0 | 0.3.0's search with the network `vyvrael-40` | 14 |

The depth is the median of the depths the builds reported for their own moves in these games. SHA-256 of each file is under "Engine binaries".

Among themselves, of six games each (the row's points):

| | 0.1.0 | 0.2.0 | 0.3.0 | 0.4.0 |
|---|--:|--:|--:|--:|
| **0.1.0** | - | 0.0 | 0.0 | 0.0 |
| **0.2.0** | 6.0 | - | 3.0 | 0.5 |
| **0.3.0** | 6.0 | 3.0 | - | 0.0 |
| **0.4.0** | 6.0 | 5.5 | 6.0 | - |

## Result (Ordo)

Command, through `scripts/windows/rate.ps1`: `ordo -a 0 -A "Stockfish 19" -W -s 500 -p <the PGN> -o ... -c ...` (Ordo 1.2.6). Ratings are relative to Stockfish 19 = 0, not CCRL or FIDE Elo. New engines are marked *new*.

| # | Engine | Rating | Error | Points /270 |
|--:|---|--:|--:|--:|
| 1 | Stockfish 19 | 0.0 | - | 257.5 |
| 2 | Viridithas 20 | -39.8 | 106.2 | 255.0 |
| 3 | Reckless 0.9.0 | -62.0 | 108.0 | 253.5 |
| 4 | Koivisto 9.0 *new* | -142.8 | 110.0 | 247.5 |
| 5 | Arasan 26.1 | -225.9 | 102.6 | 240.5 |
| 6 | Black Marlin 9.0 *new* | -231.5 | 104.9 | 240.0 |
| 7 | Carp 3.0.1 *new* | -370.9 | 107.1 | 226.5 |
| 8 | Stash 37.0 | -436.3 | 104.7 | 219.5 |
| 9 | Ethereal 12.75 | -472.0 | 101.7 | 215.5 |
| 10 | Princhess 0.22.0 | -511.2 | 101.1 | 211.0 |
| 11 | Weiss 2.0 | -553.7 | 108.7 | 206.0 |
| 12 | Pounce 3.0.0 *new* | -628.2 | 106.6 | 197.0 |
| 13 | Svart 6 *new* | -636.4 | 107.7 | 196.0 |
| 14 | Mantissa 3.7.2 *new* | -656.8 | 107.6 | 193.5 |
| 15 | Simbelmyne 1.10.0 *new* | -681.2 | 106.3 | 190.5 |
| 16 | Inanis 1.6.0 *new* | -709.6 | 102.1 | 187.0 |
| 17 | Wahoo 4.0.0 *new* | -807.5 | 108.1 | 175.0 |
| 18 | Orion 1.1 | -832.2 | 107.2 | 172.0 |
| 19 | Rodent IV | -877.7 | 107.6 | 166.5 |
| 20 | **Vyvrael 0.4.0** | **-910.9** | **110.3** | **162.5** |
| 21 | CT800 1.46 | -1145.3 | 114.7 | 133.5 |
| 22 | Fruit 2.1 | -1156.8 | 112.8 | 132.0 |
| 23 | Inanis 1.0.1 | -1156.8 | 110.3 | 132.0 |
| 24 | Blunder 7.6.0 | -1175.8 | 111.3 | 129.5 |
| 25 | Tantabus 2.0.0 | -1202.0 | 111.5 | 126.0 |
| 26 | Velvet 1.0.0 | -1246.2 | 111.4 | 120.0 |
| 27 | MinimalChess 0.6 | -1314.5 | 109.7 | 110.5 |
| 28 | Blunder 7.1.0 | -1335.7 | 108.9 | 107.5 |
| 29 | **Vyvrael 0.3.0** | **-1419.7** | **113.5** | **95.5** |
| 30 | Stockfish 19-2400 | -1444.0 | 115.6 | 92.0 |
| 31 | Tantabus 1.0.2 | -1475.4 | 113.0 | 87.5 |
| 32 | **Vyvrael 0.2.0** | **-1500.0** | **114.9** | **84.0** |
| 33 | MinimalChess 0.5 | -1514.1 | 110.7 | 82.0 |
| 34 | Stockfish 19-2200 | -1549.7 | 114.1 | 77.0 |
| 35 | Blunder 5.0.0 | -1586.0 | 118.2 | 72.0 |
| 36 | Vice 1.1 | -1597.1 | 114.0 | 70.5 |
| 37 | Stockfish 19-2000 | -1673.5 | 117.8 | 60.5 |
| 38 | Rustic Alpha 3.0.6 | -1705.8 | 118.9 | 56.5 |
| 39 | MinimalChess 0.4.1 | -1735.2 | 121.7 | 53.0 |
| 40 | Stockfish 19-1800 | -1748.1 | 119.9 | 51.5 |
| 41 | Blunder 4.0.0 | -1841.1 | 125.7 | 41.5 |
| 42 | **Vyvrael 0.1.0** | **-2039.6** | **129.1** | **24.5** |
| 43 | Rodent IV-2000 | -2046.5 | 132.7 | 24.0 |
| 44 | Stockfish 19-1500 | -2152.8 | 141.4 | 17.0 |
| 45 | Rodent IV-1600 | -2243.2 | 145.3 | 12.0 |
| 46 | Stockfish 19-1320 | -2396.3 | 175.8 | 5.5 |

White advantage reported by Ordo: 7.90 ± 2.66. Observed draw rate: 6.9 % (428/6,210).

## The new engines against the proposal

The proposal placed each new engine from its CCRL Blitz rating with a fit to Baseline 3's scale. Where they landed:

| Engine | Expected | Rated | Difference |
|---|--:|--:|--:|
| Koivisto 9.0 | about -200 | -142.8 | +57 |
| Black Marlin 9.0 | about -250 | -231.5 | +19 |
| Carp 3.0.1 | about -330 | -370.9 | -41 |
| Mantissa 3.7.2 | about -600 | -656.8 | -57 |
| Svart 6 | about -670 | -636.4 | +34 |
| Simbelmyne 1.10.0 | about -690 | -681.2 | +9 |
| Pounce 3.0.0 | about -710 | -628.2 | +82 |
| Wahoo 4.0.0 | about -875 | -807.5 | +68 |
| Inanis 1.6.0 | about -880 | -709.6 | +170 |

Eight of the nine landed within 82 points of their place, inside their error bars. Inanis 1.6.0 rated 170 points above it. The proposal's order of the six near Vyvræl did not hold exactly: Pounce came first of the six, Svart rated above Mantissa, and Inanis above Wahoo (rated order: Pounce, Svart, Mantissa, Simbelmyne, Inanis, Wahoo).

## Compared with Baseline 3

- **The order holds.** Across the 35 entries in both baselines the order agrees closely (Spearman rank correlation 0.996). The first three are the same engines (Reckless 0.9.0 and Viridithas 20 swapped places, 22 points apart here), and no entry moved more than two places among the 35: Stash 37.0 (seventh to fifth of them) and Stockfish 19-2400 (21st to 19th) rose two, and Inanis 1.0.1 (eleventh to thirteenth) and Vyvræl 0.2.0 (19th to 21st) fell two.
- **All but four entries moved less than 90 points;** Stockfish 19-2000 (-119), Stash 37.0 (+108), Inanis 1.0.1 (-105) and Stockfish 19-2200 (-91) moved more. Magnitudes cannot be compared between the ladders, only orders: the scale changes with the engines in the run.
- **The low end is lower again.** With the weakest entries gone, the remaining low rungs lost the games they used to win against them: Stockfish 19-1320 is at -2,396 against -2,335 in Baseline 3, Rodent IV-1600 at -2,243 against -2,172.
- **Vyvræl 0.2.0 is another file,** the released one, and rated 81 points lower than Baseline 3's hand build, within the error bars.

## How to read this

- **Use the order, not the magnitudes.** Many pairings were lopsided (Stockfish 19 scored 95 %), so Ordo's scale is stretched: the total spread of about 2,400 points says more about that than about the engines.
- **Close neighbours are not separated.** The error bars are ±101 to ±176 against a far-off anchor. Vyvræl 0.4.0, Rodent IV, Orion 1.1 and Wahoo 4.0.0 lie within 104 points and 12.5 game points of one another; Vyvræl 0.3.0, Stockfish 19-2400, Tantabus 1.0.2 and Vyvræl 0.2.0 within 81 points and 11.5 game points.
- **Six games per pairing say nothing about a single pairing.** The table is built from 270 games per engine spread over 45 opponents. A result such as 6-0 between two neighbours is not a measurement of that pair; the builds' table above is six games each.
- **Vyvræl 0.2.0 and 0.3.0 are not separated here** (80 points apart, inside the error bars, and 3-3 in their six games). Their own head to head is the better measure: 0.3.0 scored 81.3% against 0.2.0 over 400 games ([results-0.3.0.md](results-0.3.0.md)). Six games between two builds say little.
- **Vyvræl 0.4.0 is rated -910.9, the same number as in 0.4.0's own measurement on Baseline 3** (-910.9 in the merged calibration run). That is a coincidence of two scales, not a confirmation: the numbers of the two ladders cannot be compared.
- **Nominal `UCI_Elo` is not strength.** At 10+0.1 the limited entries do not match their labels.
- Ordo's "draw rate (equal opponents) = 50 %" line is a default, not a measurement; the observed draw rate was 6.9 %.
- Ordo's error values come from a random simulation (`-s 500`) and may differ slightly when re-run; the ratings themselves should not.
- **Not comparable with results from another machine or other settings.**

## Using the ladder for Vyvræl

By the places in the table, not by the six games of any one pairing:

| Use | Opponents |
|---|---|
| Near Vyvræl 0.4.0 (within about 250 points) | Simbelmyne 1.10.0, Inanis 1.6.0, Wahoo 4.0.0, Orion 1.1, Rodent IV, CT800 1.46, Fruit 2.1, Inanis 1.0.1 |
| Above, to grow into | Pounce 3.0.0, Svart 6, Mantissa 3.7.2, Weiss 2.0, Princhess 0.22.0, Ethereal 12.75, Stash 37.0, then Carp 3.0.1 |
| Below, still of use | Blunder 7.6.0, Tantabus 2.0.0, Velvet 1.0.0, MinimalChess 0.6, Blunder 7.1.0 |
| Far below (more than 400 points and 60 game points lower) | every entry from Stockfish 19-2400 down, and the earlier Vyvræl builds |

A gauntlet, for a later build or for a `UCI_Elo` setting, keeps Hash, Threads, the move overhead, the time control and the openings of this run, and is rated together with this run's games in one Ordo run (`-a 0 -A "Stockfish 19"`), so its number sits on this ladder's scale. Do not merge games played with other settings, or an earlier ladder's games, into that rating.

## What comes next

- **The option 3 check passed** ([`proposals/baseline-4.md`](../proposals/baseline-4.md), "Pass or fail for option 3"): the thirteen settings of `UCI_Elo` in 0.4.0's table were played again by the released 0.4.0 file against this ladder on 2026-12-08 (4,880 games) and rated together with this run. Every setting scored 10% to 90% against three or more opponents, and Stockfish 19-1320 and -1500 moved -1.2 and +31.1 points. The maintainer chose to play all thirteen settings, not only the low ones, so that every number of `UCI_Elo` could move to this ladder's scale (2026-12-08).
- **`UCI_Elo` is on this ladder's scale from 2026-12-10:** 850 to 2030, default 1360 ([`TESTING.md`](../TESTING.md), "Calibration of `UCI_Elo` against Ladder Baseline 4 (2026-12-08)"; [UCI.md](../UCI.md)).

## Engine binaries

SHA-256 of each executable at the time of the run, from the run notes. Entries that share a binary differ only in options.

| Names | File | SHA-256 |
|---|---|---|
| Vyvrael 0.1.0 | `vyvrael-0.1.0-avx2.exe` | `85e7b42458953470bdb0315e5c038fd5d973db27638c6256b9b314c2e4ff7174` |
| Vyvrael 0.2.0 | `vyvrael-0.2.0-avx2.exe` | `6e8ec613f0fe2fd2a565db130c37cd1bd1fe6ae3458c54a21428157680e705da` |
| Vyvrael 0.3.0 | `vyvrael-0.3.0-avx2.exe` | `f77e4ba20d4734b15ee2ac9fe0eb63bc20c69cb0a4dc2a1a0c30ef68a9e91b66` |
| Vyvrael 0.4.0 | `vyvrael-0.4.0-avx2.exe` | `d9d0f175972e8c1d0b7b57580a16a9a1fa297a4d0e92a6ddbe965f4132051988` |
| Stockfish 19, Stockfish 19-2400, -2200, -2000, -1800, -1500, -1320 | `stockfish-windows-x86-64-universal.exe` | `45bc8e4969147db9c2eb533810637994619bff0eacc81ccfd9854394901bcbd0` |
| Viridithas 20 | `viridithas-20-win-x86-64-v3.exe` | `c7fa86b2b46fe1c34b0ea3715ad3b4a61d3d984ec63d50b1d6b4f187332fbc51` |
| Reckless 0.9.0 | `reckless-windows-avx2.exe` | `b74ead5648cfa7a7a9f51d04566cf00f56dcf90dacd1252990906223bf1891b8` |
| Koivisto 9.0 | `Koivisto_9.0-windows-avx2-pgo.exe` | `9fcea126ed7dc882718bd22804d6c1227377009cd24fb983a1694a6d625e443e` |
| Arasan 26.1 | `arasanx-64-avx2-bmi2.exe` | `cca0e46c7a1d18d4fe407827d96da2f02753e29ac62dc6748a6fbf83ca7985e0` |
| Black Marlin 9.0 | `blackmarlin-windows-x86-64-v3.exe` | `9fbc60c2b73fd68ca28fd357a3145c79844cd88fa0430918466147961a756748` |
| Carp 3.0.1 | `carp-v3.0.1-win-x86_64-V3.exe` | `cf1d3426ad785cf34e8536d3051222fe1c1d2429459674b18b9e39f60d6bc8b9` |
| Stash 37.0 | `stash-37.0-windows-x86_64-bmi2.exe` | `7cd0e8bb0bf48e819e4acf3fe9323a51e9e5b1813d073ff295d802fcd8fd7bb3` |
| Ethereal 12.75 | `Ethereal12.75-x64-pext-avx2.exe` | `22f12797fd43e220047b41c2f6373a20cabd893895a6e0a3c273339b911430e2` |
| Princhess 0.22.0 | `princhess.exe` | `7a95e41985483b8689e77cb32ff4687f41f56f91317b9615fa5c2edeabc09b81` |
| Weiss 2.0 | `weiss-pext.exe` | `5bc2262139ae0712b8589c95b0cd343d536cf22a9a6ca4ab98e73c03ce8f0eed` |
| Pounce 3.0.0 | `pounce-windows-x86_64-v3.0.0.exe` | `052bb1962e45c8dcb847e73c28c560324714d02aa7fd1409bd55ca56b866a0e2` |
| Svart 6 | `svart6-x86_64-win-v3.exe` | `f97d898671e27af36c94115f8ad216389bbee9b345cf25cd00ad16869e4ef7b9` |
| Mantissa 3.7.2 | `mantissa-3.7.2-windows-avx2.exe` | `bd6a2c7acb1a71919c91247325c864b8a757b49893b1890b22acac3c8d4c7463` |
| Simbelmyne 1.10.0 | `simbelmyne-v1.10.0-x86_64-v3.exe` | `9206b0437947edb38b422e71fd0989c249f4f2c9dfdd427868c491feda2d5d8a` |
| Inanis 1.6.0 | `inanis.exe` (from the `popcnt_bmi2` zip) | `49263d0e678def89c051846e970ab681a0728bd8d8e5fe84c9aa8f81114e0d0e` |
| Wahoo 4.0.0 | `wahoo_v4-x86_64-win-v3.exe` | `e5f95cd18d1498d9269cfa58cc42ae8dbda644f32ab9f625a90a61fa93aaa3b0` |
| Orion 1.1 | `orion64-v1.1-pop-avx.exe` | `712ba9848e84c9a7e92eb84553f6e56e4a6241e0d2f7ade86f5a18ed9ecf9083` |
| Rodent IV, Rodent IV-2000, Rodent IV-1600 | `rodent-iv-x64.exe` | `39c879b2dfdaf0252e94db547397d95422fee76ea8bafa584bfdc03e4d648de5` |
| CT800 1.46 | `CT800_V1.46_x64.exe` | `dc0c1f6e49c56898815c5232b0d05db39412428597b66c14fc1b6c7b43d9405c` |
| Fruit 2.1 | `fruit_21.exe` | `7f321a960887af6c52b5768a2c5b5a85720358398a8790fd8deb281fe2cb2565` |
| Inanis 1.0.1 | `inanis.exe` | `4e3ed4dafd1c39a66f873f2a7f0ac7f4bb99f1fb0db7cb0aeeb8b33939493bda` |
| Blunder 7.6.0 | `blunder-windows.exe` | `15c76fe1bf16d1f35ce1173c74788588dcd01dac59b5bc5353c67de1c2c19ac6` |
| Tantabus 2.0.0 | `tantabus-windows-2019-x86-64-v3.exe` | `8c343ed1797c923b34870fb0b52d1f88699a68e329c38135b211782fa20f864e` |
| Velvet 1.0.0 | `velvet-v1.0.0-x86_64-modern.exe` | `338d7d0606dc40097e373251e414f9d9b56c6ab9095367cd92f62ec18d41b163` |
| MinimalChess 0.6 | `MinimalChessEngine.exe` | `99623e8fbf07fe91586cd612b3dc3041dabf1652e8954a6dcf68eaa6ee58d4e2` |
| Blunder 7.1.0 | `blunder.exe` | `f9ac2cf20040afb626d526e2e71683163abf1f1707e29ea7cb655115ff61fc23` |
| Tantabus 1.0.2 | `tantabus-windows-2019-x86-64-v3.exe` | `5da552a4459e52e0df37186cf0f7298e8f1bab936be2a1dcf5bf8c129074cfd0` |
| MinimalChess 0.5 | `MinimalChessEngine.exe` | `bf1e8a542e1040771f72d0dc53d6ebe4198b3a9bce1af2f35640a63d18ac6496` |
| Blunder 5.0.0 | `blunder.exe` | `715d196e0bb1cb04be8693c97c3f1680a8b16a8e2e9e7a74cda16c008e0ae923` |
| Vice 1.1 | `vice11_win32.exe` | `92827b547b32b7a71b28ec41c99bf1f6aaaf17fa5bb3265232bb015fb5f93a8a` |
| Rustic Alpha 3.0.6 | `rustic-alpha-3.0.6-win64.exe` | `fa8c651196c05bfd670c25fbad3712983eb85fc29d68593f7ee841ce5ec2f95e` |
| MinimalChess 0.4.1 | `MinimalChessEngine.exe` | `55147a2ae5c2e8d3dfe86e9d392740cc091c112b21f16b57329341a67e30bfc6` |
| Blunder 4.0.0 | `blunder.exe` | `3af0456db698d937d9982770b6b1980671cddb60441705f3d7db62562b51b648` |
