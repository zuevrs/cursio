//! What `cursio doctor` says on Windows (`windows.rs`), read from plain facts so that it is held on every system, and the one thing that asks Windows.

use super::tests::facts;
use super::windows::{agents_found, not_yet, places, Facts, Shell, NOT_YET, RECYCLE_BIN, SHELLS_WITHOUT_MARKS, SHELLS_WITH_MARKS};
use super::{lines, render, Line, Mark};

/// A Windows where everything works, as `gather` would find it.
fn windows() -> Facts {
    Facts {
        exe: r"%LOCALAPPDATA%\Programs\Cursio\cursio.exe".into(),
        on_path: Some(r"%LOCALAPPDATA%\Programs\Cursio\cursio.exe".into()),
        data: (r"%LOCALAPPDATA%\cursio".into(), true),
        shell: Shell { program: r"C:\Windows\System32\cmd.exe".into(), is_there: true },
        console: Ok(()),
        job: Ok(()),
        agents: vec![
            ("claude".into(), r"%USERPROFILE%\.local\bin\claude.exe".into()),
            ("codex".into(), r"%APPDATA%\npm\codex.cmd".into()),
        ],
        git: Some(r"%ProgramFiles%\Git\cmd\git.exe".into()),
        hooks_silent: Vec::new(),
        posix_status_line: None,
        status_bash: None,
        wider_bash: None,
    }
}

/// The doctor's facts of a Windows machine: its places are named by their folders, and nothing of a Mac is in them.
fn on_windows(windows: Facts) -> super::Facts {
    let mut facts = facts();
    facts.windows = Some(windows);
    facts.config_path = r"%APPDATA%\cursio\config.toml".into();
    facts.claude.1 = r"%USERPROFILE%\.claude\settings.json".into();
    facts.codex.1 = r"%USERPROFILE%\.codex\hooks.json".into();
    facts.window_log.path = r"%LOCALAPPDATA%\cursio\window.log".into();
    // The browser that `cursio browser` runs there (`browser::win`), as a person reads a place.
    facts.browser = crate::browser_protocol::Standing::Ready {
        name: "Google Chrome".into(),
        path: std::path::PathBuf::from(r"%ProgramFiles%\Google\Chrome\Application\chrome.exe"),
    };
    facts.screen = None;
    facts
}

fn the<'a>(lines: &'a [Line], what: &str) -> &'a Line {
    lines.iter().find(|line| line.what == what).unwrap_or_else(|| panic!("no line for {what}:\n{}", render(lines).0))
}

#[test]
fn a_windows_that_works_says_where_cursio_writes_what_a_pane_starts_and_that_a_console_can_be_made() {
    let facts = on_windows(windows());
    let lines = lines(&facts);
    let (text, fine) = render(&lines);
    assert!(fine, "{text}");
    let command = the(&lines, "cursio command");
    assert_eq!(command.mark, Mark::Ok);
    assert!(command.says.contains(r"%LOCALAPPDATA%\Programs\Cursio\cursio.exe is on your PATH"), "{}", command.says);
    let data = the(&lines, "data folder");
    assert!(data.mark == Mark::Ok && data.says.starts_with(r"%LOCALAPPDATA%\cursio: "), "{}", data.says);
    let shell = the(&lines, "shell");
    assert!(shell.mark == Mark::Ok && shell.says.starts_with(r"C:\Windows\System32\cmd.exe: what a pane starts"), "{}", shell.says);
    let console = the(&lines, "pseudo-console");
    assert!(console.mark == Mark::Ok && console.says.contains("ConPTY"), "{}", console.says);
    assert_eq!(the(&lines, "pane programs").mark, Mark::Ok);
    // Six since t5 of build183 (git is the sixth, which Worktrees and Changes cannot do without), nine with the shells that have marks, the ones that have none and the Recycle Bin.
    assert_eq!(places(&windows()).len(), 9, "what Windows says in the place of the command lines: one line for each thing");
    // Nothing of a Mac is said: no folder to link into, no Applications folder, no `~`.
    for gone in ["sudo", "ln -sf", "/usr/local", "Applications", "~"] {
        assert!(!text.contains(gone), "{gone} in\n{text}");
    }
    // The browser is run there now (it was one of the things that were not): its line says which browser, as a place on Windows is read.
    let browser = the(&lines, "browser");
    assert_eq!(browser.mark, Mark::Ok);
    assert!(
        browser.says.starts_with(r"%ProgramFiles%\Google\Chrome\Application\chrome.exe, for `cursio browser`"),
        "{}",
        browser.says
    );
    assert!(lines.iter().all(|line| !line.what.contains("cursio browser")), "the browser is not among what is not there yet:\n{text}");
    // The marks of the shells are told by two lines, the shells that have them and the ones that have none, and the Recycle Bin by one; none of them says "not yet".
    assert!(lines.iter().all(|line| line.what != "shell integration"), "{text}");
    for (what, mark) in [("shells with marks", Mark::Ok), ("shells without marks", Mark::Off), ("recycle bin", Mark::Ok)] {
        assert_eq!(the(&lines, what).mark, mark, "{what}");
        assert!(!the(&lines, what).says.contains("not on Windows yet"), "{what}");
    }
    assert!(!text.contains("on for zsh"), "{text}");
    assert!(text.contains(r"%APPDATA%\cursio\config.toml") && text.contains(r"%USERPROFILE%\.claude\settings.json"), "{text}");
}

