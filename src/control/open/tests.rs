//! `cursio .`, `cursio PATH` and `cursio -e` (build84, c2 and c3): what a word is, where the command stands, who typed it, how the window is
//! asked and when the app is started. The window and the app are made up here; the folders are a scratch folder's.

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;
use crate::wire::{PaneStatus, pane_info_for_test};
use std::collections::VecDeque;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use crate::os_fs::symlink;

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

#[cfg(unix)]
fn is_root() -> bool {
    // SAFETY: `geteuid` cannot fail.
    unsafe { libc::geteuid() == 0 }
}

// ---- the words of the path ------------------------------------------------------------------------------------------------------------

#[test]
fn a_word_that_says_it_is_a_path_is_one_and_a_name_is_one_where_something_has_it() {
    let nothing = |_: &str| false;
    for word in [".", "..", "./a", "../a", "/", "/tmp/x", "~", "~/src", "~user", "./-odd"] {
        assert!(is_path_word_with(word, nothing), "{word}");
    }
    for word in ["", "-e", "--help", "-", "status", "src", "a/b", "..."] {
        assert!(!is_path_word_with(word, nothing), "{word}");
    }
    assert!(is_path_word_with("src", |word| word == "src"));
    assert!(is_path_word_with("a/b", |word| word == "a/b"));
    // An option is never a path, whatever is there under that name.
    assert!(!is_path_word_with("-e", |_| true) && !is_path_word_with("--help", |_| true) && !is_path_word_with("", |_| true));
}

/// b2733: a word that begins the way Windows writes a path says so there (`.\src` is what a person types for the folder below this one, as `./src` is on a Mac), whether
/// or not the folder is there; on a Mac `\` is a letter of a name, and a drive's `C:` is one too.
#[test]
fn a_word_that_begins_the_way_windows_writes_a_path_says_it_is_one_on_windows_and_is_a_name_on_a_mac() {
    let nothing = |_: &str| false;
    for word in [".\\src", "..\\src", ".\\", "..\\", "\\Users\\me", "\\\\host\\share", "C:\\work\\app", "d:/work", "C:\\", "C:/"] {
        assert_eq!(is_path_word_with(word, nothing), cfg!(windows), "{word}");
    }
    for word in ["C:", "C:x", "CC:\\x", "1:\\x", ":\\x", ".src", "..src", "src\\a", "a\\b", "\u{43a}:\\x"] {
        assert!(!is_path_word_with(word, nothing), "{word}");
    }
    // An option is none and a word that is there is one, on Windows as on a Mac.
    assert!(!is_path_word_with("-.\\x", |_| true) && is_path_word_with("src\\a", |word| word == "src\\a"));
}

#[test]
fn a_word_is_made_a_full_path_from_where_the_command_stands() {
    let (here, home) = (Path::new("/work/app"), Path::new("/Users/me"));
    for (word, want) in [
        (".", "/work/app"),
        ("./", "/work/app"),
        ("..", "/work"),
        ("../..", "/"),
        ("../../../..", "/"),
        ("src", "/work/app/src"),
        ("src/a/../b", "/work/app/src/b"),
        ("./src/./x", "/work/app/src/x"),
        ("/abs/path", "/abs/path"),
        ("/abs/../x", "/x"),
        ("/", "/"),
        ("~", "/Users/me"),
        ("~/", "/Users/me"),
        ("~/src", "/Users/me/src"),
        ("~/../you", "/Users/you"),
        ("~other/x", "/work/app/~other/x"),
        ("a b/c", "/work/app/a b/c"),
    ] {
        assert_eq!(full_path(word, here, Some(home)), PathBuf::from(want), "{word}");
    }
    // With no home to say, `~` is a name like any other.
    assert_eq!(full_path("~/x", here, None), PathBuf::from("/work/app/~/x"));
}

