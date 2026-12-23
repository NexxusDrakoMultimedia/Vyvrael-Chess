# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""Runs a list of SPRTs one after another with match.ps1 or match.sh.

The list is a JSON file (see "A queue of SPRTs" in docs/TESTING.md). Each
test is run by the match script of this system, and its result is read from
the notes and log it leaves, by `record_sprt.read_run`. The queue goes on to
the next test only after "H1 accepted", because the next build usually
contains the change the last test was about.

Results are kept beside the list in `<list>.results.json`, so that starting
the queue again goes on where it stopped. A result belongs to the builds and
settings it was played with: if either changed, the queue refuses to go on
rather than count it for something else.

Nothing is written to docs/testing/sprt-history.md: recording a result stays
a step of its own, with record_sprt.py.

Standard library only.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import record_sprt  # noqa: E402  (beside this file)

SCRIPTS = Path(__file__).resolve().parent
PASSED = "H1 accepted"

# What a test may set: the names of match.sh's options without the dashes.
REQUIRED = ("test", "test-name", "base", "base-name", "elo0", "elo1", "alpha", "beta", "rounds",
            "openings")
VALUES = REQUIRED + ("tc", "nodes", "hash", "concurrency", "seed", "out-dir")
SWITCHES = ("deterministic", "low-priority")
LISTS = ("test-option", "base-option")
PATHS = ("test", "base", "openings", "out-dir")
# These say how a test is run on the machine, not what is tested, so they may
# change between two starts of the queue.
MACHINE = ("concurrency", "low-priority", "out-dir")

LABEL = re.compile(r"[A-Za-z0-9._-]+")
FILES = re.compile(r"^match\.(?:ps1|sh): log .+, notes (.+?)\s*$")


class QueueError(Exception):
    """The queue cannot be read or cannot go on."""


@dataclass(frozen=True)
class Test:
    label: str
    settings: dict

    def fingerprint(self) -> str:
        """Identifies what is tested: the settings that matter for the result
        and the content of the files it is played with, wherever they lie."""
        what = {key: value for key, value in self.settings.items() if key not in MACHINE + PATHS}
        for key in LISTS:
            what[key] = [text for text in self.settings.get(key, []) if not net_of(text)]
        what["files"] = self.digests()
        return hashlib.sha256(json.dumps(what, sort_keys=True).encode()).hexdigest()

    def digests(self) -> list[str]:
        """The SHA-256 of the test build, the base build and the opening
        file, then of each network given with EvalFile, named by its side."""
        found = [digest(Path(self.settings[key])) for key in ("test", "base", "openings")]
        for key in LISTS:
            nets = [net_of(text) for text in self.settings.get(key, [])]
            found += [f"{key} {digest(net)}" for net in nets if net]
        return found


def net_of(option: str) -> Path | None:
    """The file an `EvalFile=FILE` option names, or None for any other."""
    name, _, value = option.partition("=")
    if name.strip().lower() != "evalfile" or value in ("", "<empty>"):
        return None
    return Path(value)


def digest(path: Path) -> str:
    try:
        return hashlib.sha256(path.read_bytes()).hexdigest()
    except OSError as problem:
        raise QueueError(f"cannot read {path}: {problem}") from None


# --- the list ----------------------------------------------------------------


def read_queue(path: Path) -> list[Test]:
    """The tests of the list, each with the defaults filled in. Relative
    paths are taken from the folder the list lies in."""
    try:
        data = json.loads(path.read_text(encoding="utf-8-sig"))
    except (OSError, ValueError) as problem:
        raise QueueError(f"cannot read {path}: {problem}") from None
    if not isinstance(data, dict) or set(data) - {"defaults", "tests"}:
        raise QueueError(f"{path} must be an object with 'tests' and, if wanted, 'defaults'")
    defaults, entries = data.get("defaults", {}), data.get("tests")
    if not isinstance(defaults, dict) or not isinstance(entries, list) or not entries:
        raise QueueError(f"{path} needs a list 'tests' that is not empty; 'defaults' is an object")
    if "label" in defaults:
        raise QueueError("'label' cannot be a default: every test needs its own")
    tests: list[Test] = []
    for number, entry in enumerate(entries, 1):
        if not isinstance(entry, dict):
            raise QueueError(f"test {number} is not an object")
        test = read_test(number, {**defaults, **entry}, path.resolve().parent)
        if any(test.label.lower() == other.label.lower() for other in tests):
            raise QueueError(f"the label '{test.label}' is there twice")
        tests.append(test)
    return tests


