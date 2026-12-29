//! The programs that Cursio starts, and where each one comes from (`fix107_security_way_a`, s7). `program_doors_tests` says that no program
//! is started by a bare name that the current folder could answer; this table says, for every `Command::new(` of the program (and every
//! `os_exec::command(`, which is the same start with no console window on Windows and what a helper is started with since the silent sweep
//! of the Windows port, `build179`; a call of either is ONE call here), WHICH
//! program it starts and where it comes from, so that whoever next adds a program to run has to say where it comes from, in a row, in
//! front of the others (the list was read by hand once, 2026-10-28: 56 calls in 38 files outside the tests, and `testkit`, which is
//! `#[cfg(test)] mod testkit;`, has five more). A file may have as many calls as its row says and no more, a file that is not in the table
//! has none, and a number that is higher than the code needs is lowered: the count only goes down or stays, as the budgets of
//! `accent_rules` and `look_rules` do.
//!
//! It is a grep and cannot see everything: a program that a shell is told to run (`sh -c LINE` is ONE call, and the line is the person's
//! own) is not a call of its own, and neither is one that a crate starts, or a call that `Command::new(` is not on one line with. The tests are
//! not counted: the files of tests, `testkit`, the modules of tests and the items that begin with `#[cfg(test)]` at the left edge.

use crate::inbound_doors_tests::code;
use std::collections::BTreeMap;

/// Where a program may come from, each in plain words. A row of `PROGRAMS` names one of these, or several joined with `+`.
const SOURCES: [(&str, &str); 12] = [
    ("find", "`agents::find` or `agents::on_path`: a name made a way from the root, searched only in the folders of the PATH that are named from the root"),
    ("git", "`disk::git()`: the git that was found, as a way from the root"),
    ("gh", "`gitops::gh::program()`: the GitHub CLI that was found, as a way from the root"),
    ("launch", "`catalogue::launch_of`: an agent's launch line, made from its card and the folders that were searched"),
    ("browser", "a browser candidate: a Chromium browser that is installed, as a way from the root"),
    ("editor", "`editor::detect`: an editor's launcher, found in its app or in a folder of the PATH named from the root"),
    ("remote", "`remote::program()`: the ssh that `agents::on_path` found, or what `CURSIO_SSH` says"),
    ("shell", "the person's own `$SHELL`, or the system's, as the caller chose it"),
    ("root", "a way from the root that the code writes out (`/usr/bin/open`)"),
    ("own", "`std::env::current_exe`: this program itself, the one that is running"),
    ("named", "what a file or a setting of the person's names, run as it says (a plugin's build line, a tool server's command, a statusline)"),
    ("caller", "the program that the function's own caller passes (`os_exec::command`): each of those callers has a row of its own that says where its program comes from"),
];

