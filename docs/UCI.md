# UCI interface

This document lists every UCI command and option Vyvræl supports, with
defaults and behaviour. It is updated in the same commit as any change to the
protocol surface.

## Current status

**Implemented.** Started without arguments, the binary speaks UCI on
standard input and output. A session looks like this (the seed, speeds and
times differ from run to run; `UseNNUE` is switched off in it, so the
search lines are those of the hand-crafted evaluation, and with the
network, the default, the scores, node counts and moves differ):

```text
$ vyvrael
uci
id name Vyvræl 0.5.0
id author Nexxus Drako Multimedia
option name Hash type spin default 16 min 1 max 65536
option name Threads type spin default 1 min 1 max 1
option name Seed type spin default 0 min 0 max 2147483647
option name Variety type spin default 0 min 0 max 100
option name UCI_LimitStrength type check default false
option name UCI_Elo type spin default 1360 min 850 max 2030
option name Move Overhead type spin default 30 min 0 max 5000
option name UCI_ShowWDL type check default false
option name SearchStats type check default false
option name Ponder type check default false
option name UseNNUE type check default true
option name EvalFile type string default <empty>
option name SyzygyPath type string default <empty>
option name SyzygyProbeDepth type spin default 1 min 1 max 100
option name SyzygyProbeLimit type spin default 5 min 0 max 5
option name Clear Hash type button
info string rng seed 2137594356 (system entropy)
uciok
setoption name UseNNUE value false
position startpos moves e2e4 e7e5
go depth 3
info depth 1 seldepth 3 score cp 40 nodes 32 nps 1777777 hashfull 0 time 0 pv d2d4
info depth 2 seldepth 7 score cp 3 nodes 171 nps 2164556 hashfull 0 time 0 pv d2d4 b8c6
info depth 3 seldepth 11 score cp 37 nodes 1966 nps 4714628 hashfull 1 time 0 pv b1c3 b8c6 g1f3
bestmove b1c3
quit
```

It has been tested by driving the binary over pipes (`tests/uci.rs`), by
seeded streams of malformed input (`tests/uci_robustness.rs`) and by
playing complete games under `cutechess-cli`; see "Complete games in
cutechess-cli" in [TESTING.md](TESTING.md). 0.1.0-alpha.1 has also played
in the Cute Chess GUI, and the releases run under lichess-bot (0.3.0
since 2026-12-02 UTC, pondering), both set up by the maintainer.

The "Status" columns below are the truth: only rows marked *implemented*
work. Started with arguments, the binary runs one of its other commands
(`perft`, `eval`, `search`, `bench`, `suite`, `help`), which are not part of UCI; see
[TESTING.md](TESTING.md).

## Identity

| Field | Value |
| --- | --- |
| `id name` | `Vyvræl <version>` |
| `id author` | `Nexxus Drako Multimedia` |

The name is sent in UTF-8. `Vyvrael` is the ASCII form, used where a file or
package name needs one.

## Commands

| Command | Status | Behaviour |
| --- | --- | --- |
| `uci` | implemented | Prints the `id` lines, the option list, then `uciok`. |
| `isready` | implemented | Replies `readyok`, also while a search is running. The first one builds the attack tables (a few milliseconds), so the first search does not pay for them on the clock. |
| `ucinewgame` | implemented | Ends any search and returns to the start position with an empty game history. Starts the sequence of strength-affecting randomness afresh; without a chosen seed it takes a new one from system entropy and logs it. |
| `position [startpos \| fen <fen>] [moves ...]` | implemented | Ends any running search first (it reports its `bestmove`). Sets up the position and plays the listed moves. See "Bad input" below. The positions passed through become the game history, which the search uses to see repetitions. |
| `go` | implemented | Starts a search on its own thread and finishes with `bestmove`. Parameters below. A `go` sent while a search is running ends that search first (it reports its `bestmove`), then starts the new one. |
| `stop` | implemented | Ends the search as soon as possible; the search then prints `bestmove`. Without a search running it does nothing. The first depth is finished first, unless it is a very long one (see "The first depth" below). |
| `ponderhit` | implemented | The move the engine pondered on (`go ponder`) was played. The ponder search goes on, now with the time a plain `go` with the same parameters would get at this moment, counted from the `ponderhit` (`Move Overhead` still covers the delay of the messages); the time spent pondering is not taken from it. A ponder search that is already over answers at once; one that a plain `go` would also hold until `stop` (`infinite`, or no limit at all: no clock, `movetime`, `depth`, `nodes` or `mate`) still answers only at `stop`. Without a ponder search it is reported with `info string ponderhit: no ponder search; ignored`. |
| `setoption name <name> [value <value>]` | implemented | Sets one of the options below. An unknown name is reported with `info string`. |
| `quit` | implemented | Ends any search (which reports its `bestmove`) and exits. |