def read_test(number: int, given: dict, folder: Path) -> Test:
    settings = dict(given)
    label = settings.pop("label", None)
    if not isinstance(label, str) or not LABEL.fullmatch(label):
        raise QueueError(f"test {number} needs a 'label' of letters, digits, '.', '_' and '-'")
    where = f"test '{label}'"
    unknown = sorted(set(settings) - set(VALUES + SWITCHES + LISTS))
    if unknown:
        raise QueueError(f"{where}: unknown setting '{unknown[0]}'")
    missing = [key for key in REQUIRED if key not in settings]
    if missing:
        raise QueueError(f"{where}: '{missing[0]}' is missing")
    for key, value in settings.items():
        if key in SWITCHES:
            good = isinstance(value, bool)
        elif key in LISTS:
            good = isinstance(value, list) and all(isinstance(text, str) and text for text in value)
        else:
            good = isinstance(value, (str, int, float)) and not isinstance(value, bool) and value != ""
        if not good:
            raise QueueError(f"{where}: '{key}' has a value of the wrong kind")
        if key in PATHS:
            settings[key] = str(folder / str(value))
        elif key in VALUES:
            settings[key] = str(value)
    for key in LISTS:
        for text in settings.get(key, []):
            net = net_of(text)
            if net and not net.is_absolute():
                raise QueueError(f"{where}: EvalFile needs a full path, not '{net}'")
    if "tc" in settings and "nodes" in settings:
        raise QueueError(f"{where}: 'tc' and 'nodes' cannot go together")
    return Test(label, settings)


# --- the match script ----------------------------------------------------------


