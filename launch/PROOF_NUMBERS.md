# Proof numbers (PROVISIONAL)

> **PROVISIONAL.** One run of the tool, on a machine that was **not quiet** (other builds were running on it the whole time), with the
> build named below. These are not the numbers for a claim. The numbers for a claim are taken at the freeze (1 December) with the frozen
> build, alone on a quiet Mac mini, by the one command at the end of this file.

A claim that Cursio is fast, light or native needs a number and a way for anybody to take that number again. This file holds the way
(`release/proof_numbers.sh`, with its self-test `release/proof_numbers_test.sh`) and the first numbers it gave.

## At a glance (provisional)

| What | Number |
|---|---|
| Build | 0.1.0-alpha.4, bundle id dev.cursio.terminal, build 9cfeafa35 |
| Machine | Mac16,10, Apple M4, 10 cores, 16 GiB, arm64, macOS 15.6 (24G84) |
| Taken | 2026-11-15 15:24 MSK, script version 1 |
| Quiet machine | no at the start (load 30.68, compilers 7, swap 3509 MiB); highest one-minute load during the run 73.82 (quiet is at most 2.0, no compiler) |
| Cold start, median of 9 (worst, best) | 974 ms (2643 ms, 429 ms) |
| Memory 10 s after the first window, physical footprint, median (worst) | 49.9 MiB (54.7 MiB) |
| Same, resident size, median (worst) | 91.8 MiB (120.1 MiB) |
| Processes inside the app at that time | 3 |
| Cursio with 1 shell pane, 60s after they are up: footprint (resident) | 42.0 MiB (69.1 MiB), panes seen 1; the shells and programs under it add 4.1 MiB |
| Cursio with 6 shell panes, 60s after they are up: footprint (resident) | 49.8 MiB (68.6 MiB), panes seen 6; the shells and programs under it add 24.0 MiB |
| Cursio with 12 shell panes, 60s after they are up: footprint (resident) | 43.5 MiB (68.2 MiB), panes seen 12; the shells and programs under it add 48.3 MiB |
| Drift with 12 panes, footprint, 60s to 30min | -0.0 MiB (-0.1%) |
| App folder (no programs for Linux inside: see below) | 89.3 MiB |
| Main executable | 86.9 MiB (91,121,312 bytes), architectures: arm64 |

What is behind each line, how it was taken, and what it does not say, is below. Nothing here compares Cursio with another product: no
other product was measured, and no sentence of the form "faster than X" can be taken from this file.

## What the tool printed

The report below is the tool's own output, unedited except that its headings are one level lower and that three things of the machine it
ran on are written as words: the app's path as `target/Cursio.app`, the folder of the run as `RUN` and the user's name as `$USER`. The app
is the optimised bundle of commit `9cfeafa35`, and the tool is `release/proof_numbers.sh` as committed in `65904bf04`.

### Proof numbers: Cursio.app 0.1.0-alpha.4 (build 9cfeafa35)

| | |
|---|---|
| App | `target/Cursio.app` |
| Version | 0.1.0-alpha.4, bundle id dev.cursio.terminal, build 9cfeafa35 |
| Machine | Mac16,10, Apple M4, 10 cores, 16 GiB, arm64 |
| macOS | 15.6 (24G84) |
| Taken | 2026-11-15 15:24 MSK, script version 1 |
| Window session | console=yes locked=yes |
| Quiet machine | no at the start (load 30.68, compilers 7, swap 3509 MiB); highest one-minute load during the run 73.82 (quiet is at most 2.0, no compiler) |
| How the app was started | the program itself with a clean environment (`--launch direct`), each run with its own empty HOME |

#### Cold start: the start command to the first window on the screen

| Runs | Median | Worst | Best |
|---|---|---|---|
| 9 of 9 | 974 ms | 2643 ms | 429 ms |

Every run, in order (ms): 2643, 921, 2291, 1417, 666, 974, 2365, 429, 701

#### Memory 10 s after that window (every process inside the app)

| | Median | Worst |
|---|---|---|
| Memory, physical footprint (what Activity Monitor shows) | 49.9 MiB | 54.7 MiB |
| Resident size (`ps -o rss`; counts shared pages in each process) | 91.8 MiB | 120.1 MiB |
| Largest process alone, footprint | 37.1 MiB | 41.5 MiB |
| Processes inside the app | 3 | 3 |

Footprint of every run (MiB): 49.1, 49.7, 49.6, 49.0, 50.7, 50.1, 49.9, 50.7, 54.7

#### Size

| | |
|---|---|
| Folder, disk blocks (`du -sk`) | 89.3 MiB |
| Folder, sum of the file sizes | 89.3 MiB |
| Main executable `cursio` | 86.9 MiB (91,121,312 bytes), architectures: arm64 |

#### Cursio with shell panes, each running `sleep 600`, 60s after they are up

