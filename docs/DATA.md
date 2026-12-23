# Data

Every dataset, tablebase set, opening book and network the project uses is
recorded here: source, licence, date fetched, size, how it is processed and
where it lives locally.

## Policy

- Large third-party artefacts are **never committed**. They live in the
  git-ignored directories `/data/`, `/nets/`, `/books/` (opening books) and
  `/tablebases/`, or outside the repository: the matches' opening file goes
  under the installer's prefix (see its entry below). Git also ignores every `*.pgn`, `*.zst` and `*.epd` file (games, archives, and position files such as opening sets and test suites), and the `*.manifest.txt` files `vyvrael-data` writes beside its outputs. It also ignores `/checkpoints/`, where `vyvrael-train` writes its checkpoints: made here, large, never committed (see [NNUE.md](NNUE.md)).
- One network is committed: the accepted net `vyvrael-40`, made here
  and 197,422 bytes long, at `src/eval/nnue/vyvrael-40.nnue`, from where
  it is compiled into the engine. Its manifest is committed too, as
  `docs/nets/vyvrael-40.manifest.txt` (see [NNUE.md](NNUE.md)). No
  other net is committed.
- Each artefact's licence is confirmed on its **official source page**, not a
  mirror, and the date it was checked is recorded.
- Anything derived from data (opening files, test suites, training sets) must
  be reproducible from the recorded source with a recorded command and seed.

## Artefacts in use

### UHO_Lichess_4852_v1 (opening positions)

| Field | Value |
| --- | --- |
| Kind | opening book (EPD positions, no moves) |
| Source URL | <https://github.com/official-stockfish/books>, file `UHO_Lichess_4852_v1.epd.zip` (download: <https://github.com/official-stockfish/books/raw/refs/heads/master/UHO_Lichess_4852_v1.epd.zip>, given by the maintainer). The installer (`install_tools.py --openings`, `scripts/openings.py`) fetches it at commit `37751b08db745aa02babfa74056dd1168b9da803` (the repository's `master` on 2026-11-23; the file itself was last changed in commit `426eca422c202ef381a1380ada1873a7f185c4b9`, 2023-10-21, and is the same at the pinned commit) from <https://raw.githubusercontent.com/official-stockfish/books/37751b08db745aa02babfa74056dd1168b9da803/UHO_Lichess_4852_v1.epd.zip> |
| Licence | CC0-1.0, as stated by the repository's `LICENSE` file |
| Licence checked on | 2026-11-21; again on 2026-11-23 at the pinned commit (`LICENSE`: CC0 1.0 Universal) |
| Date fetched | By the maintainer, for Ladder Baseline 1 (2026-11-20 or earlier; the day was not recorded). By an agent on 2026-11-23, to pin the installer's digests (from a clone of the repository at the pinned commit and from the raw address above; the two were identical) |
| File(s) and size | `UHO_Lichess_4852_v1.epd.zip`, 42,877,788 bytes; it unpacks to `UHO_Lichess_4852_v1.epd`, which the repository's README lists with 2,632,036 positions |
| Checksum | SHA-256 of the unpacked `.epd`, as recorded for Ladder Baseline 2: `7a7f6470615a69c6cf23d565417701d38732876f480af90d67b42abade35644a` (see [ladder-Baseline-2.md](testing/ladder-Baseline-2.md)). SHA-256 of the zip at the pinned commit (42,877,788 bytes, one member, the `.epd` of 174,889,110 bytes): `4e298f11e8acfa106babe02968f2e61582145e7874c59284690b20b9650e0e07`; its `.epd` has the SHA-256 above, so it is the file of the baselines. Git's own identifier of the zip in that repository is `e439636101786177ece850d3607356891c1cc2cd` (a blob id, not a SHA-256), the same at the pinned commit |
| Local path | Outside the repository; its location is the setting `OPENINGS` in `scripts/local.env`. The installer puts it at `<prefix>/openings/UHO_Lichess_4852_v1.epd` and prints that line. It is never committed |
| Processing | None. The match scripts pass it to `cutechess-cli` as `-openings file=... format=epd order=random`, and add `-srand <seed>` when given a seed (`--seed` in `match.sh`, `-Seed` in `match.ps1`), which fixes that random order |
| Used for | The openings of every match, as one of the match scripts' fixed settings (see [TESTING.md](TESTING.md)): Ladder Baselines 1, 2 and 3, the results of 0.1.0-alpha.1, 0.1.0-alpha.2, 0.1.0, 0.2.0, 0.3.0 and 0.4.0, and the calibrations of `UCI_Elo` |

