//! The tests of `pack_hunt_followups_places_pc`: the rows that the whole-file hunt of the places saw and left (b3050 to b3054 and b3056). Each test names
//! the fault it is red for at the base of the pack; the ones that pin what a Mac and a Linux always did say so.
//!
//! Nothing here starts a clone or a fetch, opens a window, or runs a program of the person's: what is proved of git is the list of its arguments, and what
//! is proved of a status line runs a line of the test's own through the shell that the code picks.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::config::key_modes::KeyModes;
use crate::os_shell::Dialect;
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;
use crate::testkit::{slack_below, slack_for};
use crate::{accounts, config, config_edit, handoff, install, limits, plugin_cmd, plugin_install};

// ---- b3050: the hand-over and the first message are spelt for the shell of the tab ----------------------------------------------------------------

/// A first message with an apostrophe, a space and a drive letter in it: the words that a hand-off sends when the brief is kept in a file of a person called O'Brien.
const FIRST_MESSAGE: &str = "Read the brief in C:\\Users\\O'Brien\\my proj\\brief.md. It's yours.";

/// A real folder to start an agent in, whose name has a space and an apostrophe in it (and, on Windows, the drive letter that the temporary folder begins with).
fn a_home_with_an_apostrophe_and_a_space() -> (Scratch, PathBuf) {
    let scratch = Scratch::new("places o'brien home");
    let home = scratch.create().to_path_buf();
    (scratch, home)
}

#[test]
fn a_hand_over_typed_into_sh_is_in_single_quotes_with_the_apostrophe_written_out_of_them_as_it_always_was() {
    // A pin, green at the base: sh is the spelling that every line of the hand-off had.
    let (_kept, home) = a_home_with_an_apostrophe_and_a_space();
    let _pin = crate::testkit::procinfo::pin_home_in_test(home.clone());
    let command = handoff::command_kept_in_for(Dialect::Posix, "omp", &home);
    let folder = home.display().to_string().replace('\'', "'\\''");
    assert_eq!(command, format!("omp '--cwd={folder}'"), "omp would work in /tmp with no flag, and the word is one word");
    let line = handoff::terminal_with_prompt_for(Dialect::Posix, Product::Omp, &command, FIRST_MESSAGE).expect("sh has a spelling of every text");
    assert_eq!(line, format!("{command} 'Read the brief in C:\\Users\\O'\\''Brien\\my proj\\brief.md. It'\\''s yours.'"));
}

#[test]
fn a_hand_over_typed_into_powershell_writes_an_apostrophe_twice_and_not_the_way_of_sh() {
    let (_kept, home) = a_home_with_an_apostrophe_and_a_space();
    let _pin = crate::testkit::procinfo::pin_home_in_test(home.clone());
    let command = handoff::command_kept_in_for(Dialect::PowerShell, "omp", &home);
    let folder = home.display().to_string().replace('\'', "''");
    assert_eq!(command, format!("omp '--cwd={folder}'"), "a `'` in a word in `'` is `''` in PowerShell; `'\\''` is the end of the line there");
    let line = handoff::terminal_with_prompt_for(Dialect::PowerShell, Product::Omp, &command, FIRST_MESSAGE).expect("PowerShell has a spelling of a message of one line");
    assert_eq!(line, format!("{command} 'Read the brief in C:\\Users\\O''Brien\\my proj\\brief.md. It''s yours.'"));
    assert!(!line.contains("'\\''"), "no sh quoting is left in the line: {line}");
}

#[test]
fn a_hand_over_typed_into_cmd_is_in_double_quotes_for_a_name_with_a_space_and_an_apostrophe() {
    let (_kept, home) = a_home_with_an_apostrophe_and_a_space();
    let _pin = crate::testkit::procinfo::pin_home_in_test(home.clone());
    let command = handoff::command_kept_in_for(Dialect::Cmd, "omp", &home);
    assert_eq!(command, format!("omp \"--cwd={}\"", home.display()), "cmd has the double quote only: a single quote is a letter of the word there");
    let line = handoff::terminal_with_prompt_for(Dialect::Cmd, Product::Omp, &command, FIRST_MESSAGE).expect("cmd has a spelling of a message with no double quote in it");
    assert_eq!(line, format!("{command} \"Read the brief in C:\\Users\\O'Brien\\my proj\\brief.md. It's yours.\""));
}