/// Every file of the program that has a `Command::new(`: how many it has, which of `SOURCES` the programs come from, and in words which call
/// starts what. The calls that the tests make are not here.
const PROGRAMS: &[(&str, usize, &str, &str)] = &[
    // Mended to the new fact (b1702): three, one more for `fenced`, which starts the words that put OpenCode, omp or Pi under a Mac's fence (`sandbox-exec`, a way from the root) in front of the agent.
    ("core/src/acp/cli.rs", 3, "find+root", "`start_agent_in` starts the agent's own command line and `run_login_within` its sign-in line: the first word of each goes through `agents::on_path`; `fenced` starts `fence::SANDBOX_EXEC`, written out from the root, with the agent behind it"),
    // fix188 t3 (a new row, the table is mended to the new fact): the client's terminal runs the command that the AGENT names in `terminal/create`, as a
    // child of the engine in the Thread's folder. It is a spike that no card turns on (`client_terminal` is false in all ten cards): only a stand-in
    // begun with `--client-terminal` is ever answered, and an agent that was not told is refused as before.
    // b2806 (the row is mended to the new fact): a `command` that is a line of shell source (a blank in it and no `args`) is a second call, the shell that reads it.
    ("core/src/acp/engine/client_terminal.rs", 2, "named+shell", "`terminal_create` runs the program that the agent named in `terminal/create` (its own arguments, the Thread's folder or the absolute one it gave), or, when its `command` is a line of shell source (a blank in it and no `args`), `source_command` has a shell read that line: the person's own where it reads POSIX, else the system's plain shell; and only for a Thread that told its agent that it runs commands (`--client-terminal`)"),
    // fix138: the card that held a folder's own programs until a person allowed them is gone, so the session's list holds Cursio's own server and the
    // Library's only (this row said "the folder's, once it was allowed, and the Library's"); the count and the kind of the row did not change.
    ("core/src/acp/omp_rpc.rs", 1, "named+find", "`StdioMcpClient::spawn_within` starts a tool server by the `command` of its own entry in the session's list (Cursio's own and the Library's; the files of a folder are the agent's to read): a bare name is found by `agents::way_to` in `agents::search_dirs` and a server that no place has is left out; a way with a slash is run as the entry says"),
    // A new row (`Sign out` on Accounts): the one program that an account's sign-out asks, once, after a second press, over the agent's own documented `logout`.
    ("core/src/acp/sign_out.rs", 1, "launch", "`sign_out_with` starts the program of the agent's launch line (`catalogue::launch_of`, made from its card and the folders that were searched) once, when a person has said they are sure, to send it `initialize` and, where it says it has one, its own `logout`, and ends it and what it started when it answers or its time is up"),
    // build226 (a new row, the table is mended to the new fact): the window starts a holder of a warm adapter by the person's own login shell, as a pane's program is
    // started, so that their files have set its environment; the holder itself starts the agent's adapter by `cli::agent_command`, which the row of `cli.rs` covers.
    // Mended to the new fact (a holder on Windows): there is no login shell to run a pane's program, the system runs it, so the call runs the first of the words (this program) and no shell; the count is the one it was.
    ("core/src/acp/warm.rs", 1, "shell+own", "`login_command` runs the person's login shell, as `default_shell` chose it from `$SHELL`, with `exec` of this program and the words of a Thread's line, to hold an adapter ahead of a switch; on Windows no shell reads the words, and what is run is the first of them, this program (`current_exe`)"),
    // fix143 i1 (b427, r130): a second program is started on purpose, so the row says 2 and names it (it said 1 for `run_tool` alone): after an install
    // puts a folder in place, `warm_run` runs the package's native program once with `--version`, so that the system's first look at it (7 to 10 s)
    // is not paid by the first Thread. It is a file in Cursio's own adapters folder, named from the root, and the card of the agent says which.
    ("core/src/adapters.rs", 2, "find+root", "`run_tool` runs the `npm` that stands beside the `npx` that `find_in` found in a folder of the PATH named from the root (`tools_in`), to install an adapter's package or ask what version it is; `warm_run` runs the native program that the package put in Cursio's own adapters folder (`native_program_in`, a way from the root that the agent's card names) once, with `--version`, after an install"),
    // A new row (the table is mended to the new fact, `pack_adapter_first_start_offline_1203`): before the first Thread of Claude Code starts, the person's own `claude` is asked
    // for its version, once for each file, so that a program that is too old is told on a card and a program that is theirs is not fetched a second time.
    ("core/src/adapters_own.rs", 1, "find+named", "`run_version` runs the person's own agent program with `--version` and nothing else: the file that `agents::find` found in a folder named from the root, or the one that the person's own `CLAUDE_CODE_EXECUTABLE` names, as it says; never the copy that an adapter fetched"),
    // A new row (the table is mended to the new fact): `Update` on an agent's row runs the card's update line where it is pressed, with no terminal and no input.
    ("src/agent_update_run.rs", 1, "shell", "`process_for` starts the person's own login shell, as `Way::system` chose it from `$SHELL` (a plain `/bin/sh` in a scripted run), with the card's update line as its one argument"),
    ("core/src/agents.rs", 1, "shell", "`login_shell_output` runs the person's login shell, as its callers chose it from `$SHELL`, with a small script of their own: which agents it finds, what `codex --help` says, its `fpath`"),
    ("core/src/asked.rs", 1, "own", "`command_for` runs this program (`Place::exe` is `current_exe`; a `Place` whose `exe` is not a way from the root runs nothing, `Place::command`) to ask an agent which sessions it has"),
    // `fakes.rs` is built for the tests of an assistant's task only (`#[cfg(test)] mod fakes`), but its name has no `tests` in it, so the table reads it as the program's: its one call is the git of a folder that a test makes.
    ("core/src/assistant_tasks/evidence/scene.rs", 1, "git", "the task evidence fixture runs the git from `disk::git()` in its isolated test repository"),
    ("core/src/assistant_tasks/fakes.rs", 2, "git", "`commit_repo` makes a repository for a task test and `trees_of` counts its worktrees, both with the git that `disk::git()` found"),
    ("core/src/assistant_grants/rig.rs", 2, "git", "`commit_repo` makes a repository for a grants test and `trees_of` counts its worktrees, both with the git that `disk::git()` found"),
    ("core/src/dispatch/real.rs", 1, "own", "`send` runs the current Cursio executable to start the assigned work, with the program supplied by the test in a simulated world"),
    ("src/mac_install/place.rs", 1, "find", "`copy_app` copies the selected app using the ditto that `agents::on_path` found"),
    ("core/src/screen/leave.rs", 1, "root", "`ask_the_signature` reads the app signature with /usr/bin/codesign to identify the copy asking for access"),
    ("core/src/browser/mod.rs", 2, "browser+own", "`launch` starts the Chromium browser that was found, and `ensure` starts this program as the host of the browser"),
    // Mended in r258 (a new row, the table is mended to the new fact): the Windows port of the browser brought its own way to start the program, for a browser that talks over a pipe.
    ("core/src/browser/win.rs", 1, "browser", "`command_for` runs the Chromium browser that `standing` found or that a person named, with a profile folder of its own, the flags every system gets and the pipe that `start_with_pipes` gives it"),
    ("core/src/catalogue.rs", 2, "find+launch+root", "`output_of_binary_within` runs a binary that `agents::find` found, `output_of_binary_within_up_to` is the same call that `ssh_agent::mac_socket` gives `/bin/launchctl`, a way from the root, to ask a Mac which agent it runs for the person who is logged in, and `talk_within` runs the launch line that `launch_of` made from the card"),
    ("src/chat_ui/context.rs", 1, "find", "`fetch` asks `curl`, as `agents::on_path` names it, for an address that a person put in the field"),
    // A new row (the table is mended to the new fact): a pasted HEIC picture is made a JPEG by the tool that the system has for it, and only a Mac has one.
    ("src/chat_ui/picture_files.rs", 1, "caller", "`heic_as_jpeg` runs the tool that its caller passes, which is `heic_tool`: `/usr/bin/sips`, written out from the root, on a Mac and none elsewhere, with fixed words, a work folder of its own and a time limit"),
    ("core/src/checkpoint.rs", 1, "git", "`Git::command` runs the `disk::git()` that the checkpoint store was given"),
    ("core/src/codex_bridge.rs", 3, "named+find", "`proxy_command` runs `codex_program()` (what `CURSIO_CODEX` or `CODEX_PATH` says, else `codex` in the PATH's folders named from the root), `command` the adapter that follows `--`, and `relay` the same `codex_program()` as the way that `agents::way_to` finds in `agents::search_dirs` (a name that no place has is not run)"),
    ("core/src/complete.rs", 3, "shell+find", "the three askers run the zsh or fish that `$SHELL` is, else one at a way from the root or in a PATH folder named from the root, and the aliases asker the shell that its caller found"),
    ("core/src/config.rs", 1, "root+find", "`open_text` (the one place that opens a text file, for `open_settings` and for the ssh configuration) runs `/usr/bin/open` on a Mac and `agents::on_path(\"xdg-open\")` elsewhere"),
    // build145 t7 (a new row, the table is mended to the new fact): `cursio machine list --probe` asks each Computer once, over the same ssh.
    ("core/src/control/machine_list.rs", 1, "remote", "`probe_with` runs the `remote::program()` that `probe_all` passes, with the options of every connection of Cursio's and `cursio --build` for the far end, to ask a Computer once whether it answers and has Cursio (`cursio machine list --probe`)"),
    // Mended to the new fact: on a PC a bare `cursio` or `cursio .` that finds no window runs the launcher that stands in the folder above this program's own folder.
    ("core/src/control/open.rs", 2, "root+own", "`open_app` runs `/usr/bin/open -a` on the Cursio.app that this copy of `cursio` stands in, and on Windows `run_launcher` runs the launcher that `launcher_beside` found next to this program's own folder, when a bare `cursio` or `cursio .` finds no window open"),
    ("core/src/disk.rs", 1, "git", "`ask_git` runs `disk::git()`, the git that was found, with the arguments that its callers give"),
    // A new row (the table is mended to the new fact): the chosen artwork of the app's icon goes on the app's own file only where the app is not signed with a Developer ID, which the system's own `codesign` says.
    ("src/dock_icon/bundle.rs", 1, "root", "`ask_codesign` runs `/usr/bin/codesign -dvv`, written out from the root, once, on the app that is running, to read what it is signed with; it is given a few seconds, and the app is left as it is when it does not answer"),
    ("src/editor.rs", 1, "editor", "`spawn` runs the launcher that `editor::detect` found, in the editor's app or in a PATH folder named from the root"),
    ("src/files.rs", 2, "root", "`start` runs `/usr/bin/open` to open a file or show it in the Finder, and on Windows Explorer by the whole path that `explorer_program` makes from `SystemRoot`, to show a file selected or open a folder"),
    ("core/src/firstrun.rs", 1, "find", "`run_within` runs an agent's program that `agents::find` found, for its version and whether it is signed in"),
    ("src/forward.rs", 1, "remote", "`supervise` runs the `remote::program()` that its callers pass, to forward a port over ssh"),
    ("core/src/gitops.rs", 1, "git+gh", "`run_once` runs the program that its caller gives: `disk::git()` for git, `gh::program()` for the GitHub CLI"),
    // b2026 (a new row, the table is mended to the new fact): on a Mac the window's watch for a hang asks the system's own `sample` for the stacks of its threads.
    ("src/hang_watchdog.rs", 1, "root", "`sample` runs `/usr/bin/sample`, written out from the root, on this process's own id, to keep the stacks of the window's threads in a file when the window has not answered for five seconds"),
    ("src/harness.rs", 4, "own+root", "the scripted app runs this program for a `ctl` call and `/usr/sbin/screencapture` three times, and only where `CURSIO_SCRIPT` is set"),
    ("core/src/import/plist.rs", 1, "root", "`plutil_xml` runs `/usr/bin/plutil` to turn a property list into text"),
    // build184 k3 (a new row, the table is mended to the new fact): a key that runs a program of the person's own (`[[key_run]]` in the config). The line is
    // theirs and is parsed whole (no shell unless the line says `sh -c`), it runs only after they allowed that very line once, and it runs off the window's thread.
    ("src/keymap/scripts_run.rs", 1, "named+find", "`run_in` runs the program that the person's own `[[key_run]]` line names, with no input and in the entry's folder: a way from the root is started as it stands, and a bare name or a way that does not begin at the root is found by `terminal_command::resolve` in `agents::search_dirs` (a way in the entry's folder), and a program that no place has is not run"),
    ("core/src/limits.rs", 1, "root+named", "`run_original` runs `/bin/sh -c` with the status line command that the person's own agent settings had before Cursio's"),
    // design39 (a new row, the table is mended to the new fact): the refresh sign on Codex's plan card asks Codex itself, once, when a person presses it.
    ("core/src/limits/codex_ask.rs", 1, "find", "`run` starts the `codex` that `agents::on_path` names with `app-server`, once, when a person presses the refresh sign on Codex's plan card, to ask `account/rateLimits/read`, and ends it with what it started (a build for a test starts none)"),
    // The refresh sign on Antigravity's card asks its CLI for its quotas, once, when a person presses it.
    ("core/src/limits/antigravity_ask.rs", 1, "find", "`run` starts the `agy` that `agents::on_path` names with `-p /usage`, once, when a person presses the refresh sign on Antigravity's card, to print the report of its quotas, and ends it with what it started (a build for a test starts none)"),
    // A new row (the update of a Mac from the window, `mac_install`): the steps that a press of `Update` on the card of a new Cursio takes with the dmg that the download kept, one call for the program of each.
    ("src/mac_install/image.rs", 3, "find", "`attach` and `detach` run the `hdiutil` that `agents::on_path` names, on the dmg that the download kept, at a folder of Cursio's own (read-only, not in Finder), and `copy_out` runs the `ditto` that `agents::on_path` names, to copy the one app in it into the folder `updates/install` of Cursio's data folder"),
    // A new row: what a press of `Restart to update` on a Mac starts, once, after the new app is in place: the small helper that waits for this window to end and opens the new app. Its text is fixed, and every place it uses is a parameter of its own.
    // Mended to the new fact: two, one more for `reopen`, the helper of the row `Session server` that ends all panes and opens the app again: the same `/bin/sh -c` with a shorter fixed text, which waits for this window to end and runs `open -n APP`.
    ("src/mac_install/relaunch.rs", 2, "root+find", "`spawn` runs `/bin/sh -c` with the fixed text of the helper (`SCRIPT`, no word of anybody's in it) and each place as a parameter of its own: the helper waits for this process to end, opens the new app with the `open` that `agents::on_path` names, and puts the old app back when the new one does not come up; `start_reopen` (behind `open_again` and `bring_forward`) runs the same `/bin/sh -c` with the fixed text `REOPEN_SCRIPT`, which waits for this process to end and opens the app with that `open`, as a new copy, or plain where the app runs already so that the one that runs comes forward, and moves nothing"),
    ("core/src/mcp.rs", 1, "own+named", "`Spawner::run` runs this program (`Spawner::here` is `current_exe`), or the command of a tool server entry whose arguments say `mcp` (`Spawner::of`, from omp's list, as a way that `agents::way_to` found)"),
    ("core/src/mcp_setup.rs", 1, "find", "`run` runs an agent's program that `agents::find` found, to add Cursio's tool server to it or take it off"),
    // build322 (a new row, the table is mended to the new fact): the first menu's tab of an agent that no Thread has run reads its models with the card's own command.
    ("core/src/models_probe.rs", 1, "find", "`run_command` runs the program of an agent's card (`tui_binary`) that `agents::find` found in the folders of `agents::search_dirs`, with the words that the card names (`models`, `--list-models`), in a folder of its own, with no terminal and no input, to print the models of an agent that no Thread has run; it is ended at its limit"),
    ("core/src/omp_config.rs", 1, "named+find", "`resolve_program` takes the program of the handle, else what the person's `BIN_ENV` names, else `agents::find(\"omp\", ..)`"),
    // b798 (a new row, the table is mended to the new fact): the command of the client terminal is held to the engine that began it. One `/bin/sh` that joined the
    // command's group reads a pipe and ends the group when the pipe closes, which is what a kill of the engine does to it; nothing of the agent is on its line.
    // fix472 (the row is mended to the new fact, its count stays one): the group of an agent's adapter is held by the same program, in a gentle way
    // (`guard_group_gently`), and the one place that starts a holder is `start_holder`.
    ("core/src/os_process.rs", 1, "root", "`start_holder` (under `guard_group` and `guard_group_gently`) runs the system's `/bin/sh` at its way from the root, with a line of Cursio's own and no word of the agent's: it ends the group of a client terminal's command, or of an agent's adapter, when the program that began it is gone"),
    // The one place a helper is made (`build179_win_silent_sweep`, mended to the new fact by the restack `fix283`): its process helpers that ended a group went when
    // `os_process` had them with callers, and the `taskkill` that was this row is gone with them.
    ("core/src/os_exec.rs", 1, "caller", "`command` starts the program that its caller passes, with no console window where a Windows asks for that on the command: the one `Command::new` that a helper is made by, and each caller has a row of its own"),
    // `build202_win_left_after_build199`, x1: the folder link that a PC without Developer Mode may make.
    ("core/src/os_fs.rs", 1, "root", "`junction` runs the command interpreter (`os_shell::cmd_program`: the whole path that `ComSpec` names, else `cmd.exe` of the system folder) with `/D /C mklink /J LINK TARGET`, each path one word: a directory junction needs no privilege, which a symbolic link does"),
    ("core/src/outside.rs", 1, "find", "`proc_by_ps` runs `agents::on_path(\"ps\")` to say what a process is"),
    ("src/pc_setup/probe.rs", 1, "root", "`run` starts what its caller passes: `gather` gives `whoami.exe` (twice) and the PowerShell of Windows, each at its way in the system folder that `SystemRoot` names (`C:\\Windows\\System32` when it names none), with no window, and the PowerShell with a script of Cursio's own that only reads"),
    ("core/src/plugin_build.rs", 1, "named", "`build_plugin_dir` runs the build line of a plugin's own manifest (`cargo build --release` where it names none), in the plugin's folder"),
    ("core/src/plugin_host.rs", 1, "named", "`apply_effects` runs the program that a plugin asked the host to run, in the plugin's folder and with a scrubbed environment"),
    ("core/src/plugin_install.rs", 1, "git", "`run_git_command` runs `disk::git()`, and nothing where none was found (it was the bare name `git` until fix114)"),
    ("core/src/pty.rs", 1, "shell", "`spawn_shell` runs the shell that its caller chose for the pane"),
    ("src/quicklook/fetch.rs", 1, "find", "`fetch_with` asks the `curl` that `fetch` passes, which is `agents::on_path(\"curl\")`, for the one web address that a person pointed at and asked Quick Look to show, and saves the page in a folder of its own for the panel"),
    ("src/quicklook.rs", 1, "root", "`start` runs `/usr/bin/qlmanage -p` on a Mac, the system's own program for its Quick Look panel, with the absolute paths of files that are there"),
    ("src/recovery.rs", 1, "own", "`show` runs this program itself (`current_exe`) once, with one line of what to offer in its environment, and waits for the choice that the card it shows ends with"),
    ("src/recovery/safe.rs", 1, "own", "`start` runs this program itself (`current_exe`) once, on a data folder of its own that is empty and without plugins: in the place of this process on a Unix, beside it on Windows"),
    ("src/region.rs", 2, "root", "`ask_to_record` runs `/usr/bin/open` and `take` the `/usr/sbin/screencapture` that `capture_command` names"),
    ("core/src/remote.rs", 3, "remote", "`ssh_command`, `exec_with` and `connect_with` run the `program` that their callers pass, which is `remote::program()`"),
    // Mended to the new fact: `make_zip` is the zip of `write`, and where there is no `zip` a Windows PC has the `tar.exe` that it brings, which writes a zip for a name that ends in `.zip`.
    ("core/src/report.rs", 3, "root+find", "`say` runs `/usr/bin/sw_vers` or `agents::on_path(\"uname\")`, `make_zip` runs `agents::on_path(\"zip\")`, and on Windows the `tar.exe` of `System32` by its whole path that `windows_tar` makes from `SystemRoot`"),
    // A new row, the table is mended to the new fact: the free check of an Automation is a line that the person wrote, asked before a run that starts by itself.
    ("core/src/schedule_check.rs", 1, "root", "`run` starts the system's plain shell (`os_shell::plain_shell`, `/bin/sh` written out from the root on a Unix) with the check line of an Automation, in its folder and with no input, and ends it with all it started when it has not ended in its time"),
    ("core/src/screen.rs", 3, "root", "`front`, `capture` and `resize` run `/usr/bin/lsappinfo`, `/usr/sbin/screencapture` and `/usr/bin/sips`"),
    // A new row (the table is mended to the new fact): the picture of a window or of a screen that a lease of the window control makes for the agent was run in `attended_mac.rs`, in a call that no row named;
    // it is run in a file of its own now, where it is watched while it runs and is ended when the lease that asked for it does not stand any more.
    ("core/src/screen/attended_mac/capture.rs", 1, "root", "`make` runs the program that `window` and `display` pass it, which is the `/usr/sbin/screencapture` that `SCREENCAPTURE` writes out from the root, with fixed words and no input, for the picture of one window by its number or of the area of one screen, and ends it when the lease that asked for the picture does not stand any more"),
    ("core/src/server.rs", 1, "own", "`start_daemon` starts this program (`current_exe`) as the standalone server"),
    // A new row (the server turns into the build that updated it): before the server puts another program in its own place it asks that program once which formats it reads.
    ("core/src/server_swap.rs", 1, "own", "`turn::ask_formats` runs the program that the asking window named, which is that window's own `current_exe` in its newer build, once with `--resume-formats` and nothing else, after `check_program` found it a plain executable file of the person's that others cannot write"),
    ("core/src/sessions/codex.rs", 1, "find", "`ask_database` runs `agents::on_path(\"sqlite3\")` to read Codex's own database"),
    // build272 (a new row, the table is mended to the new fact): the Sessions panel's group `Running` lists Cursor Agent's persistent sessions by the one question that
    // its own list asks, `tmux list-sessions` of its server (a listing starts no server, attaches to nothing and writes nothing). `persistent_in` hands `ask` the
    // `tmux` that `agents::find` found, and only when Cursor Agent is found too; the program is ended after five seconds and gets no environment but the socket's folder.
    ("core/src/sessions/persistent.rs", 1, "find", "`ask` runs the `tmux` that `persistent_in` found with `agents::find` in the folders searched, with `list-sessions` of Cursor Agent's own server and nothing else"),
    // A new row (optional offline speech, a Windows PC only): one piece of a person's speech is given to the recognizer program that the package staged beside Cursio, as a file of its own in a private folder, and the
    // program is ended by Cursio when the person stops, so that nothing runs on after a cancel. No program is staged on a Mac, so nothing is started there.
    ("src/speech/local/engine.rs", 1, "root", "`once` runs the recognizer program that `pins::program_path` makes from the folder of the running program (a way from the root, held to its pinned size and SHA-256 before its first run), with the sound as a file, the pinned model and no input, ends it at once when the capture is stopped or superseded, and never starts it where no program is staged"),
    // b3513 and b3514 (his A1065, new rows, the table is mended to the new fact): the choice `On this Mac` of the agent that ssh is given asks the system once which agent it runs for the person, and the page of the
    // computers asks that agent which keys it holds and asks ssh which computers have an agent of their own in its configuration. The one question of the system (`launchctl`, kept for half a minute) is asked through
    // `catalogue::output_of_binary_within_up_to`, which stops it at three seconds (`ssh_agent.rs` has no call of its own now, so its row is taken out and the question is said in the row of `catalogue.rs`).
    ("core/src/ssh_agent/page.rs", 2, "root+find+remote", "`check` runs `/usr/bin/ssh-add -l` on a Mac and the `ssh-add` that `agents::on_path` finds elsewhere, to ask the agent which keys it holds, and `computers_with_an_agent` runs the `remote::program()` with `-G` and no connection to read what ssh would use for a computer"),
    ("core/src/ssh_ask.rs", 1, "remote", "`version_of` runs the `remote::program()` that `connect` passes, with `-V` and nothing more, to read which OpenSSH it is (its asking needs 8.4), and ends it after five seconds"),
    ("src/tailscale.rs", 1, "find+root", "`run_status_json` runs the tailscale that `find_tailscale_binary` found in a PATH folder named from the root, else the app's own binary"),
    // A new row (`Remove Cursio from this PC` in Settings): a PC has no app to put in the Trash, so the last button starts either the uninstaller that Windows Setup left beside the builds or this same program as the helper that moves a folder to the Recycle Bin.
    ("src/uninstall/pc.rs", 1, "own", "`started_apart` runs the program that its two callers pass, once, on its own and with no console window, after the person has pressed the one button of the sheet: `start_uninstaller` the `unins000.exe` that Windows Setup left in the folder that `current_exe` runs from (named by `leaving`), and `recycle_after_quit` this program (`current_exe`) with `uninstall --recycle-after`"),
    // Mended to the new fact: every fetch starts its `curl` in this one place and the callers only pass the program, so the six files that each started it have no row any more.
    ("core/src/update_check/transport.rs", 1, "find", "`spawn` runs the `curl` that its callers pass, which is `agents::on_path(\"curl\")` (`curl.exe` on a PC), for every file that the window fetches: the registry of agents, the versions known not to work, the checks for a newer Cursio and for newer agents, the list of the releases and the head and body of a release file"),
    // A new row (the table is mended to the new fact): the sessions that Hermes's own screen began are in the table of its `sessions list`, which its protocol's list leaves out.
    ("core/src/vendors/hermes_sessions.rs", 1, "find", "`run` runs the `hermes` that `agents::way_to` found in the folders of `agents::search_dirs` (the program of the line that starts its Thread, as a way from the root), with `sessions list --source cli` and the name of the folder, for no more than eight seconds, to read the table of the sessions that its screen began: what it prints is read and never run"),
    // The readers of what a person set on an agent's own screen (`vendors::session_picks`): each runs the `sqlite3` that `agents::on_path` found, read-only, for one query.
    ("core/src/vendors/session_picks_cursor.rs", 1, "find", "`chat_in` runs `agents::on_path(\"sqlite3\")` to read the mode and the last model from the one row of a chat's store that Cursor Agent keeps"),
    ("core/src/vendors/session_picks_read.rs", 1, "find", "`sqlite_json` runs `agents::on_path(\"sqlite3\")` to read OpenCode's database, read only: `newest_user_message` of this file asks it for the newest user message of a session, and `sessions::opencode_tail::rows_in` for the tail of one"),
    // b2799 (a new row, Windows only): a card that needs WSL says so only where no distribution is listed, which is asked of the `wsl.exe` that `agents::on_path` found, once. Mended to the new fact: the
    // same call also gives the list of the shells of a new tab its distributions (`os_shell::wsl`), from the `wsl.exe` that `agents::find` found, at most once a minute.
    ("core/src/vendors/windows.rs", 1, "find", "`ask_wsl_list` runs the `wsl.exe` that `agents::on_path` (the card) or `agents::find` (the list of shells) found, with `-l -q`, for no more than three seconds, to read the names of the distributions of WSL that are listed: what it prints is read and never run"),
    // build238 item 2 (a new row): the zip of a release is listed and opened by the `tar` of the system, by its own place (`/usr/bin/tar`, `System32\tar.exe` below `SystemRoot`).
    ("core/src/win_install/unzip.rs", 1, "root", "`run` runs the `tar` that `tar_program` names by its place, to list the names of the zip of a release (`-t`) and to open it into a folder of its own (`-x -k`), once the names have been read"),
    // build238 item 3 (a new row): a build that is staged is asked, before it is made current, which language it speaks (`--wire`) and which version it
    // is (`--version`). The program is the `cursio.exe` in the folder of that build under the install folder, which the update of the window passes.
    // build238 item 4 (a new row): `Restart to update` starts the small program that stands beside the folders of the builds, which starts the window of the build that `current` names.
    ("core/src/win_install/beside.rs", 1, "own", "`start_command` runs the small program `cursio-launch.exe` that stands beside the folders of the builds, at a way made from the program that is running (`current_exe`, by `install_around`), with no word: it starts the window of the new build and ends"),
    // A new row (the way back of `Session server` on Windows, as `mac_install::relaunch` has on a Mac): once the panes have ended and the window has quit, a helper opens Cursio again.
    ("core/src/win_install/reopen.rs", 1, "root", "`helper` makes the one start that `reopen` runs: the Windows PowerShell that `windows_powershell` names by its whole path below `SystemRoot`, with no profile and the fixed text `SCRIPT` (no word of anybody's in it), which waits for this process by its number and then runs the small program beside the builds (`Install::stub`, as `beside::start` does), both given in its environment and never in its text"),
    ("core/src/win_install/says.rs", 1, "caller", "`says` runs the staged `cursio.exe` that its caller passes (the file in the folder of the build, once its sum was checked and it was opened there), with `--wire` or `--version` and nothing else, and waits for its one line for no more than half a minute"),
    ("core/src/worktree.rs", 3, "git+root+shell", "`run` runs `disk::git()`, `try_clonefile` runs `/bin/cp`, and `run_setup` runs the project's setup line in the shell that `setup_shell` chose"),
];