### Lichess standard rated games, October 2026

| Field | Value |
| --- | --- |
| Kind | dataset (games, PGN compressed with Zstandard) |
| Source URL | <https://database.lichess.org/standard/lichess_db_standard_rated_2026-10.pgn.zst>, from <https://database.lichess.org/> (see "Lichess open database" below) |
| Licence | CC0, as the page states for database exports |
| Licence checked on | 2026-12-01 |
| Date fetched | 2026-12-01, by an agent on the Windows workstation with the maintainer's yes, naming the file and its size: `curl -fsS -C - -o lichess_db_standard_rated_2026-10.pgn.zst https://database.lichess.org/standard/lichess_db_standard_rated_2026-10.pgn.zst`, and the sums with `curl -fsS -o sha256sums.txt https://database.lichess.org/standard/sha256sums.txt` |
| File(s) and size | `lichess_db_standard_rated_2026-10.pgn.zst`, 30,982,323,881 bytes; 221,165,687,232 bytes once decompressed (as `vyvrael-data book` counted them); 95,395,628 games, as the page states and the book build counted |
| Checksum | SHA-256 `043906ebfade1bfeb7c00087590fac505370936c028525e4722e2dbd4986ae86`, the same as the line for this file in Lichess's `standard/sha256sums.txt` |
| Local path | Outside the repository, under the tools' prefix (`~/.local/share/vyvrael-tools/` by default, as `scripts/install_tools.py` uses): `data/lichess/`, beside the `sha256sums.txt` it was checked against. Never stored decompressed; never committed |
| Processing | Piped through `zstd -dc` (Zstandard 1.6.0) into `vyvrael-data book`; see the next entry |
| Used for | The Lichess bot's opening book (step 11 of the order of work) |

### vyvrael-lichess-2026-10.bin (the Lichess bot's opening book)

| Field | Value |
| --- | --- |
| Kind | opening book (Polyglot), built here from the games above |
| Source URL | none: derived from the October 2026 games by `vyvrael-data book` |
| Licence | Derived from CC0 data; not committed and not published. Whether a book ships with a release is the maintainer's open choice |
| Licence checked on | 2026-12-01 (that of its source) |
| Date fetched | Built 2026-12-01 on the Windows workstation, in 1,797 seconds (`vyvrael-data` 0.2.0, release build); to be copied to the Linux machine by the maintainer |
| File(s) and size | `vyvrael-lichess-2026-10.bin`, 25,700,784 bytes: 1,606,299 entries for 967,560 positions; its manifest `vyvrael-lichess-2026-10.bin.manifest.txt` beside it |
| Checksum | SHA-256 `5311cc30e0735685a7399de5dd6dc5165fc5b5afcc514d3b5f2082c32879a466` |
| Local path | Outside the repository, under the tools' prefix: `books/`. On the Linux machine, where lichess-bot reads it by an absolute path (see [LICHESS.md](LICHESS.md), "The opening book") |
| Processing | `zstd -dc lichess_db_standard_rated_2026-10.pgn.zst \| vyvrael-data book - --out C:\Users\<user>\.local\share\vyvrael-tools\books\vyvrael-lichess-2026-10.bin --max-entries 120000000` (the user name replaced by `<user>`), with the default filter and settings. No randomness is involved: the same games give the same file. A trial on the first 200,000 games kept (`--max-games 200000`, 3,138,504 games read, 37,663 positions) came first, and agreed with the whole month on the first moves |
| Used for | The Lichess bot's first moves, through lichess-bot's `engine: polyglot:` settings; nothing in the engine reads it |

The book's manifest, as written:

