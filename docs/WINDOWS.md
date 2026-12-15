# Cursio on Windows: what to know when you write the code

This page is for whoever adds or mends code for Windows. Cursio runs on Windows 11 now, as a first build that is not signed, and the part below, [What does not work yet](#what-does-not-work-yet), lists what is missing. A change should keep it building. The [reference](REFERENCE.md) says how the code is put together.

You need no Windows machine to know whether the code compiles for Windows.

## What does not work yet

There is a first build for 64-bit Windows 11. It is unsigned and it is a rough first look: what does not work yet is listed below. The runs that [release/windows/README.md](../release/windows/README.md) writes down were on Windows 11, and none is written down on another Windows. The program asks for Windows 10 version 1809 or newer, the first with the pseudo-console that a pane runs its shell on, and `cursio doctor` says so when that is missing. No run on Windows 10 is written down, so 1809 is the lowest version the code allows and not a promise that it works there. A release has a Windows build only when `cursio-<version>-windows-x64.zip` is on its page (the Windows files are put there by hand, after the Mac ones).

1. Take the zip from the [Releases page](https://github.com/zuevrs/cursio/releases) and check it against its `.sha256` file: in PowerShell, `(Get-FileHash .\cursio-<version>-windows-x64.zip).Hash` is the number that the file holds. Unpack it.
2. Double-click `cursio-launch.exe` (in a terminal, `cursio.cmd` starts it too). The first time, Windows stops it with "Windows protected your PC" (SmartScreen), because the build is not signed: click **More info**, then **Run anyway**. It asks once for each build.
3. Install [Git for Windows](https://git-scm.com/download/win) if you have not: Worktrees and Changes need it, and Cursio says so, with this address, when it starts without it. A Thread of Claude Code or Codex needs [Node.js](https://nodejs.org) too, because it starts the adapter with `node` (so does a Thread of pi where you pick pi's adapter): when one of them is offered and `node` is not found, the first screen says so, with this address. Nothing else has to be installed to start Cursio (no Visual C++ redistributable, and no WebView2 to install: the pages that you open yourself in the Browser use the WebView2 that Windows has when the PC has it, they are the pictures of the agent's browser when it has not, and Cursio installs nothing for it). The coding agents are not in the app, as on a Mac.

Cursio keeps its logs in `%LOCALAPPDATA%\cursio\logs`: `window.log` (when the window started, ended or panicked) and `server.log`, and for a crash one file, `crash-<date>-<time>-<number>.txt`, with the version and the first words of the panic and never a path of yours. Nothing is sent anywhere. `cursio doctor` says where they are and what is missing; [release/windows/README.md](../release/windows/README.md) says how the zip is made, what a clean PC needs and what was measured.

A Stop that you press ends the commands that the turn started, and a closed pane ends the programs under it. A command that an agent runs for itself ends with Cursio, however Cursio ends. This was tried on one PC with omp, pi, OpenCode and Claude Code, where the command was gone within a second, and otherwise only with stand-in programs. No person has seen it in a real window.

What does not work on Windows yet:

- Pictures of the window from a PC have been looked at by the person who builds Cursio, and nobody has worked in it for a day on a PC. The caption buttons, dragging, the Windows keys (Ctrl-C and Ctrl-V in a pane), the font of a pane, the taskbar and the picture at 125, 150 and 200 percent are written and tested without a screen, not seen.
- `cursio screen`, `cursio rail` and `cursio --voice` are not there. The shared server of Codex (the relay that the adapter of Codex starts, and joining a Thread that it holds) goes to the socket that Codex keeps in `%CODEX_HOME%\app-server-control` (in `%USERPROFILE%\.codex` when the variable is not set): it was tried with stand-in programs for `codex` and has not been tried against a real Codex on Windows with a window open. A shell other than PowerShell, cmd, Git Bash and bash in WSL gets no command blocks, and a picture sent through shared memory is refused.
- An update does not turn the session server into the new build with the panes running, as it does on a Mac: a program cannot be put over a running one there. A window of a new build that finds the server of the old one says so in Settings, Updates, and its button ends all panes and the server; Cursio opened again starts a server of the new build (`docs/INSTALL.md`, section 7).
- The browser of the agents (`cursio browser`, and the browser tools of `cursio mcp`) runs in the Chrome, Edge, Brave, Chromium or Vivaldi that the PC has, with no window of its own unless you ask (`--headed`). It was run on one PC with Edge and with Chrome, from the command line and through MCP: a page opened and read, a picture of it, tabs, and a browser that ended when its host was ended by force. The Browser pane that shows the page in the window has not been seen by a person (it is written and tested without a screen), and `--headed` was not tried.
- The pages that you open yourself in the Browser (drawn by WebView2, where the PC has its runtime) are written and tested without a screen, and what a person has seen of them in a real window is not written here yet. The program shows them only where one constant says so (`SHOWN` in `src/browser/native/windows/mod.rs`) and shows the pictures otherwise. What only a person at the PC can see is the wheel and hover, the page's own cursor, typing with an input method (the Russian layout), a drag of files, a link or text into the page, a screen reader, and every scale but 125 percent; Windows 10 and a PC with no runtime were not tried.
- On the one PC that was tried, with the agents installed by npm and a model behind a router of ours, a Thread of omp, pi, OpenCode and Claude Code answered and stopped, and Codex's Thread started and stopped with a made-up model. The cards of Claude Code, Codex, Gemini CLI, Grok Build, OpenCode, pi and dsh offer their `npm` line there (the cards of Grok, pi and dsh say nothing of Windows, and their only line is shown as it is), Cursor Agent's card names its page and no line, since no line for it is known to work on Windows, Droid's card names its installer and no line, since its words quote Factory's own `irm` line for PowerShell and a tab of a PC is not known to be PowerShell's, Hermes Agent's card names its installer and no line, since the script of its line refuses Windows, Antigravity's card names its installer and no line, since the one line it has is for a Unix shell, and Devin's card names its installer and no line, since both of its lines are for a Unix shell. Cursor Agent, Droid, Grok, dsh, Antigravity and Devin are not set up there, and of Gemini CLI the card knows its `npm` line and nothing else for a PC. The line that an agent's hooks run, the line that starts an agent in a pane, and the `npx.cmd` that npm makes are written for Windows and tested with stand-in programs, not with the agents. The files that tell the state of pi and OpenCode send it through standard output on Windows, where on a Mac they write to the terminal itself. Run under node on a pane's console, with a stand-in for the agent that gives them the events that it gives, the words of pi's file and of the part of OpenCode's that runs in its screen came through the console to the reader of the pane and made the agent's state, at work and then done; OpenCode's other file, the plugin that its server reads, was not run. Yet on that PC, with the real agents, the two showed no state. Nothing between those files and the state was found to stop the words, so what is left to look at is the real agent: whether it loads the file, whether the program that runs the file has the pane's console as its standard output, and whether its screen lets the words through.
- Antigravity's `--mode auto` asks more of the program on Windows than elsewhere: it needs v1.4.4 or newer there and v1.3.5 or newer on macOS and Linux, and it runs commands in the terminal sandbox. Cursio's card for it reads a start line that names `auto`, and no line that Cursio makes names it. This is from the CLI commands page of its docs: no program of it was run on a PC.
- Devin CLI has a build for Windows: the list of Agent Client Protocol programs gives it a zip for each of the two processors, with the program at `bin\devin.exe`, started as `devin.exe acp`. Cursio looks for `devin.exe` on your PATH as it looks for any agent; no PC has run it, and its sandbox (`--sandbox`, which its mode `autonomous` asks for) is not there on Windows, where its page says to use WSL 2.
- No `cursio` is put on your PATH: run `cursio.cmd`, or add its folder to your PATH. The installer for one person, `release/windows/cursio.iss`, is written and has not been built, and it is optional: the zip is the way to get Cursio on a PC and needs nothing else. `release/windows/make_setup.ps1` makes the installer on a computer that has Inno Setup, and what the installer puts on a PC, how it updates a build that is there and what its uninstaller takes away have not been tried on any PC; `release/windows/SETUP_TEST.md` lists the steps for a computer that may be changed.
- Updates: when a newer build is out, a card says so. **Update** on it downloads the zip, checks it against the release's checksum and opens it in a folder beside the one that runs; **Restart to update** then opens the new build and closes the window. Cursio restarts by itself only through the step **Install updates** of **Update automatically** in Settings, Updates, which is on by default and waits until the window cannot be seen, nothing is running or waiting for you, and you have been away for a few minutes. This is written and tested against a stand-in release on the same computer, and has not been tried on a real release. The page of the releases has to be open to Cursio for the card to come, and the steps by hand are in [docs/INSTALL.md](INSTALL.md#7-update).
- Reveal, Open and Open in Editor are written for Windows and are not seen on a PC by a person. Tests that run them on a PC are written (`src/files/windows_run_tests.rs`: the real Explorer, and a stand-in for Notepad that is given a program, a script or a shortcut and never runs it; `src/editor/windows_run_tests.rs`: a stand-in for VS Code's `code.cmd`) and have not been run: the build that holds them did not finish on the PC that was to run them. Reveal shows the file selected in Explorer, which is started with `/select,` and the path in quotes. A small program that asked Explorer in the same way on one PC got its own window, with the folder's name in its title, for a file in a folder with a space, an ampersand and a Russian letter, and for a folder with a comma and no space, shown or opened; without the quotes that folder came as the Desktop (a file in it) or Documents (the folder itself). Explorer does not read a path of more than 259 characters, so Reveal, and Open of a file that does not run, are given the last folder above such a file that Explorer does read: the file is not selected, and it is not opened. Open gives a file that does not run to the app that Windows has for it, and shows a program, a script or a shortcut as text in Notepad; Open in Editor starts Cursor, Zed or VS Code, found on your PATH. Neither was run on a PC. What nobody has seen is the file selected in its row in Explorer (the title of its window names the folder and not the row), the app that Windows has for a `.txt`, the real Notepad and the real editors, and a path on another disk or on a share: the PC had one disk.
- Windows lets an administrator, or an account with Developer Mode on, make a symbolic link, and nobody else. Where Cursio links an agent's skills folder to its library it makes a junction without that right, which needs none, and copies the folder where a junction cannot be made either. Where a person pastes a symbolic link into the Files pane, or undoes a change to a link that git tracks, an account without the right gets a junction for a link to a folder and a copy of the file for a link to a file (an undo copies only a file that lies inside the project), and the line that says what was done says which, with what lets an account make links. A link that leads nowhere, out of the project (for an undo) or to a share is not made up: it is told in the words of the right that is missing. The tests of these places ran on a PC with Developer Mode off: the junctions and the copies were run, and the tests that make a real symbolic link were skipped.
- PowerShell, cmd, Git Bash and bash in WSL mark their prompts, but cmd cannot say where a command starts or ends. The marks of Git Bash and of WSL are written and tested without those shells, not seen.
- Taking a custom look away puts its file in the Recycle Bin, and was run against the Recycle Bin of a PC by a test. The test made a file in a folder of its own, put it in the bin through the call that taking a look away makes, found it there by the list that Windows' own shell gives of the bin, put it back with the shell's own restore and found the same bytes; a file that is not there, and a file that another program holds open, were told in words, put nothing in the bin and stayed as they were. A drive that has no Recycle Bin was not tried (the PC had one disk, and no stick or share), and nobody has looked at the window of the bin after it.
- **Remove Cursio from this PC** in Settings, About (under More) starts the uninstaller that Setup left, or has a second run of the program move the unpacked folder to the Recycle Bin once the window has ended (see Removing, below): written and tested with stand-in programs, not seen on a PC.
- On GitHub only the check that the code compiles for Windows runs (on every push to `main`, on every pull request and once a week); the Windows job that runs the program waits for a machine. The tests that need Unix are left out on Windows, and `.github/windows-errors.txt` counts the tests that are ignored there, each with its reason.

## Removing

The zip has no uninstaller: `release/windows/cursio.iss`, the setup program that would have one, has not been built, and its uninstaller has not been run on any PC. The zip stays as it is whether or not the setup program is ever made. `cursio.cmd uninstall`, run in the folder, does steps 1 to 3 below for you: it takes Cursio out of your agents, takes out `cursio-completions.ps1`, switches Open at login off and ends the session server, then lists what stays with the size of each folder and the line that takes it away. It asks once, `--dry-run` says what it would do and changes nothing, and `--yes` does not ask. It does not delete the folder of the program, your settings, what Cursio keeps or your projects: step 4 and the last paragraph are still by hand. It is written for Windows and tested with stand-in programs, and its run on a PC has not been seen; a PC is cleaned by hand, in this order, until a person has seen it run. `Read me first.txt` in the zip has the same list in fewer words, without the step for your agents.

The window does the same with no terminal. In Settings, About, under More, **Remove Cursio** runs these steps, ticks each and says what stays: the folder that holds Cursio's data, with its whole path and a button that shows it in Explorer (your projects are not in it). It ends with one button, and the line over the button says which of two things the button does before you press it. A copy that Setup put in `%LOCALAPPDATA%\Programs\Cursio` has the uninstaller that Setup left beside its builds, `unins000.exe`: the button quits Cursio, ends its panes and starts that uninstaller, which asks once more and takes away what Setup put there. A copy that was unpacked from the zip has none: the button quits Cursio and starts a second run of the same program, which waits for the first to end and then moves the folder of the program to the Recycle Bin (no script is written for it, it says nothing, and if it cannot move the folder the folder stays where it was). A folder that holds anything beside what Cursio puts in it, such as a zip that was unpacked into Downloads, is never moved: the button shows it in Explorer instead. A window that keeps its data in a folder of its own refuses.

1. **Switch off Open Cursio at login** (Settings, General), if you turned it on. The switch writes one value, `Cursio`, into your own `Run` key (`HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`) and nothing else writes it. It holds the path of `cursio-launch.exe`, so with the folder gone Windows would ask for a program that is not there every time you sign in. If the folder is gone already, take the value away in PowerShell: `Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Cursio`. If you turned the entry off in Windows' Settings or in Task Manager, a note of that is kept as a value of the same name under `Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run`, and it goes the same way.
2. **Take Cursio out of your agents**, if you let it set them up: Settings, Agents, **Take Cursio out of it** on an agent, or `cursio.cmd hooks uninstall` in the folder for all of them, and `cursio.cmd mcp uninstall` takes Cursio's tools off the agents' lists. These are the verbs of the Mac. It is written for Windows and tested with stand-in programs, and its run on a PC has not been seen.
3. **End its programs and the session server**: quit with **Quit and end all panes** (Alt+Shift+Q), or, when no window is open and something of it still runs, run `cursio.cmd --kill-server` in the folder. A folder cannot be deleted while a program of it runs.
4. **Delete the folder**, and take it off your PATH if you put it there: the line of PowerShell that does it is in the read-me.

What stays comes last. Your settings and plugins are in `%APPDATA%\cursio` (the settings file is `config.toml`, and `cursio-completions.ps1` is beside it if you ran `cursio.cmd completions install powershell`: `cursio.cmd completions uninstall powershell` takes that file out, and the line of your PowerShell profile that loads it is yours, since Cursio never writes the profile). What Cursio keeps (its logs, `state.json` and the updates it downloaded) is in `%LOCALAPPDATA%\cursio`. Delete the two folders when nothing above needs them any more. The rest of what a removal leaves is what [INSTALL.md, section 8](INSTALL.md#8-remove) lists for a Mac: the copies of agents' files that end in `.cursio-backup`, and the checkpoints and Worktrees in your projects. That list was written and tested on a Mac, and none of it was checked on a PC.

## Ask the compiler from your Mac

`release/windows/check.sh` runs `cargo check` for `x86_64-pc-windows-msvc` and counts the errors:

```text
CARGO_TARGET_DIR=/a/folder/of/your/own release/windows/check.sh headless
headless 404 68
```

The line says the shape, the number of errors and the number of files they are in. Those numbers are an example: `.github/windows-errors.txt` holds `0 0` and then the number of ignored tests (the third number, below), so a clean tree says 0 and 0 for the first two shapes. It needs the Windows standard library: either `rustup target add x86_64-pc-windows-msvc`, or `WIN_SYSROOT` naming a folder that has `lib/rustlib/x86_64-pc-windows-msvc` (the script says which it found). `CARGO_TARGET_DIR` is yours and never the repository's `target/`: a Windows folder there spoils the cache that your Mac build shares. The text of cargo goes to `windows-SHAPE.txt` in `$CARGO_TARGET_DIR/windows-check/`, and `WIN_OUT` puts it elsewhere. `release/windows/README.md` says why the window shape needs its two stand-ins and what each shape measured, on which commit.

There are three shapes, and three numbers, in the order of `.github/windows-errors.txt`:

| Number | The shape | What it is |
| --- | --- | --- |
| `headless` | `--no-default-features` | The program with no window: the session server and every `cursio` verb. This is what runs on other computers, so it is the first to make clean. |
| `window` | `--no-default-features --features gui` | The program with its window, without the Luau engine: the default features carry it, and a check from a Mac or a Linux computer cannot build it. It adds the window's own code and its toolkit on Windows. Two stand-ins that only a check needs are in `release/windows/rc-stub.sh`; `check.sh offscreen` is the same shape for the scripted window and is run by hand. |
| `tests` | `--no-default-features --tests` | The test code of the headless shape: what `cargo test --no-default-features` has to compile on Windows. It compiles with no error there, and that is held at 0. The third number is not its errors: it is the tests that are ignored on Windows, below. |

The first two numbers count lines of the form `file:line:col: error`. One wrong import can make many of them, and mending one cause can take many away, so the number tells you the direction and not the work that is left.

The third number counts the tests that Windows ignores, each with its reason in words: the lines of `src` that say `ignore = "WHY"` (`rg -c 'ignore = "' src`, summed). A test that needs a Unix is `#[cfg(unix)]` and is not counted; rule 8 says how the others are mended or ignored. `src/win_rules/tests.rs` pins that the count is not above the number and that every reason is words.

## The numbers only go down

`.github/windows-errors.txt` is one line, the most each shape may have today. `release/windows/ratchet.sh` reads what `check.sh` wrote and compares:

- a number that grew is a red job: mend the new error (or the new ignored test), never raise the file;
- a number that fell is told with `lower the file to N`: lower it in the same commit, so the gain is held;
- a check that failed with no counted error (a build script, a dependency) is a failure of its own and is never read as 0;
- an error in the test code is a red job whatever the third number says: it is held at 0.

The file ends at `0 0 0`, and from then on any error for Windows is a red job and no test is ignored there. CI runs this on every push to `main` and on every pull request (`.github/workflows/windows.yml`). `release/windows/GATE.md` says how to run it by hand and how its numbers are lowered, and which repository variables change what the CI job does.

## The helpers

The Windows work adds a family of small modules named `os_*` (paths, files, shells, programs, ptys, processes, sockets). Each has a Unix side that does what the code does today and a Windows side. The rules below name them.

## The rules for new code

1. **Unix-only calls stand behind a gate.** `libc`, `std::os::unix`, signals, `fork`, `setsid`, file modes such as `0o600`, and file descriptors are for `#[cfg(unix)]` items or for the modules named `os_*`, which have a Unix side and a Windows side. They do not stand in the middle of code that both systems run.
2. **Paths are built with `Path::join`.** Not `format!("{}/{}", dir, name)`, and a `Path` is compared as a `Path`, not as the text it turns into: the separator is `\` on Windows, there is a drive letter, and the case does not matter. A `/` stays right where the text is not a path of this computer: a URL, what git prints, the paths on a far Linux computer.
3. **The home folder.** Windows has `USERPROFILE`, and `HOME` only under Git Bash. Ask the one function that knows (`os_paths` has it), never `env::var("HOME")`. A `~/` is for a shell that knows it; `~` is not a Windows word.
4. **The temp folder** is `std::env::temp_dir()`, never a literal `/tmp`.
5. **Programs are found by `PATH` and `PATHEXT`.** `PATH` is split at `;` on Windows, and a program is the name with each suffix of `PATHEXT` tried (`.exe`, `.cmd`), not a file with an execute bit. `npx` is `npx.cmd` there.
6. **A child has no console window.** The window of Cursio has no console of its own: a double-click runs `cursio-launch.exe`, which is of the window subsystem and starts `cursio.exe` with `CREATE_NO_WINDOW`, and `cursio.exe` lets go of the console that Windows still made for it (`os_console`). So a child that it starts opens a visible console unless it is started with the flag `CREATE_NO_WINDOW`. Start children through the one function that does it (`os_exec` has it); a bare `Command::new(` in new code is a fault.
7. **A socket goes through `os_socket`**, whose `Listener` and `Stream` are a Unix socket on Unix and the Windows twin on Windows. Not `UnixListener` or `UnixStream` in the code that both systems run.
8. **A test that needs a Unix gets `#[cfg(unix)]`**: a pty, a shell script, a mode bit, a socket path, a signal, a file name that Windows forbids. A test that is wrong on Windows for another cause is mended, or gets `#[cfg_attr(windows, ignore = "WHY")]` with the cause in words; the third number counts those and only goes down.
9. **The shell is the one `SHELL` names where something set it, and else `pwsh`, `powershell`, `cmd`.** Windows sets none, but Git Bash and MSYS do, and a pane starts that one (a `SHELL` that says nothing, or names a file that is not there, such as a Git that was taken away or `/usr/bin/bash`, is none); else it starts the first of `pwsh`, `powershell` and `cmd` that is there (`os_shell::pane_shell`). A quoting helper for `sh` is not right for PowerShell: `'a b'` is, but `'\''` is not. What is typed into a pane is spelt by `os_shell::typed_form()` (a name quoted, a folder entered, two commands joined), and `&&` is not a word of Windows PowerShell 5.1.
10. **The file of the window is a console program, and the launcher is not.** `cursio.exe` is one file for the window and for every verb, so a hook or a verb that prints has its console, and `current_exe()` is the program to hand to agents and hooks. The one file of ours with no console is `cursio-launch.exe`, which only starts the build that the file `current` names: it is what a double-click runs, and it is never the program that others call.

## What the compiler cannot see

Rules 2 to 6 and 9 and 10 are about code that compiles and is wrong. These classes were counted by a regular expression, as places to look at, not as faults: some of them are right (a `/` in a URL).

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

`src/win_rules/tests.rs` holds fourteen kinds of place (`src/win_rules.rs` says how it reads a file), each with its count for each file and its reason:

- the reads of `HOME`
- the `Command::new(` calls
- the literal `/tmp`
- a name with a `/` given to `join(`
- the last name of a path cut at a `/` alone
- the reads of `SHELL`
- a list joined with a colon
- `fs::rename(`
- an item behind `cfg(not(unix))`, the stand-in that Windows gets for what a Unix does
- a path compared with `Path::new("/")`
- the Mac's key marks (Command, Option, Shift, Control) written in a string
- the words of the Mac's file manager and bin (Finder, Reveal, Trash) written in a string
- the names of the Mac's modifier keys in words (Cmd, Option, Command key) written in a string
- the names of the Mac's own computer and settings (this Mac, System Settings, Terminal.app) written in a string

Only code that a Windows build would run is counted. A test file, a test module and an item gated with `cfg(unix)`, `cfg(not(windows))` or `cfg(target_os = "macos")` are not read, and neither are comments and characters. Strings are not read either, except for the last four kinds, whose place is a string.

The keys of a command are asked of the key map (`keymap::live::keys_or`, `tip_keys`, and `chord_or` for a key that is no command of the table). It says the Mac's marks on a Mac and the window's own keys on a PC. The lines that name the file manager go through `os_words::file_words`, which says Explorer on Windows. The other words that only a Mac has (the Option key as a word, the Dock, "this Mac") go through `os_words::system_words`, and a sentence that has a hole is written once for each system and given to `os_words::by_system`. A line of the menu of a pane that a PC cannot use is left out there (`Workspace::pane_facts`), since its reason is a tip that waits for a pointer at rest.

The tables only shrink: a new site fails the test and names the file and the line. A count that fell passes and says `lower the row of FILE from M to N` on stderr. Lower it in the same commit. The others are not held yet, and a person who touches such a line looks at it.

What does not run only a real Windows machine can say. [WINDOWS_PC.md](WINDOWS_PC.md) says how the one small Windows 11 PC is made ready, by `release/windows/setup_pc.ps1`, and what to read before you run it.

## What `cursio doctor` says of the shells and of the Recycle Bin

One line each, in the words of `src/doctor/windows.rs` (a test holds these three lines to the doctor's, so that the two say the same; change them together):

- **shells with marks**: PowerShell 7, Windows PowerShell, cmd, Git Bash and WSL (where its shell is bash) are started with marks on their prompts, which command blocks need: nothing is written to a file of yours, and cmd cannot say where a command starts or ends
- **shells without marks**: any other shell (zsh or fish in WSL, nu, xonsh; a bash named without its folder, or the bash.exe in the folder of Windows, which is WSL's; the launcher of a distribution such as ubuntu.exe) is started as it is, and its pane has no command blocks unless the shell marks its own prompts
- **recycle bin**: taking a custom look away puts its file in the Recycle Bin, from where it can be put back; on a drive that has none, the system asks before it deletes the file for good

**Next:** [WINDOWS_PC.md](WINDOWS_PC.md) is how the Windows test PC is made ready, and [RELEASE.md](RELEASE.md) is how a build is made into a release.
