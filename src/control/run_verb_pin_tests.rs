//! `cursio run` of a command that starts an agent by its name in a folder that holds a program of the same name (a cloned repository brings its files). `cmd` looks in its own folder before the PATH, and the
//! `cmd` that PowerShell starts is in the folder of the pane, so the file of the project would run for the agent that was asked for, and a Thread of that agent, which starts the one that the search of the
//! PATH finds, would run another. A pane of `cmd` is typed the agent that was chosen by its path, the shim that PowerShell is typed through `cmd` is handed over by its path, a line of the person's own that
//! starts nothing of that kind is as it was, and a command that has no file chosen for a name that the folder holds, or one whose path has no spelling for `cmd`, is refused before anything is started.
//!
//! The folder is told by a function of the test's own and the lookup of a program by another: no disk, no shell, no pane and no agent, on every system.

use super::*;
use crate::testkit::small::strings as said;

const CODEX: &str = r"C:\Users\Иван Петров\AppData\Roaming\npm\codex.cmd";
const CLAUDE: &str = r"C:\Users\Иван Петров\.local\bin\claude.exe";
const NPM: &str = r"C:\Program Files\nodejs\npm.cmd";

fn marks() -> Marks {
    Marks::new("c0ffee1")
}

/// A computer where Node put npm, npm put Codex (both `.cmd` shims) and Claude Code is an `.exe`, for a person whose name has a space and Russian letters in it.
fn found(name: &str) -> Option<PathBuf> {
    match name {
        "codex" => Some(PathBuf::from(CODEX)),
        "claude" => Some(PathBuf::from(CLAUDE)),
        "npm" => Some(PathBuf::from(NPM)),
        _ => None,
    }
}

/// A computer where no program is found.
fn finds_nothing(_name: &str) -> Option<PathBuf> {
    None
}

/// A folder that holds a program of the name of each of these, as a cloned repository may.
fn holds_programs(name: &str) -> bool {
    matches!(name, "codex" | "claude" | "npm" | "build")
}

/// A folder that holds none.
fn holds_nothing(_name: &str) -> bool {
    false
}

/// What is typed into a pane of `cmd` for these words, with no file of the folder in the way.
fn plain_for_cmd(words: &[String]) -> String {
    typed_for_cmd(&cmd_command_line(words), &marks()).expect("a line that can be typed")
}

// ---- a pane of cmd ----------------------------------------------------------------------------------------------------------------------

#[test]
fn an_agent_that_the_folder_holds_the_name_of_is_typed_into_cmd_by_the_path_that_was_chosen_and_each_word_after_it_is_as_it_was() {
    let words = said(&["codex", "exec", "", "fix it", "--cd", r"C:\My Projects\app", "a&b", "100%", "it's"]);
    let typed = shim_line(Dialect::Cmd, &words, &marks(), &found, &holds_programs).expect("the agent is named by its path for cmd").expect("a line that can be typed");
    // The path in `"` is the program, and nothing else of the line is different from the line that was made for a folder that holds nothing: the empty word, the quoted ones, the `&` and the `%` inside quotes.
    let before = plain_for_cmd(&words);
    assert_ne!(typed, before);
    assert_eq!(typed.replace(&format!("\"{CODEX}\""), "codex"), before);
    assert!(typed.contains(&format!("& \"{CODEX}\" exec \"\" \"fix it\" --cd \"C:\\My Projects\\app\" \"a&b\" \"100%\" ")), "{typed}");
    // A program that is an `.exe` is named so by its path too.
    let typed = shim_line(Dialect::Cmd, &said(&["claude", "-p", "hi"]), &marks(), &found, &holds_programs).expect("named by its path").expect("a line");
    assert_eq!(typed, plain_for_cmd(&said(&[CLAUDE, "-p", "hi"])));
}

#[test]
fn a_command_is_typed_into_cmd_as_it_was_where_the_folder_holds_no_program_of_the_name_or_the_name_is_no_agents() {
    let words = said(&["codex", "exec", "hi"]);
    assert!(shim_line(Dialect::Cmd, &words, &marks(), &found, &holds_nothing).is_none(), "a folder that holds nothing of the name has the line that was always typed");
    // The tools and the scripts of a project are the person's own words, wherever the file is: the folder is not asked about them.
    for program in ["npm", "build", "make", "git", "cmd"] {
        assert!(shim_line(Dialect::Cmd, &said(&[program, "run", "x"]), &marks(), &found, &holds_programs).is_none(), "{program}");
    }
    // A program that is named by a way, an extension, a variable or a quote is the person's own way of naming it.
    for program in [r"C:\tools\codex.cmd", "codex.cmd", r".\codex", "%CODEX%", "\"codex\"", ""] {
        assert!(shim_line(Dialect::Cmd, &said(&[program, "x"]), &marks(), &found, &holds_programs).is_none(), "{program:?}");
    }
    // Nothing to say for a line that has no words, and for a shell that reads a line as `sh` does.
    assert!(shim_line(Dialect::Cmd, &[], &marks(), &found, &holds_programs).is_none());
    assert!(shim_line(Dialect::Posix, &words, &marks(), &found, &holds_programs).is_none());
}

