# Dependencies

Every dependency is recorded here **before** it is added, with its licence
and the reason it is needed. Each dependency is added in its own commit.

## Policy

- The project is GPL-3.0-or-later. A dependency's licence must be compatible
  with that (for example MIT, BSD, Apache-2.0, Zlib, ISC, Unlicense, MPL-2.0,
  LGPL, GPL-3.0-or-later). Check the licence in the crate's own repository,
  not only its crates.io metadata.
- The engine crate (`vyvrael`) aims for **zero** dependencies. Anything heavy
  belongs in a tool crate.
- Our own code draws no randomness from the `rand` crates: it comes from
  the in-house `rng` module (see [ARCHITECTURE.md](ARCHITECTURE.md)). The
  trainer brings `rand` for its own weight initialisation (see
  `vyvrael-train` below); nothing of ours calls it, and it is in no other
  crate of the workspace.

## Engine crate: `vyvrael`

None.

## Ported code (part of the engine crate)

Code written here after someone else's, whose licence asks for its notice.
It is not a dependency: nothing is linked or fetched.

| Files | After | Licence |
| --- | --- | --- |
| `src/syzygy/`: `index.rs`, `squares.rs`, `pairs.rs`, `table.rs`, `probe.rs` | `tbprobe.c` of [Fathom](https://github.com/jdart1/Fathom), commit `c9c6fef0dddc05d2e242c183acf5833149ab676d` (2025-12-24), read 2026-12-22 | MIT; the port as a whole is GPL-3.0-or-later |

Fathom's notice:

```text
Copyright (c) 2013-2018 Ronald de Man
Copyright (c) 2015 basil00
Modifications Copyright (c) 2016-2024 by Jon Dart

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
## Tool crate: `vyvrael-data`

| Crate | Version | Licence | Used by | Why it is needed |
| --- | --- | --- | --- | --- |
| `vyvrael` | the workspace's (a path dependency) | GPL-3.0-or-later | `vyvrael-data` | The engine crate of this project: positions, move generation, SAN and EPD. A tool may depend on the engine, never the other way round. Added in milestone 8 (2026-12-01). |

No third-party crate: Lichess's compressed files are piped in through
`zstd -dc` rather than read with a zstd crate (the maintainer's decision
for milestone 8, 2026-12-01).

**Copied constants (not a crate).** `tools/vyvrael-data/src/random64.rs`
holds the 781 numbers of Polyglot's `Random64`, which every Polyglot
book hashes positions with, so a book is only readable with exactly
these. They come from PolyGlot by Fabien Letouzey (GPL-2.0-or-later) and
are published with the format's description, "PolyGlot opening book
format" by H.G. Muller (<http://hgm.nubati.net/book_format.html>). The
copy was generated on 2026-12-01 from `POLYGLOT_RANDOM_ARRAY` of
python-chess 1.11.2 (GPL-3.0-or-later, as `pip show chess` reports it),
already installed on the Windows workstation, after checking that its
keys for the nine test positions of the format's description are the
published ones; the table's test pins its two ends, checks that all 781 values are
distinct, and pins two sums of all
its values, and the key tests check the same nine keys against it. Both
licences are compatible with GPL-3.0-or-later.

## Tool crate: `vyvrael-train`

| Crate | Version | Licence | Used by | Why it is needed |
| --- | --- | --- | --- | --- |
| `bullet_lib` | 1.0.0, from `https://github.com/jw1912/bullet` at commit `d8a6bee2654fa47c2ac826a5562d72287d703016` (2026-11-27), a git dependency pinned by `rev` | MIT | `vyvrael-train` | The NNUE trainer (the maintainer's decision for milestone 9): the network's training on a GPU, which is not something to write in-house. Added on 2026-12-04 with no GPU feature, so it builds without a GPU's SDK; the crate's own feature `rocm` turns on `bullet_lib/rocm` for a build that can train (it needs AMD's HIP SDK, which is not a crate and is not redistributed here; see `docs/NNUE.md`, "Trainer route"). |
| `vyvrael` | the workspace's (a path dependency) | GPL-3.0-or-later | `vyvrael-train` | The export writes the engine's net file with the engine's own `Network`, so the format and its overflow check are in one place; the training configuration takes the input and hidden sizes, the quantisation (`QA`, `QB`), the scale and the default seed from it, so the trainer and the engine cannot disagree on them. |
| `vyvrael-data` | the workspace's (a path dependency, for tests only) | GPL-3.0-or-later | `vyvrael-train`'s tests | `tests/records.rs` compares the records `vyvrael-data records` writes with what the trainer's own reader makes of the same lines; `tests/export.rs` takes its random opening positions from `vyvrael-data`'s `datagen::opening`. |

**What `bullet_lib` brings.** Three more crates of the same repository
at the same commit, all MIT (the `LICENSE` file at the repository's
root, read at that commit): `bullet-compiler`, `bullet-gpu` and
`bullet-trainer` 0.1.0. And 64 crates from crates.io, pinned with their
checksums in `Cargo.lock`, which is committed: 45 are compiled into the
tool (`libc` on Linux only, the rest on Windows and Linux alike), and
the other 19 are in the lock file without being built here, because a
dependency names them for another target (WebAssembly, WASI, UEFI,
SPIR-V) or for an optional feature that nothing turns on (`getrandom`
0.4.3 with its `r-efi` 6.0.0, and `memchr`). The split is as
`cargo tree` gives it for the Windows and the Linux target. The versions are those cargo resolved on
2026-12-04; cargo does not use bullet's own lock file.

| Licence (as each crate's manifest states it) | Built into the tool on Windows and Linux | In `Cargo.lock`, not built here |
| --- | --- | --- |
| MIT OR Apache-2.0 | `anyhow` 1.0.105, `arrayvec` 0.7.9, `autocfg` 1.5.1, `bitflags` 2.13.2, `cfg-if` 1.0.5, `equivalent` 1.0.3, `getrandom` 0.3.4, `half` 2.7.1, `hashbrown` 0.17.2, `indexmap` 2.14.2, `libc` 0.2.191 (Linux only), `num-traits` 0.2.19, `ppv-lite86` 0.2.21, `proc-macro2` 1.0.107, `quote` 1.0.47, `rand` 0.10.4, `rand` 0.9.5, `rand_chacha` 0.9.0, `rand_core` 0.10.1, `rand_core` 0.9.5, `rand_distr` 0.6.0, `rand_xoshiro` 0.8.1, `serde` 1.0.229, `serde_core` 1.0.229, `serde_derive` 1.0.229, `serde_spanned` 0.6.9, `syn` 2.0.119, `syn` 3.0.10, `thiserror` 2.0.21, `thiserror-impl` 2.0.21, `toml` 0.8.23, `toml_datetime` 0.6.11, `toml_edit` 0.22.27, `toml_write` 0.1.2 | `bumpalo` 3.20.4, `futures-core` 0.3.34, `futures-task` 0.3.34, `futures-util` 0.3.34, `getrandom` 0.4.3, `js-sys` 0.3.107, `pin-project-lite` 0.2.19, `rustversion` 1.0.23, `wasm-bindgen` 0.2.130, `wasm-bindgen-macro` 0.2.130, `wasm-bindgen-macro-support` 0.2.130, `wasm-bindgen-shared` 0.2.130 |
| MIT | `bulletformat` 1.8.0, `libm` 0.2.16, `oorandom` 11.1.5, `raw-cpuid` 11.6.0, `viriformat` 2.0.1, `winnow` 0.7.15 | `crunchy` 0.2.4, `slab` 0.4.12 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | none | `r-efi` 5.3.0, `r-efi` 6.0.0 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | none | `wasip2` 1.0.4+wasi-0.2.12, `wit-bindgen` 0.57.1 |
| BSD-2-Clause OR Apache-2.0 OR MIT | `zerocopy` 0.8.66, `zerocopy-derive` 0.8.66 | none |
| Unlicense OR MIT | none | `memchr` 2.8.3 |
| AGPL-3.0 | `montyformat` 0.9.2 | none |
| GPL-3.0 | `sfbinpack` 0.6.5 | none |
| (MIT OR Apache-2.0) AND Unicode-3.0 | `unicode-ident` 1.0.27 | none |

**How the licences were checked (2026-12-04).** For every crate above,
the licence its manifest states was read with `cargo metadata`, and the
licence files inside the downloaded crate were read and compared with
it. They agree for 61 of the 64. The three without a licence file:

- `viriformat` 2.0.1 states MIT in its manifest and ships no licence
  text; its repository (`github.com/cosmobobak/viriformat`, the crate's
  owner on crates.io) has no licence file either. The manifest's
  statement is the only one there is.
- `r-efi` 5.3.0 and 6.0.0 state their licence in `README.md` and
  `AUTHORS` instead of a licence file, in the same words as the
  manifest. Neither is built here.

`sfbinpack` (the `LICENSE` file is the GNU General Public License,
version 3; its repository `github.com/Disservin/binpack-rust` says the
same) and `montyformat` (`LICENSE.txt` is the GNU Affero General Public
License, version 3) are the two that are not permissive. bullet links
them for data formats this project does not use. The maintainer
accepted both on 2026-12-04, for the training tool only. Section 13 of
each licence permits the combination: each part stays under its own
licence, except that the AGPL's section 13 (offering the source to
those who use the program over a network) applies to the combination
as a whole. Neither crate says "or later". So `vyvrael-train` as a
built program is under the GPL version 3, with that requirement of the
AGPL on the whole of it; it is a tool run on the maintainer's machine,
not offered over a network and not part of a release. The
engine and `vyvrael-data` link none of this, and a net is data.

Every other crate is under a permissive licence (MIT, Apache-2.0,
BSD-2-Clause, Unlicense, Unicode-3.0) or offers one as a choice, and is
compatible with GPL-3.0-or-later.

Downloaded for this on 2026-12-04: the 64 crates, 7.5 MB, and bullet's
repository, 4.5 MB.

## Build and CI tooling (not linked into any binary)

| Tool | Licence | Why |
| --- | --- | --- |
| Rust toolchain (rustc, cargo, rustfmt, clippy) | MIT OR Apache-2.0 | Build, format, lint, test. Pinned to 1.100.0 in `rust-toolchain.toml` (since 2026-11-23), so local builds, CI and release binaries use the same compiler. |
| `actions/checkout` (GitHub Action, CI and release workflow) | MIT | Check out the repository. Both workflows use v7.0.1, pinned to commit `3d3c42e5aac5ba805825da76410c181273ba90b1`. |
| `actions/upload-artifact` (GitHub Action, release workflow only) | MIT | Pass each build job's binary and its `.sha256` file to the release job. v7.0.2, pinned to commit `cf430e030ddbb5b0abf93d22962f4752f3646cd9`. |
| `actions/download-artifact` (GitHub Action, release workflow only) | MIT | Collect those files in the release job. v8.0.2, pinned to commit `9000827ccba6bdab643e8b6fd33ac0654aef8333`. |
| GitHub CLI `gh` (preinstalled on GitHub's runners, release workflow only) | MIT | Create the draft release (`gh release create`). Not pinned: the runner's copy is used. |

The licences of the three actions and of `gh` are as GitHub reports them
from each repository's licence file (`actions/checkout`,
`actions/upload-artifact`, `actions/download-artifact`, `cli/cli`),
checked on 2026-11-23.

## External programs (run separately, never linked or vendored)

These are programs the project's scripts call. They are not Cargo
dependencies, are not linked into any binary and are not copied into the
repository. `scripts/install_tools.py` installs exactly these versions on
Linux; updating one means changing its pin there and its row here in the same
commit. On Windows the same script installs the same versions of Cute Chess
and Ordo from their official zip archives, pinned in
`scripts/windows_tools.py`: change both pins together.

| Program | Pinned version | Licence | Used for |
| --- | --- | --- | --- |
| Cute Chess (`cutechess-cli`) | v1.5.1, release file checked by SHA-256 | GPL-3.0 | Engine-against-engine matches and SPRT (milestone 6). |
| Ordo | v1.2.6, commit `17eec774f2e4b9fdd2b1b38739f55ea221fb851a`, built from source | GPL-3.0 | Rating lists from match PGN (milestone 6). |
| lichess-bot | 2026.11.16.2, commit `06f4f10b5a5a70549b9fc5f8f759a532723b5dab` | AGPL-3.0 | Running the casual Lichess bot on the Linux machine (since 0.1.0-alpha.1; see [LICHESS.md](LICHESS.md)). |

Licences are as stated by the licence file in each project's own repository
(`COPYING`, `LICENSE.txt` and `LICENSE` respectively), checked on 2026-11-20.
Whether each is "or later" was not checked; it does not matter here because
none of them is linked with or distributed as part of Vyvræl. Running a
separate GPL or AGPL program does not affect Vyvræl's own licence.

lichess-bot installs its own Python packages (`chess`, `PyYAML`, `requests`,
`backoff`, `rich`) into a private virtual environment. Its `requirements.txt`
gives compatible-release ranges, not exact versions, so those packages are
not pinned by this project.

## The website

The site's build uses Python's standard library only. These are the other
programs and the files from elsewhere that it uses. None is part of the
engine.

| What | Version or source | Licence | Used for |
| --- | --- | --- | --- |
| Wrangler | 4.177.0, run through `npx`, not installed | MIT OR Apache-2.0 | Local preview and the maintainer's deploys. |
| Pillow | 13.0.0, only for `website/make_images.py`, run by hand | MIT-CMU | Making the avatar, the icons and the share image. |
| Exo 2, the Latin subset as a variable font | Google Fonts, v26, fetched 2026-12-23 | OFL-1.1 | Body text. Committed in `website/static/fonts/` with its licence. |
| Orbitron, the Latin subset as a variable font | Google Fonts, v35, fetched 2026-12-23 | OFL-1.1 | Headings. Committed in the same place with its licence. |
| Australian Aboriginal flag | designed by Harold Thomas; vector by Trisreed on Wikimedia Commons, as the WebP file of nexxusdrako.au | copyrighted free use | The footer. Credited beside it. |
| Intersex-Inclusive Progress Pride flag | designed by Valentino Vecchietti; vector by Nikki on Wikimedia Commons, as the WebP file of nexxusdrako.au | CC0-1.0 | The footer. Credited beside it. |
| 0RWX AI:X badge | Namtao Productions, <https://0rwx.com/> | CC0-1.0 | The footer. Credited beside it. |

The fonts' licences were read in their `OFL.txt` files in the
`google/fonts` repository on 2026-12-23. The flags' and the badge's licences
are as the design system states them.

## Template for new entries

| Crate | Version | Licence | Used by | Why it is needed |
| --- | --- | --- | --- | --- |
| *name* | *x.y* | *SPDX expression* | *crate* | *reason, and why an in-house alternative was not chosen* |

## Opponent engines of the ladder (Linux and Windows)

The engines of the reference ladder, Ladder Baseline 4: Ladder Baseline
3's (Ladder Baseline 2's less Arasan 26.1-1800, and the eleven added for
Baseline 3), less the names retired for Baseline 4 (listed below the
Linux table), and the engines added for Baseline 4 (the last rows of each
table), as
`scripts/install_tools.py --engines` installs them on Linux and on Windows
(the Windows table follows the Linux one). They are separate programs, run
only as opponents in matches:
none is linked into Vyvræl, vendored or redistributed by this project. The
full pins (addresses, complete SHA-256 digests, build commands and notes)
are in `scripts/ladder_engines.py`, which is the place to change them.
Sources and licences were read on each project's own page or repository on
2026-11-21, for the eleven engines new in Ladder Baseline 3 on
2026-11-22, and for the engines new in Ladder Baseline 4 (the last rows
of each table) on 2026-12-05. The limited entries of the ladder (for example "Stockfish
19-1500") are the same binary with `UCI_LimitStrength` on.

| Engine | Version | Licence | How | Source | SHA-256 of the download |
| --- | --- | --- | --- | --- | --- |
| Stockfish 19 (also limited to 1320, 1500, 1800, 2000, 2200, 2400) | sf_19 | GPL-3.0 | official binary | <https://github.com/official-stockfish/Stockfish> | `9defc0d4e55d49c6...` |
| Arasan 26.1 | v26.1 | MIT | official binary | <https://github.com/jdart1/arasan-chess> | `33c0c4f8f70c3ed5...` |
| Viridithas 20 | v20.0.0 | MIT | official binary | <https://github.com/cosmobobak/viridithas> | `eb53de2fde546f3b...` |
| Reckless 0.9.0 | v0.9.0 | AGPL-3.0 | official binary | <https://github.com/codedeliveryservice/Reckless> | `09ba1634faaffec5...` |
| Stash 37.0 | v37.0 | GPL-3.0 | official binary (popcnt; bmi2 for `pext`) | <https://gitlab.com/mhouppin/stash-bot> | `8643547bfe9505d5...` (`pext`: `70f8935f8e45cefe...`) |
| Princhess 0.22.0 | 0.22.0 | GPL-3.0 | built from official source | <https://github.com/princesslana/princhess> | `a21d53cefdcad7b4...` |
| Weiss 2.0 | v2.0 | GPL-3.0 | built from official source | <https://github.com/TerjeKir/weiss> | `ddcd263e493987bd...` |
| Rodent IV (also limited to 1600, 2000) | 0.33 (commit e8d84c8) | GPL-3.0 | built from official source | <https://github.com/nescitus/rodent-iv> | `db372b48a8ccf22d...` |
| Vice 1.1 | 1.1 (commit 7d4fe19) | MIT | built from official source | <https://github.com/bluefeversoft/vice> | `4bcd7995ab932bd7...` |
| Fruit 2.1 | 2.1 (Debian's original tarball, 2.1.dfsg) | GPL-2.0 | built from source kept by Debian | <https://deb.debian.org/debian/pool/main/f/fruit/> | `9bf6364a15f697ed...` |
| Rustic Alpha 3.0.6 | alpha-3.0.6 | GPL-3.0 | official binary | <https://codeberg.org/mvanthoor/rustic> | `ac385c81fdc42a2f...` |
| CT800 1.46 | V1.46 | GPL-3.0-or-later | built from official source (zip) | <https://www.ct800.net/> | `61647c7146fd8b32...` |
| Blunder 4.0.0 | v4.0.0 | MIT | official binary (zip) | <https://github.com/deanmchris/blunder> | `2c3ad87d3ed70158...` |
| Blunder 5.0.0 | v5.0.0 | MIT | official binary (zip) | <https://github.com/deanmchris/blunder> | `6d78c63bbc7eefa2...` |
| Blunder 7.1.0 | v7.1.0 | MIT | official binary (zip) | <https://github.com/deanmchris/blunder> | `59670c5290e00e8a...` |
| Blunder 7.6.0 | v7.6.0 | MIT | official binary (zip) | <https://github.com/deanmchris/blunder> | `b6e7a29b09df81be...` |
| MinimalChess 0.4.1 | v0.4 | MIT | official binary (zip, self-contained .NET) | <https://github.com/lithander/MinimalChessEngine> | `cf6ea66b0be29cec...` |
| MinimalChess 0.5 | v0.5 | MIT | official binary (zip, self-contained .NET) | <https://github.com/lithander/MinimalChessEngine> | `367baea84b0630c2...` |
| MinimalChess 0.6 | v0.6 | MIT | official binary (zip, self-contained .NET) | <https://github.com/lithander/MinimalChessEngine> | `b1dacf326ae50eb3...` |
| Velvet 1.0.0 | v1.0.0 | GPL-3.0-or-later | official binary (`modern`) | <https://github.com/mhonert/velvet-chess> | `712440e9103f2091...` |
| Inanis 1.0.1 | v1.0.1 | GPL-3.0 | official binary (zip; popcnt, popcnt_bmi2 for `pext`) | <https://github.com/Tearth/Inanis> | `e29d2e0ffad2dad4...` (`pext`: `397b2c76f5774b11...`) |
| Tantabus 1.0.2 | v1.0.2 | MPL-2.0 | official binary (x86-64-v3) | <https://github.com/analog-hors/tantabus> | `01ba05307ea56175...` |
| Tantabus 2.0.0 | v2.0.0 | MPL-2.0 | official binary (x86-64-v3) | <https://github.com/analog-hors/tantabus> | `3ef81dfde621b47f...` |
| Inanis 1.6.0 | v1.6.0 | GPL-3.0 | official binary (zip; popcnt, popcnt_bmi2 for `pext`) | <https://github.com/Tearth/Inanis> | `153c1494673eb8d1...` (`pext`: `8f65b7e388c222ee...`) |
| Wahoo 4.0.0 | 4.0.0 | MIT | official binary (x86-64-v3) | <https://github.com/spamdrew128/Wahoo> | `4dd5b2377714ff36...` |
| Pounce 3.0.0 | v3.0.0 | MIT | official binary (avx2) | <https://github.com/0xflick/pounce> | `706f45dcf658a3e0...` |
| Simbelmyne 1.10.0 | v1.10.0 | GPL-3.0 | official binary (x86-64-v3) | <https://github.com/sroelants/simbelmyne> | `46ebefca31f9af46...` |
| Svart 6 | v6.0.0 | MIT | official binary (x86-64-v3) | <https://github.com/1337crisis/svart> | `e6cdf6af0167545e...` |
| Mantissa 3.7.2 | v3.7.2 | GPL-3.0 | official binary (avx2) | <https://github.com/jtheardw/mantissa> | `d6a7bbe2c362533a...` |
| Carp 3.0.1 | v3.0.1 | GPL-3.0 | official binary (x86-64-v3) | <https://github.com/dede1751/carp> | `5060bda0458dd63e...` |
| Black Marlin 9.0 | 9.0 | GPL-3.0 | official binary (x86-64-v3) | <https://github.com/jnlt3/blackmarlin> | `980bd51860fc1cc6...` |
| Koivisto 9.0 | v9.0 | GPL-3.0-or-later | official binary (avx2-pgo) | <https://github.com/Luecx/Koivisto> | `1c28f937c0dae37e...` |

Licences are as each repository's licence file states them. Arasan's is the
MIT licence with further terms for its GUI, which is not used here. All of
them, and Fruit's GPL-2.0, permit downloading the program or building it
from source for private testing. Tantabus's MPL-2.0 is compatible with the
GPL: its section 3.3 ("Distribution of a Larger Work") lets it be combined
with code under a "Secondary License" (section 1.12: the GPL 2.0, LGPL 2.1
or AGPL 3.0, or any later version), unless the code is marked
"Incompatible With Secondary Licenses" (Exhibit B) or was first made
available under MPL 1.1 or earlier (section 1.5). Neither applies, checked
at v1.0.2 and v2.0.0 on 2026-11-22: no source file has the Exhibit B notice
attached (the copy inside its LICENSE is the licence's own exhibit, which
Mozilla's MPL 2.0 FAQ says does not count), and its LICENSE has been the
MPL 2.0 since it was added. The maintainer accepts GPL-3.0-compatible
licences for opponents (2026-11-22).

Left out on Linux, with the reason:

- **Orion 1.1:** The official site (orionchess.com) offers Windows programs only and the source is not published, so there is nothing to download or build for Linux.
- **Ethereal 12.75:** No official Linux binary exists, and its source does not run when built with a current compiler: the engine crashes at the first `go` (gcc 15.2, 2026-11-21), because it allocates data that it declares 64-byte aligned with `calloc`. Building it would mean patching the engine.

Retired from the installer on both systems (the names stay in the
baselines' records; `--only "<name>"` says why):

- **Arasan 26.1-1800**, from Ladder Baseline 3 on: too weak to tell Vyvræl builds apart (2026-11-22).
- **Arasan 26.1-1500, CT800 1.46-1200, -1500 and -1800, and Nostradamus 0.4**, from Ladder Baseline 4 on: the ladder keeps only the controlled low rungs, Stockfish 19-1320 and -1500 and Rodent IV-1600 and -2000 (the maintainer's decision, 2026-12-05; [proposals/baseline-4.md](proposals/baseline-4.md)). Four of them fell 143 to 447 points whenever `UCI_Elo`'s calibration games were added (0.2.0's, 0.3.0's and 0.4.0's runs), so four games a pairing could not place them, and CT800 1.46-1800 rated below CT800 1.46-1500. Arasan 26.1 and CT800 1.46 stay at full strength. Nostradamus 0.4 was a Windows-only Python program with a PyTorch model that reports no score or depth.
- **Rustic Alpha 1.5 and 2.4**, from Ladder Baseline 4 on: duplicate rungs, each within 30 points of a neighbour in 0.4.0's games (Blunder 4.0.0 and Rustic Alpha 3.0.6) and neither a `UCI_Elo` calibration opponent (2026-12-05). Rustic Alpha 3.0.6 stays, from the same archive.

On Windows every engine of the ladder is installed, all from official
Windows files except Fruit 2.1 (below), and nothing is compiled. Each file
of Ladder Baseline 2's engines was downloaded once on 2026-11-21 and its
SHA-256 compared: the file of the `pext` build is in every case the very
file of Ladder Baseline 2, except Stash, whose Baseline 2 file was its
generic build. The files of the engines new in Ladder Baseline 3 (the last
rows) have no Baseline 2 file to match; each was downloaded on 2026-11-22.
Where a project publishes no digest, the recorded one is what it served
the day it was downloaded.

| Engine | Windows file (`avx2`; `pext` if different) | Licence | From | SHA-256 of the program |
| --- | --- | --- | --- | --- |
| Stockfish 19 (and its six limited entries) | `stockfish-windows-x86-64-universal.exe` in the release zip | GPL-3.0 | GitHub release sf_19 | `45bc8e4969147db9...` |
| Arasan 26.1 | `arasanx-64-avx2.exe`; `arasanx-64-avx2-bmi2.exe`, in `arasan26.1.zip`, with its network and book beside it | MIT | GitHub release v26.1 | `67ff0441343bd5f6...`; `cca0e46c7a1d18d4...` |
| Viridithas 20 | `viridithas-20-win-x86-64-v3.exe` | MIT | GitHub release v20.0.0 | `c7fa86b2b46fe1c3...` |
| Reckless 0.9.0 | `reckless-windows-avx2.exe` | AGPL-3.0 | GitHub release v0.9.0 | `b74ead5648cfa7a7...` |
| Stash 37.0 | `stash-37.0-windows-x86_64-popcnt.exe`; `...-bmi2.exe` | GPL-3.0 | GitLab release v37.0 | `e86edfdafa35416c...`; `7cd0e8bb0bf48e81...` |
| Princhess 0.22.0 | `princhess.exe` | GPL-3.0 | GitHub release 0.22.0 | `7a95e41985483b86...` |
| Ethereal 12.75 | `Ethereal12.75-x64-popcnt-avx2.exe`; `...-pext-avx2.exe` | GPL-3.0 | GitHub release v12.75 | `5e891c6d5f0775ab...`; `22f12797fd43e220...` |
| Weiss 2.0 | `weiss-popcnt.exe`; `weiss-pext.exe`, in the Windows collection zip | GPL-3.0 | GitHub release v2.0 | `c56623c15c777442...`; `5bc2262139ae0712...` |
| Orion 1.1 | `orion64-v1.1-pop-avx.exe` in `Orion-v1.1.zip`, its network beside it | Freeware, closed source (free use, unmodified redistribution) | <https://www.orionchess.com/> | `712ba9848e84c9a7...` |
| Rodent IV (and its two) | `rodent-iv-x64.exe` in `FinalRodent.7z`, its personalities and books beside it | GPL-3.0 | the author's site, <http://pkoziol.cal24.pl/rodent/rodent.htm> (plain HTTP only) | `39c879b2dfdaf025...` |
| Vice 1.1 | `vice11_win32.exe` in `Vice11.zip` (a 32-bit program) | MIT | <https://www.bluefeversoft.com/> | `92827b547b32b7a7...` |
| Fruit 2.1 | `fruit_21.exe` | GPL-2.0 | <https://github.com/Warpten/Fruit-2.1>, commit `09627df` | `7f321a960887af6c...` |
| Rustic Alpha 3.0.6 | `rustic-alpha-3.0.6-win64.exe` in the same zip as on Linux | GPL-3.0 | Codeberg release alpha-3.0.6 | `fa8c651196c05bfd...` |
| CT800 1.46 | `CT800_V1.46_x64.exe` in the same zip as on Linux | GPL-3.0-or-later | <https://www.ct800.net/> | `dc0c1f6e49c56898...` |
| Blunder 4.0.0, 5.0.0, 7.1.0 | `blunder.exe` in the same zip as on Linux | MIT | GitHub releases | `3af0456d...`, `715d196e...`, `f9ac2cf2...` |
| Blunder 7.6.0 | `blunder-windows.exe` in the same zip as on Linux | MIT | GitHub release v7.6.0 | `15c76fe1bf16d1f3...` |
| MinimalChess 0.4.1, 0.5, 0.6 | `MinimalChessEngine.exe` in `MinimalChess.<version>.Windows.zip` | MIT | GitHub releases | `55147a2a...`, `bf1e8a54...`, `99623e8f...` |
| Velvet 1.0.0 | `velvet-v1.0.0-x86_64-modern.exe` | GPL-3.0-or-later | GitHub release v1.0.0 | `338d7d0606dc4009...` |
| Inanis 1.0.1 | `inanis.exe` in the popcnt zip; in the popcnt_bmi2 zip | GPL-3.0 | GitHub release v1.0.1 | `3be5b6cecebb64df...`; `4e3ed4dafd1c39a6...` |
| Tantabus 1.0.2 | `tantabus-windows-2019-x86-64-v3.exe` | MPL-2.0 | GitHub release v1.0.2 | `5da552a4459e52e0...` |
| Tantabus 2.0.0 | `tantabus-windows-2019-x86-64-v3.exe` | MPL-2.0 | GitHub release v2.0.0 | `8c343ed1797c923b...` |
| Inanis 1.6.0 | `inanis.exe` in the popcnt zip; in the popcnt_bmi2 zip | GPL-3.0 | GitHub release v1.6.0 | `175b4ace28ba9a38...`; `49263d0e678def89...` |
| Wahoo 4.0.0 | `wahoo_v4-x86_64-win-v3.exe` | MIT | GitHub release 4.0.0 | `e5f95cd18d1498d9...` |
| Pounce 3.0.0 | `pounce-windows-x86_64-v3.0.0.exe` (generic x86-64, its only Windows file) | MIT | GitHub release v3.0.0 | `052bb1962e45c8dc...` |
| Simbelmyne 1.10.0 | `simbelmyne-v1.10.0-x86_64-v3.exe` | GPL-3.0 | GitHub release v1.10.0 | `9206b0437947edb3...` |
| Svart 6 | `svart6-x86_64-win-v3.exe` | MIT | GitHub release v6.0.0 | `f97d898671e27af3...` |
| Mantissa 3.7.2 | `mantissa-3.7.2-windows-avx2.exe` | GPL-3.0 | GitHub release v3.7.2 | `bd6a2c7acb1a7191...` |
| Carp 3.0.1 | `carp-v3.0.1-win-x86_64-V3.exe` | GPL-3.0 | GitHub release v3.0.1 | `cf1d3426ad785cf3...` |
| Black Marlin 9.0 | `blackmarlin-windows-x86-64-v3.exe` | GPL-3.0 | GitHub release 9.0 | `9fbc60c2b73fd68c...` |
| Koivisto 9.0 | `Koivisto_9.0-windows-avx2-pgo.exe` | GPL-3.0-or-later | GitHub release v9.0 | `9fcea126ed7dc882...` |

Fruit 2.1 has no official Windows download (the author's site is gone);
its file is taken from `github.com/Warpten/Fruit-2.1` at a fixed commit, as
the maintainer chose on 2026-11-21. Rodent IV's Windows release is on the
author's own site, which serves plain HTTP only (its HTTPS certificate is
for another host name); the installer allows that for this one pin, which
says why, and still checks the digest. The fruitchess.com beta of
2005-11-03 is a possible later addition, not part of the ladder.

On Linux, Fruit 2.1 is the one engine not taken from its project's own
page: the author's site is gone, so the source is the original tarball as
Debian keeps it, which the maintainer accepted on 2026-11-21. (On Windows
its file comes from `github.com/Warpten/Fruit-2.1`, as said above.)

The engine list gives every engine Ladder Baseline 2's settings under the
engine's own option names, as read from each engine's `uci` answer on
2026-11-21: books off (Arasan `OwnBook`, Fruit `OwnBook`, Vice `Book`,
Rodent IV `UseBook`, Weiss `NoobBook`, CT800 `OwnBook`), tablebases off
(Arasan `Use tablebases`, Weiss `OnlineSyzygy`), CT800's `Keep Hash Tables`
off, and 30 ms of move overhead where there is the option (Stockfish `Move
Overhead`, Arasan `Move overhead`, Reckless, Stash and Ethereal
`MoveOverhead`, Rodent IV `TimeBuffer`, CT800 `Move Overhead [ms]`, Inanis
`Move Overhead`). Orion, Viridithas, Princhess, Vice, Fruit and Rustic
Alpha have no move-overhead option, nor do Blunder, MinimalChess,
Velvet and Tantabus of Ladder Baseline 3; Blunder 7.6.0's `UseBook` is set
off. Of the new engines only Inanis and Tantabus 2.0.0 have a Threads
option (Tantabus's runs from 1 to 1 and does nothing). The book files that
Arasan, Fruit and Rodent IV ship are still installed beside them, unused.

The engines new in Ladder Baseline 4 get the same settings, under the
option names read from each project's source at its tag on 2026-12-05
(none of their programs was run to read them). Each file was downloaded
once that day, its SHA-256 recorded and its code checked with
`llvm-objdump` for AVX-512 and PEXT instructions. None of them has a
strength limit, and each has its network or tables compiled in, so
nothing goes beside it:

- **Inanis 1.6.0:** `Move Overhead` 30, Threads 1 (it has Lazy SMP); no book; Syzygy off (SyzygyPath empty, the default). Its popcnt zip is the default build and its popcnt_bmi2 zip the `pext` build, which uses BMI2 but no PEXT instruction. Hand-crafted evaluation.
- **Wahoo 4.0.0:** `Overhead` (its move-overhead option) 30, Threads 1 (Lazy SMP); no book or tablebase option in the release. The x86-64-v3 files; its four Linux files are the same program.
- **Pounce 3.0.0:** Hash and Threads only (Lazy SMP); its move overhead is fixed at 10 ms. Linux takes its avx2 file; its one Windows file is a generic x86-64 build, slower than the Linux one.
- **Simbelmyne 1.10.0:** Hash, and Threads from 1 to 1, which does nothing; no move-overhead option. The x86-64-v3 files. Hand-crafted evaluation.
- **Svart 6:** Hash and Threads only (Lazy SMP); its move overhead is fixed at 5 ms, and with under 5 ms on its clock its time wraps around. The x86-64-v3 files; its four Linux files are the same program.
- **Mantissa 3.7.2:** `Move Overhead` 30, Threads 1 (Lazy SMP); no book or tablebase option. The avx2 files. It never reads the increment, so it spends less time than it could.
- **Carp 3.0.1:** Hash and Threads only (Lazy SMP); its move overhead is fixed at 50 ms, and under about 90 ms left it plays without searching. No tablebases in the release files. The V3 (x86-64-v3) files.
- **Black Marlin 9.0:** Hash and Threads (Lazy SMP); no move-overhead, book or tablebase option. The x86-64-v3 files.
- **Koivisto 9.0:** `OwnBook` off, `MoveOverhead` 30, Threads 1 (Lazy SMP); SyzygyPath empty. The avx2-pgo files.

CT800's zip also holds the Windows binary of Ladder Baseline 2, identical by
SHA-256, but no Linux binary: its readme says to build with
`make_ct800_linux.sh`, which compiles with `-march=native`. The installer
runs the same `gcc` command with `-march=haswell` instead and without
`-Werror` (the readme's own workaround for compiler warnings). No digest is
published for the zip; the one recorded is what ct800.net served on
2026-11-21.

Targets: x86-64 with AVX2 and BMI2. No AVX-512 build is used and nothing is
compiled with `-march=native`; a compiled engine names `haswell` or
`x86-64-v3`, except Vice 1.1, whose makefile names no architecture (plain
x86-64). Stockfish 19 ships one Linux binary that chooses its code path
at run time, and the Rustic Alpha binaries do not state their processor
level (they contain no AVX-512). Of Ladder Baseline 3's engines, Blunder's
Go programs name no processor level either; MinimalChess's are
self-contained .NET programs, which compile for the processor when they
run; Velvet 1.0.0 has no AVX2 file, so its `modern` build (popcnt, lzcnt,
BMI1) is used; Tantabus's files are its x86-64-v3 builds.

**Two builds.** The installer takes the `avx2` build by default and the
`pext` build with `--engine-build pext`, or else with
`VYVRAEL_ENGINE_BUILD=pext` in the environment, or else with
`ENGINE_BUILD=pext` in `scripts/local.env`, in that order of precedence.
Only engines that offer a PEXT build of their own differ: on Linux Arasan
(`arasanx-64-avx2` or `arasanx-64-avx2-bmi2` from the same archive), Stash
(its popcnt or its bmi2 file; it has no AVX2 build), Weiss (built
without or with `-DUSE_PEXT`) and Inanis (its popcnt or its popcnt_bmi2
zip; it has no AVX2 build); on Windows Arasan and Weiss (two files of one
archive each), Stash and Inanis (their popcnt or bmi2 files) and Ethereal
(`popcnt-avx2` or `pext-avx2`). Every other engine has one build for both.
PEXT is fast on Intel from Haswell and on AMD from Zen 3, and slow on AMD
Zen 1 and Zen 2.
