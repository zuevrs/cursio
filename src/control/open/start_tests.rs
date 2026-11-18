//! `start_cursio` run for real, as a PC runs it when `cursio .` or `cursio PATH` is typed and no window answers: the program is a copy of THIS test program, in a folder laid out as `win_install`
//! keeps the builds (`<root>\<build>\cursio.exe`, with `cursio.cmd`, `cursio-launch.exe` and `current` in `<root>`), and `cursio-launch.exe` is a stand-in: a few lines of Rust that are built when the
//! tests run and that write down the words they were started with. `tests.rs` asks `way_to_start` the same questions with no disk and no process; here a process is started, and what it was given is
//! read from the file that it wrote. A PC is the only system that has a launcher to start, so this file is Windows's.

use super::{full_path, start_cursio};
use crate::testkit::scratch::Scratch;
use crate::win_install::{CURRENT, Install, LAUNCHER, STUB, launcher_text, pointer_text};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The build that the made-up installs hold: a folder that is named as the build is.
const BUILD: &str = env!("CARGO_PKG_VERSION");

/// The stand-in for `cursio-launch.exe`. It is of the window subsystem as the real one is (no console is made for it), writes the words that it was started with, their number first and then one to a
/// line, to `launched.txt` beside itself, and does nothing else. It writes another name and renames it, so that a reader never finds half of a file.
const STAND_IN: &str = r#"#![windows_subsystem = "windows"]
use std::io::Write;
fn main() {
    let me = std::env::current_exe().unwrap();
    let words: Vec<String> = std::env::args().skip(1).collect();
    let mut text = format!("{}\n", words.len());
    for word in &words {
        text.push_str(word);
        text.push('\n');
    }
    let part = me.with_file_name("launched.part");
    std::fs::File::create(&part).unwrap().write_all(text.as_bytes()).unwrap();
    std::fs::rename(&part, me.with_file_name("launched.txt")).unwrap();
}
"#;

/// The stand-in, built once for the tests of this run with the `rustc` that builds them (it takes about a second): the file that is to stand where `cursio-launch.exe` stands.
fn stand_in() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let folder = crate::testkit::scratch::process_dir("start-stand-in");
        std::fs::create_dir_all(&folder).unwrap();
        let source = folder.join("stand_in.rs");
        std::fs::write(&source, STAND_IN).unwrap();
        let program = folder.join(STUB);
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let built = Command::new(&rustc).args(["--edition", "2021", "-C", "opt-level=0", "-C", "debuginfo=0", "-o"]).arg(&program).arg(&source).output().unwrap_or_else(|why| panic!("{rustc:?} does not start, and the stand-in for the launcher is built with it: {why}"));
        assert!(built.status.success(), "the stand-in for the launcher did not build:\n{}", String::from_utf8_lossy(&built.stderr));
        program
    })
}

/// An install as `win_install` keeps it, laid out in a folder of the test's own (`Programs\Cursio` below a made-up `%LOCALAPPDATA%`), and taken away when this is dropped.
struct Laid {
    scratch: Scratch,
    install: Install,
    /// The `cursio.exe` of the build: a link to this test program (a copy where a link cannot be made), so that what runs is the code that is under test.
    program: PathBuf,
}

/// The files of the install that a Setup writes, in the order that it writes them: the program of the build, `cursio.cmd`, the launcher that a double-click starts (the stand-in, when one is given), and last
/// the pointer that names the build (`pointer`). A layout that is left without one of them is a copy that is in no install.
fn lay_out(name: &str, launcher: Option<&Path>, pointer: bool) -> Laid {
    let scratch = Scratch::new(name);
    let install = Install::in_local(scratch.create().join("Local"));
    let program = install.exe(BUILD).expect("the version of this build is a name for a folder");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    let this = std::env::current_exe().unwrap();
    std::fs::hard_link(&this, &program).or_else(|_| std::fs::copy(&this, &program).map(drop)).unwrap();
    std::fs::write(install.root().join(LAUNCHER), launcher_text()).unwrap();
    if let Some(stand_in) = launcher {
        std::fs::copy(stand_in, install.stub()).unwrap();
    }
    if pointer {
        std::fs::write(install.root().join(CURRENT), pointer_text(BUILD).unwrap()).unwrap();
    }
    Laid { scratch, install, program }
}

/// The variable that makes a copy of this program answer `start_cursio` instead of running tests: the file that it writes its answer to.
const ANSWER: &str = "CURSIO_START_TEST_ANSWER";

