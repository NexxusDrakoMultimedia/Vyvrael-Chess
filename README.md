# Vyvrael-Chess
A dragon-flavoured UCI chess engine in Rust, built with AI and playing for the attack.

## What it is

Vyvræl is an Australian chess engine by Nexxus Drako Multimedia. It speaks the
[UCI protocol](docs/UCI.md), so it plugs into chess GUIs and into
`lichess-bot`. It aims for an aggressive style: king attacks, initiative and
piece activity, built on a foundation that is correct first.

The engine is a single dependency-free Rust crate (`vyvrael`). Two tool
crates live under `tools/`: `vyvrael-data` reads open data (PGN games and
the Lichess puzzle database) and builds reproducible Polyglot opening
books, opening EPDs and tactical EPD suites from it, and makes self-play
training data for the neural evaluation and packs it for the trainer
(`cargo run --release -p vyvrael-data -- help`; see [docs/DATA.md](docs/DATA.md)), and
`vyvrael-train` is the place of NNUE training (milestone 9): it trains
a network on that packed data and exports the trained network to a net
file the engine reads.

## Status

**Version 0.6.0: milestones 1 to 11 (board representation, move
generation, hand-crafted evaluation, search core, UCI, strength testing,
search heuristics, open data tooling, the neural evaluation, endgame tablebases, a second pass over the search), queued tasks 1 and 2 (the options
`Seed` and `Variety`, `bench`, and a faster search), the small search
items, pondering (`go ponder`, `ponderhit` and the option `Ponder`) and
the opening book for the Lichess bot are complete and merged; known
issues KI-2, KI-10 and KI-16 are fixed.** The engine plays chess: it speaks UCI, so it can be used in a
GUI and in match tools. Milestone 7 gave the search a transposition
table, move ordering (the table's move, captures by what they win,
killer moves), null-move pruning, late move reductions and reverse
futility pruning, each accepted by an SPRT against the search before
it. On the project's own opponent ladder it finished 19th of 44 engines,
well above 0.1.0 and its alphas, which played in the same round robin:
an ordering rather than an Elo, in
[docs/testing/results-0.2.0.md](docs/testing/results-0.2.0.md). Queued
task 2 then made the search about 55% faster without changing the moves
it plays at a fixed depth; at 10+0.1 that scored 59% against 0.2.0 over
400 games, a comparison of two builds rather than a rating
([docs/testing/results-dev-9087760.md](docs/testing/results-dev-9087760.md)).
The small search items then added the history heuristic, principal
variation search, aspiration windows, delta pruning in the quiescence
search, internal iterative reduction and check extensions, each
accepted by an SPRT; together they scored +218 ± 43 Elo against the
search before them at 10+0.1, again a comparison of two builds and not
a rating.

Milestone 9 (the neural evaluation) is done, and 0.4.0 is the first
release with it. The first network, `vyvrael-40`, was
trained on 100,000,043 positions from the engine's own games. It is now
compiled into the engine, and the search evaluates with it by default
(the option `UseNNUE`); the hand-crafted evaluation stays, one option
away. An SPRT at 10+0.1 accepted it against the 0.3.0 release and its
hand-crafted evaluation, with 69 wins, 1 loss and 4 draws in 74 games:
a comparison of two builds and not a rating
([docs/testing/sprt-history.md](docs/testing/sprt-history.md), run
`63e0b41589cb`). On Ladder Baseline 3, my opponent ladder until then,
0.4.0 finished 10th of 46 engines, between Orion 1.1 and Rodent IV,
after scoring 97.8% against 0.3.0 over 400 games: an ordering and a
comparison of two builds, not a rating ([docs/testing/results-0.4.0.md](docs/testing/results-0.4.0.md)).
In Ladder Baseline 4, my new reference ladder of 46 engines with the
four releases from 0.1.0 to 0.4.0 in it, 0.4.0 finished 20th, between
Rodent IV and CT800 1.46: again an ordering, not a rating
([docs/testing/ladder-Baseline-4.md](docs/testing/ladder-Baseline-4.md)).
I measured `UCI_Elo` against Ladder Baseline 4 too, and again for the
stronger search of 0.6.0: it now runs from 830 to 2070 on that ladder's
scale, with 1330 as the default.

