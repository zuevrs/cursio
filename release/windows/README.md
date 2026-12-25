# The Windows guard

Cursio runs on Windows in a rough first form: there is a first, unsigned build for 64-bit Windows 11 (the zip that "The Windows image"
below makes), and [../../docs/WINDOWS.md](../../docs/WINDOWS.md#what-does-not-work-yet) says how to start it and lists what does not work yet. The Windows work (the `os_*` modules, the native window) was done in many changes at once,
and a guard keeps them from undoing each other and keeps new code from making it worse. This folder is the guard's tools and the
Windows image's files (the zip, the installer's script, the scenes and the proofs). The rules for people who write code are in
[../../docs/WINDOWS.md](../../docs/WINDOWS.md).

| File | What it is |
| --- | --- |
| `check.sh` | Runs `cargo check` for `x86_64-pc-windows-msvc` (with `WIN_TARGET`, for the Arm64 target too) from a Mac or Linux machine in one of four shapes and prints ONE line, `SHAPE ERRORS FILES` |
| `ratchet.sh` | Compares the numbers of `check.sh` with `.github/windows-errors.txt`: fails when one grows, says `lower the file to N` when one shrinks. The third number is the tests ignored on Windows (counted in `src`), and the test code itself is held at 0 errors |
| `mark_unix_tests.py` | Puts `#[cfg(unix)]` on the tests and helpers that need a Unix, or `#[cfg_attr(windows, ignore = "WHY")]` on the ones a run named with a reason; one attribute line, never a changed body; dry run unless `--do`; stdlib only |
| `test_mark_unix_tests.py` | 21 cases of the tool above on made-up Rust text: `python release/windows/test_mark_unix_tests.py` |
| `scripts.md` | The e2e scripts on the PC: what in a script is POSIX shell or the Mac's and why, and the list of the fifteen that were to be read (empty until the scripts are on the PC) |
| `scan_scripts.py` | Reads shell scripts and says for each what a Windows PC will not do as it is (text only, nothing is run; stdlib only): `python release/windows/scan_scripts.py a.sh b.sh` |
| `test_scan_scripts.py` | 12 cases of the tool above on made-up scripts: `python release/windows/test_scan_scripts.py` |
| `rr.sh` | Runs scripts of the e2e suite on the PC from Git Bash, each in a throwaway home with stand-in agents and none of the person's variables, and copies the pictures and texts back (written, not run; see "The loop with the PC") |
| `rc-stub.sh` | A stand-in resource compiler, so that the window shapes can be checked on a Mac (see below) |
| `test_check_ratchet.sh` | 81 cases that try the three scripts above on made-up text and a stand-in `cargo`; run by hand, `bash release/windows/test_check_ratchet.sh` |
| `GATE.md` | How the Windows check runs in CI and by hand, how its numbers are lowered, and what each repository variable of the Windows CI does |
| `setup_pc.ps1` | Makes the small Windows 11 PC ready; [../../docs/WINDOWS_PC.md](../../docs/WINDOWS_PC.md) says how |
| `package.ps1` | Makes the unsigned zip of Cursio for Windows: `cursio-VERSION-windows-x64.zip` and its `.sha256` (see "The Windows image" below) |
| `cursio.cmd` | The launcher in the zip, for a terminal: it runs the build that the file `current` names, in place when it is given words, and by starting `cursio-launch.exe` when it is given none, as "The launcher and the console" says. `win_install::launcher_text` writes the same text, and a test holds the two together |
| `cursio_launch.rs` | The second program of the package, `cursio-launch.exe`, which a double-click starts: a program of the window subsystem that starts the build that `current` names and ends, so that Windows shows no console of ours (see "The launcher and the console"). It is built by `Cargo.toml`, put in the zip by `package.ps1` and installed by `cursio.iss` |
| `Read me first.txt` | The short text in the zip: the SmartScreen steps, how to start, what Cursio needs |
| `cursio.iss` | The Inno Setup script of the installer (one person, no administrator), made from the tree that `package.ps1` leaves in `stage\`: the Start entry with the id of the window, `Open in Cursio` in the folder menu of Explorer, and the address `cursio://` |
| `SETUP.md` | What the setup program would write on a PC, as one table read from `cursio.iss`: the folder, the Start entry, the two Explorer verbs, the address `cursio://`, the PATH, the uninstaller and the one program that it starts first. Nothing in it was seen: the script has never been compiled or run |
| `make_setup.ps1` | Makes the unsigned setup program from the `stage\` that `package.ps1` leaves, where `ISCC.exe` is: `powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\make_setup.ps1`. Optional: `package.ps1` never calls it and the zip needs no compiler. It checks the stage against `cursio.iss`, the zip and the build first, ends with code 3 where there is no compiler (installing and fetching nothing), calls a file `GENUINE` only when it carries the text of an Inno Setup program, and never runs what it makes. A stand-in for the compiler is `SIMULATED`, which the tests of the script use |
| `check_install.ps1` | For a computer that may be changed: writes down the files of the folders to keep, of the install and the keys that `cursio.iss` writes, and says what differs between two such notes. It only reads, and writes the one file it is given: `... check_install.ps1 -Snapshot FILE -Keep A,B -Install FOLDER` and `-Compare BEFORE,AFTER` |
| `verify_lifecycle.ps1` | For a disposable Windows only (a virtual machine with a snapshot, a standard account, no Cursio on it): runs the silent setup program, the same one again, a later one over it and the uninstaller, starts the window and a terminal after each, and checks that what it planted that is not Cursio's (the files of a person in the install folder, a folder-menu verb and a key of other programs, two `Run` values, a `Path` with empty pieces) is as it was: `... verify_lifecycle.ps1 -Setup FILE -Newer FILE -ThisPcIsDisposable`. It refuses without that switch, as an administrator and where Cursio is, and takes away only what it planted. Never run, and not parsed by PowerShell on any computer: `SETUP_TEST.md`, section 3a |
| `SETUP_TEST.md` | The steps to make the setup program for real and to try it on a computer that may be changed: the passes (wizard and silent, a profile with a space and Cyrillic letters, Git, an update over an earlier build, a folder that is called Cursio, the uninstaller) and a table to fill in. None of it has been done |
| `cursio.ico` | The icon of the product in the sizes that Windows asks for (16, 24, 32, 48, 64, 128 and 256 pixels, each one a PNG). `build.rs` puts it into `cursio.exe` and into `cursio-launch.exe`, so the caption of the window, the taskbar, Alt+Tab and the file in Explorer show it |
| `make_ico.ps1` | Makes `cursio.ico` from `icon/AppIcon.icns` (the sizes that were drawn at their own size are taken as they are; 24 and 48 are made from the next size up): `powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\make_ico.ps1`. It is run when the icon changes, and nothing in the build runs it |
| `resource.rs` | What is built into each of the two programs, written as one script of resources by `build.rs` from the fields of `Cargo.toml` and tried by the tests on any system: the icon, the version block that the Details of the file show (`FileDescription`, `ProductName`, `CompanyName`, `FileVersion`, `ProductVersion`, `LegalCopyright`, `OriginalFilename`) and, for a program that has none of GPUI's, the manifest. A test reads each built program for what is in it |
| `cursio.manifest` | The manifest of the app: the settings of GPUI's own (per-monitor DPI awareness, Windows 10, the common controls, `SegmentHeap`) and `longPathAware`. GPUI links its manifest into `cursio.exe` and the linker refuses a second (CVT1100), so `package.ps1` merges this file into the copy that goes into the tree with `mt.exe` of the Windows SDK and reads the manifest back; `cursio-launch.exe` and a build with no window get it from `build.rs`. `longPathAware` takes effect on a PC whose `LongPathsEnabled` is 1 |

The workflow is `.github/workflows/windows.yml`. The tables of places that build and are still wrong are in `src/win_rules/tests.rs` (its module is `src/win_rules.rs`).

## The four shapes

| Shape | Cargo flags | What it checks | In the ratchet |
| --- | --- | --- | --- |
| `headless` | `--no-default-features` | The session server that runs on a computer with no window | yes |
| `window` | `--no-default-features --features gui` | The app: the window and everything under it, but the Luau engine | yes |
| `tests` | `--no-default-features --tests` | The test code, which is built for Windows too: held at 0 errors since fix181 (the third number of the file counts ignored tests, not errors) | yes |
| `offscreen` | `--no-default-features --features offscreen` | The app with the scripted harness and PNG output, but the Luau engine | no: by hand |

The two shapes with a window leave the Luau engine out, because its C++ build cannot find the standard headers of Windows on a Mac or a Linux machine; a Windows machine with the MSVC tools reads it with the default features, in the job `windows` of `.github/workflows/windows.yml`.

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
   or a proc macro, so the host's own tools are not touched). Take the archive `rust-std-1.99.1-x86_64-pc-windows-msvc.tar.xz`
   from Rust's own distribution (`static.rust-lang.org/dist`; check its sha256, `4fe09430ded40b8b3092b49f0a651178eb1f8154ef4d1f1a73f2a3595b2d956f`
   for 1.99.1), unpack it, and link the folder:

   ```sh
   tar -xf rust-std-1.99.1-x86_64-pc-windows-msvc.tar.xz
   mkdir -p FOLDER/lib/rustlib
   ln -s "$PWD/rust-std-1.99.1-x86_64-pc-windows-msvc/rust-std-x86_64-pc-windows-msvc/lib/rustlib/x86_64-pc-windows-msvc" \
         FOLDER/lib/rustlib/x86_64-pc-windows-msvc
   ```

2. Without it, the toolchain's own: `rustup target add x86_64-pc-windows-msvc` once.

The CI job installs the target with rustup. A machine that refuses `rustup target add` uses the first way.

## The other Windows target: Arm64

`aarch64-pc-windows-msvc` is the target of a PC with an Arm chip, the second Windows target that `deny.toml` names. Nothing of ours is built for it yet. The check MEASURES how far the code is from a native Arm64 build and holds nothing:

```sh
WIN_TARGET=aarch64-pc-windows-msvc WIN_SYSROOT=FOLDER CARGO_TARGET_DIR=/an/absolute/folder release/windows/check.sh window
```

- The library is the same kind of archive as above, `rust-std-1.99.1-aarch64-pc-windows-msvc.tar.xz` from `static.rust-lang.org/dist` (check its sha256 against the `.sha256` file that stands beside it), unpacked and linked as `lib/rustlib/aarch64-pc-windows-msvc`; one `WIN_SYSROOT` folder can hold the library of both targets. The script names the target when the folder lacks it. `RC_aarch64_pc_windows_msvc` is set to the same `rc-stub.sh`: `embed_resource` reads the variable named by the target.
- The text goes to `CARGO_TARGET_DIR/windows-check-aarch64-pc-windows-msvc/` and its last line says `target=aarch64-pc-windows-msvc`. The files are named by the shape alone, so the other target never shares the folder that `ratchet.sh` reads for the x64 numbers.
- The CI job runs `headless` and `window` for it after the x64 shapes, tells the number on the page of the job (`Arm64 (aarch64-pc-windows-msvc), not held: window N F`) and keeps the text as the artifact `windows-check-output-arm64`. No step of it stops the job, and `ratchet.sh` does not read it. When the number is known and worth holding, a numbers file of its own can be held with `WIN_ERRORS_FILE` and the same `WIN_TARGET`: `ratchet.sh` asks `check.sh out-dir` and so finds the Arm64 folder.
- A number of 0 does not make an Arm64 build. It still stops at the link, and two things of the Windows image are for x64 only: `.cargo/config.toml` links the C runtime in for `[target.x86_64-pc-windows-msvc]` alone, and `System::this()` of `src/update_check/download.rs` knows only `windows` on `x86_64`, so an Arm64 build would not look for an update.

## What the check does not see

- What fails only at link time or at run time. `cargo check` stops after type checking.
- Code that is under `cfg(not(windows))` or `cfg(unix)`. That code is skipped, and that is the point of the Windows work.
- The Luau engine and the code that runs plugins of Luau: the window shapes are built without the feature `luau` (the sentence under the table of the shapes says why).
- What builds and is wrong on Windows without a word: a `/`, a read of `HOME`, a child with no console. That is
  `src/win_rules/tests.rs` for the thirteen kinds it counts, and the list in `docs/WINDOWS.md` for the rest.
- A dependency that has no Windows version or needs a Windows host to build. Apart from the two above, this base had none.
- `cargo deny`: the licences and sources of the Windows targets are checked by `cargo deny`, whose `deny.toml` now lists both
  Windows targets. Advisories need the network and are the Dependencies job's.

## The Windows image

`package.ps1`, `cursio.cmd`, `cursio_launch.rs`, `Read me first.txt` and `cursio.iss` make what a person downloads to run Cursio on a PC. Nothing in them is signed, and no workflow runs them: a release maintainer builds them by hand on the Windows test PC.

### What `package.ps1` makes

```
powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\package.ps1 [-OutDir C:\cp\out] [-ReleaseRepo OWNER/NAME] [-Python PATH] (-LinuxPrograms FOLDER | -NoLinuxPrograms)
```

It wants a tree with no change that was not committed (`-AllowDirty` stamps the build `COMMIT+7 digits` instead), Rust, git and Python 3 for the draft renderer and `THIRD-PARTY-LICENSES.txt` (`-Python`; `-NoThirdParty` makes a zip that is no release). Every build uses `kit-styles` with verified sources for the draft renderer. It builds with `cargo build --locked --release --features native-browser` (the feature that lets the system's web view stand in the window, as the next part says; `CURSIO_NATIVE_BROWSER=0` in the environment leaves it out, as it does for `bundle.sh`) under the one set of flags of a release (the C runtime linked in, cargo's folder written as `/cargo`), stamps the build with the commit in `CURSIO_BUILD` (the program says it back with `cursio --build`, and the script refuses one that says another), reads the imports of the program and of the stub `cursio-launch.exe` (the same command builds both) with `dumpbin` when it is there and stops at a library of the C runtime, or at a stub that is not of the window subsystem, and writes under `OutDir\VERSION\`:

| File | What it is |
| --- | --- |
| `cursio-VERSION-windows-x64.zip` | `cursio.cmd`, `cursio-launch.exe`, `current`, `Read me first.txt` and the folder `VERSION\` with `cursio.exe`, `LICENSE`, `NOTICES.md`, `THIRD-PARTY-LICENSES.txt` and the folder `remote\` with `cursio-linux-x86_64` and `cursio-linux-aarch64`: the layout that `src/win_install.rs` keeps in `%LOCALAPPDATA%\Programs\Cursio` |
| `cursio-VERSION-windows-x64.zip.sha256` | `HEX  NAME`, the line that `sha256sum -c` reads and that `read_sum` of the updater takes |
| `stage\` | The tree that was zipped, which `cursio.iss` makes the installer from |

When rebuilding the same version, the script verifies a temporary zip before replacing the previous one. If it cannot replace the checksum, it restores the previous zip. Run `release\windows\test_package_zip.ps1` in Windows PowerShell to check file locks and retry with temporary files.

Without `-ReleaseRepo` (or `CURSIO_RELEASE_REPO` in the environment) the program never asks GitHub for a newer build, as with `bundle.sh`.

The two programs for Linux computers, `cursio-linux-x86_64` and `cursio-linux-aarch64` (what `Install Cursio` in Settings, Computers puts on a Linux server), are not built by the script: the Mac release builds them from the same commit (`bundle.sh`, for musl, so that they need nothing of the system), and `-LinuxPrograms FOLDER` names the folder that holds the two (in the app that `bundle.sh` makes they are in `Cursio.app/Contents/Resources/remote`). Before cargo starts, the script reads each one: an ELF file of 64 bits for the CPU of its name, with no interpreter (so that it asks the system for no loader), that says it is this version; that it is of another build of the version is shown and not refused. It then shows the size and the sha-256 of each, and puts them in `VERSION\remote\`, a folder where `helper_dirs` of `src/remote.rs` looks, which the installer and the update from the window take with the rest of the folder of the build. A zip is not made without them: with neither `-LinuxPrograms` nor `-NoLinuxPrograms` (the way to say on purpose that they are left out, as `CURSIO_LINUX=0` does for `bundle.sh`) the script stops before it builds anything. The scripts that call it must give one of the two.

### Making the zip on the Windows test PC

A release maintainer makes the zip of a commit REV on the Windows test PC like this (the steps are done by hand or by a script of the maintainer's own, which is not in this repository):

1. Make a worktree of REV under `C:\cp\w\` on the PC, so that the tree is clean and the build is stamped with REV.
2. Run `package.ps1` in that worktree as one job (the PC runs one heavy job at a time), with the release repository given and with `-LinuxPrograms` naming the folder that holds the two programs for Linux computers that the Mac release made of the same REV (or `-NoLinuxPrograms`, to leave them out on purpose).
3. Pull the zip and its `.sha256` from `C:\cp\out\VERSION\` to a folder outside the repository.
4. Upload the two files to the DRAFT release by hand (for example `gh release upload TAG FILE... --repo OWNER/NAME`), after looking at the checksum, and publish the release once the Mac files are on it too.

Nothing in `.github/workflows` makes or uploads a Windows file. `release.yml` is the Mac release and has no Windows step, and the `windows` job of `windows.yml` stays dormant until `CI_WINDOWS_RUNS_ON` names a machine, and then only builds and checks. `src/win_image_tests/workflows.rs` holds both.

### The installer

`cursio.iss` is the script of an Inno Setup installer for one person. It installs into `%LOCALAPPDATA%\Programs\Cursio`, asks for no administrator, adds an entry to the Start menu (it and the start after the setup run `cursio-launch.exe`; the entry carries `AppUserModelID`, the id that the window gives itself in `src/os_identity.rs`, so that the taskbar shows one Cursio and not two), adds `Open in Cursio` to the menu of a folder and to the menu of the background of a folder that is open in Explorer (`HKCU\Software\Classes\Directory\shell\Cursio` and `HKCU\Software\Classes\Directory\Background\shell\Cursio`: the command is `cursio-launch.exe` and the folder as its one word, which `cursio PATH` takes), registers the address `cursio://` for this person (`HKCU\Software\Classes\cursio`: the command is `cursio-launch.exe` and the whole link as its one word, which `cursio ADDRESS` takes), and (if it is left ticked) the folder to the person's PATH, keeps what was current as `previous`, and has an uninstaller that first ends the session server (an entry of `[UninstallRun]` runs `cursio.cmd --kill-server` of the folder, hidden and waited for, before any file is taken away: the server and the programs of the panes run from files of the folder, and Windows does not delete a program while it runs; with no server the word ends at once and the removal goes on) and then takes the entry, the three keys and the folder on the PATH away. [SETUP.md](SETUP.md) lists everything it writes, in one table (row 14 is that start). The verb opens the folder in a window that is already open (`cursio open`); with no window open it starts one through `cursio-launch.exe` when this copy of `cursio.exe` is an installed one (the launcher and `current` stand in the folder above the folder of its build, as they do in the folder of the setup and in the unpacked zip), waits up to 25 seconds for the window to answer, and then opens the folder in it (`way_to_start` and `run_launcher` in `src/control/open.rs`); a copy that is run from a folder of the source says that it is not an installed one and cannot start a window. A test runs that start for real on a PC (`src/control/open/start_tests.rs`, Windows only): it lays out an install in a folder of its own as `src/win_install.rs` keeps it, with a link to the test program as `<build>\cursio.exe` and a stand-in of a few lines of Rust as `cursio-launch.exe` (it writes down the words that it was started with), and asks `start_cursio` from that `cursio.exe`. What it showed: the stand-in of that install is started, apart from the program that started it, and is given no word (the folder is not the launcher's to be given: `cursio-launch.exe` starts `cursio.exe` with the words that it has, and `cursio.exe FOLDER` is a verb that finds no window and would start the launcher again; the folder goes to the window over its door once the window is up); a `cursio.exe` that stands in no install (the build of the source, an install with no `current`, one with no launcher) starts nothing and says `no Cursio window is open, and this copy of cursio (...) is not an installed one, so it cannot start one: start Cursio from the Start menu, then run this again`; a launcher that is no program is named, and what Windows says of it follows the colon (`cannot start ...: ...`). The command of the folder menu, run by Windows with the stand-in in the place of the launcher, hands it one word that ends in a dot (`C:\Users\anna\My Project\.`, and `D:\\.` for a drive), and `cursio.exe` works the dot out. The real window and the real `cursio-launch.exe` were not started by it. The zip makes no shortcut and no key, and its read-me says so. It is made from the stage folder, with Inno Setup 6.3 or newer:

