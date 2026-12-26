# Tuning run 1: the search's numbers

The first run of `vyvrael-data tune` (milestone 11), started by the maintainer
on 2026-12-25 on the Windows workstation with 14 threads. It took 8 hours and
9 minutes, and was not interrupted. The method is in
[ARCHITECTURE.md](../ARCHITECTURE.md), "Data tooling"; the command in
[TESTING.md](../TESTING.md), "Tuning the search's numbers".

The program was built from `753e89a` for `x86-64-v3` with the feature `tune`
(SHA-256 begins `06ce10418f27`).

## The numbers

What each means is in `src/search/tune.rs`. The engine uses the rounded value.

| Number | Before | After | Unrounded |
| --- | --- | --- | --- |
| `LmrBase` | 75 | 79 | 79.079 |
| `LmrDivisor` | 225 | 219 | 219.177 |
| `LmpBase` | 300 | 491 | 490.582 |
| `LmpFactor` | 100 | 150 | 149.840 |
| `FpBase` | 100 | 98 | 98.093 |
| `FpMargin` | 100 | 67 | 66.892 |
| `SeeQuiet` | 50 | 40 | 39.729 |
| `SeeNoisy` | 100 | 105 | 104.709 |
| `RfpMargin` | 100 | 101 | 100.995 |
| `RfpImproving` | 50 | 56 | 56.037 |
| `NullBase` | 200 | 212 | 211.611 |
| `NullSlope` | 25 | 29 | 29.363 |
| `SingularMargin` | 200 | 215 | 215.319 |
| `AspirationWindow` | 25 | 23 | 23.063 |
| `DeltaMargin` | 200 | 207 | 207.432 |
| `BonusFactor` | 16 | 19 | 18.866 |
| `BonusMax` | 1,200 | 1,176 | 1175.952 |

The largest moves are in the prunings near the horizon: late move pruning
skips fewer moves than before, futility pruning and the pruning of quiet moves
by exchange skip more.

## Accepted by

Two SPRTs against `5349dc5`, both H1; their rows are in
[sprt-history.md](sprt-history.md). A tuning run proves nothing by itself.

- 100,000 nodes a move, [0, 5]: +25.7 +/- 12.3 Elo.
- 1,000,000 nodes a move, [-5, 0]: +4.1 +/- 6.5 Elo. The gain at that depth is
  smaller, and may be none; the test shows that it is not a loss.

## The manifest

```text
tool: vyvrael-data 0.5.0
engine: Vyvræl 0.5.0
command: tune
arguments: --pairs 30000 --seed 0x31031996 --nodes 50000 --hash 16
engine bench nodes: 1137120
seed: 0x31031996
pairs wanted: 30000
nodes a move: 50000
hash MiB: 16
opening plies: 8
opening limit: 200
rate: 0.002
lag in pairs: 64
win score and plies: 2500, 4
draw score and plies: 10, 10
draw from ply: 80
parameter LmrBase: 75 in 0 to 200, step 10
parameter LmrDivisor: 225 in 120 to 450, step 15
parameter LmpBase: 300 in 100 to 800, step 50
parameter LmpFactor: 100 in 30 to 250, step 12
parameter FpBase: 100 in 0 to 300, step 15
parameter FpMargin: 100 in 30 to 250, step 12
parameter SeeQuiet: 50 in 10 to 150, step 8
parameter SeeNoisy: 100 in 20 to 250, step 12
parameter RfpMargin: 100 in 30 to 220, step 10
parameter RfpImproving: 50 in 0 to 150, step 10
parameter NullBase: 200 in 100 to 450, step 25
parameter NullSlope: 25 in 5 to 60, step 4
parameter SingularMargin: 200 in 25 to 600, step 30
parameter AspirationWindow: 25 in 5 to 100, step 4
parameter DeltaMargin: 200 in 50 to 500, step 25
parameter BonusFactor: 16 in 4 to 64, step 3
parameter BonusMax: 1200 in 300 to 4000, step 150
pairs played: 30000
value LmrBase: 79 (79.079)
value LmrDivisor: 219 (219.177)
value LmpBase: 491 (490.582)
value LmpFactor: 150 (149.840)
value FpBase: 98 (98.093)
value FpMargin: 67 (66.892)
value SeeQuiet: 40 (39.729)
value SeeNoisy: 105 (104.709)
value RfpMargin: 101 (100.995)
value RfpImproving: 56 (56.037)
value NullBase: 212 (211.611)
value NullSlope: 29 (29.363)
value SingularMargin: 215 (215.319)
value AspirationWindow: 23 (23.063)
value DeltaMargin: 207 (207.432)
value BonusFactor: 19 (18.866)
value BonusMax: 1176 (1175.952)
complete: yes
```
