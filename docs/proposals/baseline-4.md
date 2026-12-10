# Proposal: Ladder Baseline 4

Status: **accepted by the maintainer on 2026-12-05.** The removals and
the low-range plan are her decisions. She signed off the open points
below as recommended, except the rounds: **3 rounds**, not 2. So
Baseline 4 has all nine additions, keeps Rodent IV-1600, keeps the toy
list as proposed and uses the suggested thresholds. The maintainer runs
the round robin.

**Played on 2026-12-06** (6,210 games): the record is
[`testing/ladder-Baseline-4.md`](../testing/ladder-Baseline-4.md), and
Baseline 4 is the reference ladder from 2026-12-08. **Option 3 passed**
on the calibration games, played on 2026-12-08 for all thirteen
settings of `UCI_Elo` (the maintainer's choice): every setting scored
10 to 90% against three or more opponents, and Stockfish 19-1320 and
-1500 moved -1.2 and +31.1 points. Option 1 is not needed, and
`UCI_Elo` is on Baseline 4's scale from 2026-12-10 (`docs/TESTING.md`,
"Calibration of `UCI_Elo` against Ladder Baseline 4 (2026-12-08)").

## Why a new baseline

[Ladder Baseline 3](../testing/ladder-Baseline-3.md) was built for 0.2.0.
Two things have changed since then:

- **Its top is thin above Vyvræl.** In the 0.4.0 games
  ([`results-0.4.0-ratings.txt`](../testing/results-0.4.0-ratings.txt)),
  Vyvræl 0.4.0 rates -910. The rungs above it are Orion 1.1 (-780),
  Weiss 2.0 (-627), Princhess (-552), Ethereal (-515) and Stash (-492),
  then nothing until Arasan 26.1 (-260), Viridithas (-76), Reckless (-20)
  and Stockfish 19 (0). The gaps of 130 to 230 points next to Vyvræl
  are where the next releases will land.
- **Its bottom rungs do not hold their places.** The rungs below about
  -2000 anchor `UCI_Elo` 930 to 1500. When the calibration games were
  added for 0.4.0, the four weakest fell 140 to 320 points. CT800's and
  Arasan's limited settings and Nostradamus play erratically enough that
  four games a pairing cannot place them.

## The maintainer's decisions (2026-12-05)

1. **Remove the low limited entries and the toy engines** "at the very
   least".
2. **Option 3 for `UCI_Elo`'s low range:** keep only the controlled low
   rungs, Stockfish 19-1320, Stockfish 19-1500 and Rodent IV-2000. These
   go: CT800 1.46-1200, CT800 1.46-1500, CT800 1.46-1800, Arasan 26.1-1500
   and Nostradamus 0.4.