Two commands are not part of the protocol and are there for a person at a
terminal. Both answer in `info string` lines, so that everything on
standard output stays protocol output; both read the current position
(the one the next `go` would search), change nothing, and are answered
while a search runs without disturbing it. They are commands only when
they are the whole line.

| Command | Behaviour |
| --- | --- |
| `d` | The board (ranks 8 to 1, FEN letters, `.` for an empty square), then `fen:`, `key:` (the position's hash, 16 hexadecimal digits) and `checkers:` (the squares of the pieces giving check, or `-`). |
| `eval` | The static evaluation with its parts: the ten lines that `vyvrael eval` prints (see "Command line and bench" in [ARCHITECTURE.md](ARCHITECTURE.md)). The first seven are the hand-crafted evaluation's. The last three are for the network in use, whether `UseNNUE` is on or not: its hidden width and its score for White and for the side to move (at the start position `network: 128 hidden units`, `network total for White: +26`, `network total for the side to move: +26`). The network in use is the one loaded through `EvalFile`, or, with `EvalFile` empty, the one that comes with the engine. Nothing is searched. |

```text
d
info string 8 r n b q k b n r
info string 7 p p p p p p p p
info string 6 . . . . . . . .
info string 5 . . . . . . . .
info string 4 . . . . . . . .
info string 3 . . . . . . . .
info string 2 P P P P P P P P
info string 1 R N B Q K B N R
info string + a b c d e f g h
info string fen: rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1
info string key: <16 hexadecimal digits>
info string checkers: -
```

Not offered: `debug`, `register`. They are answered with
`info string unknown command: <line>`, which echoes the line.

### `go` parameters

| Parameter | Status | Behaviour |
| --- | --- | --- |
| `wtime`, `btime`, `winc`, `binc` | implemented | The clocks and increments in milliseconds. The move gets `remaining / moves + 3/4 increment`, where `moves` is `movestogo` or 30, and never more than is on the clock less the `Move Overhead` (30 ms by default). A clock at or below the overhead gets no time: the move comes from the first search depth alone. A negative clock counts as zero. |
| `movestogo` | implemented | Moves to the next time control. |
| `movetime` | implemented | Think this long, less the `Move Overhead`. Takes precedence over the clocks. |
| `depth` | implemented | Search this many plies and no deeper. Reproducible. |
| `nodes` | implemented | Stop after about this many positions. Reproducible. The first depth is always completed, even beyond the limit, so that there is a move to play. |
| `infinite` | implemented | Search until `stop`. The clocks are ignored. `bestmove` is sent only after `stop`, even if the search has nothing left to look at. A `go` with no parameters at all behaves the same way (also one left with none once what is not offered is ignored). |
| `searchmoves` | implemented | Search only the moves that follow, up to the next parameter: `go depth 12 searchmoves e2e4 d2d4`. The answer is the best of them. A word that is not a legal move of the position is reported with `info string` and left out; if none is left, every move is searched. A restricted search does not record the position's result in the hash table, where it would pass for the result of all moves. Not used with `UCI_LimitStrength` (said with `info string`), and `Variety` does not apply to a restricted search. |
| `mate` | implemented | `go mate 3` searches for a mate in 3 moves or fewer for the side to move and answers as soon as an iteration shows one, however deep it had to look. It is one more limit: with `depth`, `nodes`, `movetime` or the clocks the search also ends where they say, and with none of them it goes on until that mate is found, until the search has proved a forced mate within its depth (a longer one than asked for, or one against the side to move: every search ends there, once a search of that depth with no reductions or pruning on a guess has checked it is the shortest; where that check finds a mate in N or fewer, it is the answer), or until `stop` comes. A mate that is merely seen against the side to move, or a longer one, ends nothing early. With `UCI_LimitStrength` no mate is looked for: the weakened search does its passes and answers, and a `go mate` alone does not wait for `stop`. The engine's search is selective, so it does not prove that there is no mate in that many moves. |
| `ponder` | implemented | Ponder: the GUI has set up the position after the move the engine expects its opponent to play, and the engine searches it on the opponent's time. The clocks and `movetime` sent with it do not limit the search; `depth`, `nodes`, `mate` and `searchmoves` do. Until `ponderhit`, `bestmove` is sent only after `stop` (or the end of the input, `quit`, `position`, `ucinewgame` or another `go`), even if the search has nothing left to look at. At `ponderhit` the clocks start (see that command); after `stop` the GUI sends the position actually reached and a new `go`. |

Several limits may be combined; the search stops at whichever comes first.

### The first depth

**The first depth is completed** whatever the clock or `stop` say, so that
there is always a move to play, unless it is a very long one. Normally it
takes well under a millisecond and a few thousand positions at most. The
rules:

- During the first depth `stop`, `quit` and the clock are looked at once
  every 65,536 positions (as are `position`, `go` and `ucinewgame`, which
  end a running search the same way as `stop`) (some tens of milliseconds). An ordinary first
  depth is over long before the first look. A long one is cut short
  there: the move played is the best of the root moves searched so far,
  or, if not even the first was finished, that first move (the one the
  search tries first: the move it remembered, or the best capture), and
  no `info depth 1` line is printed for it.
- A node limit never cuts the first depth short, so `go nodes` stays
  reproducible.

A first depth is long only where very many captures are available,
because the quiescence search plays them out: in an artificial position
with nine queens a side it takes about five seconds, and its first move
about 0.3 seconds; with `go movetime 50` the answer now comes after
about 35 milliseconds. Up to 0.1.0 the whole first depth was always
completed, and in 0.2.0 at least its first root move (known issue
KI-10, fixed after 0.2.0). The weakened search (`UCI_LimitStrength`)
follows the same rule in its first pass over all the moves (see "Limited
strength" below), which in 0.2.0 always completed: over two minutes in
that position, and about 35 milliseconds now. The timings are in "A very
long first depth, before and after" in [TESTING.md](TESTING.md).

### Output

- `info depth <d> seldepth <s> score <cp x \| mate n> nodes <n> nps <n> hashfull <n> [tbhits <n>] time <ms> pv <moves>`
  after every completed depth. `nodes` and `time` count from the start of the
  search. `seldepth` is the selective depth: how many plies from the root
  the deepest position of that iteration was, the captures played out
  beyond the depth and the plies added for positions in check
  included. So it is usually at least the depth; it is
  less when every line ends sooner in a draw by rule (too little material,
  a repetition, the fifty-move rule) or a mate. It is left out
  when there is none to give: the position has no legal move, or the line
  is for a weakened move (see "Limited strength"). The extra line for a
  varied move (see `Variety`) repeats that of the search's last depth.
  A depth is reported twice when the check of a mate (see `go mate`)
  finds a shorter mate than the one its iteration reported: the second
  line, with the shorter mate, stands.
  `tbhits` is there only while tablebases are open and used: how many
  times they gave a result, those for the root's moves included. A
  tablebase win is a `cp` score of 30,743 to 30,871, never a `mate`.
  Where the tables chose the root's moves, `score` is still the search's
  own, so a position they know to be drawn can show an advantage.
  `hashfull` is how full the transposition table is with results of the
  current search, in slots per thousand, counted over its first thousand
  slots. It starts from 0 with every search: what earlier searches left is
  still used but not counted, since it is the first to give way. It is left out for a weakened
  move, whose search uses no table. `score` is from the side to move's point of view; `mate n` counts
  the engine's own moves and is negative when the engine is being mated.
- `bestmove <move>` at the end. A position with no legal move (checkmate or
  stalemate) gives `bestmove 0000`. With `Ponder` on, `bestmove <move>
  ponder <reply>` when the engine has a reply to expect (see `Ponder`).
- `info string <text>` for anything the engine wants to say that is not
  part of the protocol, such as a refused command.

### Bad input

Nothing a GUI sends can make the engine play an illegal move or crash
(`tests/uci_robustness.rs` checks both on generated input, see
[TESTING.md](TESTING.md)).

- Every move of a `position` command is looked up among the legal moves. If
  one is not legal, or is not a move, the **whole command is refused**: the
  engine says which move with `info string` and keeps the position it had.
- A FEN that does not describe a legal position is refused in the same way.
- Input need not even be text. Bytes that are not valid UTF-8 are replaced
  and the line is handled like any other, which normally means it is
  reported as not understood. They do not end the engine.
- A line with no known command, or a known command that cannot be
  understood, is reported with `info string` and otherwise ignored. Words
  before the first known command are skipped, as the protocol asks.
- When the input ends without `quit` (a script piping commands in), a
  running search is allowed to finish and report; one that may never end
  by itself is stopped and reports: an infinite one, one with no limit or
  only a `mate` limit, and a ponder search before `ponderhit`.

## Options

Option names are matched without regard to letter case. A value of the wrong
type or out of range is refused with an `info string`, and the option keeps
its old value. An option set while a search is running applies from the next
search.

| Option | Type | Default | Status | Behaviour |
| --- | --- | --- | --- | --- |
| `Hash` | spin | `16` (1 to 65536) | implemented | Transposition table size in MiB. The table holds 65,536 positions to the MiB, and their number is a power of two, so a size that is not one is rounded down. A new size takes effect at the next search and starts with an empty table; if there is no memory for it, the engine says so with `info string` and keeps the table it has. The table is emptied by `ucinewgame` and by `Clear Hash`, and is used by full-strength play only. |
| `Clear Hash` | button | none | implemented | `setoption name Clear Hash` empties the transposition table, as `ucinewgame` does, without starting a new game: the next search knows nothing of the ones before it. Like every option it applies from the next search on, so pressed during a search it leaves that search alone. It has no value, and one sent with it is not looked at. Nothing is answered. |
| `Threads` | spin | `1` (1 to 1) | implemented | Number of search threads. The search is single-threaded, so 1 is the only value: `Threads=1` from a match tool is accepted, and a larger number is refused with an `info string`. The maximum rises when a parallel search exists. |
| `Seed` | spin | `0` (0 to 2147483647) | implemented | Seed of strength-affecting randomness. `0` takes a new seed from system entropy when the engine starts and at every `ucinewgame`; any other value is that seed. Setting it back to `0` takes a fresh entropy seed. The maximum is the largest signed 32-bit number, which Cute Chess can store; entropy seeds stay from 1 to it, so a logged seed can always be given back. It replaces `DeterministicRNG` and `RngSeed` (0.1.0-alpha.1). |
| `Variety` | spin | `0` (0 to 100) | implemented | Centipawns. In the first 12 full moves, at full strength, play at random among the best move and the moves a second search checks to be within this many centipawns of it, weighted towards the best. Never when the best score is a mate. `0` always plays the best move. It weakens play on purpose. See "Variety" below. |
| `EvalFile` | string | `<empty>` (no file) | implemented | Path of a net file (see [NNUE.md](NNUE.md), "Binary file format"). The file is read and checked when the option is set, and the engine answers `info string EvalFile: loaded <path> (<N> hidden units)`. Setting the path the option already holds does not read the file again and says nothing; set `<empty>` first, then the path, to read it again. A file that cannot be read, is longer than any net file (3,158,062 bytes) or is refused by the loader is reported with `info string EvalFile: <path>: <reason>; the evaluation is unchanged`, and the option, and the network in use before it, stay as they were. An empty value or `<empty>` drops the file's network, and the network that comes with the engine is in use again. Loading a file does not switch the network on: `UseNNUE` does (it is on by default). The path is taken as sent, spaces included, except that a run of spaces or tabs arrives as one space (known issue KI-17). With no file, the network is the one that comes with the engine from 0.4.0 on: vyvrael-40, compiled into every build (see [NNUE.md](NNUE.md)). |
| `UseNNUE` | check | `true` | implemented | When `true`, the search evaluates with the network in use: the one loaded through `EvalFile`, or, with `EvalFile` empty (the default), the network that comes with the engine. When `false`, it evaluates with the hand-crafted evaluation, and play is as it was before the network, down to the node count. There is always a network, so nothing is said when the option is set. The two options can be set in either order. The option is not in 0.3.0: it came after it, in milestone 9, with the default `false`, and the default is `true` since the first net, vyvrael-40, passed its SPRT against 0.3.0 (run 63e0b41589cb in [testing/sprt-history.md](testing/sprt-history.md)). 0.4.0 is the first release with the network. `UCI_Elo` is calibrated with it on; with it off a rating plays well below its number (see `UCI_Elo`). |
| `UCI_LimitStrength` | check | `false` | implemented, **calibrated provisionally** | Standard UCI option. When `true`, play at the rating in `UCI_Elo` instead of full strength. When `false`, play is unchanged, down to the node count. See "Limited strength" below. |
| `UCI_Elo` | spin | `1360` (850 to 2030) | implemented, **calibrated provisionally** | Standard UCI option. Target rating used when `UCI_LimitStrength` is `true`; ignored otherwise. A rating on the scale of the reference ladder, Ladder Baseline 4 (see "Limited strength" below), not a Lichess, CCRL or FIDE rating. The range is what the weakening was measured to cover; the mapping is fitted to thirteen measured settings, of two to six plies. Nothing can be played between 2030 and full strength, about 2,590 on the same scale for 0.4.0 (known issue KI-14). Provisional: measured for the search of 0.4.0 with the network on (`UseNNUE`, the default). With `UseNNUE` off the weakened search uses the hand-crafted evaluation and plays well below the number (not measured for 0.4.0). In 0.4.0 as released the range was 930 to 2020 on Ladder Baseline 3's scale, in 0.3.0 730 to 1690 with the default 1100, in 0.2.0 720 to 1670 with 1080, both with the hand-crafted evaluation, and up to 0.1.0 1110 to 1630, on another ladder's scale. |
| `Move Overhead` | spin | `30` (0 to 5000) | implemented | Milliseconds set aside for delays the engine cannot see: taken off a `movetime`, and with a clock a cap on what one move may take. See "Move Overhead" below. |
| `UCI_ShowWDL` | check | `false` | implemented, **a model, not a measurement** | Standard UCI option. When `true`, every `info` line of a search gives `wdl <win> <draw> <loss>` after the score: chances per thousand for the side to move. See "Win, draw and loss" below. It changes nothing about the search. |
| `SearchStats` | check | `false` | implemented, a diagnostic | When `true`, a full-strength search sends its statistics as `info string stats ...` lines just before `bestmove`: the nodes each depth took, the effective branching factor, how often the first move tried gave the cutoff, and how often the transposition table knew a position or settled it. They are explained under "Running a search by hand" in [TESTING.md](TESTING.md), where `vyvrael search --stats` prints the same lines. It changes nothing about the search, which counts these in any case; a weakened search (`UCI_LimitStrength`) sends none, and with `Variety` the checks of a varied move are not counted. Leave it off in matches: it only fills their logs. |
| `Ponder` | check | `false` | implemented | Standard UCI option: whether the GUI may let the engine ponder. When `true`, a full-strength `bestmove` names the reply the engine expects, the second move of its line: `bestmove e2e4 ponder e7e5`, which the GUI may send back as the position of a `go ponder`. No reply is named with `UCI_LimitStrength`, while `Variety` applies (the first 12 full moves, whether or not the move played is the best one), for `0000` or when the line is one move long. `go ponder` works whatever the option says, and the option changes nothing about how time is used. The calibration of `UCI_Elo` holds with pondering off only. |
| `SyzygyPath` | string | `<empty>` (no tables) | implemented, off by default | Folders with Syzygy endgame tablebases of 3 to 5 pieces (`.rtbw` and `.rtbz` files), separated by `;` on Windows and `:` elsewhere. They are opened when the option is set, and the engine answers `info string SyzygyPath: <N> WDL and <N> DTZ tables, up to <N> pieces`; files that are not sound tables are left out and named, and missing DTZ files are pointed out. A folder that cannot be read, or none with a usable WDL file, is refused with the reason: no tables are then used and the option is empty. With tables, the search takes the result of a position they cover, just after a capture or pawn move, from them, and at the root only the moves that hold the best result are searched, or, with `searchmoves`, those of them; a win counts only if the fifty-move rule leaves time for it, and once a position has been repeated only the fastest wins are kept. Without the DTZ files a move needs, moves are kept by result alone. Never used with `UCI_LimitStrength`, and `Variety` does not apply where the tables chose the moves. Setting the path it already holds does nothing. A change to this option or the two below empties the transposition table before the next search. |
| `SyzygyProbeDepth` | spin | `1` (1 to 100) | implemented | The least depth left, in plies, at which the search asks the tables about positions with as many pieces as are used at all (the smaller of `SyzygyProbeLimit` and the largest table found). Smaller positions are asked about at any depth. A larger value saves reading from a slow disk. |
| `SyzygyProbeLimit` | spin | `5` (0 to 5) | implemented | The most pieces, kings included, for which tables are used. `0` uses none. |

Strength limiting uses randomness to weaken play, so it is governed by
`Seed`: non-deterministic by default (`Seed` 0), reproducible with any other
value. See "Planned features" in [ROADMAP.md](ROADMAP.md).

**Deterministic play** needs one thread, a fixed `Seed`, `Variety` 0 and a
search that does not depend on the clock (`go depth` or `go nodes`).
Full-strength play with `Variety` 0 draws no random numbers at all, so at a
fixed depth it is the same with any `Seed`; the seed matters for limited
strength and for `Variety`.

### Options of a tuning build

A build with the Cargo feature `tune` has one more spin option for each of
the search's numbers that can be tuned: `LmrBase`, `LmrDivisor`, `LmpBase`,
`LmpFactor`, `FpBase`, `FpMargin`, `SeeQuiet`, `SeeNoisy`, `RfpMargin`,
`RfpImproving`, `NullBase`, `NullSlope`, `SingularMargin`,
`AspirationWindow`, `DeltaMargin`, `BonusFactor` and `BonusMax`. They apply to
full-strength play. `src/search/tune.rs` says what each does. No release and
no normal build has them; there, setting one is answered with
`unknown option`.

### Variety

An engine that always plays its best move repeats its games: the same
position searched to the same depth gives the same move. `Variety` above 0
breaks that in the opening:

- It applies at full strength, in positions whose full-move number is at
  most 12, and never when the best score is a mate.
- The search runs as usual, on two thirds of the move's time or node
  budget. Then every other move gets a quick score, those near the best are
  searched again to the same depth, and only a move whose score that second
  search puts within `Variety` of the best is a choice. The rest of the
  budget is for that check; a move it could not check in time is not
  played. With `go depth` alone (no clock, `movetime` or `nodes`, and no
  `stop`) the check always completes.
- The engine plays one of the choices at random, the best move included
  and the most likely, and says so in an `info string` when it is not the
  best: `info string variety: d7d6 instead of g8f6, 9 cp below it, one of 6
  moves`. The `info` lines before it are those of the search. After it
  comes one more `info` line for the move played: its score from the check
  and a `pv` of that move alone, so that a GUI records the move actually
  played.
- It draws from the same seeded generator as limited strength, so with a
  fixed `Seed` and `go depth` a varied game is reproducible.

What "within `Variety` centipawns" means depends on the evaluation in use:
the network by default, the hand-crafted evaluation with `UseNNUE` off. At
shallow depths the hand-crafted evaluation rates many quiet opening moves
within a few centipawns of each other, so a large `Variety` plays odd but
legal openings; how close the network rates them has not been looked at.
`Variety` weakens play on purpose, so it is exempt from the rule
that changes must pass an SPRT, and it must be 0 in any match that measures
strength.

### Win, draw and loss

With `UCI_ShowWDL` on, an `info` line reads (this one is from a search
with the hand-crafted evaluation)

```text
info depth 3 seldepth 8 score cp 37 wdl 164 751 85 nodes 669 nps 4316129 hashfull 0 time 0 pv d2d4 d7d5 b1c3
```

**The three numbers are a model, not a measurement.** They are a fixed
function of the centipawn score, of the shape engines usually use: one
logistic curve for a win, its mirror image for a loss, and the draw is
what is left.

```text
win  = 1000 / (1 + e^((200 - score) / 100))
loss = 1000 / (1 + e^((200 + score) / 100))
draw = 1000 - win - loss
```

each rounded to a whole number, for the side to move. So a level score
reads 119 762 119, a pawn up (100) reads 269 684 47, and at 200 a win is
given half the time. A forced mate is 1000 0 0, or 0 0 1000 for the side
being mated.

The constants 200 and 100 were chosen, not fitted. Nobody has counted how
Vyvræl's games end from each score, so the numbers are not a win rate of
this engine against any opponent, and a GUI that shows them as
percentages shows the model. They were chosen when the hand-crafted
evaluation was the only one, and have not been looked at again for the
network, the default evaluation since the first net was accepted, whose
centipawn need not mean the same; any change to what a centipawn means
in the evaluation puts them off in scale. The option exists because GUIs and lichess-bot
can display the numbers; it is off by default. The figures are the same
on every platform.

The lines of a weakened move and of a varied move give the chances of
the score they report, like any other line.

### Move Overhead

The engine only knows how long it thinks. It does not see the time a move
spends on its way: the GUI or match tool handling it, the operating system
scheduling the process, and for an online game the network. `Move Overhead`
is the number of milliseconds kept back for that.

- `movetime` is used less the overhead.
- A ponder search (`go ponder`) plans no time until `ponderhit`. The time
  is then planned as for a plain `go` with the same clocks, counted from
  the `ponderhit`, so the overhead still covers the delay of the
  messages. It is the `Move Overhead` that was set at the `go ponder`.
- With a clock, the overhead caps what one move may take: never more than
  what is on the clock less the overhead. An ordinary share of the time is
  far below that cap and is not shortened, so the option matters when the
  clock is nearly empty and on the last move before a time control.
- Once the clock is at or below the overhead no time is planned at all:
  the search completes its first depth, unless it is a very long one
  (see "The first depth" above), and plays from that. The overhead is a
  reserve that the plan does not spend.
  (Up to 0.1.0 a move always got at least a millisecond, which spent it.) A
  `movetime` at or below the overhead still gets one millisecond.
- Without an increment, the time the plan cannot see (the first depth,
  the GUI) still comes off the clock, so a long enough game at a clock of
  a second or less can still be lost on time (known issue KI-12, an
  accepted limit in [ROADMAP.md](ROADMAP.md)). Taking the overhead off the
  clock before sharing it out keeps the reserve longer, but only by
  thinking less on every move; it was tried after 0.2.0 and dropped (see
  "Move Overhead taken off first" in [TESTING.md](TESTING.md)).
- It does not change which move is chosen at a fixed depth or node count,
  only how long a search on the clock may run.

The default of 30 ms suits a GUI or match tool on the same machine. Raise it
when moves travel over a network: see [LICHESS.md](LICHESS.md) for a starting
value with lichess-bot. The name is two words with one space, as other
engines and tools spell it: `setoption name Move Overhead value 100`.

### Limited strength

With `UCI_LimitStrength` on, `go` does not run the ordinary search. It
searches every legal move to a shallow depth, misjudges each move's score by
a bounded random amount, and plays the move that then looks best (see
"Playing below full strength" in [ARCHITECTURE.md](ARCHITECTURE.md)). What
this means for a GUI:

- There is one `info` line, sent when the move is chosen. Its `depth` is how
  far the scores the choice was made from look ahead, its `score` the true
  score of the move played (or, if the first pass was cut short before it
  scored any move, the static evaluation of the position), and its `pv`
  that one move.
- `go depth` is ignored: the depth belongs to the strength setting. `nodes`,
  `movetime`, the clocks and `stop` end the work early as usual. The moves
  are scored in passes of increasing depth and the choice is made from the
  last pass that finished, so short of time the engine looks less far, but
  it has looked at every move. The first pass (one ply) follows the rule
  of the first depth above: `stop` and the clock are looked at every
  65,536 positions, so only a very long one (very many captures) is cut
  short. The choice is then made among the moves scored so far, or, if
  none was, is the move the ordinary search tries first, and the `info`
  line says depth 0.
- The moves are random, so two games differ unless `Seed` is fixed.
  `ucinewgame` starts the random sequence again, from the chosen seed or
  from a new logged entropy seed, so each game can be replayed by itself,
  given the same commands and limits that do not depend on the clock
  (`nodes`, or time that is never used up).
- **The rating is calibrated provisionally.** Thirteen settings of the
  weakening, of two to six plies, were measured against the reference
  ladder, Ladder Baseline 4, with the search of 0.4.0 and the network
  `vyvrael-40` on (the default), and `UCI_Elo` is mapped through them.
  What the engine plays at some ratings:

  | `UCI_Elo` | Plies | Largest misjudgement (cp) | In 0.4.0 as released |
  | --: | --: | --: | --: |
  | 850 | 2 | 300 | 930 |
  | 980 | 2 | 230 | 1040 |
  | 1080 | 2 | 171 | 1120 |
  | 1210 | 2 | 112 | 1260 |
  | 1350 | 3 | 151 | 1350 |
  | 1360 (the default) | 3 | 147 | 1360 (146 cp) |
  | 1480 | 3 | 90 | 1470 |
  | 1690 | 3 | 20 | 1660 |
  | 1700 | 4 | 60 | 1680 |
  | 1830 | 4 | 10 | 1780 |
  | 1880 | 5 | 40 | 1870 |
  | 1960 | 5 | 5 | 1960 |
  | 1980 | 6 | 30 | 1990 |
  | 2030 | 6 | 5 | 2020 |

  The right-hand column is the number the same play had in 0.4.0 as
  released, on Ladder Baseline 3's scale: from 1350 up the two agree
  within 50 points, and the two-ply settings are 40 to 80 lower on
  Baseline 4's. Within a depth the misjudgement is interpolated in a
  straight line between the two measured settings around the rating.
  The rating ranges measured for the depths do not overlap (two plies
  850 to 1210, three 1350 to 1690, four 1700 to 1830, five 1880 to 1960,
  six 1980 to 2030); where ranges of two depths do meet, as in earlier
  calibrations, the deeper one plays the rating. So a higher rating
  never looks less far, and nothing is played that was not measured or
  does not lie between two measured settings of the same depth.

  Between the ranges a rating plays as the strongest setting below it:
  1211 to 1349 as 1210, 1691 to 1699 as 1690, 1831 to 1879 as 1830 and
  1961 to 1979 as 1960, up to 139 points weak for the number, never
  stronger than a higher setting. The default, 1360 (three plies, 147
  centipawns), is the weakening of the default of 0.4.0 as released
  (146 centipawns), 0.3.0 (1100 then: three plies, 145 centipawns),
  0.2.0 (1080) and 0.1.0 (1360); with the network it plays stronger
  than those before 0.4.0 did. Nothing below 850 can be played: no
  weaker setting was measured, and the weakest already scores only 10
  to 18% against the three lowest rungs of the ladder.
  Nothing between 2030 and full strength (about 2,590 on the same scale
  for 0.4.0) can be played either: deeper settings take too long a move
  for the way the weakened search works (known issue KI-14 in
  [ROADMAP.md](ROADMAP.md)). The six-ply settings were measured at 10
  seconds plus 0.1 a move, where they ran short of time on about one
  move in five and looked five or four plies ahead; with more time they
  play stronger than their number, with less weaker. **The numbers
  changed in 0.5.0** because the scale did, not the play: a setting
  carried over from 0.4.0 is accepted and plays a nearby weakening
  (930 now plays two plies with 257 centipawns, where it played 300).
  **They changed in 0.4.0** because the evaluation did (a 0.3.0 setting
  from 730 to 849 is refused, and the old value stays), **and
  in 0.3.0 and 0.2.0** because the search and the scale did (see below).
  The measurement and its limits are in [TESTING.md](TESTING.md),
  "Calibration of `UCI_Elo` against Ladder Baseline 4 (2026-12-08)". It
  holds with `UseNNUE` on; with it off the weakened search evaluates
  with the hand-crafted evaluation, which plays as in 0.3.0, so each
  number plays well below itself (not measured for 0.4.0). It was made
  for the search of 0.5.0 and earlier: since the search's numbers were
  tuned (2026-12-26, unreleased) some settings play differently, and it is
  to be run again before the next release.

**What scale `UCI_Elo` is on.** Its numbers are ratings on the scale of the
reference ladder, Ladder Baseline 4, since 2026-12-10 (Ladder Baseline 3
from 0.2.0 to 0.4.0, Ladder Baseline 2 up to 0.1.0), as
computed by Ordo with Stockfish 19
as the anchor, shifted by a fixed 3,500 points so that Stockfish 19 is
3,500 and every setting is a positive number. They are not Lichess, CCRL or
FIDE ratings and cannot be converted to them. The scale is stretched by
lopsided results, most visibly at the low end: the limited engines of the
ladder rate far below the numbers in their names (Stockfish 19-1320 is
about 1,100 on this scale). A setting of 1,200 means about as strong as an
engine rated 1,200 on this ladder, not a 1,200 player. The calibration
maps the settings onto this scale (see [TESTING.md](TESTING.md),
"The scale of `UCI_Elo`").

The seed in use is always logged, so any run can be replayed:

```text
info string rng seed 1141592653 (system entropy)
info string rng seed 822286742 (Seed)
```

The line is sent in reply to `uci`, just before `uciok`, whenever `Seed`
changes the seed, and at every `ucinewgame`: with `Seed` 0 **every game takes
a seed of its own** from system entropy, and with a fixed `Seed` every game
starts from that same seed. To replay a game, set `Seed` to the number
logged at its `ucinewgame`, then send the same commands.

`Seed` only governs *strength-affecting* randomness. Zobrist keys, magic
numbers and similar tables are always generated from the fixed default seed
and are not affected by it.
See the randomness table in [ARCHITECTURE.md](ARCHITECTURE.md).

## Output rules

- stdout carries UCI protocol output only, flushed after every line.
- Diagnostics go to stderr or to `info string` lines.