#[test]
fn a_first_message_that_powershell_and_cmd_have_no_spelling_of_is_not_typed_and_sh_takes_it_as_it_always_did() {
    let two_lines = "first line\nit's the second";
    assert_eq!(
        handoff::terminal_with_prompt_for(Dialect::PowerShell, Product::Claude, "claude", two_lines),
        None,
        "a line break is a key to the line editor of PowerShell: nothing is typed"
    );
    assert_eq!(handoff::terminal_with_prompt_for(Dialect::Cmd, Product::Claude, "claude", two_lines), None);
    assert_eq!(handoff::terminal_with_prompt_for(Dialect::Cmd, Product::Claude, "claude", "say \"hi\""), None, "cmd has no spelling of a double quote");
    assert_eq!(
        handoff::terminal_with_prompt_for(Dialect::Posix, Product::Claude, "claude", two_lines).as_deref(),
        Some("claude 'first line\nit'\\''s the second'"),
        "sh keeps the line break inside its quotes"
    );
}

#[test]
fn a_tool_titled_edit_with_a_path_of_windows_is_listed_as_touched_where_a_backslash_is_a_separator() {
    let listed = handoff::path_of_edit("edit", "Edit C:\\proj\\Makefile", &[]);
    if cfg!(windows) {
        assert_eq!(listed.as_deref(), Some("C:\\proj\\Makefile"), "`os_paths::looks_like_a_path` is the one rule of what a place looks like, and a `\\` is a separator on Windows");
    } else {
        assert_eq!(listed, None, "a Unix reads a backslash as a letter of a name, so there `C:\\proj\\Makefile` is a name with no place in it");
    }
    // What it always took: a `/` or a `.` in the last word.
    assert_eq!(handoff::path_of_edit("edit", "Edit src/Makefile", &[]).as_deref(), Some("src/Makefile"));
    assert_eq!(handoff::path_of_edit("write", "Write notes.md", &[]).as_deref(), Some("notes.md"));
    assert_eq!(handoff::path_of_edit("edit", "Edit Makefile", &[]), None);
    assert_eq!(handoff::path_of_edit("read", "Read C:\\proj\\Makefile", &[]), None, "a read changes no file");
}

#[test]
fn an_agent_start_does_not_put_the_prompt_in_the_line_on_windows_where_the_shell_may_not_be_sh() {
    // A pin, green at the base, for the other caller of `handoff::shell_word` that the row names: `agent start` types a first message in sh's spelling, and so it is not
    // done where the pane's shell may be PowerShell or `cmd` (that call of `control.rs` is PASS: nothing there is spelt for sh on a Windows).
    assert_eq!(crate::control::prompt_goes_in_the_line(false, false, true), !cfg!(windows));
}

/// The system folder of this Windows (`C:\Windows\System32`), where `SystemRoot` says it is.
#[cfg(windows)]
fn system_dir() -> PathBuf {
    std::env::var_os("SystemRoot").map(PathBuf::from).filter(|root| root.is_absolute()).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32")
}

/// The Windows PowerShell (5.1) that every Windows has, by its whole path: a test starts no program by its bare name.
#[cfg(windows)]
fn windows_powershell() -> PathBuf {
    system_dir().join("WindowsPowerShell").join("v1.0").join("powershell.exe")
}