```
tool: vyvrael-data 0.2.0
engine: Vyvræl 0.2.0
command: book
arguments: - --out C:\Users\<user>\.local\share\vyvrael-tools\books\vyvrael-lichess-2026-10.bin --max-entries 120000000
input: -
input bytes: 221165687232
min elo: 2000
speeds: blitz,rapid,classical
include bots: false
max ply: 20
min games: 5
max games: none
max entries: 120000000
weight: 2 x wins + draws, scaled within a position to 16 bits
games: 95395628
skipped: 0
filtered out: 89583587
filtered out, bot: 141791
filtered out, rating: 79228656
filtered out, speed: 8977030
filtered out, termination: 268299
filtered out, unfinished: 476436
filtered out, unrated: 491375
not played out: 0
games used: 5812041
moves counted: 29227656
positions: 967560
entries: 1606299
output: C:\Users\<user>\.local\share\vyvrael-tools\books\vyvrael-lichess-2026-10.bin
output bytes: 25700784
```

The user name in its two paths is replaced by `<user>` here. What the
book gives, read with `vyvrael-data book-probe`: from the start, 1.e4
51.4%, 1.d4 30.9%, 1.Nf3 6.6%, 1.c4 5.3%; after 1.e4, c5 31.6%, e5
21.5%, e6 12.7%, c6 12.1%; after 1.e4 c5, Nf3 60.1%. `moves counted`
(the different moves held while counting, 29,227,656) came within 3% of
the default `--max-entries` of 30,000,000, hence the raised limit.

## Self-play training data (`vyvrael-data datagen`)

Nothing is fetched for this: the engine plays itself. The pilot is
recorded under "Pilot run" below and the full run under "Full run",
each with its command, its manifest, its time and a SHA-256 of the
file.

The games are played with the hand-crafted evaluation, which the tool
names itself: the network the engine has by default (the embedded
`vyvrael-40`), or a later one, does not change the data.

**A recorded run is repeated with the search it was made with.** The
versions up to 0.5.0 (tag `v0.5.0`) make the pilot run and the full run
byte for byte: their first game, 52 positions with `fnv1a64`
`2219f2e39482dd36`, is the beginning of the recorded file. Milestone 11
changes the search and with it the games, so later versions make other
data from the same command. The manifest beside each file names the
engine that made it. A test of the tool
(`datagen_makes_the_pinned_first_game`) pins the first game of today's
search, so that a change of the data never goes unnoticed.

```sh
cargo run --release -p vyvrael-data -- datagen --out data/FILE.txt --positions N [--threads N] [--seed N] [--nodes N] [--hash MB] [--resume]
```

- **A line** is `<FEN> | <score> | <result>`: the search's score in
  centipawns and the game's result (`1.0`, `0.5`, `0.0`), both from
  White's point of view.
- **A game** starts with 8 random legal plies drawn from the seed
  (`0x31031996` unless `--seed` gives another, in decimal or in
  hexadecimal with `0x`) and the game's number; then every move is
  searched with `--nodes` nodes (5,000) by the hand-crafted evaluation,
  one thread a game, with a transposition table of `--hash` MiB (16)
  emptied for each game, and `Variety` 0. An opening the first search
  scores above 1,000 is dropped. A game ends by the rules, or is
  adjudicated: a win when the score is above 2,500 for 4 plies running,
  a draw from ply 80 when it is within 10 of zero for 10 plies running.
- **Not written:** the positions of the 8 opening plies, a position in
  check, one whose best move captures or promotes, and one scored 3,000
  or more either way.
- **The file** holds whole games in the order of their numbers until it
  has `--positions` positions, so it is the same at any `--threads`
  (default 1), and a shorter run's file is the beginning of a longer
  one's with the same settings.
- **The manifest** (`FILE.txt.manifest.txt`) is written before the
  first game and rewritten every 256 games, after the file is synced to
  disk, with `complete: no` until the end. It holds the settings, the counts (games, dropped openings,
  results, endings, positions, bytes) and `fnv1a64`, the FNV-1a 64
  checksum of the file. It has no time, machine, thread count or file
  name in it.
- **Resuming:** `--resume` with the same settings carries on a run that
  was interrupted, or makes a finished one longer with a larger
  `--positions`. It checks the manifest's settings, the file's length
  and its checksum first, then plays the first game the file holds again
  and refuses a file that does not start with it (the manifest names the
  engine by its version only, and a build with another search or
  evaluation plays other games; one game is a sample, not a proof), cuts off what was written after the last
  checkpoint, and refuses a smaller `--positions`. Without `--resume` a
  file that is there is never overwritten.
- **Where:** under `/data/`, which is not committed, like the manifest.
  Progress (games, positions, positions a second for this run) goes to
  standard error.

### Pilot run (2026-12-04)

