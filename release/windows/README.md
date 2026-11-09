# The Windows guard

Cursio does not run on Windows yet. The Windows work (the `os_*` modules, the native window) is done in many packs at once, and a
guard keeps them from undoing each other and keeps new code from making it worse. This folder is the guard's tools. The rules for
people who write code are in [../../docs/WINDOWS.md](../../docs/WINDOWS.md).

| File | What it is |
| --- | --- |
| `check.sh` | Runs `cargo check` for `x86_64-pc-windows-msvc` from a Mac or Linux machine in one of four shapes and prints ONE line, `SHAPE ERRORS FILES` |
| `ratchet.sh` | Compares the numbers of `check.sh` with `.github/windows-errors.txt`: fails when one grows, says `lower the file to N` when one shrinks. The third number is the tests ignored on Windows (counted in `src`), and the test code itself is held at 0 errors |
| `mark_unix_tests.py` | Puts `#[cfg(unix)]` on the tests and helpers that need a Unix, or `#[cfg_attr(windows, ignore = "WHY")]` on the ones a run named with a reason; one attribute line, never a changed body; dry run unless `--do`; stdlib only |
| `test_mark_unix_tests.py` | 21 cases of the tool above on made-up Rust text: `python release/windows/test_mark_unix_tests.py` |
| `scripts.md` | The e2e scripts on the PC: what in a script is POSIX shell or the Mac's and why, and the list of the fifteen that were to be read (empty until the scripts are on the PC) |
| `scan_scripts.py` | Reads shell scripts and says for each what a Windows PC will not do as it is (text only, nothing is run; stdlib only): `python release/windows/scan_scripts.py a.sh b.sh` |
| `test_scan_scripts.py` | 12 cases of the tool above on made-up scripts: `python release/windows/test_scan_scripts.py` |
| `rr.sh` | Runs scripts of the e2e suite on the PC from Git Bash, each in a throwaway home with stand-in agents and none of the person's variables, and copies the pictures and texts back (written, not run; see "The loop with the PC") |
| `rc-stub.sh` | A stand-in resource compiler, so that the window shapes can be checked on a Mac (see below) |
| `test_check_ratchet.sh` | 69 cases that try the three scripts above on made-up text and a stand-in `cargo`; run by hand, `bash release/windows/test_check_ratchet.sh` |
| `GATE.md` | How the Windows check runs in CI and by hand, how its numbers are lowered, and what each repository variable of the Windows CI does |
| `setup_pc.ps1` | Makes the small Windows 11 PC ready; [../../docs/WINDOWS_PC.md](../../docs/WINDOWS_PC.md) says how |
| `package.ps1` | Makes the unsigned zip of Cursio for Windows: `cursio-VERSION-windows-x64.zip` and its `.sha256` (see "The Windows image" below) |
| `cursio.cmd` | The launcher in the zip, for a terminal: it runs the build that the file `current` names, in place when it is given words, and by starting `cursio-launch.exe` when it is given none, as "The launcher and the console" says. `win_install::launcher_text` writes the same text, and a test holds the two together |
| `cursio_launch.rs` | The second program of the package, `cursio-launch.exe`, which a double-click starts: a program of the window subsystem that starts the build that `current` names and ends, so that Windows shows no console of ours (see "The launcher and the console"). It is built by `Cargo.toml`, put in the zip by `package.ps1` and installed by `cursio.iss` |
| `Read me first.txt` | The short text in the zip: the SmartScreen steps, how to start, what Cursio needs |
| `cursio.iss` | The Inno Setup script of the installer (one person, no administrator), made from the tree that `package.ps1` leaves in `stage\`: the Start entry with the id of the window, and `Open in Cursio` in the folder menu of Explorer |

The workflow is `.github/workflows/windows.yml`. The tables of places that build and are still wrong are in `src/win_rules/tests.rs` (its module is `src/win_rules.rs`).

## The four shapes

| Shape | Cargo flags | What it checks | In the ratchet |
| --- | --- | --- | --- |
| `headless` | `--no-default-features` | The session server that runs on a computer with no window | yes |
| `window` | none | The app: the window and everything under it | yes |
| `tests` | `--no-default-features --tests` | The test code, which is built for Windows too: held at 0 errors since fix181 (the third number of the file counts ignored tests, not errors) | yes |
| `offscreen` | `--features offscreen` | The app with the scripted harness and PNG output | no: by hand |

On the base these were measured (commit `1166987c2`, which is the base `2a0eb0cfa` and the new files of this folder, nothing of the
app changed): `headless` 404 errors in 68 files, `window` 424 in 78, `tests` 843 in 196, `offscreen` 424 in the same 78 files as
`window`. Every headless file is also in the window list, which has 10 more. That is why `offscreen` is not a number of its own:
it adds no error that `window` does not have. `cargo check` with `--message-format json` gave the same 404 and 843 as the lines of
text that the script counts (an error counts when it has a place: `file:line:column: error`).

## Why two stand-ins for the window shapes

The window shapes build `gpui-pre`, the windowing crate, for Windows on a machine that is not Windows. Two of its build steps
expect a Windows machine, and without a stand-in the check would stop in a build script before it looked at our code.

- **The resource compiler.** The `build.rs` of `gpui-pre-0.3.9` has the feature `windows-manifest`, which calls `embed_resource`,
  which runs a resource compiler (`rc.exe`, or `windres` elsewhere) to put a manifest into the program. There is none on a Mac. The
  script sets `RC_x86_64_pc_windows_msvc` to `rc-stub.sh`, which says `GNU windres` when it is asked its version (that is how
  `embed_resource` recognises a compiler), writes an empty file where it is told to, and exits 0. Nothing is compiled, and nothing
  needs to be: `cargo check` never links, so the resource is never read.
- **The shaders.** The `build.rs` of `gpui-pre-windows` compiles its HLSL shaders with `fxc.exe`, but only on a Windows host and
  only when debug assertions are off, and `directx_renderer.rs` includes the compiled bytes only under `cfg(not(debug_assertions))`.
  The script sets `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true`, so there is nothing to compile and nothing to include. Our own
  code has no `cfg(debug_assertions)` (`rg debug_assertions src` finds none on this base), so the flag changes what is checked only
  inside the dependencies: where they have a debug flavour and a release flavour, the check sees the debug one.

Neither stand-in lets an error of ours pass. They only take away two failures that are the machine's and not the code's. Run them on
a Windows host and neither is needed: the real tools are there.

## Where the Windows standard library comes from

`cargo check --target` needs the standard library of the target. Two ways, in the order the script tries them:

1. `WIN_SYSROOT=FOLDER`: a folder that holds `lib/rustlib/x86_64-pc-windows-msvc`. The script gives it to rustc as its sysroot with
   `RUSTFLAGS=--sysroot=FOLDER` (with `--target` given, `RUSTFLAGS` reach only the crates of the target, never a build script
   or a proc macro, so the host's own tools are not touched). Take the archive `rust-std-1.95.0-x86_64-pc-windows-msvc.tar.xz`
   from Rust's own distribution (`static.rust-lang.org/dist`; check its sha256, `7c659bdc88646e7e1befa370881bd311be87b26f006933a28b40dcab2f7cc832`
   for 1.95.0), unpack it, and link the folder:

   ```sh
   tar -xf rust-std-1.95.0-x86_64-pc-windows-msvc.tar.xz
   mkdir -p FOLDER/lib/rustlib
   ln -s "$PWD/rust-std-1.95.0-x86_64-pc-windows-msvc/rust-std-x86_64-pc-windows-msvc/lib/rustlib/x86_64-pc-windows-msvc" \
         FOLDER/lib/rustlib/x86_64-pc-windows-msvc
   ```

2. Without it, the toolchain's own: `rustup target add x86_64-pc-windows-msvc` once.

The CI job installs the target with rustup. A machine that refuses `rustup target add` uses the first way.

## What the check does not see

- What fails only at link time or at run time. `cargo check` stops after type checking.
- Code that is under `cfg(not(windows))` or `cfg(unix)`. That code is skipped, and that is the point of the Windows work.
- What builds and is wrong on Windows without a word: a `/`, a read of `HOME`, a child with no console. That is
  `src/win_rules/tests.rs` for three of the twelve kinds, and the list in `docs/WINDOWS.md` for the rest.
- A dependency that has no Windows version or needs a Windows host to build. Apart from the two above, this base had none.
- `cargo deny`: the licences and sources of the Windows targets are checked by `cargo deny`, whose `deny.toml` now lists both
  Windows targets. Advisories need the network and are the Dependencies job's.

## The Windows image

`package.ps1`, `cursio.cmd`, `cursio_launch.rs`, `Read me first.txt` and `cursio.iss` make what a person downloads to run Cursio on a PC. Nothing in them is signed, and no workflow runs them: a release maintainer builds them by hand on the Windows test PC.

### What `package.ps1` makes

```
powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\package.ps1 [-OutDir C:\cp\out] [-ReleaseRepo OWNER/NAME] [-Python PATH]
```

It wants a tree with no change that was not committed (`-AllowDirty` stamps the build `COMMIT+7 digits` instead), Rust, git and, for `THIRD-PARTY-LICENSES.txt`, a python (`-Python`; `-NoThirdParty` makes a zip that is no release). It builds with `cargo build --locked --release` under the one set of flags of a release (the C runtime linked in, cargo's folder written as `/cargo`), stamps the build with the commit in `CURSIO_BUILD` (the program says it back with `cursio --build`, and the script refuses one that says another), reads the imports of the program and of the stub `cursio-launch.exe` (the same command builds both) with `dumpbin` when it is there and stops at a library of the C runtime, or at a stub that is not of the window subsystem, and writes under `OutDir\VERSION\`:

| File | What it is |
| --- | --- |
| `cursio-VERSION-windows-x64.zip` | `cursio.cmd`, `cursio-launch.exe`, `current`, `Read me first.txt` and the folder `VERSION\` with `cursio.exe`, `LICENSE-APACHE`, `LICENSE-MIT`, `NOTICES.md` and `THIRD-PARTY-LICENSES.txt`: the layout that `src/win_install.rs` keeps in `%LOCALAPPDATA%\Programs\Cursio` |
| `cursio-VERSION-windows-x64.zip.sha256` | `HEX  NAME`, the line that `sha256sum -c` reads and that `read_sum` of the updater takes |
| `stage\` | The tree that was zipped, which `cursio.iss` makes the installer from |

Without `-ReleaseRepo` (or `CURSIO_RELEASE_REPO` in the environment) the program never asks GitHub for a newer build, as with `bundle.sh`.

### Making the zip on the Windows test PC

A release maintainer makes the zip of a commit REV on the Windows test PC like this (the steps are done by hand or by a script of the maintainer's own, which is not in this repository):

1. Make a worktree of REV under `C:\cp\w\` on the PC, so that the tree is clean and the build is stamped with REV.
2. Run `package.ps1` in that worktree as one job (the PC runs one heavy job at a time), with the release repository given.
3. Pull the zip and its `.sha256` from `C:\cp\out\VERSION\` to a folder outside the repository.
4. Upload the two files to the DRAFT release by hand (for example `gh release upload TAG FILE... --repo OWNER/NAME`), after looking at the checksum, and publish the release once the Mac files are on it too.

Nothing in `.github/workflows` makes or uploads a Windows file. `release.yml` is the Mac release and has no Windows step, and the `windows` job of `windows.yml` stays dormant until `CI_WINDOWS_RUNS_ON` names a machine, and then only builds and checks. `src/win_image_tests/workflows.rs` holds both.

### The installer

`cursio.iss` is the script of an Inno Setup installer for one person. It installs into `%LOCALAPPDATA%\Programs\Cursio`, asks for no administrator, adds an entry to the Start menu (it and the start after the setup run `cursio-launch.exe`; the entry carries `AppUserModelID`, the id that the window gives itself in `src/os_identity.rs`, so that the taskbar shows one Cursio and not two), adds `Open in Cursio` to the menu of a folder and to the menu of the background of a folder that is open in Explorer (`HKCU\Software\Classes\Directory\shell\Cursio` and `HKCU\Software\Classes\Directory\Background\shell\Cursio`: the command is `cursio-launch.exe` and the folder as its one word, which `cursio PATH` takes), and (if it is left ticked) the folder to the person's PATH, keeps what was current as `previous`, and has an uninstaller that takes the entry, the two keys and the folder on the PATH away. The verb opens the folder in a window that is already open (`cursio open`); with no window open it does nothing yet, since starting the window for a folder is only done on a Mac (`start_cursio` in `src/control/open.rs`). The zip makes no shortcut and no key, and its read-me says so. It is made from the stage folder, with Inno Setup 6.3 or newer:

```
ISCC.exe /DVersion=0.1.0-alpha.2 /DSource=C:\cp\out\0.1.0-alpha.2\stage /DOutput=C:\cp\out\0.1.0-alpha.2 release\windows\cursio.iss
```

That writes `cursio-VERSION-windows-x64-setup.exe`, unsigned. It has not been built: the computer it was written on has no `ISCC.exe`. Tests hold its names to `src/win_install.rs` and to `package.ps1` (`src/win_image_tests/installer.rs`), and nothing more can be said of it until it is compiled and run.

### The launcher and the console

`cursio.exe` is the window and every verb (`cursio doctor`, `cursio.cmd --kill-server`, the hooks that agents call), so it is a console program, and a verb prints to the console it is run in. Started apart from any terminal (a double-click, the shortcut), Windows makes a console for such a program, or for the launcher that runs it in place, and a console window would stand beside Cursio for as long as it ran: closing that one ends the app, and the log has no line for it. Three things prevent it, and none of them changes a verb:

- **The window lets go of its console when it is alone in it.** First thing at its start (`src/os_console.rs`), `GetConsoleProcessList` says how many programs share the console. One means that Windows made it for this program, and `FreeConsole` lets it go. More means that a shell is in it (a PowerShell that stays, a `cmd` window), and it is left as it is: the terminal stays the terminal. After `FreeConsole` the standard handles that pointed into the console are stale, and a child that is given the program's own input and output would not start ("the handle is invalid", error 6; `println!` does not panic, it ignores that error). So the handles that were a console's are set to none, as a program of the window subsystem has them, and a handle that was a file or a pipe is kept.
- **The launcher gives the window to the stub, and runs a verb in place.** Given words it runs the program in place, as it always did: the output is in the terminal and the exit code comes back (the program shares the console of the launcher, two programs, so it keeps it). Given none it looks for `cursio-launch.exe` beside it, says in words with 9009 when it is not there, and otherwise runs `start "" cursio-launch.exe` and ends at once with 0. It used to run `start "" /min` of the program, so that the console that `start` makes for the program opened minimised, and the window spent its first `ShowWindow` on a window that cannot be seen (`src/os_console.rs`) so as not to open minimised too. Both are gone. In the sample below that console was a minimised window of the program's own for 130 ms, the stub's start showed none, and with nothing of ours starting the window minimised, a window that a person started minimised opens minimised, as they asked.
- **A double-click starts `cursio-launch.exe`, which is of the window subsystem.** It is the second program of the package (`release/windows/cursio_launch.rs`, a second `[[bin]]` of `Cargo.toml`, with `default-run` keeping `cargo run` on the app), so Windows makes no console for it at all. It stands where `cursio.cmd` stands, reads the file `current`, starts `VERSION\cursio.exe` from the folder beside it with the words it was given and `CREATE_NO_WINDOW` (the console that Windows still makes for the program has no window of its own to be seen, and the program lets it go), and ends at once without waiting. It shares no code with the app: it is small, and it has to start whatever is wrong with the app. What goes wrong (no `current`, no such build) it says in a message box, in the words of `cursio.cmd`, and ends with 9009. The zip says to double-click it (`Read me first.txt`), and the shortcut of the installer and its start after the setup run it, with no `runminimized`: there is no console to keep in the taskbar. A verb never goes through it: `cursio.cmd` stays for a terminal, and runs the program in place.

What stays, for a person who double-clicks `cursio.cmd` itself, is the console that Windows makes for a batch file: the launcher's own, there for a moment and gone when the launcher ends. That is why the zip and the installer name the stub and not the launcher.

Tried on a Windows 11 PC whose default terminal is Windows Terminal, in a throwaway home, one Cursio at a time, from a zip unpacked the way the installer lays it out. A sampler asked Windows every 10 ms, from the call that starts the program to 600 ms after it, for visible windows of class `ConsoleWindowClass` or `CASCADIA_HOSTING_WINDOW_CLASS` that were not there before. It counts them and reads no title. A window that Windows Terminal opens for a console belongs to `WindowsTerminal` and not to the program that asked for it, so every new one counts, whoever owns it. Something else on that PC opens a pair of terminal windows about every 17 seconds, so each start waited for such a pair to come and go and began in the quiet after it, and the "nothing" starts (the same sample with nothing started) saw none. Three starts of each, and four of nothing:

| started as | starts that showed a console window | first one seen | stood, at least |
|---|---|---|---|
| nothing | 0 of 4 | | |
| `cursio.cmd` with no words, by `Start-Process` (what a double-click on it does) | 3 of 3 | 410 to 510 ms | 90 to 190 ms |
| `cursio.cmd` with no words, typed into a console that stays (`cmd.exe /c`, no console of its own) | 3 of 3 | 160 to 190 ms | 130 ms |
| `cursio.exe` by `Start-Process` (what Explorer does with the program) | 3 of 3 | 290 to 430 ms | 170 to 280 ms |
| `cursio-launch.exe` by `Start-Process` (what a double-click on it and the shortcut do) | 0 of 3 | | |

The times are from the start of the sample, and a window that was still there when the 600 ms ended is counted as standing until then, so the last column is a floor. In the typed row the window was a `ConsoleWindowClass` of the program itself, minimised: what `start "" /min` makes. In every start the window of the app came up, not minimised, and `CloseMainWindow()` left `ended as it should` as the last line of `window.log`. Only the stub showed nothing.


### The launcher and the console

`cursio.exe` is the window and every verb (`cursio doctor`, `cursio.cmd --kill-server`, the hooks that agents call), so it is a console program, and a verb prints to the console it is run in. Started apart from any terminal (a double-click, the shortcut), Windows makes a console for such a program, or for the launcher that runs it in place, and a console window would stand beside Cursio for as long as it ran: closing that one ends the app, and the log has no line for it. Two things prevent it, and neither changes a verb:

- **The window lets go of its console when it is alone in it.** First thing at its start (`src/os_console.rs`), `GetConsoleProcessList` says how many programs share the console. One means that Windows made it for this program, and `FreeConsole` lets it go. More means that a shell is in it (a PowerShell that stays, a `cmd` window), and it is left as it is: the terminal stays the terminal. After `FreeConsole` the standard handles that pointed into the console are stale, and a child that is given the program's own input and output would not start ("the handle is invalid", error 6; `println!` does not panic, it ignores that error). So the handles that were a console's are set to none, as a program of the window subsystem has them, and a handle that was a file or a pipe is kept.
- **The launcher starts the window apart.** Given words it runs the program in place, as it always did: the output is in the terminal and the exit code comes back. Given none it runs `start "" /min` of the program and ends at once with 0. A program run in place shares the console of the launcher (two programs, so it keeps it); a program that `start` starts has a console of its own with itself alone in it, which it lets go of. The `/min` is there so that this console opens minimised and is not on the screen while the program starts and lets it go (seen: a minimised console window for 0.05 s with it; Windows Terminal showed the console of a start without it for under 0.1 s, so the gain is for a PC with the classic console host, which was not tried). It reaches the window too, because the first window that a program shows takes the show command of its start-up information, and the window opened minimised. So the window spends that first call on a window that cannot be seen (`src/os_console.rs`) and opens as it asks.

What stays is the console that Windows makes for a batch file that is double-clicked: the launcher's own, there for a moment and gone when the launcher ends. The shortcut of the installer is `runminimized`, which keeps even that in the taskbar. A program of the window subsystem that starts `cursio.exe` would remove it; that is the next step and is not built.

Tried on a Windows 11 PC whose default terminal is Windows Terminal, in a throwaway home, one Cursio at a time, from a zip unpacked the way the installer lays it out. A sampler asked Windows every 10 ms, from the call that starts the program to 600 ms after it, for visible windows of class `ConsoleWindowClass` or `CASCADIA_HOSTING_WINDOW_CLASS` that were not there before. It counts them and reads no title. A window that Windows Terminal opens for a console belongs to `WindowsTerminal` and not to the program that asked for it, so every new one counts, whoever owns it. Something else on that PC opens a pair of terminal windows about every 17 seconds, so each start waited for such a pair to come and go and began in the quiet after it, and the "nothing" starts (the same sample with nothing started) saw none. Three starts of each, and four of nothing:

| started as | starts that showed a console window | first one seen | stood, at least |
|---|---|---|---|
| nothing | 0 of 4 | | |
| `cursio.cmd` with no words, by `Start-Process` (what a double-click on it does) | 3 of 3 | 410 to 510 ms | 90 to 190 ms |
| `cursio.cmd` with no words, typed into a console that stays (`cmd.exe /c`, no console of its own) | 3 of 3 | 160 to 190 ms | 130 ms |
| `cursio.exe` by `Start-Process` (what Explorer does with the program) | 3 of 3 | 290 to 430 ms | 170 to 280 ms |
| `cursio-launch.exe` by `Start-Process` (what a double-click on it and the shortcut do) | 0 of 3 | | |

The times are from the start of the sample, and a window that was still there when the 600 ms ended is counted as standing until then, so the last column is a floor. In the typed row the window was a `ConsoleWindowClass` of the program itself, minimised: what `start "" /min` makes. In every start the window of the app came up, not minimised, and `CloseMainWindow()` left `ended as it should` as the last line of `window.log`. Only the stub showed nothing.

Then, with the launcher starting the stub as the list above says, the sample was taken again of a build of that commit, from the zip that `package.ps1` makes, unpacked the same way, with three starts of each and two of nothing (which saw none): `cursio.cmd` with no words typed into a console that stays showed 0 of 3 (it was 3 of 3), and `cursio-launch.exe` 0 of 3. `cursio.cmd` by `Start-Process` showed 3 of 3 as before, one window each, first seen 280 to 400 ms after the call and standing at least 170 to 280 ms: the launcher's own console, which is what a double-click on the batch file cannot avoid. In every start the window of the app came up not minimised, and one start that asked for a minimised window (`Start-Process` with a minimised window style) came up minimised, as it asked. The sampler asked 60 times in each of the 28 samples, and the widest gap between two asks was 26 ms (12 ms or less in all but three).


### The launcher and the console

`cursio.exe` is the window and every verb (`cursio doctor`, `cursio.cmd --kill-server`, the hooks that agents call), so it is a console program, and a verb prints to the console it is run in. Started apart from any terminal (a double-click, the shortcut), Windows makes a console for such a program, or for the launcher that runs it in place, and a console window would stand beside Cursio for as long as it ran: closing that one ends the app, and the log has no line for it. Two things prevent it, and neither changes a verb:

- **The window lets go of its console when it is alone in it.** First thing at its start (`src/os_console.rs`), `GetConsoleProcessList` says how many programs share the console. One means that Windows made it for this program, and `FreeConsole` lets it go. More means that a shell is in it (a PowerShell that stays, a `cmd` window), and it is left as it is: the terminal stays the terminal. After `FreeConsole` the standard handles that pointed into the console are stale, and a child that is given the program's own input and output would not start ("the handle is invalid", error 6; `println!` does not panic, it ignores that error). So the handles that were a console's are set to none, as a program of the window subsystem has them, and a handle that was a file or a pipe is kept.
- **The launcher starts the window apart.** Given words it runs the program in place, as it always did: the output is in the terminal and the exit code comes back. Given none it runs `start "" /min` of the program and ends at once with 0. A program run in place shares the console of the launcher (two programs, so it keeps it); a program that `start` starts has a console of its own with itself alone in it, which it lets go of. The `/min` is there so that this console opens minimised and is not on the screen while the program starts and lets it go (seen: a minimised console window for 0.05 s with it; Windows Terminal showed the console of a start without it for under 0.1 s, so the gain is for a PC with the classic console host, which was not tried). It reaches the window too, because the first window that a program shows takes the show command of its start-up information, and the window opened minimised. So the window spends that first call on a window that cannot be seen (`src/os_console.rs`) and opens as it asks.

What stays is the console that Windows makes for a batch file that is double-clicked: the launcher's own, there for a moment and gone when the launcher ends. The shortcut of the installer is `runminimized`, which keeps even that in the taskbar. A program of the window subsystem that starts `cursio.exe` would remove it; that is the next step and is not built.

Tried on a Windows 11 PC whose default terminal is Windows Terminal, one start at a time in a throwaway home, counting the console windows that were not there before, 5 seconds after the start (something else on that PC opened a pair of terminal windows every 17 seconds, so each start waited for a pair to go and began in the quiet after it): the launcher started as a double-click does, 0; `cursio.exe` started by `Start-Process` as Explorer does, 0; `cursio.exe` typed into a PowerShell that stays, 1 (that terminal's own). In the first two the window was not minimised and `CloseMainWindow()` left `ended as it should` as the last line of `window.log`. The launcher of the version before, with the same program, left 1.

Then, with the launcher starting the stub as the list above says, the sample was taken again of a build of that commit, from the zip that `package.ps1` makes, unpacked the same way, with three starts of each and two of nothing (which saw none): `cursio.cmd` with no words typed into a console that stays showed 0 of 3 (it was 3 of 3), and `cursio-launch.exe` 0 of 3. `cursio.cmd` by `Start-Process` showed 3 of 3 as before, one window each, first seen 280 to 400 ms after the call and standing at least 170 to 280 ms: the launcher's own console, which is what a double-click on the batch file cannot avoid. In every start the window of the app came up not minimised, and one start that asked for a minimised window (`Start-Process` with a minimised window style) came up minimised, as it asked. The sampler asked 60 times in each of the 28 samples, and the widest gap between two asks was 26 ms (12 ms or less in all but three).

## What a clean PC needs

What Cursio asks of a Windows that has nothing else on it, and how each fact is known (checked on a Windows laptop where it could be).

### Windows

Windows 10 version 1809 (build 17763) or later, 64-bit: a pane runs its shell on a pseudo-console (ConPTY), which that version brought. `cursio doctor` says so on a Windows that lacks it, and `cursio.iss` has `MinVersion=10.0.17763`. No administrator is needed to install or to run.

### Git for Windows (a hard need)

Worktrees and Changes ask git for everything they show, and nothing of them works without it. Cursio looks for `git.exe` when it starts: on the PATH first, then in the folders of the setup of Git for Windows that stay off the PATH when it was set up for "Git Bash only" (`%ProgramFiles%\Git\cmd`, `%ProgramFiles(x86)%\Git\cmd`, `%LOCALAPPDATA%\Programs\Git\cmd`). Where there is none it says so in `window.log` and, when a terminal started Cursio (a PowerShell that stays, a `cmd` window), in that terminal too. A start by double-click, from the Start menu or by the shortcut has no console of its own (see "The launcher and the console" above), so there the log is the only place:

```
Git for Windows was not found, and Worktrees and Changes need it: get it at https://git-scm.com/download/win, then start Cursio again
```

`cursio doctor` has the same words on its `git` line, as something to put right, and the sentence of a failed worktree gives the place too. The address is written out and not made a link, since a terminal and a log have none to press. `src/win_git.rs` and its tests hold this. A message box in the window's own place would show the words to a person who started Cursio by double-click: it is the next step and is not built. That the words reach the log of a PC without Git, and the terminal of one that a terminal started, is for a person at a PC to look at.

### The C runtime: nothing to install

`.cargo/config.toml` links it into the program (`[target.x86_64-pc-windows-msvc]`, `rustflags = ["-C", "target-feature=+crt-static"]`), so a PC without the Visual C++ Redistributable starts it. Measured with `dumpbin /dependents` of the MSVC toolchain on a Windows laptop:

| What was built | The libraries it imports |
| --- | --- |
| a hello world, without the flag | `api-ms-win-core-synch-l1-2-0.dll`, `KERNEL32.dll`, `ntdll.dll`, `VCRUNTIME140.dll`, `api-ms-win-crt-string-l1-1-0.dll`, `api-ms-win-crt-runtime-l1-1-0.dll`, `api-ms-win-crt-math-l1-1-0.dll`, `api-ms-win-crt-stdio-l1-1-0.dll`, `api-ms-win-crt-locale-l1-1-0.dll`, `api-ms-win-crt-heap-l1-1-0.dll` |
| a hello world, with the flag from the config file alone | `api-ms-win-core-synch-l1-2-0.dll`, `KERNEL32.dll`, `ntdll.dll` |
| `cursio.exe`, made by `package.ps1` | 29 libraries of Windows itself (`KERNEL32.dll`, `user32.dll`, `d3d11.dll`, `dxgi.dll`, `dwrite.dll`, `icuuc.dll` and the rest) and none of the C runtime |

`package.ps1` makes the same check of every zip and stops at a library of the runtime. A `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` in the environment replaces the list of the config file whole, so the script sets its own, with this flag in it.

### WebView2: not needed, not read

No pane of Cursio uses WebView2 now, so nothing is to be installed for it and nothing reads the registry for it: no source file names its key, the program's file has neither the word `WebView2` nor the key's name (looked for as ASCII and as UTF-16), and its imports have no `WebView2Loader.dll`. The Browser pane is not on Windows yet (`cursio browser` is in the list of `cursio doctor`). For the day a pane uses it, Microsoft documents the key by which a runtime is known to be there: the value `pv` (a string, the version) of

```
HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}
```

on a 64-bit Windows (`HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\EdgeUpdate\Clients\{...}` on a 32-bit one), and the same under `HKEY_CURRENT_USER\Software\Microsoft\EdgeUpdate\Clients\{...}` for a runtime that was set up for one person. No key, or a `pv` that is empty or `0.0.0.0`, means there is none (Microsoft Learn, "Distribute your app and the WebView2 Runtime", "Detect if a WebView2 Runtime is already installed"). `reg query` on a Windows laptop found the machine-wide key with a `pv` of `157.0.4341.42` and no key for one person, so the name is the one the page gives.

## The loop with the PC

**Written, not run.** It is put together from what is on the PC (`C:\cp\tools`, `C:\cp\cursio.git`), from [../../docs/scripts.md](../../docs/scripts.md)
and from `rr.sh`. Nothing of it was run by the one who wrote it (fix181), but `bash -n` on `rr.sh` and one dry run of it (`rr.sh -n`, which starts nothing), so the
first person to run it for real mends this text. The suite of e2e scripts itself is not on the PC; [scripts.md](scripts.md) says what is needed to choose from it.

The window's scripted checks run on a Mac. The PC says what only Windows can: does the app start, do the keys and the
shell panes work, what is drawn. One round, from the Mac, for the branch `BRANCH`:

1. **Bundle.** In the worktree of the branch: `git bundle create /tmp/cursio-pc.bundle BASE..BRANCH`, where BASE is a commit the PC has already,
   then `git bundle verify /tmp/cursio-pc.bundle`.
2. **Send** it over ssh: `scp /tmp/cursio-pc.bundle USER@PC:C:/cp/in/` (the folder is made once: `ssh USER@PC "mkdir C:\cp\in"`). Git on the PC
   fetches and pushes nothing over a network (`GIT_ALLOW_PROTOCOL=file`), so a file is the way in. (`C:\cp\tools\gup.cmd` and `grp.cmd` are
   `git upload-pack` and `git receive-pack` of `C:\cp\cursio.git`: the way a branch is taken to the PC and back.)
3. **Take it in** on the PC: `ssh USER@PC "git -C C:\cp\cursio.git fetch C:\cp\in\cursio-pc.bundle BRANCH:BRANCH"`, then a worktree of it:
   `ssh USER@PC "git -C C:\cp\cursio.git worktree add C:\cp\w\NAME BRANCH"`.
4. **Build** the offscreen shape (the scripts run on it) in a target folder of its own, with the compiler's environment of `C:\cp\msvc` that
   `C:\cp\tools\wincheck.py` uses (`pcsup.msvc_env`), as a job: a file `C:\cp\jobs\X.cmd` that `C:\cp\tools\job.cmd X` runs, its output going to
   `C:\cp\logs\X.log` and its exit code to `C:\cp\logs\X.exit`. Start it, go away, read the two files. The body of the job, in one line:

   ```bat
   python -B -c "import os, subprocess, sys; sys.path.insert(0, r'C:\cp\tools'); import pcsup; e = dict(os.environ, CARGO_NET_OFFLINE='true', CARGO_TARGET_DIR=r'C:\cp\t\NAME-offscreen'); pcsup.msvc_env(e); sys.exit(subprocess.run(['cargo', 'build', '--locked', '--release', '--features', 'offscreen'], cwd=r'C:\cp\w\NAME', env=e).returncode)"
   ```

   A cold build of the app takes about a quarter of an hour on this PC; the next ones, less.
5. **Run** the scripts of the list ([scripts.md](scripts.md)) with the runner, in Git Bash, from the worktree: `RR_ROOT=C:/cp/rr bash release/windows/rr.sh
   -b C:/cp/t/NAME-offscreen/release/cursio.exe -o C:/cp/out/NAME path/to/a.sh path/to/b.sh`. Put `RR_ROOT` under `C:/cp` (it is where the
   throwaway homes go; without it they go to Git Bash's `/tmp`). `rr.sh -n ...` says what it would do and starts nothing. Each script gets a home
   of its own made for it, a PATH with stand-in agents first and no real agent, and none of the person's variables: the head of `rr.sh` says how.
6. **Pull back**: `scp -r USER@PC:C:/cp/out/NAME ./pc-out/`. `summary.tsv` has the exit code, the seconds, the number of pictures and texts and the
   processes left for each script; the pictures and texts are where the script left them, under the script's name.
7. **Look.** The texts are compared with what the Mac's run says of the same script; a person looks at the pictures (a script that checks a colour
   reads the PNG itself, one that checks behaviour reads `describe`; the rest is for the eye).

### What a script has to leave alone to run on the PC

From reading `docs/scripts.md` and `src/os_shell.rs`, not from the scripts themselves ([scripts.md](scripts.md) is where those are listed):

- **A path in a file of steps.** `dump /tmp/s.txt` and `render /tmp/s.png` name a place for the app, and the app is a Windows program: Git Bash's
  `/tmp` is not its `/tmp`. MSYS turns a path into a Windows one in an argument or a variable, never in the text of a file. A script writes
  `dump $S/s.txt`, where `$S` is the folder that `rr.sh` makes for it (given as `C:/...`, which Git Bash and the app both read).
- **What a script types into a pane.** `type ls -la` goes to the shell of the pane, which on Windows is PowerShell 7, Windows PowerShell or `cmd`
  (the first the PATH has: `os_shell::default_shell`), never `sh`, and `SHELL=/bin/sh` is not read there. A command that all of them read
  (`echo hello`) works; `printf`, `cat`, `grep` and the like do not, unless the script puts programs of those names on the PATH.
- **Stand-in agents.** A stand-in is a file named after the agent in the one folder that is on the PATH. On Windows the app finds `NAME.cmd`
  through PATHEXT, not a file with no extension: `rr.sh` makes both.
- **A signal, a mode, a link, a socket by its path, a process tool** (`kill -9`, `chmod`, `ln -s`, `pgrep`, `lsof`) are a Unix's. A script that needs
  one cannot run here as it is; `scan_scripts.py` finds the lines.