/// What `shell` prints on its standard output for `line`, started the way the code starts the line of a person (`os_shell::command_args` and `push_line`). What it says on its error
/// output is not read, so a line that it cannot parse prints nothing.
#[cfg(windows)]
fn printed_by(shell: &Path, line: &str) -> String {
    let mut process = crate::os_exec::command(shell);
    process.args(crate::os_shell::command_args(shell));
    crate::os_shell::push_line(&mut process, shell, line);
    let output = process.stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().expect("the shell of the system starts");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

#[cfg(windows)]
#[test]
fn the_line_that_is_spelt_for_powershell_reaches_a_program_there_as_the_one_message_it_was_and_the_line_of_sh_does_not() {
    // Proved on the real Windows PowerShell and not on the spelling alone: a function that has the agent's name prints the first word it is given, in brackets. A person called O'Brien is in the
    // path of the brief, and sh spells that `O'\''Brien`, which ends the quote in PowerShell: the first word is cut at the apostrophe (seen on this laptop: `[Read the brief in C:\Users\O]`, and
    // the rest of the path comes as words of its own), or a ParserError where the line is longer, and the agent does not get the brief that it is told to read.
    let powershell = windows_powershell();
    let stand_in = "function claude { param([string]$first) [Console]::Out.Write('[' + $first + ']') }; ";
    let own = handoff::terminal_with_prompt_for(Dialect::PowerShell, Product::Claude, "claude", FIRST_MESSAGE).expect("PowerShell has a spelling of a message of one line");
    assert_eq!(printed_by(&powershell, &format!("{stand_in}{own}")), format!("[{FIRST_MESSAGE}]"), "{own}");
    let sh = handoff::terminal_with_prompt_for(Dialect::Posix, Product::Claude, "claude", FIRST_MESSAGE).expect("sh has a spelling of every text");
    assert_ne!(printed_by(&powershell, &format!("{stand_in}{sh}")), format!("[{FIRST_MESSAGE}]"), "{sh}");
}

// ---- b3051: the person's own status line, and a setup line, are run in the shell that reads them -------------------------------------------------

#[test]
fn a_line_that_begins_in_quotes_is_called_in_powershell_and_every_other_line_is_as_it_was() {
    let quoted = "\"C:\\Windows\\System32\\cmd.exe\" /c echo hello";
    for shell in ["C:\\Program Files\\PowerShell\\7\\pwsh.exe", "C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe"] {
        let shell = Path::new(shell);
        assert_eq!(limits::spelt_for(shell, quoted), format!("& {quoted}"), "a string and then words is no command to PowerShell: the call operator makes it one");
        assert_eq!(limits::spelt_for(shell, "'C:\\a b\\c.exe' --x"), "& 'C:\\a b\\c.exe' --x");
        assert_eq!(limits::spelt_for(shell, "  \"C:\\a b\\c.exe\" --x"), "& \"C:\\a b\\c.exe\" --x", "the spaces before it are not part of the line");
        assert_eq!(limits::spelt_for(shell, "C:\\tools\\c.exe --x"), "C:\\tools\\c.exe --x", "a line that begins with a word is read as it is");
        assert_eq!(limits::spelt_for(shell, "echo hello"), "echo hello");
        assert_eq!(limits::spelt_for(shell, "& 'C:\\a b\\c.exe' --x"), "& 'C:\\a b\\c.exe' --x", "a line that calls already is not called twice");
    }
    for shell in ["C:\\Windows\\System32\\cmd.exe", "C:\\Program Files\\Git\\bin\\bash.exe", "/bin/sh", "/bin/zsh"] {
        assert_eq!(limits::spelt_for(Path::new(shell), quoted), quoted, "{shell} reads a quoted program as it is");
    }
}

#[test]
fn the_bash_of_git_for_windows_is_found_beside_git_and_the_one_of_the_system_folder_is_never_taken() {
    let root = Scratch::new("places-git-bash");
    root.create();
    let touch = |file: &Path| {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, b"").unwrap();
    };
    // The setup of Git for Windows: `cmd\git.exe`, and `bin\bash.exe` (the one a person starts) and `usr\bin\bash.exe` (the one it is made of) below the same root.
    let git = root.join("Git").join("cmd").join("git.exe");
    touch(&git);
    assert_eq!(limits::git_bash_beside(&git), None, "no bash beside it, no bash");
    let inner = root.join("Git").join("usr").join("bin").join("bash.exe");
    touch(&inner);
    assert_eq!(limits::git_bash_beside(&git), Some(inner), "`usr\\bin` is looked in too");
    let outer = root.join("Git").join("bin").join("bash.exe");
    touch(&outer);
    assert_eq!(limits::git_bash_beside(&git), Some(outer.clone()), "`bin` first");
    // The git of the other setup, `mingw64\bin\git.exe`, is two folders deeper in the same root.
    let deeper = root.join("Git").join("mingw64").join("bin").join("git.exe");
    touch(&deeper);
    assert_eq!(limits::git_bash_beside(&deeper), Some(outer.clone()));
    // The system folder has a `bash.exe` that starts WSL: a git that is there has none of Git's beside it.
    let system = root.join("Windows").join("System32");
    touch(&system.join("bash.exe"));
    touch(&system.join("git.exe"));
    assert_eq!(limits::git_bash_beside(&system.join("git.exe")), None, "a bash that stands in a folder with a git is not for that: only `bin` and `usr\\bin` of the root above `cmd` are");
}

