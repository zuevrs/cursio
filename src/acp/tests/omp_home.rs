//! omp started in the person's home folder (`fix181`, t2, b714; the owner found it in a trial window: the Thread says `~` and omp works in `/tmp`).
//!
//! omp 18.14.0 started in the HOME folder moves itself to `/tmp` before it does anything, and files its sessions under `--private-tmp--` with a header
//! that says `cwd: /tmp`; its own flag `--cwd=<dir>` is honoured; and its `switch_session` answers `cancelled` for a session file whose header says
//! another folder than the one it works in (`.par/ref/real_checks_2026-11-02.md`, C54, and the matrix `.par/ref/real_checks_matrix.md`, row 10). The
//! stand-in (`omp_standin.rs`) plays all three. These tests run the line that a Thread starts omp with (`cli::command_to_start`, which the side's line
//! and the hand-off's line go through) through it. They fail on the code that left the flag out: omp then works in `/tmp`, and a side of the Thread is
//! told that omp cancelled the switch to the copy.

use super::omp_standin::*;
use super::*;
use crate::acp::cli::command_to_start;
use crate::sessions::Homes;

const SESSION: &str = "01a19dcf-67d4-73f2-8379-f6fc06616d7e";

/// The person's home folder of one test: a folder of its own, with omp's sessions under it. `procinfo::home()` of the thread says it, and so does the
/// home of the agents, until the value is dropped.
struct Home {
    /// The folder, as omp names it (its real path).
    dir: PathBuf,
    /// What the person's home is called: the folder itself, or a link to it.
    named: PathBuf,
    sessions: PathBuf,
    _guards: (crate::procinfo::HomePin, Box<dyn std::any::Any>),
}

impl Home {
    fn new(name: &str) -> Home {
        let dir = work_folder(name);
        Home::called(dir.clone(), dir)
    }

    /// A home that is a LINK to its folder, as a person's can be: `named` is the link, `procinfo::home()` says the link, and the Thread's folder is the real
    /// one.
    fn linked(name: &str) -> Home {
        let dir = work_folder(name);
        let link = dir.with_file_name(format!("{}-link", dir.file_name().and_then(|name| name.to_str()).unwrap_or("home")));
        let _ = std::fs::remove_file(&link);
        crate::os_fs::symlink(&dir, &link).expect("a link to the home folder");
        Home::called(dir, link)
    }

    fn called(dir: PathBuf, named: PathBuf) -> Home {
        let homes = Homes { claude: dir.join(".claude"), codex: dir.join(".codex"), omp: dir.join(".omp/agent"), pi: dir.join(".pi/agent") };
        let sessions = homes.omp.join("sessions");
        std::fs::create_dir_all(&sessions).expect("the folder of omp's sessions");
        let pin = crate::procinfo::pin_home_in_test(named.clone());
        let homes_in_test: Box<dyn std::any::Any> = Box::new(crate::sessions::homes_for_test(homes));
        Home { dir, named, sessions, _guards: (pin, homes_in_test) }
    }

    /// A session of omp made in the folder `made_in` (what its header says), filed under a folder of omp's sessions as omp files it: the file.
    fn session(&self, id: &str, made_in: &str) -> PathBuf {
        let folder = self.sessions.join("--a-folder-of-omp--");
        std::fs::create_dir_all(&folder).expect("a folder of omp's sessions");
        let file = folder.join(format!("2026-11-03T10-00-00-000Z_{id}.jsonl"));
        let rows = [
            format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-11-03T10:00:00.000Z","cwd":"{made_in}"}}"#),
            r#"{"type":"message","id":"u1","parentId":null,"message":{"role":"user","content":[{"type":"text","text":"what is in this folder"}]}}"#.to_string(),
            r#"{"type":"message","id":"a1","parentId":"u1","message":{"role":"assistant","content":[{"type":"text","text":"two files"}]}}"#.to_string(),
        ];
        std::fs::write(&file, rows.join("\n") + "\n").expect("the file of a session");
        file
    }

    fn says(&self) -> String {
        self.dir.to_string_lossy().into_owned()
    }
}

/// The words of a line that is started, as the flags are told apart from the program's: `omp` then what is after it.
fn words(line: &[String]) -> Vec<&str> {
    line.iter().map(String::as_str).collect()
}

