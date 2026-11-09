//! The marks of the prompts of a real shell of this Windows (t3 of `build178_win_shell_panes`): a shell is started as a pane starts it, with what
//! `os_shell::prompt_marks` hands it, and what it gives is put into a grid as a pane puts it (`osc::advance`); the marks in the grid say where the
//! prompts are, which folder the shell was in at each and, for PowerShell, when each command began and ended (`cmd` has no hook for that). The
//! shell is typed a `cd` into a folder of the test's, so that the folder the marks say is told apart from the one it began in. No profile is read
//! and no AutoRun (`-NoProfile`, `/d`): what this laptop's own settings do is not what is tested, and nothing is written to a profile, a file or
//! the registry to make the marks (the scratch folder holds nothing but the two folders that the test made, and goes with the test).

use super::windows_tests::{patience, system32};
use super::*;
use crate::marks;
use crate::os_conpty::screen::Screen;
use crate::shellint::Plan;
use crate::testkit::scratch::Scratch;
use std::io::Write as _;
use std::path::Path;
use std::time::Instant;

/// Wide enough for the prompt of PowerShell with the long folder of a scratch folder in it, which a narrower screen folds.
const COLUMNS: u16 = 240;

/// A shell started as a pane starts it, and the grid of what it gives.
struct Pane {
    spawned: Spawned,
    screen: Screen,
}

impl Pane {
    /// `before` is what the shell is given in front of what the marks say (no profile, no AutoRun), `prompt` the `PROMPT` the person has.
    fn start(shell: &Path, before: &[&str], prompt: Option<&str>, folder: &Path) -> Pane {
        let shell = shell.to_string_lossy().into_owned();
        let marks = crate::os_shell::prompt_marks(&shell, prompt).unwrap_or_else(|| panic!("{shell} is given marks"));
        let plan = Plan { args: before.iter().map(|word| word.to_string()).chain(marks.args).collect(), env: marks.env, ..Plan::default() };
        let size = Size { cols: COLUMNS, rows: 30, cell_w: 8, cell_h: 16 };
        let spawned = spawn_shell(&shell, Some(folder), size, &[], false, &plan).unwrap_or_else(|error| panic!("{shell} did not start: {error}"));
        Pane { spawned, screen: Screen::new(usize::from(COLUMNS), 30, 1000) }
    }

