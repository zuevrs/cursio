# Cursio on Windows: what to know when you write the code

Cursio began on a Mac and most of its code was written for Unix. It runs on Windows now, as a first build that is not signed, and the part of `README.md` called On Windows says what does not work yet. This page is for whoever adds or mends code: what is right for Windows, what the compiler tells you, and what it cannot. The [reference](REFERENCE.md) says how the code is put together.

The Windows work adds a family of small modules named `os_*` (paths, files, shells, programs, ptys, processes, sockets): each has a Unix side that does what the code does today and a Windows side. The rules below name them. Where one is not in the tree yet, the rule still stands, and the old code that breaks it is in the three numbers and in the tables of `src/win_rules/tests.rs`.

## Ask the compiler from your Mac

You need no Windows machine to know whether the code compiles for Windows. `release/windows/check.sh` runs `cargo check` for `x86_64-pc-windows-msvc` and counts the errors:

```text
CARGO_TARGET_DIR=/a/folder/of/your/own release/windows/check.sh headless
headless 404 68
```

The line says the shape, the number of errors and the number of files they are in. It needs the Windows standard library: either `rustup target add x86_64-pc-windows-msvc`, or `WIN_SYSROOT` naming a folder that has `lib/rustlib/x86_64-pc-windows-msvc` (the script says which it found). `CARGO_TARGET_DIR` is yours and never the repository's `target/`: a Windows folder there spoils the cache that your Mac build shares. The text of cargo goes to `windows-SHAPE.txt` in `$CARGO_TARGET_DIR/windows-check/`, and `WIN_OUT` puts it elsewhere. `release/windows/README.md` says why the window shape needs its two stand-ins and what each shape measured, on which commit.

There are three shapes, and three numbers, in the order of `.github/windows-errors.txt`:

| Number | The shape | What it is |
| --- | --- | --- |
| `headless` | `--no-default-features` | The program with no window: the session server and every `cursio` verb. This is what runs on other computers, so it is the first to make clean. |
| `window` | the default features | The program with its window. It adds the window's own code and its toolkit on Windows. Two stand-ins that only a check needs are in `release/windows/rc-stub.sh`; `check.sh offscreen` is the same shape for the scripted window and is run by hand. |
| `tests` | `--no-default-features --tests` | The test code of the headless shape: what `cargo test --no-default-features` has to compile on Windows. It compiles with no error there, and that is held at 0. The third number is not its errors: it is the tests that are ignored on Windows, below. |

The first two numbers count lines of the form `file:line:col: error`. One wrong import can make many of them, and mending one cause can take many away, so the number tells you the direction and not the work that is left.

The third number counts the tests that Windows ignores, each with its reason in words: the lines of `src` that say `ignore = "WHY"` (`rg -c 'ignore = "' src`, summed). A test that needs a Unix is not counted, it is `#[cfg(unix)]`. A test that fails on Windows for a cause that is the program's own or the test's (a path, a separator, a rename, a folder read as a file) is mended; where it cannot be mended now it gets `#[cfg_attr(windows, ignore = "WHY")]` with the cause told in a few words, and that is what the number counts. `src/win_rules/tests.rs` pins that the count is not above the number and that every reason is words.

## The numbers only go down

`.github/windows-errors.txt` is one line, the most each shape may have today. `release/windows/ratchet.sh` reads what `check.sh` wrote and compares:

- a number that grew is a red job: mend the new error (or the new ignored test), never raise the file;
- a number that fell is told with `lower the file to N`: lower it in the same commit, so the gain is held;
- a check that failed with no counted error (a build script, a dependency) is a failure of its own and is never read as 0;
- an error in the test code is a red job whatever the third number says: it is held at 0.

The file ends at `0 0 0`, and from then on any error for Windows is a red job and no test is ignored there. CI runs this on every push (`.github/workflows/windows.yml`). `release/windows/GATE.md` says how to run it by hand and how its numbers are lowered, and which repository variables change what the CI job does.

## The rules for new code

