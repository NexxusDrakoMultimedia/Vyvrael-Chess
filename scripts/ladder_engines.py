# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""The opponent engines of the ladder, pinned for Linux and Windows: Ladder
Baseline 2's, less the names in RETIRED, and the engines new in Ladder
Baseline 3 (NEW_IN_BASELINE_3) and Ladder Baseline 4 (NEW_IN_BASELINE_4).

Which engines, versions and names: docs/testing/ladder-Baseline-2.md and, for
the engines new in Baseline 3, docs/testing/ladder-Baseline-3.md, with their
ratings files, which are the source of truth. This module records where each
one comes from on Linux and how the names of the ladder map to binaries; the
installer (install_tools.py) acts on it. Vyvræl itself is not in it.

Every source was read on its project's own page or repository on 2026-11-21,
those new in Baseline 3 on 2026-11-22, those new in Baseline 4 on 2026-12-05.
Target: x86-64 with AVX2 and BMI2. Nothing here is built for AVX-512 or for
"the machine it is built on" (-march=native): a build names its architecture.

Change this table only in a reviewed commit, and keep the table in
docs/TESTING.md and docs/DEPENDENCIES.md in step with it.
"""
from __future__ import annotations

# Fields of an entry:
#   name      the engine's name in the baseline, exactly
#   version   what that name means upstream (tag, or what the engine reports)
#   source    the project's own repository or page
#   licence   as its licence file says (SPDX identifier)
#   method    "download" (an official binary) or "build" (official source)
#   url       the file fetched: a binary, an archive of binaries, or a source
#             archive of one exact tag or commit
#   sha256    digest of that file, enforced on download; every entry has one
#   archive   "none" (the file is the binary), "tar.gz" or "zip"
#   binary    path of the engine inside the archive's one top directory (or
#             the member's name in a flat zip), after any build
#   member_sha256  digest of the binary inside an archive holding several
#   beside    files and directories the engine needs next to it, by the same
#             kind of path; they are installed beside the binary
#   build     for method "build": the directory to build in, the command (a
#             list of arguments, no shell), extra environment, and the tools
#             that must be on PATH
#   hash, threads  whether the engine has those UCI options
#   pext      fields that replace the above for the engine's PEXT build, where
#             it has one; without it the one build serves both (see pin())
#   windows   the source fields for Windows, with their own "pext" (see pin())
#   options   fixed UCI options for every entry of the engine, as (name, value)
#             pairs, beside Hash, Threads and the strength settings
#   limit     (lowest, highest) UCI_Elo if it has UCI_LimitStrength, else None
#   variants  the UCI_Elo values the ladder uses: "<name>-<elo>" entries
#   notes     what a reader should know before trusting the entry
ENGINES = [
    {
        "name": "Stockfish 19",
        "windows": {
            "method": "download",
            "url": "https://github.com/official-stockfish/Stockfish/releases/download/"
            "sf_19/stockfish-windows-x86-64-universal.zip",
            "sha256": "3c8bf1f9ea66a09350a40df4f632288285ac206d99f33ab5842c408fc30b48a7",
            "archive": "zip",
            "binary": "stockfish/stockfish-windows-x86-64-universal.exe",
            "member_sha256": "45bc8e4969147db9c2eb533810637994619bff0eacc81ccfd9854394901bcbd0",
        },
        "version": "sf_19",
        "source": "https://github.com/official-stockfish/Stockfish",
        "licence": "GPL-3.0",
        "method": "download",
        "url": "https://github.com/official-stockfish/Stockfish/releases/download/"
        "sf_19/stockfish-linux-x86-64-universal.tar.gz",
        "sha256": "9defc0d4e55d49c65a6d042f3e571a39fcea499ade6dbe741b53b8c65e03611f",
        "archive": "tar.gz",
        "binary": "stockfish-linux-x86-64-universal",
        "hash": True,
        "threads": True,
        "limit": (1320, 3190),
        "options": [("Move Overhead", 30)],
        "variants": [1320, 1500, 1800, 2000, 2200, 2400],
        "notes": "The only official x86-64 Linux file: one binary that picks its code "
        "path for the processor at run time. There is no separate AVX2/BMI2 file to pin.",
    },
    {
        "name": "Arasan 26.1",
        "windows": {
            "method": "download",
            "url": "https://github.com/jdart1/arasan-chess/releases/download/"
            "v26.1/arasan26.1.zip",
            "sha256": "57af9ca4d8a9f57662421c1b54652b246b02cce011f9e2ed26c2252813420690",
            "archive": "zip",
            "binary": "arasanx-64-avx2.exe",
            "member_sha256": "67ff0441343bd5f6b9b066593b741a9947ff0c376dc7387dbc171b084c2aa73c",
            "beside": ["arasanv8-20261005.nnue", "book.bin"],
            "pext": {
                "binary": "arasanx-64-avx2-bmi2.exe",
                "member_sha256": "cca0e46c7a1d18d4fe407827d96da2f02753e29ac62dc6748a6fbf83ca7985e0",
            },
        },
        "version": "v26.1",
        "source": "https://github.com/jdart1/arasan-chess",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/jdart1/arasan-chess/releases/download/"
        "v26.1/arasan-linux-binaries-26.1.tar.gz",
        "sha256": "33c0c4f8f70c3ed5e4aa086b9cffd542ad7af616ab4adc9662e9b56fcff91ac5",
        "archive": "tar.gz",
        "binary": "arasanx-64-avx2",
        "pext": {"binary": "arasanx-64-avx2-bmi2"},
        "beside": ["arasanv8-20261005.nnue", "book.bin"],
        "hash": True,
        "threads": True,
        "limit": (1000, 3450),
        "options": [("OwnBook", False), ("Use tablebases", False), ("Move overhead", 30)],
        "notes": "One archive holds the avx2 build and the avx2-bmi2 build, whose sliding-"
        "piece attacks use PEXT (the project's Makefile: BUILD_TYPE=avx2-bmi2 adds -DBMI2), "
        "so the build only changes which file is installed. The avx2 file's name follows "
        "the Makefile's naming and has not yet been installed from this archive on Linux. "
        "The archive also holds an AVX-512 binary, which is not used. The network "
        "file must sit beside the binary. The engine's own book (book.bin) is installed "
        "beside it too, as in Ladder Baseline 1, but switched off with OwnBook, as in "
        "Ladder Baseline 2. It plays at full strength only: its limited entries (1800, "
        "then 1500) are retired (see RETIRED).",
    },
    {
        "name": "Viridithas 20",
        "windows": {
            "method": "download",
            "url": "https://github.com/cosmobobak/viridithas/releases/download/"
            "v20.0.0/viridithas-20-win-x86-64-v3.exe",
            "sha256": "c7fa86b2b46fe1c34b0ea3715ad3b4a61d3d984ec63d50b1d6b4f187332fbc51",
            "archive": "none",
            "binary": "viridithas-20-win-x86-64-v3.exe",
        },
        "version": "v20.0.0",
        "source": "https://github.com/cosmobobak/viridithas",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/cosmobobak/viridithas/releases/download/"
        "v20.0.0/viridithas-20-linux-x86-64-v3",
        "sha256": "eb53de2fde546f3ba294407e3e8986dc3859bb1818f2ef4cf2fd85d077779973",
        "archive": "none",
        "binary": "viridithas-20-linux-x86-64-v3",
        "hash": True,
        "threads": True,
        "limit": None,
        "notes": "x86-64-v3 is AVX2 and BMI2 without AVX-512. The digest is the one GitHub "
        "publishes for the file; it was not downloaded when this was recorded.",
    },
    {
        "name": "Reckless 0.9.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/codedeliveryservice/Reckless/releases/download/"
            "v0.9.0/reckless-windows-avx2.exe",
            "sha256": "b74ead5648cfa7a7a9f51d04566cf00f56dcf90dacd1252990906223bf1891b8",
            "archive": "none",
            "binary": "reckless-windows-avx2.exe",
        },
        "version": "v0.9.0",
        "source": "https://github.com/codedeliveryservice/Reckless",
        "licence": "AGPL-3.0",
        "method": "download",
        "url": "https://github.com/codedeliveryservice/Reckless/releases/download/"
        "v0.9.0/reckless-linux-avx2",
        "sha256": "09ba1634faaffec55d237a7efecfb27d5152f6f1400f24dd63af9bde00a054f6",
        "archive": "none",
        "binary": "reckless-linux-avx2",
        "hash": True,
        "threads": True,
        "limit": None,
        "options": [("MoveOverhead", 30)],
        "notes": "The digest is the one GitHub publishes for the file; it was not "
        "downloaded when this was recorded.",
    },
    {
        "name": "Stash 37.0",
        "windows": {
            "method": "download",
            "url": "https://gitlab.com/-/project/15050434/uploads/"
            "9e7866a80b3e6434c8b78d87f3953543/stash-37.0-windows-x86_64-popcnt.exe",
            "sha256": "e86edfdafa35416ceba57f81ad4d74f637bd582b8fdd8f6a1f189a163d0a06d8",
            "archive": "none",
            "binary": "stash-37.0-windows-x86_64-popcnt.exe",
            "pext": {
                "url": "https://gitlab.com/-/project/15050434/uploads/"
                "4e00da44722df643ff0de2be377bdd47/stash-37.0-windows-x86_64-bmi2.exe",
                "sha256": "7cd0e8bb0bf48e819e4acf3fe9323a51e9e5b1813d073ff295d802fcd8fd7bb3",
                "binary": "stash-37.0-windows-x86_64-bmi2.exe",
            },
        },
        "version": "v37.0",
        "source": "https://gitlab.com/mhouppin/stash-bot",
        "licence": "GPL-3.0",
        "method": "download",
        "url": "https://gitlab.com/-/project/15050434/uploads/"
        "826ccefa3ce9e480250fc57b34000001/stash-37.0-linux-x86_64-popcnt",
        "sha256": "8643547bfe9505d580275f48ce77c67d36f5c6325e97dadc5260bd74d16dd286",
        "archive": "none",
        "binary": "stash-37.0-linux-x86_64-popcnt",
        "pext": {
            "url": "https://gitlab.com/-/project/15050434/uploads/"
            "131cd784128eb9e8e458795daef39f04/stash-37.0-linux-x86_64-bmi2",
            "sha256": "70f8935f8e45cefec1236d3566f3cfab35b03fc78b239db5de670288a777b23c",
            "binary": "stash-37.0-linux-x86_64-bmi2",
        },
        "hash": True,
        "threads": True,
        "limit": None,
        "options": [("MoveOverhead", 30)],
        "notes": "The file linked from the v37.0 release, fetched by GitLab's project-number "
        "address because the address in the release text answers 404 to a script. GitLab "
        "publishes no digest, so these are what the files had on 2026-11-21. Stash has no "
        "AVX2 build: the default is its popcnt build, and the PEXT build is its bmi2 build "
        "(ARCH=x86-64-bmi2, -DUSE_PEXT).",
    },
    {
        "name": "Princhess 0.22.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/princesslana/princhess/releases/download/"
            "0.22.0/princhess.exe",
            "sha256": "7a95e41985483b8689e77cb32ff4687f41f56f91317b9615fa5c2edeabc09b81",
            "archive": "none",
            "binary": "princhess.exe",
        },
        "version": "0.22.0",
        "source": "https://github.com/princesslana/princhess",
        "licence": "GPL-3.0",
        "method": "build",
        "url": "https://github.com/princesslana/princhess/archive/"
        "000c92c076246a3385ff2b29aacc227c38eeda8b.tar.gz",
        "sha256": "a21d53cefdcad7b4355aef565a07ca379a29277d9b89f01fe22c41f8e2013883",
        "archive": "tar.gz",
        "binary": "target/release/princhess",
        "build": {
            "dir": ".",
            "command": ["cargo", "rustc", "--release", "--bin", "princhess", "--",
                        "-C", "target-cpu=x86-64-v3"],
            "env": {"PRINCHESS_TARGET_CPU": "x86-64-v3"},
            "tools": ["cargo", "cc", "clang"],
        },
        "hash": True,
        "threads": True,
        "limit": None,
        "notes": "Built from the tag's commit with the project's own `make build` command. "
        "The official Linux binary is not used: its tablebase code was compiled for the "
        "release machine's processor and contains AVX-512 instructions. No digest is "
        "published for the source archive; this one is what GitHub served for the "
        "commit on 2026-11-21. The build "
        "needs libclang as well as cargo and a C compiler, and a build from an archive "
        "may report itself as version 0.0.0-dev: the version comes from git upstream.",
    },
    {
        "name": "Weiss 2.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/TerjeKir/weiss/releases/download/"
            "v2.0/Weiss-2.0-windows-collection.zip",
            "sha256": "2bbc728d8eb9ac1e60c2cc57b843ca43a4887854cc790db8f8fe238873c255ca",
            "archive": "zip",
            "binary": "weiss-popcnt.exe",
            "member_sha256": "c56623c15c777442eb2658eb0915b494726c085a5ad4222609ea98a5ed1e848b",
            "pext": {
                "binary": "weiss-pext.exe",
                "member_sha256": "5bc2262139ae0712b8589c95b0cd343d536cf22a9a6ca4ab98e73c03ce8f0eed",
            },
        },
        "version": "v2.0",
        "source": "https://github.com/TerjeKir/weiss",
        "licence": "GPL-3.0",
        "method": "build",
        "url": "https://github.com/TerjeKir/weiss/archive/refs/tags/v2.0.tar.gz",
        "sha256": "ddcd263e493987bd7408a5267bc708f667142e5a3f47b0912cd122f2be643a98",
        "archive": "tar.gz",
        "binary": "src/weiss",
        "build": {
            "dir": "src",
            "command": ["make", "basic", "CC=gcc",
                        "CFLAGS=-std=gnu11 -Wall -Wextra -Wshadow -O3 -flto "
                        "-march=haswell"],
            "tools": ["gcc", "make"],
        },
        "pext": {"build": {
            "dir": "src",
            "command": ["make", "basic", "CC=gcc",
                        "CFLAGS=-std=gnu11 -Wall -Wextra -Wshadow -O3 -flto "
                        "-march=haswell -DUSE_PEXT"],
            "tools": ["gcc", "make"],
        }},
        "hash": True,
        "threads": True,
        "limit": None,
        "options": [("NoobBook", False), ("OnlineSyzygy", False)],
        "notes": "No official Linux binary. The makefile's flags are given again with "
        "-march=haswell for -march=native, and without its -Werror: a current gcc "
        "warns about sign comparisons in this 2021 source, and with -Werror those "
        "warnings stopped the build on the maintainer's Linux machine (2026-11-21). The "
        "PEXT build adds -DUSE_PEXT, as the makefile's own pext build does.",
    },
    {
        "name": "Rodent IV",
        "windows": {
            "method": "download",
            "url": "http://pkoziol.cal24.pl/rodent/FinalRodent.7z",
            "http_reason": "The author's own site serves the Windows release over plain "
            "HTTP only: its HTTPS certificate is for another host name (2026-11-21).",
            "sha256": "b118bc21f846b3ef41cf58f60d0039d8715fe7dbc6670aab5dbcdfc0770bd6c2",
            "archive": "7z",
            "binary": "rodent-iv-x64.exe",
            "member_sha256": "39c879b2dfdaf0252e94db547397d95422fee76ea8bafa584bfdc03e4d648de5",
            "beside": ["personalities", "books"],
            "version": "FinalRodent.7z (the author's last Windows release, 2019)",
            "source": "http://pkoziol.cal24.pl/rodent/rodent.htm",
            "notes": "The author's own Windows release, a 7-Zip archive unpacked with "
            "Windows' tar; its rodent-iv-x64.exe is the file of Ladder Baseline 2, by "
            "SHA-256, and the personalities and books it reads sit beside it. It is served "
            "over plain HTTP only (see http_reason); the digests are what it served on "
            "2026-11-21. It switches strength limiting on by default, so the full-strength "
            "entry sets UCI_LimitStrength to false.",
        },
        "version": "0.33 (commit e8d84c8)",
        "source": "https://github.com/nescitus/rodent-iv",
        "licence": "GPL-3.0",
        "method": "build",
        "url": "https://github.com/nescitus/rodent-iv/archive/"
        "e8d84c8c8c189a1cf4eb27c578fc573af3b916d2.tar.gz",
        "sha256": "db372b48a8ccf22d9bfbe3e5454cbbccb81dadca0120cbc0abaee2a81a0cb3fe",
        "archive": "tar.gz",
        "binary": "sources/rodentIV",
        "beside": ["personalities", "books"],
        "build": {
            "dir": "sources",
            "command": ["sh", "-c",
                        "g++ -s -w -Wfatal-errors -pipe -DNDEBUG -O3 -fno-rtti "
                        "-finline-functions -fprefetch-loop-arrays -std=c++14 "
                        "-march=haswell -pthread src/*.cpp -o rodentIV -lm"],
            "tools": ["g++"],
        },
        "hash": True,
        "threads": True,
        "limit": (800, 2800),
        "options": [("UseBook", False), ("TimeBuffer", 30)],
        "variants": [1600, 2000],
        "notes": "The repository has no tags or releases, so the pin is a commit, chosen "
        "by the maintainer on 2026-11-21; the engine reports itself as Rodent IV 0.33. "
        "The command is the makefile's `build` rule with -march=haswell and -pthread "
        "added. The engine reads personalities/ and books/ from its own directory, so "
        "the installer puts them beside the installed binary. It switches strength limiting on by default, so the "
        "full-strength entry sets UCI_LimitStrength to false.",
    },
    {
        "name": "Vice 1.1",
        "windows": {
            "method": "download",
            "url": "https://www.bluefeversoft.com/downloads/Vice11.zip",
            "sha256": "795b53997f94a12bd236be5b5b3847acf912a73e689f432f96ca16cb8ccfa6b6",
            "archive": "zip",
            "binary": "Vice11/vice11_win32.exe",
            "member_sha256": "92827b547b32b7a71b28ec41c99bf1f6aaaf17fa5bb3265232bb015fb5f93a8a",
        },
        "version": "1.1 (commit 7d4fe19)",
        "source": "https://github.com/bluefeversoft/vice",
        "licence": "MIT",
        "method": "build",
        "url": "https://github.com/bluefeversoft/vice/archive/"
        "7d4fe19282ecb18bab341c64727f3a3489708d8a.tar.gz",
        "sha256": "4bcd7995ab932bd7897fd2455451b78589d95003c224fada66e67114c4706b03",
        "archive": "tar.gz",
        "binary": "Vice11/src/vice",
        "build": {
            "dir": "Vice11/src",
            "command": ["make"],
            "tools": ["gcc", "make"],
        },
        "hash": True,
        "threads": False,
        "limit": None,
        "options": [("Book", False)],
        "notes": "No tags; the commit is the one titled 'initial commit of Vice 1.1 Source'. "
        "Later commits and the main branch are a different engine (Vice 1.2). The makefile "
        "names no architecture, so the build is plain x86-64. The engine's book "
        "(performance.bin) is not placed beside the installed binary.",
    },
    {
        "name": "Fruit 2.1",
        "windows": {
            "method": "download",
            "url": "https://raw.githubusercontent.com/Warpten/Fruit-2.1/"
            "09627df3835f205c92ece013219c7a99ac4a023a/fruit_21.exe",
            "sha256": "7f321a960887af6c52b5768a2c5b5a85720358398a8790fd8deb281fe2cb2565",
            "archive": "none",
            "binary": "fruit_21.exe",
            "version": "2.1 (fruit_21.exe at commit 09627df)",
            "source": "https://github.com/Warpten/Fruit-2.1",
            "notes": "The author's site is gone and there is no official Windows download. "
            "This is the Fruit 2.1 distribution as kept in github.com/Warpten/Fruit-2.1 "
            "(GPL-2.0), chosen by the maintainer on 2026-11-21, pinned to a commit; its "
            "fruit_21.exe is the file of Ladder Baseline 2, by SHA-256. Its book is off, so "
            "book_small.bin is not installed beside it.",
        },
        "version": "2.1 (Debian's original tarball, 2.1.dfsg)",
        "source": "https://deb.debian.org/debian/pool/main/f/fruit/",
        "licence": "GPL-2.0",
        "method": "build",
        "url": "https://deb.debian.org/debian/pool/main/f/fruit/fruit_2.1.dfsg.orig.tar.gz",
        "sha256": "9bf6364a15f697ed8f79757e9f0f4e149987ba33693e3b79f2a210a26b9edcc3",
        "archive": "tar.gz",
        "binary": "src/fruit",
        "beside": ["book_small.bin"],
        "build": {
            "dir": "src",
            "command": ["make", "CXX=g++ -march=haswell"],
            "tools": ["g++", "make"],
        },
        "hash": True,
        "threads": False,
        "limit": None,
        "options": [("OwnBook", False)],
        "notes": "Not from the project's own page: the author's site is gone, and this is "
        "the original source as Debian keeps it, accepted by the maintainer on "
        "2026-11-21. The digest is the one in Debian's signed source description. The "
        "readme says to set -march in the makefile; it is passed through CXX instead. "
        "The small book the source ships with is installed beside the binary.",
    },
    {
        "name": "Rustic Alpha 3.0.6",
        "windows": {
            "method": "download",
            "url": "https://codeberg.org/mvanthoor/rustic/releases/download/"
            "alpha-3.0.6/rustic-alpha.zip",
            "sha256": "ac385c81fdc42a2fb1aaa9c8defb5150580990a5bcefbb8009aec4dae89664c6",
            "archive": "zip",
            "binary": "rustic-alpha-3.0.6-win64.exe",
            "member_sha256": "fa8c651196c05bfd670c25fbad3712983eb85fc29d68593f7ee841ce5ec2f95e",
        },
        "version": "alpha-3.0.6",
        "source": "https://codeberg.org/mvanthoor/rustic",
        "licence": "GPL-3.0",
        "method": "download",
        "url": "https://codeberg.org/mvanthoor/rustic/releases/download/"
        "alpha-3.0.6/rustic-alpha.zip",
        "sha256": "ac385c81fdc42a2fb1aaa9c8defb5150580990a5bcefbb8009aec4dae89664c6",
        "archive": "zip",
        "binary": "rustic-alpha-3.0.6-linux64",
        "member_sha256": "fdab91f1ed45c346730fafac888bf3152208730bd8d3c9c63cb4f240c1c93b48",
        "hash": True,
        "threads": False,
        "limit": None,
        "notes": "One official archive holds all three Rustic Alpha versions; the ladder "
        "takes 3.0.6 only (1.5 and 2.4 are retired, see RETIRED). The files are called "
        "linux64 and win64 with no processor level stated; they contain no AVX-512.",
    },
    {
        "name": "CT800 1.46",
        "windows": {
            "method": "download",
            "url": "https://www.ct800.net/downloads/ct800-v1.46.zip",
            "sha256": "61647c7146fd8b3219c36dc987130d92be9f0fe37d494bb41aee192c930aa1c6",
            "archive": "zip",
            "binary": "ct800-v1.46/binaries/Windows/CT800_V1.46_x64.exe",
            "member_sha256": "dc0c1f6e49c56898815c5232b0d05db39412428597b66c14fc1b6c7b43d9405c",
        },
        "version": "V1.46 (released 2024-08-29)",
        "source": "https://www.ct800.net/",
        "licence": "GPL-3.0-or-later",
        "method": "build",
        "url": "https://www.ct800.net/downloads/ct800-v1.46.zip",
        "sha256": "61647c7146fd8b3219c36dc987130d92be9f0fe37d494bb41aee192c930aa1c6",
        "archive": "zip",
        "binary": "source/application-uci/ct800",
        "build": {
            "dir": "source/application-uci",
            "command": ["gcc", "-pthread", "-Wall", "-Wextra", "-Wlogical-op",
                        "-Wstrict-prototypes", "-Wshadow", "-O2", "-march=haswell",
                        "-flto=auto", "-std=c99", "-faggressive-loop-optimizations",
                        "-fno-unsafe-loop-optimizations", "-fgcse-sm", "-fgcse-las",
                        "-fgcse-after-reload", "-fno-strict-aliasing", "-fno-strict-overflow",
                        "-fno-common", "-o", "ct800", "play.c", "tuner.c", "kpk.c", "eval.c",
                        "move_gen.c", "hashtables.c", "search.c", "util.c", "book.c",
                        "kpk_table.c", "bookdata.c", "-lrt", "-Wl,-s"],
            "tools": ["gcc"],
        },
        "hash": True,
        "threads": False,
        "limit": (1000, 2250),
        "options": [("OwnBook", False), ("Keep Hash Tables", False),
                    ("Move Overhead [ms]", 30)],
        "notes": "The official zip holds the source, Windows binaries (its CT800_V1.46_x64.exe "
        "is the file of Ladder Baseline 2, by SHA-256) and no Linux binary: its Linux readme "
        "says to build with make_ct800_linux.sh. The command is that script's, with "
        "-march=haswell for -march=native -mtune=native and without -Werror, which the "
        "readme itself names as the workaround when a compiler warns. No digest is "
        "published; this one is what ct800.net served on 2026-11-21. The opening book is "
        "compiled in, so nothing goes beside the binary. As in Ladder Baseline 2 its book "
        "is off, the hash is cleared between games and the move overhead is 30 ms. UCI_Elo "
        "runs from 1000 to a top the engine works out from its speed at start-up: 2250 at "
        "its reference speed of 30,000 nodes a second or slower, more on a faster machine "
        "(its source starts at 2300, rounds down to 50 and keeps 50 in hand). It plays at "
        "full strength only: its limited entries (1200, 1500, 1800) are retired (see "
        "RETIRED), and the engine list sets UCI_LimitStrength off.",
    },
    {
        "name": "Blunder 4.0.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/deanmchris/blunder/releases/download/"
            "v4.0.0/blunder-4.0.0.zip",
            "sha256": "2c3ad87d3ed70158388e803bef34a1ddefe9d9900ca6270b9d215e460c2eafe9",
            "archive": "zip",
            "binary": "blunder-4.0.0/windows/blunder.exe",
            "member_sha256": "3af0456db698d937d9982770b6b1980671cddb60441705f3d7db62562b51b648",
        },
        "version": "v4.0.0",
        "source": "https://github.com/deanmchris/blunder",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/deanmchris/blunder/releases/download/"
        "v4.0.0/blunder-4.0.0.zip",
        "sha256": "2c3ad87d3ed70158388e803bef34a1ddefe9d9900ca6270b9d215e460c2eafe9",
        "archive": "zip",
        "binary": "blunder-4.0.0/linux/blunder",
        "member_sha256": "ddcd28173bd7412c217107c0b17c36ddb84e1ff3f3aa90cb8e7b838412b99834",
        "hash": False,
        "threads": False,
        "limit": None,
        "notes": "New in Ladder Baseline 3. Christian Dean's Go engine (the repository moved from "
        "algerbrex/blunder to deanmchris/blunder; the old address redirects). One official "
        "zip holds the Linux and the Windows program, both static x86-64 builds with no "
        "processor level named and no AVX-512. Single-threaded, no move-overhead option, no "
        "strength limit. GitHub publishes no digest for these 2021 files; these are what it "
        "served on 2026-11-22. It has no UCI options at all.",
    },
    {
        "name": "Blunder 5.0.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/deanmchris/blunder/releases/download/"
            "v5.0.0/blunder-5.0.0.zip",
            "sha256": "6d78c63bbc7eefa2a074c82321d79da52fd3b791ff2c0a5581c78f0356fa69e9",
            "archive": "zip",
            "binary": "blunder-5.0.0/windows/blunder.exe",
            "member_sha256": "715d196e0bb1cb04be8693c97c3f1680a8b16a8e2e9e7a74cda16c008e0ae923",
        },
        "version": "v5.0.0",
        "source": "https://github.com/deanmchris/blunder",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/deanmchris/blunder/releases/download/"
        "v5.0.0/blunder-5.0.0.zip",
        "sha256": "6d78c63bbc7eefa2a074c82321d79da52fd3b791ff2c0a5581c78f0356fa69e9",
        "archive": "zip",
        "binary": "blunder-5.0.0/linux/blunder",
        "member_sha256": "e7e50b5d352ae5c6a1b10448dfb81dd4612980d3a95a77eadf2be2fd5d3cef2c",
        "hash": True,
        "threads": False,
        "limit": None,
        "notes": "See Blunder 4.0.0. It advertises Hash (1 to 256 MB, default 32), but its "
        "handler at v5.0.0 resizes the table only when the value fails to parse, so a valid "
        "Hash is ignored and it keeps its built-in 64 MB, the ladder's value anyway.",
    },
    {
        "name": "Blunder 7.1.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/deanmchris/blunder/releases/download/"
            "v7.1.0/blunder-7.1.0.zip",
            "sha256": "59670c5290e00e8ab89ef9413ceb3aa7e14665bb97e2df0c3b24da108133dd3e",
            "archive": "zip",
            "binary": "blunder-7.1.0/windows/blunder.exe",
            "member_sha256": "f9ac2cf20040afb626d526e2e71683163abf1f1707e29ea7cb655115ff61fc23",
        },
        "version": "v7.1.0",
        "source": "https://github.com/deanmchris/blunder",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/deanmchris/blunder/releases/download/"
        "v7.1.0/blunder-7.1.0.zip",
        "sha256": "59670c5290e00e8ab89ef9413ceb3aa7e14665bb97e2df0c3b24da108133dd3e",
        "archive": "zip",
        "binary": "blunder-7.1.0/linux/blunder",
        "member_sha256": "06e85653d59a80baaf4cee418844932dd7887a8ffb369f61f5e8e167b5afb7bf",
        "hash": True,
        "threads": False,
        "limit": None,
        "notes": "See Blunder 4.0.0.",
    },
    {
        "name": "Blunder 7.6.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/deanmchris/blunder/releases/download/"
            "v7.6.0/blunder-7.6.0.zip",
            "sha256": "b6e7a29b09df81be2ad53b5acc378e3a431dcf21d91c98feb47b2e34b5388917",
            "archive": "zip",
            "binary": "blunder-7.6.0/windows/blunder-windows.exe",
            "member_sha256": "15c76fe1bf16d1f35ce1173c74788588dcd01dac59b5bc5353c67de1c2c19ac6",
        },
        "version": "v7.6.0",
        "source": "https://github.com/deanmchris/blunder",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/deanmchris/blunder/releases/download/"
        "v7.6.0/blunder-7.6.0.zip",
        "sha256": "b6e7a29b09df81be2ad53b5acc378e3a431dcf21d91c98feb47b2e34b5388917",
        "archive": "zip",
        "binary": "blunder-7.6.0/linux/blunder-linux",
        "member_sha256": "5a955fe1e0b935db7551eaa5afa61d1a8dafa4a976f0d8a906d5dd358dbed1d9",
        "hash": True,
        "threads": False,
        "limit": None,
        "options": [("UseBook", False)],
        "notes": "See Blunder 4.0.0. It can read a Polyglot book (UseBook, off by default, and no "
        "book ships with it); the ladder sets it off anyway, as for every engine. Its "
        "contempt options keep their defaults.",
    },
    {
        "name": "MinimalChess 0.4.1",
        "windows": {
            "method": "download",
            "url": "https://github.com/lithander/MinimalChessEngine/releases/download/"
            "v0.4/MinimalChess.0.4.1.Windows.zip",
            "sha256": "fd5a85751525a21cf4da927b2ce13594e26fd9babbbad9624c2883b60675d16a",
            "archive": "zip",
            "binary": "MinimalChess 0.4.1 Windows/MinimalChessEngine.exe",
            "member_sha256": "55147a2ae5c2e8d3dfe86e9d392740cc091c112b21f16b57329341a67e30bfc6",
        },
        "version": "v0.4 (the program reports 0.4.1; .NET Core 3.1)",
        "source": "https://github.com/lithander/MinimalChessEngine",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/lithander/MinimalChessEngine/releases/download/"
        "v0.4/MinimalChess.0.4.1.Linux.zip",
        "sha256": "cf6ea66b0be29cec562d448218cb22bf5515320dc3c890cd1c807182ce838f20",
        "archive": "zip",
        "binary": "MinimalChess 0.4.1 Linux/MinimalChessEngine",
        "member_sha256": "555c46a038e9e497fdbc41de8cf178ad1e9658ae973bee29b0343a361f17497e",
        "hash": False,
        "threads": False,
        "limit": None,
        "notes": "New in Ladder Baseline 3. Thomas Jahn's C# engine. Each official zip holds one "
        "self-contained .NET single-file program: no .NET runtime needs to be installed. "
        "As a .NET Core 3.1 bundle it unpacks itself to a temporary directory on its first "
        "start. It offers no UCI option at all (a leftover PieceSquareTables routine in its "
        "source is never called); single-threaded, no book, no strength limit. "
        "GitHub publishes no digest; these are what it served on 2026-11-22.",
    },
    {
        "name": "MinimalChess 0.5",
        "windows": {
            "method": "download",
            "url": "https://github.com/lithander/MinimalChessEngine/releases/download/"
            "v0.5/MinimalChess.0.5.Windows.zip",
            "sha256": "a766db43e76e121a5335af4359dc35e808be62514cd8e5b95a02e6b9e8c10b84",
            "archive": "zip",
            "binary": "MinimalChess 0.5 Windows/MinimalChessEngine.exe",
            "member_sha256": "bf1e8a542e1040771f72d0dc53d6ebe4198b3a9bce1af2f35640a63d18ac6496",
        },
        "version": "v0.5 (the program reports 0.5; .NET 5.0)",
        "source": "https://github.com/lithander/MinimalChessEngine",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/lithander/MinimalChessEngine/releases/download/"
        "v0.5/MinimalChess.0.5.Linux.zip",
        "sha256": "367baea84b0630c2235da83092522cbb038f5e93df824341dc23a86f99e892c0",
        "archive": "zip",
        "binary": "MinimalChess 0.5 Linux/MinimalChessEngine",
        "member_sha256": "4835312524ed1893eb0f40cd98aa76323f8a43f78e0599e504a8a1213e0b7549",
        "hash": True,
        "threads": False,
        "limit": None,
        "notes": "See MinimalChess 0.4.1; a .NET 5 bundle, which does not unpack itself. "
        "Its one UCI option is Hash, up to 2047 MB.",
    },
    {
        "name": "MinimalChess 0.6",
        "windows": {
            "method": "download",
            "url": "https://github.com/lithander/MinimalChessEngine/releases/download/"
            "v0.6/MinimalChess.0.6.Windows.zip",
            "sha256": "ca0cf1c04c26697e18be003aea35d151545379d27d96d68c4a97610ea5c8d86a",
            "archive": "zip",
            "binary": "MinimalChess 0.6 Windows/MinimalChessEngine.exe",
            "member_sha256": "99623e8fbf07fe91586cd612b3dc3041dabf1652e8954a6dcf68eaa6ee58d4e2",
        },
        "version": "v0.6 (the program reports 0.6; .NET 5.0)",
        "source": "https://github.com/lithander/MinimalChessEngine",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/lithander/MinimalChessEngine/releases/download/"
        "v0.6/MinimalChess.0.6.Linux.zip",
        "sha256": "b1dacf326ae50eb3ac76c5fdbb1f5dfd114ba1b787d35376f28bfa3e4ce2e6d7",
        "archive": "zip",
        "binary": "MinimalChess 0.6 Linux/MinimalChessEngine",
        "member_sha256": "8e1b8c85b6318f980e0520d0ad45e9b0ed91c85a5dba9e10a4db4944d836165e",
        "hash": True,
        "threads": False,
        "limit": None,
        "notes": "See MinimalChess 0.5. The project's latest release.",
    },
    {
        "name": "Velvet 1.0.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/mhonert/velvet-chess/releases/download/"
            "v1.0.0/velvet-v1.0.0-x86_64-modern.exe",
            "sha256": "338d7d0606dc40097e373251e414f9d9b56c6ab9095367cd92f62ec18d41b163",
            "archive": "none",
            "binary": "velvet-v1.0.0-x86_64-modern.exe",
        },
        "version": "v1.0.0",
        "source": "https://github.com/mhonert/velvet-chess",
        "licence": "GPL-3.0-or-later",
        "method": "download",
        "url": "https://github.com/mhonert/velvet-chess/releases/download/"
        "v1.0.0/velvet-v1.0.0-x86_64-modern",
        "sha256": "712440e9103f2091e77c6a44115ee56477bcdb1790cd89499467b0d936bd518d",
        "archive": "none",
        "binary": "velvet-v1.0.0-x86_64-modern",
        "hash": True,
        "threads": False,
        "limit": None,
        "notes": "New in Ladder Baseline 3. A Rust engine, its first release, "
        "with a hand-crafted evaluation. The release has no AVX2 file; 'modern' (popcnt, "
        "lzcnt, BMI1) is its fastest x86-64 build, used for both builds. Both digests are "
        "the ones in the release's own checksums.txt. Single-threaded, Hash only, no "
        "move-overhead option, no book, no strength limit.",
    },
    {
        "name": "Inanis 1.0.1",
        "windows": {
            "method": "download",
            "url": "https://github.com/Tearth/Inanis/releases/download/"
            "v1.0.1/inanis_1.0.1_windows_64bit_x86-64_popcnt.zip",
            "sha256": "b921ae857eef274f76a16e55382b04202397e8538dedef3581f462475fd6c3be",
            "archive": "zip",
            "binary": "inanis.exe",
            "member_sha256": "3be5b6cecebb64df87cafc3daf1761360647a25efe8d2687a4db528faa37b681",
            "pext": {
                "url": "https://github.com/Tearth/Inanis/releases/download/"
                "v1.0.1/inanis_1.0.1_windows_64bit_x86-64_popcnt_bmi2.zip",
                "sha256": "01ea557322596abac6a56c2e60a92cbd5b2ef70a4ae835b60b4234c35d1fde0a",
                "member_sha256": "4e3ed4dafd1c39a66f873f2a7f0ac7f4bb99f1fb0db7cb0aeeb8b33939493bda",
            },
        },
        "version": "v1.0.1",
        "source": "https://github.com/Tearth/Inanis",
        "licence": "GPL-3.0",
        "method": "download",
        "url": "https://github.com/Tearth/Inanis/releases/download/"
        "v1.0.1/inanis_1.0.1_linux_64bit_x86-64_popcnt.zip",
        "sha256": "e29d2e0ffad2dad410f08554df2c798191992134c7a28a74bf79cda98612fbdc",
        "archive": "zip",
        "binary": "inanis",
        "member_sha256": "f62a80b72be3ef11f82f8265de4678ff85f71e2e34e7b61e29445228ab50fd17",
        "pext": {
            "url": "https://github.com/Tearth/Inanis/releases/download/"
            "v1.0.1/inanis_1.0.1_linux_64bit_x86-64_popcnt_bmi2.zip",
            "sha256": "397b2c76f5774b11773bc4103645d7a71e9c8bb32ea1323abea0d619a9b81f11",
            "member_sha256": "3d141db07dbcb72e71af151733b22955f21d88d5bf33da44dbd223c5e47f86bd",
        },
        "hash": True,
        "threads": True,
        "limit": None,
        "options": [("Move Overhead", 30)],
        "notes": "New in Ladder Baseline 3. A Rust engine with a hand-crafted "
        "evaluation and no network file. Each official zip holds the program flat, beside "
        "an icon and the licence. It has no AVX2 build: the popcnt file is the default "
        "build and the popcnt_bmi2 file the pext build. Its licence file is the GPL v3 "
        "text, and neither its README, its sources nor its Cargo.toml (which has no licence "
        "field at v1.0.1) says 'or later'. GitHub publishes no digest; "
        "these are what it served on 2026-11-22.",
    },
    {
        "name": "Tantabus 1.0.2",
        "windows": {
            "method": "download",
            "url": "https://github.com/analog-hors/tantabus/releases/download/"
            "v1.0.2/tantabus-windows-2019-x86-64-v3.exe",
            "sha256": "5da552a4459e52e0df37186cf0f7298e8f1bab936be2a1dcf5bf8c129074cfd0",
            "archive": "none",
            "binary": "tantabus-windows-2019-x86-64-v3.exe",
        },
        "version": "v1.0.2",
        "source": "https://github.com/analog-hors/tantabus",
        "licence": "MPL-2.0",
        "method": "download",
        "url": "https://github.com/analog-hors/tantabus/releases/download/"
        "v1.0.2/tantabus-ubuntu-20.04-x86-64-v3",
        "sha256": "01ba05307ea561755c3594b8edf52f46bf24736798fcb6765f440fd5da1df012",
        "archive": "none",
        "binary": "tantabus-ubuntu-20.04-x86-64-v3",
        "hash": True,
        "threads": False,
        "limit": None,
        "notes": "New in Ladder Baseline 3. A Rust engine. The x86-64-v3 (AVX2) files of "
        "the release are used for both builds. MPL-2.0 is compatible with the GPL: no "
        "source file carries the 'Incompatible With Secondary Licenses' notice (checked "
        "at the tag on 2026-11-22). Single-threaded, Hash only of the ladder's settings; "
        "its own time options (PercentTimePerMove, MinimumTimeUsedPerMove) keep their "
        "defaults and it has no move-overhead option, no book and no strength limit. "
        "GitHub publishes no digest; these are what it served on 2026-11-22.",
    },
    {
        "name": "Tantabus 2.0.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/analog-hors/tantabus/releases/download/"
            "v2.0.0/tantabus-windows-2019-x86-64-v3.exe",
            "sha256": "8c343ed1797c923b34870fb0b52d1f88699a68e329c38135b211782fa20f864e",
            "archive": "none",
            "binary": "tantabus-windows-2019-x86-64-v3.exe",
        },
        "version": "v2.0.0",
        "source": "https://github.com/analog-hors/tantabus",
        "licence": "MPL-2.0",
        "method": "download",
        "url": "https://github.com/analog-hors/tantabus/releases/download/"
        "v2.0.0/tantabus-ubuntu-20.04-x86-64-v3",
        "sha256": "3ef81dfde621b47f483aa7a402c42e9406ea6fd1fabf63e86a34b6ee2b92d522",
        "archive": "none",
        "binary": "tantabus-ubuntu-20.04-x86-64-v3",
        "hash": True,
        "threads": True,
        "limit": None,
        "notes": "As Tantabus 1.0.2 (licence checked the same way at v2.0.0), with one "
        "difference: it also offers Threads, a spin from 1 to 1 that does nothing, so it is "
        "still single-threaded; the ladder sends 1 as for every engine with the option.",
    },
    # Engines new in Ladder Baseline 4 (NEW_IN_BASELINE_4).
    {
        "name": "Inanis 1.6.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/Tearth/Inanis/releases/download/"
            "v1.6.0/inanis_1.6.0_windows_64bit_x86-64_popcnt.zip",
            "sha256": "348661eb4e2d51aa9dc322ae52dee286dc28a56ef0ca16216af2c41a478b5cdc",
            "archive": "zip",
            "binary": "inanis.exe",
            "member_sha256": "175b4ace28ba9a38dc90597f18d320886a5d9c8821b14d90ff9ade323cff916b",
            "pext": {
                "url": "https://github.com/Tearth/Inanis/releases/download/"
                "v1.6.0/inanis_1.6.0_windows_64bit_x86-64_popcnt_bmi2.zip",
                "sha256": "bb8166ceaf31a76586879ccbc152f4fe7deee92c156b0b1fc6df7dbed60eb342",
                "member_sha256": "49263d0e678def89c051846e970ab681a0728bd8d8e5fe84c9aa8f81114e0d0e",
            },
        },
        "version": "v1.6.0",
        "source": "https://github.com/Tearth/Inanis",
        "licence": "GPL-3.0",
        "method": "download",
        "url": "https://github.com/Tearth/Inanis/releases/download/"
        "v1.6.0/inanis_1.6.0_linux_64bit_x86-64_popcnt.zip",
        "sha256": "153c1494673eb8d1af33c3341cfb7914f1d94f363466ac527cf2c5dbee4de776",
        "archive": "zip",
        "binary": "inanis",
        "member_sha256": "d0e1154ffd4dd98801822e9e41cbb57a320cad2091ba3d4579f2582a93ed2dcb",
        "pext": {
            "url": "https://github.com/Tearth/Inanis/releases/download/"
            "v1.6.0/inanis_1.6.0_linux_64bit_x86-64_popcnt_bmi2.zip",
            "sha256": "8f65b7e388c222eea8971298ee6aa9fa72052f447899c7e93f884f4a1c9a3650",
            "member_sha256": "cd6788ceb172d9d7693f058cfa0a6131667827df1a293635647030f88a4e52d1",
        },
        "hash": True,
        "threads": True,
        "limit": None,
        "options": [("Move Overhead", 30)],
        "notes": "New in Ladder Baseline 4. A newer version of Inanis 1.0.1, packed the "
        "same way: each official zip holds the program flat, beside an icon and the "
        "licence; the popcnt file is the default build and the popcnt_bmi2 file the pext "
        "build (its release workflow adds lzcnt, bmi1 and bmi2; llvm-objdump finds BMI2 "
        "instructions in it but no PEXT instruction). A hand-crafted evaluation, no file "
        "beside it. Its Hash is the total of its transposition and pawn tables. The "
        "release is built with Syzygy support, which stays off with SyzygyPath empty, its "
        "default. GitHub publishes no digest; these are what it served on 2026-12-05.",
    },
    {
        "name": "Wahoo 4.0.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/spamdrew128/Wahoo/releases/download/"
            "4.0.0/wahoo_v4-x86_64-win-v3.exe",
            "sha256": "e5f95cd18d1498d9269cfa58cc42ae8dbda644f32ab9f625a90a61fa93aaa3b0",
            "archive": "none",
            "binary": "wahoo_v4-x86_64-win-v3.exe",
        },
        "version": "4.0.0",
        "source": "https://github.com/spamdrew128/Wahoo",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/spamdrew128/Wahoo/releases/download/"
        "4.0.0/wahoo_v4-x86_64-linux-v3",
        "sha256": "4dd5b2377714ff36cb8da57bb695dc2fb1dbe07c57ab0104a4abfe1ef1e9aa88",
        "archive": "none",
        "binary": "wahoo_v4-x86_64-linux-v3",
        "hash": True,
        "threads": True,
        "limit": None,
        "options": [("Overhead", 30)],
        "notes": "New in Ladder Baseline 4. A Rust engine with a hand-crafted evaluation, "
        "no file beside it. Its v3 (x86-64-v3) files are used for both builds; the v4 "
        "files need AVX-512. The Linux v1, v2, v3 and v4 files of the release are "
        "byte for byte the same program, so the Linux file is in fact one build for "
        "every level (llvm-objdump finds AVX2 code and no AVX-512 in it). Its move "
        "overhead option is called Overhead; its Syzygy option exists only in builds "
        "with tablebases. GitHub publishes no digest; these are what it served on "
        "2026-12-05.",
    },
    {
        "name": "Pounce 3.0.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/0xflick/pounce/releases/download/"
            "v3.0.0/pounce-windows-x86_64-v3.0.0.exe",
            "sha256": "052bb1962e45c8dcb847e73c28c560324714d02aa7fd1409bd55ca56b866a0e2",
            "archive": "none",
            "binary": "pounce-windows-x86_64-v3.0.0.exe",
        },
        "version": "v3.0.0",
        "source": "https://github.com/0xflick/pounce",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/0xflick/pounce/releases/download/"
        "v3.0.0/pounce-linux-x86_64-avx2-v3.0.0",
        "sha256": "706f45dcf658a3e0a42c41006a319388deb2a0175abdc5462e08dfeff0594579",
        "archive": "none",
        "binary": "pounce-linux-x86_64-avx2-v3.0.0",
        "hash": True,
        "threads": True,
        "limit": None,
        "notes": "New in Ladder Baseline 4. A Rust engine whose small network is compiled "
        "in, so nothing goes beside it. On Linux its avx2 file (built for x86-64-v3, "
        "its .buildinfo says) is used for both builds. Its only Windows file is a "
        "generic x86-64 build (CPU x86-64 in its .buildinfo, no AVX2 code), so it "
        "searches more slowly on Windows than on Linux. It has Hash and Threads only: "
        "its move overhead is fixed at 10 ms. Both digests are the ones GitHub and the "
        "release's own .sha256 files publish, and matched the files on 2026-12-05.",
    },
    {
        "name": "Simbelmyne 1.10.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/sroelants/simbelmyne/releases/download/"
            "v1.10.0/simbelmyne-v1.10.0-x86_64-v3.exe",
            "sha256": "9206b0437947edb38b422e71fd0989c249f4f2c9dfdd427868c491feda2d5d8a",
            "archive": "none",
            "binary": "simbelmyne-v1.10.0-x86_64-v3.exe",
        },
        "version": "v1.10.0",
        "source": "https://github.com/sroelants/simbelmyne",
        "licence": "GPL-3.0",
        "method": "download",
        "url": "https://github.com/sroelants/simbelmyne/releases/download/"
        "v1.10.0/simbelmyne-v1.10.0-x86_64-v3",
        "sha256": "46ebefca31f9af467999fea23f5aea07210fa2223bb8758d6c0ceeec3a93590e",
        "archive": "none",
        "binary": "simbelmyne-v1.10.0-x86_64-v3",
        "hash": True,
        "threads": True,
        "limit": None,
        "notes": "New in Ladder Baseline 4. A Rust engine with a tuned hand-crafted "
        "evaluation, no file beside it. Its x86-64-v3 files are used for both builds "
        "(the extensionless one is the Linux program). It offers Hash and Threads; "
        "Threads runs from 1 to 1 and does nothing, so it is single-threaded, and the "
        "ladder sends 1 as for every engine with the option. No move-overhead option. "
        "Both digests are the ones in the release's own checksums.txt, and matched the "
        "files on 2026-12-05.",
    },
    {
        "name": "Svart 6",
        "windows": {
            "method": "download",
            "url": "https://github.com/1337crisis/svart/releases/download/"
            "v6.0.0/svart6-x86_64-win-v3.exe",
            "sha256": "f97d898671e27af36c94115f8ad216389bbee9b345cf25cd00ad16869e4ef7b9",
            "archive": "none",
            "binary": "svart6-x86_64-win-v3.exe",
        },
        "version": "v6.0.0",
        "source": "https://github.com/1337crisis/svart",
        "licence": "MIT",
        "method": "download",
        "url": "https://github.com/1337crisis/svart/releases/download/"
        "v6.0.0/svart6-x86_64-linux-v3",
        "sha256": "e6cdf6af0167545e0f65bd6695d2c06397eee2e4564783bf3761ddf79ffda684",
        "archive": "none",
        "binary": "svart6-x86_64-linux-v3",
        "hash": True,
        "threads": True,
        "limit": None,
        "notes": "New in Ladder Baseline 4. A Rust engine whose network is compiled in, "
        "so nothing goes beside it. Its v3 (x86-64-v3) files are used for both builds; "
        "the v4 files need AVX-512. The Linux v1, v2, v3 and v4 files of the release "
        "are byte for byte the same program (llvm-objdump finds AVX2 code and no "
        "AVX-512 in it). Hash and Threads only: its move overhead is fixed at 5 ms, "
        "and its source subtracts it from the clock without a check, so under 5 ms "
        "left the time wraps around (a loss on time). GitHub publishes no digest; "
        "these are what it served on 2026-12-05.",
    },
    {
        "name": "Mantissa 3.7.2",
        "windows": {
            "method": "download",
            "url": "https://github.com/jtheardw/mantissa/releases/download/"
            "v3.7.2/mantissa-3.7.2-windows-avx2.exe",
            "sha256": "bd6a2c7acb1a71919c91247325c864b8a757b49893b1890b22acac3c8d4c7463",
            "archive": "none",
            "binary": "mantissa-3.7.2-windows-avx2.exe",
        },
        "version": "v3.7.2",
        "source": "https://github.com/jtheardw/mantissa",
        "licence": "GPL-3.0",
        "method": "download",
        "url": "https://github.com/jtheardw/mantissa/releases/download/"
        "v3.7.2/mantissa-3.7.2-linux-avx2",
        "sha256": "d6a7bbe2c362533a700bb72bdbcc90ed441a906145f893c86a831f0311b189fb",
        "archive": "none",
        "binary": "mantissa-3.7.2-linux-avx2",
        "hash": True,
        "threads": True,
        "limit": None,
        "options": [("Move Overhead", 30)],
        "notes": "New in Ladder Baseline 4. A Rust engine whose network is compiled in as "
        "static arrays, so nothing goes beside it. Its avx2 files are used for both "
        "builds. No book or tablebase option (its Syzygy code is commented out). Its "
        "source looks the increment up under the wtime and btime keys, so it never "
        "reads winc or binc and plays as if there were no increment: it spends less "
        "time than it could, which is safe. GitHub publishes no digest; these are what "
        "it served on 2026-12-05.",
    },
    {
        "name": "Carp 3.0.1",
        "windows": {
            "method": "download",
            "url": "https://github.com/dede1751/carp/releases/download/"
            "v3.0.1/carp-v3.0.1-win-x86_64-V3.exe",
            "sha256": "cf1d3426ad785cf34e8536d3051222fe1c1d2429459674b18b9e39f60d6bc8b9",
            "archive": "none",
            "binary": "carp-v3.0.1-win-x86_64-V3.exe",
        },
        "version": "v3.0.1",
        "source": "https://github.com/dede1751/carp",
        "licence": "GPL-3.0",
        "method": "download",
        "url": "https://github.com/dede1751/carp/releases/download/"
        "v3.0.1/carp-v3.0.1-linux-x86_64-V3",
        "sha256": "5060bda0458dd63ebdd38ee12eb411a37c2863c4193876982be2ce07cd6b0038",
        "archive": "none",
        "binary": "carp-v3.0.1-linux-x86_64-V3",
        "hash": True,
        "threads": True,
        "limit": None,
        "notes": "New in Ladder Baseline 4. A Rust engine whose network is compiled in, "
        "so nothing goes beside it. Its V3 (x86-64-v3) files are used for both builds; "
        "the V4 files need AVX-512. The Linux program is statically linked: its only "
        "AVX-512 code is glibc's memmove and memset, which glibc picks at run time and "
        "only on a processor with AVX-512. The release files have no Syzygy support, "
        "so no tablebase option. Hash and Threads only: its move overhead is fixed at "
        "50 ms, and with under about 90 ms left it plays its first generated move "
        "without searching. Both digests are the ones in the release's own "
        "checksums.txt, and matched the files on 2026-12-05.",
    },
    {
        "name": "Black Marlin 9.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/jnlt3/blackmarlin/releases/download/"
            "9.0/blackmarlin-windows-x86-64-v3.exe",
            "sha256": "9fbc60c2b73fd68ca28fd357a3145c79844cd88fa0430918466147961a756748",
            "archive": "none",
            "binary": "blackmarlin-windows-x86-64-v3.exe",
        },
        "version": "9.0",
        "source": "https://github.com/jnlt3/blackmarlin",
        "licence": "GPL-3.0",
        "method": "download",
        "url": "https://github.com/jnlt3/blackmarlin/releases/download/"
        "9.0/blackmarlin-linux-x86-64-v3",
        "sha256": "980bd51860fc1cc61fd2216d5ca25fbcef1b5488bde1bce379d022b38b750642",
        "archive": "none",
        "binary": "blackmarlin-linux-x86-64-v3",
        "hash": True,
        "threads": True,
        "limit": None,
        "notes": "New in Ladder Baseline 4. A Rust engine whose network (about 29 MB) is "
        "compiled in, so nothing goes beside it. Its x86-64-v3 files are used for both "
        "builds; the v4 files need AVX-512. Hash and Threads (Lazy SMP), and "
        "UCI_ShowWDL and UCI_Chess960 at their defaults; no move-overhead, book or "
        "tablebase option. GitHub publishes no digest; these are what it served on "
        "2026-12-05.",
    },
    {
        "name": "Koivisto 9.0",
        "windows": {
            "method": "download",
            "url": "https://github.com/Luecx/Koivisto/releases/download/"
            "v9.0/Koivisto_9.0-windows-avx2-pgo.exe",
            "sha256": "9fcea126ed7dc882718bd22804d6c1227377009cd24fb983a1694a6d625e443e",
            "archive": "none",
            "binary": "Koivisto_9.0-windows-avx2-pgo.exe",
        },
        "version": "v9.0",
        "source": "https://github.com/Luecx/Koivisto",
        "licence": "GPL-3.0-or-later",
        "method": "download",
        "url": "https://github.com/Luecx/Koivisto/releases/download/"
        "v9.0/Koivisto_9.0-linux-avx2-pgo",
        "sha256": "1c28f937c0dae37e7f3834f8d0ce318d77da33bf2d392b23597c4b4b67e99b36",
        "archive": "none",
        "binary": "Koivisto_9.0-linux-avx2-pgo",
        "hash": True,
        "threads": True,
        "limit": None,
        "options": [("OwnBook", False), ("MoveOverhead", 30)],
        "notes": "New in Ladder Baseline 4. A C++ engine whose network is compiled in, so "
        "nothing goes beside it. Its avx2-pgo files are used for both builds; its "
        "release notes say PEXT and AVX-512 builds come from a third party, which the "
        "installer does not use. The Linux program is statically linked: its only "
        "AVX-512 code is glibc's memmove and memset, which glibc picks at run time and "
        "only on a processor with AVX-512. Its Polyglot book (OwnBook, off by default) "
        "is set off, as for every engine; SyzygyPath stays empty. The licence file is "
        "the GPL v3 text and its source headers say 'or (at your option) any later "
        "version'. GitHub publishes no digest; these are what it served on 2026-12-05.",
    },
    # Engines with a Windows program only; NOT_INSTALLABLE["linux"] says why.
    {
        "name": "Ethereal 12.75",
        "linux": None,
        "windows": {
            "method": "download",
            "url": "https://github.com/AndyGrant/Ethereal/releases/download/"
            "v12.75/Ethereal12.75-x64-popcnt-avx2.exe",
            "sha256": "5e891c6d5f0775ab71a1f200d49bac7f69e8c6653673cc9c779ee74768648791",
            "archive": "none",
            "binary": "Ethereal12.75-x64-popcnt-avx2.exe",
            "pext": {
                "url": "https://github.com/AndyGrant/Ethereal/releases/download/"
                "v12.75/Ethereal12.75-x64-pext-avx2.exe",
                "sha256": "22f12797fd43e220047b41c2f6373a20cabd893895a6e0a3c273339b911430e2",
                "binary": "Ethereal12.75-x64-pext-avx2.exe",
            },
        },
        "version": "v12.75",
        "source": "https://github.com/AndyGrant/Ethereal",
        "licence": "GPL-3.0",
        "hash": True,
        "threads": True,
        "limit": None,
        "options": [("MoveOverhead", 30)],
        "notes": "Official Windows binaries of the v12.75 release: popcnt-avx2 and "
        "pext-avx2. GitHub publishes no digest for these 2021 files; these are what it "
        "served on 2026-11-21, and the pext file is the one of Ladder Baseline 2.",
    },
    {
        "name": "Orion 1.1",
        "linux": None,
        "windows": {
            "method": "download",
            "url": "https://www.orionchess.com/download/Orion-v1.1.zip",
            "sha256": "7c109a3a6d476a1fea8582833bd0023334e995b3324376a9ef04ea5a731a43ac",
            "archive": "zip",
            "binary": "Orion-v1.1/orion64-v1.1-pop-avx.exe",
            "member_sha256": "712ba9848e84c9a7e92eb84553f6e56e4a6241e0d2f7ade86f5a18ed9ecf9083",
            "beside": ["Orion-v1.1/orion64-v1.1.nn"],
        },
        "version": "1.1",
        "source": "https://www.orionchess.com/",
        "licence": "Freeware",
        "hash": True,
        "threads": True,
        "limit": None,
        "notes": "Closed source; the author's site allows free use and unmodified "
        "redistribution, and the installer only downloads it. The zip holds three builds "
        "(plain, popcnt, popcnt-avx) and no AVX2 or PEXT one; pop-avx is the fastest and "
        "the one of Ladder Baseline 2, for both builds. Its network, orion64-v1.1.nn, is "
        "the default of its NN_FILE option and sits beside it. No digest is published; "
        "this one is what orionchess.com served on 2026-11-21.",
    },
]

# Engines of the baseline that the installer cannot provide, per system, and why.
NOT_INSTALLABLE = {"linux": {
    "Orion 1.1": "The official site (orionchess.com) offers Windows programs only and the "
    "source is not published, so there is nothing to download or build for Linux.",
    "Ethereal 12.75": "There is no official Linux binary, and the source of v12.75 does "
    "not run when built with a current compiler: it gives its per-thread data 64-byte "
    "alignment and allocates it with calloc, which does not provide that, so the engine "
    "crashes at the first `go` (seen with gcc 15.2 on 2026-11-21 at every optimisation "
    "level). Building it would mean patching the engine, which the installer does not do.",
}, "windows": {}}

# Engines added for Ladder Baseline 3, beside Ladder Baseline 2's: real
# full-strength rungs, from about 1600 to 2700 on the CCRL Blitz list (read on
# 2026-11-22; those are CCRL's ratings of these engines, not a scale Vyvrael
# has been measured on). They give the ladder more full-strength rungs around
# and above the entries 0.1.0-alpha.2 placed between on Ladder Baseline 2's
# own scale, for when milestone 7 moves it. They are not in Baseline 2's record.
NEW_IN_BASELINE_3 = [
    "Blunder 4.0.0", "Blunder 5.0.0", "Blunder 7.1.0", "Blunder 7.6.0",
    "MinimalChess 0.4.1", "MinimalChess 0.5", "MinimalChess 0.6",
    "Velvet 1.0.0", "Inanis 1.0.1", "Tantabus 1.0.2", "Tantabus 2.0.0",
]

# Why the low limited rungs left the ladder for Ladder Baseline 4.
_LOW_RUNGS = ("Ladder Baseline 4 keeps only the controlled low rungs, Stockfish 19-1320 and "
              "-1500 and Rodent IV-1600 and -2000 (the maintainer's decision, 2026-12-05; "
              "docs/proposals/baseline-4.md). ")

# Engines added for Ladder Baseline 4 (the maintainer, 2026-12-05;
# docs/proposals/baseline-4.md): full-strength rungs near and above
# Vyvrael 0.4.0, where Ladder Baseline 3 was thin. CCRL Blitz rates them
# from about 3090 to 3630 (read on 2026-12-05; CCRL's ratings, not this
# ladder's scale). They are not in Baseline 3's record.
NEW_IN_BASELINE_4 = [
    "Inanis 1.6.0", "Wahoo 4.0.0", "Pounce 3.0.0", "Simbelmyne 1.10.0", "Svart 6",
    "Mantissa 3.7.2", "Carp 3.0.1", "Black Marlin 9.0", "Koivisto 9.0",
]

# Names of the baselines that the installer no longer provides, and why. They
# stay in their baselines' records: Arasan 26.1-1800 is left out from Ladder
# Baseline 3 on, the others from Ladder Baseline 4 on.
RETIRED = {
    "Arasan 26.1-1800": "Too weak to tell Vyvrael builds apart: 13.5 points of 116 in Ladder "
    "Baseline 2, and not an opponent in the UCI_Elo calibration, unlike CT800 1.46-1200 "
    "and Arasan 26.1-1500, which were kept as its lowest rungs until Ladder Baseline 4 (the "
    "maintainer's decision, 2026-11-22).",
    "Arasan 26.1-1500": _LOW_RUNGS + "It fell 152 points in 0.4.0's calibration run and 280 in "
    "0.3.0's when the calibration games were added to the round robin's, so four games a "
    "pairing could not place it.",
    "CT800 1.46-1200": _LOW_RUNGS + "It fell 321 points in 0.4.0's calibration run and 357 in "
    "0.3.0's when the calibration games were added to the round robin's, so four games a "
    "pairing could not place it.",
    "CT800 1.46-1500": _LOW_RUNGS + "It fell 248 points in 0.4.0's calibration run and 212 in "
    "0.3.0's when the calibration games were added to the round robin's, so four games a "
    "pairing could not place it.",
    "CT800 1.46-1800": _LOW_RUNGS + "It rated below CT800 1.46-1500 in Ladder Baseline 3 and in "
    "0.4.0's games (-2527 against -2469), so its label says nothing about its strength.",
    "Rustic Alpha 1.5": "Left out of Ladder Baseline 4 as a duplicate rung: it rated within 6 "
    "points of Blunder 4.0.0 in 0.4.0's games (-1829 against -1834) and was not an opponent "
    "in the UCI_Elo calibration (the maintainer's decision, 2026-12-05; "
    "docs/proposals/baseline-4.md).",
    "Rustic Alpha 2.4": "Left out of Ladder Baseline 4 as a duplicate rung: it rated within 27 "
    "points of Rustic Alpha 3.0.6 in 0.4.0's games (-1774 against -1748) and was not an "
    "opponent in the UCI_Elo calibration (the maintainer's decision, 2026-12-05; "
    "docs/proposals/baseline-4.md).",
    "Nostradamus 0.4": _LOW_RUNGS + "It is a Python program that runs on Windows only, reports "
    "no score or depth, and fell 143 points in 0.4.0's calibration run and 221 in 0.3.0's "
    "when the calibration games were added to the round robin's.",
}

# What every engine of the ladder is given, as in the baselines. Each pin's
# `options` add the rest of Ladder Baseline 2's settings: books and online
# tablebases off and 30 ms of move overhead, under the engine's own option
# names (read from each engine's `uci` answer on 2026-11-21).
HASH_MB = 64


SYSTEMS = ("linux", "windows")
BUILDS = ("avx2", "pext")

# The fields of an entry that say where its program comes from. At the top
# level they describe the Linux program; an entry's "windows" section gives
# its own set for Windows.
SOURCE_FIELDS = ("method", "url", "sha256", "archive", "binary", "member_sha256",
                 "beside", "build")


def pin(engine: dict, system: str = "linux", build: str = "avx2") -> dict | None:
    """The engine's pin for one system and build, as one flat entry, or None
    if the engine cannot be installed there.

    On Linux the entry's own fields are the pin (an entry with "linux": None
    exists on Windows only). On Windows its "windows" section replaces the
    source fields. With build "pext", a "pext" section (at the top level for
    Linux, inside "windows" for Windows) replaces fields again: the PEXT
    build of an engine that offers one. Engines without one have a single
    build, used for both.
    """
    if system not in SYSTEMS or build not in BUILDS:
        raise ValueError(f"unknown system or build: {system}, {build}")
    if system == "linux":
        if "linux" in engine and engine["linux"] is None:
            return None
        flat = {k: v for k, v in engine.items() if k not in ("linux", "windows", "pext")}
        override = engine.get("pext")
    else:
        section = engine.get("windows")
        if section is None:
            return None
        flat = {k: v for k, v in engine.items()
                if k not in SOURCE_FIELDS + ("linux", "windows", "pext")}
        flat.update({k: v for k, v in section.items() if k != "pext"})
        override = section.get("pext")
    if build == "pext" and override:
        flat.update(override)
    return flat


def pins(system: str = "linux", build: str = "avx2") -> list[dict]:
    """Every engine that can be installed on `system`, as flat pins."""
    return [p for p in (pin(engine, system, build) for engine in ENGINES) if p is not None]


def ladder_names(system: str = "linux") -> list[str]:
    """Every name the installer can provide on `system`: each engine, then
    its limited variants, in the table's order."""
    names = []
    for engine in pins(system):
        names.append(engine["name"])
        names.extend(f"{engine['name']}-{elo}" for elo in engine.get("variants", []))
    return names


def by_name(name: str) -> dict:
    """The entry whose name is `name` (a base name, not a variant)."""
    for engine in ENGINES:
        if engine["name"] == name:
            return engine
    raise KeyError(name)