#[test]
fn the_shells_that_the_doctor_says_have_marks_are_given_them_and_the_ones_it_says_have_none_are_not() {
    use crate::os_shell::{prompt_marks, unix_marks};
    let marked = |shell: &str| prompt_marks(shell, None).is_some() || unix_marks(shell, r"C:\scripts", None).is_some();
    // The first line names five, as a person has them: PowerShell 7 and Windows PowerShell by their files, cmd, Git Bash by its place, WSL.
    for (shell, named) in [
        (r"C:\Program Files\PowerShell\7\pwsh.exe", "PowerShell 7"),
        (r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", "Windows PowerShell"),
        (r"C:\Windows\System32\cmd.exe", "cmd"),
        (r"C:\Program Files\Git\usr\bin\bash.exe", "Git Bash"),
        (r"C:\Windows\System32\wsl.exe", "WSL"),
    ] {
        assert!(marked(shell), "{shell} is given marks");
        assert!(SHELLS_WITH_MARKS.contains(named), "{named} is not in {SHELLS_WITH_MARKS}");
    }
    // The second names what is left, by the same names: none of it is given the marks.
    for (shell, named) in [
        ("nu.exe", "nu"),
        ("xonsh.exe", "xonsh"),
        ("bash", "a bash named without its folder"),
        (r"C:\Windows\System32\bash.exe", "the bash.exe in the folder of Windows, which is WSL's"),
        ("ubuntu.exe", "the launcher of a distribution such as ubuntu.exe"),
    ] {
        assert!(!marked(shell), "{shell} is given none");
        assert!(SHELLS_WITHOUT_MARKS.contains(named), "{named} is not in {SHELLS_WITHOUT_MARKS}");
    }
    assert!(SHELLS_WITHOUT_MARKS.contains("zsh or fish in WSL"), "WSL starts them as login shells and gives them no marks (`os_shell::WSL_START`)");
    // Nothing of a Mac is in the words, and no line says "yet" of what is done.
    for words in [SHELLS_WITH_MARKS, SHELLS_WITHOUT_MARKS, RECYCLE_BIN] {
        for mac in ["Mac", "macOS", "Apple", "Finder", "Trash", "Cmd", "Command", "Option", "Dock", "yet"] {
            assert!(!words.contains(mac), "{mac} in {words}");
        }
        assert!(!words.contains('\n') && words.is_ascii(), "one line: {words}");
    }
}

#[test]
fn docs_windows_says_the_same_of_the_shells_and_of_the_recycle_bin_as_the_doctor_does() {
    let doc = std::fs::read_to_string(crate::testkit::tree::root().join("docs").join("WINDOWS.md")).expect("docs/WINDOWS.md is there");
    let lines = places(&windows());
    for what in ["shells with marks", "shells without marks", "recycle bin"] {
        let line = the(&lines, what);
        let said = format!("- **{}**: {}", line.what, line.says);
        assert!(doc.lines().any(|row| row == said), "docs/WINDOWS.md has no line `{said}`");
    }
}

#[test]
fn a_cursio_that_the_path_does_not_have_is_told_with_the_file_to_run_and_is_nothing_to_put_right() {
    let mut windows = windows();
    windows.on_path = None;
    let lines = lines(&on_windows(windows));
    let command = the(&lines, "cursio command");
    assert_eq!(command.mark, Mark::Off);
    assert!(command.says.contains(r"run %LOCALAPPDATA%\Programs\Cursio\cursio.exe, or add its folder to your PATH"), "{}", command.says);
    // What is true of a pane now (`command_link::panes::exe_folder_in_front`): a pane finds `cursio` though a terminal outside does not.
    assert!(command.says.contains("a pane of Cursio has its folder first on its PATH"), "{}", command.says);
    assert!(render(&lines).1, "a window opened from the Start menu needs no command on the PATH");
}

#[test]
fn a_shell_that_is_not_there_and_a_console_that_cannot_be_made_are_something_to_put_right_in_words() {
    let mut windows = windows();
    windows.shell = Shell { program: r"C:\Tools\fish.exe".into(), is_there: false };
    windows.console = Err("the pseudo-console functions are not in this Windows".into());
    let lines = lines(&on_windows(windows));
    let shell = the(&lines, "shell");
    assert_eq!(shell.mark, Mark::Fix);
    // COMSPEC is no longer what a pane falls back to (PowerShell comes first, `os_shell::pane_shell`): the one thing that names a shell is SHELL.
    assert!(shell.says.contains(r"C:\Tools\fish.exe is not there") && shell.says.contains("set SHELL to a shell that is"), "{}", shell.says);
    assert!(!shell.says.contains("COMSPEC"), "{}", shell.says);
    let console = the(&lines, "pseudo-console");
    assert_eq!(console.mark, Mark::Fix);
    assert!(console.says.contains("the pseudo-console functions are not in this Windows") && console.says.contains("version 1809"), "{}", console.says);
    assert!(!render(&lines).1, "a pane that cannot start is something to put right");
}

#[test]
fn a_job_that_cannot_be_made_is_said_with_what_it_costs_and_stops_nothing() {
    let mut windows = windows();
    windows.job = Err("access is denied".into());
    let lines = lines(&on_windows(windows));
    let job = the(&lines, "pane programs");
    assert_eq!(job.mark, Mark::Off);
    assert!(job.says.contains("access is denied") && job.says.contains("ends its shell and not what the shell started"), "{}", job.says);
    assert!(render(&lines).1);
}

#[test]
fn a_pc_without_git_is_told_where_to_get_it_in_the_words_the_program_says_at_start_and_it_is_something_to_put_right() {
    let ok = lines(&on_windows(windows()));
    let there = the(&ok, "git");
    assert!(there.mark == Mark::Ok && there.says.starts_with(r"%ProgramFiles%\Git\cmd\git.exe: "), "{}", there.says);
    let mut without = windows();
    without.git = None;
    let missing = lines(&on_windows(without));
    let git = the(&missing, "git");
    assert_eq!(git.mark, Mark::Fix);
    assert_eq!(git.says, crate::win_git::missing_words(), "the doctor and the start say the same words");
    assert!(git.says.contains("https://git-scm.com/download/win") && git.says.contains("Worktrees and Changes"), "{}", git.says);
    assert!(!render(&missing).1, "Worktrees and Changes cannot work without it");
}

#[test]
fn a_folder_that_is_not_there_yet_is_off_and_not_wrong() {
    let mut windows = windows();
    windows.data.1 = false;
    let lines = lines(&on_windows(windows));
    let data = the(&lines, "data folder");
    assert_eq!(data.mark, Mark::Off);
    assert!(data.says.contains("not there yet"), "{}", data.says);
}

#[test]
fn a_pc_without_a_browser_is_told_the_ones_that_are_looked_for_and_how_to_name_one_in_the_words_of_windows_and_it_is_nothing_to_put_right() {
    let mut without = on_windows(windows());
    without.browser = crate::browser_protocol::Standing::NotFound;
    let lines = lines(&without);
    let browser = the(&lines, "browser");
    assert_eq!(browser.mark, Mark::Off);
    for named in ["Chrome", "Edge", "Brave", "Chromium", "Vivaldi", r"CURSIO_BROWSER=C:\path\to\msedge.exe"] {
        assert!(browser.says.contains(named), "{named} in {}", browser.says);
    }
    assert!(!browser.says.contains("/path"), "no path of a Unix in the words of Windows: {}", browser.says);
    assert!(render(&lines).1, "only `cursio browser` needs a browser: it is not something to put right");
    // A Mac and Linux keep the words that they had.
    let mut elsewhere = facts();
    elsewhere.browser = crate::browser_protocol::Standing::NotFound;
    assert!(the(&super::lines(&elsewhere), "browser").says.contains("CURSIO_BROWSER=/path says which"));
}

#[test]
fn a_windows_where_the_browser_is_not_turned_on_yet_says_so_in_plain_words_and_it_is_nothing_to_put_right() {
    // The line follows how the browser stands (`browser::standing`), the one answer that the card in Settings, the panel and the tools of an agent give,
    // so where it is not turned on yet on a Windows the line says that it comes in a later build, in those words.
    let mut not_yet = on_windows(windows());
    not_yet.browser = crate::browser_protocol::Standing::NotOnThisSystemYet;
    let lines = lines(&not_yet);
    let browser = the(&lines, "browser");
    assert!(browser.mark == Mark::Off && browser.says == "not on Windows yet: it comes in a later build", "{}", browser.says);
    assert!(render(&lines).1, "a browser that is not turned on yet is not something to put right");
}

#[test]
fn an_agent_is_told_with_the_file_that_was_found_for_it_on_windows_and_by_its_name_elsewhere() {
    let found = ["claude".to_string(), "codex".to_string(), "gemini".to_string()];
    assert_eq!(
        agents_found(&found, &windows()),
        r"claude (%USERPROFILE%\.local\bin\claude.exe), codex (%APPDATA%\npm\codex.cmd), gemini",
        "an agent that was found and has no file told is told by its name"
    );
    let mut on_windows = on_windows(windows());
    on_windows.found = vec!["claude".into(), "codex".into()];
    let lines = lines(&on_windows);
    assert_eq!(the(&lines, "coding agents").says, r"claude (%USERPROFILE%\.local\bin\claude.exe), codex (%APPDATA%\npm\codex.cmd)");
    let mut elsewhere = facts();
    elsewhere.found = vec!["claude".into(), "codex".into()];
    assert_eq!(the(&super::lines(&elsewhere), "coding agents").says, "claude, codex");
}

#[test]
fn what_does_not_work_on_windows_yet_is_a_line_each_and_nothing_to_put_right() {
    let lines = not_yet();
    assert_eq!(lines.len(), NOT_YET.len());
    let mut names = std::collections::HashSet::new();
    for line in &lines {
        assert_eq!(line.mark, Mark::Off, "{}", line.what);
        assert!(line.says.starts_with("not on Windows yet: "), "{}: {}", line.what, line.says);
        assert!(line.fix.is_none() && names.insert(line.what.clone()), "one line each: {}", line.what);
    }
    let (text, fine) = render(&super::lines(&on_windows(windows())));
    assert!(fine, "{text}");
    for row in NOT_YET {
        assert!(text.contains(row.what) && text.contains(row.says), "{} is not told:\n{text}", row.what);
    }
}

#[test]
fn the_list_does_not_say_that_a_hook_cannot_ask_which_program_started_it_for_it_asks_and_climbs() {
    // A hook finds its own parent in the list of the programs that Windows gives (`os_process::parent_id`) and walks up through it (`outside::find_agent` over `outside::processes`);
    // `procinfo::chain_tests` starts `cmd /c` inside `cmd /c` and walks up through both. The row that said it could not was stale (G22).
    for row in NOT_YET {
        assert!(row.what != "parent of a program", "`{}` is listed, and a hook asks which program started it on Windows: {}", row.what, row.says);
        assert!(!row.says.contains("which program started it"), "{}: {}", row.what, row.says);
    }
    let (text, _) = render(&super::lines(&on_windows(windows())));
    assert!(!text.contains("walk up to the agent above it"), "{text}");
}

#[test]
fn a_mac_and_linux_say_what_they_always_said() {
    let lines = lines(&facts());
    let text = render(&lines).0;
    for not_theirs in ["pseudo-console", "pane programs", "data folder", "not on Windows yet", "%APPDATA%"] {
        assert!(!text.contains(not_theirs), "{not_theirs} in\n{text}");
    }
    assert!(text.contains("browser"), "{text}");
    let theirs = facts();
    assert!(lines.contains(&super::command_line(&theirs.command)), "the line about the command is the one that it always was:\n{text}");
}

#[test]
fn the_verbs_that_are_refused_on_windows_are_the_ones_of_the_list_that_doctor_tells() {
    let verbs: Vec<&str> = NOT_YET.iter().filter_map(|row| row.verb).collect();
    // `browser` was one more and `app-server` another: they run on Windows now (`browser::win`, `codex_bridge::find_socket`), so they are not refused there and are not in the list that the doctor tells.
    assert_eq!(verbs, ["screen", "rail", "--voice"]);
    for row in NOT_YET.iter().filter(|row| row.verb.is_some()) {
        assert!(row.what.starts_with("cursio "), "{}", row.what);
    }
}

/// Every `.rs` file under `src` that is not a test's, as its name and what it holds.
fn sources(dir: &std::path::Path, found: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            sources(&path, found);
        } else if name.ends_with(".rs") && !name.contains("tests") && name != "os_pty.rs" {
            found.push((name, std::fs::read_to_string(&path).unwrap()));
        }
    }
}

