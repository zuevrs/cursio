//! A pane of PowerShell as a person has one: started as a pane really starts it (the line that `shellint::prepare` gives, `-NoLogo -NoExit -Command` and the script of the
//! marks, and no `-NoProfile`, handed to `spawn_shell` as `spawn` does), so that the profile of the person is read in front of the marks. A profile that prints a line and changes the folder, one that
//! fails, one that sets its own `prompt` (a plain one, one that writes to the screen itself as it is called, and ones of more than one row), one that turns on strict mode and
//! stops at every error, one that locks the session into the constrained language, and a policy that lets no profile be read at all: what the pane shows of each, and whether
//! the marks of the prompts (`marks::marks`) are still said.
//!
//! The person here is made up. The shell is given a home of the test's own (`USERPROFILE`, with `APPDATA` and `LOCALAPPDATA` under it), which is where it looks for the profile
//! and where it keeps the history of the lines typed to it, so no file of a real person is read or written, and the execution policy is the one the test says: a shell that
//! another one starts is told the policy of that one by `PSExecutionPolicyPreference`, and the same variable tells it here. Nothing of Windows is set. A profile is written
//! where Windows PowerShell and PowerShell 7 each look, so the pane that this computer starts reads it, whichever that is. A policy that a group sets for the machine or the
//! person (`MachinePolicy`, `UserPolicy` of `Get-ExecutionPolicy -List`) outranks that variable, so on such a computer the tests that start a pane skip (`SKIPPED:`).

use super::windows_tests::patience;
use super::*;
use crate::marks;
use crate::os_conpty::screen::Screen;
use crate::testkit::scratch::Scratch;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

/// Wide enough that no line of an error or of a prompt with a long folder in it is folded.
const COLUMNS: u16 = 240;
const ROWS: u16 = 40;

/// The place of a person of the test: a home with a blank in its name, as one can have, and two folders for a shell to be in.
struct Home {
    _scratch: Scratch,
    user: PathBuf,
    start: PathBuf,
    elsewhere: PathBuf,
}

impl Home {
    fn new(name: &str) -> Home {
        let scratch = Scratch::new(name);
        let root = scratch.create().to_path_buf();
        let user = root.join("a person");
        let (start, elsewhere) = (root.join("start folder"), root.join("another folder"));
        for folder in [user.join("Documents"), user.join(r"AppData\Roaming"), user.join(r"AppData\Local"), start.clone(), elsewhere.clone()] {
            std::fs::create_dir_all(&folder).expect("a folder is made in the scratch folder");
        }
        Home { _scratch: scratch, user, start, elsewhere }
    }

    /// The same home with `text` as its profile (the one for this host and this person), written where each of the two PowerShells reads it. A byte order mark is in
    /// front, so that Windows PowerShell reads the file as UTF-8 and not in the code page of the computer.
    fn with_profile(self, text: &str) -> Home {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(text.as_bytes());
        for shell in ["WindowsPowerShell", "PowerShell"] {
            let folder = self.user.join("Documents").join(shell);
            std::fs::create_dir_all(&folder).expect("a folder is made in the scratch folder");
            std::fs::write(folder.join("Microsoft.PowerShell_profile.ps1"), &bytes).expect("the profile is written");
        }
        self
    }
}

/// The PowerShell that a pane starts for a person who has not set `SHELL`: the one that `os_shell::default_shell` finds, PowerShell 7 where this computer has it and Windows
/// PowerShell where it has not. Only a PowerShell reads a profile of PowerShell's. The `SHELL` of the process that runs the tests is not asked (a program that starts the tests
/// may have set it to any shell, and a pane of the person's own choice of another shell is not what these tests are about): the pane is started with this shell by `spawn_shell`,
/// which is what `spawn` does with the shell it has chosen. None where this computer has neither, and the test says so and does nothing.
fn powershell() -> Option<String> {
    let shell = crate::os_shell::default_shell().to_string_lossy().into_owned();
    let name = shell_file_name(&shell);
    let yes = name == "powershell" || name == "pwsh";
    if !yes {
        println!("SKIPPED: the first of the shells that a pane falls back to here is {shell}, which reads no profile of PowerShell's");
    }
    yes.then_some(shell)
}