fn the_flag(folder: &Path) -> String {
    format!("--cwd={}", folder.display())
}

/// The options of the side of a Thread of omp in `folder`, as `cursio acp --fork <id> --side mode=plan -- omp --no-tools --no-extensions` makes them.
fn side_options(folder: &Path) -> Options {
    Options {
        fork: Some(SESSION.into()),
        side: Some(("mode".to_string(), "plan".to_string())),
        command: ["omp", "--mode", "rpc", "--no-tools", "--no-extensions"].map(String::from).to_vec(),
        ..omp_rpc_options(folder, None)
    }
}

#[test]
fn a_new_thread_in_the_home_folder_has_omp_start_there_and_not_in_tmp() {
    let home = Home::new("omp-home-new");
    let options = omp_rpc_options(&home.dir, None);
    let line = command_to_start(&options);
    assert_eq!(words(&line), ["omp", "--mode", "rpc", the_flag(&home.dir).as_str()], "the flag is the last word: a line is read as it was by what looks at its first words");
    let wired = Wired::start(options, Vec::new());
    assert_eq!(wired.omp.folder, home.dir, "omp works in the folder that the Thread says is its own (`~`); it must not be left to move itself to /tmp");
}

#[test]
fn a_new_thread_in_a_folder_under_the_home_is_started_as_it_was() {
    let home = Home::new("omp-home-under");
    let project = home.dir.join("proj");
    std::fs::create_dir_all(&project).expect("a folder under the home");
    let options = omp_rpc_options(&project, None);
    assert_eq!(words(&command_to_start(&options)), ["omp", "--mode", "rpc"], "a folder that is not the home is where omp stays: no flag");
    let wired = Wired::start(options, Vec::new());
    assert_eq!(wired.omp.folder, project);
}

#[cfg(unix)]
#[test]
fn a_new_thread_in_a_home_that_is_a_link_is_kept_there_too() {
    let home = Home::linked("omp-home-link");
    assert_ne!(home.named, home.dir, "the test's home is a link");
    // The Thread's folder is the real one (`Options` makes it so), the home is said by the link: they are the same folder.
    let options = omp_rpc_options(&home.dir, None);
    let line = command_to_start(&options);
    assert_eq!(words(&line), ["omp", "--mode", "rpc", the_flag(&home.dir).as_str()]);
    let wired = Wired::start(options, Vec::new());
    assert_eq!(wired.omp.folder, home.dir, "omp works in the folder of the Thread");
}

#[test]
fn a_line_that_names_the_folder_already_is_left_as_whoever_wrote_it_chose() {
    let home = Home::new("omp-home-named");
    let mut options = omp_rpc_options(&home.dir, None);
    options.command = ["omp", "--cwd=/somewhere/else", "--mode", "rpc"].map(String::from).to_vec();
    assert_eq!(words(&command_to_start(&options)), ["omp", "--cwd=/somewhere/else", "--mode", "rpc"]);
    options.command = ["omp", "--cwd", "/somewhere/else", "--mode", "rpc"].map(String::from).to_vec();
    assert_eq!(words(&command_to_start(&options)), ["omp", "--cwd", "/somewhere/else", "--mode", "rpc"]);
}

#[test]
fn an_agent_that_is_not_omp_is_given_no_flag_at_the_home_folder() {
    let home = Home::new("omp-home-other");
    let mut options = Options { omp_rpc: false, ..omp_rpc_options(&home.dir, None) };
    options.command = ["claude-agent-acp"].map(String::from).to_vec();
    assert_eq!(words(&command_to_start(&options)), ["claude-agent-acp"]);
}

#[cfg_attr(windows, ignore = "the folder given with --cwd is spelled with the verbatim prefix that canonicalize gives on Windows, and the program does not add the flag for it")]
#[test]
fn a_thread_that_goes_back_to_a_session_made_in_the_home_folder_is_kept_in_the_home_folder() {
    let home = Home::new("omp-home-back");
    home.session(SESSION, &home.says());
    let options = omp_rpc_options(&home.dir, Some(SESSION));
    let line = command_to_start(&options);
    assert_eq!(
        words(&line),
        ["omp", "--mode", "rpc", "--resume", SESSION, the_flag(&home.dir).as_str()],
        "the session is asked for as it was and the flag follows it"
    );
    let kept = vec![OmpSession::new(SESSION, &home.dir, &[("user", "what is in this folder"), ("assistant", "two files")])];
    let mut wired = Wired::start(options, kept);
    assert_eq!(wired.omp.folder, home.dir, "omp works where the session was made");
    let told = wired.heard();
    assert!(failure_notes(&told).is_empty(), "{told:?}");
    assert!(tells_a_session(&told), "{told:?}");
}