#[test]
fn the_bash_that_claude_code_is_told_of_comes_first_where_it_is_a_file() {
    let root = Scratch::new("places-claude-bash");
    root.create();
    let told = root.join("elsewhere").join("bash.exe");
    std::fs::create_dir_all(told.parent().unwrap()).unwrap();
    std::fs::write(&told, b"").unwrap();
    let git = root.join("Git").join("cmd").join("git.exe");
    std::fs::create_dir_all(git.parent().unwrap()).unwrap();
    std::fs::write(&git, b"").unwrap();
    let beside = root.join("Git").join("bin").join("bash.exe");
    std::fs::create_dir_all(beside.parent().unwrap()).unwrap();
    std::fs::write(&beside, b"").unwrap();
    let git = git.as_path();
    assert_eq!(limits::claude_bash_in(Some(told.clone().into_os_string()), Some(git)), Some(told), "what the variable names is the shell of Claude Code");
    assert_eq!(limits::claude_bash_in(Some(root.join("gone").join("bash.exe").into_os_string()), Some(git)), Some(beside.clone()), "a name that is no file is passed by");
    assert_eq!(limits::claude_bash_in(Some(OsString::new()), Some(git)), Some(beside), "an empty variable names nothing");
    assert_eq!(limits::claude_bash_in(None, None), None, "no variable and no git: no Git Bash, and the caller goes on with the shell of the pane");
}

/// A line that goes on for half a minute in sh, PowerShell and cmd alike, with no network: the loopback address is pinged.
fn a_line_that_does_not_end() -> &'static str {
    if cfg!(windows) { "ping -n 30 127.0.0.1" } else { "sleep 30" }
}

#[test]
fn a_status_line_that_never_ends_is_given_up_when_its_time_is_over_and_a_line_that_ends_is_read_as_before() {
    let began = Instant::now();
    let printed = limits::run_original_within(a_line_that_does_not_end(), b"{}", slack_for(Duration::from_millis(500)));
    assert_eq!(printed, None, "a line that is given up is no line: the bar says the limits");
    let waited = began.elapsed();
    assert!(
        waited < slack_below(Duration::from_secs(15), Duration::from_secs(28)),
        "the wait was the line's own half minute and not the limit: {waited:?}"
    );
    let hello = limits::run_original_within("echo hello", b"{}", slack_for(Duration::from_secs(30))).expect("a line that ends is read");
    assert!(String::from_utf8_lossy(&hello).contains("hello"), "{hello:?}");
}

#[cfg(windows)]
#[test]
fn a_status_line_that_begins_in_quotes_prints_in_windows_powershell_with_the_call_operator_before_it_and_nothing_without_it() {
    // The row's own example, on the real Windows PowerShell: what the person wrote for a bash is a string and then words there.
    let powershell = windows_powershell();
    let line = format!("\"{}\" /c echo hello", system_dir().join("cmd.exe").display());
    assert_eq!(printed_by(&powershell, &line), "", "a string and then words: the ParserError of PowerShell, and nothing is printed");
    assert_eq!(printed_by(&powershell, &limits::spelt_for(&powershell, &line)), "hello", "{line}");
}