/// The scopes of the execution policy that outrank the one `PSExecutionPolicyPreference` sets (`Process`): a policy that a group sets for the machine or for the person is the one that
/// wins, whatever a test says, and nothing a test does to its own shell changes it.
const OUTRANKING_SCOPES: [&str; 2] = ["MachinePolicy", "UserPolicy"];

/// What `Get-ExecutionPolicy -List` printed, as `Scope=Policy` lines (the names of the scopes and of the policies are not translated): the first scope that outranks the test's
/// that has a policy, said as `MachinePolicy is AllSigned`, and none where each of them is `Undefined`.
fn outranking(list: &str) -> Option<String> {
    list.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(scope, policy)| (scope.trim(), policy.trim()))
        .find(|(scope, policy)| OUTRANKING_SCOPES.contains(scope) && !policy.eq_ignore_ascii_case("Undefined"))
        .map(|(scope, policy)| format!("{scope} is {policy}"))
}

/// What `shell` says of its execution policy in each scope, one `Scope=Policy` line each, with no policy of a test's own in the way. The shell that a pane starts is the one that is
/// asked: Windows PowerShell and PowerShell 7 keep their policies apart.
fn policy_list(shell: &str) -> Option<String> {
    let script = "Get-ExecutionPolicy -List | ForEach-Object { $_.Scope.ToString() + '=' + $_.ExecutionPolicy.ToString() }";
    let output = std::process::Command::new(shell).args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script]).env_remove("PSExecutionPolicyPreference").output().ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// `powershell()` for a test that sets the execution policy of its pane and looks at what the policy lets through: none where a group policy of the machine outranks the one the
/// test sets (the shell would follow that one), and the test says so in a word and does nothing, as the other tests do for what a machine does not have.
fn powershell_that_follows_the_policy_of_the_test() -> Option<String> {
    static OUTRANKED: OnceLock<Option<String>> = OnceLock::new();
    let shell = powershell()?;
    match OUTRANKED.get_or_init(|| policy_list(&shell).and_then(|list| outranking(&list))) {
        Some(set) => {
            println!("SKIPPED: {set}, by a group policy, which outranks the policy that this test sets");
            None
        }
        None => Some(shell),
    }
}

/// A pane as the program starts one, and the grid of what it gives.
struct Pane {
    spawned: Spawned,
    screen: Screen,
}

impl Pane {
    /// The pane of `shell`, begun in `home.start`, with the shell integration on (the line that `shellint::prepare` gives, as `spawn` starts it), in the home of the test and under
    /// `policy` (the word of `Set-ExecutionPolicy`).
    fn start(shell: &str, home: &Home, policy: &str) -> Pane {
        let user = home.user.to_string_lossy().into_owned();
        let extra = [
            ("USERPROFILE", user.clone()),
            ("APPDATA", format!(r"{user}\AppData\Roaming")),
            ("LOCALAPPDATA", format!(r"{user}\AppData\Local")),
            ("PSExecutionPolicyPreference", policy.to_string()),
        ];
        let size = Size { cols: COLUMNS, rows: ROWS, cell_w: 8, cell_h: 16 };
        let plan = crate::shellint::prepare(shell, true);
        let spawned = spawn_shell(shell, Some(&home.start), size, &extra, false, &plan).unwrap_or_else(|error| panic!("the pane did not start: {error}"));
        Pane { spawned, screen: Screen::new(usize::from(COLUMNS), usize::from(ROWS), 1000) }
    }

    /// Reads what the shell gives into the grid until `done` says that what is waited for is there. The failure says what was waited for and what the screen has.
    fn until(&mut self, what: &str, done: impl Fn(&Screen) -> bool) {
        let deadline = Instant::now() + patience();
        let mut buffer = [0u8; 8192];
        loop {
            if done(&self.screen) {
                return;
            }
            assert!(Instant::now() < deadline, "no {what} within {:?}; the screen has:\n{}", patience(), self.screen.text());
            match self.spawned.master.read_timeout(&mut buffer, 100) {
                Some(0) => panic!("the shell ended before {what}; the screen has:\n{}", self.screen.text()),
                Some(count) => self.screen.feed(&buffer[..count]),
                None => {}
            }
        }
    }