/// Calls that the reader takes for the program and are a test: a file whose test module comes after strings that hold the source of other
/// languages (a `}` at the left edge ends the module for the reader). A row of this table is the number of calls the reader finds, less these;
/// a pardon that the file no longer needs is stale. (`program_doors_tests::NOT_CODE` says the same of the same file.)
const TAKEN_FOR_CODE: [(&str, usize); 1] = [("src/chat_ui/context.rs", 1)];

/// The lines of a file's program without the items that are for tests only: one that begins with `#[cfg(test)]` at the left edge goes, with the
/// attributes that follow and the item, to the first `}` that stands alone at the left edge (`code()` has taken out the modules of tests, which are
/// `mod NAME {` under any `#[cfg(...test...)]`, and the lines that are only comments). A function that is for tests and stands among the program
/// is what is left to take out here.
pub(crate) fn without_test_items(lines: &[String]) -> Vec<&str> {
    let opens = |line: &str| line.matches('{').count() > line.matches('}').count();
    let (mut kept, mut at) = (Vec::new(), 0);
    while at < lines.len() {
        if !lines[at].starts_with("#[cfg(test)]") {
            kept.push(lines[at].as_str());
            at += 1;
            continue;
        }
        at += 1;
        while at < lines.len() && lines[at].starts_with("#[") {
            at += 1;
        }
        let begins = lines.get(at).map_or("", String::as_str);
        at += 1;
        if opens(begins) {
            while at < lines.len() && lines[at] != "}" {
                at += 1;
            }
            at += 1;
        }
    }
    kept
}