Milestone 10 (endgame tablebases) is done too, and 0.5.0 is the first
release with it. Give the option `SyzygyPath` a folder of Syzygy
tables for 3 to 5 pieces, and the engine plays those endings by their
known results. It is off by default, and the tables are a separate
download. An SPRT at 10+0.1 found no loss of strength with them
(2110 wins, 2046 losses and 3159 draws against the same build without
them); I claim no gain from it. Without tables, full-strength play in
0.5.0 is the same as in 0.4.0.

Milestone 11 (a second pass over the search) is done as well, and 0.6.0 is
the first release with it. The search now skips more moves that cannot
matter, looks deeper where only one move is good, learns from its own
results as it goes, and uses numbers tuned by self-play. At 10+0.1 it won
212 games against 0.5.0, lost 44 and drew 144: again a comparison of two
builds, not a rating. Rated together with the games of Ladder Baseline 4 it
came 17th of 47, between Inanis 1.6.0 and Wahoo 4.0.0
([docs/testing/results-0.6.0.md](docs/testing/results-0.6.0.md)). See
[docs/NNUE.md](docs/NNUE.md) for the network,
[docs/ROADMAP.md](docs/ROADMAP.md) for the milestone plan
and [CHANGELOG.md](CHANGELOG.md) for what has landed.

## Build and run

You need the Rust toolchain that `rust-toolchain.toml` pins (a stable
release; `rustup` installs it automatically on first use).

```sh
cargo build --release        # binary at target/release/vyvrael
cargo test --workspace --release
```

Run with no arguments, the binary speaks UCI on standard input and output
(see [docs/UCI.md](docs/UCI.md)). It also has five subcommands, `perft`,
`eval`, `search`, `bench` and `suite`:

```sh
cargo run --release -- perft 5            # count positions 5 moves deep
cargo run --release -- perft 3 --divide   # the same, split by first move
cargo run --release -- perft 5 --copy-make  # same count, copy-make style
cargo run --release -- eval               # static evaluation, with its parts
cargo run --release -- search 4           # search 4 plies and name the best move
cargo run --release -- bench              # a fixed search workload: nodes and speed
cargo run --release -- suite wac.epd --depth 4  # run an EPD test suite (a file of your own; add --repair for other tools' stale FENs)
cargo run --release -- help
```

`perft` and `search` take an optional FEN after the depth, and `eval` takes an
optional FEN. `eval` shows the hand-crafted evaluation with its parts,
then the score of the network in use: the one compiled in, or another
with `--net FILE`. `search`, `bench` and `suite` search with the network
compiled in; `bench --hand-crafted` searches with the hand-crafted
evaluation. See
[docs/TESTING.md](docs/TESTING.md) for what the numbers mean.

## Using it in a GUI or lichess-bot

Vyvræl speaks UCI when started without arguments. Every command and option
is in [docs/UCI.md](docs/UCI.md).

- **GUI** (Cute Chess, Arena, En Croissant, Banksia, ...): add
  `target/release/vyvrael` as a UCI engine.
- **lichess-bot:** set `engine.name` to the binary name,
  `engine.protocol` to `uci` and `engine.ponder` as
  [docs/LICHESS.md](docs/LICHESS.md) says, in `config.yml`.

Options of its own, besides `Hash`, `Clear Hash`, `Threads`, `Ponder`,
`UCI_LimitStrength`, `UCI_Elo`, `UCI_ShowWDL` and `Move Overhead`:

- **`SearchStats`** (off by default): a diagnostic that sends a search's
  statistics as `info string` lines; see [docs/UCI.md](docs/UCI.md).
- **`Seed`** (0 to 2147483647, default 0): the seed of the engine's
  strength-affecting randomness. 0 takes a new one from system entropy for
  every game and logs it; any other number fixes it, to replay a game.
- **`UseNNUE`** (on by default) and **`EvalFile`** (a path, empty by
  default): with `UseNNUE` on, the search evaluates with a neural
  network, the one compiled into the engine (`vyvrael-40`) or, when
  `EvalFile` names a net file, that one. With `UseNNUE` off it uses the
  hand-crafted evaluation, as 0.3.0 does. See
  [docs/NNUE.md](docs/NNUE.md).
- **`Variety`** (0 to 100 centipawns, default 0): in the first twelve
  moves, play now and then a move checked to be within this many
  centipawns of the best, so that games do not repeat. 0 always plays the
  best move, as matches and tests need.