    fn type_in(&self, text: &str) {
        let mut keyboard = &self.spawned.master;
        keyboard.write_all(text.as_bytes()).expect("the keys go in");
    }

    /// `exit`, and the shell ends with it (a shell that does not is ended by the drop, which kills it).
    fn finish(mut self) {
        self.type_in("exit\r");
        let deadline = Instant::now() + patience();
        loop {
            if self.spawned.child.try_wait().expect("the shell can be asked").is_some() {
                return;
            }
            assert!(Instant::now() < deadline, "the shell did not end after `exit`; the screen has:\n{}", self.screen.text());
            let mut buffer = [0u8; 8192];
            if let Some(count) = self.spawned.master.read_timeout(&mut buffer, 50).filter(|count| *count > 0) {
                self.screen.feed(&buffer[..count]);
            }
        }
    }
}

/// Whether the folder that a shell said is this one: Windows does not tell `C:\X` from `c:\x\`.
fn is_folder(said: &str, folder: &Path) -> bool {
    said.trim_end_matches('\\').eq_ignore_ascii_case(folder.to_string_lossy().trim_end_matches('\\'))
}

/// Whether the marks in the grid are exactly as many as `count`, the last of them in `folder`.
fn marked_in(screen: &Screen, count: usize, folder: &Path) -> bool {
    let found = marks::marks(&screen.term);
    found.len() == count && found.last().and_then(|mark| mark.cwd.as_deref()).is_some_and(|said| is_folder(said, folder))
}

/// The prompt that PowerShell draws where nobody has made another: `PS`, the folder and `>`, with no blank at the end (a row of the grid has none).
fn plain_prompt(folder: &Path) -> String {
    format!("PS {}>", folder.display())
}

/// What a command typed at the first prompt came to, as the mark of that prompt has it: it began, it ended, and with `exit`.
fn first_command_was_marked(pane: &Pane, exit: i32) {
    let found = marks::marks(&pane.screen.term);
    assert!(found[0].started.is_some() && found[0].ended.is_some() && found[0].exit == Some(exit), "the command typed at the first prompt is marked as run, ending with {exit}: {found:?}\n{}", pane.screen.text());
}

#[test]
fn the_start_line_of_a_pane_of_powershell_reads_the_profile_and_says_the_marks_after_it() {
    let Some(shell) = powershell() else {
        return;
    };
    let plan = crate::shellint::prepare(&shell, true);
    assert_eq!(plan.args[..3], ["-NoLogo", "-NoExit", "-Command"], "{:?}", plan.args);
    assert_eq!(plan.args.len(), 4, "the script of the marks is the one word after -Command: {:?}", plan.args);
    assert!(!plan.args.iter().any(|word| word.eq_ignore_ascii_case("-NoProfile")), "a pane of PowerShell reads the profile that the person has: {:?}", plan.args);
}

#[test]
fn a_profile_that_prints_a_line_and_changes_the_folder_is_read_before_the_marks_and_the_marks_say_the_folder_it_left_the_shell_in() {
    let Some(shell) = powershell_that_follows_the_policy_of_the_test() else {
        return;
    };
    let home = Home::new("profile-prints-a-line");
    let elsewhere = home.elsewhere.clone();
    let home = home.with_profile(&format!("Write-Host 'Привет из профиля'\r\nSet-Location -LiteralPath '{}'\r\n", elsewhere.display()));
    let mut pane = Pane::start(&shell, &home, "Unrestricted");
    pane.until("a prompt that is marked and says the folder the profile left the shell in", |screen| marked_in(screen, 1, &elsewhere));
    let found = marks::marks(&pane.screen.term);
    let (row, _) = pane.screen.find("Привет из профиля").unwrap_or_else(|| panic!("the line of the profile is on the screen:\n{}", pane.screen.text()));
    assert!(row < found[0].line.0, "the line of the profile is above the first prompt, which is on row {}; the screen has:\n{}", found[0].line.0, pane.screen.text());
    assert_eq!(pane.screen.row(found[0].line.0), plain_prompt(&elsewhere), "the prompt is the one of PowerShell, in the folder the profile went to");
    assert!(!pane.screen.text().contains("constrained language"), "a pane whose language is full says nothing of it:\n{}", pane.screen.text());
    pane.type_in("'typed after the profile'\r");
    pane.until("a second prompt, marked", |screen| marked_in(screen, 2, &elsewhere));
    first_command_was_marked(&pane, 0);
    pane.finish();
}