Run by the maintainer on the Windows workstation, with nothing else
running, from the tool built at commit `4966ac9`:

```sh
vyvrael-data datagen --out data/selfplay-0x31031996.txt --positions 1000000 --threads 12
```

| Field | Value |
| --- | --- |
| File and size | `data/selfplay-0x31031996.txt`, 65,204,736 bytes, 1,000,045 lines |
| SHA-256 | `9b7d814e07038774876d7a192b0d7febcf52b1c0fea027a07a041e4861a6cc9d` |
| Time | 200 seconds, from the file's creation and last-write times |
| Speed | about 5,000 positions a second on 12 threads (16 logical processors) |

Its manifest, whole:

```text
tool: vyvrael-data 0.3.0
engine: Vyvræl 0.3.0
command: datagen
arguments: --positions 1000000 --seed 0x31031996 --nodes 5000 --hash 16
seed: 0x31031996
nodes a move: 5000
hash MiB: 16
opening plies: 8
opening limit: 1000
score limit: 3000
win score: 2500
win plies: 4
draw score: 10
draw plies: 10
draw from ply: 80
positions wanted: 1000000
games: 12453
dropped, opening ended: 4
dropped, opening lopsided: 115
white wins: 5894
draws: 2355
black wins: 4085
ended by checkmate: 905
ended by stalemate: 5
ended by repetition: 506
ended by the fifty-move rule: 312
ended by insufficient material: 174
adjudicated as a win: 9074
adjudicated as a draw: 1358
positions written: 1000045
bytes written: 65204736
fnv1a64: fcab5c407e8415a5
complete: yes
```

Read from the file afterwards: every line has its three parts; White
is to move in 501,648 positions and Black in 498,397; the largest score
either way is 2,997; the results are 444,933 lines of `1.0`, 231,119 of
`0.5` and 323,993 of `0.0`. A game gives about 81 positions and a
position about 65 bytes. Of the 12,334 games kept, White won 47.8%,
Black 33.1% and 19.1% were drawn, so White scored 57.3%.

At this speed the full run of 100,000,000 positions is an estimate of
about five and a half hours and 6.5 GB, on the same machine and thread
count. The pilot's file is the beginning of the full run's, so
`--resume` with `--positions 100000000` carries it on.

### Full run (2026-12-04)

Run by the maintainer on the Windows workstation, carrying the pilot's
file on, from a later build of the tool: since the pilot's commit
`4966ac9` only the `records` command was added, and the engine and the
game-playing code are unchanged:

```sh
vyvrael-data datagen --out data/selfplay-0x31031996.txt --positions 100000000 --threads 12 --resume
```

| Field | Value |
| --- | --- |
| File and size | `data/selfplay-0x31031996.txt`, 6,521,658,504 bytes, 100,000,043 lines |
| SHA-256 | `18f04aaaea57384e522b03fc3afbe47280ff9429df4252f95c9e02d9f6a57644` |
| Time | not measured: the run started after 17:05 and the file was last written at 22:39 (UTC+10), so at most 5 hours 34 minutes for the 98,999,998 positions after the pilot's |
| Speed | at least about 4,900 positions a second on 12 threads, from that bound; the pilot's estimate was 5,000 |

Its manifest, whole:

```text
tool: vyvrael-data 0.3.0
engine: Vyvræl 0.3.0
command: datagen
arguments: --positions 100000000 --seed 0x31031996 --nodes 5000 --hash 16
seed: 0x31031996
nodes a move: 5000
hash MiB: 16
opening plies: 8
opening limit: 1000
score limit: 3000
win score: 2500
win plies: 4
draw score: 10
draw plies: 10
draw from ply: 80
positions wanted: 100000000
games: 1243855
dropped, opening ended: 456
dropped, opening lopsided: 10791
white wins: 586718
draws: 239759
black wins: 406131
ended by checkmate: 92718
ended by stalemate: 515
ended by repetition: 52441
ended by the fifty-move rule: 30572
ended by insufficient material: 17526
adjudicated as a win: 900131
adjudicated as a draw: 138705
positions written: 100000043
bytes written: 6521658504
fnv1a64: 62afbbf780a51597
complete: yes
```