| Panes asked for | Panes seen | Shells | Programs | Cursio, footprint | Cursio, resident | Shells and programs under it, footprint |
|---|---|---|---|---|---|---|
| 1 | 1 | 1 | 1 | 42.0 MiB | 69.1 MiB | 4.1 MiB |
| 6 | 6 | 6 | 6 | 49.8 MiB | 68.6 MiB | 24.0 MiB |
| 12 | 12 | 12 | 12 | 43.5 MiB | 68.2 MiB | 48.3 MiB |

#### Drift with 12 panes (the same run, readings by the clock since the panes were up)

| After | Panes seen | Shells | Programs | Cursio, footprint | Cursio, resident | Shells and programs under it, footprint | Load |
|---|---|---|---|---|---|---|---|
| 60s | 12 | 12 | 12 | 43.5 MiB | 68.2 MiB | 48.3 MiB | 52.76 |
| 5min | 12 | 12 | 12 | 43.5 MiB | 53.0 MiB | 48.3 MiB | 25.87 |
| 10min | 12 | 12 | 0 | 43.5 MiB | 52.3 MiB | 37.7 MiB | 62.59 |
| 15min | 12 | 12 | 0 | 43.5 MiB | 54.0 MiB | 37.7 MiB | 28.01 |
| 20min | 12 | 12 | 0 | 43.5 MiB | 55.4 MiB | 37.7 MiB | 22.89 |
| 25min | 12 | 12 | 0 | 43.5 MiB | 49.8 MiB | 37.7 MiB | 26.19 |
| 30min | 12 | 12 | 0 | 43.5 MiB | 56.8 MiB | 37.7 MiB | 73.82 |

Change in Cursio's footprint from 60s to 30min: -0.0 MiB (-0.1%).

#### What this does not say

- One machine (Mac16,10, arm64), one macOS (15.6 (24G84)). No other product was measured, so nothing here compares Cursio with anything.
- **The machine was not quiet** (load 30.68, compilers 7, swap 3509 MiB at the start, highest load 73.82): times are probably too long and memory may be off. Run it again on a machine that does nothing else.
- The console session was locked (console=yes locked=yes). Windows are still on the screen list while it is locked (checked with a test window), but the times were not taken on an unlocked desktop.
- The app was started by running its program with a clean environment (`--launch direct`), not by `open -n`: LaunchServices is not in these times. The start takes the program's own cost, not the Finder's.
- "Cold" means a new process with an empty HOME and no saved state. The app's files were in the system's cache from the earlier runs (the first run is the closest to a cold disk, and it is the first number in the list).
- The start time ends at the first window that is on the screen, at layer 0, and at least 100 points on each side, owned by a process inside the app; the clock is read every few milliseconds, so a time is good to about 5 ms. It does not say that the window is drawn or ready for input.
- Memory is read from the system's own counters for every process whose executable is inside the app, `ri_phys_footprint` and `ri_resident_size`; a program that the app started outside its folder (a shell, a helper) is not in the first tables.
- The first tables are a plain launch of Cursio on an empty HOME (its first-run window), which starts its standalone session server when it has one: every process inside the app is in the sums.
- The panes tables are Cursio's scripted run (`CURSIO_SCRIPT`), which keeps its panes in the window's own server, in one process; a person's run adds the standalone server of the first tables. The last column adds the shells and programs under the app's process.
- The programs in the panes end after `sleep 600` runs out; the drift table shows how many are left at each reading, and the shells stay.

#### How to take it again

```
release/proof_numbers.sh target/Cursio.app --runs 9 --launch direct --force --wait-quiet 3 --out RUN/proof_run.md --raw RUN/proof_raw.txt
```

- The helper that finds the window and reads the memory: compiled from the source in this script with Apple clang version 17.0.0 (clang-1700.0.13.5).
- A run starts the app as: `/usr/bin/env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin USER=$USER LOGNAME=$USER SHELL=/bin/zsh LANG=en_US.UTF-8 HOME=RUN/home TMPDIR=RUN/tmp/ XDG_CONFIG_HOME=RUN/cfg XDG_DATA_HOME=RUN/data XDG_STATE_HOME=RUN/state XDG_CACHE_HOME=RUN/cache CURSIO_HOME=RUN/cursio CURSIO_CONFIG=RUN/config.toml ZDOTDIR=RUN/home APP/Contents/MacOS/cursio`.
- The panes runs start Cursio with `CURSIO_SCRIPT` set to a script that splits the window into 1x1, 3x2 and 4x3 panes (`key cmd-d`, `key cmd-shift-d`, `key alt-cmd-left`), types `sleep 600` into each, writes `describe` and a stamp, and waits; the script counts the panes it sees.

## What was not measured, and why