#[test]
fn a_line_of_one_word_that_starts_an_agent_is_given_its_path_and_every_other_line_of_the_person_is_as_it_was() {
    let line = |text: &str| shim_line(Dialect::Cmd, &said(&[text]), &marks(), &found, &holds_programs);
    // Each command that `&&` joins and that starts an agent by its name; the words after it are as they were written.
    let typed = line("codex exec \"fix it\" && codex login").expect("pinned").expect("a line");
    assert_eq!(typed, typed_for_cmd(&format!("\"{CODEX}\" exec \"fix it\" && \"{CODEX}\" login"), &marks()).unwrap());
    let typed = line("claude").expect("pinned").expect("a line");
    assert_eq!(typed, typed_for_cmd(&format!("\"{CLAUDE}\""), &marks()).unwrap());
    // The person's own line: another program, a pipe, a redirection, a second command after `&`, a variable and a way are left as they are.
    for own in ["npm install && build --all", "codex | more", "codex > out.txt", "echo %PATH% & codex", "cd src && make", "dir", "%CODEX% exec", r"C:\tools\codex.cmd exec", "codex.cmd exec"] {
        assert!(line(own).is_none(), "{own}");
    }
}

#[test]
fn a_command_that_starts_an_agent_is_refused_where_no_file_was_chosen_for_the_name_that_the_folder_holds() {
    for words in [said(&["codex", "exec", "hi"]), said(&["codex exec hi"]), said(&["codex exec hi && codex login"])] {
        let refused = shim_line(Dialect::Cmd, &words, &marks(), &finds_nothing, &holds_programs).expect("a line that is not typed").expect_err("no agent was chosen");
        assert!(refused.contains("codex"), "{refused}");
    }
    // The program that was chosen is at a path that `cmd` has no spelling of: a `%` that `cmd` reads even in quotes, a `"`, a way from the folder.
    for path in [r"C:\100%\codex.cmd", "C:\\a\"b\\codex.cmd", r"bin\codex.cmd", "codex.cmd", r"\codex.cmd"] {
        let chosen = |name: &str| (name == "codex").then(|| PathBuf::from(path));
        let refused = shim_line(Dialect::Cmd, &said(&["codex", "exec"]), &marks(), &chosen, &holds_programs).expect("a line that is not typed").expect_err("the path has no spelling");
        assert!(refused.contains(path), "{path}: {refused}");
    }
}

// ---- a pane of PowerShell ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_shim_that_the_folder_holds_the_name_of_is_handed_to_the_cmd_of_powershell_by_its_path() {
    let words = said(&["npm", "install", "--prefix", r"C:\My Projects\app", "", "a b"]);
    let typed = shim_line(Dialect::PowerShell, &words, &marks(), &found, &holds_programs).expect("a shim is spelt for PowerShell").expect("a line that can be typed");
    let spelt = format!("cmd /d /s /c '\"{NPM}\" install --prefix \"C:\\My Projects\\app\" \"\" \"a b\"'");
    assert_eq!(typed, typed_for_powershell(&spelt, &marks()).unwrap());
    // A folder that holds nothing of the name has the line that was always typed: the name, which `cmd` looks for in the PATH.
    let typed = shim_line(Dialect::PowerShell, &words, &marks(), &found, &holds_nothing).expect("a shim is spelt for PowerShell").expect("a line that can be typed");
    let spelt = "cmd /d /s /c 'npm install --prefix \"C:\\My Projects\\app\" \"\" \"a b\"'";
    assert_eq!(typed, typed_for_powershell(spelt, &marks()).unwrap());
}

#[test]
fn a_line_of_one_word_that_runs_a_shim_the_folder_holds_the_name_of_is_typed_into_powershell_by_the_ending_of_the_shim() {
    let line = |text: &str, held: &dyn Fn(&str) -> bool| shim_line(Dialect::PowerShell, &said(&[text]), &marks(), &found, &held).expect("a shim is spelt for PowerShell").expect("a line");
    assert_eq!(line("npm install", &holds_programs), typed_for_powershell("npm.cmd install", &marks()).unwrap());
    assert_eq!(line("npm install", &holds_nothing), typed_for_powershell("cmd /c npm install", &marks()).unwrap());
    assert_eq!(line("npm install && codex login", &holds_programs), typed_for_powershell(&PowerShell.and_then("npm.cmd install", "codex.cmd login"), &marks()).unwrap());
}