#[test]
fn a_profile_that_fails_says_so_where_the_pane_shows_it_and_the_marks_still_come() {
    let Some(shell) = powershell_that_follows_the_policy_of_the_test() else {
        return;
    };
    // What names an error in every language is the label of its identifier, which PowerShell does not translate.
    for (what, profile, said) in [("throws", "throw 'the profile says no'\r\n", "the profile says no"), ("does not parse", "if (\r\n", "FullyQualifiedErrorId")] {
        let home = Home::new("profile-fails").with_profile(profile);
        let mut pane = Pane::start(&shell, &home, "Unrestricted");
        pane.until(&format!("a prompt that is marked, after a profile that {what}"), |screen| marked_in(screen, 1, &home.start));
        let screen = pane.screen.text();
        assert!(screen.contains(said), "a profile that {what} is told on the screen ({said:?}):\n{screen}");
        let found = marks::marks(&pane.screen.term);
        assert_eq!(pane.screen.row(found[0].line.0), plain_prompt(&home.start), "a profile that {what}: the prompt is the one of PowerShell");
        assert_eq!(found[0].exit, None, "the failure of the profile is no command's end");
        pane.type_in("1 + 1\r");
        pane.until(&format!("a second prompt, marked, after a profile that {what}"), |screen| marked_in(screen, 2, &home.start));
        first_command_was_marked(&pane, 0);
        pane.finish();
    }
}

#[test]
fn a_profile_that_sets_its_own_prompt_keeps_it_and_the_marks_go_round_it() {
    let Some(shell) = powershell_that_follows_the_policy_of_the_test() else {
        return;
    };
    let home = Home::new("profile-prompt").with_profile("function prompt { 'MY-PROMPT> ' }\r\n");
    let mut pane = Pane::start(&shell, &home, "Unrestricted");
    pane.until("a prompt that is marked, in the folder the pane began in", |screen| marked_in(screen, 1, &home.start));
    let found = marks::marks(&pane.screen.term);
    assert_eq!(pane.screen.row(found[0].line.0), "MY-PROMPT>", "the prompt the profile made is the one that is drawn");
    assert_eq!(usize::from(found[0].column), "MY-PROMPT> ".chars().count(), "the mark says the command is typed where that prompt ends");
    assert_eq!(found[0].up, 0);
    pane.type_in("'typed at the prompt of the profile'\r");
    pane.until("a second prompt, marked", |screen| marked_in(screen, 2, &home.start));
    first_command_was_marked(&pane, 0);
    pane.type_in("cmd /c exit 3\r");
    pane.until("a third prompt, marked", |screen| marked_in(screen, 3, &home.start));
    let found = marks::marks(&pane.screen.term);
    assert_eq!(found[1].exit, Some(1), "a command that fails is marked as one that failed: {found:?}");
    assert_eq!(pane.screen.row(found[2].line.0), "MY-PROMPT>", "the prompt of the profile is drawn again at each prompt");
    pane.finish();
}

#[test]
fn a_profile_whose_prompt_writes_to_the_screen_itself_has_its_prompt_marked_where_it_ends() {
    let Some(shell) = powershell_that_follows_the_policy_of_the_test() else {
        return;
    };
    let profile = "function prompt {\r\n    Write-Host '[12:00] ' -NoNewline -ForegroundColor Green\r\n    'MY> '\r\n}\r\n";
    let home = Home::new("profile-prompt-writes").with_profile(profile);
    let mut pane = Pane::start(&shell, &home, "Unrestricted");
    pane.until("a prompt that is marked, in the folder the pane began in", |screen| marked_in(screen, 1, &home.start));
    let found = marks::marks(&pane.screen.term);
    assert_eq!(pane.screen.row(found[0].line.0), "[12:00] MY>", "the prompt is what the profile writes and what it returns");
    assert_eq!(usize::from(found[0].column), "[12:00] MY> ".chars().count(), "the mark says the command is typed where the whole prompt ends");
    assert_eq!(found[0].up, 0, "the prompt is one row, whatever part of it was written before the mark that says where it begins");
    pane.type_in("'typed after a prompt that writes'\r");
    pane.until("a second prompt, marked", |screen| marked_in(screen, 2, &home.start));
    first_command_was_marked(&pane, 0);
    pane.finish();
}