Read from the file afterwards: its first 65,204,736 bytes have the
pilot's SHA-256, so the pilot's file is its beginning; every line has
its three parts; White is to move in 50,181,553 positions and Black in
49,818,490; the largest score either way is 2,999; the results are
44,284,754 lines of `1.0`, 23,482,862 of `0.5` and 32,232,427 of
`0.0`. Of the 1,232,608 games kept, White won 47.6%, Black 32.9% and
19.5% were drawn, so White scored 57.3%, as in the pilot.

## Training records (`vyvrael-data records`)

Made from the self-play file above, nothing fetched: each line packed
into the 32 bytes the trainer reads, in a seeded random order.

```sh
cargo run --release -p vyvrael-data -- records data/FILE.txt --out data/FILE.bin [--seed N] [--no-shuffle]
```

- **A record** is one position from the point of view of the side to
  move, the layout of `bulletformat`'s `ChessBoard` (MIT), numbers
  little-endian. For Black to move the board is mirrored top to bottom
  (every square index XOR 56), the colours are swapped, the score is
  negated and the result turned round.

  | Bytes | Field |
  | --- | --- |
  | 0 to 7 | the occupied squares, one bit a square (a1 = bit 0, h8 = bit 63) |
  | 8 to 23 | the pieces in the order of their squares, four bits each, the first of a pair in the low half of its byte: the kind (pawn 0, knight 1, bishop 2, rook 3, queen 4, king 5), plus 8 for a piece of the side not to move; unused halves are 0 |
  | 24, 25 | the score in centipawns, signed |
  | 26 | the result: 2 a win, 1 a draw, 0 a loss |
  | 27 | the square of the king of the side to move |
  | 28 | the square of the other king, XOR 56 |
  | 29 to 31 | zero |

- **Strict reading:** a line must be `<FEN> | <score> | <result>` with
  a FEN the engine reads, a score within 32,767 of zero and a result of
  `1.0`, `0.5` or `0.0`. One line that is not stops the command with
  the line's number; no line is skipped, and no file is left.
- **The order** is a Fisher-Yates shuffle drawn from stream `2^47` of
  `--seed` (`0x31031996` unless given, in decimal or in hexadecimal
  with `0x`), so the same lines and seed give the same file.
  `--no-shuffle` keeps the order read. The trainer reads the file from
  front to back without shuffling, which is why it is shuffled here.
- **Memory:** every record is held at once, 32 bytes each: 3.2 GB for
  100,000,000 positions.
- **The manifest** (`FILE.bin.manifest.txt`, also printed) holds the
  input and its bytes, whether and from which seed the records were
  shuffled, their count, the output and its bytes, and `fnv1a64`, the
  FNV-1a 64 checksum of the output.
- **No overwriting:** if the output or its manifest is there, the
  command stops before reading anything.

The pilot's file, converted on 2026-12-04 with the default seed as a
trial of the command (about one second): `data/selfplay-0x31031996.bin`,
1,000,045 records, 32,001,440 bytes, `fnv1a64: 0043285a742bd2e9`,
SHA-256 `590b518d08d63ac5f57956957d0cf68afe4d10f73d0631996c3bfde0f8915664`. Converted with `--no-shuffle` as well, it held
the same records in another order.

The full run's file, converted by the maintainer on the Windows
workstation on 2026-12-04 with the default seed (the time was not
measured):

```sh
vyvrael-data records data/selfplay-0x31031996.txt --out data/selfplay-0x31031996-full.bin
```

| Field | Value |
| --- | --- |
| File and size | `data/selfplay-0x31031996-full.bin`, 3,200,001,376 bytes, 100,000,043 records of 32 bytes |
| Input | `data/selfplay-0x31031996.txt`, 6,521,658,504 bytes (the full run above) |
| Order | shuffled, seed `0x31031996` |
| FNV-1a 64 | `f1c0bca95d0ae1f2`, from its manifest |
| SHA-256 | `18bbeb7f7fec82e4caefd485613c3e879580771ecad2b6509a15c35b5f71ae66` |

Its manifest names the paths as they were typed (`.\data\...`); the
files are the ones above.

### Syzygy endgame tablebases, 3 to 5 pieces