/// Each thing that fails in words on Windows (what `os_pty::not_yet` is given) with the line of `NOT_YET` that tells of it.
const FAILS_IN_WORDS: &[(&str, &str)] = &[
    // The row `("starting the browser on pipes", "cursio browser")` was here. Mended to the new fact: the browser starts on its pipe on Windows now
    // (`browser::win`), so nothing fails with those words any more, and this list says so by not having them.
    ("a picture sent by shared memory", "pictures in memory"),
];

#[test]
fn every_thing_that_fails_in_words_on_windows_has_its_line_in_the_list() {
    let mut files = Vec::new();
    sources(&crate::testkit::tree::root().join("src"), &mut files);
    sources(&crate::testkit::tree::root().join("core/src"), &mut files);
    let mut said = Vec::new();
    for (name, text) in &files {
        for part in text.split("not_yet(\"").skip(1) {
            let phrase = &part[..part.find('"').expect("a phrase that ends")];
            let Some((_, what)) = FAILS_IN_WORDS.iter().find(|(said, _)| *said == phrase) else {
                panic!("{name} fails in words with `{phrase}`, and `cursio doctor` does not tell of it: add it to NOT_YET and to FAILS_IN_WORDS");
            };
            assert!(NOT_YET.iter().any(|row| row.what == *what), "`{phrase}` is told by `{what}`, which NOT_YET does not have");
            said.push(phrase.to_string());
        }
    }
    for (phrase, _) in FAILS_IN_WORDS {
        assert!(said.iter().any(|said| said == phrase), "`{phrase}` is listed, and nothing fails with it any more: take it out of both lists");
    }
}