/// What a pane of PowerShell says, once, when its language does not let the marks run.
const CONSTRAINED: &str = "this PowerShell cannot run Cursio's marks (constrained language): the Thread's command rows and the folder follow stay quiet in this pane";

#[test]
fn a_profile_that_locks_the_session_into_the_constrained_language_leaves_a_prompt_with_no_marks_no_error_and_one_quiet_line_that_says_why() {
    let Some(shell) = powershell_that_follows_the_policy_of_the_test() else {
        return;
    };
    let home = Home::new("profile-constrained").with_profile("$ExecutionContext.SessionState.LanguageMode = 'ConstrainedLanguage'\r\n");
    let mut pane = Pane::start(&shell, &home, "Unrestricted");
    let prompt = plain_prompt(&home.start);
    pane.until("the prompt of PowerShell", |screen| screen.text().lines().any(|row| row == prompt));
    pane.type_in("$ExecutionContext.SessionState.LanguageMode\r");
    // The row of the first prompt has the typed line after it, so the second prompt is a row of the prompt alone, below the one that says the language.
    pane.until("the language mode, and a prompt after it", |screen| {
        let rows: Vec<String> = screen.text().lines().map(str::to_string).collect();
        rows.iter().position(|row| row == "ConstrainedLanguage").is_some_and(|at| rows[at + 1..].contains(&prompt))
    });
    let screen = pane.screen.text();
    assert!(screen.lines().any(|row| row == "ConstrainedLanguage"), "the profile did lock the session:\n{screen}");
    assert!(!screen.contains("FullyQualifiedErrorId"), "the script of the marks does nothing in that language and no error comes of it:\n{screen}");
    assert!(marks::marks(&pane.screen.term).is_empty(), "no prompt is marked in a session that may not call methods:\n{screen}");
    // What it cannot do it says: one quiet line, once for the pane, above the first prompt.
    let rows: Vec<&str> = screen.lines().collect();
    let said: Vec<usize> = rows.iter().enumerate().filter(|(_, row)| **row == CONSTRAINED).map(|(at, _)| at).collect();
    assert_eq!(said.len(), 1, "the line that says why is on the screen once:\n{screen}");
    assert!(rows.iter().position(|row| *row == prompt).is_some_and(|first| said[0] < first), "and above the first prompt:\n{screen}");
    pane.finish();
}

#[test]
fn which_policy_lets_the_profile_be_read_is_the_policy_of_the_shell_and_the_marks_come_either_way() {
    let Some(shell) = powershell_that_follows_the_policy_of_the_test() else {
        return;
    };
    for (policy, read) in [("Restricted", false), ("AllSigned", false), ("RemoteSigned", true), ("Unrestricted", true), ("Bypass", true)] {
        let home = Home::new("profile-policy").with_profile("Write-Host 'LINE-OF-THE-PROFILE'\r\n");
        let mut pane = Pane::start(&shell, &home, policy);
        pane.until(&format!("a prompt that is marked, under {policy}"), |screen| marked_in(screen, 1, &home.start));
        let screen = pane.screen.text();
        assert_eq!(screen.contains("LINE-OF-THE-PROFILE"), read, "under {policy} the profile is{} read:\n{screen}", if read { "" } else { " not" });
        assert_eq!(screen.contains("UnauthorizedAccess"), !read, "under {policy} the shell {} of a profile that it may not run:\n{screen}", if read { "says nothing" } else { "tells" });
        pane.type_in("'typed under a policy'\r");
        pane.until(&format!("a second prompt, marked, under {policy}"), |screen| marked_in(screen, 2, &home.start));
        first_command_was_marked(&pane, 0);
        pane.finish();
    }
}

