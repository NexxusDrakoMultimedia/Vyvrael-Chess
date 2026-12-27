# Testing

Vyvræl is a 0rwx level X project, so tests are the main source of trust.
This document explains what is tested, how to run it and how to read the
results. It is updated in the same commit as any new test, suite or script.

## The three gates

Every commit must pass:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --release
```

CI (`.github/workflows/ci.yml`) runs exactly these, and then the offline
tests of the helper scripts in `scripts/tests/`: the installer, the
ladder's engines, and the match and rating scripts (see "Integration tests"
below). A second job, on Linux and on Windows, lints, tests and starts
the PEXT build (see "The PEXT build"). CI runs on pushes to `main` and to
`milestone/**` and `release/**` branches, and on pull requests.

## Unit tests

Unit tests live next to the code in `#[cfg(test)]` modules.

| Area | What is checked |
| --- | --- |
| crate root | The ASCII fallback name is ASCII; the version constant is three dot-separated numbers, optionally with a pre-release tag such as `-alpha.1` (seven accepted and fourteen refused spellings pin the rule, among them a pre-release number with a leading zero, which Cargo also refuses), and is the version written in `Cargo.toml`. |
| `rng` | Golden values for seeds `1234567` (published SplitMix64 vector), `0` and `DEFAULT_SEED`; same seed gives the same sequence; different seeds differ; `next_u32` is the high half of `next_u64`; usable in `const` context; golden values for derived streams; 1000 streams and the base generator all start differently; `next_below` golden values, range, rough uniformity and the zero-bound panic. |
| `board::Color` | Indices match `Color::ALL`; `flip` is an involution; FEN character round-trip. |
| `board::Square` | Corner indices; each of the 64 named constants has the index, display name, parse result and file/rank its name implies; file/rank round-trip; `from_index` bounds; `offset` stops at edges without wrapping; malformed coordinates are rejected. |
| `board::PieceKind`, `board::Piece` | Indices match `PieceKind::ALL`; letter round-trips in both cases; all twelve FEN piece characters round-trip; non-piece characters are rejected. |
| `board::Bitboard` | Bit position equals square index; set/clear/toggle/with/without; set operators; `more_than_one`; `lsb`/`msb`/`pop_lsb` including the empty set; ascending iteration with exact length; `Debug` diagram orientation; file and rank masks against `Square::file`/`rank`; all eight shifts against `Square::offset` for every square (no wrap-around). |
| `board::CastlingRights` | Flags are distinct bits; with/without/contains; canonical FEN display; all 16 values round-trip; any letter order parses; malformed fields are rejected; `revoked_by` for all 64 squares. |
| `board::Move` | Size is 2 bytes; all 64 x 64 x 14 (from, to, kind) encodings round-trip; kinds encode distinctly; capture/promotion/castle predicates; UCI display; promoting to a pawn or king panics. |
| `board::Position` (placement) | Empty-position defaults; `put_piece` updates the mailbox and all bitboards; `remove_piece` restores the empty position exactly; misuse panics; `is_consistent` detects five kinds of corrupted placement; `Debug` diagram. |
| `board` FEN parsing | Start position bitboards and state; every field parsed; four-field (EPD) input; extra whitespace; each `FenError` syntax variant (field count, rank count, rank length, consecutive digits, bad piece character, bad side/castling/en passant/counters); counters accept the full 16-bit range. |
| `board` FEN validation | Wrong king counts; pawns on back ranks; impossible material (nine pawns, extra pieces with all eight pawns, 26 queens) rejected and promotion-reachable material accepted; castling rights without king or rook at home (nine cases); partial rights accepted; plausible en passant squares accepted and nine impossible ones rejected; seven positions with the side not to move in check rejected, while check, checkmate and double check against the side to move are accepted. The repair mode (`from_fen_repaired`) drops castling rights without their king or rook at home (five cases, each giving the same position, hash included, as the FEN corrected by hand) and impossible en passant squares (four), both at once with a plain report of what it dropped; it changes nothing in the 14 round-trip FENs, and every other problem (eight kinds) is the same error as in strict parsing. |
| `board` FEN round-trip | 14 canonical FENs (start position, the standard perft reference positions, en passant for both sides, castling-right subsets, extreme counters) parse and serialise back byte for byte, and re-parse to an equal position; non-canonical input serialises canonically. |
| `board::zobrist` | The 781 base keys equal the Zobrist stream in the documented order; all are distinct and non-zero; ten golden key values from an independent implementation; castling keys compose by XOR and all 16 rights values hash differently. |
| `board::Position` (hash) | Golden hashes for the start position and after 1.e4 (independent implementation); incremental updates on placement equal a from-scratch recompute; side, castling and en passant each change the hash by exactly their key; counters are not hashed; en passant is hashed only when a pawn can capture (both colours, board edge, own pawns) and only when that capture is legal (five illegal cases: rank exposure, file and diagonal pins, unanswered check, Black; four awkward legal cases); editing pawns beside an en passant square, or a pinning or shielding piece elsewhere, keeps the hash right; parsed positions carry a correct hash. The pawn hash: golden values for the same two positions (independent implementation); only the pawns change it; eleven moves of every kind that matters, and a null move, keep it equal to a from-scratch recompute, and unmaking restores it; `is_consistent` detects a stale one. |
| `board` make/unmake | Each case plays a move, compares every field (including the hash) with a freshly parsed expected FEN, then unmakes and compares with the original. Covered so far: quiet piece and pawn moves, clock handling, captures, castling rights lost by king moves, rook moves and rook captures, clearing of the en passant square (hashed and unhashed), halfmove clock saturation, double pushes setting and replacing the en passant square (hashed when capturable), en passant captures by both colours in both directions and on the edge files, all four castling moves (rook placement, both rights spent, the other side's rights kept), promotions and capturing promotions to all four pieces for both colours (including capturing a rook on its home square), and an eight-move sequence unwound through every intermediate position. A null move gives exactly the position a fresh parse of the expected FEN gives, hash included (White and Black passing, an en passant square in the hash and one not in it); two null moves give the first hash back; the halfmove clock stops at its limit. |
| `board` move parsing | Kind detection for pushes, double pushes, captures, en passant (needs the en passant square), castling (king from its home square only), promotions and capturing promotions; display round-trips; malformed text and moves that do not fit the position are rejected; the documented lack of geometry checking is pinned by a test. |
| `attacks` knight | Table equals the eight-step definition built with `Square::offset` for all 64 squares; counts for corner, edge and centre squares and the total of 336; symmetry. |
| `attacks` king | Table equals the eight-neighbour definition for all 64 squares; counts for corner, edge and centre squares and the total of 420. |
| `attacks` pawn | Both colours equal the two-step definition for all 64 squares; edge files, last ranks and the total of 98 per colour; the reverse-lookup identity for every pair of squares. |
| `attacks` scan | Rook on an empty board equals rank plus file for all 64 squares; bishop counts and diagonal property; both stop at and include the first piece on each ray; a piece on the slider's own square changes nothing; a full board leaves only neighbours. |
| `attacks::magic` masks | Mask sizes for sample squares and the classic table totals (102,400 rook and 5,248 bishop entries); the rook mask of a1 square by square; for every square and every arrangement inside the mask, filling all squares outside it does not change the scanned attacks; `subsets` yields each subset exactly once. |
| `attacks::sliders` | Exhaustive: for all 64 squares and every relevant blocker arrangement (107,648 cases) the bishop and rook lookups equal the scan; 20,000 random full-board occupancies including queens; table layout and sizes; the seeded search, run twice, finds exactly the 128 embedded magic numbers and fills exactly the engine's table; a number that is not magic is refused when a slice is filled; four pinned magic numbers and a fold of all 128 (recorded from this implementation as regression pins). Which lookup the build uses is checked by the slot of one blocker. With the feature `pext` (run with `RUSTFLAGS="-C target-cpu=x86-64-v3" cargo test --release --features pext`): the slot equals a bit-by-bit definition of PEXT for every square and relevant arrangement, ignores pieces off the mask, and uses every slot of a slice exactly once; the two tests that are about the magic numbers as a lookup (a wrong number is refused, the table equals the one the seeded search fills) apply to the default build only, while the seeded search still has to find the embedded numbers. |
| `board` attack queries | Attackers of sample squares in the start position; check given by each piece kind, including pawns of both colours from both sides; positions that are not check (blocked sliders, pawns behind or straight ahead of the king); double check; only the side to move is asked about; a custom occupancy sees through a removed blocker; adjacent kings. |
| `board` diagram | The start position drawn line for line; pieces on a8, d4, g1 and h8 land where a board has them; every line of three positions is 17 characters wide, starts with its mark and has no double space. |
| `movegen::MoveList` | Starts empty; push keeps order; slice methods work through `Deref`; equality ignores unused slots; holds exactly 256 moves and panics on the 257th; `retain` keeps the chosen moves in their order (and can empty the list), and `as_mut_slice` reorders them in place. |
| `movegen` pseudo-legal | Expected move lists as sorted UCI strings with captures marked. Knights: start position for both colours, captures and own-piece blocking, a corner. King steps: both colours, captures, own-piece blocking, the centre, and that attacked squares are still generated at this stage. Sliders: bishop, rook (both colours) and queen stop at and capture the first enemy, stop before own pieces, and have no moves in the start position. Pawn pushes: 16 moves for each colour at the start, pushes blocked at the first or second square, double pushes only from the starting rank. Pawn captures: both diagonals for both colours; no capture of own pieces or straight ahead; no capture around the board edge, with the bait placed on the exact square a wrapping shift would reach, for both edge files and both colours. Promotions: four pieces for pushes and for captures, both colours; a blocked pawn cannot promote; moves onto the last rank are always promotions. En passant: both colours, two capturing pawns, none without the square, none without a capturer, no wrap around the edge for either colour. Castling: both ways for both colours; needs the right; needs empty squares between king and rook (own or enemy pieces, including b1); not out of check; not through or into an attacked square, with the crossed and destination squares each tested for both colours; an attacked b-file square is allowed. `is_pseudo_legal` says yes to exactly the generated moves: every encodable move (every pair of squares, every kind) is asked about in over 5,000 positions up to two plies from the reference positions and from positions chosen for castling, en passant and promotions, for both sides. In the same positions `noisy_moves` is exactly the captures (en passant included) and promotions of `pseudo_legal_moves`, and `quiet_moves` exactly the rest, each in the full list's order. |
| `movegen::legal_moves` | The published depth-1 perft counts of the six reference positions (20, 48, 14, 6, 44, 46); pinned pieces (including moving along the pin line); answering check by capture, block or king move; the king may not step onto attacked squares or next to the other king; checkmate and stalemate give no moves; en passant that exposes the king along the rank is illegal; the position is left untouched; legal moves keep the pseudo-legal order. |
| `perft` | Start position depths 0 to 3 (1, 20, 400, 8,902); depth 1 equals the number of legal moves; `divide` sums to `perft`, lists each legal first move once and gives 600 for `e2e4` and 380 for `a2a3` at depth 3; depth 0 and checkmate edge cases; the position is restored. |
| `cli` `search` | One line per depth and then the best move, identical on repeated runs; the exact first line from the start position (`depth 1 score cp 27 nodes 21 pv d2d4`, with the network that comes with the engine; 40 with the hand-crafted evaluation, until the first net was accepted); mates reported in moves with the right sign, stopping at the depth that proves them; checkmate and stalemate at the root; bad depths and FENs are usage errors. |
| `cli` `eval` | The exact output for the start position, ten lines: the seven of the hand-crafted evaluation and the three of the network that comes with the engine (128 hidden units, +26 for White and for the side to move); both points of view after 1.e4 (+40 for White, -40 for the side to move); quoted and unquoted FENs; material and phase lines for a lone queen; a bad FEN is a usage error. With `--net`, before or after the FEN, the three lines that follow the seven unchanged ones are what `eval::network_report` gives for the file's network, and without a FEN the output is ten lines whose last three differ from those of a plain `eval`, which shows the network that comes with the engine; a file that is no net and a missing file are refused with the file's name and the reason (status 1), `--net` without a file or given twice is a usage error. `network_report` itself gives the score of the `Nnue` evaluator from both points of view on the eight symmetry positions, which have both sides to move. |
| `epd` | A record with `bm` and a quoted `id`; several moves, odd spacing, an empty operation and no last semicolon; a semicolon inside quotes stays in the operand; an opcode alone has an empty operand; `hmvc` and `fmvn` are kept as operations and do not reach the position; a bare position has no operations. Refused: fewer than four fields, a position the FEN rules refuse, an open quote. `to_epd` (and `Display`) writes a record that reads back as the same record, for five read from text (a quoted `id` and a quoted comment with a semicolon, operations without an operand, a bare position, spacing and a `"` in operands) and for one built by hand; `id` and `c0` to `c9` are quoted, as is an operand whose `;` or spacing needs it. |
| `suite` | A suite of eleven lines written for the test, pinned line for line at depth 2: two mates in one (either of two mating moves counts), a hanging queen, a move to avoid, a best move that is wrong on purpose (failed), and lines skipped with their reason (no `bm` or `am`, a move that is not one legal move, a position the FEN rules refuse, a stalemate, whose moves cannot be read); comments and blank lines are passed over; the total line. The output is the same on every run with a depth or a node limit, fewer nodes are used with a smaller limit, a move time works as a limit, and an empty suite is zero of zero. A line whose castling right has no king at home is skipped with its reason strictly (without its `id`, as for any line that does not read), and with the repair mode (`run_repaired`, `solve_repaired`) searched and solved, ending `; repaired: dropped castling rights K`, with `1 repaired` in the last line; a suite that needs no repair gives the same lines both ways, only the count added. A position searched to depth 4 takes the nodes a direct search with the embedded network takes, which are not those of the hand-crafted search: the suite searches as the engine plays by default. |
| `cli` | No arguments writes only to stderr; `help` prints the usage text; unknown commands exit with status 2; `perft` from the start position and from a quoted or unquoted FEN; `--divide` output format, order and total; bad depths and FENs are usage errors; `bench` prints `<nodes> nodes <nps> nps` with the same count on every run, accepts `bench <depth> <threads> <hash>`, where the default hash size gives the count of the bench without arguments and other sizes run, and refuses a bad depth, more than one thread, a hash size outside the option's range and a fourth argument. `search --stats` adds six lines after the best move of a depth-3 search (21, 116 and 570 nodes, factors 5.52 and 4.91, with the network that comes with the engine), leaves what comes before them unchanged, and gives the same output wherever the flag stands. `suite` runs a file (with a byte that is not UTF-8 in a comment) and prints a line per record and the total, with the limit before or after the file and with each of the three limits, and with `--repair` before or after the file the same lines with a count of repairs; thirteen wrong command lines (no file, no limit, two limits, a bad number, an unknown flag, `--repair` twice or alone) are usage errors; a file that is not there gives status 1 and no usage text. |
| `bench` | Every bench position is a valid FEN, appears once, and is written back by `to_fen` exactly as given; the node count is the same over three runs; the speed is nodes over seconds, and 0 when no time was measured. At depth 5 the default hash size gives the plain count, a table of one slot a smaller one (it remembers next to nothing, so internal iterative reduction searches almost every position a ply shallower; before that reduction it gave a larger one), and a size no machine has is refused. In `cli`: `bench 2 --random-net 16` gives a count other than the plain one, the same wherever the flag stands and with the numbers given in full, another for 8 hidden units, and the same for that net read from a file with `--net`; without a flag the count is that of a library bench with the network that comes with the engine, and with `--hand-crafted` that of one with the hand-crafted evaluation, another count, the same wherever the flag stands and with the numbers given in full; a missing file is refused with status 1; a flag without its word, given twice (`--hand-crafted` too), both network flags together, `--hand-crafted` with either of them, and a width of 0, 2049 or a word are usage errors with their own messages. |
| `perft` copy-make | `perft_copy_make` gives the same counts as `perft` at every depth for three positions; the `--copy-make` flag works and cannot be combined with `--divide`. |
| `eval` interface | `relative_to` flips the sign for Black; an evaluator works as a `Box<dyn Evaluator>` and reports from the side to move's view; an evaluator can be moved to another thread and shared by four threads at once. |
| `eval::Material` | Piece values keep the usual orderings (bishop above knight, two rooks above a queen, rook above knight plus pawn); the start position is balanced at full material; a missing queen scores +900 or -900 depending on the side to move; rook against knight and pawn, bishop against knight, bare kings. |
| `eval` game phase | The start position is 24; kings and pawns are 0; each piece kind adds its weight for both colours; nine queens are capped at 24. |
| `eval::Tapered` | `blend` equals `mg` at phase 24 and `eg` at phase 0, is a weighted average in between and monotonic; a flat pair blends to itself; `blend(-x) == -blend(x)` at every phase, including fractional averages; component-wise arithmetic; a phase outside 0 to 24 panics. |
| `eval` piece-square tables | Visual tables map to the right squares; Black uses each table flipped top to bottom; every table is left-right symmetric; the pawn table is zero on the back ranks, accelerates towards promotion in the endgame and prefers advanced centre pawns in the middlegame; the balance is White minus Black, zero at the start, and negates when colours are swapped and the board flipped; knights and bishops prefer the centre to the rim and development to the back rank; rooks prefer the seventh rank and central files; the queen's middlegame values are small and her endgame values favour the centre; the king scores best on g1 and b1 in the middlegame, both castled squares beat the home square, every step up the board is worse, and the centre is best in the endgame; every piece kind has a table. |
| `eval::nnue` network and net file | `Network::from_parts` refuses a hidden width of 0 or above 2048 and each part of the wrong size; random nets are reproducible, differ by stream and stay within their ranges, and the feature weights reach both ends of theirs. FNV-1a matches three published values; a net of 1, 8 and 128 hidden units survives writing and reading; the header's fields sit at the documented offsets and a 128-unit file is 197,422 bytes; the test net's checksums are pinned as golden values; a short file, a wrong magic, version, input count, hidden width, activation or quantisation constant, a file one byte long or short, a damaged payload byte and a damaged checksum are each refused with their own reason. A net whose bias and 32 largest weights of one unit add up to 32,767 is accepted and one reaching 32,768 is refused, whatever the signs. Each of the eleven reasons for refusing a net reads word for word as pinned, with a different number in each field. |
| `eval::nnue` features and accumulator | Six feature numbers are the documented ones; each perspective numbers all 768 features exactly once, and sees a piece as the other perspective sees its colour-swapped mirror; an empty board gives the biases; a net with weight 1 for own pieces and 100 for the other side's counts both in each half; a lone piece turns on exactly its own feature, for every piece and square; on six positions the colour-swapped mirror exchanges the two halves, and the sums equal a square-by-square reference in 32-bit arithmetic. An accumulator worked out from its parent's equals one made from scratch after every move of copy-make walks from seven positions (more than 150,000 moves: captures, double pushes, en passant, castling on both sides for both colours, promotions with and without a capture) and after every ply of twenty random games of up to 300 plies in which it is never made afresh; a null move leaves it unchanged, two positions far apart will do, and `refresh` gives the from-scratch sums. |
| `search` with a network (`search/network_tests.rs`) | Only a network evaluator hands the search a network, and only then are accumulators allocated. Against the same network hidden from the search (so that every evaluation adds up the whole board), the search with kept accumulators gives the same outcome and node count: at fixed depths 1 and 4 on eight positions, iterated to depth 5 with a table over two positions in a row, for `reply_value` at depths 0 and 2 after each of Kiwipete's 48 moves, and cut short by node limits of 1, 500 and 20,000. In all of them every evaluation also checks its accumulator against one made from scratch. |
| `eval::nnue` output layer | A one-unit net gives the score worked by hand for the start position (55); the activation passes nothing below zero, clips above `QA` and loses nothing at exactly `QA`; the side to move's half meets the first half of the output weights; for random nets of 1, 8, 128 and 256 hidden units on six positions the integer score is within `1 + 400 / 16,320` centipawns of the same computation in floating point; the largest net with the largest weights gives `MAX_EVAL` and `-MAX_EVAL`, limited and not wrapped; `MAX_EVAL` is below the mate scores (checked at compile time). |
| `eval::nnue` file loading | A net written to a file is read back equal; a missing file and a folder are refused as unreadable (a folder with the same words on every system), a file with one bit changed by its checksum, nine bytes of text as too short; a file one byte longer than the largest net (3,158,062 bytes, pinned) is refused by its length, with the exact message. Files are written to the system's temporary folder under the process's number and removed afterwards. |
| `uci` with a network | `eval` sends the seven lines and then the three of the network in use, ten in all, with `UseNNUE` on or off: the network that comes with the engine when no `EvalFile` is set, the file's when one is loaded (other lines than the embedded network's), and the embedded network's again once the file is dropped. Against direct library searches of Kiwipete at depth 4 (score, nodes, move): an engine as it starts, with no option set, answers what a search with the embedded network answers, which differs from the hand-crafted answer, and so does one with `UseNNUE` switched on by the option; with `UseNNUE` switched off it gives the hand-crafted answer, and nothing is said about `UseNNUE` either way; with `EvalFile` and `UseNNUE` set, in either order, or `EvalFile` set on an engine as it starts, the engine answers what a search with that net answers, which differs from the hand-crafted answer, after saying which file it loaded; with `UseNNUE` off, `EvalFile` alone, or `UseNNUE` switched on and off again, gives the hand-crafted answer and no message about `UseNNUE`; a file with a damaged byte and a missing file are each refused with the reason, the option keeps the earlier path and the earlier net still plays; `<empty>` and an empty value drop the file's network and the embedded one plays again, with only the loading said; a file dropped while a search runs does not change that search, and nothing is said. A missing file given to an engine as it starts is refused with the reason, `EvalFile` is empty again and the embedded network still plays. Weakened play (`UCI_LimitStrength`, `Seed` 1) searches with the evaluation in use: the same every time with the network, the hand-crafted engine's answer with `UseNNUE` off, and the two report different scores. The file nets are random ones from the test streams. |
| `eval::nnue` embedded network (`embedded.rs`) | The net file compiled into the engine is the one of `docs/nets/vyvrael-40.manifest.txt`: 197,422 bytes, the payload's checksum `21d99f3739c0438a` in its header, 128 hidden units, and the network read from it writes the same bytes back. Six scores are pinned as `vyvrael eval` printed them when the net was accepted (the start position, +26; a queen up with either side to move and a queen down; a king and pawn, and a king and rook, against a lone king), so they change only if the file or the inference does. `embedded` hands out one shared network every time. `default_evaluator` is the embedded network: named `nnue`, holding that network, with its scores on the hand-crafted evaluation's eight positions, which are not all the hand-crafted scores. |
| `eval::nnue::Nnue` | Colour symmetry on the hand-crafted evaluation's eight positions, with more than four distinct scores among them; the evaluator's score is the output layer's for the side to move on each of them, and for a queen-up position with either side to move the accumulator is the same and each side gets the output layer's score for its own half first (a network's score for one side need not be the negative of the other's); it works as a shared trait object on four threads and is named `nnue`. |
| `eval::HandCrafted` | Colour symmetry on eight positions (a position and its colour-swapped mirror score the same for the side to move, and every part of the breakdown negates); the side to move only changes the sign; the start position is exactly level; the breakdown after 1.e4 adds up by hand; material outweighs placement; the total equals material plus the blend at the position's own phase for twelve positions covering seven different phases; one advanced king scored exactly at three phases (-7 with queens and rooks on, +18 with queens only, +44 with bare kings); it is named `hand-crafted`. (`default_evaluator` is no longer this one: see the embedded network's row.) |
| `search` scores | The ranges nest (evaluations below `MATE_BOUND`, mates below `INFINITY`); `mated_in` and `mate_in` mirror each other; quicker mates and slower defeats score higher; ordinary scores are not mate scores; `moves_to_mate` counts full moves with the right sign. |
| `search` negamax | Alpha-beta returns exactly the score of an unpruned minimax on nine positions (to depth 3 on quiet ones, depth 2 on busy middlegames, because unpruned minimax with a quiescence search at every leaf is very expensive there; without check extensions, which search deeper than minimax and are not pruning), visits no more nodes, restores the position, and names a move that leads to that score; pruning more than halves the work at depth 4 in a rook endgame; a hanging queen is taken; mate in one and mate in two are found at the right depth with the right score, and not one ply early; the losing side sees mate coming; checkmate and stalemate at the root; the three stalemating moves of a queen ending are avoided at depths 1 to 3 and no mate is reported before it is there; node counting; depth 0 is rejected. Killer moves: after a depth-5 search of the start position without check extensions the root and the plies from the horizon down have none, plies 1 to 4 hold at least four between them, none a capture or a promotion; the same search finds the same ones, and the next search starts without any. History: after a depth-5 search of the start position both sides have first moves with a positive value and with a negative one; the same search gathers the same history, and the next search starts without any. Null-move pruning: the reduction is 2 plus a quarter of the depth; the pieces of the side to move are counted without pawns and king; a null move applies a queen up at depth 3 and not below depth 3, with the evaluation below beta, with a mate score as beta, after a null move or during a verification, in check, with pawns and king alone, or switched off; against the same search without it, it saves over a quarter of the nodes on the start position at depth 6 and on two middlegames at depth 5 with no verification; in three pawn endgames at depth 7 no null move is tried and the search is the same node for node; in the rook endgame every fail-high is verified; four mates are found with the same score and move. Late move reductions: the reduction at seven points worked out by hand; from depth 3 and the fourth move on it is at least one ply, never less for a later move or a deeper search, and always leaves a ply; none below depth 3; the table of logarithms is within one thousandth of `ln`; against the same search without them (both without null moves) they save over a quarter of the nodes on four positions, with fewer than half of the reduced moves searched again; four mates are found with the same score and move. Principal variation search: against the same search without it, with no null moves, reverse futility pruning or reductions, the root's value and move are the same on four positions, some moves are searched again with the whole window, and none without it; with every pruning on, four mates are found with the same score and move. Aspiration windows: a root search with a window 50 to 100 above the value fails low with a move, one 50 to 100 below fails high with a move, and one a point either side gives the value, on two positions; against deepening without them, with no null moves, reverse futility pruning or reductions, the root's value and move are the same on four positions, some windows miss and are widened, and none without them; with every pruning on, seven mates are found with the same score and move, three of them (mates in 3 and 4) seen only after depth 4, where the iteration that finds them starts with a window, and a window is shown to miss. Reverse futility pruning: at each depth from 1 to 6 an evaluation exactly the margin (100 a ply) above beta cuts off with the evaluation less the margin and one point less does not; not above depth 6, not against a mate score, not in check, not switched off; against the same search without it (both without null moves and reductions) it saves nodes on four positions; four mates are found with the same score and move. Late move pruning: the limits from depth 1 to 6; not deeper, not in check, not where a null move is verified or the tablebases limit the score, not switched off; against the same search without it (both without null moves, reverse futility pruning and reductions) it saves nodes on four positions; four mates are found with the same score and move; on the positions of seeded random games every mate it reports is one that the search without it finds too; whether a move gives check, worked out without making it, agrees with making it for every move of such games, castling, captures, promotions and en passant among them. Futility pruning: the margins from depth 1 to 6 and the same conditions; with alpha exactly at the evaluation and the margin every quiet move after the first is skipped and that sum is the score, one point lower and none is; it saves nodes on four positions, finds four mates with the same score and move, and invents none in the same random games. Pruning by exchange: the margins for quiet and other moves and the same conditions; the short cut that spares the exchange evaluation never changes its answer, for every move of random games and seven margins; it saves nodes on four positions, finds four mates with the same score and move, and invents none. The "improving" flag: it compares with the same side's last move, or the one before if that was in check, and is unknown otherwise; positions in check are not evaluated for it; an improving side needs less of a margin for reverse futility pruning; it changes the work, and finds the same mates. Singular extensions: each condition for testing the table's move (depth, the table's bound, depth and score, checks, the fifty-move rule, the limit along a line, the check of a mate, weakened play); the search without the move does not play it and leaves the table's entry as it was; the only legal move is singular; some moves tested are extended and some are not; lines of forced moves end inside a node limit; the same mates are found. Correction history: which results show an error; each condition for learning; the correction is added wherever an evaluation is asked for, never makes a decided score, and is forgotten by the next search; none while checking a mate, in weakened play or switched off; the table tells sides and pawns apart, learns a steady error up to its limit and leaves a right evaluation alone; it changes the work, and finds the same mates. Continuation history: gathered in a search and kept for one; the two moves looked back to, none before the root, for a null move, in weakened play or switched off; without prunings and reductions it changes the work and no score or move. Internal iterative reduction: one ply from depth 4 up when a table is lent and it gave no move, none at depth 3, none with a move from the table, none without a table however deep, none switched off; deepening with a table on four positions, it reduces some positions on each and the four together visit fewer nodes than without it; four mates are found with the same score and move, and three deeper ones, where positions are reduced, with the same score (the check of a mate finds the mate in 3 a reduction hid, known issue KI-16 before it). Check extensions: a position in check gets one ply more, one not in check none, none switched off; a position in check at depth 0 is one node of the main search and the rest of the quiescence search's, where without them every node is the quiescence search's; four ordinary searches extend some positions, none without; every mate found without them is found with them, and none longer. Reverse futility pruning and the null move share one static evaluation: the first to need it fills the cache, the second reads it (a cache holding another value is believed, which shows it is read and not worked out again), and a pruning that stops before asking leaves it empty. Root moves: restricted to two quiet moves where a queen can be taken, the search answers with the better of them and its own value, below the free search, leaves the root out of the table, answers within the list at every depth when iterating, and with an empty list is the free search. The verification of a null move: with a rook far above beta, where reverse futility pruning would answer at once, it visits more than three positions beyond the null move's own search, agrees with a plain search of the position at the reduced depth, and leaves no flag set. |
| `search` draws | Bare kings and single minor pieces are insufficient, anything that might mate is not; knights going out and back repeat the start position; the same placement with the other side to move does not; with a made-up history, a matching key an odd number of plies back or beyond the halfmove clock's reach does not count; empty and short histories are safe; the fifty-move threshold is 100 plies. In search: the losing side takes a repetition from the game history that it cannot see without it; a perpetual check with no game history is a draw by the hashes the search records on its own way down (three plies do not reach it without check extensions and do with them), both when the line returns to the root and when it returns to a position one ply below it, and those hashes are all taken back afterwards; the fifty-move rule ends a line that had a mate, except when the mate lands on the hundredth ply; bare material is a draw inside the tree, at the first node of every line (checked by node count). |
| `search` principal variation | On five positions (to depth 3 or 4 on quiet ones, depth 2 on busy middlegames) the line starts with the best move, consists of legal moves, runs at least the full depth (longer where a check was extended), and ends in a position whose quiescence value (seen from the root side) equals the reported score; the line of a mate in two is three plies and ends in checkmate; no line when the root has no legal move. |
| `search` limits | `Limits` constructors and combinations. A node limit stops the search exactly at the limit and leaves the repetition history as it was; a search cut short at three different limits answers only from the root moves it finished, never from the one it was working on; a generous limit changes nothing; a raised stop flag ends the search before the first node while an unraised one does not disturb it; a deadline already passed ends the search within one check interval. A deadline cell (`DeadlineCell`) is empty when made, holds the moment it is given and is emptied by `None`; a moment before the cell was made is kept as one that has passed; `earlier_deadline` gives the earlier of the limits' deadline and the cell's, or whichever one is set. In the search, a cell never set changes nothing (the same outcome and nodes on Kiwipete at depth 4); a passed deadline in the cell ends the search within one check interval, with or without a far deadline in the limits, and a far one in the cell does not lift a passed one in the limits; a deadline set from another thread 50 ms into a search with no limits ends it, no earlier, within five seconds and with a move. `Limits::mate` sets only the mate limit. |
| `search` iterative deepening | Iterating to depth 3 equals a direct depth-3 search on three positions, with one report per depth that matches a direct search of that depth and with nodes and time increasing; iteration stops at the depth where a mate is proven (3 for mate in two, 2 for being mated in one) and not before: a mate in two already seen at depth 1 through quiescence is searched on to depth 3; it ends after one iteration when the root is checkmate or stalemate; a node limit that interrupts an iteration returns the last completed depth; a first iteration of ordinary length (Kiwipete's, longer than the ordinary interval between looks at the clock) completes even with a one-node limit, a raised stop flag or a passed deadline, and a limit reached between iterations does not count as an interruption; a long first iteration (eight queens a side, some 600,000 nodes) is ended by a raised stop flag and by a passed deadline once its first root move is done and at most 65,536 nodes later, unreported, with a legal move worth at least the first move's exact value and the path unwound, and the search can be used again; a one-node limit does not end that long first iteration; where the first root move alone is long (nine queens a side), a raised stop flag and a passed deadline end it at exactly 65,536 nodes, unreported, with that move (the first in the ordering), the static evaluation as its score, a line of that move alone and the path unwound; a depth limit of 0 still searches one ply; a `Search` stopped by a limit can be used again and starts afresh. The selective depth is the deepest ply visited: 1 after one move from the start position, more than 2 after two (quiescence goes below the depth), 3 for a queen trade below a depth of one, 0 with no legal move, and afresh for each search from the root and each iteration, while a root search made again in the same iteration (as after a missed aspiration window) keeps the deepest ply of the one before; every report carries the value of its own iteration, which in the rook endgame tested is not below the depth (it can be, where every line ends sooner in a draw by rule). A mate limit ends the iteration at the first depth that shows a mate that short (depth 1 for a mate in two seen through quiescence, where the unlimited search goes on to depth 3); a shorter mate asked for than there is, a mate against the side to move, or no mate at all end nothing early. The check of a mate: from `8/3k4/8/3K4/8/8/8/7Q w - - 0 1`, deepening with a table and internal iterative reduction (which reduces positions there) finds a mate in 4 within the depth, the one check finds the mate in 3, both are reported in that order, and the search ends with the mate in 3 unstopped; on three mates the check confirms, the last report is the outcome, move and all, with one report a depth; a node limit ten nodes into the check stops it, and the mate in 4 the iteration found stands as the outcome and the last report. |
| `search` statistics | Rates are thousandths rounded down, with none for a count of zero and no overflow. Depth 1 from the start position: 20 quiescence nodes of 21, no cutoff in the main search or by a move in quiescence, between 1 and 19 stand-pat cutoffs; one quiescence position good enough as it stands counts exactly one stand-pat cutoff; queen takes queen is one cutoff by the first move. On three positions the first-move cutoffs are among the cutoffs and the quiescence nodes among the nodes, and the same search again counts the same, not double. The lines of text: nodes per depth as differences, the branching factor in hundredths, rates as percentages with one decimal, `-` where there is nothing to divide by, and no factor after an iteration that added no node. |
| `search` transposition table | The table: 65,536 slots to the MiB, always a power of two, one bucket of four at least, and a size no machine has is refused, not died of; an entry comes back from its 64 bits as it was packed; what is stored is found and nothing else (a hash of 0 included; another position wanting the same bucket is not given it); the same position searched less deep does not displace a deeper result, deeper or equal does, a result without a move keeps the known move; four positions share a bucket and a fifth takes the place of the shallowest; a deep result of an earlier search gives way before a shallow one of this search, unless this search met it again; ages go round after 64 searches; mate scores are kept as distances from the position. In the search: on five positions the search with a table (without internal iterative reduction, which reduces only with one) gives the score of the search without, in fewer nodes, and a move that, searched again without a table, is worth exactly that score (not always the same move: in the queen against two pawns ten moves are worth 695 at depth 5); four mates are found at the same distance; the same position searched again takes less than a quarter of the nodes, and after `clear` the first search's count again; a table filled from a position with a low fifty-move count does not hide the draw at a count of 98. `hashfull` counts the slots per thousand with a result of the current search over the first thousand slots, or over all of a smaller table, and is 0 again when a new search begins and after `clear`. The statistics count no probe without a table; with one, a probe for every main-search position below the root, the hits among the probes and the cutoffs among the hits, and a higher hit rate when the search is made again. The comparison of a search with a table and one without is made on exact searches, with null moves, reductions, reverse futility pruning and internal iterative reduction off. |
| `search` move ordering | Continuation history (`history.rs`): a move is known by its piece and destination, after an earlier one and not the other way round; values stay within the limit; a quiet move's score is its history plus its continuation history after each earlier move, which moves no killer or capture; the picker agrees with the full sort. Killers (`ordering.rs`): the two newest are kept, the newer first, never one move twice; a second killer that cuts off again changes places with the first, and the oldest is forgotten; they go after the captures that do not lose material and before the other quiet moves and the losing captures, the table's move still before all of them and tried once when it is a killer too; a killer that is not a quiet move of the position (a move it does not have, or the squares of one of its captures) changes nothing. The table's move goes to the front of the order and nothing else moves; a move that is first anyway stays first once; no move, or one the position does not have, leaves the order as it was. The main search's staged move picker gives exactly that order for no table move, every generated move, a move of another position and a move with the right squares but the wrong kind, with no killers and with every pair of killers drawn from quiet moves of the position, a capture or promotion of the position, a quiet move recast as a capture and a move of another position. The table's move comes out before any move is generated, and a move the position does not have makes the picker generate at once; the best capture comes out before the quiet moves are generated, and so does a killer. History: the quiet moves that are not killers go by their history, the best first, and as generated among equals, however high or low a value stands, never above a killer or below a losing capture; the other side's history does not count; without a history they stay as generated; and with a history the picker gives exactly the order of the full sort on four positions, for no table move and every generated move, with and without killers. The history table (`history.rs`): the bonus is 16 times the square of the depth up to 1,200; a value belongs to one side and one pair of squares; a reward and a punishment of 400 leave -9; a thousand rewards and punishments bring a value near the limit of 16,384 and never past it, and it can still come down. |
| `search` static exchange evaluation | Hand-worked exchanges: free and defended pieces, even trades, a recapture that is not made because it would cost more, x-rays through rooks, a bishop and a pawn for both sides, kings that capture only what is not defended, quiet moves onto safe and attacked squares, promotions with and without a capture, a pawn that promotes while recapturing, en passant (also opening a file), castling. Against an oracle: for every move but castling of every position two plies around thirteen busy positions (more than 400,000 moves), the value equals that of the same exchange played out move by move on copies of the board. The oracle was checked by breaking the evaluation on purpose (x-rays, promotions, en passant, the right to stop): each break makes it fail. |
| `search` quiescence | A quiet position is worth its static evaluation; a winning capture is played out; a queen does not grab a defended pawn at depths 1 to 3 (the horizon effect); no standing pat in check (checkmate is scored by ply, a forced recapture is followed); queen promotions are considered; it terminates on a position full of captures in under a million nodes and restores it; bare kings after a capture are a draw; which moves count as tactical. Capture ordering: most valuable victim first, least valuable attacker breaking ties, promotions and en passant in their place, and the ordering only reorders (same moves, captures before quiet moves, generation order kept when nothing can be captured). Out of check quiescence tries only the tactical moves, and their order is exactly that of the full capture order with the other moves left out, whether they come from every move or from the captures and promotions alone (`noisy_moves`), both as a stable sort and as handed out one at a time by `QuiescencePicker` (and in check the picker gives the full capture order), on eight positions with promotions (with and without a capture), en passant, and many captures of equal key that must keep their order (queens facing queens, pawn chains facing each other). The minimax-agreement and principal-variation tests now value their leaves with a full-window quiescence search. Stalemate at the horizon is a draw whatever the window, and a one-ply search does not walk into one; the two shortcuts that rule stalemate out without playing moves agree with full move generation on every position not in check of five trees (over 5,000 positions, with pins, en passant and stalemates), and a position whose only movable piece is pinned is recognised as stalemate. In check there is no standing pat (a skewered queen is not counted as material kept). A dead position is valued by its evaluation on its own, at ply 0, and as a draw inside a line. Out of check a capture that loses material is left out (a rook facing a pawn defended by a pawn is judged as it stands, in one node, and takes the same pawn undefended); in check it is tried like every move, and a position whose only way out of check is such a capture is not called mate. The main search's order: a capture that loses material comes after the quiet moves (queen takes queen, the quiet moves as generated, then the two captures that lose the queen, in the order of their victims), and where nothing is defended the order is that of the victims; whether a capture loses is a matter of the whole exchange (a defended pawn, an even trade, a second attacker behind the first, a promotion that is taken, en passant met by a recapture); both orders only reorder. Delta pruning: a free pawn is taken when alpha is one point within what the capture could hope for (the standing-pat score, the pawn and the margin) and left out, in one node, when alpha is exactly that or more, the value reported being that hopeful figure; a promotion counts for what the queen adds; a capture that gives check is tried however high alpha is, and so is the only way out of a check. `ordering::gain`: what a capture takes, whether defended or not, en passant, and what promotions add, with and without a capture. With an evaluator that says 29,750 and a window of mate scores, the capture of a queen left out by delta pruning is reported as 30,871, the largest score that is not a mate, not as the sum 30,950. |
| `movegen` move input | `find_legal_move` returns every legal move of five positions from its text and agrees with the trusting parser on them; it refuses moves no piece can make (which the trusting parser accepts), the other side's moves, pinned pieces, moves that leave the king in check, promotions without or with a wrong letter, castling through an attacked square, and a dozen strings that are not moves. |
| `movegen` SAN input and output | `find_san_move` reads pawn and piece moves, captures and en passant, tells a pawn on the b-file from a bishop by the letter's case, and castling written with letters or zeros (not when it is not legal); a promotion needs its piece, with or without `=`, and not a king; a text that fits two legal moves gives none, and file, rank or whole-square disambiguation picks one; a pinned knight does not count, so the text means the other; check and annotation marks and the long form are accepted and 19 kinds of nonsense give nothing; on five positions every legal move is found from its piece, origin, destination and promotion written in full. `to_san` writes pawn and piece moves, captures, en passant, both castlings, promotions with and without a capture, check and mate as game scores do; it gives as little of the origin as tells a piece apart (none, the file, the rank, or both with three queens) and none when the rival is pinned; and what it writes for every legal move two plies deep from six positions, over ten thousand moves, reads back as the same move. |
| `uci` command parsing | Each command is recognised; blank lines, extra white space, a trailing carriage return and unknown words before a command are forgiven; unknown lines are reported as such and commands are case-sensitive; `position` from the start or a FEN, with and without moves, and six malformed forms; `go` with clocks (any negative number counts as zero and what follows it is still read), with depth, nodes, move time and `infinite`, with `ponder`, and skipping parameters without a usable value; `setoption` with names and values containing spaces, without a value, with an empty value, and four malformed forms. `d` and `eval` are commands only as the whole line: with a protocol command after them that command is read, and anywhere else they are unknown. `go searchmoves` reads the words up to the next parameter, wherever it stands and whatever they are; an empty list is no list; given twice, the lists add up. `go mate` reads its number, alone and with other limits, and is skipped without one. |
| `uci` output | Scores as `cp` or as `mate` in the engine's own moves, negative when it is the one mated; `info` lines with depth, score, nodes, speed, time and line, without a `pv` word when there is no line, with no division by zero for an instant search, and with the speed taken from the full time; `bestmove` with a move and `0000` without one, with `ponder` and a reply when there is one, and never a reply to `0000`. `seldepth` follows the depth, and is left out when it is 0. `hashfull` goes between the speed and the time when the search has a table, and is left out when it has none. When asked for, `wdl` and the model's three figures follow the score (also a mate score) and nothing else about the line changes. |
| `uci` win, draw and loss | The module's exponential agrees with the standard one to twelve digits from -40 to 40; the model's figures at six scores, worked out by hand; for every score from -3000 to 3000 the three add up to 1000, mirror those of the opposite score, and the win never falls as the score rises; a forced mate is a certain win or loss. |
| `uci` time management | No clock and no move time means no time limit, also when only the other side's clock is sent; `movetime` is used less the overhead and takes precedence over a clock; the overhead is the one passed in (six values from 0 to 60 s, for a move time and for the last move before a time control), caps the time without shortening an ordinary share, and moves the deadline; each side uses its own clock and increment, and a clock sent without increments works and does not borrow the other side's; `movestogo` divides the time, and 1 or 0 allows all that is left less the overhead; the plan never exceeds the clock for 96 combinations of time, increment and moves to go, including a large increment on an almost empty clock (1 ms); limits combine the deadline with depth and nodes; `infinite` switches the clock off. A clock at or below the overhead gets no time, whatever the increment, and one millisecond more gets that millisecond. For known issue KI-12 (kept after 0.2.0 as an accepted limit; see "Move Overhead taken off first") a game without increment is played out against the plan alone: the flag never falls (before the fix it fell on move 150 from one second and on move 77 from a tenth of a second), and with half a millisecond a move unaccounted for it falls on moves 162 and 94 (before: 123 and 55) |
| `uci` engine | These tests run on an engine started with `UseNNUE` off (the helper `engine()`), so they pin what the hand-crafted search answers (moves, scores, node counts) and a new network does not move them; `default_engine()` is the engine as it starts, with the network on, and the tests of the network use it or switch `UseNNUE` on. `uci` and `isready` are answered; `go depth` makes exactly the search a direct call makes (same nodes, line and best move), which is the check that the protocol layer changes nothing; a new engine is at the start position; `position` with moves equals the same position as a FEN; an illegal move (five kinds) or a bad FEN refuses the whole command and keeps the position; the game history reaches the search (a repetition found only with it); `ucinewgame` resets; no legal move gives `bestmove 0000`; mates are reported in moves; node and move-time limits end the search; an infinite search and a bare `go` answer only after `stop`, and `isready` is answered meanwhile; `go ponder` answers only after `stop` too, even when its search is over, ignores the clock it is sent (with a millisecond left it reaches depth 5 at full strength, and the deepest weakening completes every pass, where a plain `go` stops after the first depth or pass), and every way out of it (a new `go`, `position`, `ucinewgame`, `quit`, the end of the input) gives one `bestmove`, drawing no random numbers at full strength; `ponderhit` starts the clock then (a 400 ms move answered at least 300 ms after a `ponderhit` sent 300 ms into the ponder search), a ponder search that is over answers at `ponderhit` at once, one limited only by depth, nodes or a mate answers after `ponderhit` without `stop`, one with no time limit (`infinite`, a bare `go ponder`) still waits for `stop`, after it a weakened search and a varied one answer once without `stop` (the varied one, with no depth limit, only because the clock reaches it), and `ponderhit` with no ponder search (none, an ordinary one, after `stop`, a second time) is reported and changes nothing; with `Ponder` on, `go depth 3` from the start position answers `bestmove` with the first move of the library search's line and `ponder` with the second, legal after it, its `info` lines unchanged, while off it answers as before and weakened it names no reply; with `Variety` it names none in the first twelve full moves, whether it keeps the best move (`Variety` 1 with a hanging queen to take, which names its reply without `Variety`) or plays another (100 from the start position), five seeds each, and names one again later in the game; `stop` ends a long search within two seconds, and says nothing without a search; `position` and `ucinewgame` end a running search before they act; `go infinite depth 1` searches one depth and still waits for `stop`; `go` thinks on the clock of the side to move, for both sides; `Move Overhead` reaches the clock (five seconds kept back from a five-second move time answers at once, and none kept back lets the search past the first depth); limited strength is given the game's history and the limits of `go`; full strength draws no random numbers; weakened play draws from the strength stream of the seed, checked against the library for six seeds; a second `go` ends the first; `quit` ends the search and the loop; what is not understood is reported with `info string`; every output line is a protocol line; at the end of input a search is allowed to finish and an infinite one is stopped; lines that are not valid UTF-8 are reported and the commands after them still obeyed, with the running search still reporting; a read error ends the loop only after the search has reported. `d` sends the board, FEN, hash key and checking pieces (both pieces of a double check) and `eval` the seven lines of `eval::report` and then the three of the network that comes with the engine (ten in all, the same with `UseNNUE` on or off), every line as `info string`; sent during a search they arrive as whole blocks and the search prints what it prints without them. With `UCI_ShowWDL` on, every `info` line of a full-strength and of a weakened search has `wdl` and three numbers adding up to 1000 straight after the score, and without them the output is the plain search's, move included. With `SearchStats` on, a depth-3 search of the start position sends six `info string stats` lines between its last `info` line and `bestmove` (21, 74 and 574 nodes; the two count lines equal those of the library's own search) and is otherwise unchanged; a weakened search sends none. The table lasts a game: the same `go depth 5` again takes less than a quarter of the nodes with the same move, and after `ucinewgame` the output is the first search's line for line. `Hash` sizes the table from the next search on (2 MiB is 131,072 slots); the same size named again keeps the table, another size empties it, a refused value changes nothing. `Clear Hash` makes the next search the first search of the game again, line for line, in any letter case and with a value sent along, once per press; it says nothing and changes no option; pressed during a search, it leaves that search its table and empties it before the next. `go searchmoves`: the answer and the first move of every line shown are among the moves named, in either order of the parameters, and the next search is free again; a word that is no legal move (unknown, of the other side, leaving the king in check, or a repeat) is reported and left out, and if none is left all moves are searched; with `UCI_LimitStrength` it is not used and says so. |
| `search` numbers to be tuned | `tune.rs`: a normal build stores nothing and has no options for them; the defaults are the constants. Only with the feature `tune` (`cargo test --release -p vyvrael --features tune --target-dir target/tune`): each is set by its name within its range and no other moves; each method reads its own; each, at either end of its range, changes what a search visits; each has an option, and one reaches the engine's search. |
| `uci` options | Every declared option can be set to its declared default, which changes nothing (so the declaration and the real default agree); option names ignore letter case, for every option in three spellings, but must match in full, and `true` and `false` must be lower case; an unknown option is refused; `Hash` accepts 1 to 65536 and refuses eight kinds of bad value and a missing one, keeping the old value; `Threads` accepts 1 and refuses anything else; `Seed` is 0 by default, accepts 0 to 2147483647 in decimal and refuses larger numbers, negative ones and hexadecimal; the old `DeterministicRNG` and `RngSeed` are unknown options; `Variety` is 0 by default, accepts 0 to 100 and refuses five kinds of bad value; `UCI_LimitStrength` is off by default; `UCI_Elo` is 1330 by default, accepts 830 to 2070 and 1100 (0.3.0's default), refuses the numbers next to its ends (829 and 2071) and the lower ends of the earlier ranges (400, 720 and 730), and does not switch limiting on; `Move Overhead` accepts 0 to 5000, refuses six kinds of bad value and a missing one, and is not known under four near-miss spellings of its two-word name; the declared options are exactly the thirteen, in order, `Ponder` tenth, `UseNNUE` and `EvalFile` after it and `Clear Hash` last; `UseNNUE` is declared on (`option name UseNNUE type check default true`) and is on in the default options, reads `true` and `false` and refuses five other values; `EvalFile` is declared as a string with the default `<empty>`, keeps a path as sent (a space, backslashes), reads an empty value and `<empty>` as no file and refuses a missing value; `UCI_ShowWDL` is declared off, reads `true` and `false` in any letter case of its name and refuses anything else. In the engine: `uci` lists the options after the `id` lines and before `uciok`; `setoption` changes the option silently, and a refused value is reported with `info string`; the seed comes from system entropy by default, lies from 1 to 2147483647 and is logged in reply to `uci`; `Seed` sets the seed with a log line, the same value again says nothing, a refused value keeps the seed, and 0 goes back to an entropy seed with a log line; every `ucinewgame` logs the seed, given or from entropy. No test relies on two entropy seeds differing. `Variety`: at 0, explicit or default, the output is exactly the plain search's for every seed, and the move is the best; at 60 with a fixed `Seed` and `go depth` each game is reproducible, the search's own `info` lines are exactly the plain search's (root only), some of twelve seeds play another move than the best, each says so in an `info string`, an independent exact search puts the move played within 60 of the best, and the last `info` line is for the move played; after the twelfth full move it changes nothing; under `UCI_LimitStrength` it changes nothing over three moves, so it draws nothing; every `ucinewgame` adds a seed line of its own. With `UCI_LimitStrength` on: one `info` line at the weakened depth and a legal move, whatever depth `go` asked for; a chosen seed makes a two-move game reproducible; twenty seeds do not all open the same way; `ucinewgame` restarts the sequence of a chosen seed, while without it the same position is not always answered the same; in a session without a chosen seed each of three games logs its seed, and replaying with that seed reproduces that game's moves, the second and third games included; switching the option on and off again leaves full-strength play exactly as it was; the lowest and the highest `UCI_Elo` (830 and 2070) look 2 and 6 plies ahead, a rating out of range (3000, or the old lowest 400 and 730) is refused and the default kept, and without `UCI_LimitStrength` the rating changes nothing. `SearchStats` is declared off and reads `true` and `false` only; so is `Ponder`. `Clear Hash` is declared as a button without a default, is recognised in any letter case and only in full, and cannot be set like a value; the options with a value are not taken for buttons. |
| `rng` entropy and streams | The stream indices are 0, 1 and 2 and are never renumbered; the first three outputs of the strength stream of the default seed are pinned (computed with an independent implementation); every entropy seed is a valid `Seed`, from 1 to 2147483647 and never 0, and any 64 random bits map to such a seed, the same every time; no test relies on two entropy seeds differing, which chance could break. |
| `search` variety | It applies only above 0 and up to the twelfth full move; never with a mate for or against; over three opening positions, three `Variety` values and eight seeds every choice is within `Variety` of the best and has the score an exact search of it gives; a move that leaves the queen to be taken is never chosen over twenty seeds, while other queen moves are; a rook move that allows a back-rank mate passes the cheap filter (checked) and the second check still never lets it be played, while other safe moves are; the same seed gives the same choice and twenty seeds play more than one move; the weight is largest for the best move and falls with every centipawn of loss; one number is drawn per choice; with `stop` already raised, a budget of one node, or a passed deadline in the cell `ponderhit` sets, only the best move is offered; the budget is split two thirds to the search (`split_deadline` gives the same moment as `split_limits`), a depth limit stays with the search. |
| `syzygy` solver (`syzygy/solver.rs`, test code only) | The independent check of the tablebase prober: king and one piece against king, solved from the rules with the engine's move generator, sharing nothing with the prober. Checked itself against published facts: the longest win takes ten moves with a queen and sixteen with a rook, both of which always win with the move; a lone bishop or knight never wins; king and pawn against king has 124,960 wins in 163,328 legal positions with White to move and 97,604 in 168,024 with Black to move, twice the 111,282 published for half the board. A position's number leads back to it. |
| `syzygy` material and numbering | Table names are read and written, malformed ones refused; there are 5, 30 and 110 tables of 3, 4 and 5 pieces, each with its own key; the pawn that leads. In each of the 145, random placements with two pieces moved over the whole board: every number is in range and no two positions share one, up to mirroring. A mirrored position keeps its number; bytes that do not list the table's pieces are refused. |
| `syzygy` reader (`syzygy/reader_tests.rs`) | On small tables written by an encoder in test code (`fixtures.rs`) from the solver's results, no real file needed: every position of king and rook, and of king and pawn (a part for each file), reads back its WDL value and distance; a file of the wrong kind, material or length is refused, and so is one that lacks blocks at its end. 12,000 seeded damaged tables (bytes changed in the header or anywhere, files cut short, parts copied over the header) are opened and looked up in without a panic, which would end the release build. |
| `syzygy` folders | A missing folder and one without tables are refused with the reason; a partial folder is used as far as it goes, its bad files named and other files passed over; of two folders the first file of a name counts; a table that turns out broken gives nothing, is named once and is not asked again. |
| `syzygy` probes on real tables (`syzygy/file_tests.rs`) | Skipped, with a message, unless `VYVRAEL_SYZYGY_PATH` names a folder of tables; it needs all of 3 pieces. Every position of the five 3-piece endings, with either side holding the piece, has the solver's result and its exact distance. With all 290 files of 3 to 5 pieces there, the 297 positions of `src/syzygy/known_results.txt` have python-chess's result and distance: every table of 4 and 5 pieces, en passant captures, 7 cursed wins and 4 blessed losses. `scripts/syzygy_results.py` writes that list (it needs python-chess and all the files). With `VYVRAEL_SYZYGY_LIST` naming a file of lines `FEN;wdl;dtz`, those results are compared too: 9,300 random 4-piece positions, 300 a table and 300 more with an en passant capture, agreed with python-chess 2.0.0 (2026-12-22). Castling rights and too many pieces give nothing. |
| `search` tablebase scores | Every score of a tablebase win lies above every evaluation and below every mate, a nearer one is worth more and none reads as a mate; the transposition table counts them from the position as it does mates, and a large bound near them never comes back as a mate. A score that is only the tablebases' bound is stored as that bound, not as the value. |
| `uci` tablebase options (`uci/tablebase_tests.rs`) | On tables written by test code: a path is opened and reported once; one without tables is refused with the reason and leaves no tables; bad files and missing DTZ files are named. The options' declarations, ranges and refusals. The root keeps to moves that hold the result, within `searchmoves` too; nothing is ranked at limited strength, above the piece limit, without a path or outside the tables; a repetition in the game leaves the fastest wins; `Variety` leaves a ranked root alone. A capture into a won table scores 30,870 and `tbhits` appears, neither of them without tables or at limited strength; a mate is preferred to a tablebase win. |
| `syzygy` ranking of moves (`syzygy/root.rs`) | On tables written by test code: every winning move is kept, after a repetition only the fastest; the clock decides to the ply which wins are safe; a lost side takes a draw or holds out longest (on real 4-piece tables: and may still take a rook); without DTZ files moves are ranked by result; with a table missing for one move nothing is ranked. |
| `search` weakening | Without noise it finds exactly the move and score of the ordinary search at the same depth, on seven positions including mates for and against; the same seed gives the same move; with noise the choice varies over seeds (at least five different legal first moves in forty); a mistake larger than twice the noise is never made (a hanging queen is always taken, and the reported score is the true one); a mate in one is played whatever the noise; errors are bounded, centred and mostly small, and a mate draws the same random numbers as any other move; no legal move; the game history is used (a repetition); with the deadline already passed or `stop` already raised it still takes a hanging queen and makes exactly the one-ply choice for the same seed, on 25 seeds, never the first generated move; a passed deadline in the cell `ponderhit` sets does the same as one in the limits (the one-ply choice for each of five seeds, at depth 1); a pass cut short by a node limit is discarded whole and the answer is the previous pass's, and a limit smaller than the first pass does not stop it; where the first pass is very long (nine queens a side, even its first move generated longer than 65,536 nodes), a raised stop flag and a passed deadline end it at exactly 65,536 nodes, with depth 0, the move the ordinary search tries first (a capture, not the first move generated), the static evaluation as its score and a line of that move alone; where the first pass is long but each move short (five queens a side, 73 moves of under 65,536 nodes each), they end it between moves, right after the move that takes the count past 65,536, with depth 0 and, for eight seeds, exactly the choice the seed's errors make among the moves scored so far, with that move's searched score (not every seed choosing the same move); exactly one error is drawn per root move whatever the position holds; the fifty-move rule is honoured (a mate too late is a draw, one just in time is a mate); the table is the thirteen measured settings of the calibration, in groups by depth, the depths rising, and within a depth the ratings rising and the misjudgement falling; each measured rating gives exactly its measured weakening, except 1710, the last of three plies, which four plies take over; the range is 830 to 2070 and out-of-range ratings (the old 400 included) are clamped, the default 1330 gives three plies and 147 centipawns; between points of the same depth the misjudgement is interpolated, rounded towards more noise (2035, 1018 and 1585); where ranges overlap (three plies and four, 1690 to 1710) the deeper depth takes the rating, and each depth begins exactly at its first point (the rating before it plays the depth below); the ratings in the three gaps between the depths (1211 to 1319, 1811 to 1919, 1991 to 1999) play as the strongest point below them; a higher rating never looks less far, and at the same depth never errs more, over the whole range. |
| `vyvrael-data` command line | `help` (three spellings) prints the usage text to stdout; no arguments, and an unknown command, exit with status 2 and the usage text on stderr, the first naming the tool's version and the engine's. |
| `vyvrael-data` PGN | Tag pairs with quotes and backslashes escaped and an empty value; eight lines that are not one tag pair refused. Movetext: the main line read through comments (with `[%eval]` and `[%clk]`, a `;` comment, a comment over several lines holding brackets), nested variations, an annotation glyph, marks, and move numbers written apart, with dots for Black and run into the move; each of the four results and none; an escape line starting with `%` passed over; refused: an unclosed comment, a `}` that closes none, a null move (`--`), a variation left open or closed twice, a move or a variation after the result (a comment there is read), variations nested too deep, a token or a comment over its limit. |
| `vyvrael-data` games | The Opera Game read as Lichess writes a game, its tags found, played out to its 33 plies (from the start position, ending with the mating rook move) or to fewer when asked. Five games in a row, after a byte-order mark and blank lines: each starting line counted (3, 13, 17, 22, 25), a bad tag skipped with its line and reason, a comment holding blank lines and a line that starts with `[` read through, an open variation skipped, and the game after it read; empty input has no games. A game that is not UTF-8 is skipped and the next one read; an over-long line skips its game; damage inside an open comment (a line that is not UTF-8, or one too long) skips its game alone and the two games after it are read; three games without tags are told apart by the blank line after each result (a blank line before the result, or inside a comment, does not end one), and a tagless game follows a tagged one; a move that is not legal is reported at its ply, and plays out up to it; a `SetUp` game starts from its `FEN`, and a bad one is reported. |
| `vyvrael-data` filters | Speeds by Lichess's rule at every edge (2+1 bullet, 2+2 and 3+0 blitz, 8+0 rapid, 25+0 classical, `-` correspondence), eight time controls that cannot be read, each speed's name read back. The default filter keeps a rated blitz game of two players rated 2000 or more (with `Variant` `Standard`, or lost on time) and turns down each of seventeen changes to it with its reason: a variant, a set-up position (`SetUp` or `FEN`), unfinished or no result, abandoned, a rules infraction or no termination, casual or no event, a rating too low, `?` or missing, a speed not asked for or unreadable, a bot; and a game whose result after its moves is not its `Result` tag's (and kept when it is). A filter of one's own (2200, bullet, bots allowed) keeps a bot's rated bullet tournament draw. |
| `vyvrael-data` arguments | Positional arguments, flags and switches in any order, `-` kept as positional; a number flag read or its default given, a zero or a word refused; refused: a flag without its value, given twice, a switch twice, an unknown flag. The filter flags: none gives the default filter, and three of them change it as asked; an unknown speed and a rating too large are refused. |
| `vyvrael-data` `pgn-check` | Four games (one kept by the default filter, one casual, one with a bad tag, one with an illegal move): the counts by reason and the exact report; with the default filter the casual game turned down for its missing termination; a ply limit that stops before the illegal move; empty input. On the command line: standard input and a file give the same report, a filter flag and `--max-ply` change it, five bad command lines are usage errors and a missing file gives status 1. |
| `vyvrael-data` Polyglot table | `RANDOM64` is whole: its first and last values, all 781 distinct, and its XOR and its wrapping sum equal to those of the source it was generated from. |
| `vyvrael-data` Polyglot keys | The nine keys published with the format's description (the start position, pieces of both sides, an en passant square with a pawn beside it and one without, castling rights lost by king moves, a rook move); the en passant file counted with a capturer beside on the d-, a- and h-files and from either side, not counted with none or with one of the wrong colour, and counted when the capture would not be legal; four whole keys as python-chess, a second implementation, gives them. |
| `vyvrael-data` Polyglot moves and books | `e2e4` as 28 + 12 x 64; the four castlings as the king taking its rook; the four promotion pieces, with and without a capture; every legal move of Kiwipete read back as itself; a number that is no legal move, and 0, are none. An entry's 16 bytes in order, big-endian, and back; a book written and read back whole, a position's two entries found among others and none for a position not in it; a file of 20 bytes refused, an empty one read as no entries. `book-probe` lists a position's moves with SAN, UCI, weight and share, and an entry that is no legal move; says when a position is not in the book; refuses a bad FEN, a missing argument, a missing file and a file that is not a whole number of entries. |
| `vyvrael-data` manifests | A manifest's lines in order (tool and engine versions, command, arguments, then lines as set, a name set again keeping its place with the new value), its file name beside the output, and the same text written there; a counting reader counts what a line read and what is read after it. |
| `vyvrael-data` books | Weights from results for the side that played the move (e4 won, lost and drew for White: 3; for Black, c5 won: 2, e5 lost and drew: 1), entries sorted by key, the counts of games, positions, entries and moves; a casual game filtered out; a move played in too few games left out, and one that only lost (weight 0) left out. Thirty games give the same entries and report twice; a cap on the games used; too many moves to hold is an error. Weights over 16 bits scaled within their position, keeping the ratio (65,535 and half of it). `book` on the command line: the book and its manifest from standard input (the input's bytes, the parameters with their defaults, the counts, the output's bytes), the manifest printed as written, the book read back by `book-probe`, the same bytes and manifest a second time, too many moves a failure with advice, four bad command lines usage errors. Checked by hand once (2026-12-01, not a test: python-chess is not a dependency): a book of eight games, with both castlings and a promotion, built by `book` and read by python-chess 1.11.2, which lichess-bot reads books with; all 46 entries were legal moves of their positions, castling read as `e1g1`, the promotion as `b7a8q`, and only the moves that never scored were missing. |
| `vyvrael-data` openings | Positions after two plies from seven games, most common first, with their counts in words (`1 game`, `2 games`) and no en passant square where no capture is legal; a game too short counted; a transposition (1. Nf3 d5 2. d4 and 1. d4 d5 2. Nf3) counted as one position; a minimum count, a limit, the start position at ply 0; an en passant square kept where the capture is legal; more different positions than allowed an error; the same lines twice. `openings` on the command line: the EPD file (each line reading back as a record) and its manifest (with `max positions`), a cap on the positions a failure naming its flag, a limit, four bad command lines usage errors. |
| `vyvrael-data` puzzles | Eight puzzles written for the test in the database's columns: a back-rank mate, a position with four mating queen moves (all four in `bm`), a hanging queen (`bm Rxd5`), and lines skipped by reason (two bad FENs, an illegal opponent's move, an illegal solution, a rating that is not a number); each record reads back and its best moves are legal. A rating range, themes (any of them), a limit; the repair mode reading a puzzle with stale castling rights, whose quoted themes hold a comma; a header without a needed column refused; quoted CSV fields with doubled quotes. `puzzles` on the command line: the suite and its manifest (no empty name in it), the suite solved by `vyvrael::suite::run` at depth 2, a rating filter, three bad command lines usage errors, a missing column a failure. |
| `vyvrael-data` self-play games | The settings are the decided ones (seed, 5,000 nodes, 16 MiB, and the eight limits). Two hundred openings are eight plies from the start position, White to move at move 5, the same when asked again, at least 199 distinct, and another for another seed; the first three are pinned as FENs, with the stream numbering. The rules end a game: mate for either colour, stalemate, a lone knight, the hundredth ply without progress but not the ninety-ninth, a mate on the hundredth ply as a mate, and the third occurrence of a position but not the second. The filter passes a quiet best move at scores up to 2,999 either way and refuses 3,000, a capture, an en passant capture, a promotion, a promotion that captures, and any move in check. Adjudication: four plies above 2,500 for one side and not three, exactly 2,500 breaks the run, a run for White does not count for Black; a level score gives no draw before ply 80 however long, ten level plies ending at ply 80 do, and a score of 10 breaks the run. Lines carry the result from White's point of view, and a dropped game has none. Twelve whole games at 300 nodes: every line's position parses, is not in check, is at move 5 or later and scores under 3,000, more than 200 lines, and at least two kinds of ending. A game is the same with a used table, a new one and played twice, and differs from its neighbour, at 600 nodes and with another seed. An opening a queen and a rook up for either side is dropped as lopsided, a mated one as ended. The lines of the first six games at 300 nodes are pinned by their number (433) and a fingerprint, recorded from this implementation: it changes with the search, as the bench count does. `play_games` hands on games 3 to 14 exactly as one thread plays them, at 1, 2, 5 and 16 threads, and one game only when told to stop at the first; with no memory for the tables it plays nothing and says so. |
| `vyvrael-data` data file (`datagen`) | The checksum carries on over pieces as over the whole. A run's manifest counts add up (games, dropped, results, endings) and its positions, bytes and checksum are the file's; the file holds whole games and at least the positions asked for. The file and manifest are byte for byte the same at 1, 2 and 7 threads, and a shorter run's file is the beginning of a longer one's. A file that is there is not overwritten. A new file has a manifest of no games before its first game (told to the caller first), and a run stopped before its first checkpoint, with lines and half a line in the file, is refused as a new run and resumed to the whole run's file. A run resumed from a checkpoint, with lines after it as an interruption leaves them, ends as the whole run does; a finished run resumed to more positions equals the longer run. Resuming is refused without a manifest, with another seed or node count, with a file shorter than its manifest says, with changed bytes, and for fewer positions, the file and the manifest left as they were each time. A manifest that cannot be written is named in the error, not the data file, and a new run leaves no data file behind. With no memory for the tables neither the file nor the manifest is left behind. `Manifest::parse` reads back what `write` wrote. `datagen` on the command line: the file, the manifest beside it and on standard output, progress on standard error, every line a FEN, a whole number and a result; the same command again refused and the file untouched; `--resume` to more positions with the seed in decimal; another node count refused; twelve bad command lines usage errors. The first game of today's search is pinned (`datagen_makes_the_pinned_first_game`): with the decided settings `--positions 1` writes 62 positions with the checksum `b48b6a529f08787a` and its first line pinned. Until milestone 11 changed the search it was the first game of the full run recorded in `docs/DATA.md`, which 0.5.0 still makes. `datagen` names the hand-crafted evaluation, so the network that comes with the engine, or a later one, does not change the data. A run made with one evaluation is not resumed with another: the first game is played again and the file refused, untouched, and the evaluation that made it still carries it on. |
| `vyvrael-data` tuner (`tune`) | A normal build refuses the command and says which build has it. Only with the feature `tune` (`cargo test --release -p vyvrael-data --features tune --target-dir target/tune`): the schedule ends at the step and the rate; the two sides are moved opposite ways, within the ranges; each number goes towards the side that scored more, and stays where it is after a level pair; with made-up results that favour the side closer to a target, the numbers go there; a badly crippled side loses with either colour; one thread and five make the same run; a run cut off anywhere, inside a line too, ends in the same file and numbers; one with other settings, another engine or another parameter range is not carried on, nor one with damaged or missing results; on the command line, the dry run writes nothing and nothing is overwritten. |
| `vyvrael-data` training records (`records`) | Two records worked out by hand from the documented layout, one for each side to move, match byte for byte. Read back without the packing code, the records of some fifty positions (random openings and hand-picked ones, both sides to move) give every piece on its square with its colour and kind, both kings, the score and the result as the side to move sees them, with unused halves and the last three bytes zero. A position and its mirror image with the colours swapped, the score negated and the result turned round give the same record. Scores of 32,767 either way are held and one more is refused, as is a result above 2. Lines refused: too few or too many parts, a missing space, a bad FEN (one with a king missing or too many pieces among them), seven bad scores and seven bad results. The shuffle keeps every record, gives the same order for the same seed and another for another, leaves none and one record alone, and its order of twelve records for the default seed and its stream index are pinned. A file's lines are converted in order, with `\r\n` endings and a last line without one; a bad line stops the conversion with its number, and bytes that are not text are a read error. |
| `vyvrael-data records` | On the command line: the file is the shuffled records of its lines, the manifest beside it and on standard output with the input's bytes, the seed, the count and the checksum; the same output again is refused, as is an output whose manifest alone is there, both left untouched; another seed gives another order, the same in decimal and hexadecimal; `--no-shuffle` keeps the order read, from a file; seven bad command lines are usage errors; an empty input, a bad line and a missing input leave no file. Writing the two files: a manifest that cannot be made, or one that is there already, leaves no records file and is named in the error; a records file that is there is kept and no manifest is made; with neither there both are written. |
| `vyvrael-train` records against the trainer (`tests/records.rs`) | Some seventy lines (random openings and hand-picked positions, both sides to move, scores of both signs, the three results) and the largest scores either way for each side give, through `vyvrael-data`'s `parse_line`, exactly the bytes that `bulletformat`'s own reader makes of the same line, and the trainer's record is 32 bytes. A second test, ignored unless asked for, does the same for every line of a data file: `VYVRAEL_RECORDS_FILE=data/FILE.txt cargo test --release -p vyvrael-train --test records -- --ignored` (in PowerShell set `$env:VYVRAEL_RECORDS_FILE` first). It is ignored because it needs a file that is not committed, not because it fails. |
| `vyvrael-train` training configuration (`config.rs`, `cli.rs`) | The first net's configuration is the decided one: 128 hidden units, the default seed, 0.3 for the result, a superbatch of 100,007,936 positions, 40 of them; its schedule gives the trainer the scale 400, the result's share 0.3 at the first and the last batch, the learning rate 0.001 dropping tenfold after superbatches 18 and 36, and checkpoints at 10, 20, 30 and 40. The description of a run is pinned line for line. Some twenty values the trainer could not take are refused (an empty name or one with `-` or `/`, a width of 0 or above the engine's largest, zero counts, 256 threads, rates and shares out of range or not numbers) and the edges accepted. What the trainer saves before any training is a file of the length the export expects, for widths 16 and 128, which the export reads as a network of that width with weights that are not all zero and biases that are; the same seed gives the same file, another seed another. These run on the trainer's stand-in for a GPU, so they need no SDK. On the command line: `train --dry-run` prints the pinned description, the records' size and count, the passes over them and the output, and makes nothing; the flags change the run, the seed in decimal or hexadecimal; a build without a GPU backend says so after the values and trains nothing; a checkpoint of the same name in the output is refused, in another case of letter too, and another name's is not in the way; an output under a file is refused and one whose parents are missing is accepted, with nothing made; a number of superbatches whose positions do not fit a count is refused; records that are not whole, empty, a directory or missing are refused; seventeen bad command lines are usage errors, a flag in the place of a flag's value among them (for `export` too). The check after a run is tested on its own: a last checkpoint without a `quantised.bin`, or with one of the wrong length, is a failure with the file named, and one of the right length passes. **Not tested: training itself**, which needs the `rocm` build and a GPU; it was checked by hand on 2026-12-04 (a one-superbatch trial that trained, exported and loaded), recorded in `docs/NNUE.md`, "Training". |
| `vyvrael-train` export (`export.rs`, `cli.rs`, `tests/export.rs`) | The length of a quantised file names the hidden width, and only such lengths do (every width from 1 to the engine's largest, each longer than the last; 21 needs no padding, and 128 gives a file of 197,440 bytes). A network written as the trainer's file and read back is the same network, for four widths (1, 16, 21 and 128). A file of another length, one cut short, one whose padding is not the trainer's and one whose weights could overflow an accumulator are refused, each for its own reason. On the command line: `export` writes a net file the engine's `Network::from_file` reads as the same network and prints the width, the sizes and the payload's checksum; an output that is there is refused and left untouched; an input that is not a network, one too long for any width (refused from its length, without being read), a directory and a missing file each leave no output; a failed read-back, which removes the output, is not tested, as it needs a fault between the write and the read; bad command lines are usage errors; `help`, no command and an unknown one. Against the trainer (`tests/export.rs`): for widths 1, 16 and 128, some fifty positions (both sides to move) score the same through the engine's `evaluate` on the exported net as through the trainer's documented inference worked out from the raw file, with the features taken from the trainer's own `Chess768` on its own `ChessBoard`, and the scores are more than sixty distinct values. |

Rows are added as modules land.

During the milestone 1 review, make/unmake was also stress-tested outside the
repository against an independent mailbox model over about 5.6 million
pseudo-legal moves, and the FEN parser was fuzzed with a million mutated
inputs; neither found a defect. Those harnesses were not committed. Their
role is now filled by `tests/perft.rs` and `tests/consistency.rs` for the
moves, and by `tests/parser_fuzz.rs`, which feeds the FEN parser 30,000
damaged inputs on every run.

## Looking at an evaluation

```sh
cargo run --release -- eval [--net FILE] [FEN]
```

prints the hand-crafted evaluation of a position (the start position without
a FEN) and its parts: material, the piece-square balance for the middlegame
and the endgame, the game phase, and the total from White's point of view and
from the side to move's. It does not search, so it says how the position
looks, not what is about to happen in it. All numbers are centipawns.
Three lines follow, for the network: its hidden width, and its score for
the position from White's point of view and from the side to move's
(`network: 128 hidden units` and +26 twice at the start position). The
network is the one that comes with the engine, or with `--net FILE` the
one in that net file. The UCI command `eval` prints the same ten lines
for the network in use, whether `UseNNUE` is on or off.

## Pinned search results

A fixed-depth search uses no clock and no randomness, so everything it
reports is determined by the code. `tests/search_pins.rs` records the score,
node count and principal variation for seven positions, searched with the
hand-crafted evaluation (as with `UseNNUE` off), so a new network does not
move them; the network's search is pinned by the bench counts in
`tests/bench.rs` and by the embedded net's recorded scores in
`src/eval/nnue/embedded.rs`.

These numbers were **recorded from this implementation**; they are not an
independent reference the way perft counts are. What they give is change
detection: an edit to move generation order, to the hand-crafted evaluation or to the
search that alters behaviour at fixed depth fails this test, including edits
that were not meant to alter anything.

This is the "fixed-depth node-count check": change detection that sits
alongside the SPRT, not in place of it. When a deliberate change makes a
pin fail:

1. Confirm the new behaviour is intended. For a search or evaluation change
   that means an SPRT result (see "Strength matches, SPRT and ratings").
2. Update the numbers in the same commit and say so in its message.

Never update a pin just to get a green run.

| Position | Depth | Score | Nodes |
| --- | --- | --- | --- |
| Start position | 4 | 0 | 3,811 |
| Kiwipete | 2 | +44 | 2,423 |
| Position 3 | 5 | +29 | 10,288 |
| Position 4 | 2 | -418 | 685 |
| Position 5 | 2 | +541 | 182 |
| Position 6 | 2 | +22 | 742 |
| Queen against two pawns | 4 | +686 | 10,085 |

These are the counts since check extensions (item 12 of the small
search items, 2026-12-01), which change four of them, two scores and
three lines: position 3 is worth +29 by `b4f4 h4g3 f4c4 c7c5 b5b6 g3g2`,
from +107 by `b4f4 h4g3 f4f7 c7c6 f7g7`; the queen against two pawns
+686 by `e2h5 e8d7 h5f7 d7d8 f7f6 d8d7 e1d2`, from +683 by
`e1d2 e8e7 e2e4 e7e6`; position 4 keeps -418 with a line a ply longer,
`c4c5 b6c5 b4c5`. Lines that start with checks are searched deeper, so
the two endings with a queen or a rook loose take four to five times the
nodes; before them the counts were 3,343, 2,423, 2,075, 685, 182, 704
and 2,455. Internal iterative reduction (item 14, the same day) changed
none: the pins search without a table. The history heuristic (item 7,
2026-11-30) changed four of them and one score
and line: the queen against two pawns is worth +683 by
`e1d2 e8e7 e2e4 e7e6` again, the score and line it had before late move
reductions, from +689 by `e2g4 e8e7 g4f5 e7d8`. The history changes
which quiet moves come late, and so which are searched less deep; like
the reductions themselves it can change a score, and its SPRT is the
judge of that. Before it the counts were 3,397, 2,423, 2,387, 685, 182,
716 and 3,116. Aspiration windows (item 11, the same day) changed the
three searches of depth 4 and 5, the start position's upwards, and no
score or line; before them they were 2,981, 2,423, 2,644, 685, 182, 716 and 3,190. Principal
variation search (item 8, the same day) changed five of them, two
upwards, and no score or line; before it they were 2,411, 2,596, 2,798,
685, 182, 700 and 3,533. Delta pruning (item 4, the same day) changed
six of them and no score or line; before it they were 2,419, 3,538, 2,844, 968, 187, 817 and 3,533.
The tuned numbers (milestone 11) changed six of the counts, three scores and
two lines: the start position at depth 4 went from +20 by `b1c3` to 0 by
`d2d4`, the rook endgame at depth 5 from +33 by `e2e3` to +103 by `b4f4`, and
the queen against two pawns from +683 to +685. At depth 14 the builds with
the old and the new numbers both start the rook endgame with `b4f4`; from the
start position the old one plays `e2e4` and the new one `d2d4`.
Continuation history (milestone 11) changed three of the counts and two
scores and lines: the start position at depth 4 went from +3 by `d2d4` to
+20 by `b1c3`, and the rook endgame at depth 5 from +37 by `b4f4` to +33 by
`e2e3`. At depth 14 the search with it and without it both play `e2e4` and
`b4f4` there.
Correction history (milestone 11) changed two of the counts and one score:
the rook endgame at depth 5 went from +35 by `e2e3` to +37 by `b4f4`.
Singular extensions (milestone 11) changed none of them: they begin at
depth 8.
The "improving" flag (milestone 11) changed the three searches of depth 4
and 5, where there is an earlier evaluation to compare with, in count,
score and line: the start position from 0 to +3, the rook endgame from +45
to +35 by `e2e3`, and the queen against two pawns from +686 to +683. From
depth 6 on, the builds with it and without it both start the rook endgame
with `b4f4`.
Pruning by exchange (milestone 11) changed six of the counts and one
score: the rook endgame at depth 5 went from +98 to +45, by another reply
of Black's. From depth 9 on, the builds with it and without it play the
same first three moves there.
Futility pruning (milestone 11) changed five of the counts, by up to 9%,
and no score or line.
**Late move pruning (milestone 11) changed all seven counts and two
scores.** The rook endgame at depth 5 went from +29 to +98 by another line,
and the middlegame (position 6) at depth 2 from +22 to +243: Black's best
reply there, the quiet queen retreat `e7d8`, comes too late in the order to
be searched so near the horizon. From depth 7 on, both builds play the
retreat and find about the same score. Reverse
futility pruning (milestone 7, item 13) changed three of them and no
score or line; before it they were 2,419, 3,538, 3,152, 968, 476, 817
and 3,551. (Position 3, the rook
endgame, is the one search here in which null moves are verified; it
counted 2,559 until the verification was made to search real moves.) Late move reductions
(item 10) reach only the three searches of depth 4 and 5. Six scores and
lines were then still what they had been since milestone 4. The seventh,
the queen against two pawns, was the first pinned score to change: +689 by
`e2g4 e8e7 g4f5 e7d8`, from +683 by `e1d2 e8e7 e2e4 e7e6` (and by
`e1d2 e8e7 e2c4 e7f6` before the killer moves of item 6, the same value
by another line). A search that looks less deep at late moves is not
exact, and neither is one that prunes by null moves (item 9): both can
change a score, which the heuristics before them could not, and their
SPRTs are what says the change is for the better. Before the reductions
the counts were 4,106, 3,538, 4,876, 968, 476, 817 and 3,642; before
null-move pruning 4,154, 3,538, 8,487, 968, 476, 817 and 3,642; before
the killer moves 25,541, 3,538, 15,159, 968, 476, 1,301 and 10,055; before
captures that lose
material were tried last in the main search and left out of quiescence
(item 3) 27,614, 13,161, 20,743, 2,322, 637, 4,563 and 11,155; and
before the main search tried captures first (item 1) 28,793, 391,308,
63,892, 23,562, 5,857, 27,964 and 15,714, the Kiwipete figure showing
what searching captures in generation order cost.

## The PEXT build

The Cargo feature `pext` replaces the magic multiplication in the slider
lookup by the PEXT instruction (see "Magic bitboards" in
[ARCHITECTURE.md](ARCHITECTURE.md)). It must find the same moves, so the
whole test suite is run on it as on the default build, the perft
acceptance tests and the pinned bench count included:

```sh
RUSTFLAGS="-C target-cpu=x86-64-v3" RUSTDOCFLAGS="-C target-cpu=x86-64-v3" cargo test --release --features pext
RUSTFLAGS="-C target-cpu=x86-64-v3" cargo clippy --all-targets --features pext -- -D warnings
```

`RUSTDOCFLAGS` is needed for the doc-tests: `rustdoc` compiles them and
does not read `RUSTFLAGS`, so without it they are built without BMI2 and
the feature refuses to compile. (Found on 2026-11-28, when the commands
were first put into CI; the release workflow's test step had the same
fault before it ever ran.)

CI runs both since 2026-11-28, for the engine crate, in the `pext` job of
`ci.yml` on Linux and on Windows, and then starts the binary once (`uci`,
`isready`, `go depth 6`, `quit`). The release workflow runs the first of
them in its `pext` build jobs, from 0.2.0 on (see
[`proposals/release-workflow.md`](proposals/release-workflow.md)).
The feature is refused at compile time for a target without BMI2.

## Running a search by hand

```sh
cargo run --release -- search <depth> [--stats] [FEN]
```

searches the position (the start position without a FEN) by iterative
deepening to the given depth, with the network that comes with the
engine. It prints one line per completed depth, in the vocabulary of UCI
`info` lines, and then the best move (`search 3`):

```
depth 1 score cp 27 nodes 21 pv d2d4
depth 2 score cp 26 nodes 137 pv e2e4 e7e5
depth 3 score cp 26 nodes 707 pv e2e4 e7e5 g1f3
bestmove e2e4
```

- `score cp N` is in centipawns for the side to move; `score mate N` means
  mate in N moves (negative: the side to move is being mated).
- `nodes` counts positions visited since the search began, quiescence search
  included.
- `pv` is the line of best play the score comes from.
- Time and speed go to stderr, so stdout is identical on every run and can be
  compared between versions.

**Search statistics.** With `--stats` the search's statistics follow the
best move, each line starting with `stats`:

```
stats depth 1 nodes 21
stats depth 2 nodes 74 ebf 3.52
stats depth 3 nodes 574 ebf 7.75
stats depth 4 nodes 1622 ebf 2.82
stats cutoffs 457 firstmove 403 rate 88.1%
stats qnodes 1503 of 2291 (65.6%) standpat 775 qcutoffs 147 firstmove 146 rate 99.3%
stats table probes 783 hits 346 (44.1%) cutoffs 249 (31.8%)
```

This example, and the rates and shares quoted below with their dates,
were recorded with the hand-crafted evaluation, which `search` used
until the first net was accepted (2026-12-05). With the network the
figures differ: depths 2 and 3 take 116 and 570 nodes (factors 5.52 and
4.91). The rest of a `--stats` run with the network is not recorded
here.

- A `depth` line gives the nodes that iteration took by itself (the
  search's lines above count from its start), and `ebf`, the effective
  branching factor: how many times more nodes it took than the iteration
  before. Good pruning makes it small.
- `cutoffs` are the beta cutoffs of the main search, `firstmove` those
  given by the first legal move tried, and `rate` their share. It is the
  usual measure of move ordering: the better the ordering, the nearer to
  100%. The rate above is the start position, where there is little to
  capture, so it is the quiet moves that have to be tried in a good
  order: the transposition table's move first, then the killer moves.
  It was 22% before the table's move was tried first, 58% while
  captures that lose material were still tried before the quiet moves,
  and 62% before the killer moves. At the end of milestone 7, searched
  deeper, it is 93.8% from the start position at depth 6, and at depth
  8 97.5% in Kiwipete and 90.3% in a quiet middlegame (Position 6 of
  the pins). This is the measurement that known issue KI-9, "the search
  is slow for lack of move ordering", was closed on.
- `qnodes` are the positions the quiescence search visited, out of the
  search's total; `standpat` those good enough as they stood; `qcutoffs`
  and the `firstmove` after it the cutoffs by a move there, which is
  ordered most valuable victim first (hence near 100%: 99.3% above).
- The figures are whole-number arithmetic on counts, so they too are the
  same on every run. They are a quick look at what a change did to the
  tree, not a measure of strength: that is what an SPRT is for.
- The counts are always kept and cost nothing measurable; the flag only
  shows them. They cannot change the search, which never reads them: the
  bench node count is the same with and without.
- `table` is the transposition table. `probes` are the times the main
  search asked it about a position: once for every position it visits
  below the root, except those drawn by rule, which need no probe. In
  one search to a fixed depth the probes, the quiescence positions and
  the root add up to the nodes; iterative deepening adds a root for
  every iteration and every widened aspiration window. `hits` are the probes that found the position, at
  whatever depth (a hit gives at least a move to try first), and
  `cutoffs` the hits that settled the position at once. Both percentages
  are shares of the probes. From the start position 44.1% of the
  probes hit at depth 4 (above) and 34.9% at depth 6, where 25.7% cut
  off (measured on 2026-12-01 at `b7826d3`; 23.1% and 14.5% at depth 6
  at the end of milestone 7). The quiescence search does not ask the
  table.
- In UCI mode the option `SearchStats` sends the same lines as `info
  string` just before `bestmove` (see [UCI.md](UCI.md)), for looking at a
  search on the clock or in a GUI's log. It stays off in strength matches.

A fixed-depth search uses no clock and no randomness, so it is fully
reproducible: the same position and depth always give the same lines.

## Bench

```sh
cargo run --release -- bench [depth [threads [hash]]] [--net FILE | --random-net HIDDEN | --hand-crafted]
```

searches the forty positions of `src/bench.rs` (ten each of openings,
middlegames, endgames and tactical positions, each with its source in a
comment) to depth 9, or the depth given, at full strength, with the
network that comes with the engine, each as a new search with iterative
deepening and a new, empty transposition table of the default size
(16 MiB), and prints one line:

```
1235925 nodes 1916561 nps
```

The count is **1,235,925** since the search's numbers were tuned (milestone
11, 2026-12-26). It was 1,137,120 with continuation history, 1,217,496 with correction history, 1,265,907 with singular extensions, 1,141,634 with the "improving" flag, 1,451,111 with pruning by exchange, 1,755,572 with
futility pruning, 2,000,080 with late
move pruning and 4,249,489 with the table's buckets and ages. From 2026-12-05, when the first net,
vyvrael-40, was accepted and compiled into the engine, it was 4,345,701;
until then the bench searched with the hand-crafted evaluation and
counted 5,248,883.

It takes about a second on the Windows workstation. With the
hand-crafted evaluation no position takes more than about a tenth of
the nodes (the largest, the Queen's Gambit Declined Exchange
middlegame, 9.1% at depth 9); the endgames take 6.8% between them, from
2.5% before the small search items (measured on 2026-12-01 at
`b7826d3`, one `search 9` per position, which added up to the bench's
count of then). The shares were not measured again with the network.

- **The node count is the fingerprint of the search.** It depends on what
  the search does, not on the machine or the clock, so it is the same on
  every run of the same build: full-strength search draws no random
  numbers, which is what playing with `Seed` fixed and `Variety` 0 means.
  A pure speed change must leave it unchanged; a change that alters it is a
  search change and needs its SPRT. `tests/bench.rs` pins it, and the
  count of the quick bench below, each with the network and with the
  hand-crafted evaluation.
- **The speed varies** with the machine and with what else it is doing.
  Compare speeds only on one machine, idle, over several runs, with one
  kind of build. The method, and the figures for each measured build
  with perft speeds, are in
  [`testing/bench-history.md`](testing/bench-history.md).

- **`bench <depth> <threads> <hash>`** is the form several other engines
  share, accepted so that tools and habits carry over. The threads must be
  1, since there is one search thread. The hash size, in MiB and within
  the range of the option `Hash`, is the size of the transposition table
  each position gets. The node count is the same on every run *with the
  same arguments*: a smaller table forgets more, so another size can give
  another count (at depth 6, 928,086 with 1 MiB against 940,978 with
  16, on 2026-12-01 at `b7826d3`: since internal iterative reduction a
  small table can visit fewer nodes, as it searches more positions a
  ply shallower). The bench
  without arguments always uses 16 MiB, the engine's default, and that is
  the count that is pinned. If there is no memory for the size asked for,
  the command says so and ends with status 1.
- **With the hand-crafted evaluation:** `bench [depth [threads [hash]]]
  --hand-crafted` searches as the engine does with `UseNNUE` off, and
  counts **1,693,280** nodes at the default depth since the search's numbers
  were tuned (1,503,535 with continuation history, 1,504,086 with correction history, 1,428,722 with singular extensions, 1,296,110 with the "improving" flag, 1,874,664 with pruning by exchange, 2,133,663 with futility pruning, 2,400,248 with late move pruning, 5,374,905 since the table has
  buckets). Before milestone 11 it was 5,248,883, the bench's count
  until 2026-12-05, which showed that the net had not changed play with
  `UseNNUE` off. The flag
  cannot be combined with `--net` or `--random-net`. Measured on
  2026-12-05 on the Windows workstation with the `avx2` build of
  `6a0a6ae`: about 3.33 million nodes a second with the net (runs of
  3,332,438, 3,341,562 and 3,328,985, and an outlier of 2,721,099)
  against 4,934,000, 4,934,783 and 4,753,867 hand-crafted,
  so about 68% of the hand-crafted speed. The plain and `pext` builds
  were not measured with the trained net.
- **With another network:** `bench [depth [threads [hash]]] --net FILE`
  searches with the network in a net file, and `--random-net HIDDEN`
  with a stand-in network of that many hidden units (1 to 2048) and
  small random weights, the same on every run and machine
  (`bench::random_net`). The count is then that network's, not the
  pinned one, and with the stand-in it is far larger, because a random
  evaluation gives the search nothing to prune by. The stand-in is for
  two things only: timing a network where no trained one exists (as
  before the first net), and
  checking that every build counts the same nodes, which they must,
  since the network's arithmetic is in whole numbers. Measured on
  2026-12-04 at `2c5ad46`: `bench 6 --random-net 128` counts 9,079,199
  nodes in the plain, `avx2` and `pext` builds alike, at 1.60, 2.32 and
  2.46 million nodes a second on the Windows workstation, about a third
  to a half of the hand-crafted speed (see "Speed" in
  [NNUE.md](NNUE.md) and
  [`testing/bench-history.md`](testing/bench-history.md)).
- **OpenBench** runs `./binary bench` with no arguments and reads the last
  `<n> nodes` and `<n> nps` it finds in the output (its "Requirements for
  Public Engines" page and `Client/bench.py`, read on 2026-11-27). The
  line above is what it expects. It also needs a makefile that builds the
  engine as `make EXE=<name>`, which this repository does not have.

**The quick bench.** Until queued task 2 the bench was seven positions
(an opening, middlegames with and without tactics, endgames) at depth 4,
chosen when the main search had no move ordering and Kiwipete's depth 4
alone took about 25 seconds. With the heuristics of milestone 7 it takes
about 9 ms, too short to time, so queued task 2 replaced it with the forty
positions above (2026-11-29). The seven stay in `src/bench.rs` as the
quick bench (`QUICK_POSITIONS`, `QUICK_DEPTH`): `tests/bench.rs` pins its
count, **6,361** (5,844 until the tuned numbers, 5,801 until continuation history, 5,816 until correction history, 6,528 until the "improving" flag, 7,576 until pruning by exchange, 7,930 until futility pruning, 16,317 until late move pruning) with the network that comes with the engine (from
2026-12-05) and, with the hand-crafted evaluation,
**7,421** (5,717 until the tuned numbers, 5,719 until continuation history, 5,711 until correction history, 6,222 until the "improving" flag, 7,274 until pruning by exchange, 7,544 until futility pruning, 22,887 until late move pruning, 28,175 until delta pruning, 24,588 until principal
variation search, 20,772 until aspiration windows and 20,699 until the
history heuristic, all 2026-11-30, and 20,290 until check extensions,
2026-12-01),
so that it
can still be checked. Every bench count
quoted in these docs from before 2026-11-29 (28,175 and the counts of
milestone 7) is a count of these seven positions, at depth 4 unless
another depth is named (`bench 6`, `bench 7`, `bench 8`).

## Profiling

```sh
cargo build --profile profiling
perf record --call-graph dwarf target/profiling/vyvrael bench
perf report
```

The `profiling` profile in `Cargo.toml` is the release profile with line
tables (`debug = "line-tables-only"`), so a profiler can name functions
and lines. It searches exactly what the release build searches (the
bench counted the same 9,129,069 nodes in both when this was measured,
at `8091e2b`); on the Windows workstation it ran
about 11% slower than the plain release build (2,964,933 against
3,321,445 nodes/s), so its speed is not a release figure: compare speeds
only by the method in [`testing/bench-history.md`](testing/bench-history.md).
Profiles are taken on the Linux machine, where `perf` is available.
Whole-program optimisation folds most small functions into the search,
so a profile shows the search's own functions with most of the time.
`--call-graph dwarf` names the functions but did not recover who called
them; for a caller tree, try `--call-graph lbr` (the Linux machine's
Skylake has it).

**The bench's profile at the start of queued task 2** (2026-11-29,
`a2ca075`, the Linux machine, about 23,000 samples; the profiled bench
counted the same 9,129,069 nodes). Self time, every function above 0.5%:

| Function | Share | What is in it |
| --- | --: | --- |
| `search::ordering::captures_first` | 33.8% | The sort itself and, inlined, the key of each move (the piece on each square and its worth) |
| `movegen::pseudo::pseudo_legal_moves` | 12.3% | Sliders 4.2%, pawns 3.3%, bit scanning about 2% |
| `HandCrafted::breakdown` | 11.7% | Piece-square tables 8.1%, material 2.2% |
| `search::ordering::table_move_first` | 8.3% | The main search's order, killers included |
| `Position::attackers_to` | 6.0% | |
| `Search::quiesce` | 5.6% | |
| `Search::negamax` | 5.5% | |
| `Position::make_move` | 5.0% | |
| `search::ordering::loses_material` | 3.8% | Static exchange evaluation |
| `TranspositionTable::new` | 1.7% | A new 16 MiB table for each of the forty positions: a cost of the bench, not of a game |
| `Position::hashed_en_passant_file` | 1.5% | |

`perf stat` on the plain build: about 34.1 billion instructions in 15.0
billion cycles (2.27 instructions a cycle) and few cache misses, so the
time goes on work done, not on waiting for memory. The search's own
counts over the forty positions (`vyvrael search 9 --stats` on each,
which adds up to the same nodes): 77.3% of the nodes are quiescence
nodes, and 58.9% of those stand pat. That leaves about 2.9 million
quiescence nodes that sort every move, quiet ones included, to search
only the captures and promotions: hence `captures_first`. In the main
search the first move gives 88.9% of the cutoffs, and 9.7% of the
table's probes settle the position.

**The profile again after items 6 to 7c** (2026-11-29, `12ef4a8`, the
Linux machine, about 15,000 samples, the same 9,129,069 nodes). Self
time, every function above 0.5%:

| Function | Share | Before |
| --- | --: | --: |
| `HandCrafted::breakdown` | 16.9% | 11.7% |
| `search::ordering::tactical_first` | 16.7% | (new; `captures_first` was 33.8%) |
| `movegen::pseudo::generate` | 9.1% | 12.3% |
| `Search::negamax` | 8.0% | 5.5% |
| `Position::attackers_to` | 8.0% | 6.0% |
| `Position::make_move` | 7.4% | 5.0% |
| `MovePicker::next` | 6.3% | (new; `table_move_first` was 8.3%) |
| `Search::quiesce` | 5.4% | 5.6% |
| `search::ordering::loses_material` | 5.0% | 3.8% |
| `search::ordering::captures_first` | 4.4% | 33.8% |
| `TranspositionTable::new` | 2.4% | 1.7% |
| `Position::hashed_en_passant_file` | 2.2% | 1.5% |

The shares are of a shorter run, so a function that did not change
takes a larger share. Move ordering is about 32% of the time, from 46%;
of `tactical_first`'s 16.7%, 13.9% is the function itself (filling the
sort's fixed-size buffer and the list it returns) and under 1% the sort.
In the evaluation the counts of material and phase (`count_ones` over
every piece kind) take 3.1%, the piece-square lookups about 5%. `perf
stat`: 23.1 billion instructions, from 34.1 (-32%), in 11.7 billion
cycles, from 15.0 (-22%), 1.98 instructions a cycle, and 36% fewer
mispredicted branches. The profiling build ran about 12% faster than
the plain release build on this machine this time (2,502,403 against
2,230,993 nodes/s), where it ran 11% slower on the Windows workstation:
code placement moves speeds by that much, one more reason to compare
only builds of one kind.

## Integration tests

Integration tests live in `tests/` and use only the public API. The table
also lists the Python tests of the helper scripts in `scripts/tests/`, run
with `python3 -m unittest discover -s scripts/tests`.

| File | What is checked |
| --- | --- |
| `scripts/tests/test_install_tools.py` | Python, offline. The tool installer's helpers: every tool is pinned to an exact version; downloads must be HTTPS, redirects included, except plain HTTP for a download that is allowed it, which then needs a digest, is still checked and may only be redirected to HTTP or HTTPS; archive extraction refuses paths and symlinks that escape, chained links included; a 7-Zip archive is listed and refused for escaping paths, links or special files before Windows' tar unpacks it, refused without that tar, and unpacked for real where it exists; the build of the ladder's engines comes from the argument, then the environment, then `local.env` (found through `VYVRAEL_LOCAL_ENV` too, read with or without a byte-order mark or as UTF-16), then `avx2`, and an unknown build is refused; a failed reinstall leaves the old install alone and an interrupted one is recovered; `--prefix` keeps everything under it; launchers and the systemd unit quote paths with spaces; the unit restarts after any exit, clean ones included, and gives up after three starts in ten minutes; the lichess-bot configuration gets the engine path and an empty token; token files are owner-only. |
| `scripts/tests/test_vyvrael_release.py` | Python, offline; the symbolic-link cases are skipped where the user cannot make links, and the cases that run a shell script as the engine are skipped on Windows. `install_tools.py --vyvrael`: versions with or without `v` are accepted and anything else is refused; the file names and HTTPS addresses follow the release artifacts; a `.sha256` line must name its file; an existing link given with `--engine` is not followed; a release is checked and linked relatively, with no staging left behind; an upgrade re-points the link and keeps the older file; a plain file at the engine path is kept as a copy, and stays in place if the link cannot be swapped; a binary that names another version, a wrong digest or a failed download changes nothing; a missing release mentions drafts and the plain build, while no network or a rate limit is an error message without that hint; an `--engine` named like the release file is refused; a dry run through `main` fetches and writes nothing; `--verify` with `--vyvrael` is refused; `--list` shows the link. On the Windows side, tested on any system: the `.exe` and its `.sha256` are fetched and the file kept in `engines\vyvrael-VERSION` with no link and no staging left behind; both builds share that folder; another version, a wrong digest or a missing file keeps nothing, with the same hint; `--list` names the releases kept; through `main` on Windows it installs no tool, a dry run fetches and writes nothing, and `--engine` and `--verify` are refused. |
| `scripts/tests/test_match_sh.py` | Python driving bash, offline; skipped without bash. `scripts/linux/match.sh` is given a stand-in `cutechess-cli` that only answers `-help`, and the command it would run is read from `--dry-run`. The exact command of each mode (`sprt`, `h2h`, `gauntlet`, `roundrobin`), with names containing spaces kept as one argument; in `roundrobin`, the whole engine list or the named engines after the `--build` builds, and its refusals (fewer than two engines, a name twice among builds and list engines, a bad or missing build, an unknown or missing list engine, the other modes' options, `--build` in the other modes, a `cutechess-cli` without `-tournament`), checked in the same order as `match.ps1`; gauntlet opponents taken from an engine list with their options; every optional setting; settings read from the local file, then the environment, then arguments; refusals for missing SPRT bounds, a missing or bad round cap, missing engine files, colliding or non-ASCII names, unknown or missing opponents, more games at once than physical cores, a missing opening file, a missing `cutechess-cli` (a warning only in a dry run), a `cutechess-cli` without a needed option, bad usage, and an existing PGN. With a stand-in that prints a result instead of playing: the progress is shown and logged; the run notes hold the command, names, files, digests, tool version, times, status and outcome, for a gauntlet with every opponent; the last SPRT line decides between H1 accepted, H0 accepted and undecided, and a log without one concludes nothing; a failing `cutechess-cli` fails the script with its status and is recorded. Also, for bash only: the default games at once are the physical cores minus two, and a core count given in `PHYSICAL_CORES` is used; an `lscpu` that fails means the cores are unknown, not an error; a byte-order mark and CRLF in the local file; numbers with a leading zero are decimal; a bad `LOW_PRIORITY` setting is refused unless an argument replaces it; plain ASCII build names are accepted, and an accented one refused, under five locales. A fixed node count (`--nodes`): `tc=inf nodes=N` in place of the clock, more games at once than physical cores allowed up to the logical processors (and no more), the limit and the logical processors in the run notes, and refusals with `--tc`, outside `sprt` and `h2h`, for a count that is not a whole number above zero, and for a bad `LOGICAL_PROCESSORS`. |
| `scripts/tests/test_ladder_engines.py` | Python, offline. The pins of the ladder's opponent engines, for each system and build: on Linux the names provided, the names left out and the names retired are exactly the 30 of Ladder Baseline 2's ratings file, the eleven engines new in Ladder Baseline 3 and the nine new in Ladder Baseline 4, with no engine invented and no new name repeating an older one; the two left out are Orion 1.1 and Ethereal 12.75, and the eight retired are Arasan 26.1-1800 and -1500, CT800 1.46-1200, -1500 and -1800, Rustic Alpha 1.5 and 2.4, and Nostradamus 0.4; on Windows all 42 names that are not retired are provided, by 34 downloads and no builds; an engine missing on a system has a reason there; no generated name carries a stray space; the 32 Linux programs carry no Elo in their names, and the limited entries are variants of Stockfish 19 and Rodent IV only, 8 in all, each inside its engine's `UCI_Elo` range; every licence is GPL, AGPL, MIT, MPL-2.0 or stated freeware terms; every address is HTTPS with a SHA-256, or plain HTTP only for a pin that says why; a closed-source engine's notes state its terms; paths stay inside the install; nothing is built with `native` or for AVX-512, and every build names its tools and its architecture (Vice 1.1 excepted: its makefile names none); no `avx2` pin mentions PEXT or BMI2, and exactly Arasan, Inanis, Stash and Weiss differ in the `pext` build, with Ethereal too on Windows; a pin resolves per system and build without one system's fields leaking into the other's; fixed options never repeat Hash, Threads or the strength settings. |
| `scripts/tests/test_ladder_install.py` | Python, offline. Made-up engines installed from archives the tests write, with the download replaced by a local copy and the build by this Python: a bare binary, a binary in a tar archive with files and directories beside it (and nothing else from the archive), one member of a zip shared by two engines and fetched once; a zip member with the files it needs beside it, and nothing else from the zip; plain HTTP allowed only for a pin that says why; a build from source, from a tar.gz or a zip, and a zip source archive that escapes refused; a missing build tool named, with nothing fetched; a failing build, or one that makes no binary, leaves nothing behind and does not stop the other engines; a wrong digest of the download or of a zip member is refused; paths may not leave the archive; a second run installs nothing again unless forced, the pin changed or the program is gone; `--only` by ladder name, a limited entry selecting its engine, and unknown, uninstallable or retired names explained; a dry run changes nothing, and only notes a missing tool; an engine without a digest is refused; a download that fails does not stop the other engines; a failed reinstall leaves the working install as it was, on disk and in the record; an engine missing a file it needs beside it is installed again. The engine list: only what is installed, a limited engine three times under the ladder's names with one program, options only where the engine has them, and a pin's fixed options in every entry; from the real Linux table, the 40 names in order, none of them retired, with Ladder Baseline 2's values (books off, 30 ms of move overhead under each engine's own option name, CT800's settings), Arasan 26.1, CT800 1.46 and Rodent IV told not to limit themselves, and the same values for the engines new in Baselines 3 and 4 (Blunder 7.6.0's and Koivisto 9.0's books off, the move overhead of Inanis, Wahoo, Mantissa and Koivisto). |
| `scripts/tests/test_ladder_verify.py` | Python, offline, with small UCI engines written by the tests. A working engine passes and is sent `uci`, its options, `isready`, `ucinewgame`, `position startpos`, `go depth 6` and `quit` in that order; an engine that says nothing, exits, never becomes ready, thinks for ever or names no move fails with a message naming the step, and none of them holds the check up; one that ignores `quit` is killed; a program that is not there is reported; every name of an installed engine is checked with its own options and reported as PASS, FAIL or SKIP. |
| `scripts/tests/test_openings.py` | Python, offline. `--openings` with the download replaced by a zip the tests write: the `.epd` is installed under `<prefix>/openings`, recorded, and its `OPENINGS=` line printed, and nothing else is installed, on Linux and on Windows; a second run fetches nothing unless forced or the file was changed; a wrong `.epd` digest, or a zip without the `.epd`, is refused and leaves nothing behind; a swap that fails leaves no `.new` file and says why; a failure, or a network error, is reported without a traceback and does not stop the engines; it combines with `--tool` and `--verify`; a dry run fetches and writes nothing; `--list` shows it (on Linux). The real pin is one commit over HTTPS, CC0-1.0, and its `.epd` digest is Ladder Baseline 2's. |
| `scripts/tests/test_windows_tools.py` | Python, offline, on any system. The Windows pins (HTTPS, a SHA-256, the same versions as the Linux pins); both tools unpacked whole from zips the tests write, with their `local.env` lines printed; a second run installs nothing again unless forced; a tool that does not start is not recorded; a wrong digest, an archive without the program and unsafe archive paths are refused; a missing Visual C++ runtime is reported, not installed; lichess-bot is refused on Windows; `--engines` there takes the Windows pins of the chosen build (the `avx2` or `pext` file of Ethereal) and installs no tool, and its dry run downloads nothing; a dry run changes nothing; the check fails a program that ends with an error and no output; `--tool all` means both tools, and the whole list is checked before anything is fetched; `--list` shows the Windows tools. |
| `scripts/tests/test_match_ps1.py` | Python driving PowerShell, offline; skipped without PowerShell. The cases of `test_match_sh.py` except those it lists as bash only, against `scripts/windows/match.ps1` with a stand-in `cutechess-cli` written in PowerShell: the command of each mode, `roundrobin` included with its refusals, opponents from the engine list (a bare command joined to its working directory), optional settings, the order of local file, environment and arguments, every refusal, and the notes, log and SPRT outcome of a run; and, on Windows only, a real program that writes warnings to stderr under Windows PowerShell 5.1, which must not end the match. The two scripts are meant to behave alike, and the two test files are kept in step to show it. A fixed node count (`-Nodes`): `tc=inf nodes=N` in place of the clock, more games at once than physical cores allowed up to the logical processors (and no more), the limit and the logical processors in the run notes, and refusals with `-Tc`, outside `sprt` and `h2h`, for a count that is not a whole number above zero, and for a bad `LOGICAL_PROCESSORS`. |
| `scripts/tests/test_rate_sh.py` | Python driving bash, offline; skipped without bash. `scripts/linux/rate.sh` is given a stand-in Ordo. The default command is the baseline's (`-a 0 -A "Stockfish 19" -W -s 500`); each option; several PGN files go through Ordo's list file, or one joined file for an Ordo without that option, and the helper file is removed afterwards; a real run prints the order and the reminder and writes both output files; refusals when the anchor played in none of the games (naming the players found), for a missing PGN, bad values, a missing Ordo (a warning only in a dry run), an Ordo without a needed option, and an Ordo that fails; a table left by an earlier run does not pass for this one's; Ordo's location read from the local file. |
| `scripts/tests/test_rate_ps1.py` | Python driving PowerShell, offline; skipped without PowerShell. The same cases as `test_rate_sh.py`, against `scripts/windows/rate.ps1` with a stand-in Ordo written in PowerShell. |
| `scripts/tests/test_record_sprt.py` | `record_sprt.py` on notes and logs written by the tests in both scripts' forms (line feeds or carriage returns, a byte-order mark, `%q` or quoted command lines). It reads the builds and their SHA-256, the options, bounds, `alpha`, `beta`, time control, hash, round cap and games at once from the notes, and the last score, Elo and SPRT lines from the log; an undecided run is read as undecided. Refused: a run that is not an SPRT, one that was interrupted or failed, a log that is missing or has no score or SPRT line, notes and a log that disagree on the outcome, a command without bounds. The row is pinned cell for cell (white space in the change folded, a `|` escaped, no path of the notes in it); a row is appended with line feeds only and once only; a dry run writes nothing; an undecided run is written as `undecided`, without emphasis, and said not to be an acceptance; a history file without the heading or with text after the table, a missing file, an empty change and a run that is not an SPRT are refused with status 2 and nothing written; the committed history file takes a row. Two guards against drift run the real `match.sh` and `match.ps1` (where bash and PowerShell exist) in SPRT mode against the stand-in `cutechess-cli` and read back the notes and log they left: the builds with the digests of their files, the bounds, the conditions, the score and the outcome. A run at a fixed node count is recorded as "N nodes", and one with `tc=inf` but no node count is refused. |
| `scripts/tests/test_sprt_queue.py` | Python, offline. `sprt_queue.py` with a stand-in for the match script: the tests run in order while H1 is accepted; H0, undecided and a failed match stop the queue; a test with a result is not played again, and an interrupted one is played under a new name; a request to stop is kept between two tests and an old one is ignored; a mistake in the last test is found before the first is played; a result does not count for another build, network, opening file or other bounds, nor when one of these files changed during its test; Ctrl+C leaves no result; a queue cannot run twice; every mistake in the list is named; damaged results are refused and left as they are. One test runs this system's real match script with a stand-in `cutechess-cli`, skipped without its shell. |
| `scripts/tests/test_public_text.py` | Python, offline. The public-facing files that `AGENTS.md` names (README, `CONTRIBUTING.md`, `CHANGELOG.md`, `docs/RELEASING.md`, `docs/LICHESS.md`, `branding/README.md` and every release's notes) exist and hold no em dash and no middle dot, as the design system asks; a failure names the file, line and column. The check itself finds both characters where they are and leaves hyphens, en dashes and other text alone, and at least the five published release notes are found, so it cannot pass by reading nothing. |
| `tests/perft.rs` | Perft acceptance tests; see "Perft" below for the positions and counts. |
| `tests/uci.rs` | The real binary over real pipes. A whole conversation (`uci`, `isready`, `ucinewgame`, `position`, `go depth 3`, `quit`) gives the same node count and move as a direct library search with the default evaluator (the network that comes with the engine), `UseNNUE` is listed with the default `true`, and after `setoption name UseNNUE value false` and `ucinewgame` the same `go` gives the node count and move of the hand-crafted search, which are others; the name arrives in UTF-8, thirteen options are listed, nothing follows `quit` and nothing is written to stderr; during `go infinite` the first depth arrives at once, `isready` is answered and no `bestmove` is sent until `stop`, which is obeyed within five seconds; `quit` ends a running search and the process; the end of input lets a search finish; twelve lines of bad input (one blank, two not valid UTF-8, one `go` with no usable limit) and a `stop` produce ten refusals, leave the position unchanged and leave the engine alive; with arguments the binary is not a UCI engine. Reading blocks until a line arrives, so an engine that did not flush every line would hang these tests. `go searchmoves` answers with one of the moves named and reports a word that is no legal move. `go mate 2` answers by itself with `score mate 2`; `go mate 1 movetime 300` ends by the move time without such a line; `go mate 3` from the start position searches on, answering `isready`, until `stop`. A ponder hit: `go ponder movetime 1` reaches depth 6 without answering, answers `isready` meanwhile, and answers with a legal move within five seconds of `ponderhit`; a ponder miss: `stop` gives one `bestmove`, then the position actually reached and `go depth 3` give a legal move of it. |
| `tests/uci_robustness.rs` | The UCI loop (`uci::run`, in the test process) under malformed and unexpected input from a seeded generator: eight streams of 400 lines, each from a generator drawn from the default seed's, of random bytes, scrambled words (`ponderhit` among them), `go` with odd limits, broken FENs, long random games and illegal moves, odd option values, commands cut short (some in the middle of a character), lines of up to about 300 KB and noise before a command. Nothing may panic on any thread, every `isready` is answered and every `go` gets exactly one `bestmove`, whose reply after `ponder`, when `Ponder` is on, is legal after its move; searches, refused FENs, illegal moves and unknown commands must each have occurred, so a generator that stopped producing them would fail. Each stream runs on a thread of its own with 180 seconds to finish: a hang fails the test and names the file the stream was kept in (every stream is written to Cargo's directory for test files, to be replayed with `vyvrael < file`); a second test shows that a stream that finishes passes and that its input is kept as sent. Beside each stream the test keeps a model of the position (a `position` command with anything wrong in it changes nothing, `ucinewgame` returns to the start) and checks every `bestmove`, in order, against the position of its `go`: a legal move of it, or `0000` when and only when it has none; more than 100 real moves and at least one `0000` are checked. A third test sends four streams of real sessions (the greeting, options with a fixed non-zero `Seed` (`Ponder` among those that may be switched on, so `bestmove` lines naming a reply are checked too), a new game, then a game's positions in order with a small search after each, by depth, nodes, move time or clock; `d`, `eval` and `isready` in between; the fifty-move counter at 99 and 120 and move number 65535 among the starts), an eighth of the lines damaged by a byte or two, one game in each stream of more than 1,200 plies. The engine is given a line at a time and each search with a small limit is waited for, others are stopped, so later depths, varied moves and weakened passes are reached. It checks the same things (no panic, every `isready` answered, every `bestmove` legal, more than 100 of them), that chances shown add up to 1000, and that statistics, a diagram, an evaluation, a varied move and a refused move list all occurred. Panics are counted on the engine's threads only, so one test failing does not fail another. A fourth test gives a 200-line malformed stream to the real binary over pipes, each pipe served by a thread of its own and the whole under the same watchdog (the process is killed if it is not done): it must leave with success, write nothing to standard error, answer every `isready`, end on `readyok`, and its moves are checked for legality like the others. |
| `tests/parser_fuzz.rs` | The four parsers behind the UCI loop, and the FEN repair mode, called directly with generated text from the default seed, no engine in the way. Commands (30,000 lines of noise, damaged real commands and numbers in the wrong place): no panic, the same reading twice, only white space is empty, an unknown line is echoed whole, and all three of unknown, malformed and understood come up. FENs (30,000, damaged by up to three bytes or pure noise): what is accepted is consistent, writes itself as a FEN that reads back as the same position, and every legal move can be played; thousands are accepted and more than ten thousand refused. Move text (6,000 per position on seven positions): the answer is a legal move of the position or none. Option values (30,000, set one after another): a refusal changes nothing and is one line, and every value stays in its declared range. The FEN repair mode (30,000: noise, damage, and one in ten with random castling rights and en passant squares on a real board): what strict parsing accepts it gives back unchanged with no repairs; what only it accepts was refused for a castling right or an en passant square, is consistent, reads back the same through strict parsing and needs no second repair; what it refuses strict parsing refuses too; more than a thousand are repaired. |
| `tools/vyvrael-data/tests/pgn_fuzz.rs` | The PGN reader fed games generated from the default seed. 2,000 random legal games of up to 119 plies, written as Lichess writes them (tags with escaped quotes, numbered SAN moves from `to_san`, clock comments, annotation glyphs, variations over two lines, moves numbered again for Black), read back in order as exactly the moves played. 400 files of five such games, each damaged by up to eleven bytes changed, removed or inserted: the reader never panics, always reaches the end, and more than a thousand games still read whole while more than 400 are refused (1,311 and 703 at the default seed). |
| `tests/bench.rs` | The node count of `vyvrael bench` at its default depth, pinned (1,235,925 at depth 9 over forty positions, with the network that comes with the engine), and that of the quick bench (6,361 at depth 4 over the seven positions of the bench before queued task 2); see "Bench". The same two with the hand-crafted evaluation are pinned beside them (`the_hand_crafted_node_counts_are_pinned`: 1,693,280 and 7,421, what the search does with `UseNNUE` off). The quick bench searched with the stand-in network of 16 hidden units is pinned too (50,703 nodes, twice in a row): the count every machine and build must give. |
| `tests/search_pins.rs` | The score, total node count and principal variation of fixed-depth searches with the hand-crafted evaluation on seven positions (the six perft positions and one queen-against-pawns ending), and that searching twice gives the same result. See "Pinned search results" above. |
| `tests/consistency.rs` | Walks the legal move tree of nine positions (the perft reference positions and two with en passant at the root) three or four plies deep, more than 300,000 positions. At every node: `is_consistent()` (views agree, stored hash equals a recompute, the kept en passant file equals what the hashing rule gives); the FEN parses back to an identical position; the side to move cannot capture the king; legal moves are a subset of pseudo-legal moves; each move's notation parses back to the same move; a capture is reported exactly when the move is a capture; the en passant square changes the hash exactly when an en passant capture is legal; unmaking restores the previous position exactly. |
| `tests/board_games.rs` | Two complete games played from the start position in UCI notation: the Opera Game (Morphy, Paris 1858; 33 plies, queenside castling) and a constructed 20-ply game covering en passant, capturing promotions to queen and knight, a rook captured on its home square and kingside castling by both sides. After every ply the position must be consistent, its hash must equal a from-scratch recompute, and its FEN must parse back to an identical position. Seven checkpoint FENs, including both final positions, are compared exactly. Then every move is unmade and each earlier position must be restored exactly. |

The Opera Game's final FEN is the widely published one, so that checkpoint is
independent of this code. The other checkpoint FENs were derived by hand.

## Perft

Perft ("performance test") counts the leaf nodes of the legal move tree to a
fixed depth from a given position. Because the correct counts for standard
positions are published, any disagreement proves a move generation bug, and
the *divide* mode (node count per root move) lets you bisect to the faulty
move by comparing against a reference engine.

### Running perft by hand

```sh
cargo run --release -- perft <depth> [--divide | --copy-make] [FEN]
```

The FEN is optional (the start position is used without it) and may be given
quoted or unquoted. The node count goes to stdout as `nodes: N`; the time and
speed go to stderr. With `--divide`, each legal first move is listed as
`move: count` in alphabetical order before the total, which is the format
other engines print, so the two lists can be compared line by line.
`--copy-make` gives the same count by copying the position for each move (see
below); the two flags cannot be combined.

To find a move generation bug: run `--divide` here and in a trusted engine,
pick a move whose count differs, play it in both, and repeat at one depth
less until a position shows a move that one side has and the other lacks.

### Make/unmake versus copy-make

Known issue KI-4 asked for a measurement of the board's in-place make/unmake
against "copy-make" (copy the position, play the move on the copy, discard
it). `perft --copy-make` runs the same count that way.

Measured on 2026-11-20 on the development machine (Windows, x86-64, rustc
1.100.0, release profile, one thread), three runs each, median shown:

| Position | Depth | Nodes | Make/unmake | Copy-make | Difference |
| --- | --- | --- | --- | --- | --- |
| Start position | 6 | 119,060,324 | 4,450 ms (26.8 M nodes/s) | 4,235 ms (28.1 M nodes/s) | copy-make 4.8% faster |
| Kiwipete | 5 | 193,690,690 | 7,683 ms (25.2 M nodes/s) | 7,310 ms (26.5 M nodes/s) | copy-make 4.9% faster |

Both node counts equal the published reference values. To repeat:

```sh
cargo run --release -- perft 6
cargo run --release -- perft 6 --copy-make
```

Reading the result: copy-make is slightly faster in perft, by an amount
(about 5%) that is small and specific to this workload. Perft does nothing
but generate and make moves; search adds evaluation, hashing and ordering,
which dilute the difference, and later per-position state (for example NNUE
accumulators) changes the cost of copying. So the decision was deferred to a measurement
inside the real search, made in milestone 4.

Queued task 2 measured the two again (2026-11-29) on every reference
position, with the plain, `avx2` and `pext` builds on both machines: see
the perft table in [`testing/bench-history.md`](testing/bench-history.md).
On the Windows workstation's plain build they are level within the
spread; everywhere else copy-make is 8 to 26% faster.

Measured on 2026-11-20 on the same machine, by building the search both ways
and running `search` to a fixed depth, three runs each, median shown. The
node counts are identical, which confirms the two builds perform the same
search:

| Position | Depth | Nodes | Make/unmake | Copy-make | Difference |
| --- | --- | --- | --- | --- | --- |
| Start position | 6 | 3,001,490 | 629 ms | 598 ms | copy-make 4.9% faster |
| Kiwipete | 3 | 4,513,442 | 1,483 ms | 1,442 ms | copy-make 2.8% faster |
| Position 3 | 7 | 2,517,193 | 481 ms | 461 ms | copy-make 4.2% faster |

Copy-make was faster in all nine pairs of runs but one, where the two tied.
The margin is small but consistent, so **the search uses copy-make**. It
also makes the search simpler: there is no unmake step to get wrong, and the
search takes the position by shared reference. The make/unmake build used for
this comparison was the search as committed before the switch; the pinned
node counts in `tests/search_pins.rs` did not change across it.

### Reference positions

The integration tests in `tests/perft.rs` check **every depth from 1 to the
one shown** against the published value, and that perft leaves the position
unchanged.

| Position | FEN | Deepest depth tested | Nodes at that depth | What it stresses |
| --- | --- | --- | --- | --- |
| 1: start position | `rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1` | 5 | 4,865,609 | Double pushes, the first en passant captures (depth 5) and the first checks. |
| 2: Kiwipete | `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1` | 4 | 4,085,603 | Castling in all four directions, castling rights lost by captures, pins, en passant, promotions. |
| 3 | `8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1` | 6 | 11,030,083 | En passant that is illegal because it uncovers a rook on the rank, discovered checks, promotions at depth. |
| 4 and its mirror | `r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1` | 5 | 15,833,292 | Starting in check, promotions with and without capture, castling for the side not to move; the mirror proves White and Black are treated alike. |
| 5 | `rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8` | 4 | 2,103,487 | Capturing promotions with check, castling while a knight attacks the castling rook (still legal). |
| 6 | `r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10` | 4 | 3,894,594 | Ordinary piece play at volume: bishop pins, many captures. |

The expected counts are the published reference values from the Chess
Programming Wiki ("Perft Results",
<https://www.chessprogramming.org/Perft_Results>), which engines agree on.
They were not produced by this engine.

## Installing the external tools

Strength testing uses Cute Chess and Ordo, and playing on Lichess uses
lichess-bot. They are separate programs that are never part of this
repository. `scripts/install_tools.py` installs pinned versions of them for
the current user, outside the repository: all three on Linux, described
first, and Cute Chess and Ordo on Windows, described at the end of this
section. It also fetches the matches' opening file (`--openings`) and the
ladder's opponent engines (`--engines`), each in a section of its own
below. It needs only Python 3.9
or newer (lichess-bot itself needs 3.11); building Ordo needs `gcc` and
`make` (`sudo apt install build-essential`).

```sh
python3 scripts/install_tools.py --list       # pinned and installed versions
python3 scripts/install_tools.py --dry-run    # show what would be done
python3 scripts/install_tools.py              # Cute Chess and Ordo
python3 scripts/install_tools.py --tool lichess-bot --engine target/release/vyvrael
```

What to know before running it:

- **It downloads and runs third-party code:** the Cute Chess AppImage, Ordo's
  source (built with `make`), and lichess-bot with its Python packages.
- **Versions are pinned** in the `PINS` table at the top of the script and
  listed in [DEPENDENCIES.md](DEPENDENCIES.md). Cute Chess is checked against
  its published SHA-256. Ordo and lichess-bot are fetched at one exact commit;
  no digest is published for those archives, so the script prints the digest
  it saw. Record it in `PINS` and it is enforced from then on.
- **Where things go:** programs under `~/.local/share/vyvrael-tools`, launchers
  in `~/.local/bin`. With `--prefix DIR` everything, launchers included, stays
  under `DIR`. Re-running is safe; `--force` reinstalls.
- **A re-run skips what is already installed** (recorded at the pinned
  version, commit and digest, with its files still there) but still rewrites
  that tool's launchers, so a new `--bin-dir` or an added `--systemd` takes
  effect without `--force`. `--engine` is only written into `config.yml`
  when that file is first created; after that, edit `config.yml` (or use
  `--vyvrael`, below, which keeps the engine path fixed).
- **What a lichess-bot reinstall keeps:** `config.yml`, the virtual
  environment, and any top-level file or directory of yours that the release
  does not ship. Everything the release ships is replaced by the pinned
  version, so edits to its files and files added inside its directories
  (its `engines/`, for example) are lost. Without `--engine` the generated
  `config.yml` therefore points at `<prefix>/engines/vyvrael`, outside that
  directory; put the engine binary there.
- **`vyvrael-lichess-bot` runs from lichess-bot's own directory**, whatever
  directory you call it from, because lichess-bot reads `./config.yml`. A
  relative path on its command line is therefore read from that directory.
- **Your Lichess token is never written by the script.** `config.yml` is
  created with an empty token and readable only by you. The script does not
  upgrade the account to a bot account (that is irreversible) and does not
  start anything. With `--systemd` it also writes a user service and a token
  file under `~/.config`, without enabling them, and does not turn on
  lingering, which the service needs to start at boot without a login
  (see "Anti-abuse" in [LICHESS.md](LICHESS.md)). The token file holds only a
  commented-out `LICHESS_BOT_TOKEN=` line: lichess-bot lets that variable
  replace the token in `config.yml` whenever it is set, even to nothing, so
  uncomment it only when you put the token there.
- After installing, it runs `cutechess-cli --version` and `ordo -h` once and
  prints the first line, which is the check that the tools work. A tool is
  recorded as installed only when that check could start the program. The
  check fails when the launcher cannot be run, times out, or exits with 126
  or 127 (the shell could not execute or find the program); then the run
  ends with an error, and the next run installs the tool again instead of
  reporting it as already installed. Any other exit status counts as started
  and is printed beside the first line.
- The pinned Cute Chess file is an x86_64 AppImage; on any other machine the
  script stops before downloading it.

Status: the script's helper functions are covered by offline unit tests
(`python3 -m unittest discover -s scripts/tests`, also run in CI), which
download and install nothing. **The maintainer has installed Cute Chess and
Ordo with it on the Linux machine (2026-11-21), and played a real match and
made a rating list with what it installed.** That confirms that this Cute
Chess AppImage runs `cutechess-cli` when given a leading `cli` argument.
Two details are still open: which exit status `cutechess-cli --version` and
`ordo -h` end with (the check accepts any status except 126 and 127, so it
cannot yet tell a program that starts and then fails from one that works),
and that lichess-bot reads its token from `LICHESS_BOT_TOKEN`. The
lichess-bot part has one known fault: see KI-11 in
[ROADMAP.md](ROADMAP.md).

#### Upgrading the bot's engine

```sh
python3 scripts/install_tools.py --vyvrael 0.1.0 --dry-run
python3 scripts/install_tools.py --vyvrael 0.1.0                    # avx2 file
python3 scripts/install_tools.py --vyvrael 0.1.0-alpha.2 --vyvrael-build plain
```

`--vyvrael VERSION` (Linux only) downloads the Linux binary of that GitHub
release, `vyvrael-VERSION-avx2` or with `--vyvrael-build plain`
`vyvrael-VERSION` (releases before 0.1.0 have only that one), together with
its `.sha256` file, over HTTPS only. It checks the digest and checks that the
binary answers `uci` with `id name Vyvræl VERSION`. Only then does it store
the file under its own name next to the engine path and point that path at
it with a relative symbolic link. The engine path is
`<prefix>/engines/vyvrael`, or the path given with `--engine`, so it matches
what the installer wrote into `config.yml`. As a result `config.yml` never
changes for an upgrade, and going back means pointing the link at the older
file, which is kept: `ln -sfn vyvrael-0.1.0-alpha.2 vyvrael`.

- A plain file already at the engine path (a binary copied there by hand)
  is copied to `vyvrael.before-link` before the link replaces it, so there
  is an engine at that path at every moment. With `--engine` pointing at a
  build output such as `target/release/vyvrael`, that file becomes the
  link and the release lands beside it in `target/release/`; give the path
  `config.yml` really uses.
- A failed download, a wrong digest or a wrong version leaves the link and
  the engine directory as they were and ends with an error message.
- A release that is still a draft cannot be downloaded this way (the error
  says so). Publish it first.
- `--vyvrael` with `--verify` is refused: the install already checks the
  binary.
- It never stops, starts or restarts the bot and never edits `config.yml`.
  Stop the bot first (after the pre-release PGN export, see
  [lichess-history.md](lichess-history.md)) and start it again afterwards.
- `--list` shows where the engine path points.

#### A release on the Windows workstation

```powershell
python scripts/install_tools.py --vyvrael 0.1.0 --dry-run
python scripts/install_tools.py --vyvrael 0.1.0                     # avx2 .exe
python scripts/install_tools.py --vyvrael 0.1.0 --vyvrael-build plain
```

On Windows there is no bot, so `--vyvrael VERSION` downloads the release's
Windows file, `vyvrael-VERSION-avx2.exe` or with `--vyvrael-build plain`
`vyvrael-VERSION.exe`, with its `.sha256` file, makes the same two checks
(the digest, and `id name Vyvræl VERSION` in reply to `uci`) and keeps it
in `<prefix>\engines\vyvrael-VERSION\`, beside the ladder's engines. Both
builds of one release share that folder. Nothing is linked: Windows lets few
users make symbolic links, and a match names the version it plays. A failed
download, a wrong digest or a wrong version keeps nothing. `--engine` is
refused there (it is lichess-bot's engine path), and so is `--verify` with
`--vyvrael`. `--list` names the releases kept. To use one in matches, add
it to the Cute Chess engine list.

The match and rating scripts that use these tools are described under
"Strength matches, SPRT and ratings" below.

### The opening file (Linux and Windows)

```sh
python3 scripts/install_tools.py --openings --dry-run
python3 scripts/install_tools.py --openings
```

`--openings` fetches `UHO_Lichess_4852_v1.epd.zip` from the Stockfish
project's books repository at one pinned commit (`scripts/openings.py`;
source, licence and digests in [DATA.md](DATA.md)), checks the zip and the
`.epd` inside it by SHA-256, and puts the `.epd` at
`<prefix>/openings/UHO_Lichess_4852_v1.epd`. The `.epd` is the very file of
Ladder Baselines 1 and 2, by SHA-256. The script prints the `OPENINGS=`
line for `scripts/local.env`. With no `--tool`, it installs nothing else;
it can be combined with `--tool`, `--engines` or `--verify` (with
`--force`, everything in the run is reinstalled). A failure to fetch it is
reported at the end and does not stop the rest of the run. A second run
fetches nothing unless `--force` is given, the pin has changed, or the file
or its record is gone or changed. The file is put in place only once both
digests match, by a rename next to it, so a failed run leaves no partial
file; if the swap fails (for example while a match has the file open on
Windows), the script says so and leaves the old file. `--list` shows
whether it is installed. Status: tested offline, and fetched for real once
on Linux on 2026-11-23 (both digests verified, file placed and recorded);
not yet run on Windows.

### The ladder's opponent engines (Linux and Windows)

```sh
python3 scripts/install_tools.py --engines --dry-run   # show what would be done
python3 scripts/install_tools.py --engines             # all of them
python3 scripts/install_tools.py --only "Vice 1.1"     # one, by its ladder name
python3 scripts/install_tools.py --verify              # check what is installed
python3 scripts/install_tools.py --list                # pins and what is installed
```

On Windows the commands are the same with `python` for `python3`.

`--engines` installs the opponents of Ladder Baseline 2, less Arasan
26.1-1800 (retired on 2026-11-22: too weak to tell Vyvræl builds apart,
and not a calibration opponent), and eleven engines new in Ladder Baseline
3 (Blunder 4.0.0, 5.0.0, 7.1.0 and 7.6.0, MinimalChess 0.4.1, 0.5 and 0.6,
Velvet 1.0.0, Inanis 1.0.1, Tantabus 1.0.2 and 2.0.0; official downloads,
added on 2026-11-22), less seven names retired for Ladder Baseline 4 on
2026-12-05 (Arasan 26.1-1500, CT800 1.46-1200, -1500 and -1800,
Nostradamus 0.4, and Rustic Alpha 1.5 and 2.4; see below), and nine
engines new in Ladder Baseline 4 (Inanis 1.6.0, Wahoo 4.0.0, Pounce
3.0.0, Simbelmyne 1.10.0, Svart 6, Mantissa 3.7.2, Carp 3.0.1, Black
Marlin 9.0 and Koivisto 9.0; official downloads, added on 2026-12-05),
under
`<prefix>/engines`, each in a directory of its own, outside the repository.
**Vyvræl itself is not part of the installer**: build it with
`cargo build --release` and keep released builds somewhere of your own.

- **What is installed** is fixed by `scripts/ladder_engines.py`; the table
  of engines, versions, sources, licences and methods is in
  [DEPENDENCIES.md](DEPENDENCIES.md). An entry such as "Stockfish 19-1500"
  is Stockfish 19 with `UCI_LimitStrength` on.
  - **Windows: 34 programs for the 42 names**, every one an official
    Windows binary (or, for Fruit 2.1, the distribution the maintainer
    chose). For Baseline 2's engines each is the very file of Ladder
    Baseline 2 by SHA-256 in the `pext` build, except Stash (see below). Nothing is compiled on Windows.
  - **Linux: 32 programs for 40 of the 42 names.** Two are left out:
    Orion 1.1, which exists for Windows only, and Ethereal 12.75, whose
    source crashes when built with a current compiler.
  - **Retired for Ladder Baseline 4** (the maintainer, 2026-12-05):
    Arasan 26.1-1500, CT800 1.46-1200, -1500 and -1800, and Nostradamus
    0.4. The ladder keeps only the controlled low rungs (Stockfish
    19-1320 and -1500, Rodent IV-1600 and -2000). Rustic Alpha 1.5 and
    2.4 go too, as duplicates of their neighbours. See
    [proposals/baseline-4.md](proposals/baseline-4.md). `--only` with a
    retired name says why.
- **Supported machines:** x86-64 Linux with AVX2 and BMI2 (any Intel
  processor from Haswell, 2013, or AMD from Excavator or Zen). No AVX-512
  build is used and nothing is compiled for "this machine"
  (`-march=native`); a compiled engine names `haswell` or `x86-64-v3`,
  except Vice 1.1, whose makefile names no architecture and so builds for
  plain x86-64.
- **Two builds, `avx2` (the default) and `pext`.** `--engine-build pext`,
  `VYVRAEL_ENGINE_BUILD=pext` or `ENGINE_BUILD=pext` in `scripts/local.env`
  installs the PEXT build of the engines that have one (Arasan, Stash,
  Weiss and Inanis, and Ethereal on Windows); the others have a single
  build. Inanis has no AVX2 build either: its default is its popcnt file,
  its `pext` build the popcnt_bmi2 file. Stash
  has no AVX2 build: its default is the popcnt file, and Ladder Baseline 2
  used its generic file, which neither build installs. Use `pext` on Intel from Haswell
  and AMD from Zen 3, where PEXT is fast; both of the maintainer's machines
  do. Changing the build reinstalls those engines on the next run. See
  [DEPENDENCIES.md](DEPENDENCIES.md).
- **Downloads and builds.** Every file is checked by SHA-256. On Windows
  all are downloads: bare programs or members of zip archives, and Rodent
  IV's 7-Zip archive, which Windows' own `tar` unpacks (Windows 10 or
  later). Rodent IV's site serves plain HTTP only, so that one download is
  over HTTP, which its pin explains; its digest is checked like any other.
  On Linux 26 engines are official binaries (six of Baseline 2's, the
  eleven new in Baseline 3 and nine new in Baseline 4). Six are built from source
  (Princhess, Weiss, Rodent IV, Vice, Fruit, CT800) with the project's own
  build command and need `gcc`,
  `g++` and `make` (`sudo apt install build-essential`); Princhess also
  needs `cargo` and `clang`. **The script never runs sudo.** A tool that is
  missing is named and that engine is skipped; the others are still
  installed, and the run ends with an error listing what failed.
- **Safe to run again.** An engine already installed is skipped; `--force`
  reinstalls. An engine is put in place only when its download or build is
  complete, so a failure leaves nothing half-installed.
- **The engine list.** Afterwards the script writes
  `<prefix>/engines/engines.json` with every installed engine under its
  ladder name, Hash 64 and one thread where the engine has the option, the
  strength settings of the limited entries, and the rest of Ladder
  Baseline 2's settings under each engine's own option names: books and
  tablebases off and 30 ms of move overhead where the engine has the option
  (the list is in [DEPENDENCIES.md](DEPENDENCIES.md)). Put its path in
  `scripts/local.env` as `ENGINES_JSON` for `match.sh gauntlet`.
- **The check.** Last, each engine is started under each of its names and
  sent `uci`, its options, `isready` and `go depth 6`. The script prints
  `PASS` or `FAIL` for each name with what happened. Every wait has a time
  limit (20, 30 and 60 seconds), and an engine that will not quit is
  killed, so a stuck engine cannot hold the script up. `--verify` runs the
  check alone.

Status: covered by offline tests with made-up engines, and **run for real
once, by the maintainer on the Linux machine on 2026-11-21**:

| Result | Engines |
| --- | --- |
| Installed and passing the check (21 names) | Stockfish 19 and its six limited entries, Arasan 26.1 and its two, Viridithas 20, Reckless 0.9.0, Stash 37.0, Rodent IV and its two, Vice 1.1, Fruit 2.1, Rustic Alpha 1.5, 2.4 and 3.0.6 |
| Built, but failing the check | Ethereal 12.75: it crashed at the first `go`. The cause is in its source (data declared 64-byte aligned, allocated with `calloc`), which a current gcc no longer tolerates. It has since been taken out of the installer. |
| Build failed, since fixed | Weiss 2.0: a current gcc warns about sign comparisons, and the makefile's `-Werror` made that fatal. The pin now builds without `-Werror`, and the maintainer confirmed that it then installs and works. |
| Skipped, since installed | Princhess 0.22.0: `clang` was not installed. With it installed, the maintainer confirmed that Princhess builds and works. |

Every download matched its SHA-256, the shared Rustic Alpha archive was
fetched once, a failing engine did not stop the others, and the engine list
was written with the 22 names installed. All 13 engines the installer then
provided have therefore been installed on Linux at least once. What came
later has not been run for real yet: CT800 1.46 on Linux, the `avx2` builds
of Arasan, Stash and Weiss on Linux. The Windows engine installer has
been run since: all 40 names of its engine list, the eleven engines new
in Ladder Baseline 3 among them, played 172 games each in that baseline
on 2026-11-28 with no illegal move, crash or stall (see
[`testing/ladder-Baseline-3.md`](testing/ladder-Baseline-3.md)). On Linux
those eleven have not been started: their files' digests, and those of
the programs inside the zips, were checked by downloading each once on
2026-11-22, and their options were read from each project's source at
its tag. A real match
and a rating run with the bash scripts followed (see "Strength matches,
SPRT and ratings"), with the `cutechess-cli` and Ordo that this script
installed.

On the Windows workstation the maintainer installed Cute Chess, Ordo and
the ladder's engines by hand (confirmed 2026-11-23). The Windows matches of
milestone 6 (the KI-8 gauntlet, the `UCI_Elo` calibration and its check,
and the soak test) ran with those, not with copies this script installed.

### Cute Chess and Ordo on Windows

```powershell
python scripts/install_tools.py --dry-run
python scripts/install_tools.py
```

On Windows the same script installs the same versions of Cute Chess and
Ordo from their official zip archives, checked by SHA-256, under the
install prefix. It needs no administrator rights and does not touch `PATH`:
it prints the `CUTECHESS_CLI` and `ORDO` lines to put in
`scripts/local.env`. `cutechess-cli.exe` needs the Microsoft Visual C++
runtime; if it is missing the script says so and names the installer that
ships in the archive, which asks for administrator rights and is never run
by the script. A Cute Chess that is already installed works just as well:
point `CUTECHESS_CLI` at its `cutechess-cli.exe`.

lichess-bot is not installed on Windows (it runs on the Linux machine
only). The ladder's engines are: see "The ladder's opponent engines (Linux
and Windows)" above. Status of the tools part: tested offline; the real
archives have not been fetched by the script. The Cute Chess and Ordo on
the Windows workstation were installed by hand by the maintainer
(confirmed 2026-11-23).

## Opponent ladder (Ladder Baselines 2 to 4)

The reference ladder is **Ladder Baseline 4 (current, from 2026-12-08
on); Ladder Baselines 1 to 3 are kept as history.** Baseline 4
(2026-12-06) is the round robin run again with nine engines added near
and above Vyvræl, the low limited rungs retired and three rounds; it
replaces Baseline 3 as the ladder gauntlets are played against and rated
with (the maintainer, 2026-12-08), and `UCI_Elo`'s numbers are on its
scale since 2026-12-10 (see "The scale of `UCI_Elo`"). Baseline 3
(2026-11-28) was the reference from 0.2.0 to 0.4.0, and the scale of
0.4.0's release. Ladder Baseline 2 is the ladder of the results up to 0.1.0,
and the scale the `UCI_Elo` settings were on up to 0.1.0.

- [`docs/testing/ladder-Baseline-4.md`](testing/ladder-Baseline-4.md)
  records a round robin between 46 engines, played by the maintainer on
  2026-12-06 with `match.ps1 roundrobin`: 42 ladder entries (33 of
  Baseline 3's and nine new ones) and the four released Vyvræl builds
  0.1.0, 0.2.0, 0.3.0 and 0.4.0, 6,210 games, 270 per engine, at
  Baseline 3's settings with three rounds. Ordo's ratings are in
  [`ladder-Baseline-4-ratings.txt`](testing/ladder-Baseline-4-ratings.txt)
  and
  [`ladder-Baseline-4-ratings.csv`](testing/ladder-Baseline-4-ratings.csv).
  Its numbers are on its own scale: they cannot be compared with
  Baseline 3's.

- [`docs/testing/ladder-Baseline-3.md`](testing/ladder-Baseline-3.md)
  records a round robin between 44 engines, played by the maintainer on
  2026-11-28 with `match.ps1 roundrobin`: 29 of Baseline 2's engines,
  eleven new ones and four Vyvræl builds (0.1.0-alpha.1, 0.1.0-alpha.2,
  0.1.0 and a hand build of 0.2.0), 3,784 games, 172 per engine, at
  Baseline 2's settings. Ordo's ratings are in
  [`ladder-Baseline-3-ratings.txt`](testing/ladder-Baseline-3-ratings.txt)
  and
  [`ladder-Baseline-3-ratings.csv`](testing/ladder-Baseline-3-ratings.csv);
  what it says about 0.2.0 is in
  [`results-0.2.0.md`](testing/results-0.2.0.md). Its numbers are on its
  own scale: they cannot be compared with Baseline 2's.

- [`docs/testing/ladder-Baseline-2.md`](testing/ladder-Baseline-2.md)
  records a round robin between 30 engines of very different strength,
  played by the maintainer on 2026-11-21, with Ordo's ratings in
  [`ladder-Baseline-2-ratings.txt`](testing/ladder-Baseline-2-ratings.txt)
  and
  [`ladder-Baseline-2-ratings.csv`](testing/ladder-Baseline-2-ratings.csv).
  It was the reference list of opponents for measuring Vyvræl from
  0.1.0-alpha.2 to 0.1.0; its section "Using the ladder for Vyvræl" names
  the core opponents of a gauntlet of that time.
- [`docs/testing/ladder-Baseline-1.md`](testing/ladder-Baseline-1.md), with
  [`ladder-Baseline-1-ratings.txt`](testing/ladder-Baseline-1-ratings.txt)
  and
  [`ladder-Baseline-1-ratings.csv`](testing/ladder-Baseline-1-ratings.csv),
  is the first ladder: 25 engines, one round. It is kept as history;
  0.1.0-alpha.1 was measured against it.

**Vyvræl is in neither Baseline 1 nor Baseline 2 and has no rating in
them.** Those two ladders are of other engines only. Their Ordo ratings are
relative to the anchor engine (Stockfish 19 = 0) and describe only those
engines. Against them Vyvræl's strength was measured (milestone 6, known
issue KI-8) by gauntlets against the lower rungs, with a separate results
file; it must not be inserted into those baseline files or inferred from
them. Ladder Baselines 3 and 4 have Vyvræl's builds among their players
by design. A first snapshot of 0.1.0-alpha.1, from before milestone 6 and against Ladder Baseline 1, is in
[`results-0.1.0-alpha.1.md`](testing/results-0.1.0-alpha.1.md); the
milestone 6 measurement of 0.1.0-alpha.2, against Ladder Baseline 2, is in
[`results-0.1.0-alpha.2.md`](testing/results-0.1.0-alpha.2.md).

- **Fixed settings of Ladder Baseline 2:** round robin, two rounds of two
  games per pairing with sides swapped (four games per pairing, 1,740 games,
  116 per engine); time
  control 10+0.1, pondering off; openings from `UHO_Lichess_4852_v1.epd` in
  random order; Hash 64 MB and one thread per engine; `Move Overhead` 30 ms
  in every engine that has the option (Ladder Baseline 1 left each engine at
  its own default); draw adjudication from move 34 (10 moves within 20
  centipawns) and resign adjudication (3 moves, 700 centipawns, two-sided);
  no book and no tablebases. Keep these the same in any run that is to be
  compared with it.
- **Read the order, not the spread.** With 116 games per engine the error
  bars are about 180 to 290 points (250 to 500 in Ladder Baseline 1, with 48
  games each), close neighbours are not separated, and lopsided pairings
  stretch Ordo's scale to about 2,500 points (about 3,000 in Ladder Baseline
  1). The order of the rungs is the useful result; the Elo distances between
  them are not, and the magnitudes of the two ladders cannot be compared.
- The games themselves (`Baseline1.pgn`, `Baseline2.pgn`) are not in the
  repository: `*.pgn` is git-ignored. The SHA-256 in each baseline file is
  of the maintainer's local copy.

**Result for 0.6.0**, run by the maintainer on 2026-12-27 (17:57 to
18:15 local time) on the Windows workstation, three games at a time, with
the same three runs as for 0.5.0 and the build of the release check above
(`vyvrael-0.6.0-avx2-2317f00.exe`), Hash 64.

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --- | --- | --- | --- | --- |
| Self-play at 10+0.1, both pondering | 100 | 2 | 41 | 57 | 0 |
| Self-play at 1+0.01, both pondering | 100 | 14 | 28 | 58 | 0 |
| Self-play at 1+0.01, both pondering, with tablebases | 100 | 14 | 33 | 53 | 0 |

| Run | `go ponder` | `ponderhit` (hits) | `stop` after `go ponder` (misses) | Plain `go` | `bestmove` lines | Naming a reply | Stray `ponderhit` | Other unknown commands |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 10+0.1 | 10,682 | 7,284 (68.2%) | 3,398 | 4,925 | 15,607 | 13,413 (85.9%) | 0 | 0 |
| 1+0.01 | 9,682 | 6,078 (62.8%) | 3,604 | 4,967 | 14,649 | 12,612 (86.1%) | 0 | 0 |
| 1+0.01, tablebases | 9,869 | 6,294 (63.8%) | 3,575 | 5,057 | 14,926 | 12,703 (85.1%) | 0 | 0 |

All pass: `setoption name Ponder value true` 200 times in each run, as many
`bestmove` lines as `go` commands, hits and misses adding up to the `go
ponder` count, and `debug on` the only unknown command. At the fast clock
fewer guesses came true than for 0.5.0 (62.8% and 63.8% against 69.9% and
68.5%); why has not been looked into. In the third run each of the six
processes opened all 290 files, and 26,022 `info` lines gave a `tbhits`
above 0. SHA-256 of the PGNs (not committed): 10+0.1
`6c41c088dc64a37e0c72907447bd7b08d4277d59320455ffb82a24badf8f88f8`,
1+0.01 `18c2b617450bb31c5fdf18a54e1fc738eae2410e15bb7e0650b9250589269a91`,
with tablebases
`66f49ad4701669afb24bd1da64fae62fdc3417f72aca7f646c5a7dea8b8f9123`.

## Complete games in cutechess-cli (release check)

Before a release the engine must play complete games in `cutechess-cli`
with no illegal move, crash, stall or loss on time. Run them with the
match scripts (see "Strength matches, SPRT and ratings") after
`cargo build --release`: `h2h` with the build on both sides under two
names for self-play, and `gauntlet` against opponents of the reference
ladder, Ladder Baseline 4. For example, twenty games of self-play and eight
against each of two opponents:

```sh
scripts/linux/match.sh h2h \
  --test target/release/vyvrael --test-name "Vyvrael dev-1a2b3c4" \
  --base target/release/vyvrael --base-name "Vyvrael dev-1a2b3c4 (2)" \
  --rounds 10 --dry-run
scripts/linux/match.sh gauntlet \
  --test target/release/vyvrael --test-name "Vyvrael dev-1a2b3c4" \
  --opponent "Stockfish 19-1320" --opponent "Rodent IV-2000" \
  --rounds 4 --dry-run
```

0.1.0-alpha.1 was checked before the scripts existed, with a plain
`cutechess-cli` command at the settings of Ladder Baseline 1, run from the
repository root. It still works where the scripts cannot run. Give the
opening file's location in `BOOK`; the output folder `matches/` is
git-ignored.

```sh
cutechess-cli \
  -engine name="Vyvrael 0.1.0-a1" cmd=target/release/vyvrael proto=uci \
          option.Hash=64 option.Threads=1 \
  -engine name="Vyvrael 0.1.0-a1 (2)" cmd=target/release/vyvrael proto=uci \
          option.Hash=64 option.Threads=1 \
  -each tc=10+0.1 \
  -openings file="$BOOK" format=epd order=random \
  -games 2 -repeat -rounds 10 \
  -resign movecount=3 score=700 twosided=true \
  -draw movenumber=34 movecount=10 score=20 \
  -recover -concurrency 6 -srand 822286742 -ratinginterval 10 \
  -pgnout matches/selfplay.pgn
```

For games against other engines, add `-tournament gauntlet`, keep Vyvræl as
the first engine, and replace the second with one `-engine conf="<name>"`
per opponent, where the name is the one in Cute Chess's own `engines.json`
(the names of the reference ladder, Ladder Baseline 4). `-rounds 4` then
gives eight games against each. Every flag above was checked against
`cutechess-cli --help` of version 1.5.1.

How to read it: the PGN's last comment of each game says how it ended.
"mates", a draw by rule, and "wins by adjudication" are complete games.
"loses on time", "makes an illegal move", "disconnects" or "connection
stalls" are failures, and so is any game missing from the count.

**Result for 0.1.0-alpha.1**, run on 2026-11-20 on the Windows workstation
(Ryzen 7 5700X, six games at a time) with cutechess-cli 1.5.1, on the commit
that added `Move Overhead`:

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --- | --- | --- | --- | --- |
| Self-play | 20 | 2 | 2 | 16 | 0 |
| Gauntlet against Arasan 26.1-1500, Stockfish 19-1320, Rodent IV-1600, Vice 1.1 and Rustic Alpha 1.5 | 40 | 6 | 2 | 32 | 0 |

The longest game ran 238 plies. In the gauntlet log `cutechess-cli` warned
four times, "EngineProcess: Destroyed while process is still running"; each
time between games, after one against Arasan, and no game was affected. The
games were not kept in the repository.

**Result for 0.1.0-alpha.2**, run on 2026-11-22 on the Windows workstation
(six games at a time) with cutechess-cli 1.5.1 and the release's Windows
binary, built from commit `105d8d5`. The gauntlet used `match.ps1` against
the six core opponents of Ladder Baseline 2; the self-play gave both sides
`Variety` 10 with `Seed` 0, as the Lichess bot will play.

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --- | --- | --- | --- | --- |
| Gauntlet against Rodent IV-2000, Stockfish 19-1800, Stockfish 19-1320, CT800 1.46-1800, CT800 1.46-1500 and Nostradamus 0.4 | 48 | 20 | 4 | 24 | 0 |
| Self-play with `Variety` 10 | 20 | 3 | 3 | 14 | 0 |

`cutechess-cli` printed no warning in either log. In the self-play none of
the ten opening pairs was played move for move twice: eight diverged at
the first move after the opening position, the others at moves 3 and 7.
Without `Variety`, three of ten pairs repeated in the self-play of
0.1.0-alpha.1. The games were not kept in the repository.

**Result for 0.1.0**, run on 2026-11-22 (19:57 to 20:54 UTC) on the
Windows workstation (six games at a time) with cutechess-cli 1.5.1 and an
`avx2` build of the release's source (commit `b048c21`; nothing after
it on `release/0.1.0` touches the engine's source). It is the 1,000-game
gauntlet of the release's measurement, against ten rungs of Ladder
Baseline 2 ([results-0.1.0.md](testing/results-0.1.0.md)), so the check
and the rating come from the same games.

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --- | --- | --- | --- | --- |
| Gauntlet against ten rungs of Ladder Baseline 2 | 1,000 | 295 | 51 | 654 | 0 |

`cutechess-cli` ended one opponent's process by force between games
(CT800 1.46-1800), with no result affected.

**Result for 0.2.0**, run on 2026-11-28 on the Windows workstation (six
games at a time) with `cutechess-cli` 1.5.1 and the hand-built `avx2`
build of commit `182f9ec` on `release/0.2.0` (`vyvrael-0.2.0-avx2.exe`,
SHA-256
`347a54f1fde36398a9d7d35181970963bf80fa3b7cbb2268cb131686567e095c`). The
check uses the games of the release's measurement and of its two
calibrations, all at 10+0.1. The second calibration was played with
another build, `vyvrael-0.2.0-cal2-avx2.exe` (SHA-256
`0b797f82a3a327bb41d08d9f9588ba6d0079eaa5ab34e70946f9a5be1e34b1d2`): an
`avx2` build of `main` at commit `0c0bdce` with six candidate settings
added to the calibration table by a change that was not committed.

| Run | Games | Illegal moves, crashes, stalls, time losses by Vyvræl |
| --- | --: | --: |
| Round robin of Ladder Baseline 3, the games of 0.2.0 ([results-0.2.0.md](testing/results-0.2.0.md)) | 172 | 0 |
| `UCI_Elo` calibration, first part: seven gauntlets and six head-to-heads at limited strength ("Calibration of `UCI_Elo` (0.2.0, 2026-11-28)" below) | 2,200 | 0 |
| `UCI_Elo` calibration, the extension: six gauntlets and six head-to-heads at limited strength, up to six plies (the same section, "The extension") | 2,160 | 0 |
| Total | 4,532 | 0 |

**Those builds are not of the final release commit.** Two later commits
touch the engine's source: `de208ab`, the first refit of `UCI_Elo`, and
`5fa73f6`, its extension to six plies. Both change only
the calibration of `UCI_Elo` (the table, the lookup, the default rating
and their tests) and nothing else. Full-strength play is the same (the
bench counts 28,175 nodes before and after each). The thirteen
weakenings of the final table are the ones these games were played
with, each under a temporary name or an earlier number.

**The check with a build of the final source,** run by the maintainer on
2026-11-28, 14:54 to 15:14 UTC, from the clean commit `6a453c2` on
`main`: an `avx2` build of that commit, built by hand
(`vyvrael-0.2.0-avx2-6a453c2.exe`, SHA-256
`1a667424c30065d1c05f43700717300917a810e001f4ce9225f5cd779ba4fd15`,
bench 28,175 nodes), named `Vyvrael 0.2.0-rc` in the games so that they
are not taken for the measured build's. No commit after `6a453c2`
touches the engine's source. At 10+0.1 with Ladder Baseline 3's
settings, `-Deterministic`, six games at a time:

| Run | Games | Illegal moves, crashes, stalls, time losses |
| --- | --: | --: |
| Self-play, the build under two names (`-Seed 20261201`) | 40 | 0 |
| Full strength against MinimalChess 0.6, Tantabus 1.0.2, Stockfish 19-2400, Blunder 5.0.0 and Vice 1.1 (`-Seed 20261202`) | 100 | 0 |
| `UCI_Elo` 1670, the top setting (six plies), against Stockfish 19-1800, Rustic Alpha 3.0.6 and Vice 1.1 (`-Seed 20261203`) | 60 | 0 |
| `UCI_Elo` 1080, the default (three plies), against CT800 1.46-1500, Nostradamus 0.4 and Stockfish 19-1320 (`-Seed 20261204`) | 60 | 0 |
| Total | 260 | 0 |

No engine lost on time or made an illegal move, and `cutechess-cli`
ended no process by force. The two limited settings looked six and three
plies ahead, as the table says. This is a check that games complete, not
a measurement: twenty games against an opponent say nothing about a
rating. SHA-256 of the PGNs (`2026-11-29-...-relcheck.pgn`, not
committed): self-play
`dd53e1f44e7c5c5b2d2212eebe9a20d4a2f4d0392dee399b31ccec0bd5eb066a`, full
strength
`8c81fe0044713df994bbb80a875d85f6f6e04ee7632974dd63ea01c36d47dc1b`, 1670
`740f33a6bf9b8951aaea841854f05799fccf3ea240e92725fde563cb1dc8c264`, 1080
`da431480bcde5152ac1332cea04d9cbef83498342e2144103ac3d110a062bb19`.

**Result for 0.3.0**, run by the maintainer on 2026-12-02 (11:39 to
11:55 local time) on the Windows workstation, six games at a time, with
`cutechess-cli` 1.5.1 and an `avx2` build of the release's final source,
built by hand (`vyvrael-0.3.0-avx2-7233d62.exe`, SHA-256
`b65f3877feea0f0e4bb98bf18a0b270900b42d3652d9e7bcfbd69faae62932b0`, bench
5,248,883 nodes), named `Vyvrael 0.3.0-rc` in the games. No commit after
`7233d62` touches the engine's source. The same runs as 0.2.0's check
with a build of the final source, at the new top setting and default, at
10+0.1 with Ladder Baseline 3's settings and `-Deterministic`. The
release's measurement (5,080 games with the builds of `466ea76`, the
measured build and the calibration build, with no failure either) is in
[results-0.3.0.md](testing/results-0.3.0.md) and "Calibration of
`UCI_Elo` (0.3.0, 2026-12-02)" below.

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --: | --: | --: | --: | --: |
| Self-play, the build under two names (`-Seed 20261201`) | 40 | 0 | 11 | 29 | 0 |
| Full strength against MinimalChess 0.6, Tantabus 1.0.2, Stockfish 19-2400, Blunder 5.0.0 and Vice 1.1 (`-Seed 20261202`) | 100 | 0 | 10 | 90 | 0 |
| `UCI_Elo` 1690, the top setting (six plies), against Stockfish 19-1800, Rustic Alpha 3.0.6 and Vice 1.1 (`-Seed 20261203`) | 60 | 5 | 7 | 48 | 0 |
| `UCI_Elo` 1100, the default (three plies), against CT800 1.46-1500, Nostradamus 0.4 and Stockfish 19-1320 (`-Seed 20261204`) | 60 | 17 | 12 | 31 | 0 |
| Total | 260 | 22 | 40 | 198 | 0 |

No engine lost on time, made an illegal move or disconnected, and
`cutechess-cli` ended no process by force. A check that games complete,
not a measurement. SHA-256 of the PGNs (`2026-12-02-...-relcheck.pgn`,
not committed): self-play
`168d1ff687b8504ab05050da05908509d3b5b20bc92f8c3900442450a3877790`, full
strength
`82c8f1d84fa0e1fc48e81f572dbd7c2a5cf23672701f10b071cae3d6d764cf58`, 1690
`2a445fb6093789910d9403e0d0b286f69ed8a497920175385d068a18bd41fb32`, 1100
`542590c092692ad7e53d699a6573975fae38a849ca48aba32d57f40a83ef4a93`.

**Result for 0.4.0**, run by the maintainer on 2026-12-05 (17:29 to
17:45 local time) on the Windows workstation, six games at a time, with
`cutechess-cli` 1.5.1 and an `avx2` build of the release's final source,
built by hand from the clean commit `36d5e1e`
(`vyvrael-0.4.0-avx2-36d5e1e.exe`, SHA-256
`e6b9f99aa1df41c48fb131edd4b9cd3ac9b40d24cea5707d6046a1d208451b03`, bench
4,345,701 nodes), named `Vyvrael 0.4.0-rc` in the games. No commit after
`36d5e1e` touches the engine's source. The same runs and seeds as 0.3.0's
check, at 10+0.1 with Ladder Baseline 3's settings and `-Deterministic`,
with the network on (the default) and opponents moved to where 0.4.0
and its new top setting and default rate. The release's measurement
(6,440 games with the builds of `f350bec` and `0d9e7ac`, with no failure
either) is in [results-0.4.0.md](testing/results-0.4.0.md) and
"Calibration of `UCI_Elo` (0.4.0, 2026-12-05)" below.

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --: | --: | --: | --: | --: |
| Self-play, the build under two names (`-Seed 20261201`) | 40 | 0 | 12 | 28 | 0 |
| Full strength against Weiss 2.0, Orion 1.1, Rodent IV, Inanis 1.0.1 and Fruit 2.1 (`-Seed 20261202`) | 100 | 0 | 20 | 80 | 0 |
| `UCI_Elo` 2020, the top setting (six plies), against Stockfish 19-2200, Tantabus 1.0.2 and MinimalChess 0.6 (`-Seed 20261203`) | 60 | 1 | 2 | 57 | 0 |
| `UCI_Elo` 1360, the default (three plies), against Stockfish 19-1320, Stockfish 19-1500 and Rodent IV-2000 (`-Seed 20261204`) | 60 | 3 | 2 | 55 | 0 |
| Total | 260 | 4 | 36 | 220 | 0 |

No engine lost on time, made an illegal move or disconnected, and
`cutechess-cli` printed no warning and ended no process by force. The
limited settings never searched deeper than the table says: at 1360
every move (2,411) was searched to three plies; at 2020, 2,184 of 2,723
moves (80.2%) reached six plies and the rest five (517) or four (22),
as in the calibration, where the clock stops a six-ply search on about
one move in five. A check that games complete, not a measurement.
SHA-256 of the PGNs (`2026-12-05-...-relcheck.pgn`, not committed):
self-play
`af6cbb6fbc7944b1bee208b94c8e3331eae31296a9ad39afcb9443542e140c62`, full
strength
`12c8a4ed8e8aec8d31de9437dc5b4681db724ff0fd64cffbc311479d8f6c98ca`, 2020
`130ff064b777807e8338e5ad4f260c71abcea229600a7d8afc3bb63da27ba556`, 1360
`9108aa7f435d4a70e2c55132bdaf9abe5b73f140cce22bbd25c654e229e6ef12`.

**Result for 0.5.0**, run by the maintainer on 2026-12-23 (13:01 to
13:17 local time) on the Windows workstation, six games at a time, with
`cutechess-cli` 1.5.1 and an `avx2` build of the release's final source,
built by hand from the clean commit `8ad52ed`
(`vyvrael-0.5.0-avx2-8ad52ed.exe`, SHA-256
`2286372758d861b53a0a22526674ab9b2111c1dae2a70bbf4e2386f1c2959f08`, bench
4,345,701 nodes), named `Vyvrael 0.5.0-rc` in the games. No commit after
`8ad52ed` touches the engine's source. The same runs, seeds and opponents
as 0.4.0's check, at 10+0.1 with `-Deterministic` and no tablebases; only
the top setting's number is new (2030, the play that was 2020).

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --: | --: | --: | --: | --: |
| Self-play, the build under two names (`-Seed 20261201`) | 40 | 0 | 14 | 26 | 0 |
| Full strength against Weiss 2.0, Orion 1.1, Rodent IV, Inanis 1.0.1 and Fruit 2.1 (`-Seed 20261202`) | 100 | 0 | 12 | 88 | 0 |
| `UCI_Elo` 2030, the top setting (six plies), against Stockfish 19-2200, Tantabus 1.0.2 and MinimalChess 0.6 (`-Seed 20261203`) | 60 | 1 | 4 | 55 | 0 |
| `UCI_Elo` 1360, the default (three plies), against Stockfish 19-1320, Stockfish 19-1500 and Rodent IV-2000 (`-Seed 20261204`) | 60 | 7 | 2 | 51 | 0 |
| Total | 260 | 8 | 32 | 220 | 0 |

No engine lost on time, made an illegal move or disconnected, and
`cutechess-cli` printed no warning and ended no process by force. The
limited settings never searched deeper than the table says: at 1360
every move (2,316) was searched to three plies; at 2030, 2,347 of 2,894
moves (81.1%) reached six plies and the rest five (498) or four (49). A
check that games complete, not a measurement. The SPRT of the
tablebases, 7,315 games with the engine code of `b436bb4`, had no failure
either (run `d152567991f5` in
[sprt-history.md](testing/sprt-history.md)). SHA-256 of the PGNs
(`2026-12-23-...-relcheck.pgn`, not committed): self-play
`29b4ae78325613c5ee89c9f296260a58a8d72dc6199b9b505432cec2f2d36f1f`, full
strength
`b47ec5804bb696cf091aea131c3d67937b08ae5012a46778150fee1121a4fbe0`, 2030
`24e6ed51fc569167c5385c7dc7fd45ba9faff3c342aca5223ef6810fa36dd4d4`, 1360
`1d20ef159e4a3cc30cd729c95147b7f4cbb1f5cecc6b38e4c6705479904a03df`.

**Result for 0.6.0**, run by the maintainer on 2026-12-27 (17:40 to
17:57 local time) on the Windows workstation, six games at a time, with
`cutechess-cli` 1.5.1 and an `avx2` build of the release's engine source,
built by hand from the clean commit `2317f00`
(`vyvrael-0.6.0-avx2-2317f00.exe`, SHA-256
`532edbc643e0c5e43601e41b8ecaec80e7f711229822ec59762acb5119ae4b55`, bench
1,235,925 nodes), named `Vyvrael 0.6.0-rc` in the games. It was built
before the version was changed; no commit after `2317f00` touches the
engine's source. The runs and seeds are those of 0.5.0's check, at 10+0.1
with `-Deterministic` and no tablebases, with full-strength opponents
around where 0.6.0 plays and `UCI_Elo`'s new numbers.

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --: | --: | --: | --: | --: |
| Self-play, the build under two names (`-Seed 20261201`) | 40 | 1 | 18 | 21 | 0 |
| Full strength against Weiss 2.0, Mantissa 3.7.2, Inanis 1.6.0, Orion 1.1 and Rodent IV (`-Seed 20261202`) | 100 | 1 | 23 | 76 | 0 |
| `UCI_Elo` 2070, the top setting (six plies), against Stockfish 19-2200, Tantabus 1.0.2 and MinimalChess 0.6 (`-Seed 20261203`) | 60 | 4 | 6 | 50 | 0 |
| `UCI_Elo` 1330, the default (three plies), against Stockfish 19-1320, Stockfish 19-1500 and Rodent IV-2000 (`-Seed 20261204`) | 60 | 6 | 4 | 50 | 0 |
| Total | 260 | 12 | 51 | 197 | 0 |

No engine lost on time, made an illegal move or disconnected, and
`cutechess-cli` ended no process by force. The limited settings never
searched deeper than the table says: at 1330 every move (2,294) was
searched to three plies; at 2070, 1,754 of 2,635 moves (66.6%) reached six
plies and the rest five (779), four (101) or three (1). A check that games
complete, not a measurement: that is
[results-0.6.0.md](testing/results-0.6.0.md), whose 720 games had no
failure either. SHA-256 of the PGNs (`2026-12-27-...-relcheck.pgn`, not
committed): self-play
`9a44b8e1b687f4161cc68430cb2e3d3333205c63a97b3b457b031a5188fbdab9`, full
strength
`dda7ef6ed2c43e63dfa38aff938fccbe80ba22c047d9f46ebb81064a3ac5ef16`, 2070
`e20904ba9bcce1dcb96fb33b3c710bdedd0c2127ec398b67db72cd9ce47f6bd7`, 1330
`ee5089b7bd58e0aa7940861aef41951995bb170fcc1ab103f87bd8224f49b9fb`.

**The alpha checks are checks that games complete, not measurements of
strength.** Forty or forty-eight games against five or six opponents say
nothing reliable about a rating; the measurements are separate (see
[results-0.1.0-alpha.2.md](testing/results-0.1.0-alpha.2.md)). From 0.1.0
the release check uses the games of the release's measurement
([results-0.1.0.md](testing/results-0.1.0.md),
[results-0.2.0.md](testing/results-0.2.0.md)).

## Pondering in real games (cutechess-cli)

Pondering (`go ponder`, `ponderhit` and the option `Ponder`) is checked
in complete games, not by an SPRT: it changes when the engine thinks,
not what it thinks, and strength matches run with pondering off (see
"What every match uses, and why"). The match scripts have no switch for
it, on purpose, so that a strength match cannot ponder by accident: the
games are a hand-written `cutechess-cli` command, run from the
repository root after `cargo build --release`. The maintainer runs them.

With pondering both engines of a game think at once, so run half as
many games at a time as a strength match does, rounded down (3 on the
Windows workstation, 1 on the Linux machine). Give the opening file's
location in `BOOK` (the `OPENINGS=` line of `install_tools.py
--openings`); the output folder `matches/` is git-ignored. `-debug
all` writes every line the engines send and receive to the log, which
is what the checks below read. (cutechess-cli 1.5.1 refuses `-debug`
without a value, and `all` is the only value it takes; it also sends
each engine `debug on`, which Vyvræl does not offer and answers with
`info string unknown command: debug on`.)

**A. Self-play at 10+0.1, both sides pondering** (100 games):

```sh
cutechess-cli \
  -engine name="Vyvrael ponder" cmd=target/release/vyvrael \
  -engine name="Vyvrael ponder (2)" cmd=target/release/vyvrael \
  -each proto=uci tc=10+0.1 ponder option.Hash=64 option.Threads=1 \
  -openings file="$BOOK" format=epd order=random \
  -games 2 -repeat -rounds 50 \
  -resign movecount=3 score=700 twosided=true \
  -draw movenumber=34 movecount=10 score=20 \
  -recover -concurrency 3 -srand 822286742 \
  -pgnout matches/ponder-selfplay.pgn -debug all > matches/ponder-selfplay.log
```

On Windows, in PowerShell from the repository root:

```powershell
$BOOK = "<the path of the OPENINGS= line>"
cutechess-cli `
  -engine name="Vyvrael ponder" cmd=target\release\vyvrael.exe `
  -engine name="Vyvrael ponder (2)" cmd=target\release\vyvrael.exe `
  -each proto=uci tc=10+0.1 ponder option.Hash=64 option.Threads=1 `
  -openings file="$BOOK" format=epd order=random `
  -games 2 -repeat -rounds 50 `
  -resign movecount=3 score=700 twosided=true `
  -draw movenumber=34 movecount=10 score=20 `
  -recover -concurrency 3 -srand 822286742 `
  -pgnout matches\ponder-selfplay.pgn -debug all > matches\ponder-selfplay.log
```

**B. A fast clock, for races** (100 games): the same with `tc=1+0.01`
and `ponder-stress` in place of `ponder-selfplay`. Messages then follow
each other within milliseconds, so a `ponderhit` can arrive before the
ponder search has started properly, or just after it has ended.

**What passes:**

1. Every game in the PGN is complete, read as for the release check
   above: no "loses on time", "makes an illegal move", "disconnects" or
   "connection stalls", and no game missing from the count.
2. In the log, Cute Chess sends `setoption name Ponder value true` (it
   does so when the engine declares `Ponder` and pondering is on; if it
   does not, add `option.Ponder=true` to `-each` and say so with the
   result), and both `go ponder` and `ponderhit` appear: the engines
   really pondered, and some guesses were right.
3. Vyvræl never writes `unknown command` (other than for `debug on`)
   or `ponderhit: no ponder search` in the log: every `ponderhit`
   reached a ponder search.

**What to record**, under a dated heading here: the commit and build,
the machine, the games and how each ended (as in the release check's
tables), and from the log the number of `go ponder` commands, of
`ponderhit` (guesses that were right) and the share of `bestmove` lines
that name a reply. In PowerShell, for example,
`(Select-String -Path matches\ponder-selfplay.log -Pattern ': ponderhit' -SimpleMatch).Count`.

**Result for `task/pondering`**, run on 2026-12-01 on the Windows
workstation (three games at a time) with cutechess-cli 1.5.1, on the
merge `6826e4b` (pondering with the KI-16 fix from `main`), Hash 64:

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --- | --- | --- | --- | --- |
| Self-play at 10+0.1, both pondering | 100 | 27 | 30 | 43 | 0 |
| Self-play at 1+0.01, both pondering | 100 | 32 | 28 | 40 | 0 |

| Run | `go ponder` | `ponderhit` (hits) | `stop` after `go ponder` (misses) | Plain `go` | `bestmove` lines | Naming a reply | Stray `ponderhit` | Other unknown commands |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 10+0.1 | 11,029 | 7,605 (69.0%) | 3,424 | 4,911 | 15,940 | 13,762 (86.3%) | 0 | 0 |
| 1+0.01 | 9,977 | 6,925 (69.4%) | 3,052 | 4,588 | 14,565 | 12,388 (85.1%) | 0 | 0 |

Both pass. Cute Chess sent `setoption name Ponder value true` to every
engine it started (200 in each run). Every `go` got exactly one
`bestmove`, and every miss was a `stop`: hits and misses add up to the
`go ponder` count. The only unknown command was `debug on` (200 in
each run, from `-debug all`). Nothing was weakened or varied in these runs,
so the `bestmove` lines naming no reply are those whose line was one
move long (why so many are has not been looked into). The games and logs were
not kept in the repository.

**Result for 0.3.0**, run by the maintainer on 2026-12-02 (11:55 to
12:12 local time) on the Windows workstation, three games at a time,
with the same commands and the build of the release check above
(`vyvrael-0.3.0-avx2-7233d62.exe`), Hash 64:

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --- | --- | --- | --- | --- |
| Self-play at 10+0.1, both pondering | 100 | 18 | 35 | 47 | 0 |
| Self-play at 1+0.01, both pondering | 100 | 35 | 29 | 36 | 0 |

| Run | `go ponder` | `ponderhit` (hits) | `stop` after `go ponder` (misses) | Plain `go` | `bestmove` lines | Naming a reply | Stray `ponderhit` | Other unknown commands |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 10+0.1 | 10,719 | 7,429 (69.3%) | 3,290 | 4,757 | 15,476 | 13,357 (86.3%) | 0 | 0 |
| 1+0.01 | 9,186 | 6,451 (70.2%) | 2,735 | 4,116 | 13,302 | 11,369 (85.5%) | 0 | 0 |

Both pass, as on `6826e4b`: `setoption name Ponder value true` 200 times
in each run, every `go` answered by one `bestmove`, hits and misses
adding up to the `go ponder` count, and `debug on` the only unknown
command. This build includes the fix that names no reply while
`Variety` applies (`f6419f1`), which these runs, with nothing weakened
or varied, do not exercise. SHA-256 of the PGNs (not committed): 10+0.1
`eed55809d69463cc9d5112561386e23d5a10e108f40d5b1e2bb9138be7829b27`,
1+0.01 `81e5e8d7a135ac3e09450d7ee2b60ec223228d1a5fd0a2e0cd31dbef0d154c19`.

**Result for 0.4.0**, run by the maintainer on 2026-12-05 (17:45 to
18:03 local time) on the Windows workstation, three games at a time,
with the same commands and the build of the release check above
(`vyvrael-0.4.0-avx2-36d5e1e.exe`), Hash 64, the network on (the
default):

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --- | --- | --- | --- | --- |
| Self-play at 10+0.1, both pondering | 100 | 7 | 40 | 53 | 0 |
| Self-play at 1+0.01, both pondering | 100 | 12 | 26 | 62 | 0 |

| Run | `go ponder` | `ponderhit` (hits) | `stop` after `go ponder` (misses) | Plain `go` | `bestmove` lines | Naming a reply | Stray `ponderhit` | Other unknown commands |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 10+0.1 | 10,878 | 7,525 (69.2%) | 3,353 | 4,665 | 15,543 | 13,610 (87.6%) | 0 | 0 |
| 1+0.01 | 9,826 | 6,805 (69.3%) | 3,021 | 4,254 | 14,080 | 12,264 (87.1%) | 0 | 0 |

Both pass, as for 0.3.0: `setoption name Ponder value true` 200 times
in each run, every `go` answered by one `bestmove` (counted for each of
the six engine processes), hits and misses adding up to the `go ponder`
count, no `ponderhit: no ponder search`, and `debug on` the only unknown
command. The share of right guesses is the same as with the hand-crafted
evaluation (69.2% and 69.3% against 69.3% and 70.2%). SHA-256 of the
PGNs (not committed): 10+0.1
`a9e70f29c1dded9b514c5ee8e52d0971a43b59d73db8e4493099419b825c17a9`,
1+0.01 `66fc762d119d5437f1c7ced13762e9bfb7d5038dea07c803977b324266917c4a`.

**Result for 0.5.0**, run by the maintainer on 2026-12-23 (13:17 to
13:36 local time) on the Windows workstation, three games at a time,
with the same commands and the build of the release check above
(`vyvrael-0.5.0-avx2-8ad52ed.exe`), Hash 64. The third run is new: run B
again with `option.SyzygyPath` naming the tables of 3 to 5 pieces on both
sides, since pondering and tablebases had not met in real games.

| Run | Games | Mate | Draw by rule | Adjudicated | Illegal moves, crashes, stalls, time losses |
| --- | --- | --- | --- | --- | --- |
| Self-play at 10+0.1, both pondering | 100 | 4 | 38 | 58 | 0 |
| Self-play at 1+0.01, both pondering | 100 | 8 | 32 | 60 | 0 |
| Self-play at 1+0.01, both pondering, with tablebases | 100 | 12 | 37 | 51 | 0 |

| Run | `go ponder` | `ponderhit` (hits) | `stop` after `go ponder` (misses) | Plain `go` | `bestmove` lines | Naming a reply | Stray `ponderhit` | Other unknown commands |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 10+0.1 | 10,801 | 7,530 (69.7%) | 3,271 | 4,571 | 15,372 | 13,466 (87.6%) | 0 | 0 |
| 1+0.01 | 9,953 | 6,957 (69.9%) | 2,996 | 4,259 | 14,212 | 12,359 (87.0%) | 0 | 0 |
| 1+0.01, tablebases | 10,111 | 6,925 (68.5%) | 3,186 | 4,515 | 14,626 | 12,691 (86.8%) | 0 | 0 |

All pass, as for 0.4.0: `setoption name Ponder value true` 200 times in
each run, every `go` answered by one `bestmove` (counted for each of the
six engine processes), hits and misses adding up to the `go ponder`
count, and `debug on` the only unknown command. In the third run each of
the six processes opened all 290 files, and 35,336 `info` lines gave a
`tbhits` above 0. SHA-256 of the PGNs (not committed): 10+0.1
`23756164c38476891247914ebbb5fbae188186f5f9327869fff11526a8439c39`,
1+0.01 `afdb35113f47981ad7b1cbe06d124ce95d26e26cc0e8ca15568bdcd64bc982c7`,
with tablebases
`9621c3d3bbe3f6ff8cf1b38f0ecc734cb258c4a8f4e276100aba1e0ba35c17ff`.

## Strength matches, SPRT and ratings

Search, evaluation and network changes are accepted only when a sequential
probability ratio test (SPRT) against the previous version shows a gain.
The result (bounds, games, LLR, outcome) is recorded in
[`testing/sprt-history.md`](testing/sprt-history.md) by
`scripts/record_sprt.py` and quoted in the commit message of the change
(see "Recording an SPRT result"). That is why search is split (see
"Decisions for milestones 4 to 6" in [ROADMAP.md](ROADMAP.md)): the search
core is checked by correctness tests and fixed-depth node counts, and each
search heuristic of milestone 7 gets its own SPRT.

**The first net passed this way** (vyvrael-40, milestone 9; its manifest
is `docs/nets/vyvrael-40.manifest.txt`). The maintainer ran the test on
the Windows workstation on 2026-12-05 local time: the test build
`vyvrael-dev-6a0a6ae-avx2.exe` with `EvalFile` naming the net and
`UseNNUE=true`, against the 0.3.0 release build
`vyvrael-0.3.0-avx2-466ea76.exe`, which plays with the hand-crafted
evaluation; Hash 64, 6 games at once, a cap of 10,000 rounds (20,000
games). SPRT [0, 10], alpha 0.05, beta 0.05, 10+0.1: 69 - 1 - 4 in 74
games, Elo 549.7 +/- 257.1, LLR 2.96 (-2.94, 2.94): H1 accepted. Run
`63e0b41589cb` in
[`testing/sprt-history.md`](testing/sprt-history.md), where the row is
dated 2026-12-04 because the recorder takes the run's start in UTC. The
Elo figure is a rough estimate with its margin, not the size of the
gain, and 74 games against one opponent are not a rating: at that point
the engine with the network had not been measured on the ladder (it was
for 0.4.0, see [testing/results-0.4.0.md](testing/results-0.4.0.md)),
and the figures measured for 0.3.0 apply to 0.3.0 only. With that result the net was
compiled into the engine and `UseNNUE` went on by default (see "What
every match uses, and why" for what that means for a match). GPU
training is not bit-for-bit reproducible, so the net is identified by
the checksums in its manifest; a test holds the embedded file to its
length and its payload's checksum.

Four scripts do the work. The two for each system behave alike; only the
spelling of the options differs (`--rounds` in bash, `-Rounds` in
PowerShell), and PowerShell takes several opponents or options as one
comma- or semicolon-separated list where bash repeats the flag (see
"Pitfalls").

| Task | Linux | Windows |
| --- | --- | --- |
| Run a match | `scripts/linux/match.sh` | `scripts/windows/match.ps1` |
| Make a rating list | `scripts/linux/rate.sh` | `scripts/windows/rate.ps1` |

They need `cutechess-cli` and Ordo, which are separate programs (see
"Installing the external tools"). In gauntlet and round-robin mode `match.sh` also needs
`python3` (or the program named in `VYVRAEL_PYTHON`) to read the engine list.
Each script reads the tool's own help before using it and stops with a clear
message if the tool, or an option it needs, is missing. `--help` (`-Help`)
prints every option. **Start every run with `--dry-run` (`-DryRun`)**: it
prints the exact command and runs nothing.

**Status:** the scripts are covered by offline tests with stand-in tools.
On the Windows workstation `match.ps1` and `rate.ps1` have been run for
real in every mode (see "Smoke test of the scripts", 2026-11-22), and
`match.ps1` played the KI-8 gauntlet, the `UCI_Elo` calibration and the
soak test. The maintainer has also run the bash scripts on the
Linux machine (2026-11-21): a dry run, a real gauntlet with `match.sh` and
a rating with `rate.sh` all completed, after a fault in `match.sh`'s name
check that the first attempt met was fixed.

### Settings that differ between machines

Paths and machine sizes are not in the repository. Copy
`scripts/local.env.example` to `scripts/local.env` (git-ignored) and set
what applies: where `cutechess-cli` and Ordo are if not on `PATH`, the
opening file (`install_tools.py --openings` fetches it and prints the
line), the engine list, the output folder, the number of games at
once, whether to run at low priority, and the physical core count where
the scripts cannot detect it (`PHYSICAL_CORES`). Each setting can also be an
environment variable with the prefix `VYVRAEL_`, and most an argument. The
order is argument, environment, local file, built-in default. Set
`VYVRAEL_LOCAL_ENV` to read another file in place of `scripts/local.env`.

Games at once (`CONCURRENCY`) defaults to the physical cores minus two (at
least one) and may never exceed the physical cores: engines sharing a core
steal each other's time and lose games on the clock. On the maintainer's
machines it is 6 on the Windows workstation and 3, at low priority, on the
Linux machine.

**A fixed node count instead of a clock** (`-Nodes N` in `match.ps1`,
`--nodes N` in `match.sh`; `sprt` and `h2h` only, where both engines are
Vyvræl builds): every move is searched to about N nodes (`go nodes N`,
cutechess-cli's `tc=inf nodes=N`) and no clock runs, so a game cannot be
lost on time and engines that share a core only take longer. With it
`-Concurrency` may go up to the logical processors instead of the
physical cores (`LOGICAL_PROCESSORS` gives the count where the scripts
cannot detect it). It cannot be combined with `-Tc`. With one thread,
`-Deterministic` and a fixed `-Seed`, every game of such a run can be
played again move for move. What it measures is what the search finds
with those nodes, not how fast it finds them, so a change's cost in speed
is checked separately (the bench). The run notes say `limit:      N nodes
a move, no clock` and count the logical processors, and
`record_sprt.py` writes "N nodes" for the time control. It was added for
the small search items after task 2 (see
[proposals/small-search-items.md](proposals/small-search-items.md)).

### The four kinds of match

Build names are plain ASCII, for example `Vyvrael 0.1.0-a1` or
`Vyvrael dev-1a2b3c4`. A round is two games: one opening, each side once.

**SPRT**, to decide whether a change is a gain:

```sh
scripts/linux/match.sh sprt \
  --test target/release/vyvrael --test-name "Vyvrael dev-1a2b3c4" \
  --base ../builds/vyvrael-0.1.0-a1 --base-name "Vyvrael 0.1.0-a1" \
  --elo0 0 --elo1 5 --alpha 0.05 --beta 0.05 --rounds 5000 --dry-run
```

The bounds, `alpha`, `beta` and the round cap are required; the scripts
have no default for them, so a test's terms are always written down. Bounds
to start from:

| Purpose | `elo0` | `elo1` | Use it when |
| --- | --- | --- | --- |
| A gain | 0 | 5 | A new heuristic or evaluation term: accept only if it is better. |
| No loss | -5 | 0 | A simplification or refactoring that should play the same. |
| A large gain, quickly | 0 | 10 | Early on, when changes are worth tens of Elo and games are scarce. |

`alpha` and `beta` of 0.05 each allow a 5% chance of accepting a change
that is not a gain and a 5% chance of rejecting one that is. The script
ends by naming the outcome: **H1 accepted** (keep the change), **H0
accepted** (reject it), or **undecided** when the round cap came first,
which is not an acceptance. The LLR runs from the lower to the upper bound
(about -2.94 to 2.94 with those values); the test stops when it crosses
one.

**Gauntlet**, to measure a build against the ladder:

```sh
scripts/linux/match.sh gauntlet \
  --test target/release/vyvrael --test-name "Vyvrael 0.1.0-a1" \
  --opponent "Stockfish 19-1320" --opponent "Vice 1.1" \
  --opponent "Rustic Alpha 3.0.6" --rounds 20 --dry-run
```

Opponents are named exactly as in the engine list (`ENGINES_JSON`, in Cute
Chess's `engines.json` format), which carries each one's file and options,
`UCI_LimitStrength` and `UCI_Elo` for the limited entries included. In
PowerShell: `-Opponent "Stockfish 19-1320","Vice 1.1"`.

**Head-to-head**, a fixed number of rounds between two builds: as `sprt`
without the four SPRT options, with the mode `h2h`.

**Round robin**, for a ladder baseline: every engine against every other.

```sh
scripts/linux/match.sh roundrobin \
  --build "Vyvrael 0.1.0=../builds/vyvrael-0.1.0" \
  --build "Vyvrael 0.2.0=../builds/vyvrael-0.2.0" \
  --rounds 2 --seed 20261201 --deterministic --label baseline3 --dry-run
```

```powershell
scripts\windows\match.ps1 roundrobin `
  -Build "Vyvrael 0.1.0=C:\builds\vyvrael-0.1.0.exe","Vyvrael 0.2.0=C:\builds\vyvrael-0.2.0.exe" `
  -Rounds 2 -Seed 20261201 -Deterministic -Label baseline3 -DryRun
```

With no `--opponent` (`-Opponent`), every engine in the engine list plays,
in the list's order; with it, only those named. `--build NAME=PATH`
(`-Build`, repeatable) adds a Vyvræl build by its path, with the same
settings a test build gets (one thread, and `Seed` and `Variety` fixed by
`--deterministic`); builds play first in the command. Names must be
unique, and at least two engines must play. The settings are those of
every match (below), which are Ladder Baseline 2's: `--rounds 2` gives
each engine two games against every other engine in each of two rounds,
116 games each with 30 engines, as in Baseline 2. The files are named
`<date>-roundrobin[-label]`, and the run notes list every engine with its
SHA-256, with a copy of the engine list beside them. `--test`,
`--test-name`, `--base`, `--base-name`, `--test-option`, `--base-option`
and the SPRT options belong to the other modes and are refused here, as
`--build` is refused there. Rate the PGN with `rate.sh` / `rate.ps1` and
the baseline's Ordo command (anchor Stockfish 19).

Ladder Baseline 3 was run this way on 2026-11-28, on Windows (see
[`testing/ladder-Baseline-3.md`](testing/ladder-Baseline-3.md)): the
installer's engine list, which leaves out Arasan 26.1-1800 and adds
Baseline 3's new engines, plus `-Build` for 0.1.0-alpha.1,
0.1.0-alpha.2, 0.1.0 and 0.2.0, `-Rounds 2` and `-Seed 20261128`. On Windows every engine of the list installs; on
Linux Orion 1.1, Ethereal 12.75 and Nostradamus 0.4 do not, so a Linux run
would not be the same baseline.

### What every match uses, and why

| Setting | Value | Why |
| --- | --- | --- |
| Time control | 10+0.1 | As Ladder Baselines 1 and 2; short enough for thousands of games. |
| Hash, threads | 64 MB, 1 | As the baselines; one thread keeps results reproducible in kind. |
| Pondering | off | Engines must not use each other's time. |
| Openings | `UHO_Lichess_4852_v1.epd`, random order | Unbalanced human openings reduce draws between unequal engines. |
| Games per opening | 2, colours swapped | Neither side gets the better half of an opening. |
| Resign | 3 moves at 700 centipawns, both engines agreeing | Ends decided games early. |
| Draw | from move 34, 10 moves within 20 centipawns | Ends dead games early. |
| `-recover` | on | One crashed engine does not end a long run. |

`--tc` and `--hash` can change the first two. The opening file is the one
given with the match script's `--openings PATH` (or `OPENINGS`; the
table's is the one the ladder used, which `install_tools.py --openings`
fetches, see "The opening file" above), and its
order is random unless `--seed` fixes it. A build's own UCI options come
from `--test-option` and `--base-option` (an opponent's from the engine
list). The rest is fixed in the scripts. **Keep everything the same between two runs you mean to compare**,
on the same machine with the same number of games at once: results from
different machines or settings are not comparable.

**The evaluation is the build's default.** Since the first net passed
its SPRT (2026-12-05) the network is compiled into the engine and
`UseNNUE` is on by default, so a build from then on plays its matches
with the network, with nothing to set. To measure the hand-crafted
evaluation give the build `--test-option UseNNUE=false` (`-TestOption
UseNNUE=false`; `--base-option` / `-BaseOption` for the base build), and
to measure another net `EvalFile=PATH`. The notes list each build's
options, so a run says which evaluation played.

Each run leaves three files in the output folder (`matches/`, git-ignored),
named `<date>-<mode>-<build>`: the `.pgn`, a `.log` of the progress, and
`.notes.txt` with the exact command, each engine's name, file and SHA-256, the
`cutechess-cli` version, the start and end times and the outcome. The notes
also give the repository the script ran from (its commit, and whether the
working tree was clean or dirty, read with `git --no-optional-locks`, which
writes nothing in the repository, before the run writes any file; set
`VYVRAEL_GIT` to use another `git`), and at the end the number of games in the
PGN and the PGN's SHA-256. `VYVRAEL_MATCH_DATE` replaces the date in the file
names. A gauntlet or a round robin also leaves a fourth file, `.engines.json`: a copy of the
engine list it read, since that list carries the opponents' options and may
change later. Keep the notes (and that copy) with any result you record. A
script refuses to add games to a PGN that already exists; use `--label` for a
second run on one day.

### Rating lists with Ordo

```sh
scripts/linux/rate.sh matches/2026-11-21-gauntlet-Vyvrael-0.1.0-a1.pgn
```

writes `...-ratings.txt` and `...-ratings.csv` beside the PGN, with the
baseline's settings: the anchor "Stockfish 19" fixed at 0, the white
advantage estimated from the games, and 500 simulations for the error
bars. Several PGN files may be given. The anchor must have played in the
games; for a gauntlet without Stockfish 19 give another, for example
`--anchor "Vice 1.1" --anchor-rating -1597.1` to place it where the
reference ladder, Ladder Baseline 4, has it.

### Reading an SPRT result

While an SPRT runs, `cutechess-cli` prints every ten games, and at the
end, lines like these (the match script keeps them in the `.log`):

```text
Score of Vyvrael dev-1a2b3c4 vs Vyvrael 0.1.0-a2: 412 - 371 - 217  [0.521] 1000
Elo difference: 14.3 +/- 19.0, LOS: 92.9 %, DrawRatio: 21.7 %
SPRT: llr 1.83 (62.3%), lbound -2.94, ubound 2.94
```

- **`Score of A vs B: W - L - D [p] N`**: A's wins, losses and draws against
  B, A's score as a fraction (0.521 is 52.1%) and the games played.
- **`Elo difference: x +/- y`**: the difference that score implies, with a
  95% margin. It is a running estimate, not the test's answer: early on
  the margin is wide, and an SPRT does not stop when the margin excludes 0.
  `LOS` is the likelihood that A is stronger at all; `DrawRatio` the share
  of draws.
- **`SPRT: llr L (P%), lbound a, ubound b`** is the test itself. LLR, the
  log-likelihood ratio, weighs the evidence for H1 (the change gains at
  least `elo1`) against H0 (it gains no more than `elo0`). It drifts up
  when A does well, down when it does not, and the percentage says how far
  it is towards the bound it is heading for. The bounds come from `alpha`
  and `beta`: with 0.05 each, about ±2.94.
- **The test ends when the LLR crosses a bound**, and the last `SPRT:` line
  says which: `- H1 was accepted` (keep the change) or `- H0 was accepted`
  (reject it). The script repeats it as "SPRT outcome". If the round cap
  comes first the result is **undecided**: not an acceptance, whatever the
  Elo line says.
- **What an accepted H1 means:** with the chosen error rates, the change
  is better by at least `elo0`, against this opponent, at this time
  control, on this machine. It does not give the size of the gain: the Elo
  line at the end is a rough estimate of that, with its margin.
- Record the result as the next section says: a row in the history file,
  and its one-line summary in the commit message of the change
  (AGENTS.md).

### A queue of SPRTs

`scripts/sprt_queue.py` runs several SPRTs one after another from one
command, on Windows with `match.ps1` and on Linux with `match.sh`. The
tests are written down in a JSON file, for example `matches/m11.json`
(`matches/` is ignored by git):

```json
{
  "defaults": {"elo0": 0, "elo1": 5, "alpha": 0.05, "beta": 0.05,
               "rounds": 15000, "nodes": 100000, "concurrency": 14,
               "openings": "C:/path/to/UHO_Lichess_4852_v1.epd"},
  "tests": [
    {"label": "m11-lmp",
     "test": "../target/builds/vyvrael-dev-2222222-avx2.exe",
     "test-name": "Vyvrael dev-2222222",
     "base": "../target/builds/vyvrael-dev-1111111-avx2.exe",
     "base-name": "Vyvrael dev-1111111"}
  ]
}
```

```powershell
python scripts/sprt_queue.py matches/m11.json --dry-run
python scripts/sprt_queue.py matches/m11.json
python scripts/sprt_queue.py matches/m11.json --stop
```

(`python3` on Linux.) `--dry-run` checks every test that has no result and
prints its command. Without an option the queue plays. `--stop`, given in a
second terminal, ends it after the test in progress; `--status` shows the
results so far.

- **The names are those of `match.sh`'s options** without the dashes:
  `tc`, `nodes`, `hash`, `concurrency`, `openings`, `seed`, `out-dir`,
  `deterministic`, `low-priority`, and the lists `test-option` and
  `base-option`. `defaults` holds for every test; a test's own value comes
  first. The bounds, `alpha`, `beta` and `rounds` have no built-in value
  here either, and `openings` must be named, not left to `local.env`.
  Every test needs a `label` of its own, which also goes into its file
  names. Relative paths start at the folder of the JSON file; an `EvalFile`
  among the options needs its full path.
- **It goes on only after H1.** The next build usually contains the change
  the last test was about, so H0 and undecided both stop the queue, also
  when it is started again. Take the test out of the list and rebuild what
  was built on it. Put tests that do not depend on each other into lists of
  their own.
- **All tests are checked before the first game,** so that a mistake in the
  last one does not show up in the middle of the night.
- **Results are kept** in `m11.results.json` beside the list, so starting
  the queue again goes on where it stopped. A result belongs to the two
  builds, the opening file and any `EvalFile` network (each by SHA-256) and
  to the settings it was played with; if they changed, the queue refuses to
  go on, and a test during which one of the files changed gets no result.
  Tablebase files behind a `SyzygyPath` are not checked. Only the number of
  games at once, the priority and the output folder may change.
- **Ctrl+C ends the match too,** and an SPRT cannot be continued, so its
  games are lost. The next start plays that test afresh, as `m11-lmp-try2`;
  the old files stay where they are. Use `--stop` where it can wait.
- **If the queue's own process was killed** (Task Manager, `kill`), the match
  may still be playing. Check that no `cutechess-cli` is running before
  starting the queue again.
- The program's status is 0 when every test is accepted or it stopped as
  asked, 1 when a test was not accepted, 2 for a mistake or a failed match,
  and 130 after Ctrl+C.
- Nothing is recorded: do that for each run as the next section says. The
  path of its notes is in the results file.

### Tuning the search's numbers

`vyvrael-data tune` moves the seventeen numbers of `src/search/tune.rs` by
playing the engine against itself (how: [ARCHITECTURE.md](ARCHITECTURE.md),
"Data tooling"). It needs a build of its own:

```sh
cargo build --release -p vyvrael-data --features tune --target-dir target/tune
target/tune/release/vyvrael-data tune --out matches/FILE.txt --threads N --dry-run
```

- Start with `--dry-run`: it prints the settings and plays nothing.
- A run has `--pairs` pairs of games (30,000) at `--nodes` nodes a move
  (50,000). The number of pairs is part of the schedule: it cannot be changed
  afterwards.
- It can be stopped at any moment (Ctrl+C) and carried on with `--resume` and
  the same settings, by the same build. At most the games being played are
  lost.
- Every 100 pairs it prints how far it is, the time left and the numbers. The
  numbers wander: one pair says next to nothing. Only the end counts.
- The time: 14 threads on the Windows workstation played about 215 games a
  minute at 25,000 nodes (2026-12-25, a trial of 287 pairs). The first full
  run, at 50,000 nodes, took 8 hours and 9 minutes.
- **The result is a proposal.** The numbers of the final manifest, rounded,
  become the constants in one commit, only after the SPRT and the scaling
  test below. The manifest's text goes with the record: the first run is
  [`testing/tune-1.md`](testing/tune-1.md).

### Testing a search change (milestone 11)

Decided by the maintainer on 2026-12-23 for the items of milestone 11:

1. **For a gain:** SPRT at 100,000 nodes a move, `Hash` 64, bounds [0, 5],
   `alpha` and `beta` 0.05, at most 15,000 rounds (30,000 games), against
   the commit before it. Undecided counts as dropped.
2. **For its cost:** a fixed node count hides what a change costs in time,
   so the bench's speed is compared with the build before it. A change that
   loses more speed than it saves in nodes is brought to the maintainer.
3. **For scaling:** a change that works by depth (extensions, reductions,
   and what moves their margins) may help a shallow search and hurt a deep
   one. After test 1 it is played again at 1,000,000 nodes a move, bounds
   [-5, 0], `alpha` and `beta` 0.05, at most 5,000 rounds (10,000 games).
   Only H1 keeps it. The first test showed the gain; this one shows that a
   search ten times as large does not lose it.
4. **The whole milestone** is confirmed against the last release at
   10+0.1, where time counts. It passed on 2026-12-26 (H1 in 273 games, run
   `6ae26632729b` in [sprt-history.md](testing/sprt-history.md)).

Tests 1 and 3 have no clock, so the computer can be used while they run:
they take longer and the result is the same.

### Recording an SPRT result

```sh
python3 scripts/record_sprt.py <run>.notes.txt --change "MVV-LVA in the main search" --dry-run
```

(`python` on Windows.) The script reads the run's notes and the log beside
them and appends one row to
[`testing/sprt-history.md`](testing/sprt-history.md): the date, the change
in your words, the two builds with the start of their SHA-256 and any
options they were given, the bounds, `alpha` and `beta`, the time control,
hash size, games at once and round cap, the last score and Elo line, the
final LLR with its bounds, the outcome, and the start of the PGN's SHA-256,
which identifies the run. It then prints the row and a one-line summary to
paste into the commit message. So a result is written down the same way
every time, from the files, and never retyped.

- `--dry-run` shows the row and writes nothing. `--log FILE` names the
  log if it is not beside the notes; `--file FILE` another history file.
- **A run is recorded once:** a second call for the same run (the same
  PGN) changes nothing and says so.
- **Every outcome is recorded,** not only the passes: H0 accepted and
  undecided get their rows too. An undecided run is written as
  `undecided` and the script says that it is not an acceptance.
- **What is not a finished SPRT is refused,** with status 2 and nothing
  written: another kind of match, a run that was interrupted or failed, a
  log without a score or an SPRT line, notes and a log that disagree
  about the outcome.
- The games and the score are those of the last line `cutechess-cli`
  printed. With several games at once a few more may be in the PGN, since
  games still running when the test stopped are finished and saved.
- Nothing of the notes' paths goes into the row. The row says nothing
  about the machine: the history file states that its rows are from the
  Windows workstation.
- The script never creates or repairs the history file: the file must
  hold the table's heading and end with the table.

### Reading Ordo's output

`rate.sh` and `rate.ps1` write Ordo's table as text and as CSV; the
ladders' files under `docs/testing/` are examples:

```text
   # PLAYER                :   RATING  ERROR  POINTS  PLAYED   (%)
   1 Stockfish 19          :      0.0   ----   111.5     116    96
  13 Stockfish 19-2400     :  -1280.3  236.2    64.0     116    55
White advantage = 4.03 +/- 3.16
Draw rate (equal opponents) = 50.00 % +/- 0.00
```

- **`RATING`** is relative to the anchor (`-A`), whose rating is fixed
  (`-a`, 0 by default): Stockfish 19 is 0 and everything weaker is negative.
  The anchor has no error (`----`) because it is fixed, not measured.
- **`ERROR`** is the margin, from Ordo's simulations (`-s 500`): roughly the
  95% range either side of the rating. It changes a little between runs of
  Ordo; the ratings do not. Two engines whose ranges overlap are not
  separated.
- **`POINTS`, `PLAYED` and `(%)`** are the raw results: a win is one point,
  a draw half.
- **`White advantage`** is estimated from the games (`-W`), so that the
  colours do not bias the ratings. The **`Draw rate (equal opponents)`**
  line shows 50% when Ordo did not estimate it; it is not a measurement.
- **The order is the result.** The scripts print it again on its own.
- **The distances are not.** When one engine wins nearly every game the
  scale stretches: Ladder Baseline 2 spans about 2,500 points, and Ladder
  Baseline 1 about 3,000, between engines that are not that far apart.
- **Ratings belong to one Ordo run.** They exist only relative to the other
  players and games of that run: a rating from one list cannot be put next
  to a rating from another, unless both runs share the anchor and enough of
  the same games. That is why a Vyvræl build is rated **together with
  the reference ladder's games** in one run (Baseline 4's from
  2026-12-08 on, Baseline 3's from 0.2.0 to 0.4.0, Baseline 2's before).
- **Ratings are not CCRL, FIDE or Lichess ratings**, and a nominal
  `UCI_Elo` in an engine's name is a label, not its strength.

### What a sound Elo comparison needs

Two builds, or a build and a ladder, can only be compared when everything
but the engine is the same:

- **The same machine**, and the same number of games at once. A faster
  machine searches deeper at the same time control, and that changes the
  result.
- **The same settings:** time control, hash, threads, `Move Overhead`, the
  opening file and its order, adjudication. The scripts fix threads and
  adjudication; the time control, hash, opening file and any option given
  with `--test-option` or `--base-option` (`Move Overhead` among them)
  come from the command, so keep them as the ladder's games had them (see
  "What every match uses"). Games played with other settings (Ladder Baseline 1's own `Move
  Overhead`, for example) are not merged into one rating.
- **The same opponents**, or enough games against shared ones: a build that
  only met weak engines and one that only met strong ones cannot be
  ranked against each other.
- **Enough games.** The margin shrinks with the square root of the games.
  For evenly matched engines the 95% margin is about ±140 Elo at 20
  games, ±90 at 50, ±45 at 200 and ±23 at 800 (20 games of self-play gave
  ±143.7 in `cutechess-cli`); when the results are lopsided it is far
  wider, which is why Ladder Baseline 3's ratings carry ±170 to ±260 after
  172 games each (Baseline 2's ±180 to ±290 after 116). A difference smaller
  than the margins is no difference. For deciding a change, use an SPRT,
  which runs as long as the evidence needs.
- **Full-strength builds with `Variety` 0**, unless the point is to measure
  a limited setting. With `UCI_LimitStrength`, a fixed `Seed` makes the run
  repeatable.
- **A quiet machine.** Other work steals time from the engines and shows up
  as time losses and weaker play; run long matches on an otherwise idle
  machine.

### The scale of `UCI_Elo`

Decided by the maintainer on 2026-11-22, in this wording: `UCI_Elo`'s
numbers are ratings on the scale of the reference ladder, Ladder Baseline
2, as computed by Ordo with Stockfish 19 as the anchor, shifted by a fixed
3,500 points so that Stockfish 19 is 3,500 and every setting is a positive
number. They are not Lichess, CCRL or FIDE ratings and cannot be converted
to them. The scale is stretched by lopsided results, most visibly at the
low end: the limited engines of the ladder rate far below the numbers in
their names (Stockfish 19-1320 is about 1,530 on this scale). A setting of
1,200 means about as strong as an engine rated 1,200 on this ladder, not a
1,200 player.

In practice: a Vyvræl build at a given `UCI_Elo` is rated in one Ordo run
with Baseline 2's games, anchored at Stockfish 19 = 0 as always, and 3,500
is added to its rating. Some points of the ladder on this scale:

| Engine (Ladder Baseline 2) | Ordo rating | On the `UCI_Elo` scale |
| --- | --: | --: |
| Stockfish 19 | 0.0 | 3,500 |
| Stockfish 19-1800 | -1,493.5 | 2,007 |
| Rodent IV-2000 | -1,757.3 | 1,743 |
| Stockfish 19-1320 | -1,969.6 | 1,530 |
| CT800 1.46-1800 | -2,139.1 | 1,361 |
| CT800 1.46-1200 | -2,486.5 | 1,014 |

The settings were labels until the calibration below; since its refit
`UCI_Elo` (1110 to 1630) is on this scale.

**From 0.2.0 the scale is Ladder Baseline 3's** (the maintainer,
2026-11-28): the same definition with the reference ladder of 0.2.0,
Ordo's rating in one run with Baseline 3's games, plus 3,500. Everything
above this paragraph describes the scale of 0.1.0. The two scales differ:
the same engines rate lower on Baseline 3, by about 210 points at Rodent
IV-2000 (-1,967.0 against -1,757.3) and about 365 at Stockfish 19-1320
(-2,334.7 against -1,969.6). So a setting's number does not mean the same
play in 0.2.0 as in 0.1.0: the calibration of 0.2.0 below gives each
measured weakening its number on the new scale, and the range became 720
to 1670 (from 1110 to 1630). Some points of the ladder on the new scale,
from the Ordo run the calibration's numbers come from (Baseline 3's games
and the calibration's):

| Engine (Ladder Baseline 3) | Ordo rating | On the `UCI_Elo` scale |
| --- | --: | --: |
| Stockfish 19 | 0.0 | 3,500 |
| Vyvrael 0.2.0 (full strength) | -1,419.7 | 2,080 |
| Stockfish 19-1800 | -1,794.6 | 1,705 |
| Rodent IV-2000 | -2,010.4 | 1,490 |
| Stockfish 19-1320 | -2,340.7 | 1,159 |
| CT800 1.46-1200 | -3,218.8 | 281 |

**From 0.4.0 the numbers are measured with the network on** (the
default since 2026-12-05; see "Calibration of `UCI_Elo` (0.4.0,
2026-12-05)"): 930 to 2020, where the same weakenings were 730 to 1690
with the hand-crafted evaluation of 0.3.0. The scale is unchanged,
Baseline 3's; the play behind each number changed. With `UseNNUE` off a
number plays well below itself (not measured for 0.4.0).

**From 2026-12-10 the scale is Ladder Baseline 4's,** the reference
ladder from 2026-12-08: the thirteen settings of 0.4.0's table were
played by the released 0.4.0 file against Baseline 4's rungs and rated
with its games (the maintainer chose all thirteen, 2026-12-08; see
"Calibration of `UCI_Elo` against Ladder Baseline 4 (2026-12-08)"). The
weakenings are 0.4.0's; their numbers are now 850 to 2030. That run was
also the check of option 3 in
[`proposals/baseline-4.md`](proposals/baseline-4.md), which passed.

**From 2026-12-27 the numbers are for the search of 0.6.0:** the same
thirteen weakenings on the same scale, now 830 to 2070 (see "Calibration
of `UCI_Elo` for 0.6.0 (2026-12-27)").

### Calibration of `UCI_Elo` (0.1.0-alpha.2, 2026-11-22)

**Replaced on 2026-11-28** by the calibration of 0.2.0 below, on Ladder
Baseline 3's scale. It is the calibration 0.1.0 was released with, on
Ladder Baseline 2's scale, and is kept as the record.

- **Build:** the 0.1.0-alpha.2 release binary (SHA-256
  `1b0d518f26fcbb876f747449422c9d32ea249db0223f3ddec319ac4297c81ad3`), then
  the same as the current build of milestone 6, with
  `UCI_LimitStrength=true` and six settings of the uncalibrated `UCI_Elo`.
  `-Deterministic` fixed `Seed` at 822286742, so each game can be replayed.
- **Games, played by the maintainer on the Windows workstation** with
  `match.ps1` from the clean commit `c16c466`, 06:49 to 07:55 UTC:
  - one gauntlet per setting, 20 rounds (40 games) against each of
    CT800 1.46-1200, Arasan 26.1-1500, CT800 1.46-1500, Nostradamus 0.4,
    Stockfish 19-1320, Stockfish 19-1500, Rodent IV-2000 and
    `Vyvrael 0.1.0-a2` at full strength (`-Seed 20261123`, the same
    openings for every setting); 320 games each;
  - five head-to-head runs of 40 games between neighbouring settings
    (`-Seed 20261124`), so that Ordo can rate the settings even if one of
    them lost every game to the ladder (none did);
  - Baseline 2's fixed settings otherwise (10+0.1, Hash 64, one thread,
    `UHO_Lichess_4852_v1.epd`). The seven ladder entries were the same as
    Baseline 2's copy of the engine list, checked entry by entry.
- **Rating:** one Ordo run (`rate.ps1`, Ordo 1.2.6, `-a 0 -A "Stockfish 19"
  -W -s 500`) over `Baseline2.pgn`, the KI-8 gauntlet (which rates
  `Vyvrael 0.1.0-a2` with 1,000 games) and the eleven calibration files,
  4,860 games in all. Ordo's table:
  [`calibration-0.1.0-alpha.2-ratings.txt`](testing/calibration-0.1.0-alpha.2-ratings.txt),
  copied unchanged.
- **Failures:** no illegal move, crash, stall or time loss by any engine.
  `cutechess-cli` ended three engine processes itself, once each for
  Vyvræl L1150, CT800 1.46-1500 and Stockfish 19-1500, between games; no
  result was affected. So the message seen once in the KI-8 gauntlet is not
  particular to Vyvræl.
- **SHA-256 of the PGNs** (not committed; kept locally with their notes):

  | File (`2026-11-22-...-cal.pgn`) | Games | SHA-256 |
  | --- | --: | --- |
  | `gauntlet-Vyvrael-0.1.0-a2-L400` | 320 | `1d33066a6a37c7a5ed741048742267f9021ae0b924a946f14867abe9efb409ac` |
  | `gauntlet-Vyvrael-0.1.0-a2-L750` | 320 | `70728859fe0a721eebf92a7e742f46c1ab53935e79ac181a32ba38b4dbb3cb2c` |
  | `gauntlet-Vyvrael-0.1.0-a2-L1050` | 320 | `d01004244e56f06d406dcac3da56f2ebd0821faea6c3bb555ac0be7072b11a77` |
  | `gauntlet-Vyvrael-0.1.0-a2-L1150` | 320 | `52485058be958bbb742ad43e05226b92011a0eace5d5de6c7014b8ece16aa526` |
  | `gauntlet-Vyvrael-0.1.0-a2-L1450` | 320 | `b5d3d2119214e93a63194cb8f8914998d4a5f54eddd37e1b5b69abc03703ddcf` |
  | `gauntlet-Vyvrael-0.1.0-a2-L1800` | 320 | `25cb3651432caa62620c97d62634cb9d79611c402df611e3cd407de912934ee1` |
  | `h2h-Vyvrael-0.1.0-a2-L400` (against L750) | 40 | `e5d298df4dfe1e64aa5090669388d3001910be7fad1f23603863c8e7ce357a32` |
  | `h2h-Vyvrael-0.1.0-a2-L750` (against L1050) | 40 | `adeca5956f7ecbcdd793fa5f0cc17a4a44194ad772af531450dc700d2e237722` |
  | `h2h-Vyvrael-0.1.0-a2-L1050` (against L1150) | 40 | `1e069780c8dc23586a75b6b6c1fad7bbf6dea77a2b6d272fea6527d05fb18820` |
  | `h2h-Vyvrael-0.1.0-a2-L1150` (against L1450) | 40 | `af42c6fe8782caade4259553b140de637e3d765a6693db74a12bc8fcdccd64f1` |
  | `h2h-Vyvrael-0.1.0-a2-L1450` (against L1800) | 40 | `b0a6f5d134ad4d1eb29fcd7f3bf429a134a23d58012ee6d723702dcbe315dcb8` |

**Result.** What each old setting really plays at, on the `UCI_Elo`
scale (Ordo rating + 3,500). The error against the anchor is about ±245
for every row; what matters for the fit is the order and the gaps, which
the head-to-head runs confirm (each higher setting won its link, 25.0 to
35.0 of 40).

| Old setting | Plies | Largest misjudgement (cp) | Ordo rating | On the scale |
| --- | --: | --: | --: | --: |
| 400 | 2 | 300 | -2,393.8 | 1,106 |
| 750 | 2 | 230 | -2,351.0 | 1,149 |
| 1050 | 2 | 171 | -2,282.7 | 1,217 |
| 1150 | 3 | 151 | -2,146.4 | 1,354 |
| 1450 | 3 | 90 | -2,095.4 | 1,405 |
| 1800 | 3 | 20 | -1,870.4 | 1,630 |
| Full strength | | | -1,660.6 | 1,839 |

Scores against the ladder, out of 40 for each opponent:

| Setting | CT800 1.46-1200 | Arasan 26.1-1500 | CT800 1.46-1500 | Nostradamus 0.4 | Stockfish 19-1320 | Stockfish 19-1500 | Rodent IV-2000 | Vyvrael 0.1.0-a2 |
| --- | --: | --: | --: | --: | --: | --: | --: | --: |
| 400 | 32.0 | 35.0 | 12.5 | 13.5 | 9.0 | 2.0 | 0.0 | 1.0 |
| 750 | 40.0 | 38.0 | 16.0 | 12.5 | 6.0 | 0.0 | 0.0 | 0.0 |
| 1050 | 39.0 | 36.0 | 20.5 | 18.5 | 8.0 | 5.0 | 0.0 | 0.0 |
| 1150 | 39.5 | 39.0 | 29.0 | 17.5 | 17.0 | 10.0 | 0.5 | 0.0 |
| 1450 | 40.0 | 39.0 | 33.0 | 23.5 | 12.0 | 10.5 | 3.5 | 1.0 |
| 1800 | 40.0 | 39.0 | 37.5 | 32.0 | 33.0 | 15.0 | 11.5 | 9.0 |

What it shows:

- **The settings span only about 525 points,** from 1,106 to 1,630. The
  misjudgement costs less than it was meant to, and the weakest setting
  still beats the two lowest rungs of the ladder (CT800 1.46-1200 and
  Arasan 26.1-1500) in most games. Ratings below about 1,100 cannot be
  played with the weakening as it is; reaching them needs a change to the
  weakening itself, which is not part of this calibration.
- **The step from two to three plies is worth about 137 points** (1,217 at
  setting 1050 to 1,354 at 1150), more than the whole span of the
  two-ply settings (111 points).
- **The misjudgement matters most when it is small:** at three plies,
  going from 90 to 20 centipawns gains 225 points; from 300 to 171 at two
  plies gains 111.
- **The ladder's lowest rungs move down** when rated with these games
  (Arasan 26.1-1500 from -2,431.3 in Baseline 2 alone to -2,712.9,
  CT800 1.46-1200 from -2,486.5 to -2,780.4), because the limited settings beat them far more
  often than Baseline 2's engines suggested. As with KI-8, compare within
  this one table.

**The first refit (`a874077`).** `search::Weakening::for_elo` mapped
`UCI_Elo` through the six measured points, their ratings rounded to tens
(1110, 1150, 1220, 1350, 1410, 1630), interpolating the misjudgement
between points of the same depth. The range became 1110 to 1630. Between
1220 and 1350 there was no measurement: the line through the last two
two-ply points was extended to 1349 (62 centipawns), so that stretch
stayed at two plies; the second refit below replaces that. The default is
1360 (three plies, 141 centipawns), exactly the weakening the old default
(1200) gave. The current table is in `docs/UCI.md`, "Limited strength".
Full-strength play is unchanged: the bench node count is the same before
and after.

**Check of the refit.** The refitted build (commit `a874077`,
`vyvrael-dev-a874077.exe`, SHA-256
`8682cac2711dc703ca9ecc19f1b9499a4b0c4a4c69be1fe5e3ef9e573ce26019`) was
played at three new settings, one in each kind of stretch, against the
same eight opponents, 40 games each (`-Seed 20261125`). The maintainer ran
it from the clean commit `7a36db0`, whose engine code is that of
`a874077`, 11:56 to 12:25 UTC. It was rated in one Ordo run with
Baseline 2, the KI-8 gauntlet and the calibration's games (5,820 games;
table:
[`calibration-check-a874077-ratings.txt`](testing/calibration-check-a874077-ratings.txt),
copied unchanged). No illegal move, crash, stall or time loss;
`cutechess-cli` ended two Vyvræl processes itself between games, with no
result affected.

| `UCI_Elo` | Stretch | Plies, misjudgement (cp) | Ordo rating | On the scale | Off target |
| --: | --- | --- | --: | --: | --: |
| 1180 | two plies, interpolated | 2, 205 | -2,348.4 | 1,152 | -28 |
| 1290 | two plies, extrapolated | 2, 112 | -2,189.2 | 1,311 | +21 |
| 1520 | three plies, interpolated | 3, 55 | -2,020.4 | 1,480 | -40 |

PGN SHA-256: E1180
`93a63e54f6777fff3e39e0d251788e552d75c7efa3cf52d9fcfaf4c20fc1d896`,
E1290 `c98c99bf7b8bbcdb3941e54c472ff6207763f3a087e29140e08042c8a85fff08`,
E1520 `eb3aaebe99d4646942d0322ec8c316413e18004ab6dfd04a3d83ec2c2c21d939`
(320 games each, not committed).

Every setting landed within 40 points of its number, in the right order,
which is about the error of 320 games. The merged run also moves the six
calibration settings 9 to 27 points down (L400 by 26, L1800 by 9; L400 at
1,080 and L1800 at 1,621 in this table), so part of each offset is the
scale shifting, not the fit. Against this table's own calibration
points, 1180 lands exactly where the interpolation puts it (1,153), and
1520 is 25 points below the midpoint of its neighbours, whose own shift
there is only 9 to 17 points.

**The extrapolated stretch was wrong, and is replaced.** Against its
measured neighbours in the same table, 1290 (two plies, 112 cp) plays
118 points above L1050 (two plies, 171 cp) and only 23 below L1150 (three
plies, 151 cp): two plies gains about 2 points for every centipawn of
misjudgement taken away. Continuing the line down to 62 cp at 1349, as the
first refit did, would most likely have made 1349 play stronger than 1350
to 1410, so a higher setting would have played weaker. This was found by
the end-of-milestone review. The second refit (below) drops the
extrapolated point.

**The second refit.** The check's 1290 setting (two plies, 112 cp) is
itself a measured weakening. Placed on the calibration's scale by its
distance from its neighbours in the check table (22.6 below L1150, 118.0
above L1050, which give 1,331 and 1,335 on the calibration's scale), it is
about 1,333, rounded to 1330. `for_elo` now maps `UCI_Elo` through seven
measured points (1110, 1150, 1220, 1330, 1350, 1410, 1630) with nothing
extrapolated. Between 1330 and 1350 the depth changes, so 1331 to 1349
play as 1330: up to 20 points weak for the number, but never stronger than
a higher setting. Range, default and full-strength play are unchanged (the
bench node count is the same). The second refit is not checked by games
of its own: every weakening it uses was measured.

### Calibration of `UCI_Elo` (0.2.0, 2026-11-28)

**Provisional:** it holds for the build measured. After queued task 2
its top setting was checked and rated 2 points from its number (see
"`UCI_Elo` checked after queued task 2" below).

Milestone 7 changed the search the weakened engine uses, and the
reference ladder is now Ladder Baseline 3, so the seven weakenings of the
table were measured again and given numbers on the new scale, 750 to
1380 (the first calibration, below). Those numbers were never released.
The same day the maintainer asked for the range to be extended upward:
full strength is about 2,080 on the scale, and nothing could be played
between 1380 and it. Six more settings, of four to six plies, were
measured (the extension, further below), and all thirteen were rated
together in one Ordo run. `UCI_Elo` takes its numbers from that run: 720
to 1670.

**The first calibration (its numbers are replaced).** Kept as the
record of what was played and how it was rated at the time.

- **Build:** the hand-built `avx2` build of 0.2.0's source that played in
  Ladder Baseline 3 (`vyvrael-0.2.0-avx2.exe`, SHA-256
  `347a54f1fde36398a9d7d35181970963bf80fa3b7cbb2268cb131686567e095c`),
  with `UCI_LimitStrength=true` and the seven settings of the table as it
  was then (1110, 1150, 1220, 1330, 1350, 1410, 1630). `-Deterministic`
  fixed `Seed` at 822286742.
- **Games, played by the maintainer on the Windows workstation** with
  `match.ps1` from the clean commit `5a5f2cd`, 11:02 to 11:57 UTC:
  - one gauntlet per setting, 20 rounds (40 games) against each of
    CT800 1.46-1200, Arasan 26.1-1500, CT800 1.46-1500, Nostradamus 0.4,
    Stockfish 19-1320, Stockfish 19-1500 and Rodent IV-2000 (`-Seed
    20261129`, the same openings for every setting); 280 games each.
    Full-strength Vyvræl is not among the opponents this time: a gauntlet
    takes its opponents from the engine list, which holds no Vyvræl
    build;
  - six head-to-head runs of 40 games between neighbouring settings
    (`-Seed 20261130`);
  - Baseline 3's fixed settings otherwise (10+0.1, Hash 64, one thread,
    `UHO_Lichess_4852_v1.epd`), and its engine list.
- **Rating at the time:** one Ordo run (`rate.ps1`, Ordo 1.2.6, `-a 0 -A
  "Stockfish 19" -W -s 500`) over Baseline 3's PGN and the thirteen
  calibration files, 5,984 games in all. Ordo's table:
  [`calibration-0.2.0-first-ratings.txt`](testing/calibration-0.2.0-first-ratings.txt),
  copied unchanged.
- **Failures:** no illegal move, crash, stall or time loss by any engine.
  `cutechess-cli` printed "Destroyed while process is still running" 21
  times over the seven gauntlets and ended one engine process by force
  (Stockfish 19-1500, in the gauntlet of setting 1330), all between
  games, with no result affected.

| Setting played | Plies, misjudgement (cp) | Gauntlet /280 | Ordo rating (first run) | On the scale (first run) | First number (replaced) |
| --: | --- | --: | --: | --: | --: |
| 1110 | 2, 300 | 90.5 | -2,751.3 | 749 | 750 |
| 1150 | 2, 230 | 115.0 | -2,592.2 | 908 | 910 |
| 1220 | 2, 171 | 125.0 | -2,550.5 | 950 | 950 |
| 1330 | 2, 112 | 147.0 | -2,481.3 | 1,019 | 1020 |
| 1350 | 3, 151 | 156.0 | -2,402.3 | 1,098 | 1100 |
| 1410 | 3, 90 | 163.5 | -2,324.1 | 1,176 | 1180 |
| 1630 | 3, 20 | 208.5 | -2,115.5 | 1,385 | 1380 |

Head to head, the weaker of two neighbouring settings scored 9.0, 16.5,
14.5, 5.5, 4.5 and 6.0 points of 40, from the lowest pair up.

**The first refit (`de208ab`, never released).** The settings came out
in the order of their numbers, 234 to 361 points below them: that is the
new scale, not a weaker engine (the low rungs of the ladder moved by as
much). Each of the seven weakenings kept its plies and its misjudgement
and took the number it was measured at, rounded to tens, so `UCI_Elo`
ran from 750 to 1380, with 1021 to 1099 playing as 1020 and a default of
1110 (three plies, 144 centipawns). Full-strength play was unchanged
(the same bench node count before and after). The extension replaced all
of these numbers before any release carried them.

What the first calibration's own figures showed, in the numbers of that
time:

- **The error against the anchor was about ±215** for every setting; the
  distances between neighbouring settings are better known than that, but
  not well. 1150 and 1220 scored 115.0 and 125.0 of 280 in their
  gauntlets and were 42 points apart in the table.
- **The head-to-heads moved the settings by up to 47 points.** Rated
  without them (the gauntlets and Baseline 3 only; Ordo's table, without
  error bars, is
  [`calibration-0.2.0-gauntlets-only-ratings.txt`](testing/calibration-0.2.0-gauntlets-only-ratings.txt)),
  the seven settings came out at 774, 909, 960, 1,066, 1,108, 1,144 and
  1,368 on the scale: in the same order, over a narrower span (594
  points against 636), with three of the six gaps between neighbours
  wider and three narrower. The head-to-head scores themselves are far
  more lopsided than those gaps suggest (5.5 of 40 between settings 80
  points apart), as games between two settings of one engine tend to
  be. The table uses both kinds of game, as the calibration of
  0.1.0-alpha.2 did.
- **The merged run was not Baseline 3's table.** Adding 1,960 games against
  the low rungs (and 240 between the settings) moved those rungs: Rodent IV-2000 was at -1,886.1 in that
  run against -1,967.0 in Baseline 3 alone, CT800 1.46-1200 at -3,187.3
  against -2,771.6.
- **SHA-256 of the PGNs** (not committed; kept locally with their notes):

  | File (`2026-11-28-...-cal.pgn`) | Games | SHA-256 |
  | --- | --: | --- |
  | `gauntlet-Vyvrael-0.2.0-E1110` | 280 | `2938a7565b9046ed867565b6038d2c4d98ecd58b6aa8bb6ce46f1bb73413bc40` |
  | `gauntlet-Vyvrael-0.2.0-E1150` | 280 | `97fad8161dc3b8223408a33bd4397f3cb8ee0af8639f6a27432c776155d39012` |
  | `gauntlet-Vyvrael-0.2.0-E1220` | 280 | `2a4f0851fad2dc1e60d0b00f6b0cb10bc6d2184da8e164ff49fecf3ae0c4b52f` |
  | `gauntlet-Vyvrael-0.2.0-E1330` | 280 | `2a265857310181ae1e2bce16290b94c19ff594a688fd168853538e3c7c8c30f4` |
  | `gauntlet-Vyvrael-0.2.0-E1350` | 280 | `2189a5a44dc6d3189e4fd7bff4000f828d0d5e70839e6f76159a7e341429a8d4` |
  | `gauntlet-Vyvrael-0.2.0-E1410` | 280 | `d529aaf0e139b2036eaeecc2dc6ee2646929713395bfe5266e003269d57a2c05` |
  | `gauntlet-Vyvrael-0.2.0-E1630` | 280 | `0db1a94b6ad45bd7fb224870f2132b508f54fa132c11d4f159cdef3c7171fe43` |
  | `h2h-Vyvrael-0.2.0-E1110` (against E1150) | 40 | `2f39f1b4c8ce464313e49ce5445a765dfebcf2bbb45feadec35da962307faab0` |
  | `h2h-Vyvrael-0.2.0-E1150` (against E1220) | 40 | `902005cd9544d6d830bf7e3f368020499883e10a66d57a95f883f01e8e779b61` |
  | `h2h-Vyvrael-0.2.0-E1220` (against E1330) | 40 | `fab4e4aedac5e60727b1f4f7a12225be93cf9e3c55477252a82b82bb613152dc` |
  | `h2h-Vyvrael-0.2.0-E1330` (against E1350) | 40 | `9eedc0abde712684dd30d66feb8160591ccf1dafa5e8a9dc43777b909cde2e76` |
  | `h2h-Vyvrael-0.2.0-E1350` (against E1410) | 40 | `b5aab832e8f1864d9402442060509aa7e98b2b47627b9d2c7caa541959a97cf3` |
  | `h2h-Vyvrael-0.2.0-E1410` (against E1630) | 40 | `23227241f3e87962677bbf38b3589fd91b446db2119fef98d6d734ded08def4a` |

**The extension: how deep it can go.** The weakened search scores every
legal move separately to the same depth, which costs far more than the
ordinary search does. One move of the weakened search was timed on the
Windows workstation, on two middlegame positions:

| Plies | Time for one move (s) |
| --: | --: |
| 3 | 0.02 to 0.03 |
| 4 | 0.03 to 0.06 |
| 5 | 0.09 to 0.14 |
| 6 | 0.22 to 0.29 |
| 7 | 0.62 to 0.65 |
| 8 | 1.3 to 1.4 |

A move at 10+0.1 gets about 0.26 s (the ordinary search reaches a median
of 12 plies in that time). So seven plies and more cannot be calibrated
at 10+0.1, and a six-ply setting falls back to a shallower pass in
positions where six plies cost more than the move's share of the time. The extension therefore stops at six plies.

**The extension: games.**

- **Build:** `vyvrael-0.2.0-cal2-avx2.exe` (SHA-256
  `0b797f82a3a327bb41d08d9f9588ba6d0079eaa5ab34e70946f9a5be1e34b1d2`), an
  `avx2` build (`-C target-cpu=x86-64-v3`) of `main` at commit `0c0bdce`
  with six candidate points added to the calibration table by a change
  that was not committed. Its bench counts 28,175 nodes, as the release's
  does: full strength is unchanged. The candidates were reached through
  temporary `UCI_Elo` labels and are named in the games by plies and
  misjudgement:

  | Name in the games | Plies | Largest misjudgement (cp) | Temporary label |
  | --- | --: | --: | --: |
  | `Vyvrael 0.2.0-D4N60` | 4 | 60 | 1400 |
  | `Vyvrael 0.2.0-D4N10` | 4 | 10 | 1450 |
  | `Vyvrael 0.2.0-D5N40` | 5 | 40 | 1500 |
  | `Vyvrael 0.2.0-D5N5` | 5 | 5 | 1550 |
  | `Vyvrael 0.2.0-D6N30` | 6 | 30 | 1600 |
  | `Vyvrael 0.2.0-D6N5` | 6 | 5 | 1650 |

  The top setting of the first calibration (three plies, 20 centipawns),
  played by the same build under `UCI_Elo` 1380, is named
  `Vyvrael 0.2.0-E1630`, the name it has in the first calibration's
  games, so that Ordo joins the old games and the new. `-Deterministic`
  fixed `Seed` at 822286742.
- **Games, played by the maintainer on the Windows workstation** with
  `match.ps1` from the clean commit `0c0bdce`, 13:14 to 14:29 UTC:
  - one gauntlet per candidate, 20 rounds (40 games) against each of
    Stockfish 19-1500, Rodent IV-2000, Blunder 4.0.0, Stockfish 19-1800,
    Rustic Alpha 3.0.6, MinimalChess 0.4.1, Vice 1.1 and Stockfish
    19-2000 (`-Seed 20261204`, the same openings for every candidate);
    320 games each. Six of the eight are higher rungs than any opponent
    of the first calibration, so gauntlet points compare within one
    calibration only;
  - six head-to-head runs of 40 games (`-Seed 20261205`) along the chain
    E1630, D4N60, D4N10, D5N40, D5N5, D6N30, D6N5;
  - Baseline 3's fixed settings otherwise, and its engine list.

  2,160 games in all.
- **Failures:** no illegal move, crash, stall or loss on time by any
  engine. `cutechess-cli` ended two engine processes by force between
  games in the gauntlet of D5N40 (Stockfish 19-2000 and
  `Vyvrael 0.2.0-D5N40`), with no result affected, and printed no
  "Destroyed while process is still running" line.
- **Depth actually reached** in the gauntlets: the four-ply settings
  always four plies; the five-ply settings five in all but 15 of 26,074
  moves; D6N30 six plies in 12,797 of 13,119 moves (97.5%) and D6N5 in
  13,493 of 13,941 (96.8%). In the rest the six-ply pass did not fit in
  the move's share of the time (those moves took 0.32 to 0.42 s, with
  most of the clock still left) and the move came from a shallower
  pass: five plies, rarely four, once three.

**The merged rating.** One Ordo run (`rate.ps1`, Ordo 1.2.6, `-a 0 -A
"Stockfish 19" -W -s 500`) over Baseline 3's PGN (3,784 games), the
thirteen files of the first calibration (2,200) and the twelve of the
extension (2,160): 8,144 games. Ordo's table:
[`calibration-0.2.0-ratings.txt`](testing/calibration-0.2.0-ratings.txt),
copied unchanged. All thirteen settings take their numbers from this one
run, each rating plus 3,500, rounded to tens:

| Setting played | Plies, misjudgement (cp) | Gauntlet points | Ordo rating | On the scale | `UCI_Elo` |
| --- | --- | --: | --: | --: | --: |
| E1110 | 2, 300 | 90.5 of 280 | -2,782.6 | 717 | 720 |
| E1150 | 2, 230 | 115.0 of 280 | -2,623.4 | 877 | 880 |
| E1220 | 2, 171 | 125.0 of 280 | -2,581.5 | 919 | 920 |
| E1330 | 2, 112 | 147.0 of 280 | -2,512.3 | 988 | 990 |
| E1350 | 3, 151 | 156.0 of 280 | -2,433.7 | 1,066 | 1070 |
| E1410 | 3, 90 | 163.5 of 280 | -2,357.7 | 1,142 | 1140 |
| E1630 | 3, 20 | 208.5 of 280 | -2,163.5 | 1,337 | 1340 |
| D4N60 | 4, 60 | 34.0 of 320 | -2,215.8 | 1,284 | 1280 |
| D4N10 | 4, 10 | 84.0 of 320 | -1,996.3 | 1,504 | 1500 |
| D5N40 | 5, 40 | 48.5 of 320 | -2,093.3 | 1,407 | 1410 |
| D5N5 | 5, 5 | 101.5 of 320 | -1,930.1 | 1,570 | 1570 |
| D6N30 | 6, 30 | 94.0 of 320 | -1,956.8 | 1,543 | 1540 |
| D6N5 | 6, 5 | 130.0 of 320 | -1,830.1 | 1,670 | 1670 |

E1220 is at 918.5 and E1630 at 1,336.5 on the scale, shown rounded. In
this run the seven earlier settings sit 31 to 48 points lower than in
the first calibration's own merged run, because adding games against
the ladder moves the scale again. That is why the unreleased numbers 750
to 1380 are replaced too, and not only added to.

Head to head in the extension, the first-named setting's points of 40:

| Pair | Points |
| --- | --: |
| E1630 against D4N60 | 20.5 |
| D4N60 against D4N10 | 7.0 |
| D4N10 against D5N40 | 20.0 |
| D5N40 against D5N5 | 14.5 |
| D5N5 against D6N30 | 22.5 |
| D6N30 against D6N5 | 11.5 |

Full strength in the same run: `Vyvrael 0.2.0` is at -1,419.7, about
2,080 on the scale.

**What it shows.** Misjudgement costs more than a ply gains. Four plies
with 60 centipawns rated below three plies with 20 (1,284 against
1,337), five plies with 40 below four with 10 (1,407 against 1,504), and
six with 30 below five with 5 (1,543 against 1,570). So the settings do
not line up by depth, and the table cannot be one list in which depth
and rating both rise.

**The table and the lookup** (`search::Weakening::for_elo`). The
thirteen points are grouped by depth, and the groups' rating ranges
overlap:

| Plies | Measured range | Ratings it plays |
| --: | --- | --- |
| 2 | 720 to 990 | 720 to 1069 |
| 3 | 1070 to 1340 | 1070 to 1279 |
| 4 | 1280 to 1500 | 1280 to 1409 |
| 5 | 1410 to 1570 | 1410 to 1539 |
| 6 | 1540 to 1670 | 1540 to 1670 |

A rating goes to the deepest group whose measured range holds it, and
its misjudgement is interpolated in a straight line between the two
measured points of that group around it, rounded towards more
misjudgement. Every weakening played is one that was measured or lies
between two measured ones of the same depth; nothing is extrapolated.

- **991 to 1069:** no group's range holds them, so they play as 990 (two
  plies, 112 centipawns): up to 79 points weak for the number, never
  stronger than a higher setting.
- **The strongest points of three, four and five plies** (1340, 1500
  and 1570) lie inside the next depth's range and are played by that
  depth: 1340 plays four plies with 47 centipawns, 1500 five plies with
  21, 1570 six plies with 25.
- **A higher rating never plays at a shallower depth,** nor at the same
  depth with more misjudgement; a test checks this over the whole range.
  At each step to a deeper group the misjudgement rises (from 112
  centipawns at 1069 to 151 at 1070, from 42 at 1279 to 60 at 1280).
- **Range and default:** `UCI_Elo` runs from 720 to 1670 (0.1.0: 1110 to
  1630; the unreleased first refit: 750 to 1380). The default is 1080
  (three plies, 143 centipawns), the round number nearest to the play of
  0.1.0's default (1360 then: three plies, 141 centipawns).
- **Full-strength play is unchanged:** the bench counts 28,175 nodes
  before and after. The change is exempt from SPRT, because
  `UCI_LimitStrength` is off by default.

**How far to trust it:**

- **The error against the anchor is about ±205** for every setting. The
  distances between settings are better known than that, but not well:
  D6N30 and D5N5 are 27 points apart in the table, and D5N5 scored 22.5
  of 40 against D6N30.
- **Gauntlets and head-to-heads do not always agree.** D4N10 scored 84.0
  of 320 against the ladder and D5N40 48.5, and the table puts them 97
  points apart, yet their head-to-head ended 20.0 to 20.0. The table
  uses both kinds of game.
- **Only the thirteen points were played.** No game checked an
  interpolated setting. That includes what 1340, 1500 and 1570 play
  now: the measured settings at those numbers were three, four and five
  plies, and the lookup gives the numbers to the next depth with an
  interpolated misjudgement.
- **The six-ply settings are measured at 10+0.1,** where they reached
  six plies in about 97% of their moves (99.6% for D6N5 after queued
  task 2, rating the same: see the check below). At slower time controls they
  always reach six plies and play a little stronger than their number;
  at faster ones they play weaker.
- **The merged run is not Baseline 3's table.** The games against the
  ladder move its rungs: Rodent IV-2000 is at -2,010.4 in this run
  against -1,967.0 in Baseline 3 alone, Stockfish 19-1320 at -2,340.7
  against -2,334.7, CT800 1.46-1200 at -3,218.8 against -2,771.6. The
  settings' numbers are from this merged run.
- **Nothing can be played between 1670 and full strength** (about
  2,080), a hole of about 410 points; it was about 700 with 1380.
  Closing it needs another mechanism for the upper levels (the ordinary
  search with a depth cap), planned as its own task after 0.2.0: known
  issue KI-14 in [ROADMAP.md](ROADMAP.md).
- **The three-ply settings at 0.2.0 are not the play of 0.1.0** at the
  same plies and misjudgement: the search under them changed in
  milestone 7.
- **SHA-256 of the extension's PGNs** (not committed; kept locally with
  their notes). The dates in the file names are local dates; the run
  crossed local midnight:

  | File (`...-cal2.pgn`) | Games | SHA-256 |
  | --- | --: | --- |
  | `2026-11-28-gauntlet-Vyvrael-0.2.0-D4N60` | 320 | `cfbe529fc39a719cce792c82fb629b5497786bedead810eadc99c23e6b1f5cdd` |
  | `2026-11-28-gauntlet-Vyvrael-0.2.0-D4N10` | 320 | `16e64ebdef2a58dd0363dfce053511510aaccdb798792443d17a55ddd18904e4` |
  | `2026-11-28-gauntlet-Vyvrael-0.2.0-D5N40` | 320 | `8db37f2aebac3b70036e121c84ec3eff49f0e01bb2254001530a02cb3413f3cc` |
  | `2026-11-28-gauntlet-Vyvrael-0.2.0-D5N5` | 320 | `3c04128ea7e168908c085881bcd478d3793deff6f19e0b1e9c659dea6ae5aaa9` |
  | `2026-11-28-gauntlet-Vyvrael-0.2.0-D6N30` | 320 | `cdf6686791dcd49f52a0c6d9a927cf396d206369ba9ffc342a4a3ae64fe6e9bd` |
  | `2026-11-29-gauntlet-Vyvrael-0.2.0-D6N5` | 320 | `2d70ee4fba310d393a910406be5fe4967624aa131df3ae1217cac53a57e51f8c` |
  | `2026-11-29-h2h-Vyvrael-0.2.0-E1630` (against D4N60) | 40 | `091f061f395331b5daf14c00fbad9ce8c579fc30c3cb992db513c468d71664e5` |
  | `2026-11-29-h2h-Vyvrael-0.2.0-D4N60` (against D4N10) | 40 | `f52bad15cf77a3c15976b8dc27210c638942a3e25a0fb8ad79f909da0239989b` |
  | `2026-11-29-h2h-Vyvrael-0.2.0-D4N10` (against D5N40) | 40 | `1974748ac169cfd550e4dad344dca309ec826992ccb1ca4d0780164c3a6672e7` |
  | `2026-11-29-h2h-Vyvrael-0.2.0-D5N40` (against D5N5) | 40 | `b82b073eaf9936c944d9c60d7f2ae20261c49dd98a5d28e7c829da827d974df5` |
  | `2026-11-29-h2h-Vyvrael-0.2.0-D5N5` (against D6N30) | 40 | `ef9fb4ef3fc0f3a3c6c89ad8b8f79bb2d9b0f90202c9dce1f9aa8ba7ec4ba681` |
  | `2026-11-29-h2h-Vyvrael-0.2.0-D6N30` (against D6N5) | 40 | `4a12ccf9939dca74f5de769cde2eca0401085b72ce2ab7a93d8465353596dea0` |

### Calibration of `UCI_Elo` (0.3.0, 2026-12-02)

The search under the weakened engine changed again between 0.2.0 and
0.3.0, so the thirteen weakenings of 0.2.0's table were measured again
before the release, in the same way and against the same opponents
(the maintainer chose to calibrate all thirteen points, as for 0.2.0).
All thirteen were rated together in one Ordo run, and `UCI_Elo` takes
its numbers from that run: 730 to 1690.

- **Build:** `vyvrael-0.3.0-cal-avx2.exe` (SHA-256
  `9813864ca19a6b1c0670e61d1fcac907cdb1812d204e7c72b88713f976414b37`),
  an `avx2` build (`-C target-cpu=x86-64-v3`) of `release/0.3.0` at
  commit `466ea76`, the source of the release build
  `vyvrael-0.3.0-avx2-466ea76.exe` (SHA-256
  `5b58a66c26626d643f3966459be97a8b6a99aae3c54ce9842727e5ff7876805b`,
  built by hand with the local GNU toolchain), with one temporary change
  that was not committed (the patch is kept outside the repository). Its
  bench counts 5,248,883 nodes, as the release build's does: full
  strength is unchanged.
- **Why the change:** in 0.2.0's lookup the strongest points of three,
  four and five plies (1340, 1500 and 1570) are played by the next
  depth, so no `UCI_Elo` reached those three measured weakenings. The
  change made `UCI_Elo` 1001, 1002 and 1003, numbers inside the gap 991
  to 1069 that otherwise plays as 990, select them. Every other point
  was reached through its own 0.2.0 number. `UCI_LimitStrength=true`,
  `Seed` 822286742, `Variety` 0, one thread:

  | Name in the games | Plies | Largest misjudgement (cp) | `UCI_Elo` used |
  | --- | --: | --: | --: |
  | `Vyvrael 0.3.0-D2N300` | 2 | 300 | 720 |
  | `Vyvrael 0.3.0-D2N230` | 2 | 230 | 880 |
  | `Vyvrael 0.3.0-D2N171` | 2 | 171 | 920 |
  | `Vyvrael 0.3.0-D2N112` | 2 | 112 | 990 |
  | `Vyvrael 0.3.0-D3N151` | 3 | 151 | 1070 |
  | `Vyvrael 0.3.0-D3N90` | 3 | 90 | 1140 |
  | `Vyvrael 0.3.0-D3N20` | 3 | 20 | 1001 (temporary) |
  | `Vyvrael 0.3.0-D4N60` | 4 | 60 | 1280 |
  | `Vyvrael 0.3.0-D4N10` | 4 | 10 | 1002 (temporary) |
  | `Vyvrael 0.3.0-D5N40` | 5 | 40 | 1410 |
  | `Vyvrael 0.3.0-D5N5` | 5 | 5 | 1003 (temporary) |
  | `Vyvrael 0.3.0-D6N30` | 6 | 30 | 1540 |
  | `Vyvrael 0.3.0-D6N5` | 6 | 5 | 1670 |

- **Games, played by the maintainer on the Windows workstation** with
  `match.ps1` from the clean commit `b438bea`, 2026-12-01 15:54 to
  18:04 UTC (the file names carry the local date, 2026-12-02), in the
  same overnight run as the strength games of
  [results-0.3.0.md](testing/results-0.3.0.md):
  - one gauntlet per two- and three-ply point, 20 rounds (40 games)
    against each of CT800 1.46-1200, Arasan 26.1-1500, CT800 1.46-1500,
    Nostradamus 0.4, Stockfish 19-1320, Stockfish 19-1500 and Rodent
    IV-2000 (`-Seed 20261129`); 280 games each;
  - one gauntlet per four- to six-ply point, 20 rounds against each of
    Stockfish 19-1500, Rodent IV-2000, Blunder 4.0.0, Stockfish 19-1800,
    Rustic Alpha 3.0.6, MinimalChess 0.4.1, Vice 1.1 and Stockfish
    19-2000 (`-Seed 20261204`); 320 games each;
  - twelve head-to-head runs of 40 games along the chain D2N300, D2N230,
    D2N171, D2N112, D3N151, D3N90, D3N20, D4N60, D4N10, D5N40, D5N5,
    D6N30, D6N5 (`-Seed 20261130` for the six pairs up to D3N90 against
    D3N20, `-Seed 20261205` for the six from D3N20 against D4N60);
  - Baseline 3's fixed settings otherwise (10+0.1, Hash 64, one thread,
    `UHO_Lichess_4852_v1.epd`, six games at a time), and its engine list.

  These are 0.2.0's opponents and seeds, so every point met the same
  opponents in the same openings as in 0.2.0. 4,360 games in all.
- **Failures:** no illegal move, crash, stall, disconnection or loss on
  time by any engine; every game ended by mate, a draw rule or
  adjudication. Around the games `cutechess-cli` printed "Destroyed
  while process is still running" 31 times, all in the seven two- and
  three-ply gauntlets (21 in 0.2.0's first calibration against the same
  opponents), and ended nine engine processes by force at the end of a
  game (five settings and four opponents, in the gauntlets of D2N112,
  D2N171, D2N300, D5N40 and D6N30), with no result affected. It also
  warned in every four- to six-ply gauntlet game that Blunder 4.0.0 and
  MinimalChess 0.4.1 have no Hash option (477 lines), as it did in
  0.2.0's extension. The run script's own Ordo step, after the last
  match, failed (exit 2, from the way the script passed the list of
  PGNs, which its dry run could not show); no game was affected.
- **Rating:** one Ordo run by hand later that morning (`rate.ps1`, Ordo
  1.2.6, `-a 0 -A "Stockfish 19" -W -s 500`) over Baseline 3's PGN
  (3,784 games), the two strength files of 0.3.0 (720) and the 25
  calibration files (4,360): 8,864 games. Ordo's table:
  [`calibration-0.3.0-ratings.txt`](testing/calibration-0.3.0-ratings.txt),
  copied with its line endings changed to LF. Each point's number is its rating plus 3,500,
  rounded to tens:

| Point | Plies, misjudgement (cp) | Gauntlet points | Ordo rating | On the scale | Rounded | 0.2.0 | Moved |
| --- | --- | --: | --: | --: | --: | --: | --: |
| D2N300 | 2, 300 | 96.0 of 280 | -2,769.2 ± 207.9 | 730.8 | 730 | 720 | +10 |
| D2N230 | 2, 230 | 108.5 of 280 | -2,681.3 ± 209.1 | 818.7 | 820 | 880 | -60 |
| D2N171 | 2, 171 | 128.5 of 280 | -2,583.6 ± 209.0 | 916.4 | 920 | 920 | 0 |
| D2N112 | 2, 112 | 156.5 of 280 | -2,482.1 ± 207.9 | 1,017.9 | 1020 | 990 | +30 |
| D3N151 | 3, 151 | 159.5 of 280 | -2,406.4 ± 206.0 | 1,093.6 | 1090 | 1070 | +20 |
| D3N90 | 3, 90 | 185.5 of 280 | -2,323.8 ± 204.4 | 1,176.2 | 1180 | 1140 | +40 |
| D3N20 | 3, 20 | 208.5 of 280 | -2,165.7 ± 204.7 | 1,334.3 | 1330 | 1340 | -10 |
| D4N60 | 4, 60 | 50.0 of 320 | -2,159.7 ± 200.4 | 1,340.3 | 1340 | 1280 | +60 |
| D4N10 | 4, 10 | 88.5 of 320 | -1,999.5 ± 199.8 | 1,500.5 | 1500 | 1500 | 0 |
| D5N40 | 5, 40 | 85.0 of 320 | -1,996.8 ± 200.9 | 1,503.2 | 1500 | 1410 | +90 |
| D5N5 | 5, 5 | 120.5 of 320 | -1,868.2 ± 198.4 | 1,631.8 | 1630 | 1570 | +60 |
| D6N30 | 6, 30 | 115.5 of 320 | -1,913.3 ± 201.7 | 1,586.7 | 1590 | 1540 | +50 |
| D6N5 | 6, 5 | 148.5 of 320 | -1,807.8 ± 200.7 | 1,692.2 | 1690 | 1670 | +20 |

The 0.2.0 column is the number each point had in 0.2.0's table. Nine
points moved up, two down and two stayed. Full strength in the same run:
`Vyvrael 0.3.0` is at -1,283.3, about 2,220 on the scale (2,216.7).

Gauntlet points by opponent, of 40 (two and three plies):

| Point | CT800-1200 | Arasan-1500 | CT800-1500 | Nostradamus | SF-1320 | SF-1500 | Rodent-2000 |
| --- | --: | --: | --: | --: | --: | --: | --: |
| D2N300 | 34.0 | 31.0 | 14.0 | 13.0 | 3.0 | 1.0 | 0.0 |
| D2N230 | 38.0 | 35.5 | 15.0 | 13.0 | 7.0 | 0.0 | 0.0 |
| D2N171 | 40.0 | 34.5 | 25.5 | 13.5 | 11.0 | 4.0 | 0.0 |
| D2N112 | 40.0 | 39.0 | 29.5 | 25.0 | 17.0 | 5.0 | 1.0 |
| D3N151 | 40.0 | 39.0 | 31.5 | 27.0 | 17.0 | 5.0 | 0.0 |
| D3N90 | 40.0 | 39.0 | 37.5 | 28.0 | 21.0 | 15.0 | 5.0 |
| D3N20 | 40.0 | 39.0 | 38.0 | 37.0 | 26.5 | 19.5 | 8.5 |

Four to six plies:

| Point | SF-1500 | Rodent-2000 | Blunder 4 | SF-1800 | Rustic 3.0.6 | MinimalChess 0.4.1 | Vice | SF-2000 |
| --- | --: | --: | --: | --: | --: | --: | --: | --: |
| D4N60 | 18.5 | 10.5 | 0.0 | 12.0 | 0.5 | 2.0 | 0.0 | 6.5 |
| D4N10 | 24.0 | 26.0 | 6.0 | 11.5 | 6.0 | 3.0 | 2.0 | 10.0 |
| D5N40 | 24.5 | 23.0 | 5.0 | 15.5 | 2.5 | 3.0 | 3.0 | 8.5 |
| D5N5 | 36.0 | 27.0 | 16.5 | 16.0 | 4.0 | 6.0 | 4.0 | 11.0 |
| D6N30 | 28.0 | 29.0 | 12.0 | 17.0 | 9.0 | 6.5 | 2.0 | 12.0 |
| D6N5 | 31.0 | 33.5 | 22.5 | 20.5 | 11.5 | 9.5 | 7.0 | 13.0 |

Head to head, the first-named point's points of 40, beside the same
pair in 0.2.0:

| Pair | Points | 0.2.0 |
| --- | --: | --: |
| D2N300 against D2N230 | 12.5 | 9.0 |
| D2N230 against D2N171 | 13.0 | 16.5 |
| D2N171 against D2N112 | 13.0 | 14.5 |
| D2N112 against D3N151 | 7.5 | 5.5 |
| D3N151 against D3N90 | 13.0 | 4.5 |
| D3N90 against D3N20 | 6.0 | 6.0 |
| D3N20 against D4N60 | 18.5 | 20.5 |
| D4N60 against D4N10 | 8.0 | 7.0 |
| D4N10 against D5N40 | 14.0 | 20.0 |
| D5N40 against D5N5 | 9.0 | 14.5 |
| D5N5 against D6N30 | 25.5 | 22.5 |
| D6N30 against D6N5 | 14.0 | 11.5 |

Every head-to-head result points the same way as the table: in each
pair the point rated lower scored less than half.

**Depth reached and time per move** in the gauntlets, counted from the
points' own moves. The two-, three- and four-ply points reached their
full depth on every move (8,490 to 13,811 moves each), with a median of
0.001 s a move at two plies, 0.004 s at three and 0.009 to 0.012 s at
four. The deeper points:

| Point | Full depth reached | Shallower moves | Median s/move | Max s/move |
| --- | --- | --- | --: | --: |
| D5N40 | 12,779 of 12,791 (99.9%) | 12, at 4 plies | 0.034 | 0.44 |
| D5N5 | 13,109 of 13,126 (99.9%) | 17, at 4 plies | 0.034 | 0.52 |
| D6N30 | 13,061 of 13,894 (94.0%) | 791 at 5, 42 at 4 | 0.092 | 0.46 |
| D6N5 | 13,530 of 14,234 (95.1%) | 676 at 5, 28 at 4 | 0.090 | 0.51 |

The shallower moves of the six-ply points took 0.14 to 0.47 s (median
0.34 s). In 0.2.0 the six-ply points reached six plies in about 97% of
their moves (97.5% and 96.8%), so in 0.3.0 they fall back to a shallower
pass more often: in 5 to 6% of their moves.

**How the opponents moved.** As in 0.2.0, the calibration games move
the ladder's rungs, and the points take their numbers from the merged
run. From the run without the calibration games (Baseline 3 and the 720
strength games of 0.3.0,
[`results-0.3.0-ratings.txt`](testing/results-0.3.0-ratings.txt)) to the merged
run, beside the same move in 0.2.0 (Baseline 3 alone to
[`calibration-0.2.0-ratings.txt`](testing/calibration-0.2.0-ratings.txt)):

| Opponent | Without calibration | Merged | Change | 0.2.0's change |
| --- | --: | --: | --: | --: |
| CT800 1.46-1200 | -2,799.4 | -3,156.1 | -356.7 | -447.2 |
| Arasan 26.1-1500 | -2,698.2 | -2,977.7 | -279.5 | -273.2 |
| CT800 1.46-1500 | -2,435.8 | -2,647.9 | -212.1 | -212.1 |
| Nostradamus 0.4 | -2,304.3 | -2,525.0 | -220.7 | -227.6 |
| Stockfish 19-1320 | -2,362.1 | -2,377.6 | -15.5 | -6.0 |
| Stockfish 19-1500 | -2,144.0 | -2,127.9 | +16.1 | +3.1 |
| Rodent IV-2000 | -1,994.1 | -2,011.5 | -17.4 | -43.4 |
| Blunder 4.0.0 | -1,800.0 | -1,769.2 | +30.8 | +50.5 |
| Stockfish 19-1800 | -1,766.8 | -1,845.9 | -79.1 | -54.4 |
| Rustic Alpha 3.0.6 | -1,713.1 | -1,651.3 | +61.8 | +57.6 |
| MinimalChess 0.4.1 | -1,676.4 | -1,625.1 | +51.3 | +45.0 |
| Vice 1.1 | -1,625.0 | -1,554.4 | +70.6 | +63.4 |
| Stockfish 19-2000 | -1,579.2 | -1,701.2 | -122.0 | -128.8 |

Every rung moved the same way as in 0.2.0, by a similar amount, and the
merged ratings are close to 0.2.0's merged ones (Rodent IV-2000 at
-2,011.5 against -2,010.4, Vice 1.1 at -1,554.4 against -1,535.9). The
run without calibration games is not Baseline 3 alone: the 720 strength
games put every calibration opponent 25.1 to 27.8 points below its
Baseline 3 rating. The method behaves as it did in 0.2.0.

**What it shows.** The two- and three-ply points kept their order, and
most points rated a little higher than in 0.2.0. Misjudgement still
costs about as much as a ply gains, or more: D4N60 rated level with
D3N20 (1,340.3 against 1,334.3, so the two swapped places since 0.2.0),
D5N40 level with D4N10 (1,503.2 against 1,500.5; 97 points apart in
0.2.0), and D6N30 below D5N5 (1,586.7 against 1,631.8).

**The table that follows from it** (`search::Weakening::for_elo`). Each
point keeps its plies and misjudgement and takes its rounded number. The
groups by depth, and the ratings each plays under the same lookup as
0.2.0's (the deepest group whose measured range holds the rating, the
misjudgement interpolated between that group's points):

| Plies | Points (rating/cp) | Measured range | Ratings it plays |
| --: | --- | --- | --- |
| 2 | 730/300, 820/230, 920/171, 1020/112 | 730 to 1020 | 730 to 1089 |
| 3 | 1090/151, 1180/90, 1330/20 | 1090 to 1330 | 1090 to 1339 |
| 4 | 1340/60, 1500/10 | 1340 to 1500 | 1340 to 1499 |
| 5 | 1500/40, 1630/5 | 1500 to 1630 | 1500 to 1589 |
| 6 | 1590/30, 1690/5 | 1590 to 1690 | 1590 to 1690 |

- **Range and default:** `UCI_Elo` runs from 730 to 1690 (0.2.0: 720 to
  1670). The default is 1100 (three plies, 145 centipawns), the round
  number whose play is nearest the old default's (three plies, 143
  centipawns).
- **Not selectable:** four plies with 10 centipawns (1500) and five
  plies with 5 (1630) lie inside the next depth's range and are played
  by it: 1500 plays five plies with 40 centipawns, 1630 six plies with
  20.
- **Gaps:** 1021 to 1089 play as 1020 (two plies, 112 centipawns), up
  to 69 points weak for the number; 1331 to 1339 play as 1330 (three
  plies, 20 centipawns).
- **Full strength is about 2,220,** so nothing can be played between
  1690 and it, a hole of about 530 points (about 410 in 0.2.0): known
  issue KI-14 in [ROADMAP.md](ROADMAP.md).

**How far to trust it:**

- **The error against the anchor is 198.4 to 209.1** (about ±205 in
  0.2.0). The distances between points are better known, but not well:
  D4N10 and D5N40 are 2.7 points apart, and D5N40 won their head to
  head 26.0 to 14.0.
- **Only the thirteen points were played.** No game checked an
  interpolated rating, nor what 1500 and 1630 play now.
- **The six-ply levels depend on the time control.** They were measured
  at 10+0.1, where they reached six plies in 94 to 95% of their moves,
  less often than in 0.2.0. At slower time controls they reach six plies
  more often and play stronger than their number; at faster ones they
  fall back more and play weaker. Check this before trusting the six-ply
  numbers at another time control.
- **The merged run is not Baseline 3's table,** as shown above; the
  numbers are from the merged run.
- **SHA-256 of the PGNs** (not committed; kept locally with their notes):

  | File (`2026-12-02-...-cal030.pgn`) | Games | SHA-256 |
  | --- | --: | --- |
  | `gauntlet-Vyvrael-0.3.0-D2N300` | 280 | `d2e83f6c02dc665635fe6b4c55c473e63d173013173160d9769c321fb40ed5b7` |
  | `gauntlet-Vyvrael-0.3.0-D2N230` | 280 | `a4ed760e9984fc6a6d85ab5607de9a65592a5918485ef93bab2972f7ecc5f3c5` |
  | `gauntlet-Vyvrael-0.3.0-D2N171` | 280 | `9a02d014c645829290be6235ed4070bfdb9a50d379db46ea016c8d5b9ba75a1a` |
  | `gauntlet-Vyvrael-0.3.0-D2N112` | 280 | `9bb83aac6c8fa9761bf4a0912241e5ea066cc8cfcd6b34ecfbab242c4d70c08c` |
  | `gauntlet-Vyvrael-0.3.0-D3N151` | 280 | `758c818222a1ddd4f0b1471081a68725e8637c722a57b996965318d274653229` |
  | `gauntlet-Vyvrael-0.3.0-D3N90` | 280 | `4a5f0151d8e349803f2006f9f9fd4363667f9f4baa5c7e6425516eb35d788277` |
  | `gauntlet-Vyvrael-0.3.0-D3N20` | 280 | `5ff984a84905089b77211165bd58270f7c5cc528c8709b769df0a4a2daeb4f1e` |
  | `gauntlet-Vyvrael-0.3.0-D4N60` | 320 | `66168796ea70265c4cacadea9ce097f1c2cdb8149e6f9488211a43a859903dd8` |
  | `gauntlet-Vyvrael-0.3.0-D4N10` | 320 | `896f2ee1a22d90f4be58c7717865ddee79837fe2cec9ae1169f2e64a671c22be` |
  | `gauntlet-Vyvrael-0.3.0-D5N40` | 320 | `f16490428459aae1c571f478d739ad1669a7ab7530a7675cf2bfd443e98ac8e0` |
  | `gauntlet-Vyvrael-0.3.0-D5N5` | 320 | `c47710efa8dd23c49abe1626d331c79a4df30cb9552e7033aaf18b0e551c9d2a` |
  | `gauntlet-Vyvrael-0.3.0-D6N30` | 320 | `13474f1b3193ff34c3e34e7e4d34ad073b43d1bad5a9ec3d32222b886146060e` |
  | `gauntlet-Vyvrael-0.3.0-D6N5` | 320 | `9987b811532ad608da0887ae8441af289ca7e0cabe979ec6b9b28b006c1a68be` |
  | `h2h-Vyvrael-0.3.0-D2N300` (against D2N230) | 40 | `841f1dd740772fc53ac10463681a2d2ac7f2ae3801c5c2b60a2d1d689ede4e23` |
  | `h2h-Vyvrael-0.3.0-D2N230` (against D2N171) | 40 | `bc4cfda52fa675fe3b79831da0586459f4e68d1f2a3ad91e382c2db90bccaf43` |
  | `h2h-Vyvrael-0.3.0-D2N171` (against D2N112) | 40 | `ac0ef77ab765a5f83a3092a9eab6f265c90d2efb7821ccfbf08a0256e9179de2` |
  | `h2h-Vyvrael-0.3.0-D2N112` (against D3N151) | 40 | `5e842c72fe2bd1ae01278a4ac57f1be50f51883ddf4775d5cf77094f0207e2ce` |
  | `h2h-Vyvrael-0.3.0-D3N151` (against D3N90) | 40 | `fd45e26e1608a4528b201634ff57442b2be81ea5d6744c2b85e87f8b4ddb2f3f` |
  | `h2h-Vyvrael-0.3.0-D3N90` (against D3N20) | 40 | `f66ee640625686fe75a1eae974408ea71a66841c22b9337593894ce337b6b8b7` |
  | `h2h-Vyvrael-0.3.0-D3N20` (against D4N60) | 40 | `640f75de6133abd149a729a65fa2abe1caaae0f1688c1b257174849f6b814165` |
  | `h2h-Vyvrael-0.3.0-D4N60` (against D4N10) | 40 | `c03a4bf060b9191c2134ffa3886e6904583e713d05c5a3ab011e8d5e52f71297` |
  | `h2h-Vyvrael-0.3.0-D4N10` (against D5N40) | 40 | `11b249da5bd711f2da4ac9a8c2582360f5a9c5f0653c7e46fa9a2589123bb748` |
  | `h2h-Vyvrael-0.3.0-D5N40` (against D5N5) | 40 | `5790a6ebfe3580d95b8d4067ef10d42db9eef29a1127a4f83f570269637d9cc7` |
  | `h2h-Vyvrael-0.3.0-D5N5` (against D6N30) | 40 | `43d753fb42a55b77983c270b33270644d2c9c449cdfa8571df7dfe995f5a1876` |
  | `h2h-Vyvrael-0.3.0-D6N30` (against D6N5) | 40 | `f0018ea8bef6db9ef25d611aca8989b66740ea79348dd829545713f1436e28db` |

### Calibration of `UCI_Elo` (0.4.0, 2026-12-05)

**Replaced on 2026-12-10** by the calibration against Ladder Baseline 4
below, which moved the same weakenings to Baseline 4's scale. It is the
calibration 0.4.0 was released with, on Ladder Baseline 3's scale, and
is kept as the record.

0.4.0 evaluates with the network `vyvrael-40` by default, and the
weakened search uses the evaluation in use, so the thirteen weakenings
of 0.3.0's table were measured again with the network on, in the same
way and against the same opponents as for 0.3.0. Five of them scored so
heavily against those opponents that the maintainer chose to play them
again against stronger ones (2026-12-05), and all the games were rated
together in one Ordo run. `UCI_Elo` takes its numbers from that run:
930 to 2020.

- **Build:** `vyvrael-0.4.0-cal-avx2.exe` (SHA-256
  `3b62bd27c80229cd3f8ccd2a8038a4598232d007d165768fc5c9265efd357534`),
  an `avx2` build (`-C target-cpu=x86-64-v3`) of `release/0.4.0` at
  commit `f350bec`, the source of the release build
  `vyvrael-0.4.0-avx2-f350bec.exe` (SHA-256
  `dd8561bf772a77772bb1568cd2b52d3868df3b5c43aeaf927ee1f46f347bb545`,
  built by hand with the local GNU toolchain), with one temporary change
  that was not committed (the patch is kept outside the repository). Its
  bench counts 4,345,701 nodes, as the release build's does: full
  strength is unchanged. `UseNNUE` was at its default, on.
- **Why the change:** in 0.3.0's lookup the strongest points of four and
  five plies (1500 and 1630) are played by the next depth, so no
  `UCI_Elo` reached those two measured weakenings. The change made
  `UCI_Elo` 1021 and 1022, numbers inside the gap 1021 to 1089 that
  otherwise plays as 1020, select them. Every other point was reached
  through its own 0.3.0 number. `UCI_LimitStrength=true`, `Seed`
  822286742, `Variety` 0, one thread:

  | Name in the games | Plies | Largest misjudgement (cp) | `UCI_Elo` used |
  | --- | --: | --: | --: |
  | `Vyvrael 0.4.0-D2N300` | 2 | 300 | 730 |
  | `Vyvrael 0.4.0-D2N230` | 2 | 230 | 820 |
  | `Vyvrael 0.4.0-D2N171` | 2 | 171 | 920 |
  | `Vyvrael 0.4.0-D2N112` | 2 | 112 | 1020 |
  | `Vyvrael 0.4.0-D3N151` | 3 | 151 | 1090 |
  | `Vyvrael 0.4.0-D3N90` | 3 | 90 | 1180 |
  | `Vyvrael 0.4.0-D3N20` | 3 | 20 | 1330 |
  | `Vyvrael 0.4.0-D4N60` | 4 | 60 | 1340 |
  | `Vyvrael 0.4.0-D4N10` | 4 | 10 | 1021 (temporary) |
  | `Vyvrael 0.4.0-D5N40` | 5 | 40 | 1500 |
  | `Vyvrael 0.4.0-D5N5` | 5 | 5 | 1022 (temporary) |
  | `Vyvrael 0.4.0-D6N30` | 6 | 30 | 1590 |
  | `Vyvrael 0.4.0-D6N5` | 6 | 5 | 1690 |

- **Games, played by the maintainer on the Windows workstation** with
  `match.ps1`, in two runs (the file names carry the local date,
  2026-12-05):
  - **The first run,** from the clean commit `f350bec`, 2026-12-04
    19:52 to 22:08 UTC, in the same run as the strength games of
    [results-0.4.0.md](testing/results-0.4.0.md), with 0.3.0's
    opponents and seeds, so every point met the same opponents in the
    same openings as in 0.3.0:
    - one gauntlet per two- and three-ply point, 20 rounds (40 games)
      against each of CT800 1.46-1200, Arasan 26.1-1500, CT800
      1.46-1500, Nostradamus 0.4, Stockfish 19-1320, Stockfish 19-1500
      and Rodent IV-2000 (`-Seed 20261129`); 280 games each;
    - one gauntlet per four- to six-ply point, 20 rounds against each
      of Stockfish 19-1500, Rodent IV-2000, Blunder 4.0.0, Stockfish
      19-1800, Rustic Alpha 3.0.6, MinimalChess 0.4.1, Vice 1.1 and
      Stockfish 19-2000 (`-Seed 20261204`); 320 games each;
    - twelve head-to-head runs of 40 games along the chain D2N300,
      D2N230, D2N171, D2N112, D3N151, D3N90, D3N20, D4N60, D4N10,
      D5N40, D5N5, D6N30, D6N5 (`-Seed 20261130` for the six pairs up
      to D3N90 against D3N20, `-Seed 20261205` for the six from D3N20
      against D4N60).

    4,360 games.
  - **The extra games,** from the clean commit `0d9e7ac` (no source
    change since `f350bec`), 2026-12-04 23:23 to 2026-12-05 00:23 UTC.
    In the first run D3N90 and D3N20 scored 87.9% and 93.8% against
    their gauntlet, and D5N5, D6N30 and D6N5 80.6%, 85.8% and 86.1%
    against theirs; scores that high place a point poorly, as the
    rating then rests on the few games it did not win. So:
    - D3N90 and D3N20 played the four- to six-ply set above, 20 rounds
      against each, with its seed (`-Seed 20261204`), so they met the
      openings D4N60 met; 320 games each;
    - D5N5, D6N30 and D6N5 played the six engines above that set in the
      ladder, 20 rounds against each of Blunder 5.0.0, MinimalChess 0.5,
      Stockfish 19-2200, Stockfish 19-2400, Tantabus 1.0.2 and
      MinimalChess 0.6 (`-Seed 20261206`); 240 games each.

    1,360 games.
  - Baseline 3's fixed settings otherwise (10+0.1, Hash 64, one thread,
    `UHO_Lichess_4852_v1.epd`, six games at a time), and its engine
    list. 5,720 games in all.
- **Failures:** no illegal move, crash, stall, disconnection or loss on
  time by any engine; every game ended by mate, a draw rule or
  adjudication, and every notes file says `status: 0` and `outcome:
  finished`. Around the games `cutechess-cli` printed "Destroyed while
  process is still running" 35 times, all in the seven two- and
  three-ply gauntlets of the first run (31 in 0.3.0's), and ended three
  engine processes by force at the end of a game (in the gauntlets of
  D2N300, D3N20 and D6N30), with no result affected. It also warned in
  every four- to six-ply gauntlet game against Blunder 4.0.0 and
  MinimalChess 0.4.1 that they have no Hash option (80 lines in each
  such gauntlet, the two extra three-ply ones included), as before.
- **Rating:** the extra run's script rated everything once its last
  match was over (`rate.ps1`, Ordo 1.2.6, `-a 0 -A "Stockfish 19" -W -s
  500`) over Baseline 3's PGN (3,784 games), the two strength files of
  0.4.0 (720), the 25 calibration files of the first run (4,360) and the
  five extra files (1,360): 10,224 games, none discarded. Ordo put the
  white advantage at 11.64 ± 3.52. Ordo's table:
  [`calibration-0.4.0-ratings.txt`](testing/calibration-0.4.0-ratings.txt),
  copied with its line endings changed to LF. Each point's number is
  its rating plus 3,500, rounded to tens:

| Point | Plies, misjudgement (cp) | Gauntlet points | Ordo rating | On the scale | Rounded | 0.3.0 | Moved |
| --- | --- | --: | --: | --: | --: | --: | --: |
| D2N300 | 2, 300 | 136.5 of 280 | -2,569.3 ± 190.5 | 930.7 | 930 | 730 | +200 |
| D2N230 | 2, 230 | 154.5 of 280 | -2,464.4 ± 189.5 | 1,035.6 | 1040 | 820 | +220 |
| D2N171 | 2, 171 | 173.0 of 280 | -2,378.8 ± 188.7 | 1,121.2 | 1120 | 920 | +200 |
| D2N112 | 2, 112 | 210.5 of 280 | -2,242.3 ± 187.7 | 1,257.7 | 1260 | 1020 | +240 |
| D3N151 | 3, 151 | 211.5 of 280 | -2,154.8 ± 188.4 | 1,345.2 | 1350 | 1090 | +260 |
| D3N90 | 3, 90 | 246.0 of 280, 91.0 of 320 | -2,027.7 ± 187.4 | 1,472.3 | 1470 | 1180 | +290 |
| D3N20 | 3, 20 | 262.5 of 280, 153.0 of 320 | -1,837.0 ± 186.2 | 1,663.0 | 1660 | 1330 | +330 |
| D4N60 | 4, 60 | 163.0 of 320 | -1,824.6 ± 185.2 | 1,675.4 | 1680 | 1340 | +340 |
| D4N10 | 4, 10 | 199.0 of 320 | -1,717.9 ± 184.1 | 1,782.1 | 1780 | 1500 | +280 |
| D5N40 | 5, 40 | 230.5 of 320 | -1,632.8 ± 184.5 | 1,867.2 | 1870 | 1500 | +370 |
| D5N5 | 5, 5 | 258.0 of 320, 109.5 of 240 | -1,537.8 ± 183.8 | 1,962.2 | 1960 | 1630 | +330 |
| D6N30 | 6, 30 | 274.5 of 320, 109.0 of 240 | -1,510.0 ± 183.5 | 1,990.0 | 1990 | 1590 | +400 |
| D6N5 | 6, 5 | 275.5 of 320, 129.0 of 240 | -1,475.5 ± 183.7 | 2,024.5 | 2020 | 1690 | +330 |

Where a point has two gauntlet scores, the second is its extra games.
The 0.3.0 column is the number each point had in 0.3.0's table, with
the hand-crafted evaluation. Every point moved up, by 200 to 400: the
network makes each weakening play much stronger. Full strength in the
same run: `Vyvrael 0.4.0` is at -910.9, about 2,590 on the scale
(2,589.1).

Without the extra games (the first run's own Ordo run, 8,864 games,
kept outside the repository) every point rated 23.1 to 51.2 points
higher. Three of the five points that played extra games moved down
most (D6N30 by 51.2, D3N20 by 40.2, D6N5 by 30.5); the other ten,
D3N90 and D5N5 among them, by 23.1 to 25.7, which is the whole scale
settling with the new games. Rounded, the first run would have given
numbers 20 to 50 higher. The numbers above are from the merged run
only.

Gauntlet points by opponent, of 40 (two and three plies, the first
run):

| Point | CT800-1200 | Arasan-1500 | CT800-1500 | Nostradamus | SF-1320 | SF-1500 | Rodent-2000 |
| --- | --: | --: | --: | --: | --: | --: | --: |
| D2N300 | 40.0 | 33.0 | 28.5 | 19.5 | 10.5 | 5.0 | 0.0 |
| D2N230 | 40.0 | 38.0 | 33.5 | 23.5 | 11.5 | 7.0 | 1.0 |
| D2N171 | 39.0 | 38.0 | 36.0 | 26.5 | 22.0 | 6.5 | 5.0 |
| D2N112 | 40.0 | 39.0 | 38.0 | 31.0 | 32.0 | 19.5 | 11.0 |
| D3N151 | 40.0 | 39.5 | 39.0 | 30.5 | 27.0 | 22.5 | 13.0 |
| D3N90 | 40.0 | 39.0 | 40.0 | 38.0 | 39.0 | 27.0 | 23.0 |
| D3N20 | 40.0 | 40.0 | 40.0 | 38.5 | 39.0 | 32.5 | 32.5 |

Four to six plies (the first run), and the two three-ply points'
extra games against the same set:

| Point | SF-1500 | Rodent-2000 | Blunder 4 | SF-1800 | Rustic 3.0.6 | MinimalChess 0.4.1 | Vice | SF-2000 |
| --- | --: | --: | --: | --: | --: | --: | --: | --: |
| D3N90 (extra) | 27.0 | 20.5 | 10.0 | 9.5 | 4.0 | 4.0 | 4.5 | 11.5 |
| D3N20 (extra) | 36.0 | 31.0 | 13.5 | 15.0 | 15.5 | 13.5 | 8.0 | 20.5 |
| D4N60 | 31.5 | 36.5 | 17.5 | 16.5 | 17.0 | 15.0 | 13.5 | 15.5 |
| D4N10 | 36.0 | 36.0 | 25.0 | 25.5 | 26.5 | 14.0 | 17.5 | 18.5 |
| D5N40 | 35.0 | 39.5 | 34.5 | 31.0 | 26.0 | 23.5 | 24.0 | 17.0 |
| D5N5 | 38.0 | 39.5 | 30.5 | 28.5 | 33.5 | 34.0 | 30.0 | 24.0 |
| D6N30 | 39.0 | 40.0 | 34.5 | 36.0 | 33.0 | 29.5 | 30.0 | 32.5 |
| D6N5 | 37.5 | 40.0 | 36.5 | 31.5 | 36.0 | 29.0 | 36.0 | 29.0 |

The extra games of the strongest three, against the six engines above
that set:

| Point | Blunder 5.0.0 | MinimalChess 0.5 | SF-2200 | SF-2400 | Tantabus 1.0.2 | MinimalChess 0.6 |
| --- | --: | --: | --: | --: | --: | --: |
| D5N5 | 24.5 | 22.5 | 23.5 | 16.0 | 8.5 | 14.5 |
| D6N30 | 24.5 | 22.0 | 18.5 | 13.0 | 20.5 | 10.5 |
| D6N5 | 25.5 | 26.5 | 21.0 | 21.0 | 21.5 | 13.5 |

With the extra games every point has at least one gauntlet it scored
between 28.4% and 75.5% in (D3N90's extra games and D3N151's
gauntlet).

Head to head, the first-named point's points of 40, beside the same
pair in 0.3.0:

| Pair | Points | 0.3.0 |
| --- | --: | --: |
| D2N300 against D2N230 | 10.5 | 12.5 |
| D2N230 against D2N171 | 12.5 | 13.0 |
| D2N171 against D2N112 | 11.0 | 13.0 |
| D2N112 against D3N151 | 6.0 | 7.5 |
| D3N151 against D3N90 | 12.5 | 13.0 |
| D3N90 against D3N20 | 4.5 | 6.0 |
| D3N20 against D4N60 | 17.5 | 18.5 |
| D4N60 against D4N10 | 10.0 | 8.0 |
| D4N10 against D5N40 | 13.5 | 14.0 |
| D5N40 against D5N5 | 14.0 | 9.0 |
| D5N5 against D6N30 | 18.5 | 25.5 |
| D6N30 against D6N5 | 19.0 | 14.0 |

Every head-to-head result points the same way as the table: in each
pair the point rated lower scored less than half. Two of them are
close: D5N5 against D6N30 (18.5, 27.8 points apart) and D6N30 against
D6N5 (19.0, 34.5 apart).

**Depth reached and time per move** in the gauntlets, counted from the
points' own moves. The two-, three- and four-ply points reached their
full depth on every move (6,545 to 13,583 moves a gauntlet), with a
median of 0.003 s a move at two plies, 0.008 to 0.009 s at three and
0.015 to 0.016 s at four (0.001, 0.004 and 0.009 to 0.012 s in 0.3.0):
the network costs more time a node. The deeper points:

| Point, gauntlet | Full depth reached | Shallower moves | Median s/move | Max s/move |
| --- | --- | --- | --: | --: |
| D5N40 | 13,472 of 13,540 (99.5%) | 67 at 4, 1 at 3 | 0.061 | 0.43 |
| D5N5 | 12,064 of 12,140 (99.4%) | 76 at 4 | 0.070 | 0.50 |
| D5N5, extra | 11,352 of 11,436 (99.3%) | 84 at 4 | 0.059 | 0.48 |
| D6N30 | 10,373 of 12,912 (80.3%) | 2,297 at 5, 239 at 4, 3 at 3 | 0.180 | 0.43 |
| D6N30, extra | 10,082 of 12,167 (82.9%) | 1,921 at 5, 162 at 4, 2 lower | 0.150 | 0.62 |
| D6N5 | 10,141 of 12,598 (80.5%) | 2,230 at 5, 225 at 4, 2 at 3 | 0.170 | 0.45 |
| D6N5, extra | 9,320 of 11,752 (79.3%) | 2,168 at 5, 262 at 4, 2 at 3 | 0.160 | 0.43 |

In 0.3.0 the six-ply points reached six plies in 94 to 95% of their
moves; with the network they fall back to a shallower pass in about one
move in five at 10+0.1.

**How the opponents moved.** As before, the calibration games move the
ladder's rungs, and the points take their numbers from the merged run.
From the run without the calibration games (Baseline 3 and the 720
strength games of 0.4.0,
[`results-0.4.0-ratings.txt`](testing/results-0.4.0-ratings.txt)) to the
merged run, beside the same move in 0.3.0:

| Opponent | Without calibration | Merged | Change | 0.3.0's change |
| --- | --: | --: | --: | --: |
| CT800 1.46-1200 | -2,832.6 | -3,154.0 | -321.4 | -356.7 |
| Arasan 26.1-1500 | -2,731.4 | -2,883.1 | -151.7 | -279.5 |
| CT800 1.46-1500 | -2,469.3 | -2,716.8 | -247.5 | -212.1 |
| Nostradamus 0.4 | -2,337.8 | -2,480.9 | -143.1 | -220.7 |
| Stockfish 19-1320 | -2,395.6 | -2,403.0 | -7.4 | -15.5 |
| Stockfish 19-1500 | -2,177.7 | -2,157.3 | +20.4 | +16.1 |
| Rodent IV-2000 | -2,027.9 | -2,073.3 | -45.4 | -17.4 |
| Blunder 4.0.0 | -1,834.1 | -1,816.3 | +17.8 | +30.8 |
| Stockfish 19-1800 | -1,801.0 | -1,789.7 | +11.3 | -79.1 |
| Rustic Alpha 3.0.6 | -1,747.6 | -1,773.8 | -26.2 | +61.8 |
| MinimalChess 0.4.1 | -1,711.2 | -1,702.1 | +9.1 | +51.3 |
| Vice 1.1 | -1,660.2 | -1,693.4 | -33.2 | +70.6 |
| Stockfish 19-2000 | -1,615.0 | -1,694.5 | -79.5 | -122.0 |
| Blunder 5.0.0 | -1,600.0 | -1,599.9 | +0.1 | (not played) |
| MinimalChess 0.5 | -1,535.1 | -1,561.5 | -26.4 | (not played) |
| Stockfish 19-2200 | -1,520.0 | -1,525.7 | -5.7 | (not played) |
| Stockfish 19-2400 | -1,494.8 | -1,467.4 | +27.4 | (not played) |
| Tantabus 1.0.2 | -1,489.7 | -1,467.4 | +22.3 | (not played) |
| MinimalChess 0.6 | -1,422.8 | -1,394.9 | +27.9 | (not played) |

The weakest rungs fell most, as before, and each of the four weakest
fell by more than 140 points; the rest moved by 80 points or less, the
six engines added for the extra games by 28 or less. Full strength did
not move (-910.3 without, -910.9 with).

**What it shows.** The network lifts every weakening by 200 to 400
points, the deeper ones most. The order of the points is the same as in
0.3.0 except that D6N30 now rates above D5N5 (27.8 points; in 0.3.0 it
was 45.1 below), and the groups by depth no longer overlap: misjudgement
still costs about as much as a ply gains (D3N20 rates 12.4 below D4N60), but
no deeper point now rates below a shallower one.

**The table that follows from it** (`search::Weakening::for_elo`). Each
point keeps its plies and misjudgement and takes its rounded number. The
groups by depth, and the ratings each plays under the same lookup as
0.3.0's (the deepest group whose measured range holds the rating, the
misjudgement interpolated between that group's points, a rating in no
group's range played as the point below it):

| Plies | Points (rating/cp) | Measured range | Ratings it plays |
| --: | --- | --- | --- |
| 2 | 930/300, 1040/230, 1120/171, 1260/112 | 930 to 1260 | 930 to 1349 |
| 3 | 1350/151, 1470/90, 1660/20 | 1350 to 1660 | 1350 to 1679 |
| 4 | 1680/60, 1780/10 | 1680 to 1780 | 1680 to 1869 |
| 5 | 1870/40, 1960/5 | 1870 to 1960 | 1870 to 1989 |
| 6 | 1990/30, 2020/5 | 1990 to 2020 | 1990 to 2020 |

- **Range and default:** `UCI_Elo` runs from 930 to 2020 (0.3.0: 730 to
  1690). The default is 1360 (three plies, 146 centipawns), the round
  number whose play is nearest the old default's (three plies, 145
  centipawns); the maintainer chose it, 2026-12-05.
- **Every point is selectable,** since no ranges overlap: 1780 plays
  four plies with 10 centipawns and 1960 five plies with 5.
- **Gaps:** 1261 to 1349 play as 1260 (two plies, 112 centipawns) and
  1781 to 1869 as 1780 (four plies, 10 centipawns), each up to 89
  points weak for the number; 1661 to 1679 play as 1660 and 1961 to
  1989 as 1960.
- **Full strength is about 2,590,** so nothing can be played between
  2020 and it, a hole of about 570 points (about 530 in 0.3.0): known
  issue KI-14 in [ROADMAP.md](ROADMAP.md).

**How far to trust it:**

- **The error against the anchor is 183.5 to 190.5** (198.4 to 209.1 in
  0.3.0). The distances between points are better known, but not well:
  D3N20 and D4N60 are 12.4 points apart, D5N5 and D6N30 27.8.
- **Only the thirteen points were played.** No game checked an
  interpolated rating, nor play in a gap.
- **The six-ply levels depend on the time control** more than before.
  They were measured at 10+0.1, where they reached six plies in 79 to
  83% of their moves. At slower time controls they reach six plies more
  often and play stronger than their number; at faster ones they fall
  back more and play weaker. Check this before trusting the six-ply
  numbers at another time control.
- **Each number holds with the network on,** the default. With
  `UseNNUE` off the weakened search evaluates with the hand-crafted
  evaluation, which plays as in 0.3.0 (the bench with `--hand-crafted`
  still counts 5,248,883 nodes), so each setting plays well below its
  number here, about where 0.3.0's table put it. That is not measured
  for 0.4.0.
- **The merged run is not Baseline 3's table,** as shown above; the
  numbers are from the merged run.
- **SHA-256 of the PGNs** (not committed; kept locally with their notes):

  | File (`2026-12-05-...`) | Games | SHA-256 |
  | --- | --: | --- |
  | `gauntlet-Vyvrael-0.4.0-D2N300-cal040` | 280 | `3457f65f8361b01550b1b798339e2365753abfe3cdc82d5e1bb7b0b4fe002721` |
  | `gauntlet-Vyvrael-0.4.0-D2N230-cal040` | 280 | `39cd9bff1d6b8ef041f969b4920fc23318298f08a0d577dd24b1acc6c0e6d874` |
  | `gauntlet-Vyvrael-0.4.0-D2N171-cal040` | 280 | `2a225e87e83c30b339a9bac912c1d9d97c91d9b3336a5f01dcec37a396e132ff` |
  | `gauntlet-Vyvrael-0.4.0-D2N112-cal040` | 280 | `2b5d0e2ff25252d1bc643e7b782a4c95cec6ccba616f7a687c7152169d7494fa` |
  | `gauntlet-Vyvrael-0.4.0-D3N151-cal040` | 280 | `f1665e6ee1d62cf54d62f92829be0b4121e36411f50c8ce3195a77fc825c4a59` |
  | `gauntlet-Vyvrael-0.4.0-D3N90-cal040` | 280 | `bf709e70bf345dcedc40bb4540e5d1f4ad8cd15be8a8d730af605b9af89fb91c` |
  | `gauntlet-Vyvrael-0.4.0-D3N20-cal040` | 280 | `9a210e158db734d1364133530fba9c65b602db9925b7833135408e31b3b1959e` |
  | `gauntlet-Vyvrael-0.4.0-D4N60-cal040` | 320 | `0e49b38f3c6fe47cd02d62ccb2b6b0cf40baec55afeabb44afe92321a1312ee3` |
  | `gauntlet-Vyvrael-0.4.0-D4N10-cal040` | 320 | `fac546bbaaf0792f79934008fc02ff35cd00e9076a9b1b581dcdf0943b8b5ee1` |
  | `gauntlet-Vyvrael-0.4.0-D5N40-cal040` | 320 | `d3ab4e420a4f1181800abb1afa3f8c5f8069bcc2c4bfde08471007df724c7cc3` |
  | `gauntlet-Vyvrael-0.4.0-D5N5-cal040` | 320 | `9d84d559607ed45982143b284a1aa836ac1af7dcc59d66cc3ce7e46959f158f7` |
  | `gauntlet-Vyvrael-0.4.0-D6N30-cal040` | 320 | `856d15fc095528a264f60e428b38a4b8ee1872fb6bae2bffd7aea164523a8ea9` |
  | `gauntlet-Vyvrael-0.4.0-D6N5-cal040` | 320 | `02b8894c8bf58a4ae4a3a830a0267d51b9458ccd838b0be713bcc245a9bb6c2e` |
  | `h2h-Vyvrael-0.4.0-D2N300-cal040` (against D2N230) | 40 | `60207ade54fb639c2eada78111c2ad69a41fbde14a6f26d381232f9bf054ec45` |
  | `h2h-Vyvrael-0.4.0-D2N230-cal040` (against D2N171) | 40 | `86b50926afc2a2c8121f9c192ff76bb56fee10970d8df12239ec375a2ef3edf8` |
  | `h2h-Vyvrael-0.4.0-D2N171-cal040` (against D2N112) | 40 | `6621c10a1732d8e77b4830e508ec70b2d9f3619aca71d88d1eddfb83d8764d2c` |
  | `h2h-Vyvrael-0.4.0-D2N112-cal040` (against D3N151) | 40 | `8dd60d6f0ed45fad98e0601cd609e2bd4dc25ba8b5fdafbb1bdfdf07b5a4eb7f` |
  | `h2h-Vyvrael-0.4.0-D3N151-cal040` (against D3N90) | 40 | `1f6c220f430780c753a22c4e5610573c4c414d843e82724c4f87613f45e42a52` |
  | `h2h-Vyvrael-0.4.0-D3N90-cal040` (against D3N20) | 40 | `53e55cf174ee7c8354f10d3ff92c4f6f98050b7ed7c4b512605d74a8f8a77e49` |
  | `h2h-Vyvrael-0.4.0-D3N20-cal040` (against D4N60) | 40 | `187adbe634f7b19956035e9d0e0f2b357c57f2f0c44402d102e7cb4babcbad1d` |
  | `h2h-Vyvrael-0.4.0-D4N60-cal040` (against D4N10) | 40 | `28c288a66f71d7b032c8085ada6bfc0b9ff35dc42a89e0245dbe276f34938b5f` |
  | `h2h-Vyvrael-0.4.0-D4N10-cal040` (against D5N40) | 40 | `aee9ddb302bb7ada247c22cf010539ea919e9e99d4a10a80d958ba3cbf61e664` |
  | `h2h-Vyvrael-0.4.0-D5N40-cal040` (against D5N5) | 40 | `5c53024a61f256fdaa348697db3efb8991715e7b45c0a2ee92df7554eb48fe67` |
  | `h2h-Vyvrael-0.4.0-D5N5-cal040` (against D6N30) | 40 | `9fc68e061ad3395c1cd406092b7bdbd0e6e67cb43ea2ed81eb2a7c514df9ca16` |
  | `h2h-Vyvrael-0.4.0-D6N30-cal040` (against D6N5) | 40 | `f15acc6cfd1380b58d1c6712d9b87bd23c0173bb7f3698f7e259d5866139e990` |
  | `gauntlet-Vyvrael-0.4.0-D3N90-cal040x` | 320 | `fe6b3cb3479ece0a15a521732d1735136f346cfe4797b0210d1f26870be43bd4` |
  | `gauntlet-Vyvrael-0.4.0-D3N20-cal040x` | 320 | `85e1bb7dc98772634c680beb3f5e8e98c430c78d4ef1be65635c5284281f2394` |
  | `gauntlet-Vyvrael-0.4.0-D5N5-cal040x` | 240 | `a73fc80148d218a5551a8aef44b5f1745491a1b0782b1b762a613a9d1071d619` |
  | `gauntlet-Vyvrael-0.4.0-D6N30-cal040x` | 240 | `14f73c951fbedaddb651f1cc1ab3d9248c39098b927987787be82967b755e99a` |
  | `gauntlet-Vyvrael-0.4.0-D6N5-cal040x` | 240 | `2164fc300c3e31f383b6688646b865479bd966469092136c0b6df11fec8bc27d` |

### Calibration of `UCI_Elo` against Ladder Baseline 4 (2026-12-08)

Ladder Baseline 4 became the reference ladder on 2026-12-08, so the
thirteen weakenings of 0.4.0's table were played again, by the released
0.4.0 file, against Baseline 4's rungs, and rated in one Ordo run with
Baseline 4's games. The maintainer chose all thirteen (2026-12-08). The
weakenings are unchanged; only their numbers move, to Baseline 4's
scale. The run is also the check of option 3 in
[`proposals/baseline-4.md`](proposals/baseline-4.md): whether the
lowest settings can still be placed once the low CT800 and Arasan rungs
are gone.

- **Build:** the released `vyvrael-0.4.0-avx2.exe` (SHA-256
  `d9d0f175972e8c1d0b7b57580a16a9a1fa297a4d0e92a6ddbe965f4132051988`). No
  calibration build was needed: the released table already selects each
  point at its own number, the name in the games
  (`Vyvrael 0.4.0-D2N300` and so on) giving the point.
- **Date / host:** 2026-12-07 17:56 to 20:49 UTC (2 hours 53 minutes),
  the Windows workstation; `scripts/windows/match.ps1` from the clean
  commit `47e270d`, through a local run script that checked the SHA-256
  of the release file and of Baseline 4's PGN first and rated the games
  at the end. Its transcript shows "The pipeline has been stopped" once
  per match, an artefact of how `match.ps1`'s console output reaches
  `Start-Transcript`: every match finished with status 0.
- **Settings:** 10+0.1, `UCI_LimitStrength` on with each point's
  `UCI_Elo`, `-Deterministic` (`Seed` 822286742, `Variety` 0), 20
  rounds of two games, the same openings, adjudication and concurrency
  (6) as Baseline 4.
- **Opponents:** each point against the rungs around its old number, 40
  games against each (80 for D3N90 and D3N20 against Stockfish 19-1500
  and Rodent IV-2000, which are in both their groups):
  - low (D2N300 to D3N20; seed 20261129): Stockfish 19-1320 and -1500,
    Rodent IV-1600 and -2000;
  - high (D3N90 to D6N5; seed 20261204): Stockfish 19-1500, -1800 and
    -2000, Rodent IV-2000, Blunder 4.0.0, Rustic Alpha 3.0.6,
    MinimalChess 0.4.1 and Vice 1.1;
  - top (D5N5, D6N30 and D6N5; seed 20261206): Blunder 5.0.0,
    MinimalChess 0.5 and 0.6, Stockfish 19-2200 and -2400, Tantabus
    1.0.2;
  - and each point against the next in 40 games (seeds 20261130, then
    20261205 from D3N20 on).
- **Games:** 30 matches, 4,880 games, the same count in the run notes
  and in the PGNs. No illegal move, crash, disconnect, stall or loss on
  time. The logs warn that Blunder 4.0.0 and MinimalChess 0.4.1 have no
  `Hash` option (as in Baseline 4), and twice "pipe reader was
  terminated", each right after a game that had ended by adjudication.
- **Ordo:** `scripts/windows/rate.ps1` over Baseline 4's PGN and the 30
  new ones, Stockfish 19 = 0, as for Baseline 4. Output
  `b4-calibration-2026-12-08-0356-ratings.csv` (SHA-256
  `f435568976759c09fa805ac0c542c4b63bde6f9f11866ead5efa215762fdee22`), kept
  locally.

**The numbers.** `UCI_Elo` is the Ordo rating plus 3,500, rounded to
tens:

| Point | Plies / cp | Ordo | Error | Points / games | `UCI_Elo` | On Baseline 3's scale |
| --- | --- | --: | --: | --- | --: | --: |
| D2N300 | 2 / 300 | -2,654.7 | 118.6 | 28.0 / 200 | 850 | 930 |
| D2N230 | 2 / 230 | -2,517.2 | 111.4 | 71.5 / 240 | 980 | 1040 |
| D2N171 | 2 / 171 | -2,423.1 | 109.9 | 81.0 / 240 | 1080 | 1120 |
| D2N112 | 2 / 112 | -2,293.3 | 109.8 | 105.5 / 240 | 1210 | 1260 |
| D3N151 | 3 / 151 | -2,149.2 | 108.0 | 135.5 / 240 | 1350 | 1350 |
| D3N90 | 3 / 90 | -2,020.6 | 102.8 | 242.0 / 560 | 1480 | 1470 |
| D3N20 | 3 / 20 | -1,808.8 | 102.2 | 354.5 / 560 | 1690 | 1660 |
| D4N60 | 4 / 60 | -1,803.9 | 102.8 | 195.5 / 400 | 1700 | 1680 |
| D4N10 | 4 / 10 | -1,673.9 | 101.4 | 255.5 / 400 | 1830 | 1780 |
| D5N40 | 5 / 40 | -1,623.8 | 101.2 | 267.0 / 400 | 1880 | 1870 |
| D5N5 | 5 / 5 | -1,541.9 | 100.7 | 397.0 / 640 | 1960 | 1960 |
| D6N30 | 6 / 30 | -1,518.7 | 101.0 | 405.5 / 640 | 1980 | 1990 |
| D6N5 | 6 / 5 | -1,465.3 | 101.6 | 420.0 / 600 | 2030 | 2020 |

Vyvræl 0.4.0 at full strength is at -911.0 in the same run, about 2,590.
The ratings rise with every point, so the order of the table holds; from
1350 up the two scales agree within 50 points, inside the errors, and
only the two-ply points fall more than ten, by 40 to 80: the points that
used to beat the retired rungs.

**Option 3 passes** (the thresholds of the proposal):

- **Every point scores 10 to 90% against at least two opponents,**
  against three or more in fact. The thinnest is D2N300: 17.5% against
  Stockfish 19-1320, 16.2% against Rodent IV-1600 and 10.0% against
  Stockfish 19-1500 (40 games each), 0% against Rodent IV-2000. D2N230
  and D2N171 score 12.5% and 11.2% against Stockfish 19-1500 and 35.0%
  and 52.5% against Stockfish 19-1320.
- **The two Stockfish rungs stay put:** Stockfish 19-1320 is at -2,397.5
  (-2,396.3 in Baseline 4 alone, -1.2) and Stockfish 19-1500 at -2,121.7
  (-2,152.8, +31.1), both within the 80 points allowed. So the floor
  stays where the weakening can reach, and option 1 (raising it) is not
  needed.

**The table on Baseline 4's scale** (as before, a rating in no group's
range plays as the point below it):

| Plies | Points (rating/cp) | Measured range | Ratings it plays |
| --: | --- | --- | --- |
| 2 | 850/300, 980/230, 1080/171, 1210/112 | 850 to 1210 | 850 to 1349 |
| 3 | 1350/151, 1480/90, 1690/20 | 1350 to 1690 | 1350 to 1699 |
| 4 | 1700/60, 1830/10 | 1700 to 1830 | 1700 to 1879 |
| 5 | 1880/40, 1960/5 | 1880 to 1960 | 1880 to 1979 |
| 6 | 1980/30, 2030/5 | 1980 to 2030 | 1980 to 2030 |

- **Range and default:** `UCI_Elo` runs from 850 to 2030 (0.4.0 as
  released: 930 to 2020). The default stays 1360, which now plays three
  plies with 147 centipawns (146 before): the same weakening within a
  centipawn.
- **Gaps:** 1211 to 1349 play as 1210 (two plies, 112 centipawns), up to
  139 points weak for the number; 1831 to 1879 as 1830, 1691 to 1699 as
  1690 and 1961 to 1979 as 1960.
- **Full strength is about 2,590,** so nothing can be played between
  2030 and it, a hole of about 560 points: known issue KI-14 in
  [ROADMAP.md](ROADMAP.md).
- **Full-strength play is unchanged:** the bench counts 4,345,701 nodes
  with the new table, as with the 0.4.0 release file.

**How far to trust it:** as for 0.4.0's calibration, with these
differences.

- **The error against the anchor is 100.7 to 118.6** (183.5 to 190.5
  before): Baseline 4's three rounds and its denser low end. The
  distances between points are better known, but not well: D3N20 and
  D4N60 are 4.9 points apart, D5N5 and D6N30 23.2.
- **D2N300 rests on the fewest results,** 28 points from 200 games, and
  the two-ply points have only the four low rungs and each other below
  1350.
- **The six-ply levels still depend on the time control,** and the
  numbers hold with the network on only, as before.
- **SHA-256 of the PGNs** (not committed; kept locally with their notes):

  | File (`2026-12-08-...`) | Games | SHA-256 |
  | --- | --: | --- |
  | `gauntlet-Vyvrael-0.4.0-D2N300-calb4low` | 160 | `86c071ed70e0f38affc14ddd6a1be357fda544e9702b9e978fdab3a5adf008f4` |
  | `gauntlet-Vyvrael-0.4.0-D2N230-calb4low` | 160 | `8bd2e775cc6c2e8e16ae312e1b38f33a383539f16733c7402e481dcb74b72fce` |
  | `gauntlet-Vyvrael-0.4.0-D2N171-calb4low` | 160 | `b2b835a9081c57e6bfbe60afd3e2012acc97e0eacb92532639a50a64b34889f3` |
  | `gauntlet-Vyvrael-0.4.0-D2N112-calb4low` | 160 | `e7ffb9d8971f2f7545dd13137ab93041f3860d3d517e6e241cd6c2b53cca3cbf` |
  | `gauntlet-Vyvrael-0.4.0-D3N151-calb4low` | 160 | `63ed0019e74bb2b4020a765de906689a563197de23171eeede1d0a1905f01e3d` |
  | `gauntlet-Vyvrael-0.4.0-D3N90-calb4low` | 160 | `eaa19b93e1dc5d22bd72b7acc8f9f2db68575548a49ebe3e2fa22300077a9263` |
  | `gauntlet-Vyvrael-0.4.0-D3N90-calb4high` | 320 | `cbb7ef1ca24175631609e4d6526054f92098651eaca46eb417e66f2b68beb1b1` |
  | `gauntlet-Vyvrael-0.4.0-D3N20-calb4low` | 160 | `7364b9a876cd18c55a47a581c4c2dd90a8916fea0ccaa0adef48ebbc1f5b43fc` |
  | `gauntlet-Vyvrael-0.4.0-D3N20-calb4high` | 320 | `ab7285e82949a760434e1edf5809f31292b92ca8342888049c6c96fc6fd8c060` |
  | `gauntlet-Vyvrael-0.4.0-D4N60-calb4high` | 320 | `b5cf86c4ec84de84577ad2c5c1e14f5ed6467b8d5c819485d0411fdde0687e17` |
  | `gauntlet-Vyvrael-0.4.0-D4N10-calb4high` | 320 | `9209c28618161574f87669fd242e7ca4cf8d82c0ca59028f2457c67893b613ce` |
  | `gauntlet-Vyvrael-0.4.0-D5N40-calb4high` | 320 | `f419041bb8d321741721f3307a65a301b739a9f7ace8eecfeb603b72cc927ce5` |
  | `gauntlet-Vyvrael-0.4.0-D5N5-calb4high` | 320 | `4813a441fbed43c1092179b80c9e5c8e945a8573f8d0b33f2fb7faadd6ef1102` |
  | `gauntlet-Vyvrael-0.4.0-D5N5-calb4top` | 240 | `3ce1e7a7b8b39fd8f8c3e433fb5e60a548096392305e4f08b25ebb8258d024c5` |
  | `gauntlet-Vyvrael-0.4.0-D6N30-calb4high` | 320 | `46b8d3d574737ef76a742aa2e8a857e925f5bc6de04c8d17edd3783b37a02c6f` |
  | `gauntlet-Vyvrael-0.4.0-D6N30-calb4top` | 240 | `1ad45d7cbc4ddab115a4f6a8db6d6bfcc1bf6bfcc5d6c332329e557b515debd1` |
  | `gauntlet-Vyvrael-0.4.0-D6N5-calb4high` | 320 | `1ef9846a5f6451eefddf325e76e78dda81a91346468ed791f70c23a389b03ba1` |
  | `gauntlet-Vyvrael-0.4.0-D6N5-calb4top` | 240 | `f8f0d2bb5fe476262b99f1a03d263e69d9ec91aa0d22ed4b80f7089405f5e8ab` |
  | `h2h-Vyvrael-0.4.0-D2N300-calb4` (against D2N230) | 40 | `3662e00c93871ebd30bcc4c1de3fdd3baa41d3455ebd6483c44c32ca96e63597` |
  | `h2h-Vyvrael-0.4.0-D2N230-calb4` (against D2N171) | 40 | `0f39b4105938c63fef3ae3fc05b30c2a80f40d197252e0fe49b3b91d763b1f0d` |
  | `h2h-Vyvrael-0.4.0-D2N171-calb4` (against D2N112) | 40 | `e94431ecf5db723966a637efc0559659f4cc7f5642b10547f50521139c53e55e` |
  | `h2h-Vyvrael-0.4.0-D2N112-calb4` (against D3N151) | 40 | `fc1a89c8031f32dc82f02d00cc235f6fe2bb6de7ff67d805ff9ee6c1eb49e394` |
  | `h2h-Vyvrael-0.4.0-D3N151-calb4` (against D3N90) | 40 | `29b6a7c62f572028fc499ca8ff3d023310f431d6292a3d60a3f81c59c70f6f13` |
  | `h2h-Vyvrael-0.4.0-D3N90-calb4` (against D3N20) | 40 | `17db9903d6e0c3ce93419d28bd3547af28c6884e9f32a785b117355e521d606e` |
  | `h2h-Vyvrael-0.4.0-D3N20-calb4` (against D4N60) | 40 | `c6eace69c80a85e07142aee458240061ba268b27c0d57574f647d4d9cdff8fcc` |
  | `h2h-Vyvrael-0.4.0-D4N60-calb4` (against D4N10) | 40 | `924b3d8754701bdbb60d5789fb7cdd002836f1f2ac55216f30a6971094234dab` |
  | `h2h-Vyvrael-0.4.0-D4N10-calb4` (against D5N40) | 40 | `9e2904d4c6fe69bece1947c8fa8c5babc2c93b4c901c8763c38eef3a63e58e3e` |
  | `h2h-Vyvrael-0.4.0-D5N40-calb4` (against D5N5) | 40 | `d607ccf4696747b2ea250ef4424d12da8229a3b4160228502a6a07b7fede0f52` |
  | `h2h-Vyvrael-0.4.0-D5N5-calb4` (against D6N30) | 40 | `44b51d301f413c3aa8b8771026e1140e4485d576570a8bf414af08979b2974fc` |
  | `h2h-Vyvrael-0.4.0-D6N30-calb4` (against D6N5) | 40 | `abd19c45a82a3d5d25d0609448bcfb5b34910d669a50e0570b328dc146a04d72` |

### Calibration of `UCI_Elo` for 0.6.0 (2026-12-27)

The search's numbers were tuned in milestone 11, which changes how some
settings of `UCI_Elo` play. So the thirteen weakenings were played again,
with the design of the calibration above: the same weakenings, opponents,
rounds, seeds and time control, against Ladder Baseline 4.

- **Build:** an `avx2` build of `dev-dd49b4f`, whose engine source is that
  of `main` at `6997b09` (SHA-256
  `8d632122ed640b0d8f89d7b91226ebcd9f99492006ae9a90a6e69431b8ea0597`). Its
  table is still 0.5.0's, so each point was selected by its old number.
- **Date / host:** 2026-12-27, the Windows workstation, about 2 hours 50
  minutes; `scripts/windows/match.ps1` through a local run script that
  checked the SHA-256 of the build and of Baseline 4's PGN first. Another
  program used a little over one of the 16 processor threads when the run
  began.
- **Settings and opponents:** as above (10+0.1, `-Deterministic`, 20 rounds
  of two games, concurrency 6).
- **Games:** 30 matches, 4,880 games. No illegal move, crash, disconnect,
  stall or loss on time. In a few logs `cutechess-cli` ended an engine's
  process that was slow to quit after its game; no game was affected.
- **Ordo:** `scripts/windows/rate.ps1` over Baseline 4's PGN and the 30 new
  ones, Stockfish 19 = 0. Output `rel060-calibration-2026-12-27-1203-ratings.csv`
  (SHA-256
  `a8acd8119dc03214c4d91e9a36519317db5cee1238c674e428c69f5ab01f4fbf`), kept
  locally.

The number is the Ordo rating plus 3,500, rounded to tens:

| Point | Plies / cp | Ordo | Error | Points / games | Number | In 0.5.0 |
| --- | --- | --: | --: | --- | --: | --: |
| D2N300 | 2 / 300 | -2,671.7 | 118.3 | 27.0 / 200 | 830 | 850 |
| D2N230 | 2 / 230 | -2,511.6 | 112.2 | 74.5 / 240 | 990 | 980 |
| D2N171 | 2 / 171 | -2,401.1 | 111.3 | 88.5 / 240 | 1100 | 1080 |
| D2N112 | 2 / 112 | -2,286.0 | 110.5 | 110.0 / 240 | 1210 | 1210 |
| D3N151 | 3 / 151 | -2,176.8 | 108.3 | 129.5 / 240 | 1320 | 1350 |
| D3N90 | 3 / 90 | -2,039.5 | 104.2 | 232.0 / 560 | 1460 | 1480 |
| D3N20 | 3 / 20 | -1,792.9 | 103.5 | 361.0 / 560 | 1710 | 1690 |
| D4N60 | 4 / 60 | -1,807.3 | 103.7 | 190.5 / 400 | 1690 | 1700 |
| D4N10 | 4 / 10 | -1,690.5 | 102.8 | 242.0 / 400 | 1810 | 1830 |
| D5N40 | 5 / 40 | -1,580.3 | 102.2 | 282.0 / 400 | 1920 | 1880 |
| D5N5 | 5 / 5 | -1,515.0 | 101.8 | 410.5 / 640 | 1990 | 1960 |
| D6N30 | 6 / 30 | -1,495.7 | 102.5 | 416.5 / 640 | 2000 | 1980 |
| D6N5 | 6 / 5 | -1,429.9 | 103.1 | 438.5 / 600 | 2070 | 2030 |

- **Every number is within 40 of 0.5.0's,** well inside the errors.
- **Range and default:** 830 to 2070, and the default moves from 1360 to
  1330, which plays exactly the same weakening (three plies, 147
  centipawns). The maintainer approved the table on 2026-12-27.
- **Three and four plies now overlap.** D3N20 rates 14.4 points above D4N60,
  where it was 4.9 below. The errors are over 100, and D4N60 won their
  match by 18 to 16 with 6 draws, so the two are level and their order is
  not known. Within each depth the ratings rise as before. The deeper
  depth plays the ratings both cover, so 1690 to 1710 play four plies.
- **Full-strength play is unchanged:** the bench counts 1,235,925 nodes
  with the new table, as before it.
- **The two Stockfish rungs:** Stockfish 19-1320 is at -2,432.7 and
  Stockfish 19-1500 at -2,146.4.
- **Not measured:** `UseNNUE` off. Full strength was measured the same day
  ([results-0.6.0.md](testing/results-0.6.0.md)).
- **SHA-256 of the PGNs** (not committed; kept locally with their notes):

  | File (`2026-12-27-...`) | Games | SHA-256 |
  | --- | --: | --- |
  | `gauntlet-Vyvrael-0.6.0-D2N300-calb6low` | 160 | `76adef25a9becca3d6c47e39c647a2e3751b704346f5f4d66e8308cb42f58a2c` |
  | `gauntlet-Vyvrael-0.6.0-D2N230-calb6low` | 160 | `f6ac51e1822e60f413f87c8c4b2f224c0df1a01525a9eb5c65c3f786807c1d8e` |
  | `gauntlet-Vyvrael-0.6.0-D2N171-calb6low` | 160 | `d997ad88a6fd083384a20d24ba40997d41a030773f0037e3ced604cd0978aad5` |
  | `gauntlet-Vyvrael-0.6.0-D2N112-calb6low` | 160 | `7b21c49016e8b992ee58a11696169cf7e1d655644505f189eb54fda8dccc45b2` |
  | `gauntlet-Vyvrael-0.6.0-D3N151-calb6low` | 160 | `14ee1a2519a033578da8d81eb131a2d5cd017ccedb7c8e807d7942e1b69190ab` |
  | `gauntlet-Vyvrael-0.6.0-D3N90-calb6low` | 160 | `607950d7359e8ccdca090356bf501aaf076f853cdd3496a71a3f9c2a9e34d72a` |
  | `gauntlet-Vyvrael-0.6.0-D3N90-calb6high` | 320 | `a9bf36b9358f7d15e84f41be4b2eb9f020a2cddf5ccd0d1b26691a07d9d1b013` |
  | `gauntlet-Vyvrael-0.6.0-D3N20-calb6low` | 160 | `3e21b1385c944ffc479266ca0d5dd30064e96061736dc8f7b4d0dcb24ac82bf0` |
  | `gauntlet-Vyvrael-0.6.0-D3N20-calb6high` | 320 | `57fa35313eb80ce362526855dcf1f9103a6eeb34a866e8ffcede199b4e74cd6c` |
  | `gauntlet-Vyvrael-0.6.0-D4N60-calb6high` | 320 | `78013cd634c29f817df2ff063c19300099afdb5dcd63dd7bd50d03bf9dec684b` |
  | `gauntlet-Vyvrael-0.6.0-D4N10-calb6high` | 320 | `93ee5d96a2cd3785f77796b3c133d7bce9af77bceb16429be1155b63fe6f2e66` |
  | `gauntlet-Vyvrael-0.6.0-D5N40-calb6high` | 320 | `c254c73c2b03a94b18c63d49c81f7808a43a307a00ef0fc7fd4ac956290bd07c` |
  | `gauntlet-Vyvrael-0.6.0-D5N5-calb6high` | 320 | `73e41a358f4dc0380acb6eebb76a8673430b418522af4d25b9f5c7f64321e6e3` |
  | `gauntlet-Vyvrael-0.6.0-D5N5-calb6top` | 240 | `b261169f8953314c71f24d4f35b0bf48c1d45fc5dd6ad2d9cc0c1ad1f4c4b514` |
  | `gauntlet-Vyvrael-0.6.0-D6N30-calb6high` | 320 | `b34edcc434ed7544f8b2606a98286c1105d74eb6ba96e0fed89610c0a4cee235` |
  | `gauntlet-Vyvrael-0.6.0-D6N30-calb6top` | 240 | `140b4e94ab6d5470a1e9598ebd87afd0125700a85ea1b324488eed2e5a3d9a3b` |
  | `gauntlet-Vyvrael-0.6.0-D6N5-calb6high` | 320 | `9f931a982207565843466e38668466f2874ad51eaad458f2a480fe18e5d86d82` |
  | `gauntlet-Vyvrael-0.6.0-D6N5-calb6top` | 240 | `8706b0603865a5336ae690ac7060cc90aaf291e7e85259df90ee4e1b078235c0` |
  | `h2h-Vyvrael-0.6.0-D2N300-calb6` (against D2N230) | 40 | `65b9ac5432c42620c638f6cf17f8583268cd9ed53adf06f2afc2cf08b662b600` |
  | `h2h-Vyvrael-0.6.0-D2N230-calb6` (against D2N171) | 40 | `21504c5f739c703f83404de4671eaadd6a0801a81d1361a4fdd59354d1bcd1e9` |
  | `h2h-Vyvrael-0.6.0-D2N171-calb6` (against D2N112) | 40 | `e23cd194b84188cfa4100d975991ada6892e9dd93ecc8bc4dac7fb115f32e698` |
  | `h2h-Vyvrael-0.6.0-D2N112-calb6` (against D3N151) | 40 | `7c69854daa19d1ba4c3b2d4f3f60afc9436775a4faf51aae5f45df904132adc3` |
  | `h2h-Vyvrael-0.6.0-D3N151-calb6` (against D3N90) | 40 | `d82967e57a7fdcb02585ac80ebb9a393afcd23a5d40766d4456894eab769796c` |
  | `h2h-Vyvrael-0.6.0-D3N90-calb6` (against D3N20) | 40 | `d4fbb65cfc9cd567fc7648600d55940b2de9dc6bbf747482522bb35ebdac9a54` |
  | `h2h-Vyvrael-0.6.0-D3N20-calb6` (against D4N60) | 40 | `9fda0cec74b753a3e24fdad45fcbdad6c35e2fb46ad6271359125125ac55601c` |
  | `h2h-Vyvrael-0.6.0-D4N60-calb6` (against D4N10) | 40 | `7ff430a2a472806a809c0039ade1709d8d21ce098a24b39a2bdf12358ada2b89` |
  | `h2h-Vyvrael-0.6.0-D4N10-calb6` (against D5N40) | 40 | `b53f2e52b3f4927513806b9035bbc4e2a3b7a2b19cd8e5e7401a8988d50df838` |
  | `h2h-Vyvrael-0.6.0-D5N40-calb6` (against D5N5) | 40 | `7e79ab7f911e2ba63958825d82b942693ed17171d1d59d09d6e4e4b6f772f368` |
  | `h2h-Vyvrael-0.6.0-D5N5-calb6` (against D6N30) | 40 | `5516c4bd0a45f3af7ef3c688efb161893abf64a86d91585caeef63b327e19a5e` |
  | `h2h-Vyvrael-0.6.0-D6N30-calb6` (against D6N5) | 40 | `12fd46fae2a93485e3e7a42960387da11f247ec7caeb553903f715a884c6e088` |

### `UCI_Elo` checked after queued task 2 (Windows workstation, 2026-11-29)

Queued task 2 made the search about 55% faster without changing a node
count, so a weakened setting plays the same moves as before, only sooner
or one pass deeper when its last pass did not fit in the time. The top
setting, 1670 (six plies, 5 centipawns), is the one that could gain: it
was the only one that missed its depth in a few percent of moves. An
`avx2` build of `9087760` played it in the gauntlet of 0.2.0's D6N5, with
the same openings (`-Seed 20261204`) and opponents, 320 games, rated with
Baseline 3's games:

| Build | Score /320 | Rating | On the scale | Six plies reached |
| --- | --: | --: | --: | --- |
| `Vyvrael 0.2.0-D6N5` (the calibration) | 130.0 | -1,830.1 | 1,670 | 96.8% of moves |
| `Vyvrael dev-9087760-D6N5` | 135.5 | -1,827.8 | 1,672 | 99.6% of moves |

The setting rates where it was calibrated, well within the noise, so the
table is left unchanged. The lower settings were not played again: they
reached their depth in nearly every move already. Full detail, and the
full-strength measurement of the same build (59.1% against 0.2.0 in 400
games), in
[`results-dev-9087760.md`](testing/results-dev-9087760.md).

### Soak test (Windows workstation, 2026-11-22)

A check that games run cleanly at very different speeds: no illegal move,
crash, stall or loss on time by Vyvræl. It is not a strength match, and
its scores are not quoted.

- **Time controls in seconds,** as `cutechess-cli` counts them: 1+0 (one
  second a side), 3+2 (three seconds a side plus two a move) and 60+0 (one
  minute a side).
- **Build:** the then-current build, `vyvrael-dev-a874077.exe` (engine code
  of `a874077`), run by the maintainer with `match.ps1` from the clean commit
  `a39ecf3`, 12:37 to 13:29 UTC. Set up as the Lichess bot runs it:
  `Variety=10`, with `Seed=20261126` fixed so that the `Variety` choices
  repeat (the games themselves are not exactly reproducible: the depth
  each move reaches depends on the clock); `Move Overhead` left at its default of 30 ms, harsher than the
  bot's 100.
- **Opponents:** Stockfish 19-1800, Rodent IV-2000 and `Vyvrael 0.1.0-a2`,
  Hash 64, one thread, `UHO_Lichess_4852_v1.epd` (`-Seed 20261126`).

| Time control | Games | PGN SHA-256 (not committed) | Vyvræl: illegal moves, crashes, stalls | Vyvræl: lost on time | Others: lost on time |
| --- | --: | --- | --: | --: | --: |
| 1+0 | 204 | `03d0db8331e2bc14191b97bc2aa9e63dd4eb4383d458d1b361a3860a1cc384a5` | 0 | **1** | 14 (all Rodent IV-2000) |
| 3+2 | 60 | `c5a81e52b298b216eae901717a3808974e4033506a3821ca2b7e5265b7fc2cee` | 0 | 0 | 0 |
| 60+0 | 60 | `ffdfc5c83a1c66f108a4f05bb4907f6713f7a475c8808a3443dbcc6cc54052f3` | 0 | 0 | 0 |

`cutechess-cli` ended no engine process by force in these runs.

**The one time loss** (1+0, Stockfish 19-1800 against Vyvræl, which
played Black) came in a 124-move game that never reached a draw
adjudication: Vyvræl's score was within the rule's 20 cp only on isolated
moves after move 34, never ten in a row, and +0.3 or more for its last
45 moves. Vyvræl spent its whole second over its 123 moves, the last
dozen at about a millisecond each (depth 2 or 3), and ran out. It is not
known issue KI-10: no move was slow. It is the time allocation: without an
increment that build kept spending at least a millisecond a move, so a
long enough game at a tiny time control ran the clock out. (Since the
preparation branch a clock at or below the overhead gets no planned
time.) This was
recorded as known issue KI-12, kept after 0.2.0 as an accepted limit
(see the next section). The Lichess bot is not exposed to it: its
games all have an increment of at least two seconds (see LICHESS.md).

**Result:** no illegal move, crash or stall at any time control. One loss
on time at 1+0, explained above and recorded as KI-12, none at 3+2 or
60+0.

### Move Overhead taken off first: measured and dropped (Windows workstation, 2026-11-29)

The second half of KI-12 took `Move Overhead` off the clock before the
time was shared out (`4d7125f`), so that a game without increment kept
its reserve longer. It cost a thirtieth of the overhead on every move: a
millisecond at the default. Builds `avx2`, Hash 64, one thread, 6 games
at once, `UHO_Lichess_4852_v1.epd`; the head-to-head runs with `-Seed
20261130` and 200 rounds. Base `2412d5f` is `main`; `4d7125f` adds the
overhead change alone; `d696056` adds the two KI-10 fixes on top.

| Run | Test against base | Games | Score (test) | Elo (test) | Lost on time: test / base | PGN SHA-256 (not committed) |
| --- | --- | --: | --: | --: | --: | --- |
| SPRT [-10, 0], 10+0.1 | `d696056` / `2412d5f` | 8,410 | 2881 - 2931 - 2598 | -2.1 +/- 6.2, H1 accepted | 0 / 0 | `a0acd2ab4d865f84829ef416b2b5b4480f8256f57c9ce74b9ca27d0e114a147a` |
| h2h 1+0 | `d696056` / `2412d5f` | 400 | 148 - 164 - 88 | -13.9 +/- 30.1 | 0 / 0 | `ebe727c562008fd95719960220147e4b2a170cd56b70d8e7f5f40c75bfe80b29` |
| h2h 0.1+0 | `d696056` / `2412d5f` | 400 | 102 - 270 - 28 | **-155.5 +/- 36.0** | 0 / 14 | `345de3a96f98e9be85de01754e555d947bc52b157be977c8687c3afdfc03e81f` |
| h2h 0.1+0 | `4d7125f` / `2412d5f` | 400 | 87 - 279 - 34 | **-181.7 +/- 36.8** | 0 / 0 | `407c4309b91c8d435a771b9fc6229338efd59aa0c88f8f2cd3efb5b2eaa5e09f` |
| h2h 0.1+0 | `d696056` / `4d7125f` | 400 | 176 - 190 - 34 | -12.2 +/- 32.6 | 0 / 0 | `c095ed0cdf7b86e018c7fd9e14bd41f6ab0e46fed31ce80e946dce0557d471c7` |

The SPRT ended with 5 games unplayed, hence 8,410 of 8,415. The last two
rows separate the commits: the loss at 0.1+0 is the overhead change's,
and the KI-10 fixes are within noise of nothing. The time losses vary from
run to run: the same base lost 14 games on time in one run at 0.1+0 and
none in the next.

**Why.** At 0.1+0 most of a game is played with 30 to 90 ms on the clock,
where a share is one to three milliseconds, so a millisecond less is a
third or more of the thinking time, and below 60 ms the share became
nothing where it had been a millisecond. The move comments of the first
0.1+0 run show it: the test build searched only one ply on 31% of its
moves 20 to 29 and 80% of moves 30 to 39, the base on 25% and 70%. At 10+0.1
and 1+0 a millisecond is lost in the noise.

**Conclusion.** Without an increment the clock is spent on thinking, on
what the plan cannot see (the first depth, the GUI) and on the reserve,
and only by thinking less can a plan keep the reserve longer. The time
lost on the first depth and in the GUI cannot be planned away, so at a
clock of a second or less a long enough game can still run out; on
`main` the plan alone never runs it out. The change was reverted, and
KI-12 stays in the Known issues table as this limit of any plan, with
no fix planned.

### A very long first depth, before and after (Windows workstation, 2026-11-29)

The figures that UCI.md, the changelog and the code quote for KI-10. The
position has nine queens a side (`qqqqkqqq/qq6/8/8/8/8/QQ6/QQQQKQQQ w - -
0 1`); the engine got `go movetime 50` through the UCI protocol, with the
default `Move Overhead` of 30 ms, and the time is from `go` to
`bestmove`. Builds `avx2`: `2412d5f` is `main` (0.2.0's search),
`d696056` has the two KI-10 fixes.

| Search | `2412d5f` | `d696056` |
| --- | --- | --- |
| Full strength, three runs | 288, 292 and 313 ms | 34, 34 and 36 ms |
| `UCI_LimitStrength`, `UCI_Elo` 1670, one run | 123 s, 234,482,516 positions, depth 1 | 33 ms, 65,536 positions, depth 0 |

The fixed build answers at its first look at the clock, 65,536 positions
in: about 32 ms at this machine's speed, so "some tens of milliseconds"
in UCI.md. Both play `c1c8`. The
Lichess bot is not exposed to it: its games all have an increment.

### What the endgame tablebases cost (Windows workstation, 2026-12-22)

Build `avx2` of `b436bb4`, one search at a time, nothing else running.

- **Without a path:** `bench` seven times, in turn with `main`
  (`0aae8ee`): a median of 3,541,981 nodes a second (3,496,031 to
  3,613,650) against 3,562,144 (3,514,348 to 3,611,266). The difference is
  within the spread, and the node counts are the same.
- **Opening** the 290 files of 3 to 5 pieces: about 60 ms, and 30 MiB of
  memory. The rest of a file is read when it is asked for.
- **In the search:** six endings of 6 to 8 pieces, 1.5 seconds each with
  `Hash` 64, run twice: 3.03 million nodes a second with the tables
  against 3.66 without (17% fewer), at 59,000 tablebase hits a second. So
  a hit cost about 3 microseconds, with the files on an SSD and already in
  the system's file cache; a first read from a slow disk costs far more.
  The depth reached was higher in five of the six positions and one ply
  lower in the other.
- **Played out:** 3,201 games from random positions of 3 to 5 pieces, the
  engine on both sides at depth 3, the fifty-move clock starting anywhere
  from 0 to 80. python-chess checked every move against the tables: no
  move gave a result away, and every game ended as the tables said. The
  last 1,040 are of this build, the others of builds before the review's
  two fixes.
- **In play:** the SPRT of the tables on against off, [-5, 0] at 10+0.1,
  accepted H1 after 7,315 games (run `d152567991f5` in
  [sprt-history.md](testing/sprt-history.md)): no loss, and no gain
  claimed. No game was lost on time, and no engine crashed or made an
  illegal move.

Not measured on the Linux machine yet.

### Smoke test of the scripts (Windows workstation, 2026-11-22)

`match.ps1` and `rate.ps1` were run for real once in each mode, at the
settings above with `-Seed 1` and `-Label smoke`, from the clean commit
`d7f05b3`. The current build was byte for byte 0.1.0-alpha.2 (SHA-256
`1b0d518f…c81ad3`, the release asset), since no engine code had changed
since then, so the published exe stood in for it.

| Run | Games | What it showed |
| --- | --- | --- |
| `sprt`, alpha.2 against alpha.1, 10 rounds | 20 | Ended undecided at the round cap (LLR −0.129), as 20 games must; the notes say so in words. |
| `h2h`, alpha.2 with `-TestOption UCI_LimitStrength=true, UCI_Elo=1500, Seed=1` against alpha.1, 5 rounds | 10 | The options reached the limited build only, and the notes list them for each build. |
| `gauntlet`, alpha.2 against Vice 1.1 and Rustic Alpha 1.5, 5 rounds | 20 | Opponents and their options came from the engine list, which was copied beside the notes byte for byte. |
| `rate.ps1` over the `sprt` and `h2h` games, anchored on alpha.1 | 30 | A table, a CSV and the order. |

Every run's notes had the commit marked clean, each engine's file and
SHA-256, the right game count and the PGN's SHA-256. No game was lost on
time or by a crash; every game ended by mate, adjudication or a drawing
rule. The only warnings in the logs were cutechess-cli's "Rustic Alpha
1.5 doesn't have option Hash", which is harmless: `-each` offers a hash
size to every engine, and that version has none. These are too few games to say anything about
strength, and no rating from them is quoted anywhere.

Rating all three files together failed, and rightly: Vice 1.1 won all ten
of its games, so Ordo found a group linked to the rest by wins only (see
"Pitfalls"). `rate.ps1` stopped with Ordo's status. Ordo had already
created the two output files, which stay behind empty; that is recorded as
known issue KI-13 in `ROADMAP.md`.

### Results from different machines

Results from the Windows workstation and the Linux machine are **never
compared**, and are never merged into one rating. The same build reaches
different depths on them (the Linux machine is several times slower per
core), so its rating would differ although the engine is the same, and
the difference says nothing about the engine. Strength is measured on the
Windows workstation, where the ladders were played; the Linux machine runs
the Lichess bot and checks that builds work there. What does carry across
machines: the bench node count (it must be equal everywhere), perft
counts, test results, and whether games complete without failures.

### Pitfalls

- **XBoard-only engines cannot start from FEN openings.** TSCP and
  Micro-Max were dropped from the baseline for this reason: every game
  began from an EPD position they could not set up, so the run was invalid.
  Only UCI engines belong in a match that uses the opening file.
- **Ordo cannot rate across one-way results.** If a player (or a group)
  only won, or only lost, against the rest, Ordo reports "Database is not
  well connected" and stops, whichever anchor is given, even after it
  drops the player with a perfect score. `-g FILE` shows the groups. Give
  such a pairing more games, choose opponents closer in strength, or
  leave those games out of the rating; do not force it with `-G`.
- **An undecided SPRT is not a pass.** Raise the round cap and run again,
  or treat the change as unproven.
- **Do not compare across machines.** A build measured on the workstation
  and one measured on the Linux machine have not been compared.
- **Watch the log for time losses and crashes.** `-recover` keeps the match
  going, so a build that crashes still produces a result; the PGN's last
  comment of each game says how it ended.
- **`--deterministic` (`-Deterministic`)** sets `Seed=822286742` (the
  project's default seed, `0x31031996`) and `Variety=0` on the Vyvræl
  builds. Both are already what a match needs: `Variety` is 0 by default and
  full-strength play then draws no random numbers, so the switch only
  writes that down in the command. Never run a strength match with
  `Variety` above 0. (`--seed N` is a different thing: the seed of the
  opening order, `-srand`.)
- **`--test-option NAME=VALUE` (`-TestOption`)** gives the build under
  test a UCI option, `option.NAME=VALUE` in the command; repeat it for more
  (in PowerShell: `-TestOption "UCI_LimitStrength=true","UCI_Elo=1500"`).
  `--base-option` (`-BaseOption`) does the same for the base build in
  `sprt` and `h2h`; a gauntlet opponent's options come from the engine
  list. This is how a limited Vyvræl is measured, for example when
  calibrating `UCI_Elo`. `Threads` and `Hash` are refused (the script sets
  one thread and `--hash`), as are `Seed` and `Variety` next to
  `--deterministic`, an option given twice, anything but printable ASCII
  (a line break would put a second command into the engine's input),
  quotes, and a value ending with a backslash (Windows PowerShell 5.1
  passes one on wrongly). `match.sh` refuses `;` in an option;
  `match.ps1` splits a string at `;` into several options, as it does
  opponents. The notes list each build's options.

## Test suites

```sh
cargo run --release -- suite <file> (--depth N | --nodes N | --movetime MS) [--repair]
```

searches every position of an EPD file and says whether the move found is
the one the file asks for:

```
1 back rank: solved, played a1a8 (bm Ra8+)
2 quiet move: failed, played e2e4 (bm Nf3; am e4)
4: skipped, no bm or am operation
solved 1 of 2 positions (1 line skipped)
```

- A line of the file is a position (the first four fields of a FEN) and
  operations: `bm` lists the best moves, `am` moves to avoid, `id` names
  the position. A position is **solved** when the move played is one of
  the `bm` moves, if there are any, and none of the `am` moves. Moves are
  in standard algebraic notation, read forgivingly (see
  `movegen::find_san_move`).
- Each position gets a new full-strength search, with the network that
  comes with the engine, with exactly one limit: a
  depth, a node count, or a time in milliseconds. **With a depth or a node
  count the output is the same on every run and machine**, so two builds
  can be compared line by line; a time is what published results use, but
  varies with the machine, and a first depth of ordinary length is
  finished whatever the time.
- **A line that cannot be used is skipped, said so, and counted:** not a
  position the engine accepts (positions are read as strictly as any
  FEN), no `bm` or `am`, or a move that is not exactly one
  legal move of the position. With `--repair` a castling right whose
  king or rook is not at home, or an en passant square no double push
  explains, is dropped instead (as `Position::from_fen_repaired` does):
  the line ends with `; repaired:` and what was dropped, and the last
  line counts the repaired lines (`..., 1 repaired)`). Other files'
  stale castling rights are the usual case. Results are of the positions that loaded.
  Blank lines and lines starting with `#` are passed over.
- Time and nodes go to stderr. Status 1 means the file could not be read,
  2 that the command line was not understood.
- Scores some suites give per move (in a comment operation) are not read:
  a position is solved or not.

**What a suite is for.** It is a sanity check after a change to the
search, in seconds where a match takes hours: it shows that the search
still finds what it found, and which positions changed. **It is not a
measure of strength and replaces no SPRT.** Positions are chosen, not
sampled; a change that solves more of them can lose games, and the other
way round. A count of solved positions is never quoted as how strong
Vyvræl is.

Suites are third-party files: they are never committed (git ignores
`*.epd`), and the ones used are recorded in [DATA.md](DATA.md) with
their source, licence and date. The command takes a path, so they can
live anywhere.

## Tactical test suites from Lichess puzzles

`vyvrael-data puzzles` turns the Lichess puzzle database (a CSV file,
`lichess_db_puzzle.csv.zst`; see [DATA.md](DATA.md)) into an EPD suite
that the `suite` command above runs:

```sh
mkdir -p data
zstd -dc lichess_db_puzzle.csv.zst | cargo run --release -p vyvrael-data -- \
  puzzles - --out data/puzzles-1500-2000.epd --min-rating 1500 --max-rating 2000 --limit 1000
cargo run --release -- suite data/puzzles-1500-2000.epd --depth 8
```

- In the database a puzzle's `FEN` is the position before the opponent's
  move, and `Moves` starts with that move. Each record is the position
  after it, the solver's reply as `bm` (every move that mates, when the
  reply mates: any mate solves it), the puzzle's `id`, and its rating and
  themes in `c0`. Only the first move of the solution is asked for.
- `--min-rating` and `--max-rating` keep a range of puzzle ratings,
  `--themes` (names separated by commas) puzzles with any of them, and
  `--limit` the first N kept, in the file's order: the same file and
  arguments give the same suite. `--repair` reads FENs in the repair mode.
- A manifest of how the suite was made is written beside it.
- As with any suite, the share solved is a check of the search after a
  change, not a measure of strength.

## Reproducible runs

- All non-strength-affecting randomness (Zobrist keys, magic numbers, test
  fixtures) is generated from the fixed seed `0x31031996` and is identical on
  every run and platform.
- Strength-affecting randomness is seeded from system entropy by default
  (`Seed` 0). For a reproducible run set the UCI option `Seed` to any number
  from 1 to 2147483647. The engine logs the seed in use with `info string`
  in reply to `uci` and at every `ucinewgame`, so a run with an entropy seed
  can be reproduced afterwards by giving that number as `Seed`. Two things
  use this randomness: limited-strength play (`UCI_LimitStrength`) and, at
  full strength, `Variety` above 0 in the first 12 full moves. Full-strength
  play with `Variety` 0, the default, uses none.
- **The deterministic guarantee:** one thread, a fixed `Seed`, `Variety` 0,
  and a fixed depth or node count (never a time limit). With these, the
  same commands give the same moves. (With `Variety` above 0 a fixed `Seed`
  and `go depth` still reproduce a game.) `vyvrael bench` is the check that
  full-strength search stays deterministic: its node count is the same on
  every run.
- **Multithreaded search is not bit-for-bit deterministic**, whatever the
  seed: thread scheduling changes the order in which shared tables are
  written. Regression tests and performance comparisons therefore use one
  thread.

## Reading results

- `cargo test` prints one `test result:` line per test binary; any `FAILED`
  line is a regression.
- A failing test is fixed by fixing the code. Tests are never weakened,
  skipped or deleted to get a green run.