```
ISCC.exe /DVersion=0.1.0-alpha.2 /DSource=C:\cp\out\0.1.0-alpha.2\stage /DOutput=C:\cp\out\0.1.0-alpha.2 release\windows\cursio.iss
```

That writes `cursio-VERSION-windows-x64-setup.exe`, unsigned. It has not been built: there is no `ISCC.exe` on the Windows test PC. Inno Setup 6.7.4 (`innosetup-6.7.4.exe`, 10,604,576 bytes) was fetched there: its sha-256, `a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c`, is the one that GitHub lists for that asset of the release `is-6_7_4`, and its Authenticode signature is valid (publisher Pyrsys B.V.). But that file is itself a setup program, which writes an entry into the registry of whoever runs it, so it was not run, and nothing on the PC unpacks it otherwise (7-Zip reads it as a plain program, and `innounp` and `innoextract` are not there). `innoextract` on a Mac or a Linux machine unpacks it: the `app` folder that it makes goes into a folder of the PC (`C:\cp\inno\`), and the `ISCC.exe` in it compiles the script. The setup that comes out is not run on the test PC either, because it changes the PATH, the Start menu and the menu of Explorer of the person who runs it. Tests hold its names to `src/win_install.rs` and to `package.ps1` (`src/win_image_tests/installer.rs`), and nothing more can be said of it until it is compiled and run.

`make_setup.ps1` is that command with its checks, for a computer that has the compiler, and the zip does not wait for it: `package.ps1` does not know it, and without `ISCC.exe` the script says so and ends with code 3. Its tests (`src/win_image_tests/setup_build_tests.rs`) run it against a stand-in for the compiler, and call that run simulated: it shows what the script does with the stage, the zip, the build and the files that come out, and nothing of Inno Setup or of a setup program. [SETUP_TEST.md](SETUP_TEST.md) is what a person does on a computer that may be changed to make the setup program for real and to try it (`check_install.ps1` writes down what must not change and what did), and its table is empty.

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
| `cursio.exe`, made by `package.ps1` (with the feature `native-browser`, as the part on WebView2 below says) | 37 names in its import table, which are 31 libraries of Windows itself when a name that stands twice in another case is counted once (`KERNEL32.dll`, `user32.dll`, `d3d11.dll`, `dxgi.dll`, `dwrite.dll`, `dcomp.dll`, `uiautomationcore.dll`, `icuuc.dll` and the rest), none of the C runtime and no `WebView2Loader.dll`; the build without the feature imported 29 |

`package.ps1` makes the same check of every zip and stops at a library of the runtime. A `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` in the environment replaces the list of the config file whole, so the script sets its own, with this flag in it.

### WebView2: used when the PC has it, the pictures when not, nothing installed

The Browser's own pages (the ones a person opens, with their logins kept between runs) are drawn on Windows by WebView2, the web view that Windows has of its own, as a Mac draws them with its own, where the PC has the WebView2 runtime. Windows 11 has it with the system, most Windows 10 PCs have it and a few have none (Microsoft Learn, "Evergreen vs. fixed version of the WebView2 Runtime"): there the Browser shows the pictures that the agent's browser draws, as it always did, and Cursio installs nothing for WebView2. It starts no installer and carries none, since the runtime is a program of Microsoft's that is set up apart from Cursio, for every person of the PC or for one; the loader that finds it is linked into the program as a static library, so no `WebView2Loader.dll` stands beside it. The program of the zip has the page in it: `package.ps1` builds with `cargo build --locked --release --features native-browser`, and `CURSIO_NATIVE_BROWSER=0` in the environment leaves the feature out, as it does for `bundle.sh` on a Mac (the program then has the pictures only). The feature has the window drawn in layers (GPUI Fast), so that the page can stand between the panes and the menus, and takes in the crates `webview2-com` (the binding), `webview2-com-sys` (the declarations of its calls, and the loader) and `webview2-com-macros` (the macros that make its callbacks). `Cargo.toml` takes them in for Windows and for that feature alone: a Mac, a headless server and a Windows build without the feature have none of them, and only the files of the Windows page of the Browser (`src/browser/native/windows*`) may name WebView2 or its key. Those files decide whether the page is on (one constant, `SHOWN`), and [../../docs/WINDOWS.md](../../docs/WINDOWS.md) says under "What does not work yet" what a person has seen of it. The pictures of the agent's browser stay: `cursio browser` drives a Chromium-based browser that the PC already has (Chrome, Edge, Brave, Chromium or Vivaldi, found in the program folders, on the PATH, and in the `App Paths` of `chrome.exe` and `msedge.exe`, which it only reads) over two pipe handles, and the pane shows the pictures that the host sends of its page whenever it is the agent's page that the pane shows. The page finds out whether the PC has the runtime by reading, and only reading, the key by which Microsoft documents that a runtime is there: the value `pv` (a string, the version) of

```
HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}
```

on a 64-bit Windows (`HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\EdgeUpdate\Clients\{...}` on a 32-bit one), and the same under `HKEY_CURRENT_USER\Software\Microsoft\EdgeUpdate\Clients\{...}` for a runtime that was set up for one person. No key, or a `pv` that is empty or `0.0.0.0`, means there is none (Microsoft Learn, "Distribute your app and the WebView2 Runtime", "Detect if a WebView2 Runtime is already installed"), and so does a version whose folder does not hold the program that the pages start (a key outlives a folder that was taken away). `reg query` on a Windows laptop found the machine-wide key with a `pv` of `158.0.4370.33` and no key for one person, so the name is the one the page reads.

## The loop with the PC

**Written, not run.** It is put together from what is on the PC (`C:\cp\tools`, `C:\cp\cursio.git`), from [../../docs/scripts.md](../../docs/scripts.md)
and from `rr.sh`. Nothing of it was run by the one who wrote it (fix181), but `bash -n` on `rr.sh` and one dry run of it (`rr.sh -n`, which starts nothing), so the
first person to run it for real mends this text. The suite of e2e scripts itself is not on the PC; [scripts.md](scripts.md) says what is needed to choose from it.

**The way in is ssh, and a firewall rule decides on which networks it is open.** `setup_pc.ps1` makes the rule `OpenSSH-Server-In-TCP` (port 22, inbound) for Private and Domain networks and not for Public ones (`-Profile Private,Domain`); a rule of that name that is there already, which Windows makes itself when it adds the OpenSSH capability, is left as it is, and the output of the script says which networks it is open on (`(Get-NetFirewallRule -Name OpenSSH-Server-In-TCP).Profile` says it at any time). A PC that is on a network that Windows calls Public does not answer ssh from a rule that is for Private and Domain ones: `ssh` times out although `sshd` runs. On the PC, `Get-NetConnectionProfile` lists each network with its `NetworkCategory`, and `Set-NetConnectionProfile -InterfaceAlias NAME -NetworkCategory Private` makes the one named `NAME` (its `InterfaceAlias` in that list) a Private one; without `-InterfaceAlias` the same command would change every network of the PC. [../../docs/WINDOWS_PC.md](../../docs/WINDOWS_PC.md) has it with the other things that fail.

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