Play is deterministic with one thread, a fixed `Seed`, `Variety` 0 and a
fixed depth or node count.

The protocol is tested by driving the binary over pipes (`tests/uci.rs`)
and by complete games under `cutechess-cli` (see
[docs/TESTING.md](docs/TESTING.md)). 0.1.0-alpha.1 has also played in the
Cute Chess GUI, and the releases run under lichess-bot, both set up by me.

On Lichess the bot account `Vyvrael-Chess` plays **casual games only**: I
upgraded it to a bot on 2026-11-20 (UTC) and run it with 0.3.0 (since
2026-12-02 UTC, with an opening book and pondering; 0.2.0, 0.1.0 and the
alphas before it). Rated games and matchmaking start with the 1.0.0
release, not before, once the branding is done and I have made the choices
still open (time controls, variants, humans or bots). The policy, my
checklist and the rules the bot keeps are in [docs/LICHESS.md](docs/LICHESS.md), and what it has played with
each build in [docs/lichess-history.md](docs/lichess-history.md).

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): design and module layout
- [docs/UCI.md](docs/UCI.md): supported commands and options
- [docs/TESTING.md](docs/TESTING.md): tests, perft, strength testing
- [docs/testing/](docs/testing/): measured results, ladder baselines
- [docs/ROADMAP.md](docs/ROADMAP.md): milestones, status and known issues
- [docs/LICHESS.md](docs/LICHESS.md): the Lichess bot, its policy and rules
- [docs/lichess-history.md](docs/lichess-history.md): what the bot played
  with each build
- [docs/RELEASING.md](docs/RELEASING.md): how a release is made
- [docs/releases/](docs/releases/): release notes
- [docs/DEPENDENCIES.md](docs/DEPENDENCIES.md): dependencies and licences
- [docs/DATA.md](docs/DATA.md): datasets, books, tablebases, networks
- [docs/NNUE.md](docs/NNUE.md): neural evaluation
- [AGENTS.md](AGENTS.md): instructions for AI coding agents

## Acknowledgement of Country

Nexxus Drako Multimedia is created on the stolen lands of the Jagera and Turrbal peoples, in what is now called Brisbane. Sovereignty was never ceded. This always was, and always will be, Aboriginal land. I pay my respects to Jagera and Turrbal Elders past and present, to all Aboriginal and Torres Strait Islander peoples, and to Australian South Sea Islander peoples. Colonisation didn't end; it's ongoing, and I back First Nations-led fights for land back, treaty and truth-telling.

## Queer by design

Nexxus Drako Multimedia is queer-run and queer-made. Trans, nonbinary, intersex, asexual, aromantic, bi, pan, lesbian, gay and every other queer voice is welcome here, and actively backed. Not tolerated, backed. Transphobia, intersexphobia, homophobia, biphobia, acephobia and any other bigotry get you removed, no warnings and no debate. Trans rights are human rights.

## AI usage disclosure

This project follows the [0RWX](https://0rwx.com/) framework at level **EXECUTE (AI:X)**, which 0RWX calls AI made. Claude, by Anthropic (Claude Fable 5.2, Claude Opus 5.5 and Claude Opus 5.6, working as coding agents in Claude Code), writes the code, the tests and the documentation; I set the direction, make the decisions, run the matches and curate the result, without reading every line.

I'm not anti-AI, and I'm not pro-AI either. I'm pro choice: you get to decide what you're comfortable with, and this disclosure is here to help you do that. If generative AI really isn't your thing, that's fair, and this project probably isn't for you. And if you're bringing far-right politics along, this isn't the place for you either.

Because nobody reads every line, trust rests on the test suite, the
documentation and a history of small commits. See
[CONTRIBUTING.md](CONTRIBUTING.md) and [docs/TESTING.md](docs/TESTING.md).

## Licence

Copyright (C) 2026 Nexxus Drako Multimedia.

Vyvræl is free software, licensed under the GNU General Public License,
version 3 or (at your option) any later version (GPL-3.0-or-later). See
[LICENSE.md](LICENSE.md). It comes with no warranty.

The brand assets in [`branding/`](branding/README.md) are the exception: they
are all rights reserved and are not covered by the GPL.