    /// Reads what the shell gives into the grid until `done` says that what is waited for is there. The failure says what was waited for and what the
    /// screen has.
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

/// Two folders that the test made, with a blank in the name of each, and the scratch folder that holds them (taken away with the test).
fn two_folders(name: &str) -> (Scratch, std::path::PathBuf, std::path::PathBuf) {
    let scratch = Scratch::new(name);
    let (first, second) = (scratch.create().join("first folder"), scratch.path().join("second folder"));
    std::fs::create_dir_all(&first).expect("a folder is made in the scratch folder");
    std::fs::create_dir_all(&second).expect("a folder is made in the scratch folder");
    (scratch, first, second)
}

#[test]
fn a_powershell_pane_marks_its_prompts_its_folder_and_its_commands_and_after_cd_the_grid_shows_the_folder_the_marks_say() {
    let (_scratch, first, second) = two_folders("pane-marks-powershell");
    let mut pane = Pane::start(&system32(r"WindowsPowerShell\v1.0\powershell.exe"), &["-NoProfile"], None, &first);
    pane.until("a prompt that is marked and says the folder the shell began in", |screen| marked_in(screen, 1, &first));
    pane.type_in(&format!("cd '{}'\r", second.display()));
    pane.until("a second prompt, marked, in the folder that cd went to", |screen| marked_in(screen, 2, &second));
    let found = marks::marks(&pane.screen.term);
    // The prompt of the grid is the one of the folder that the mark of its row says.
    let row = pane.screen.row(found[1].line.0);
    let prompt = format!("PS {}> ", second.display());
    assert_eq!(row, prompt.trim_end(), "the row of the second mark is the prompt, which says the folder");
    assert_eq!(usize::from(found[1].column), prompt.chars().count(), "the mark says the command is typed where the prompt ends");
    // `cd` was a command: it began and it ended, with 0, and what said so is in the mark of the prompt it was typed at.
    assert!(found[0].started.is_some() && found[0].ended.is_some() && found[0].exit == Some(0), "{found:?}");
    assert!(is_folder(found[0].cwd.as_deref().unwrap_or_default(), &first), "the first prompt was in the folder it began in");
    assert_eq!((found[1].started, found[1].ended), (None, None), "the prompt that waits has run nothing");
    // A command that fails says so.
    pane.type_in("cmd /c exit 3\r");
    pane.until("a third prompt", |screen| marked_in(screen, 3, &second));
    let found = marks::marks(&pane.screen.term);
    assert_eq!(found[1].exit, Some(1), "{found:?}");
    assert!(found[1].started.is_some() && found[1].ended.is_some());
    // An empty line is no command, and says nothing of one.
    pane.type_in("\r");
    pane.until("a fourth prompt", |screen| marked_in(screen, 4, &second));
    let found = marks::marks(&pane.screen.term);
    assert_eq!((found[2].started, found[2].ended), (None, None), "{found:?}");
    pane.finish();
}

#[test]
fn a_cmd_pane_marks_its_prompts_and_its_folder_and_says_nothing_of_its_commands_which_cmd_cannot() {
    let (_scratch, first, second) = two_folders("pane-marks-cmd");
    let mut pane = Pane::start(&system32("cmd.exe"), &["/d"], Some("$P$G"), &first);
    pane.until("a prompt that is marked and says the folder the shell began in", |screen| marked_in(screen, 1, &first));
    pane.type_in(&format!("cd /d \"{}\"\r", second.display()));
    pane.until("a second prompt, marked, in the folder that cd went to", |screen| marked_in(screen, 2, &second));
    let found = marks::marks(&pane.screen.term);
    let row = pane.screen.row(found[1].line.0);
    assert_eq!(row, format!("{}>", second.display()), "the prompt is what the person's PROMPT says, with the marks round it");
    assert_eq!(usize::from(found[1].column), row.chars().count(), "the mark says the command is typed where the prompt ends");
    assert!(is_folder(found[0].cwd.as_deref().unwrap_or_default(), &first), "the first prompt was in the folder it began in");
    assert!(found.iter().all(|mark| mark.started.is_none() && mark.ended.is_none() && mark.exit.is_none()), "cmd has no hook for commands: {found:?}");
    pane.finish();
}

#[test]
fn a_pane_of_windows_is_handed_the_marks_of_its_shell_only_where_integration_is_on_and_the_path_goes_with_it() {
    let env = |plan: &Plan, name: &str| plan.env.iter().find(|(key, _)| key == name).map(|(_, value)| value.clone());
    let powershell = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
    let path = Some(r"C:\Cursio;C:\Windows".to_string());
    let on = crate::shellint::prepare_with(powershell, true, path.clone());
    assert_eq!(on.args[..3], ["-NoLogo", "-NoExit", "-Command"]);
    assert_eq!(env(&on, "PATH").as_deref(), Some(r"C:\Cursio;C:\Windows"));
    let off = crate::shellint::prepare_with(powershell, false, path.clone());
    assert_eq!(off, Plan { env: vec![("PATH".to_string(), r"C:\Cursio;C:\Windows".to_string())], ..Plan::default() }, "off: a shell as it always was, with the PATH");
    let cmd = crate::shellint::prepare_with(r"C:\Windows\System32\cmd.exe", true, path);
    assert!(cmd.args.is_empty());
    assert!(env(&cmd, "PROMPT").is_some_and(|prompt| prompt.starts_with("$E]133;A;cursio$E\\") && prompt.ends_with("$E]133;B;cursio$E\\")));
    // A shell that is none of the ones that have marks is started as it always was, and nothing is written to the disk to find that out: not the `bash.exe` of the
    // launcher of WSL, not a bash that has no folder to it, not a shell of another system. (Git Bash and WSL are given theirs from a folder of ours: `shellint`'s tests.)
    for other in [r"C:\Windows\System32\bash.exe", "bash", "/bin/zsh", "nu.exe"] {
        assert_eq!(crate::shellint::prepare_with(other, true, None), Plan::default(), "{other}");
    }
}