#[test]
fn a_thread_that_goes_back_to_a_session_that_omp_made_in_tmp_is_given_no_flag_against_its_header() {
    // A session made before this was mended: omp had moved to /tmp and wrote that into the header. It is gone back to as it always was, from the home
    // folder: omp moves itself to /tmp again and the session opens there. A flag would put omp in the home folder, against the header.
    let home = Home::new("omp-home-back-tmp");
    home.session(SESSION, "/tmp");
    let options = omp_rpc_options(&home.dir, Some(SESSION));
    assert_eq!(words(&command_to_start(&options)), ["omp", "--mode", "rpc", "--resume", SESSION]);
    let kept = vec![OmpSession::new(SESSION, Path::new("/tmp"), &[("user", "what is in this folder"), ("assistant", "two files")])];
    let mut wired = Wired::start(options, kept);
    assert_eq!(wired.omp.folder, Path::new("/tmp"), "omp moved to where the session's header says");
    let told = wired.heard();
    assert!(failure_notes(&told).is_empty(), "{told:?}");
    assert!(tells_a_session(&told), "{told:?}");
}

#[test]
fn a_session_that_is_not_to_be_found_is_left_to_omp_to_say_so() {
    let home = Home::new("omp-home-back-missing");
    let options = omp_rpc_options(&home.dir, Some(SESSION));
    assert_eq!(words(&command_to_start(&options)), ["omp", "--mode", "rpc", "--resume", SESSION], "no header to ask, so no flag: omp says what it says");
    let mut wired = Wired::start(options, Vec::new());
    let told = wired.heard();
    assert!(!failure_notes(&told).is_empty(), "omp does not have the session, and the Thread says so: {told:?}");
}

#[cfg_attr(windows, ignore = "the folder given with --cwd is spelled with the verbatim prefix that canonicalize gives on Windows, and the program does not add the flag for it")]
#[test]
fn the_side_of_a_thread_in_the_home_folder_has_omp_start_there_and_go_to_the_copy_of_the_session() {
    let home = Home::new("omp-home-side");
    let original = home.session(SESSION, &home.says());
    // omp files what it writes beside the original (the folder of the home), so that the copy that the side is sent to is one it can open.
    let own = original.parent().expect("the folder of the original").to_path_buf();
    let options = side_options(&home.dir);
    let line = command_to_start(&options);
    assert_eq!(
        words(&line),
        ["omp", "--mode", "rpc", "--no-tools", "--no-extensions", the_flag(&home.dir).as_str()],
        "the side's flags (read from the card) stand as they were, the folder's flag follows them, and nothing is typed twice"
    );
    let mut wired = Wired::start_with(options, Vec::new(), |omp| {
        omp.files_in_folder(&own);
        omp.reads_headers = true;
    });
    let told = wired.heard();
    assert_eq!(wired.omp.folder, home.dir);
    assert!(failure_notes(&told).is_empty(), "omp is not told to go to a copy whose header says another folder than its own: {told:?}");
    assert_eq!(wired.omp.switched_to().len(), 1, "the program was sent into the copy: {:?}", wired.omp.types());
}

#[test]
fn the_side_of_a_thread_whose_session_omp_made_in_tmp_is_started_as_it_was_and_still_goes_to_the_copy() {
    let home = Home::new("omp-home-side-old");
    let original = home.session(SESSION, "/tmp");
    let own = original.parent().expect("the folder of the original").to_path_buf();
    let options = side_options(&home.dir);
    assert_eq!(words(&command_to_start(&options)), ["omp", "--mode", "rpc", "--no-tools", "--no-extensions"]);
    let mut wired = Wired::start_with(options, Vec::new(), |omp| {
        omp.files_in_folder(&own);
        omp.reads_headers = true;
    });
    let told = wired.heard();
    assert_eq!(wired.omp.folder, Path::new("/tmp"));
    assert!(failure_notes(&told).is_empty(), "the copy's header says /tmp and omp is in /tmp: {told:?}");
}