#[cfg(unix)]
#[test]
fn what_stands_at_a_path_is_a_folder_or_a_file_or_nothing_said_in_words() {
    let scratch = Scratch::new("open-look");
    let root = scratch.create();
    let folder = root.join("app");
    std::fs::create_dir_all(&folder).unwrap();
    let file = root.join("notes.md");
    std::fs::write(&file, "x").unwrap();
    assert_eq!(look_at(&folder, "app"), Ok(Kind::Folder));
    assert_eq!(look_at(&file, "notes.md"), Ok(Kind::File));
    assert_eq!(look_at(&root.join("nope"), "nope"), Err("nope: it is not there".to_string()));
    // A link to a folder is the folder, and a link to nothing is nothing.
    symlink(&folder, root.join("link")).unwrap();
    symlink(root.join("gone"), root.join("dangling")).unwrap();
    assert_eq!(look_at(&root.join("link"), "link"), Ok(Kind::Folder));
    assert_eq!(look_at(&root.join("dangling"), "dangling"), Err("dangling: it is not there".to_string()));
    // A file where the path wants a folder.
    assert_eq!(look_at(&file.join("inside"), "notes.md/inside"), Err("notes.md/inside: part of the path is not a folder".to_string()));
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_is_said_so_and_not_opened() {
    if is_root() {
        println!("SKIPPED: root reads every folder");
        return;
    }
    let scratch = Scratch::new("open-locked");
    let locked = scratch.create().join("locked");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let seen = look_at(&locked, "locked");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(seen, Err("locked: permission was denied".to_string()));
}

#[test]
fn a_nonexistent_path_is_told_in_words_and_ends_the_command_with_two() {
    let said = open(&words(&["/no/such/folder-9317"])).unwrap_err();
    assert_eq!(said, "/no/such/folder-9317: it is not there");
    assert_eq!(exit_of(Err(said)), 2);
}

#[test]
fn one_folder_or_file_at_a_time_and_a_computers_folder_is_written_in_full() {
    assert!(open(&words(&["a", "b"])).unwrap_err().contains("one folder or file at a time"));
    assert!(open(&words(&["--wait"])).unwrap_err().contains("is not an option of this command"));
    let said = open_on_computer("", true).unwrap_err();
    assert!(said.starts_with("which folder?"), "{said}");
    let said = open_on_computer("src", false).unwrap_err();
    assert!(said.starts_with("src: with --machine the folder is one of that Computer's"), "{said}");
}

/// `open --machine` wanted a folder that begins with `/`, which a Windows computer has none of: it is given one as Windows writes it, a drive (either slash) or a share.
#[test]
fn a_windows_computer_is_given_a_folder_as_windows_writes_one() {
    for typed in [r"C:\Users\me\app", "C:/Users/me/app", r"c:\x", r"D:\", r"\\server\share\app", "/c/Users/me/app"] {
        assert_eq!(folder_of_computer(typed, false, true), Ok(()), "{typed}");
    }
}

#[test]
fn a_folder_that_is_not_written_in_full_is_refused_for_every_computer_with_the_way_to_write_it() {
    for windows in [true, false] {
        for typed in ["app", r"..\app", "~/app", r"C:app", "C:", r"\app", r"%USERPROFILE%\app", "./app"] {
            let said = folder_of_computer(typed, false, windows).expect_err(typed);
            assert!(said.starts_with(typed) && said.contains("written in full"), "{typed} on a computer that is Windows: {windows}: {said}");
        }
        let said = folder_of_computer("", true, windows).expect_err("nothing was typed");
        assert!(said.starts_with("which folder?"), "{said}");
    }
}

#[test]
fn a_computer_that_is_not_windows_is_given_a_folder_that_begins_with_a_slash_and_no_other() {
    assert_eq!(folder_of_computer("/home/me/app", false, false), Ok(()));
    for typed in [r"C:\Users\me\app", "C:/Users/me/app", r"\\server\share\app"] {
        let said = folder_of_computer(typed, false, false).expect_err(typed);
        assert!(said.contains("written in full"), "{typed}: {said}");
    }
}

// ---- the app around the program ---------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn the_app_around_a_program_is_found_through_the_links_that_lead_to_it() {
    let scratch = Scratch::new("open-app");
    let root = crate::os_fs::canonical(scratch.create()).unwrap();
    let program = root.join("Cursio.app/Contents/MacOS/cursio");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    stage::executable(&program, "#!/bin/sh\n");
    std::fs::create_dir_all(root.join("bin")).unwrap();
    symlink(&program, root.join("bin/cursio")).unwrap();
    assert_eq!(app_around(&program), Some(root.join("Cursio.app")));
    // The link that `Install the cursio command` makes finds the app too.
    assert_eq!(app_around(&root.join("bin/cursio")), Some(root.join("Cursio.app")));
    // A program that is in no app, one that is not there, and a folder named like an app that is not laid out as one.
    let loose = root.join("bin/loose");
    stage::executable(&loose, "#!/bin/sh\n");
    assert_eq!(app_around(&loose), None);
    assert_eq!(app_around(&root.join("nothing")), None);
    let odd = root.join("Odd.app/cursio");
    std::fs::create_dir_all(odd.parent().unwrap()).unwrap();
    stage::executable(&odd, "#!/bin/sh\n");
    assert_eq!(app_around(&odd), None);
}