/// How many times the program of these lines says `Command::new(` or `os_exec::command(`.
fn calls(lines: &[String]) -> usize {
    without_test_items(lines).iter().map(|line| line.matches("Command::new(").count() + line.matches("os_exec::command(").count()).sum()
}

/// The files that start programs, with how many calls each has: what `calls` finds, less what `TAKEN_FOR_CODE` says is a test. A pardon that is
/// stale is a fault of the table and is told in `wrong`.
fn found_calls(wrong: &mut Vec<String>) -> BTreeMap<String, usize> {
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for (file, lines) in code() {
        let here = calls(&lines);
        if here > 0 {
            found.insert(file, here);
        }
    }
    for (file, pardoned) in TAKEN_FOR_CODE {
        match found.get(file).copied() {
            Some(here) if here >= pardoned => {
                if here == pardoned {
                    found.remove(file);
                } else {
                    found.insert(file.to_string(), here - pardoned);
                }
            }
            other => wrong.push(format!("{file}: TAKEN_FOR_CODE says {pardoned} of its calls are a test, and the reader finds {}: take the pardon out", other.unwrap_or(0))),
        }
    }
    found
}

#[test]
fn every_program_that_is_started_has_a_row_that_says_where_it_comes_from_and_the_count_only_goes_down() {
    let mut wrong = Vec::new();
    let found = found_calls(&mut wrong);
    let mut seen: Vec<&str> = Vec::new();
    for (file, count, sources, why) in PROGRAMS {
        if seen.contains(file) {
            wrong.push(format!("{file}: is in the table twice"));
        }
        seen.push(file);
        for source in sources.split('+') {
            if !SOURCES.iter().any(|(name, _)| *name == source) {
                wrong.push(format!("{file}: the source `{source}` is not one of SOURCES ({})", SOURCES.map(|(name, _)| name).join(", ")));
            }
        }
        if why.split_whitespace().count() < 8 {
            wrong.push(format!("{file}: the row says where its programs come from in {} words: say which call starts what, in plain words", why.split_whitespace().count()));
        }
        match found.get(*file) {
            None => wrong.push(format!("{file}: the row says {count} calls and the file has none: take the row out")),
            Some(here) if here < count => wrong.push(format!("{file}: the file has {here} calls and the row says {count}: lower the number (the count only goes down)")),
            Some(here) if here > count => wrong.push(format!(
                "{file}: the file has {here} calls of `Command::new(` and the row says {count}: a program that is started needs its place in the row (which call, which of SOURCES, why that one runs), and the number is raised only for it"
            )),
            Some(_) => {}
        }
    }
    for (file, here) in &found {
        if !PROGRAMS.iter().any(|(row, ..)| row == file) {
            wrong.push(format!(
                "{file}: starts {here} program(s) by `Command::new(` and has no row in PROGRAMS: add one with how many, where each program comes from (one of SOURCES), and why that one is the one to run"
            ));
        }
    }
    assert!(wrong.is_empty(), "the list of programs that Cursio starts is not the table's:\n{}", wrong.join("\n"));
}