3. **Option 1 as the backup:** if option 3 does not work (see "Pass or
   fail for option 3"), raise the `UCI_Elo` floor to the lowest setting
   the new ladder can place. That is a breaking change to the option's
   range, with its own CHANGELOG entry and a `docs/UCI.md` update.
4. **Toy engines stay if they are useful.** The test I propose for
   "useful": the engine was a `UCI_Elo` calibration opponent in 0.4.0,
   or it is the only engine within about 60 Ordo points of its place.

## Removals

| Engine | Ordo in 0.4.0 | Reason |
|---|--:|---|
| CT800 1.46-1200 | -2833 | Decision 2 |
| Arasan 26.1-1500 | -2731 | Decision 2 |
| CT800 1.46-1800 | -2527 | Decision 2; it also rates below its own 1500 setting |
| CT800 1.46-1500 | -2469 | Decision 2 |
| Nostradamus 0.4 | -2338 | Decision 2; it reports no evaluation |
| Rustic Alpha 1.5 | -1829 | Toy test: Blunder 4.0.0 is 6 points away, and it was not a calibration opponent |
| Rustic Alpha 2.4 | -1774 | Toy test: Rustic Alpha 3.0.6 is 27 points away, and it was not a calibration opponent |
| Vyvræl 0.1.0-a1 | -2055 | Same strength as 0.1.0 (20 points), a plain build of an older search |
| Vyvræl 0.1.0-a2 | -2069 | Same search as 0.1.0 (bench 16,611,416 nodes) |

Kept by the toy test: Vice 1.1, MinimalChess 0.4.1 and 0.5, and Rustic
Alpha 3.0.6 (all calibration opponents in 0.4.0), and Blunder 4.0.0
(a calibration opponent, and 6 points from the next engine).

CT800 1.46 at full strength (-1196) stays: only its limited settings go.
The engines leave the installer's ladder through the `RETIRED` table in
`scripts/ladder_engines.py`, as Arasan 26.1-1800 did, so Baseline 3's
record still names them.

## The Vyvræl builds

| Build | In Baseline 4 | Why |
|---|---|---|
| 0.1.0 (`avx2`) | yes | The plain search, a fixed point at the bottom |
| 0.2.0 (`avx2`) | yes | Milestone 7's search |
| 0.3.0 (`avx2`) | yes, new | The last release with the hand-crafted evaluation |
| 0.4.0 (`avx2`) | yes, new | The current release, the first with the network |
| 0.1.0-a1, 0.1.0-a2 | no | See "Removals" |

All four are released `avx2` files, so the run needs no hand build.

## Candidate additions

The places come from the research's fit of CCRL Blitz (single CPU) to
this ladder's Ordo scale:

- From Vice to Orion (CCRL about 1980 to 3170): Ordo ≈ 0.7315 × CCRL −
  3138, residual SD about 44.
- Above Orion the ladder spreads out: Ordo ≈ −780 + 1.25 × (CCRL − 3166).
  This rule is rough. It placed Arasan 26.1 125 points too high, though
  Arasan's CCRL rating is provisional.

Every candidate below was checked on primary sources by a second agent:
licence, official binaries for Windows x86-64 and Linux x86-64 without
AVX-512, UCI, and the CCRL rating of that exact version. Binary file
SHA-256 values are not fetched yet: the installer change records them.

### Near Vyvræl: -910 to -492 (the priority)

| Engine | Tag | CCRL Blitz | Expected Ordo | Licence | Binaries (Windows / Linux) | Notes |
|---|---|--:|--:|---|---|---|
| Inanis 1.6.0 | `v1.6.0` | 3091 | about -880 | GPL-3.0 | `inanis_1.6.0_windows_64bit_x86-64_popcnt_bmi2.zip` / `..._linux_64bit_...` (zips) | A newer version of the ladder's Inanis 1.0.1; has a move-overhead option |
| Wahoo 4.0.0 | `4.0.0` | 3095 | about -875 | MIT | `wahoo_v4-x86_64-win-v3.exe` / `wahoo_v4-x86_64-linux-v3` | Not the v4 files (AVX-512) |
| Pounce 3.0.0 | `v3.0.0` | 3221 | about -710 | MIT | `pounce-windows-x86_64-v3.0.0.exe` / `pounce-linux-x86_64-avx2-v3.0.0` | Each file has a published `.sha256` |
| Simbelmyne 1.10.0 | `v1.10.0` | 3238 | about -690 | GPL-3.0 | `simbelmyne-v1.10.0-x86_64-v3.exe` / `simbelmyne-v1.10.0-x86_64-v3` | `checksums.txt` published |
| Svart 6 | `v6.0.0` | 3255 | about -670 | MIT | `svart6-x86_64-win-v3.exe` / `svart6-x86_64-linux-v3` | Not the v4 files (AVX-512) |
| Mantissa 3.7.2 | `v3.7.2` | 3312 | about -600 | GPL-3.0 | `mantissa-3.7.2-windows-avx2.exe` / `mantissa-3.7.2-linux-avx2` | Fills the gap from Weiss to Stash |

Left out of this band: Jackknife 2.0.0 (no Linux binary, so the Linux
machine could not run it) and Zevra 2.7 (one combined zip whose member
names are unconfirmed, with a net file that must sit beside the binary).
Zevra could replace Mantissa if wanted.

### Upper ladder: -492 to -76

| Engine | Tag | CCRL Blitz | Expected Ordo | Licence | Binaries (Windows / Linux) | Notes |
|---|---|--:|--:|---|---|---|
| Carp 3.0.1 | `v3.0.1` | 3525 | about -330 | GPL-3.0 | `carp-v3.0.1-win-x86_64-V3.exe` / `carp-v3.0.1-linux-x86_64-V3` | Syzygy removed from the release files |
| Black Marlin 9.0 | `9.0` | 3590 | about -250 | GPL-3.0 | `blackmarlin-windows-x86-64-v3.exe` / `blackmarlin-linux-x86-64-v3` | |
| Koivisto 9.0 | `v9.0` | 3632 | about -200 | GPL-3.0-or-later | `Koivisto_9.0-windows-avx2-pgo.exe` / `Koivisto_9.0-linux-avx2-pgo` | |

Also verified, not proposed now: Patricia 5.1 (MIT, CCRL 3570 from only
32 games), Velvet 8.1.1 (GPL-3.0-or-later, CCRL 3647; its `UCI_Elo` runs
from 1225 to 3000, which may help KI-14 later), Avalanche 5.0.0
(GPL-3.0-only, 3662) and Halogen 16 (GPL-3.0, 3721). The top band
matters less until Vyvræl gets near it.

### The bottom

The research looked for full-strength engines below -1850, to place
`UCI_Elo` without limited settings. None suits:

- Belofte 2.1.9 (GPL-2.0-only, CCRL 1152), Dragontooth 0.2 (GPL-3.0,
  1051), Shallow Blue 2.0.0 (MIT, 1577, no Linux binary) and Pulse 1.7.3
  (MIT, about 1510, a time-management risk at 10+0.1) are verified, but
  the fit does not hold below about CCRL 1980: the ladder compresses
  there, so their places cannot be predicted.
- Fairy-Stockfish's limited settings use the same weakening as
  Stockfish's, so they would not be independent rungs.
- Maia has no CCRL rating and no Linux lc0 binary.

So I propose none, and the low range rests on option 3 and its backup.

## Size and run time

| | Engines | Games (2 rounds) | Estimated time at concurrency 6 |
|---|--:|--:|---|
| Baseline 3 | 44 | 3,784 | 3 h 12 min (measured) |
| Baseline 4 as proposed | 46 | 4,140 | about 3.5 h |
| Baseline 4 without the upper three | 43 | 3,612 | about 3 h |
| **Baseline 4 as accepted (3 rounds)** | 46 | 6,210 | about 5.5 h |

The count: 44 − 9 removed + 2 Vyvræl builds added = 37, plus 6 near and
3 upper = 46, with Rodent IV-1600 kept. A round robin of n engines and
r rounds plays n × (n − 1) × r games: 6 games a pairing and 270 games
an engine with 3 rounds. Stronger engines play longer games, so the
estimate may run over.

Everything else stays as in Baseline 3 apart from the rounds: 10+0.1, the UHO file, the same
adjudication, Hash 64 MB, Threads 1, the anchor Stockfish 19 = 0, a
fixed `-Seed` and `-Deterministic`.

## Pass or fail for option 3

After the round robin, the calibration games for `UCI_Elo` are played
against the remaining low rungs, as for 0.4.0, and rated together with
the round robin. Option 3 passes when both hold:

1. Each low `UCI_Elo` setting that is calibrated scores between 10% and
   90% against at least two rungs.
2. Stockfish 19-1320 and Stockfish 19-1500 each move 80 Ordo points or
   less when the calibration games are added to the round robin.

If a setting fails, option 1 applies: the floor rises to the lowest
setting that passes. These thresholds are my suggestion.

## Open points for the maintainer

Settled on 2026-12-05: 1 yes, 2 keep, 3 all nine, 4 yes, 5 three rounds.

1. The toy list: keep Vice 1.1, MinimalChess 0.4.1 and 0.5, Rustic Alpha
   3.0.6 and Blunder 4.0.0; drop Rustic Alpha 1.5 and 2.4.
2. Rodent IV-1600 (-2233): keep it as a fourth low rung, or drop it with
   the other limited entries. I suggest keeping it: it is a controlled
   setting of the same engine as Rodent IV-2000, and option 3 needs two
   rungs near each low setting.
3. The additions: all nine, the six near Vyvræl only, or another set.
4. The pass/fail thresholds above.
5. Rounds: 2 as in Baseline 3, or more to shrink the error bars.

## After sign-off

1. A `tooling/baseline-4` commit per engine change in
   `scripts/ladder_engines.py` (pins for both systems), with
   `docs/TESTING.md` and `docs/DEPENDENCIES.md` kept in step.
2. The maintainer installs the engines on the Windows workstation and
   runs the round robin.
3. `docs/testing/ladder-Baseline-4.md` with the result, then the option 3
   check.