#[test]
fn a_bare_cursio_opens_this_folder_only_for_a_person_at_a_terminal_in_the_installed_app() {
    assert!(typed_alone_with(true, true, false, true));
    // Started by the Dock, by Finder or by `open`: no terminal is on it.
    assert!(!typed_alone_with(false, true, false, true));
    assert!(!typed_alone_with(true, false, false, true), "its output goes to a file or a pipe");
    // A scripted app and a build that is no app are started as they always were.
    assert!(!typed_alone_with(true, true, true, true));
    assert!(!typed_alone_with(true, true, false, false));
}

// ---- the window is started where there is no app ----------------------------------------------------------------------------------------

/// The folder of an install on a PC (`win_install`): the builds are folders of it, and the launcher and the file that names the build that runs stand beside them.
fn pc_root() -> PathBuf {
    PathBuf::from("/Users/anna/AppData/Local/Programs/Cursio")
}

/// A disk that has these files of the install and no other.
fn files_of_the_install(names: &[&str]) -> impl Fn(&Path) -> bool + use<> {
    let there: Vec<PathBuf> = names.iter().map(|name| pc_root().join(name)).collect();
    move |path| there.iter().any(|one| one == path)
}

/// What a bare `cursio` asks of the copy that runs is whether it can start the window it opens the folder in (b4313): on a Mac that is being in an app, and a PC has none, so the copy of an install,
/// with the launcher and the file that names the build beside its builds, is the one that can. `OPEN_USAGE` and docs/REFERENCE.md say that a bare `cursio` opens the folder on both.
#[test]
fn a_bare_cursio_on_a_pc_is_asked_of_the_install_that_starts_the_window_and_not_of_an_app() {
    let installed = pc_root().join("0.9.4").join("cursio.exe");
    assert!(in_an_install_with(&installed, true, &files_of_the_install(&["cursio-launch.exe", "current"])), "the launcher stands beside the builds: this copy can start the window");
    // A copy that is run from the folder of the source, an install with no launcher or no file that names a build, and one with neither: none can, and a bare `cursio` there starts as it always did.
    let source = PathBuf::from("/work/cursio/target/release/cursio.exe");
    assert!(!in_an_install_with(&source, true, &files_of_the_install(&["cursio-launch.exe", "current"])));
    assert!(!in_an_install_with(&installed, true, &files_of_the_install(&["cursio-launch.exe"])));
    assert!(!in_an_install_with(&installed, true, &files_of_the_install(&["current"])));
    assert!(!in_an_install_with(&installed, true, &files_of_the_install(&[])));
    // A Mac asks for an app and never for the launcher: a copy laid out as a PC's install is no app there, whatever stands beside it.
    assert!(!in_an_install_with(&installed, false, &|_| true));
}

#[test]
fn a_pc_starts_the_launcher_that_a_double_click_runs_whichever_build_asked() {
    let is_file = files_of_the_install(&["cursio-launch.exe", "current"]);
    for build in ["0.9.4", "0.9.5"] {
        let program = pc_root().join(build).join("cursio.exe");
        assert_eq!(way_to_start(&program, true, &is_file), Ok(Start::Launcher(pc_root().join("cursio-launch.exe"))), "{build}");
    }
}

#[test]
fn a_copy_that_is_in_no_install_cannot_start_a_window_and_a_pc_says_so_in_its_own_words() {
    let built = pc_root().join("0.9.4").join("cursio.exe");
    // A copy that is run from the folder of the source, one with the launcher and no file that names a build, the reverse, and an install that has neither.
    let cases: [(PathBuf, &[&str]); 4] = [
        (PathBuf::from("/work/cursio/target/release/cursio.exe"), &["cursio-launch.exe", "current"]),
        (built.clone(), &["cursio-launch.exe"]),
        (built.clone(), &["current"]),
        (built, &[]),
    ];
    for (program, files) in cases {
        let said = way_to_start(&program, true, &files_of_the_install(files)).unwrap_err();
        assert!(said.starts_with("no Cursio window is open, and this copy of cursio"), "{said}");
        assert!(said.contains(&program.display().to_string()), "it names the copy that asked: {said}");
        assert!(said.contains("Start menu"), "it says what a PC does: {said}");
        assert!(!said.contains("Cursio.app") && !said.to_lowercase().contains("open cursio first"), "those are a Mac's words: {said}");
        assert_eq!(crate::win_rules::mac_words_tests::names_the_mac(&said), None, "{said}");
    }
}