#[cfg(windows)]
#[test]
fn a_status_line_that_is_written_for_bash_is_run_by_the_bash_that_is_found_where_this_pc_has_one() {
    // The way that the line of Claude Code takes: the file that `CLAUDE_CODE_GIT_BASH_PATH` names, else the Git for Windows that stands beside the `git` that is found. A PC that has neither (the git of Scoop
    // is a shim, and has no bash beside it) has no bash to run the line in, and it goes to the shell of the pane, which the tests above prove: there is nothing to prove here then, and the test passes.
    let Some(bash) = limits::claude_bash_in(std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH"), crate::disk::git().as_deref()) else { return };
    // `$BASH_VERSION` is a variable of bash and of no other shell: it begins with a digit there, and PowerShell prints nothing for a variable that is not there.
    let printed = limits::run_original_within("echo $BASH_VERSION", b"{}", slack_for(Duration::from_secs(30))).expect("a line that ends is read");
    let printed = String::from_utf8_lossy(&printed).trim().to_string();
    assert!(printed.starts_with(|letter: char| letter.is_ascii_digit()), "{} printed {printed:?}", bash.display());
}

// ---- b3052: the plugin installer's git has no credential helper on Windows ---------------------------------------------------------------------------

#[test]
fn the_git_of_the_plugin_installer_is_told_to_have_no_credential_helper_on_windows_and_a_unix_keeps_the_helper_of_its_system() {
    // The list of arguments, never a run: a clone or a fetch reaches a remote, and the helper that this guards against opens a window.
    let on_windows = plugin_install::git_leading_args(true);
    assert!(on_windows.windows(2).any(|pair| pair == ["-c", "credential.helper="]), "the empty value clears the list of helpers, the system's too: {on_windows:?}");
    // What was there stays, in its order, before it.
    assert_eq!(&on_windows[..2], ["-c".to_string(), format!("core.hooksPath={}", crate::os_paths::null_device())]);
    assert!(on_windows.iter().any(|arg| arg == "core.fsmonitor=false") && on_windows.iter().any(|arg| arg == "protocol.file.allow=always"));
    let on_a_unix = plugin_install::git_leading_args(false);
    assert!(!on_a_unix.iter().any(|arg| arg.starts_with("credential.")), "a Unix has no helper that opens a window: {on_a_unix:?}");
    // The command that is built for a run has them in front of what was asked for, and is not run here.
    let git = PathBuf::from(if cfg!(windows) { "C:\\tools\\git.exe" } else { "/tools/git" });
    let command = plugin_install::git_command(&git, &std::collections::BTreeMap::new(), &["clone", "--depth", "1", "https://example.invalid/x.git", "dest"], None);
    let args: Vec<String> = command.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect();
    let asked = args.iter().position(|arg| arg == "clone").expect("what was asked for is there");
    let has_helper_cleared = args[..asked].windows(2).any(|pair| pair == ["-c", "credential.helper="]);
    assert_eq!(has_helper_cleared, cfg!(windows), "{args:?}");
    assert_eq!(args[asked..], ["clone", "--depth", "1", "https://example.invalid/x.git", "dest"]);
}

// ---- b3053: the installer writes a settings file of an agent as it was -------------------------------------------------------------------------------

/// The change that the installer makes to a settings file of Claude Code: a hook of Cursio's.
fn install_a_hook(path: &Path) -> Result<install::Wrote, String> {
    let hook = serde_json::json!({ "type": "command", "command": "\"$CURSIO_BIN\" hook claude" });
    install::rewrite(path, |text| install::hooks_add_matching(text, "claude", &["Stop"], &hook, None).map(|added| added.map(|(text, _)| text)))
}

#[test]
fn a_number_that_a_json_file_cannot_hold_as_it_was_stops_the_installer_before_it_writes_the_file_again() {
    let dir = Scratch::new("places-big-number");
    dir.create();
    let path = dir.join("settings.json");
    let before = "{\n  \"theme\": \"dark\",\n  \"lastSeenId\": 123456789012345678901234567890,\n  \"ratio\": 0.12345678901234567890123\n}\n";
    std::fs::write(&path, before).unwrap();
    let wrote = install_a_hook(&path);
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.contains("123456789012345678901234567890") && after.contains("0.12345678901234567890123"), "the numbers are as they were, or the file is not written: {after}");
    let said = wrote.expect_err("a file that cannot be written as it was is not written");
    assert!(said.contains("number") && said.contains("nothing was changed"), "{said}");
    assert_eq!(after, before, "the file is as it was");
    assert!(!crate::install::backup_path(&path).exists(), "no copy is made of a file that was not changed");
}

#[test]
fn the_numbers_that_a_json_file_does_hold_as_they_were_do_not_stop_the_installer() {
    let dir = Scratch::new("places-fine-numbers");
    dir.create();
    let path = dir.join("settings.json");
    // The ends of i64 and u64, a short float, one with an exponent, a negative one, and a long number that is a string and no number.
    let before = "{\"a\": 9223372036854775807, \"b\": 18446744073709551615, \"c\": 0.1, \"d\": 1.5e3, \"e\": -42, \"f\": \"12345678901234567890123\", \"g\": [1, 2.25]}";
    std::fs::write(&path, before).unwrap();
    let wrote = install_a_hook(&path);
    assert!(wrote.is_ok(), "{wrote:?}");
    let after: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(after["a"].as_i64(), Some(i64::MAX));
    assert_eq!(after["b"].as_u64(), Some(u64::MAX));
    assert_eq!(after["f"], "12345678901234567890123");
    assert!(after["hooks"]["Stop"].is_array(), "the hook is in");
}