#[test]
fn a_profile_that_turns_on_strict_mode_and_stops_at_every_error_has_its_prompts_marked_and_no_error_of_the_marks() {
    let Some(shell) = powershell_that_follows_the_policy_of_the_test() else {
        return;
    };
    // Two lines that people keep in a profile: a variable that was never set is an error, and any error ends what runs. The prompt and the line that is read are functions that run under both.
    let home = Home::new("profile-strict").with_profile("Set-StrictMode -Version Latest\r\n$ErrorActionPreference = 'Stop'\r\n");
    let mut pane = Pane::start(&shell, &home, "Unrestricted");
    pane.until("a prompt that is marked, in the folder the pane began in", |screen| marked_in(screen, 1, &home.start));
    let found = marks::marks(&pane.screen.term);
    assert_eq!(pane.screen.row(found[0].line.0), plain_prompt(&home.start), "the prompt is the one of PowerShell");
    pane.type_in("'typed in strict mode'\r");
    pane.until("a second prompt, marked", |screen| marked_in(screen, 2, &home.start));
    first_command_was_marked(&pane, 0);
    pane.type_in("Get-Item -LiteralPath 'there is no such file for the test'\r");
    pane.until("a third prompt, marked", |screen| marked_in(screen, 3, &home.start));
    let found = marks::marks(&pane.screen.term);
    assert_eq!(found[1].exit, Some(1), "a command that fails is marked as one that failed: {found:?}");
    let screen = pane.screen.text();
    assert!(screen.contains("there is no such file for the test"), "the error of the command is told:\n{screen}");
    assert!(!screen.contains("__cursio"), "no variable of the script of the marks is told of as one that is not set:\n{screen}");
    pane.finish();
}

#[test]
fn a_profile_whose_prompt_says_the_marks_of_another_terminal_has_each_prompt_marked_once_and_by_the_marks_of_the_pane() {
    let Some(shell) = powershell_that_follows_the_policy_of_the_test() else {
        return;
    };
    // The prompt that the documents of other terminals give for PowerShell: it ends the last command, begins its prompt, says its folder and ends its prompt, each with an escape of its own
    // (no `cursio` in any of them), all in the one text that it returns.
    let profile = concat!(
        "function prompt {\r\n",
        "    $esc = [string][char]27\r\n",
        "    $esc + ']133;D;0' + $esc + '\\' + $esc + ']133;A' + $esc + '\\' + $esc + ']9;9;' + (Get-Location).ProviderPath + $esc + '\\' + 'THEIR-PROMPT> ' + $esc + ']133;B' + $esc + '\\'\r\n",
        "}\r\n"
    );
    let home = Home::new("profile-prompt-marks-of-its-own").with_profile(profile);
    let mut pane = Pane::start(&shell, &home, "Unrestricted");
    pane.until("a prompt that is marked, in the folder the pane began in", |screen| marked_in(screen, 1, &home.start));
    let found = marks::marks(&pane.screen.term);
    assert_eq!(pane.screen.row(found[0].line.0), "THEIR-PROMPT>", "the prompt is the one of the profile");
    assert_eq!(usize::from(found[0].column), "THEIR-PROMPT> ".chars().count(), "the command is typed where the prompt ends");
    pane.type_in("'typed after a prompt that has marks of its own'\r");
    pane.until("a second prompt, marked, and only that one", |screen| marked_in(screen, 2, &home.start));
    first_command_was_marked(&pane, 0);
    pane.type_in("cmd /c exit 3\r");
    pane.until("a third prompt, marked", |screen| marked_in(screen, 3, &home.start));
    let found = marks::marks(&pane.screen.term);
    assert_eq!(found[1].exit, Some(1), "a command that fails is marked as one that failed, and the `0` that the prompt of the profile says does not stand in its place: {found:?}");
    pane.finish();
}