/// Not a test of its own: the copy of this program that the tests below start under the name of a `cursio.exe` runs it, and it writes what `start_cursio` said, which is what the copy of `cursio` that a person
/// types `cursio .` with would have to say. In a plain run of the tests it does nothing.
#[test]
fn the_copy_that_is_asked_to_start_the_window_writes_what_it_said() {
    let Some(file) = std::env::var_os(ANSWER) else { return };
    let said = match start_cursio() {
        Ok(()) => "started".to_string(),
        Err(words) => format!("refused: {words}"),
    };
    std::fs::write(file, said).unwrap();
}

/// What `start_cursio` said in `program`, a copy of this program that stands where a `cursio.exe` stands: `started`, or `refused: ` and the words.
fn said_by(program: &Path, answer: &Path) -> String {
    let ran = Command::new(program)
        .args(["--exact", "control::open::start_tests::the_copy_that_is_asked_to_start_the_window_writes_what_it_said", "--nocapture", "--test-threads=1"])
        .env(ANSWER, answer)
        .env_remove("CURSIO_HOME")
        .output()
        .unwrap_or_else(|why| panic!("the copy of the test program does not start at {}: {why}", program.display()));
    std::fs::read_to_string(answer).unwrap_or_else(|why| {
        panic!("the copy at {} wrote no answer ({why}):\n{}\n{}", program.display(), String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr))
    })
}