def runner() -> tuple[list[str], bool]:
    """How to start this system's match script, and whether it is the
    PowerShell one."""
    if os.name != "nt":
        return ["bash", str(SCRIPTS / "linux" / "match.sh")], False
    shell = shutil.which("pwsh") or shutil.which("powershell")
    if not shell:
        raise QueueError("neither pwsh nor powershell was found")
    script = str(SCRIPTS / "windows" / "match.ps1")
    return [shell, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", script], True


def encoding() -> str:
    """What the match script's output is written in. PowerShell writes to a
    pipe in the console's code page, or the system's OEM one without a
    console."""
    if os.name != "nt":
        return "utf-8"
    import ctypes
    page = ctypes.windll.kernel32.GetConsoleOutputCP()
    return f"cp{page}" if page else "oem"


def environment() -> dict[str, str]:
    """The environment for the match script. Windows PowerShell started from
    PowerShell 7 inherits module paths that hide its own Get-FileHash, so
    they are left out and each shell finds its own."""
    return {key: value for key, value in os.environ.items() if key.upper() != "PSMODULEPATH"}


def command(test: Test, label: str, dry_run: bool) -> list[str]:
    start, powershell = runner()

    def flag(key: str) -> str:
        if powershell:
            return "-" + "".join(part.capitalize() for part in key.split("-"))
        return "--" + key

    words = start + ["sprt"]
    for key, value in test.settings.items():
        if key in SWITCHES:
            if value:
                words += [flag(key)]
            elif key == "low-priority":
                # Said out loud, or LOW_PRIORITY in local.env would decide.
                words += [flag("no-low-priority")]
        elif key in LISTS and powershell:
            # match.ps1 takes one list, split at semicolons.
            if any(";" in text for text in value):
                raise QueueError(f"test '{test.label}': match.ps1 cannot take an option with a ';'")
            words += [flag(key), ";".join(value)] if value else []
        elif key in LISTS:
            for text in value:
                words += [flag(key), text]
        else:
            words += [flag(key), value]
    words += [flag("label"), label]
    return words + ([flag("dry-run")] if dry_run else [])


def check(test: Test, show: bool) -> None:
    """Asks the match script for a dry run, so that a mistake in the last
    test is found before the first one is played."""
    try:
        done = subprocess.run(command(test, test.label, True), env=environment(), stdin=subprocess.DEVNULL,
                              capture_output=True, encoding=encoding(), errors="replace")
    except OSError as problem:
        raise QueueError(f"cannot start the match script: {problem}") from None
    if done.returncode != 0:
        said = (done.stderr.strip() or done.stdout.strip())
        raise QueueError(f"the match script refuses test '{test.label}':\n{said}")
    if show:
        print(f"\n{test.label}:\n{done.stdout.strip()}")


def play(test: Test, label: str) -> dict:
    """Plays one test, passing on what the match script prints, and reads
    the result from the files it names."""
    files, notes = test.digests(), None
    try:
        match = subprocess.Popen(command(test, label, False), env=environment(), stdin=subprocess.DEVNULL,
                                 stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                 encoding=encoding(), errors="replace", bufsize=1)
    except OSError as problem:
        raise QueueError(f"cannot start the match script: {problem}") from None
    with match:
        try:
            for line in match.stdout:
                print(line, end="", flush=True)
                found = FILES.match(line)
                notes = Path(found.group(1)) if found else notes
        except KeyboardInterrupt:
            # The console sends Ctrl+C to the match too: let it end first.
            for _ in match.stdout:
                pass
            raise
    if match.returncode != 0:
        raise QueueError(f"test '{test.label}' failed: the match script ended with status {match.returncode}")
    if notes is None:
        raise QueueError(f"test '{test.label}': the match script did not name its notes")
    try:
        run = record_sprt.read_run(notes)
    except record_sprt.RecordError as problem:
        raise QueueError(f"test '{test.label}' has no result that can be used: {problem}") from None
    # The match script takes its SHA-256 before the games, so a file that was
    # replaced during them shows only when it is read again now.
    if test.digests() != files or [run.test[1].lower(), run.base[1].lower()] != files[:2]:
        raise QueueError(f"test '{test.label}': a build, the openings or a network changed while it was running")
    return {
        "outcome": run.outcome,
        "score": f"{run.wins} - {run.losses} - {run.draws} in {run.games} games",
        "elo": f"{run.elo} +/- {run.margin}",
        "notes": str(notes),
    }


# --- the results -----------------------------------------------------------------


def beside(path: Path, ending: str) -> Path:
    return path.with_name(path.name.removesuffix(".json") + ending)


def read_results(path: Path) -> dict:
    """`{label: {"fingerprint", "tries", and once finished "outcome", ...}}`"""
    if not path.exists():
        return {}
    try:
        results = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(results, dict) or not all(isinstance(entry, dict) for entry in results.values()):
            raise ValueError("not an object of objects")
    except (OSError, ValueError) as problem:
        raise QueueError(f"cannot read the results in {path}: {problem}") from None
    return results


def write_results(path: Path, results: dict) -> None:
    """Written whole and then moved into place, so that a power cut leaves
    the old file or the new one."""
    new = path.with_name(path.name + ".new")
    new.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    os.replace(new, path)


def finished(test: Test, results: dict) -> dict | None:
    """The test's result, if it has one for these builds and settings."""
    entry = results.get(test.label)
    if not entry or "outcome" not in entry:
        return None
    if entry.get("fingerprint") != test.fingerprint():
        raise QueueError(
            f"test '{test.label}' already has a result ({entry['outcome']}), but for another build, network or "
            "opening file, or for other settings. Give the new test another label")
    return entry


class Lock:
    """Held while a queue runs. The system lets go of it when the program
    ends, however it ends, so a crash leaves nothing to clean up."""

    def __init__(self, path: Path):
        self.file = path.open("a+b")

    def take(self) -> bool:
        try:
            if os.name == "nt":
                import msvcrt
                self.file.seek(0)
                msvcrt.locking(self.file.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(self.file, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            return False
        return True

    def __enter__(self) -> Lock:
        return self

    def __exit__(self, *_: object) -> None:
        self.file.close()


# --- what the program does ---------------------------------------------------------


def show(tests: list[Test], results: dict) -> None:
    for number, test in enumerate(tests, 1):
        entry = finished(test, results)
        said = f"{entry['outcome']}, {entry['score']}, Elo {entry['elo']}" if entry else "no result yet"
        print(f"{number}. {test.label}: {said}")


def run_queue(tests: list[Test], path: Path) -> int:
    results_path, stop = beside(path, ".results.json"), beside(path, ".stop")
    # An old request goes first: one made from here on is meant for this run.
    stop.unlink(missing_ok=True)
    results = read_results(results_path)
    waiting = []
    for test in tests:
        entry = finished(test, results)
        if entry is None:
            waiting.append(test)
        elif entry["outcome"] != PASSED:
            show(tests, results)
            print(f"\nThe queue stops at '{test.label}': {entry['outcome']}. Take it out of the list, and "
                  "rebuild what was built on it, before going on.")
            return 1
    for test in waiting:
        check(test, show=False)
    for test in waiting:
        if stop.exists():
            stop.unlink()
            print(f"\nStopped as asked, before '{test.label}'. Start the queue again to go on.")
            return 0
        # Files of an interrupted try stay as they are; the next try gets
        # names of its own, since the match script refuses to mix games.
        tries = results.get(test.label, {}).get("tries", 0) + 1
        entry = {"fingerprint": test.fingerprint(), "tries": tries}
        results[test.label] = entry
        write_results(results_path, results)
        print(f"\n=== {test.label} (test {tests.index(test) + 1} of {len(tests)}) ===", flush=True)
        entry.update(play(test, test.label if tries == 1 else f"{test.label}-try{tries}"))
        write_results(results_path, results)
        if entry["outcome"] != PASSED:
            print()
            show(tests, results)
            print(f"\nThe queue stops here: '{test.label}' ended {entry['outcome']}, and later tests may "
                  "build on it.")
            return 1
    stop.unlink(missing_ok=True)
    print()
    show(tests, results)
    print("\nEvery test in the list is accepted. Record each with record_sprt.py.")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Run a list of SPRTs one after another; stop at the first that is not accepted.")
    parser.add_argument("queue", type=Path, help="the list of tests, a JSON file (docs/TESTING.md)")
    what = parser.add_mutually_exclusive_group()
    what.add_argument("--dry-run", action="store_true",
                      help="check every test without a result, print its command and play nothing")
    what.add_argument("--status", action="store_true", help="show the results so far")
    what.add_argument("--stop", action="store_true",
                      help="tell a running queue to stop after the test in progress")
    args = parser.parse_args(argv)
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    try:
        tests = read_queue(args.queue)
        if args.dry_run or args.status:
            results = read_results(beside(args.queue, ".results.json"))
            show(tests, results)
            for test in tests if args.dry_run else []:
                if finished(test, results) is None:
                    check(test, show=True)
            return 0
        with Lock(beside(args.queue, ".lock")) as lock:
            free = lock.take()
            if args.stop:
                if free:
                    raise QueueError("this queue is not running")
                beside(args.queue, ".stop").touch()
                print("The queue will stop after the test in progress.")
                return 0
            if not free:
                raise QueueError("this queue is already running")
            return run_queue(tests, args.queue)
    except (QueueError, OSError) as problem:
        print(f"sprt_queue.py: {problem}", file=sys.stderr)
        return 2
    except KeyboardInterrupt:
        print("\nsprt_queue.py: interrupted; the test in progress has no result and starts afresh next time",
              file=sys.stderr)
        return 130


if __name__ == "__main__":
    raise SystemExit(main())