1. **Unix-only calls stand behind a gate.** `libc`, `std::os::unix`, signals, `fork`, `setsid`, file modes such as `0o600`, and file descriptors are for `#[cfg(unix)]` items or for the modules named `os_*`, which have a Unix side and a Windows side. They do not stand in the middle of code that both systems run.
2. **Paths are built with `Path::join`.** Not `format!("{}/{}", dir, name)`, and a `Path` is compared as a `Path`, not as the text it turns into: the separator is `\` on Windows, there is a drive letter, and the case does not matter. A `/` stays right where the text is not a path of this computer: a URL, what git prints, the paths on a far Linux computer.
3. **The home folder.** Windows has `USERPROFILE`, and `HOME` only under Git Bash. Ask the one function that knows (`os_paths` has it), never `env::var("HOME")`. A `~/` is for a shell that knows it; `~` is not a Windows word.
4. **The temp folder** is `std::env::temp_dir()`, never a literal `/tmp`.
5. **Programs are found by `PATH` and `PATHEXT`.** `PATH` is split at `;` on Windows, and a program is the name with each suffix of `PATHEXT` tried (`.exe`, `.cmd`), not a file with an execute bit. `npx` is `npx.cmd` there.
6. **A child has no console window.** The window of Cursio has no console of its own: a double-click runs `cursio-launch.exe`, which is of the window subsystem and starts `cursio.exe` with `CREATE_NO_WINDOW`, and `cursio.exe` lets go of the console that Windows still made for it (`os_console`). So a child that it starts opens a visible console unless it is started with the flag `CREATE_NO_WINDOW`. Start children through the one function that does it (`os_exec` has it); a bare `Command::new(` in new code is a fault.
7. **A socket goes through `os_socket`**, whose `Listener` and `Stream` are a Unix socket on Unix and the Windows twin on Windows. Not `UnixListener` or `UnixStream` in the code that both systems run.
8. **A test that needs a Unix gets `#[cfg(unix)]`**: a pty, a shell script, a mode bit, a socket path, a signal, a file name that Windows forbids. A test that is wrong on Windows for another cause is mended, or gets `#[cfg_attr(windows, ignore = "WHY")]` with the cause in words; the third number counts those and only goes down.
9. **The shell is not `$SHELL`.** Windows has none: it is `pwsh`, then `powershell`, then `cmd`. And a quoting helper for `sh` is not right for PowerShell: `'a b'` is, but `'\''` is not. What is typed into a pane is spelt by `os_shell::typed_form()` (a name quoted, a folder entered, two commands joined), and `&&` is not a word of Windows PowerShell 5.1.
10. **The file of the window is a console program, and the launcher is not.** `cursio.exe` is one file for the window and for every verb, so a hook or a verb that prints has its console, and `current_exe()` is the program to hand to agents and hooks. The one file of ours with no console is `cursio-launch.exe`, which only starts the build that the file `current` names: it is what a double-click runs, and it is never the program that others call.

## What the compiler cannot see

Rules 2 to 6 and 9 and 10 are about code that compiles and is wrong. These classes were counted by a regular expression on 2026-10-31, as places to look at, not as faults: some of them are right (a `/` in a URL).

| Class | Why it is wrong on Windows |
| --- | --- |
| A `/` as the separator of a path in a string operation | a Windows path has `\` and `C:`; a URL, git's output and a far Linux path keep `/` |
| A path built with `format!("{}/{}")` | gives `C:\Users\x/sub`, which Win32 calls take and every string comparison fails on |
| A path turned into text and compared | the case and the separator differ |
| A Unix absolute path written out | it does not exist |
| `~/` expanded by hand | `~` is not a Windows shell word |
| A read of `HOME` | rule 3 |
| A literal `/tmp` | rule 4 |
| A walk of `PATH` | rule 5 |
| `Command::new(` | rule 6; `npx` is `npx.cmd` |
| `current_exe()` | rule 10 |
| `$SHELL` | rule 9 |
| A quoting helper made for `sh` | rule 9 |

Ten kinds are held by `src/win_rules/tests.rs` (`src/win_rules.rs` says how it reads a file): the reads of `HOME`, the `Command::new(` calls, the literal `/tmp`, a name with a `/` given to `join(`, the last name of a path cut at a `/` alone, the reads of `SHELL`, a list joined with a colon, `fs::rename(`, the Mac's key marks (Command, Option, Shift, Control) written in a string and the words of the Mac's file manager and bin (Finder, Reveal, Trash) written in a string, each with its count for each file and its reason. Only code that a Windows build would run is counted: a test file, a test module and an item gated with `cfg(unix)`, `cfg(not(windows))` or `cfg(target_os = "macos")` are not read, and neither are comments and characters, and neither are strings except for the last two kinds, whose place is a string: the keys of a command are asked of the key map (`keymap::live::keys_or`, `tip_keys`, and `chord_or` for a key that is no command of the table), which says the Mac's marks on a Mac and the window's own keys on a PC, and the lines that name the file manager go through `os_words::file_words`, which says Explorer on Windows; the other words that only a Mac has (the Option key as a word, the Dock, "this Mac") go through `os_words::system_words`, and a line of the menu of a pane that a PC cannot use is left out there (`Workspace::pane_facts`), since its reason is a tip that waits for a pointer at rest. The tables only shrink: a new site fails the test and names the file and the line. A count that fell passes and says `lower the row of FILE from M to N` on stderr; lower it in the same commit. The others are not held yet; a person who touches such a line looks at it.

What does not run only a real Windows machine can say. [WINDOWS_PC.md](WINDOWS_PC.md) is how the one small Windows 11 PC is made ready, by `release/windows/setup_pc.ps1`, which was written from memory and has not been run yet.

## What `cursio doctor` says of the shells and of the Recycle Bin

One line each, in the words of `src/doctor/windows.rs` (a test holds these three lines to the doctor's, so that the two say the same; change them together):

- **shells with marks**: PowerShell 7, Windows PowerShell, cmd, Git Bash and WSL (where its shell is bash) are started with marks on their prompts, which command blocks need: nothing is written to a file of yours, and cmd cannot say where a command starts or ends
- **shells without marks**: any other shell (zsh or fish in WSL, nu, xonsh; a bash named without its folder, or the bash.exe in the folder of Windows, which is WSL's; the launcher of a distribution such as ubuntu.exe) is started as it is, and its pane has no command blocks unless the shell marks its own prompts
- **recycle bin**: taking a custom look away puts its file in the Recycle Bin, from where it can be put back; on a drive that has none, the system asks before it deletes the file for good
