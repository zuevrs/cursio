# The e2e scripts on the Windows PC

The scripts of the e2e suite (a folder of `*.sh` files that is not in this repository) drive the offscreen build through `CURSIO_SCRIPT` (see `docs/scripts.md`). This is the list of
what in them is POSIX shell, and so what a Windows PC will not run as it is.

## The state of the list

**Not made: the scripts are not on the PC.** The fix181 pack looked in the whole checkout and in `C:\cp` for the fifteen named in its task
(`bars_gui`, `settings_gui`, `goto_gui`, `tabs2_gui`, `panes_move_gui`, `overview_gui`, `welcome_folders_gui`, `files_gui`, `termkeys_gui`,
`termfonts_gui`, `termsel_gui`, `acp1`, `rail_acp_gui`, `railstatus_gui`, `worktree_gui`) and found none: the suite's folder is in none of the 19 refs of the
repository on the PC, and no file of that name is under `C:\cp`. Nothing here says what is in them, because nobody here has read them; a list made from the names would be a guess.

What is here is what makes the list quick when they are:

- the rules below (why a line is POSIX or the Mac's), taken from `docs/scripts.md` and `src/os_shell.rs`;
- `scan_scripts.py`, which finds the lines of those kinds in the scripts it is given (text only, nothing is run) and prints the table;
- `test_scan_scripts.py`, 12 cases of the scanner on made-up scripts.

**The one thing to do:** copy the suite's `*.sh` scripts (at least the fifteen) to the PC, say to `C:\cp\e2e\`, then

```sh
python3 release/windows/scan_scripts.py /c/cp/e2e/bars_gui.sh /c/cp/e2e/settings_gui.sh ... > /c/cp/e2e-table.md
```

and a person reads each row with the lines it names, moves the row into the table at the end of this file, and writes in the last column what
the script needs (an edit of one line, a rewrite, or nothing). `Windows` in the table is the scanner's first reading: `as is` (nothing matched),
`edit` (a line of the script changes) or `no` (a thing that Windows has none of).

## The rules

What the scanner looks for, and why. The reasons are facts of this repository: a recipe script gives the app a home (`HOME`, `XDG_CONFIG_HOME`,
`CURSIO_HOME`, `CURSIO_CONFIG`, `CURSIO_PATH_ONLY=1`, `CURSIO_PERSIST=1`, `CURSIO_THEME`, `SHELL=/bin/sh`, `CURSIO_SCRIPT`), writes the steps with
`printf`, runs the offscreen binary, and reads what the steps wrote (`dump`, `describe`, `render`) with `grep`.

| kind | what | why it is not as it is on Windows |
| --- | --- | --- |
| no | a program of macOS (`osascript`, `pbcopy`, `sips`, `defaults`, `launchctl`, `screencapture`, `hdiutil`, `codesign` ...), `open` | Windows has none of them |
| no | `lsof`, `pgrep`, `pkill`, `killall`, `ps -o` | Git Bash has `ps` but not these, and the processes have other names |
| no | `kill -9`, `kill -TERM`, `trap ... INT TERM HUP` | a signal is not how Windows ends a program; `taskkill` does. (`kill -0` is only a look and works) |
| no | `mkfifo`, `expect`, `socat`, `tmux`, `screen`, `stty` | a fifo or a terminal tool of a Unix |
| no | `chown`, `umask`, `setfacl`, `chgrp` | a file of Windows has no owner or mode to read or set |
| no | `ln -s` | a link needs Developer Mode or an administrator, which the PC does not give |
| no | `/Users`, `/Applications`, `/Library`, `/private`, `/proc`, `/dev/pts`, `/etc`, `/usr/local`, `/opt`, `/var`, `/bin/zsh` | places that Windows has not |
| no | `.sock`, `nc -U`, `socat UNIX-CONNECT` | the socket of the session server is a file on a Mac; its Windows form is not a file that a script can name |
| no | `SHELL=/bin/sh` given to the app | `os_shell::default_shell` on Windows takes PowerShell 7, Windows PowerShell or `cmd` and does not read `SHELL`, so the pane is not sh |
| no | `type ls -la`, `type cat f`, `type printf ...`, `type grep ...` in a step file | what a script types into a pane is read by that pane's shell: PowerShell or `cmd`, not sh (`echo hello` is the same in all three) |
| edit | `/tmp/...` in a file of steps or an argument | Git Bash's `/tmp` is not the app's: MSYS turns a path in an argument or a variable into a Windows path, never the text inside a file |
| edit | `sed -i ''`, `date -j/-r/-v`, `stat -f`, `md5`, `shasum -a`, `gsed`, `gdate` | BSD options and Homebrew names: Git Bash has the GNU tools under their own names |
| edit | `readlink -f`, `realpath` | give a POSIX path that the app does not read: `cygpath -m` gives the one it does |
| edit | `python3`, `node`, `jq`, `nc`, `curl` | tools that the PC may not have on the `PATH` that `rr.sh` gives |
| edit | an agent by its name (`claude`, `codex`, `omp`, `opencode`, `cursor-agent`, `gemini`, `grok`) | a real agent never starts in a script: `rr.sh` puts stand-ins first on the `PATH`, as `.cmd` files, since Windows starts a script only by its extension |

Two more things hold for every script, so the scanner does not list them: the build must be the offscreen one (`--features offscreen`), and
the app reads `USERPROFILE` and `APPDATA` where a Unix reads `HOME` and `XDG_CONFIG_HOME`, so a script that gives only the Unix ones leaves the
app on the real home. `rr.sh` gives both; a script run without it has to.

## The list

The fifteen of the task, in its order. `read` is `no` for every one of them (see the state above): no pick is made, the rows are here to be filled in.

| script | read | Windows (the scanner) | what is POSIX or the Mac's | picked for a Windows run, and why |
| --- | --- | --- | --- | --- |
| `bars_gui` | no: not on the PC | | | |
| `settings_gui` | no: not on the PC | | | |
| `goto_gui` | no: not on the PC | | | |
| `tabs2_gui` | no: not on the PC | | | |
| `panes_move_gui` | no: not on the PC | | | |
| `overview_gui` | no: not on the PC | | | |
| `welcome_folders_gui` | no: not on the PC | | | |
| `files_gui` | no: not on the PC | | | |
| `termkeys_gui` | no: not on the PC | | | |
| `termfonts_gui` | no: not on the PC | | | |
| `termsel_gui` | no: not on the PC | | | |
| `acp1` | no: not on the PC | | | |
| `rail_acp_gui` | no: not on the PC | | | |
| `railstatus_gui` | no: not on the PC | | | |
| `worktree_gui` | no: not on the PC | | | |