#[test]
fn a_mac_is_given_no_launcher_and_keeps_its_own_words_for_a_copy_that_is_in_no_app() {
    // A copy laid out as an install of a PC is no app on a Mac, whatever stands beside it.
    let said = way_to_start(&pc_root().join("0.9.4").join("cursio"), false, &|_| true).unwrap_err();
    assert_eq!(said, "no Cursio window is open, and this copy of cursio is not inside Cursio.app, so it cannot start one: open Cursio first");
}

#[test]
fn the_launcher_and_the_file_that_names_the_build_are_the_ones_that_the_install_writes() {
    assert_eq!(LAUNCHER, crate::win_install::STUB);
    assert_eq!(POINTER, crate::win_install::CURRENT);
}

// ---- who typed it -----------------------------------------------------------------------------------------------------------------------

fn pane(id: u32, process: &str) -> PaneInfo {
    PaneInfo { process: process.into(), ..pane_info_for_test(id) }
}

fn spoke() -> PaneStatus {
    PaneStatus {
        state: crate::wire::AgentState::Working,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: None,
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

#[test]
fn a_plain_shell_is_a_person_and_a_pane_with_an_agent_in_it_is_not() {
    let config = Config::default();
    let nothing = |_: &PaneInfo| None;
    assert!(person_in(&[pane(3, "zsh")], &config, 3, nothing));
    // This very command is the program in front of the pane's shell while it runs, and it is no agent.
    assert!(person_in(&[pane(3, "cursio")], &config, 3, nothing));
    // An agent's own program in front, an agent that said something in the pane, and an agent found under the shell.
    assert!(!person_in(&[pane(3, "claude")], &config, 3, nothing));
    let mut said = pane(3, "zsh");
    said.status = Some(spoke());
    assert!(!person_in(&[said], &config, 3, nothing));
    assert!(!person_in(&[pane(3, "zsh")], &config, 3, |_| Some(vec!["claude".to_string()])));
    // A pane that the server does not show is an agent's whose words cannot be read, as the power cap takes it.
    assert!(!person_in(&[pane(4, "zsh")], &config, 3, nothing));
    assert!(!person_in(&[], &config, 3, nothing));
}

// ---- the window and the app, made up ----------------------------------------------------------------------------------------------------

/// A window that answers from a list (and is not there when the list is over), an app that may be started, and a clock that only counts.
struct Fake {
    answers: VecDeque<Door>,
    asked: Vec<Asked>,
    started: usize,
    start: Result<(), String>,
    paused: Duration,
}

impl Fake {
    fn new(answers: Vec<Door>) -> Fake {
        Fake { answers: answers.into(), asked: Vec::new(), started: 0, start: Ok(()), paused: Duration::ZERO }
    }

    fn says(text: &str) -> Door {
        Door::Answered(text.to_string())
    }
}

impl Doors for Fake {
    fn ask(&mut self, asked: &Asked) -> Door {
        self.asked.push(asked.clone());
        self.answers.pop_front().unwrap_or(Door::Nobody)
    }

    fn start_app(&mut self) -> Result<(), String> {
        self.started += 1;
        self.start.clone()
    }

    fn pause(&mut self, how_long: Duration) {
        self.paused += how_long;
    }
}

fn folder_asked() -> Asked {
    Asked::Open(PathBuf::from("/work/app"))
}

#[test]
fn a_window_that_answers_is_asked_once_and_nothing_is_started() {
    let mut fake = Fake::new(vec![Fake::says("opened\n")]);
    assert_eq!(ask_the_window(&mut fake, &folder_asked()), Ok(Said::Opened));
    assert_eq!((fake.asked.len(), fake.started, fake.paused), (1, 0, Duration::ZERO));
}

#[test]
fn no_window_starts_the_app_and_asks_again_until_one_answers() {
    let mut fake = Fake::new(vec![Door::Nobody, Door::Nobody, Door::Nobody, Fake::says("opened\n")]);
    assert_eq!(ask_the_window(&mut fake, &folder_asked()), Ok(Said::Opened));
    assert_eq!(fake.started, 1, "the app is started once");
    assert_eq!(fake.asked.len(), 4);
    assert_eq!(fake.paused, LOOK * 3);
}

#[test]
fn an_app_that_cannot_be_started_is_said_in_its_own_words_and_nothing_is_asked_again() {
    let mut fake = Fake::new(vec![Door::Nobody]);
    fake.start = Err("no Cursio window is open for this CURSIO_HOME".to_string());
    assert_eq!(ask_the_window(&mut fake, &folder_asked()), Err("no Cursio window is open for this CURSIO_HOME".to_string()));
    assert_eq!((fake.asked.len(), fake.started, fake.paused), (1, 1, Duration::ZERO));
}

#[test]
fn an_app_that_never_comes_up_is_given_a_time_and_then_told() {
    let mut fake = Fake::new(Vec::new());
    let said = ask_the_window(&mut fake, &folder_asked()).unwrap_err();
    assert!(said.contains("did not answer in time"), "{said}");
    assert_eq!(fake.started, 1);
    assert_eq!(fake.paused, COMES_UP);
}

#[test]
fn a_window_that_cannot_be_asked_is_told_at_once_and_the_app_is_not_started() {
    let mut fake = Fake::new(vec![Door::Failed("cannot ask the window at /x: permission was denied".to_string())]);
    assert_eq!(ask_the_window(&mut fake, &folder_asked()), Err("cannot ask the window at /x: permission was denied".to_string()));
    assert_eq!((fake.asked.len(), fake.started), (1, 0));
}

#[test]
fn a_person_is_answered_by_the_window_in_the_window_words() {
    let there = Path::new("/work/app");
    let mut fake = Fake::new(vec![Fake::says("opened\n")]);
    assert_eq!(open_here(there, Kind::Folder, true, false, &mut fake), Ok(0));
    assert_eq!(fake.asked, vec![Asked::Open(there.to_path_buf())]);
    let mut fake = Fake::new(vec![Fake::says("shown\n")]);
    assert_eq!(open_here(Path::new("/work/notes.md"), Kind::File, true, false, &mut fake), Ok(0));
    let mut fake = Fake::new(vec![Fake::says("cursio: /work/app is not there any more\n")]);
    assert_eq!(open_here(there, Kind::Folder, true, false, &mut fake), Err("/work/app is not there any more".to_string()));
    let mut fake = Fake::new(vec![Fake::says("not yet\n")]);
    assert_eq!(open_here(there, Kind::Folder, true, false, &mut fake), Err("the window does not know that yet: try again".to_string()));
}

#[test]
fn an_agent_is_never_shown_a_file_in_the_viewer_and_the_window_is_not_asked() {
    let mut fake = Fake::new(vec![Fake::says("shown\n")]);
    let said = open_here(Path::new("/work/notes.md"), Kind::File, false, false, &mut fake).unwrap_err();
    assert!(said.contains("a file is shown to a person"), "{said}");
    assert!(fake.asked.is_empty() && fake.started == 0);
}

#[test]
fn the_window_is_asked_to_go_to_a_new_tab_until_it_has_heard_of_it() {
    let mut fake = Fake::new(vec![Fake::says("went\n")]);
    bring_forward(&mut fake, 7);
    assert_eq!(fake.asked, vec![Asked::Go(7)]);
    assert_eq!(fake.paused, Duration::ZERO);

    // The window hears of a new tab a moment after the one who made it.
    let mut fake = Fake::new(vec![Fake::says("not yet\n"), Fake::says("not yet\n"), Fake::says("went\n")]);
    bring_forward(&mut fake, 7);
    assert_eq!((fake.asked.len(), fake.paused), (3, LOOK * 2));

    // A tab that the window never hears of is let go after a while, and says nothing: the tab is open.
    let mut fake = Fake::new(vec![Fake::says("not yet\n"); 1000]);
    bring_forward(&mut fake, 7);
    assert_eq!(fake.paused, COMES_UP);
    assert_eq!(fake.started, 0);
}

#[test]
fn a_window_that_is_not_there_is_started_once_for_the_tab_and_looked_for_while_it_comes_up() {
    let mut fake = Fake::new(vec![Door::Nobody, Door::Nobody, Fake::says("went\n")]);
    bring_forward(&mut fake, 7);
    assert_eq!((fake.started, fake.asked.len()), (1, 3));

    // An app that cannot be started ends it at once.
    let mut fake = Fake::new(vec![Door::Nobody]);
    fake.start = Err("not in an app".to_string());
    bring_forward(&mut fake, 7);
    assert_eq!((fake.started, fake.asked.len(), fake.paused), (1, 1, Duration::ZERO));

    // So do a door that could not be asked and a window that says why it cannot go.
    let mut fake = Fake::new(vec![Door::Failed("x".to_string())]);
    bring_forward(&mut fake, 7);
    assert_eq!((fake.started, fake.asked.len()), (0, 1));
    let mut fake = Fake::new(vec![Fake::says("cursio: this window is a Computer's\n")]);
    bring_forward(&mut fake, 7);
    assert_eq!((fake.started, fake.asked.len()), (0, 1));
}

// ---- `cursio -e` ------------------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn what_is_typed_is_the_line_or_the_shell_becoming_sh_with_the_line_to_wait_for() {
    assert_eq!(typed_for("htop", false), "htop\r");
    assert_eq!(typed_for("npm run dev && echo done", false), "npm run dev && echo done\r");
    assert_eq!(typed_for("htop", true), "exec sh -c htop\r");
    assert_eq!(typed_for("ls -la", true), "exec sh -c 'ls -la'\r");
    assert_eq!(typed_for("echo it's", true), "exec sh -c 'echo it'\\''s'\r");
}

#[test]
fn waiting_is_no_way_round_the_cap_on_power() {
    // The line that is typed to wait names the program inside `sh -c`, which the words of power read through, as they read the line itself.
    for line in ["claude --dangerously-skip-permissions", "codex --full-auto", "claude", "htop", "FOO=1 claude --dangerously-skip-permissions"] {
        assert_eq!(power::asked_by(&typed_for(line, true)), power::asked_by(line), "{line}");
        assert_eq!(power::asked_by(&typed_for(line, false)), power::asked_by(line), "{line}");
    }
    assert_eq!(power::asked_by(&typed_for("claude --dangerously-skip-permissions", true)), Level::Full);
    assert!(!power::asked_by(&typed_for("htop", true)).above(Level::Safe));
}

#[test]
fn a_tab_is_named_by_the_program_and_the_plain_words_that_follow_it() {
    for (line, name) in [
        ("htop", Some("htop")),
        ("/usr/bin/htop", Some("htop")),
        ("npm run dev", Some("npm-run-dev")),
        ("cargo test --release", Some("cargo-test")),
        ("ls -la", Some("ls")),
        ("cd src && make", Some("cd-src")),
        ("FOO=1 htop", Some("htop")),
        ("./run.sh now", Some("run.sh-now")),
        ("", None),
        ("   ", None),
        ("123", None),
    ] {
        assert_eq!(tab_name_for(line).as_deref(), name, "{line:?}");
    }
}

#[test]
fn a_command_that_is_not_written_whole_is_told_where_its_arguments_go() {
    let said = run_in_tab(&words(&["ls", "-la"])).unwrap_err();
    assert!(said.contains("-la is not an option of this command") && said.contains("cursio -e ls -- -la"), "{said}");
    for none in [words(&[]), words(&["--wait"]), words(&["--", ""])] {
        assert!(run_in_tab(&none).unwrap_err().contains("-e wants a command"), "{none:?}");
    }
    assert!(run_in_tab(&words(&["--timeout", "5", "ls"])).unwrap_err().contains("--timeout goes with --wait"));
    assert!(run_in_tab(&words(&["--wait", "--timeout", "soon", "ls"])).unwrap_err().contains("--timeout wants a number"));
    assert!(run_in_tab(&words(&["--name"])).unwrap_err().contains("--name wants a value"));
}

#[test]
fn the_new_verbs_are_the_command_lines_own_and_no_tool_of_the_mcp_server() {
    assert!(run_known("open") && run_known("-e"));
    // MENDED to the new fact (`pack_agents_one_briefing_1128`): the MCP server has ONE tool that runs `open`, the door of an agent to a folder or an earlier Thread that the person
    // has (the command itself judges what an agent may open: `open_here`, `open_link_behind`), and none that runs `-e`, which brings a file to a person. The tools of the server are
    // a list of their own (`mcp_roster_tests` pins it).
    let mcp = include_str!("../../mcp.rs");
    assert_eq!(mcp.matches("Argv::of(&[\"open\"").count(), 1, "one tool, and only one, runs the verb that opens a tab: the door of an agent");
    assert!(!mcp.contains("Argv::of(&[\"-e\""), "an MCP tool runs a verb that opens a file for a person");
}