#[test]
fn the_count_reads_the_program_and_not_the_tests_wherever_they_stand() {
    let text = "fn run() {\n    Command::new(a);\n}\n#[cfg(test)]\nfn only_for_tests() {\n    Command::new(b);\n}\nfn after() {\n    std::process::Command::new(c);\n}\n\
                #[cfg(test)]\n#[allow(dead_code)]\nfn long_for_tests() {\n    Command::new(d);\n}\n// Command::new(e);\nfn last() { Command::new(f); Command::new(g); }\n\
                #[cfg(test)]\nuse std::process::Command;\nfn end() {\n    Command::new(h);\n    crate::os_exec::command(i);\n}\n";
    let lines: Vec<String> = text.lines().filter(|line| !line.trim_start().starts_with("//")).map(str::to_string).collect();
    assert_eq!(calls(&lines), 6, "a, c, f, g, h and i: an item for tests only goes where it stands, a comment says nothing, what follows is read, and `os_exec::command(` is a call too");
    assert!(SOURCES.iter().all(|(name, words)| !name.is_empty() && words.split_whitespace().count() >= 5));
    assert!(TAKEN_FOR_CODE.iter().all(|(file, _)| PROGRAMS.iter().any(|(row, ..)| row == file)), "a pardon is for a file that has a row");
}