#[test]
fn a_profile_whose_prompt_is_more_than_one_row_is_marked_from_its_first_row_and_the_command_is_typed_where_the_last_row_ends() {
    let Some(shell) = powershell_that_follows_the_policy_of_the_test() else {
        return;
    };
    // The prompts that themes give: a row of its own above the one the command is typed on, and an empty row in front of it. Each is the one text that the prompt returns.
    for (what, profile, rows, typed_at) in [
        ("two rows", "function prompt { \"THE-FIRST-ROW`r`nTHE-SECOND> \" }\r\n", ["THE-FIRST-ROW", "THE-SECOND>"], "THE-SECOND> "),
        ("an empty row first", "function prompt { \"`r`nTHE-ONLY> \" }\r\n", ["", "THE-ONLY>"], "THE-ONLY> "),
    ] {
        let home = Home::new("profile-prompt-rows").with_profile(profile);
        let mut pane = Pane::start(&shell, &home, "Unrestricted");
        pane.until(&format!("a prompt that is marked, of {what}"), |screen| marked_in(screen, 1, &home.start));
        let found = marks::marks(&pane.screen.term);
        let at = found[0].line.0;
        assert_eq!(found[0].up, 1, "{what}: the prompt began one row above the one it ends on:\n{}", pane.screen.text());
        assert_eq!(usize::from(found[0].column), typed_at.chars().count(), "{what}: the command is typed where the last row of the prompt ends");
        assert_eq!((pane.screen.row(at - 1), pane.screen.row(at)), (rows[0].to_string(), rows[1].to_string()), "{what}: the rows of the prompt");
        pane.type_in("'typed after a prompt of more rows'\r");
        pane.until(&format!("a second prompt, marked, of {what}"), |screen| marked_in(screen, 2, &home.start));
        first_command_was_marked(&pane, 0);
        assert_eq!(marks::marks(&pane.screen.term)[1].up, 1, "{what}: the prompt is as many rows each time");
        pane.finish();
    }
}

#[test]
fn a_policy_that_a_group_sets_outranks_the_one_of_a_test_and_a_policy_of_a_scope_below_it_does_not() {
    let list = |machine: &str, user: &str, process: &str, current: &str, local: &str| format!("MachinePolicy={machine}\r\nUserPolicy={user}\r\nProcess={process}\r\nCurrentUser={current}\r\nLocalMachine={local}\r\n");
    assert_eq!(outranking(&list("Undefined", "Undefined", "Undefined", "Undefined", "RemoteSigned")), None, "a computer that no group governs");
    assert_eq!(outranking(&list("Undefined", "Undefined", "Bypass", "Restricted", "AllSigned")), None, "the scopes that the policy of a test is above, or is");
    assert_eq!(outranking(&list("AllSigned", "Undefined", "Undefined", "Undefined", "Undefined")).as_deref(), Some("MachinePolicy is AllSigned"));
    assert_eq!(outranking(&list("Undefined", "RemoteSigned", "Bypass", "Undefined", "Undefined")).as_deref(), Some("UserPolicy is RemoteSigned"), "a person's group, and the policy of the test in its own scope");
    assert_eq!(outranking(&list("Bypass", "Restricted", "Undefined", "Undefined", "Undefined")).as_deref(), Some("MachinePolicy is Bypass"), "the machine's comes first");
    assert_eq!(outranking("MachinePolicy = Unrestricted\nProcess=Undefined\n").as_deref(), Some("MachinePolicy is Unrestricted"), "blanks round the sign, and lines that end with no carriage return");
    assert_eq!(outranking(""), None, "nothing said");
    assert_eq!(outranking("PowerShell could not be started\nMachinePolicy\n"), None, "lines that are no scope with a policy");
}

#[test]
fn the_shell_lists_its_policy_in_the_five_scopes_by_name_as_the_skip_reads_them() {
    let Some(shell) = powershell() else {
        return;
    };
    let list = policy_list(&shell).expect("the shell can be asked its policy");
    let scopes: Vec<&str> = list.lines().filter_map(|line| line.split_once('=')).map(|(scope, _)| scope.trim()).collect();
    assert_eq!(scopes, ["MachinePolicy", "UserPolicy", "Process", "CurrentUser", "LocalMachine"], "the list is:\n{list}");
}