#[cfg(windows)]
#[test]
fn a_settings_file_that_is_hidden_and_system_is_still_hidden_and_system_when_the_installer_has_written_it() {
    use std::io::Write as _;
    use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    let dir = Scratch::new("places-attributes");
    dir.create();
    let path = dir.join("settings.json");
    {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).attributes(HIDDEN | SYSTEM).open(&path).unwrap();
        file.write_all(b"{\"theme\": \"dark\"}\n").unwrap();
    }
    let kept = |path: &Path| std::fs::metadata(path).unwrap().file_attributes() & (HIDDEN | SYSTEM);
    assert_eq!(kept(&path), HIDDEN | SYSTEM, "the test's own file has both");
    let wrote = install_a_hook(&path);
    assert!(matches!(wrote, Ok(install::Wrote::Changed { .. })), "{wrote:?}");
    assert_eq!(kept(&path), HIDDEN | SYSTEM, "the new file has what the old one had, and not the Archive alone");
    assert!(std::fs::read_to_string(&path).unwrap().contains("hook claude"), "and it is the new text");
}

// ---- b3054: four stale words -----------------------------------------------------------------------------------------------------------------------

#[test]
fn the_help_of_account_and_plugin_names_the_folder_that_the_system_has_for_cursios_settings() {
    for (windows, folder, separator) in [(false, "~/.config/cursio", '/'), (true, "%APPDATA%\\cursio", '\\')] {
        let account = accounts::usage_on(windows);
        let plugin = plugin_cmd::usage_on(windows);
        let below = |names: &str| format!("{folder}{separator}{}", names.replace('/', &separator.to_string()));
        assert!(account.contains(&format!("create {}", below("accounts/<agent>/<profile>/"))), "{account}");
        assert!(plugin.contains(&format!("the plugins in {}, and how each stands", below("plugins"))), "{plugin}");
        // Mended to the words that `plugin new` has with three templates: the folder is still named the way of the system.
        assert!(plugin.contains(&format!("scaffold a new plugin in {}: ", below("plugins/ID"))), "{plugin}");
        assert!(plugin.contains(&format!("A plugin is a folder in {} with a plugin.toml and a", below("plugins/<id>"))), "{plugin}");
        if windows {
            assert!(!account.contains("~/.config") && !plugin.contains("~/.config"), "a Mac's place is not said to a PC");
        } else {
            assert!(!account.contains("%APPDATA%") && !plugin.contains("%APPDATA%"), "a PC's place is not said to a Mac or a Linux");
        }
    }
}

#[test]
fn the_column_of_a_mistake_counts_the_letters_of_the_line_and_not_its_bytes() {
    // `ключ ` is five letters and ten bytes: the `=` after it is the sixth letter of its line, and the editor says column 6.
    let text = "a = 1\nключ = 2\n";
    let at = text.find("= 2").unwrap();
    assert_eq!(config::place_in(text, at), (2, 6), "counted in letters, from 1");
    assert_eq!(config::place_in(text, 0), (1, 1));
    assert_eq!(config::place_in("é\nab", 3), (2, 1), "the first letter of a line is column 1, whatever stands before the line");
    assert_eq!(config::place_in("ab", 99), (1, 3), "a place past the end is the end");
    // The text of a mistake in a config says the same column: the one place of `config` counts for both.
    let broken = "name = \"x\"\ntitle = \"Привет\" = 1\n";
    let error = broken.parse::<toml_edit::DocumentMut>().expect_err("a value is missing");
    let at = error.span().expect("toml says where").start;
    let (line, column) = config::place_in(broken, at);
    let said = config_edit::apply(broken, &[]).expect_err("a file that is not TOML is not changed");
    assert!(said.contains(&format!("line {line}, column {column} (")), "{said}");
    let line_start = broken[..at].rfind('\n').map_or(0, |end| end + 1);
    assert_eq!(column, broken[line_start..at].chars().count() + 1, "{said}");
}

#[test]
fn the_notes_of_the_plugin_installer_do_not_say_that_the_hooks_path_is_a_unix_file() {
    let source = crate::testkit::tree::read("core/src/plugin_install.rs");
    assert!(!source.contains(&["core.hooksPath=", "/dev/null"].concat()), "the code gives git the null device of the system (`os_paths::null_device`), which is `NUL` on Windows");
}