| Field | Value |
| --- | --- |
| Kind | tablebase (Syzygy: win, draw or loss, and the distance to a zeroing move) |
| Source URL | The generator, by the tables' author: <https://github.com/syzygy1/tb>. The files came from two mirrors: <http://tablebase.sesse.net/syzygy/3-4-5/> and <https://tablebase.lichess.ovh/tables/standard/> (`3-4-5-wdl/`, `3-4-5-dtz/`); 64 of the 70 files of 3 and 4 pieces from the test data of <https://github.com/niklasf/python-chess> (`data/syzygy/regular`) |
| Licence | "All tablebase files generated using this generator may be freely redistributed. In fact, those files are free of copyright at least under US law [...] and under EU law": "Terms of use" in the generator's README |
| Licence checked on | 2026-12-22 |
| Date fetched | 2026-12-22, with the maintainer's yes, one file at a time from each mirror. Both mirrors' `robots.txt` ask automated clients to stay out of these folders; the maintainer decided to fetch them all the same |
| File(s) and size | 290 files, 983,957,920 bytes: 145 `.rtbw` (396,105,616 bytes) and 145 `.rtbz` (587,852,304 bytes) |
| Checksum | Every file has the SHA-256 that <https://tablebase.lichess.ovh/tables/standard/sha256> lists. SHA-256 of the list of the 290 (`<sha256>  <name>`, sorted by name, LF): `606cf99a8ecbe993f916ef5364c256bdedff26b558f1f605e951dc25c5eb2f55` |
| Local path | `/tablebases/syzygy/` (git-ignored). Never committed |
| Processing | None. `scripts/syzygy_results.py` reads them to write `src/syzygy/known_results.txt` |
| Used for | The option `SyzygyPath`; the tests that `VYVRAEL_SYZYGY_PATH` switches on (see [TESTING.md](TESTING.md)); the SPRT of milestone 10. Ladder baselines and the calibration of `UCI_Elo` do without them |

python-chess's copies of KPvK, KQvK and KRvK are other files than the
published ones (they gave the same results in the tests); they were
replaced by the published files.
## Entry template

### *Name*

| Field | Value |
| --- | --- |
| Kind | dataset / tablebase / opening book / network |
| Source URL | official page |
| Licence | as stated on the official page |
| Licence checked on | YYYY-MM-DD |
| Date fetched | YYYY-MM-DD |
| File(s) and size | name, bytes |
| Checksum | SHA-256 if published or computed |
| Local path | under `/data/`, `/nets/`, `/books/` or `/tablebases/` |
| Processing | exact command, arguments and seed |
| Used for | what in the project depends on it |

## Licence checked, fetched only as listed under "Artefacts in use"

### Lichess open database (games and puzzles)

The source of milestone 8's builders (`vyvrael-data book`, `openings` and
`puzzles`; see [ARCHITECTURE.md](ARCHITECTURE.md), "Data tooling"). Its
page was read on 2026-12-01. The October 2026 game file is in use (see
"Artefacts in use" above); nothing else from it has been downloaded. Each
file needs the maintainer's explicit yes, named with its size, and moves
to "Artefacts in use" with its checksum and the exact command when it is
first used.

| Field | Value |
| --- | --- |
| Kind | datasets: standard rated games (PGN), puzzles (CSV) |
| Source URL | <https://database.lichess.org/>. Games: `standard/lichess_db_standard_rated_YYYY-MM.pgn.zst`, one month a file (not cumulative). Puzzles: `lichess_db_puzzle.csv.zst` |
| Licence | CC0. The page states: "Database exports are released under the Creative Commons CC0 license." Broadcast games are under CC BY-SA 4.0 instead; they are not used |
| Licence checked on | 2026-12-01 |
| Date fetched | October 2026 games: 2026-12-01 (see "Artefacts in use"). Nothing else |
| File(s) and size | As the page stated them on 2026-12-01: October 2026, 31 GB, 95,395,628 games; September 2026, 29.2 GB, 89,616,462 games; August 2026, 30.1 GB, 91,912,325 games (about 7.1 times larger uncompressed). Puzzles: 6,193,530, last updated 2026-11-11; no size stated |
| Checksum | The standard games' SHA-256 sums are published in `standard/sha256sums.txt`; a game file is checked against it before use. No checksum is published for the puzzles: their SHA-256 is computed and recorded when the file is fetched |
| Local path | Under `/data/` (git-ignored) or outside the repository. The `.zst` files are piped in, never stored uncompressed |
| Processing | Puzzles: `zstd -dc lichess_db_puzzle.csv.zst \| vyvrael-data puzzles - --out data/<name>.epd [--min-rating N] [--max-rating N] [--themes LIST] [--limit N] [--repair]`. Book: first a trial on a slice, `zstd -dc lichess_db_standard_rated_YYYY-MM.pgn.zst \| vyvrael-data pgn-check - --max-ply 20 --min-elo 2000` to see what the filter keeps, then `zstd -dc ... \| vyvrael-data book - --out books/<name>.bin --max-games N`, then a full month without `--max-games`. Opening EPDs: `zstd -dc lichess_db_standard_rated_YYYY-MM.pgn.zst \| vyvrael-data openings - --ply N --out data/<name>.epd [--min-count N] [--limit N]`. Each build writes a manifest beside its output, quoted here when the artefact is recorded. No randomness is involved |
| Used for | A tactical suite for `vyvrael suite`; the Polyglot book for the Lichess bot (step 11 of the order of work); opening EPDs |