#[cfg(windows)]
#[test]
fn asking_windows_makes_a_console_and_a_job_and_ends_them_at_once_and_finds_the_shell_and_the_agents_it_has() {
    let asked = super::windows::gather(&["cmd".to_string(), "no-such-agent-here".to_string()]).expect("Windows has something to say");
    assert_eq!(asked.console, Ok(()), "a pseudo-console can be made on the Windows that runs the tests");
    assert_eq!(asked.job, Ok(()));
    assert!(asked.shell.is_there, "{:?}", asked.shell);
    assert_eq!(asked.agents.len(), 1, "{:?}", asked.agents);
    assert!(asked.agents[0].1.to_lowercase().ends_with("cmd.exe"), "{:?}", asked.agents);
    let (text, _) = render(&lines(&on_windows(asked)));
    assert!(text.contains("pseudo-console") && text.contains("the system makes one (ConPTY)"), "{text}");
}

#[cfg(not(windows))]
#[test]
fn asking_a_mac_or_linux_has_nothing_of_windows_to_say() {
    assert_eq!(super::windows::gather(&["claude".to_string()]), None);
}

#[test]
fn hooks_that_are_silent_for_a_place_are_one_line_that_names_the_place_as_it_is_and_asks_nothing_of_the_person() {
    // Where the places are plain there is no such line, and what Windows says is the nine lines it was.
    let plain = lines(&on_windows(windows()));
    assert!(plain.iter().all(|line| line.what != "hooks outside a pane"), "{}", render(&plain).0);
    // One line for the two places that are in the way, written as they are: the mark that a shell reads for itself is in the words, which `%LOCALAPPDATA%` would have hidden.
    const BIN: &str = r"C:\Users\A&B\AppData\Local\Programs\Cursio\cursio.exe";
    const SOCKET: &str = r"C:\Users\A&B\AppData\Local\cursio\server.json";
    let marked = Facts { hooks_silent: vec![BIN.into(), SOCKET.into()], ..windows() };
    assert_eq!(places(&marked).len(), 10, "one line more, and one only, for both places");
    let all = lines(&on_windows(marked));
    let (text, fine) = render(&all);
    let line = the(&all, "hooks outside a pane");
    assert_eq!(line.mark, Mark::Off, "there is nothing that the person is told to put right in a hurry");
    assert!(fine, "the doctor does not fail for it:\n{text}");
    assert!(line.says.starts_with(&format!("silent for {BIN} and {SOCKET}: ")), "{}", line.says);
    assert!(line.says.contains("a terminal of your own, and not in a pane of Cursio"), "which agents are meant: {}", line.says);
    assert!(line.says.contains("an agent in a pane is not touched"), "which are not: {}", line.says);
    assert!(line.says.contains("CURSIO_HOME"), "what puts the server's file right: {}", line.says);
    assert!(!line.says.contains('\n') && !line.says.contains("Mac"), "{}", line.says);
    // Where only one is, only that one is named.
    let one = lines(&on_windows(Facts { hooks_silent: vec![SOCKET.into()], ..windows() }));
    assert!(the(&one, "hooks outside a pane").says.starts_with(&format!("silent for {SOCKET}: ")));
}