/// The words that the stand-in in `folder` wrote when it was started (it is started apart from the program that started it, and is waited for).
fn words_written(folder: &Path) -> Vec<String> {
    let file = folder.join("launched.txt");
    let limit = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    loop {
        if let Ok(text) = std::fs::read_to_string(&file) {
            let mut lines = text.lines();
            let count: usize = lines.next().and_then(|number| number.parse().ok()).unwrap_or_else(|| panic!("{} does not begin with a number: {text:?}", file.display()));
            let words: Vec<String> = lines.map(str::to_string).collect();
            assert_eq!(words.len(), count, "{text:?}");
            return words;
        }
        assert!(Instant::now() < limit, "the stand-in did not write {} in time", file.display());
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Waits until `program` can be written, which it cannot while it runs: a folder with a program that still runs is not taken away.
fn let_go(program: &Path) {
    let limit = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    while std::fs::OpenOptions::new().write(true).open(program).is_err() && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn cursio_run_from_an_install_starts_the_launcher_that_a_double_click_runs_and_gives_it_no_word() {
    let laid = lay_out("start-installed", Some(stand_in()), true);
    assert_eq!(said_by(&laid.program, &laid.scratch.path().join("answer.txt")), "started");
    // The program that ran stands in the install's own folder, and so the stand-in that was started is the one beside the builds (it writes its file beside itself).
    // No word is given to it. The folder that `cursio .` names is not the launcher's to be given: the launcher starts `cursio.exe` with the words it has, and a folder
    // is a word that makes that `cursio.exe` a verb and not a window (it finds no window, and starts the launcher again). The folder goes to the window over its
    // door once the window is up (`Asked::Open`), which `ask_the_window` does after this returns.
    assert_eq!(words_written(laid.install.root()), Vec::<String>::new());
    let_go(&laid.install.stub());
}

#[test]
fn a_copy_that_is_in_no_install_is_refused_in_words_that_say_what_to_do_and_starts_nothing() {
    // The copy that a build of the source makes (`target\release\cursio.exe`, which nothing stands beside), a layout that has the launcher and no pointer, and one that has the pointer and no launcher.
    let loose = Scratch::new("start-loose");
    let built = loose.create().join("target").join("release").join("cursio.exe");
    std::fs::create_dir_all(built.parent().unwrap()).unwrap();
    let this = std::env::current_exe().unwrap();
    std::fs::hard_link(&this, &built).or_else(|_| std::fs::copy(&this, &built).map(drop)).unwrap();
    let no_pointer = lay_out("start-no-pointer", Some(stand_in()), false);
    let no_launcher = lay_out("start-no-launcher", None, true);
    for (program, folder) in [(&built, loose.path().to_path_buf()), (&no_pointer.program, no_pointer.install.root().to_path_buf()), (&no_launcher.program, no_launcher.install.root().to_path_buf())] {
        let said = said_by(program, &folder.join("answer.txt"));
        let words = said.strip_prefix("refused: ").unwrap_or_else(|| panic!("{} is in no install and was not refused: {said}", program.display()));
        assert!(words.starts_with("no Cursio window is open, and this copy of cursio ("), "{words}");
        assert!(words.contains("cursio.exe)") && words.contains("is not an installed one, so it cannot start one"), "it names the copy that asked and says why it cannot: {words}");
        assert!(words.ends_with("start Cursio from the Start menu, then run this again"), "it says what to do, in the words of a PC: {words}");
        assert!(!words.contains("Cursio.app") && !words.contains("(os error"), "those are a Mac's words, or the number of the system: {words}");
        assert_eq!(crate::win_rules::mac_words_tests::names_the_mac(words), None, "{words}");
    }
    // Nothing was started: the layout that has the launcher has the stand-in, and the stand-in writes a file when it runs.
    assert!(!no_pointer.install.root().join("launched.txt").exists() && !no_pointer.install.root().join("launched.part").exists(), "a copy that was refused started the launcher");
}

#[test]
fn a_launcher_that_cannot_be_run_is_named_and_the_system_says_why_after_the_colon() {
    // A file that stands where the launcher stands and is not a program (a file that was cut short when it was copied is one).
    let laid = lay_out("start-broken", None, true);
    std::fs::write(laid.install.stub(), "this is not a program").unwrap();
    let said = said_by(&laid.program, &laid.scratch.path().join("answer.txt"));
    let words = said.strip_prefix("refused: ").unwrap_or_else(|| panic!("a launcher that is no program was not refused: {said}"));
    // What Windows says of starting that file is asked of Windows, here, and not written down: the number depends on what is in the file (193 for one that is no program at all, 216 for one that
    // is for another kind of computer), and the words are in the language of the PC.
    let error = Command::new(laid.install.stub()).spawn().expect_err("a file that is no program does not start");
    let why = crate::io_words::why(&error);
    assert!(words.starts_with("cannot start ") && words.contains(STUB), "it names the file that it cannot start: {words}");
    assert!(words.ends_with(&format!(": {why}")), "what follows the colon is what `io_words::why` makes of the error that Windows gives for that file ({error}): {words}");
    assert!(!words.contains("(os error"), "the number of the system is not a person's words: {words}");
}

/// The command that the verb of the folder menu runs, as the Setup writes it for the key of the folder (`Directory\shell\Cursio\command`), with `{app}` and `%1` as Windows and Setup give them.
fn command_of_the_folder_menu(app: &Path, folder: &str) -> String {
    let script = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("release/windows/cursio.iss")).unwrap().replace("\r\n", "\n");
    let line = script.lines().find(|line| line.contains("Software\\Classes\\Directory\\shell\\Cursio\\command")).expect("the Setup writes the command of the verb of the folder menu");
    // `ValueData: """{app}\cursio-launch.exe"" ""%1\."""`: a value in quotes, in which a quote is written twice.
    let quoted = line.split("ValueData: ").nth(1).expect("a value");
    let value = quoted.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).expect("a value in quotes").replace("\"\"", "\"");
    value.replace("{app}", &app.display().to_string()).replace("%1", folder)
}

#[test]
fn the_folder_menu_gives_the_launcher_the_folder_as_one_word_that_ends_in_a_dot_which_the_program_works_out() {
    use std::os::windows::process::CommandExt as _;
    let folder = Scratch::new("start-verb");
    let stand = folder.create().join(STUB);
    std::fs::copy(stand_in(), &stand).unwrap();
    // A folder with spaces and with the signs that a command line takes for its own, a short one, and the root of a drive (Explorer gives `D:\` for it, so the word is `D:\\.`): each is ONE word,
    // and what the verb adds is the dot after the backslash. The dot is there because a word that ends in a backslash before its closing quote (`"D:\"`) reads the quote as a plain letter and does not end.
    for right_clicked in [r"C:\Users\anna\My Project", r"C:\Users\anna\a & b (x86)", r"C:\a", r"D:\"] {
        let line = command_of_the_folder_menu(folder.path(), right_clicked);
        let (program, words) = line.split_once("\" ").expect("a program in quotes, and its words");
        assert_eq!(program, format!("\"{}", stand.display()), "the verb runs the launcher that a double-click runs");
        let _ = std::fs::remove_file(folder.path().join("launched.txt"));
        let status = Command::new(&stand).raw_arg(words).status().unwrap();
        assert!(status.success(), "{right_clicked}: {status}");
        let given = format!("{right_clicked}\\.");
        assert_eq!(words_written(folder.path()), vec![given.clone()], "the folder {right_clicked} is ONE word, and it ends in the dot");
        // `cursio.exe` is given that word (the launcher starts it with the words it was given) and reads the folder out of it: the dot goes, and the root of a drive stays a drive.
        assert_eq!(full_path(&given, Path::new(r"C:\elsewhere"), None), PathBuf::from(right_clicked), "the folder that was right-clicked, whatever was added after it");
    }
    let_go(&stand);
}