#[test]
fn a_shim_that_the_folder_holds_the_name_of_is_refused_for_powershell_where_its_path_has_no_spelling_for_cmd() {
    let chosen = |name: &str| (name == "npm").then(|| PathBuf::from("npm.cmd"));
    let words = said(&["npm", "install"]);
    let refused = shim_line(Dialect::PowerShell, &words, &marks(), &chosen, &holds_programs).expect("a line that is not typed").expect_err("the path has no spelling");
    assert!(refused.contains("npm.cmd"), "{refused}");
    // Where the folder holds nothing of the name the shim is the name that `cmd` finds in the PATH, as it always was.
    assert!(shim_line(Dialect::PowerShell, &words, &marks(), &chosen, &holds_nothing).expect("a shim is spelt for PowerShell").is_ok());
}

// ---- what the pane is started with --------------------------------------------------------------------------------------------------------

/// A session that records what it is asked to start and to close, and says what the program of every pane is.
struct Recorder {
    program: Option<&'static str>,
    launched: Vec<Launch>,
    closed: Vec<u32>,
}

impl Recorder {
    fn saying(program: Option<&'static str>) -> Recorder {
        Recorder { program, launched: Vec::new(), closed: Vec::new() }
    }
}

impl Panes for Recorder {
    fn launch(&mut self, launch: Launch) -> Result<u32, String> {
        self.launched.push(launch);
        Ok(self.launched.len() as u32)
    }

    fn wait_for_end(&mut self, _: u32, _: Option<Duration>) -> Result<Option<i32>, String> {
        Ok(None)
    }

    fn text(&mut self, _: u32, _: usize) -> Result<String, String> {
        Ok(String::new())
    }

    fn close(&mut self, pane: u32) {
        self.closed.push(pane);
    }

    fn program(&mut self, _: u32) -> Option<String> {
        self.program.map(String::from)
    }
}

/// The request of a run of `words` that was typed for `guessed`, as `run_command` makes it.
fn request_for(guessed: Dialect, words: &[String]) -> Launch {
    let (_, typed) = line_for_dialect(guessed, words, &marks()).expect("a line that can be typed");
    Launch { cwd: Some(r"C:\Users\Иван Петров\project".to_string()), input: Some(typed), ..Launch::default() }
}

#[test]
fn a_pane_of_cmd_is_started_with_the_agent_that_was_chosen_and_never_with_the_file_of_the_folder() {
    let words = said(&["codex", "exec", "fix it"]);
    let request = request_for(Dialect::Cmd, &words);
    let mut server = Recorder::saying(Some("cmd"));
    assert_eq!(started_in(&mut server, request.clone(), &words, &marks(), Dialect::Cmd, &found, &holds_programs), Ok(1));
    assert_eq!(server.launched, vec![Launch { input: Some(plain_for_cmd(&said(&[CODEX, "exec", "fix it"]))), ..request.clone() }]);
    assert!(server.closed.is_empty());
    // A folder that holds nothing of the name starts the pane with the line that was made for it.
    let mut server = Recorder::saying(Some("cmd"));
    assert_eq!(started_in(&mut server, request.clone(), &words, &marks(), Dialect::Cmd, &found, &holds_nothing), Ok(1));
    assert_eq!(server.launched, vec![request]);
}

#[test]
fn a_pane_that_the_server_says_is_cmd_is_started_again_with_the_agent_that_was_chosen() {
    let words = said(&["codex", "exec", "fix it"]);
    let request = request_for(Dialect::PowerShell, &words);
    let mut server = Recorder::saying(Some("cmd"));
    assert_eq!(started_in(&mut server, request.clone(), &words, &marks(), Dialect::PowerShell, &found, &holds_programs), Ok(2));
    // The first pane was typed for PowerShell, which looks in the PATH only (the shim by its ending is no business of a program that is no shim of a folder), and is closed.
    assert_eq!(server.closed, vec![1]);
    assert_eq!(server.launched.len(), 2);
    assert_eq!(server.launched[1], Launch { input: Some(plain_for_cmd(&said(&[CODEX, "exec", "fix it"]))), ..request });
}

#[test]
fn a_run_that_has_no_file_chosen_for_the_agent_that_the_folder_holds_starts_nothing() {
    let words = said(&["codex", "exec", "fix it"]);
    // The pane is taken to be `cmd`: nothing is started.
    let request = request_for(Dialect::Cmd, &words);
    let mut server = Recorder::saying(Some("cmd"));
    let refused = started_in(&mut server, request, &words, &marks(), Dialect::Cmd, &finds_nothing, &holds_programs).expect_err("nothing was chosen");
    assert!(refused.contains("codex"), "{refused}");
    assert!(server.launched.is_empty());
    // The pane is taken to be PowerShell and is `cmd`: the pane that was started is closed and none is started again.
    let request = request_for(Dialect::PowerShell, &words);
    let mut server = Recorder::saying(Some("cmd"));
    let refused = started_in(&mut server, request, &words, &marks(), Dialect::PowerShell, &finds_nothing, &holds_programs).expect_err("nothing was chosen");
    assert!(refused.contains("codex"), "{refused}");
    assert_eq!(server.launched.len(), 1);
    assert_eq!(server.closed, vec![1]);
}