- **A start by `open -n`.** The run was made from a sandboxed shell (the tool's own message calls it "fenced"): `open` starts an app there
  but does not pass `--env` on, and a start without the variable would use a real HOME. With `--launch open` the tool first starts a
  small test app with a variable and reads it back, and stops (exit 3) when the variable does not arrive; here it did not. So this run
  started the program itself with a clean environment (`--launch direct`), and the time LaunchServices takes is not in the start
  numbers. The freeze command below uses `open -n`.
- **A cold disk.** "Cold" is a new process with an empty HOME and no saved state. The app's files are in the system's cache after the
  first run; a start from a cold disk needs `purge`, which needs root. The first number of the list is the closest to it.
- **A quiet machine.** The machine ran other builds throughout. The report names the load at the start and the highest load seen; times
  taken under load are too long, and memory may be off by the swap in use. This is why the file is provisional.
- **The release build.** The app measured is a local optimised build of commit `9cfeafa35` (`CURSIO_FULL_OPT=1`, `bundle.sh`), ad-hoc
  signed, Apple silicon only. Two things differ from the release: `Cargo.toml` sets `incremental = true` for the release profile (the
  release workflow builds without it), and the bundle was made with `CURSIO_LINUX=0`, so it has no `Contents/Resources/remote` (the two
  programs for Linux that the release carries). The folder size here is smaller than the release app's by those two programs.
- **What the first window is.** The first-run window of an empty HOME, not a window with tabs or a Thread.
- **Anything but start time, memory and size.** No frame times, no CPU or energy, no download size, no other CPU, no other macOS.
- **How far the memory numbers can be trusted today.** On this loaded machine (swap in use) the footprint of the same program moved by
  about 6 MiB from one start to the next (49.0 to 54.7 MiB after 10 s idle), and the three pane rows are not a rising line (42.0, 49.8
  and 43.5 MiB for 1, 6 and 12 panes). A difference of that size between two rows is noise, not the cost of a pane; the rows say that the
  app itself stays within about 42 to 50 MiB from 1 to 12 panes, and the footprint did not move at all through the 30 minutes (43.5 MiB at
  every reading). The shells and programs under the app cost about 4 MiB for each pane (4.1, 24.0 and 48.3 MiB for 1, 6 and 12): that is
  `zsh` and `sleep`, not Cursio. The resident size moved most (49.8 to 56.8 MiB across the readings, with no trend), as paging does under load.
- **Idle.** "Idle" means no input for the stated seconds; the app may still do its own work in that time. The default program of a pane,
  `sleep 600`, ends after 10 minutes, so in the drift table the programs fall from 12 to 0 at the 10-minute reading and the 12 shells
  stay, idle at a prompt. The freeze command gives each pane `sleep 2400`, which outlives the 30 minutes.

## How the numbers are taken

`release/proof_numbers.sh APP.app` runs one app and prints the report above.

- **Window.** A small C program, compiled by the script with `cc` from the source inside it (`--print-probe-source` writes it out), starts
  the app and reads the system's window list (`CGWindowListCopyWindowInfo`) every few milliseconds until a window of a process of the app
  is on the screen at layer 0, at least 100 points on each side. It needs no permission to record the screen: the owner, layer and size of
  a window are listed for anybody, and the title and the picture are not read. `osascript` is not used.
- **Memory.** The same program reads, for every process whose executable lies inside the app, the physical footprint (what Activity
  Monitor shows as Memory) and the resident size (what `ps -o rss` shows) from `proc_pid_rusage`, and sums them.
- **Panes (Cursio only).** Cursio's own scripted run (`CURSIO_SCRIPT`) splits the window into 1x1, 3x2 and 4x3 panes, types `sleep 600`
  into each, writes what it sees (the tool counts the panes) and waits. The tool reads the memory 60 s later, and for 12 panes every
  5 minutes up to 30 minutes.
- **Safety.** Each run has its own empty HOME in `/tmp`; for Cursio also its own `CURSIO_HOME` and `CURSIO_CONFIG`, so no run can meet a
  person's windows or server. The tool refuses to start when the app is already running, and ends every process inside the app when a
  run ends (so it must not be pointed at an app that a person is using).
- **Self-test.** `bash release/proof_numbers_test.sh` runs the arithmetic, the refusals (a path that is not an app, an app that is
  running, a machine that is not quiet, a shell that drops the environment of `open`), the whole pipeline against a stand-in for the system
  and a stand-in app, and the helper itself on small programs that clang makes. Result: 165 of 165 cases went as they should

## The one command for the freeze (1 December)

On the frozen build, alone on a quiet Mac mini, from a shell that is not fenced (so that `open` passes the environment on), with no other
build running (the tool waits up to 30 minutes for a quiet machine and refuses to measure if there is none):

```
release/proof_numbers.sh ~/freeze/Cursio.app --runs 9 --launch open --wait-quiet 30 --pane-cmd 'sleep 2400' --out launch/PROOF_NUMBERS_FREEZE.md --raw launch/proof_numbers_freeze_raw.txt
```

`~/freeze/Cursio.app` is a copy of the frozen build's app that nobody has started. The run takes about 35 minutes (nine starts, then the
panes, then 30 minutes of drift), plus up to 30 minutes of waiting for a quiet machine. Its output replaces the table above. The tool
exits 3 and measures nothing when the machine does not become quiet or `open` does not pass the environment on: that is an answer, not a
failure to retry with `--force`.