// ---- b3056: three small ones of the places -------------------------------------------------------------------------------------------------------------

#[test]
fn a_layout_that_the_next_start_would_set_aside_for_its_size_is_not_written() {
    let dir = Scratch::new("places-state-cap");
    dir.create();
    let path = dir.join("state.json");
    let small = config::State { machines: vec!["a".to_string()], ..config::State::default() };
    small.save_to(&path).expect("a small layout is written");
    let before = std::fs::read(&path).unwrap();
    let too_big = config::State { machines: vec!["x".repeat(config::STATE_MOST_BYTES as usize + 1024)], ..config::State::default() };
    let wrote = too_big.save_to(&path);
    assert!(wrote.is_err(), "`load_from` moves a layout of more than STATE_MOST_BYTES aside at the next start, with the person's tabs in it");
    assert_eq!(std::fs::read(&path).unwrap(), before, "the file that was there, which is read, is as it was");
    small.save_to(&path).expect("a refusal leaves the next save as it was");
}

#[test]
fn a_mode_named_with_a_capital_that_is_not_ascii_is_found_in_any_case_as_the_twice_check_reads_it() {
    let text = "[[key_mode]]\nname = \"Работа\"\nkeys = { \"ctrl-a\" = \"copy\" }\n\n[[key_mode]]\nname = \"работа\"\n";
    let table: toml::Value = toml::from_str(text).unwrap();
    let modes = KeyModes::read(table.get("key_mode"));
    assert_eq!(modes.modes.len(), 1, "the twice-check lowers every letter, so the second is the first again: {:?}", modes.problems);
    assert!(modes.problems.iter().any(|problem| problem.contains("defined twice")), "{:?}", modes.problems);
    for asked in ["Работа", "работа", "РАБОТА"] {
        assert_eq!(modes.named(asked).map(|mode| mode.name.as_str()), Some("Работа"), "{asked} is the mode, as `key-mode:{asked}` says it");
    }
    assert!(modes.named("Другая").is_none());
}

// `NUL` is a device in every folder of Windows. It opens, and `metadata` of it is an error ("Incorrect function"), not a file that is_file calls a file: a guard of the form
// `metadata(path)` and `is_file` lets it by, and the open that follows fails in the words of the system.

#[cfg(windows)]
#[test]
fn a_config_is_not_saved_in_the_null_device_and_the_person_is_told_it_is_no_file_in_plain_words() {
    let dir = Scratch::new("places-nul-save");
    dir.create();
    let nul = dir.join("NUL");
    let saved = config_edit::save_in(&nul, &[config_edit::Change::SetPluginEnabled { id: "x".to_string(), enabled: true }]);
    let said = saved.expect_err("nothing is written to a device");
    assert!(said.contains("is not a file, so nothing is written to it"), "{said}");
    // Nothing was made in the folder, not a lock and not a piece.
    let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().map(|entry| entry.file_name()).collect();
    assert!(left.is_empty(), "{left:?}");
}

#[cfg(windows)]
#[test]
fn a_prompt_is_not_read_from_the_null_device_and_the_person_is_told_it_is_no_regular_file() {
    // `cursio library add prompt --file NUL`: the one reader of `--file`.
    let dir = Scratch::new("places-nul-read");
    dir.create();
    let read = crate::library_import::read_regular_capped(&dir.join("NUL"), 1000);
    let said = read.expect_err("a device is no text to read");
    assert!(said.contains("is not a regular file"), "{said}");
}

#[test]
fn a_file_that_is_not_there_and_a_file_that_is_are_no_devices() {
    // A pin, green at the base: the guard for a device does not stop a config that is made from the template, nor one that is there.
    let dir = Scratch::new("places-no-device");
    dir.create();
    let missing = dir.join("config.toml");
    assert!(!install::is_a_device_without_metadata(&missing));
    let saved = config_edit::save_in(&missing, &[config_edit::Change::SetPluginEnabled { id: "x".to_string(), enabled: true }]);
    assert!(saved.is_ok(), "{saved:?}");
    assert!(!install::is_a_device_without_metadata(&missing));
    assert!(!install::is_a_device_without_metadata(dir.path()), "a folder is no device (the guard of `save_in` says what it is)");
}