/// The function of a file's program that holds the first call that starts a program: the last `fn NAME` that stands above the call, at any depth, so that a closure made inside it
/// is the function's own.
fn function_of_the_call(lines: &[String]) -> Option<String> {
    let mut current: Option<String> = None;
    for line in without_test_items(lines) {
        let mut text = line.trim_start();
        for prefix in ["pub(crate) ", "pub(super) ", "pub ", "async ", "const "] {
            text = text.strip_prefix(prefix).unwrap_or(text);
        }
        if let Some(rest) = text.strip_prefix("fn ") {
            current = Some(rest.chars().take_while(|ch| ch.is_alphanumeric() || *ch == '_').collect());
        }
        if line.contains("Command::new(") || line.contains("os_exec::command(") {
            return current;
        }
    }
    None
}

/// A row that names a function names the one that makes the call. The row of `session_picks_read.rs` said `newest_user_message` after the one call of that file had moved into the
/// `sqlite_json` that the readers of OpenCode's database share (b2529), so it sent a reader to a function that starts nothing.
#[test]
fn the_row_of_a_reader_of_an_agents_screen_names_the_function_that_starts_its_program() {
    let mut wrong = Vec::new();
    for file in ["core/src/vendors/session_picks_cursor.rs", "core/src/vendors/session_picks_read.rs"] {
        let lines = code().into_iter().find(|(name, _)| name == file).map(|(_, lines)| lines).unwrap_or_default();
        let Some(holder) = function_of_the_call(&lines) else {
            wrong.push(format!("{file}: no call that starts a program was found"));
            continue;
        };
        let why = PROGRAMS.iter().find(|(row, ..)| *row == file).map_or("", |row| row.3);
        if !why.starts_with(&format!("`{holder}` ")) {
            wrong.push(format!("{file}: the call stands in `{holder}`, and the row says: {why}"));
        }
    }
    assert!(wrong.is_empty(), "a row of PROGRAMS says which function starts the program:\n{}", wrong.join("\n"));
}

#[test]
fn the_function_of_a_call_is_the_last_one_above_it_and_a_closure_inside_it_is_its_own() {
    let text = "pub(crate) fn outer(a: u8) {\n    let ask = |x| {\n        crate::os_exec::command(x)\n    };\n}\nfn later() {\n    Command::new(b);\n}\n";
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    assert_eq!(function_of_the_call(&lines).as_deref(), Some("outer"));
    let after: Vec<String> = "fn only() {}\n#[cfg(test)]\nfn for_tests() {\n    Command::new(a);\n}\nfn real() {\n    Command::new(b);\n}\n".lines().map(str::to_string).collect();
    assert_eq!(function_of_the_call(&after).as_deref(), Some("real"), "an item for tests only is not read");
    assert_eq!(function_of_the_call(&["fn none() {}".to_string()]), None);
}