/// The places that the doctor calls silent are the places that the line of a hook is not written with: where it says none, the line that an agent is set to run has the part that
/// runs outside a pane, and where it says one, it has not.
#[cfg(windows)]
#[test]
fn the_doctor_calls_a_hook_silent_exactly_when_the_line_it_is_set_to_run_has_no_part_outside_a_pane() {
    let silent = crate::hooks::silent_places();
    let outside = crate::hooks::run_for("claude").contains("Test-Path -LiteralPath");
    assert_eq!(silent.is_empty(), outside, "{silent:?}");
}

/// A status line of the person's own that was written for bash.
const OWN_LINE: &str = "bash ~/.claude/statusline.sh";

#[test]
fn a_status_line_written_for_bash_where_no_bash_is_found_is_something_to_put_right_and_names_the_line_and_the_bash_to_name() {
    // No line, or a line for PowerShell: nothing is said, and Windows says the nine lines it was.
    let quiet = lines(&on_windows(windows()));
    assert!(quiet.iter().all(|line| line.what != "status line"), "{}", render(&quiet).0);
    assert_eq!(places(&windows()).len(), 9);
    for (written, told) in [(OWN_LINE, true), ("powershell -File x.ps1", false), ("pwsh -NoProfile -Command \"Get-Date | Out-String\"", false), ("sh -c 'echo hi'", true)] {
        let facts = Facts { posix_status_line: Some(written.to_string()).filter(|own| crate::limits::looks_posix(own)), ..windows() };
        let all = lines(&on_windows(facts));
        assert_eq!(all.iter().any(|line| line.what == "status line"), told, "{written}");
    }
    // A line written for bash and no bash found: one line more, to put right, with the line as the person wrote it.
    let facts = Facts { posix_status_line: Some(OWN_LINE.into()), ..windows() };
    assert_eq!(places(&facts).len(), 10, "one line more, and one only");
    let all = lines(&on_windows(facts));
    let (text, fine) = render(&all);
    let line = the(&all, "status line");
    assert_eq!(line.mark, Mark::Fix);
    assert!(!fine, "something to put right is not a doctor that is content:\n{text}");
    assert!(line.says.contains(OWN_LINE), "the line as the person wrote it: {}", line.says);
    assert!(!line.says.contains('\n'), "{}", line.says);
    let fix = line.fix.as_deref().expect("it says what puts it right");
    assert!(fix.contains("CLAUDE_CODE_GIT_BASH_PATH"), "the variable that Claude Code reads for its bash: {fix}");
    assert!(!fix.starts_with("setx"), "no bash was found, so there is no file to name: {fix}");
    // Where a wider look found one, the fix is a command that names it, with the file in quotes.
    const FOUND: &str = r"C:\Program Files\Git\bin\bash.exe";
    let named = lines(&on_windows(Facts { posix_status_line: Some(OWN_LINE.into()), wider_bash: Some(FOUND.into()), ..windows() }));
    assert_eq!(the(&named, "status line").fix.as_deref(), Some(format!("setx CLAUDE_CODE_GIT_BASH_PATH \"{FOUND}\"").as_str()));
}

#[test]
fn a_status_line_written_for_bash_where_a_bash_is_found_for_it_says_nothing() {
    let found = Facts { posix_status_line: Some(OWN_LINE.into()), status_bash: Some(r"C:\Program Files\Git\bin\bash.exe".into()), wider_bash: None, ..windows() };
    assert_eq!(places(&found).len(), 9, "the line runs in a bash: nothing is wrong");
    let all = lines(&on_windows(found));
    assert!(all.iter().all(|line| line.what != "status line"), "{}", render(&all).0);
}