What the puzzle file holds, as the page describes it: the header
`PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags,DailyDate`;
`FEN` is the position before the opponent's move, the first of `Moves`
(UCI notation) is that move, and the second begins the solution, which is
how `vyvrael-data puzzles` reads them (it finds the columns by name). The
page also says games between engines carry the title `BOT`, which the
book's default filter leaves out.

## Planned sources (not yet used, licences not yet verified)

These are listed so the plan is visible. Nothing below has been downloaded,
and each licence will be verified on the official page before first use.

- Lichess's evaluation database (`lichess_db_eval.jsonl.zst`, on the same
  page as above, whose CC0 statement covers its exports; to be confirmed
  for this file before first use), for the `tune` tool (step 13, after 0.3.0; its
  reader was moved there from milestone 8).

### Test suites for `vyvrael suite` (not fetched; no licence found)

The two suites named by the maintainer on 2026-11-27 for the suite runner
(see "Test suites" in [TESTING.md](TESTING.md)). Their pages were read on
2026-11-27. **Neither states a licence or terms of use for the suite
file**, so under this document's policy the decision to use them, locally
and without redistributing them, is the maintainer's. Nothing has been
downloaded, and nothing of either suite is in this repository: the
runner's tests use positions written for them.

| Field | Win at Chess (WAC) | Strategic Test Suite (STS) |
| --- | --- | --- |
| Kind | test suite (EPD positions with `bm`), tactical | test suite (EPD positions), positional, in fifteen themed parts (STS 1 to STS 15) |
| What it is | 300 positions from the book "Win at Chess" by Fred Reinfeld (first published 1958; revised by Fred Wilson in 2001), taken from tournament play | By Dann Corbit and Swaminathan Natarajan, announced from 2008 to 2014; the positions were later revised and converted by Ferdinand Mosca (2015). The number of positions is not stated on the pages read |
| Pages read | <https://www.chessprogramming.org/Win_at_Chess> (the Chess Programming Wiki, at the time a read-only recovery copy) | <https://sites.google.com/site/strategictestsuite/>, its "About" and "Download All EPDs in One File" pages, and <https://www.chessprogramming.org/Strategic_Test_Suite> |
| Official source | None is named. The wiki links to a copy kept by John Bergbom (`wac.epd`) and to a corrected `wacnew.epd`; several versions that differ in a few positions circulate | The suite's own site, above. Its download page links to a folder on Google Drive; the wiki links to copies of `STS1.epd` to `STS15.epd` of its own |
| Licence | **None stated** on the page read. (The wiki's own text is CC BY-SA 3.0, which is not a licence for the suite.) The positions come from a published book | **None stated** on the pages read. The site's "About" page only thanks the sources of the games |
| Licence checked on | 2026-11-27 | 2026-11-27 |
| Date fetched | not fetched | not fetched |
| File(s), size, checksum | to be recorded when a file is chosen: name, bytes and SHA-256 of the exact file used, since copies differ | to be recorded likewise |
| Local path | under `/data/` (git-ignored) or outside the repository; the command takes the path | the same |
| Processing | none; `vyvrael suite <file> --depth N` (or `--nodes`, `--movetime`) | none; the per-move points some copies carry in a comment operation are not read, a position is solved or not |
| Used for | a quick check of the search after a change; never a strength claim | the same |

When a file is first used, its entry moves to "Artefacts in use" with the
fields above filled in, in the commit that records the first result.
