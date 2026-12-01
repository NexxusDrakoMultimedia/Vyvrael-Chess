# Proposal: testing the small search items cheaply

Status: **accepted by the maintainer on 2026-11-30**, as recommended:
fixed nodes at 100,000 a move with up to 14 games at once, bounds
[0, 5] with a cap of 30,000 games (undecided counts as dropped), the
order below with item 4 first, one confirmation at 10+0.1 at the end,
the tooling branch first, and the Linux machine not used. The checklist
is in [ROADMAP.md](../ROADMAP.md), "Small search items (after task 2)".
Carried out from 2026-11-30 to 2026-12-01: items 4, 8, 11, 7, 14 and 12
kept, 15 (H0) and 16 (undecided) reverted, and the six together
confirmed at 10+0.1 against `main` from before the pass (+218.5 +/- 43.3
Elo, run `1bd5ac913cb9`). The figures below are those of the search when
this was written. This is step 8 of "Order of work" in
[ROADMAP.md](../ROADMAP.md): the pass over the eight items of milestone 7
that were deferred because each is worth only a few Elo.

## The problem

Every search change is accepted only by an SPRT against the build before
it. Milestone 7 ran them at 10+0.1, six games at a time, on the Windows
workstation: about 15 games a minute (the 400 games of task 2's head to
head took 28 minutes). The accepted items were worth 28 Elo or more and
settled in 120 to 1,160 games. A change worth about 5 Elo needs some
20,000 games at bounds of [0, 5], about 22 hours. Item 4 spent 10,000
games and eleven hours to end undecided. Eight items at that price is
over a week of the machine.

The items, as milestone 7 left them (its checklist has the detail):

| Item | What | State |
| --- | --- | --- |
| 4 | Delta pruning in quiescence | Built as `4bfd377`, reverted. 10,000 games at [0, 10]: 3898 - 3748 - 2354, +5.2 ± 5.9, undecided. |
| 7 | History heuristic for quiet moves | Built as `db0d976`, reverted. Stopped by hand after 155 games. |
| 8 | Principal variation search | Built and measured, never committed. Small, uneven node savings. |
| 11 | Aspiration windows at the root | Not built. |
| 12 | Check extensions | Not built. |
| 14 | Internal iterative reduction | Not built. |
| 15 | Countermove heuristic | Not built. Uses the machinery of item 7. |
| 16 | Continuation history | Not built. Builds on item 7. |

Both reverted commits are still in `main`'s history, so items 4 and 7
can be brought back by reverting their reverts.

## Proposal

### 1. Play the SPRTs at a fixed number of nodes per move

Instead of 10+0.1, each engine gets `go nodes N` for every move
(cutechess-cli's `tc=inf nodes=N`). Recommended N: **100,000**, about
depth 8 to 9 in the middlegame (the bench averages about 228,000 nodes
per position to depth 9), against a median depth of 13 at 10+0.1.

Why this is cheaper:

- **Each move is much shorter.** 100,000 nodes take about 20 to 25 ms
  at the speed the engine plays games, against about 230 ms a move at
  10+0.1. A game takes about 3 seconds instead of about 28.
- **More games at once.** With a clock, games must not steal time from
  each other, so `match.ps1` allows no more games at once than physical
  cores (8; six are used). At a fixed node count time does not matter,
  only throughput: the logical processors (16) can be used, for about
  14 games at once.
- **Reproducible.** With one thread, a fixed `Seed`, `Variety` 0 and a
  fixed node count, every game can be played again move for move. A run
  can be checked or repeated exactly.

Estimated, to be confirmed by a short trial run first: **20,000 games in
about one to two hours**, against about 22 hours at 10+0.1. That makes
bounds of [0, 5] affordable, with a cap of 30,000 games.

What it gives up:

- **The time a feature costs is not counted.** A fixed node count
  measures what the search finds with those nodes, not how fast it gets
  them. Each item therefore also gets the usual bench speed check
  (five runs alternating, twice, as in task 2); a feature that loses
  more speed than its node savings is flagged.
- **Shallower than real games.** Items whose worth grows with depth
  (aspiration windows, internal iterative reduction, check extensions)
  may look different at depth 8 or 9 than at 13. Step 3 below checks
  the kept items at 10+0.1.

### 2. Each item still alone: one feature, one commit, one SPRT

The rule stays as in milestone 7: each item is its own commit, tested
against the commit before it, accepted on H1 and reverted on H0, with
its row in `sprt-history.md` by `record_sprt.py`. Bounds [0, 5], `alpha`
and `beta` 0.05. Undecided at the cap counts as not accepted: the item
is dropped, with its numbers recorded.

Proposed order, with the reason for each place:

1. **Item 4, delta pruning.** First, because it doubles as a check of
   the method: at 10+0.1 it pointed at about +5. A fixed-node SPRT
   that agrees is some evidence the cheap test measures the right
   thing. It costs nothing to build (the revert of `2bdb660`).
2. **Item 8, principal variation search.** It changes the windows the
   later items see, so it goes before them.
3. **Item 11, aspiration windows.** Uses the same re-search machinery.
4. **Item 7, history,** then **15, countermoves,** then **16,
   continuation history:** the quiet-move ordering, each on the one
   before. Item 7 from `db0d976`, measured again on today's search.
5. **Item 14, internal iterative reduction,** then **12, check
   extensions:** the two that change the shape of the tree most.

### 3. One confirmation at 10+0.1 at the end

When the items are done, the build with every item kept plays an SPRT at
10+0.1 against `main` from before the pass, bounds [0, 5]. If together
they are worth 10 Elo or more, that settles in a few thousand games, a
few hours. If it fails, the kept items are looked at again before
anything is merged.

### 4. The tooling first, on a branch of its own

`match.ps1` and `match.sh` have no node limit today. A small tooling
branch (`tooling/fixed-nodes`) would add:

- **`-Nodes N` / `--nodes N`:** passes `tc=inf nodes=N` to cutechess-cli
  instead of `-Tc`, and writes it in the run notes;
- **a higher ceiling for `-Concurrency` with `-Nodes`:** logical
  processors instead of physical cores, since no clock is involved;
- **`record_sprt.py`:** writes "N nodes" in the time-control column;
- script tests for all three, and the docs (TESTING.md, AGENTS.md).

No engine code changes: `go nodes` already works, and the engine
answers it the same way every time.

## Decisions for the maintainer

1. **Fixed nodes for these SPRTs,** with 100,000 nodes a move and up to
   14 games at once? Or a faster clock instead (5+0.05 halves the cost,
   keeps the time a feature costs in the measurement, but stays at six
   games at once: about 11 hours for 20,000 games)?
2. **Bounds [0, 5] with a cap of 30,000 games,** undecided counting as
   dropped?
3. **The order above,** item 4 first as a check of the method?
4. **The confirmation at 10+0.1 at the end,** of all the kept items
   together?
5. **The tooling branch first,** before any item is built?
6. **The Linux machine as a second runner** (three games at once while
   the bot plays, more when it does not)? It could run one item's SPRT
   while the Windows workstation runs another. An SPRT compares two
   builds on one machine, so this mixes no results. Off by default,
   because the bot shares that machine.

## Not proposed

- **Testing items together** without a per-item SPRT. It would be
  cheaper again, but it breaks the rule that each search change shows
  its own gain, and a bad item could hide behind a good one.
- **Pentanomial statistics** (a tool such as fastchess counts game
  pairs, which needs fewer games for the same confidence). It is a new
  tool and a change of method; worth asking about separately if the
  fixed-node runs are still too slow.
