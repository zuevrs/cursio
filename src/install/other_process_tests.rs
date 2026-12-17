//! The `config.toml` of Cursio against processes of their own, which threads cannot show: a writer that is KILLED (`TerminateProcess` on Windows, `SIGKILL` elsewhere) at a moment that it does not choose, and writers that
//! run at the same time in more than one process. The file is a synthetic one in a folder of the test's own, and so is the data folder (`CURSIO_HOME`: where a Windows makes the files of the turns). The writer is this test
//! binary started again for one test, as `data_dir_tests` does it, and what it does is what the settings window does for a change (`config_edit::save_in`).
//!
//! The asks. After a kill: the file is whole (the file as it was, or the file with one change made whole: bytes compared with what `config_edit::apply` makes of the same text), the first copy is the file as it was, the
//! first save of the next start takes away what the killed writer left beside the file, and the second start has nothing to take away. After writers that run at once: each change that a writer was told was made is in the file.

use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Change, Setting, apply, save_in};
use crate::testkit::scratch::names_in;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

/// Set in the child: what it is to do (`loop`, `once` or `many`).
pub(crate) const CHILD: &str = "CURSIO_PROCESS_TEST_CHILD";
/// The file that the child changes, a number for what it writes, and the process that started it (a child that loops ends when that is gone).
pub(crate) const FILE: &str = "CURSIO_PROCESS_TEST_FILE";
pub(crate) const NUMBER: &str = "CURSIO_PROCESS_TEST_NUMBER";
pub(crate) const PARENT: &str = "CURSIO_PROCESS_TEST_PARENT";

/// The tests below by the whole path that a run prints, which is what the child is asked to run (a path that no test has runs none, and the parent says so).
const KILLED: &str = "install::other_process_tests::a_writer_that_is_killed_while_it_saves_leaves_the_file_whole_and_two_starts_after_it_leave_nothing";
const AT_ONCE: &str = "install::other_process_tests::writers_in_three_processes_lose_no_change_that_was_said_to_be_made";

/// A folder of a project in letters that are not ASCII and a space, as a path of Windows is written with its backslashes.
const FOLDER: &str = "C:\\Users\\Иван Петров\\код\\проект номер один";

/// A settings file as a person keeps it, of at least `at_least` bytes: their own comments and keys, lines of padding so that a save takes a moment, and a table of a newer Cursio that this one does not know, last.
fn base_text(at_least: usize) -> String {
    let mut text = String::from("# my own settings, as I keep them\ntheme = \"dark\"\nglass_amount = 1 # my glass\n\n# заметки о проектах, которые я не хочу терять\n");
    let line = "# строка, которая даёт файлу вес, чтобы запись длилась достаточно долго: 0123456789\n";
    while text.len() < at_least {
        text.push_str(line);
    }
    text.push_str("# a table of a newer Cursio, which this one does not know\n[future]\nkey = \"тест\"\n");
    text
}

/// The change that a writer makes, number `n`: the name of a project, as the settings window renames it.
fn marker(n: i64) -> Change {
    Change::SetForProject { folder: FOLDER.to_string(), table: "", key: "name", value: Setting::Text(format!("v{n}")) }
}

/// The number of the last change that `text` has in it.
fn version_in(text: &str) -> Option<i64> {
    let at = text.rfind("name = \"v")? + "name = \"v".len();
    text[at..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}

/// What the file is if it is whole: `None` for the file as it was before any change, `Some(n)` for that file with the change `marker(n)` made in it. Whole is the bytes of one of those and no other.
fn whole_version(bytes: &[u8], base: &str) -> Result<Option<i64>, String> {
    let text = std::str::from_utf8(bytes).map_err(|error| format!("it is not text any more: {error}"))?;
    if text == base {
        return Ok(None);
    }
    let n = version_in(text).ok_or_else(|| format!("it is neither the file as it was nor that file with a change in it ({} bytes, it begins {:?})", text.len(), text.chars().take(60).collect::<String>()))?;
    let first = apply(base, &[marker(0)])?;
    let expected = apply(&first, &[marker(n)])?;
    if text == expected {
        Ok(Some(n))
    } else {
        Err(format!("with the change {n} it has {} bytes, and what that change makes of the file as it was has {}", text.len(), expected.len()))
    }
}

/// What the child does, by the word in `CHILD`.
fn as_a_writer(role: &str) {
    let file = PathBuf::from(std::env::var_os(FILE).expect("the child is told its file"));
    let number: i64 = std::env::var(NUMBER).ok().and_then(|text| text.parse().ok()).expect("the child is told its number");
    match role {
        // One change after another until it is killed. It ends by itself when its parent is gone (a parent that failed must not leave it writing) or after two minutes.
        "loop" => {
            let parent: u32 = std::env::var(PARENT).ok().and_then(|text| text.parse().ok()).expect("the child is told its parent");
            let until = Instant::now() + Duration::from_secs(120);
            let mut n = number;
            while Instant::now() < until && crate::atomic_file::is_running(parent) {
                let _ = save_in(&file, &[marker(n)]);
                n += 1;
            }
        }
        // One change, as the next start of Cursio makes it.
        "once" => {
            // The turn of the writer that was killed went with it: this one has it at once, and does not wait out the time after which a writer goes on with no turn.
            let turn = hold_within(file.parent().expect("the file is in a folder"), Duration::from_secs(2));
            assert!(turn.is_some(), "the turn of a writer that was killed is not let go of");
            drop(turn);
            let wrote = save_in(&file, &[marker(number)]);
            assert!(matches!(wrote, Ok(Wrote::Changed { .. })), "{wrote:?}");
        }
        // Changes that each name a project of their own, and a line for each that it was told was made.
        "many" => {
            for i in 0..SAVES {
                let folder = format!("C:\\Users\\Иван\\код\\w{number}-n{i}");
                let change = Change::SetForProject { folder: folder.clone(), table: "", key: "name", value: Setting::Text(format!("п{number}-{i}")) };
                // A change that was not made because another program changed the file in between says so, and is said again: that is no loss.
                for _ in 0..20 {
                    match save_in(&file, std::slice::from_ref(&change)) {
                        Ok(_) => {
                            println!("SAVED {folder}");
                            break;
                        }
                        Err(said) if said.contains("was changed by something else") => {}
                        Err(said) => panic!("{said}"),
                    }
                }
            }
        }
        other => panic!("a child is asked to do `{other}`"),
    }
}

/// The changes that each of the writers that run at once makes.
const SAVES: usize = 15;

/// A child process that is ended with the test, whatever way the test ends: a writer that loops must not outlive a test that failed.
pub(crate) struct Writer(pub(crate) std::process::Child);

impl Drop for Writer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Writer {
    /// Ends it at once, as `kill -9` does, and waits until the system says that it is gone. Gives its process number.
    pub(crate) fn kill(mut self) -> u32 {
        let id = self.0.id();
        let _ = self.0.kill();
        let _ = self.0.wait();
        id
    }
}

/// This test binary again, for the one test `test`, as the writer `role`.
pub(crate) fn start(test: &str, role: &str, file: &Path, home: &Path, number: i64, out: Stdio) -> Writer {
    let mut command = std::process::Command::new(std::env::current_exe().expect("this test binary has a path"));
    command
        .args(["--exact", test, "--nocapture", "--test-threads", "1"])
        .env(CHILD, role)
        .env(FILE, file)
        .env(NUMBER, number.to_string())
        .env(PARENT, std::process::id().to_string())
        .env("CURSIO_HOME", home)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(Stdio::null());
    let spawned = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10)));
    Writer(spawned.expect("this test binary starts again"))
}

/// Waits for a writer that ends by itself, for `within` at most, and says whether it ended well (its test passed) and what it printed. One that is not done by then is ended with the `Writer`.
pub(crate) fn finish(mut writer: Writer, within: Duration) -> (bool, String) {
    let until = Instant::now() + within;
    let status = loop {
        match writer.0.try_wait().expect("the writer is asked after") {
            Some(status) => break Some(status),
            None if Instant::now() >= until => break None,
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    };
    let mut printed = Vec::new();
    if status.is_some()
        && let Some(mut out) = writer.0.stdout.take()
    {
        use std::io::Read as _;
        let _ = out.read_to_end(&mut printed);
    }
    let said = String::from_utf8_lossy(&printed).into_owned();
    (status.is_some_and(|status| status.success()) && said.contains("1 passed"), said)
}

/// The pieces that writers of the settings file have made beside it and not put in place.
fn pieces_in(dir: &Path) -> Vec<String> {
    names_in(dir).into_iter().filter(|name| name.ends_with(".part")).collect()
}

/// What a start of Cursio that came after the kill must have made of the folder: the file whole and with the change that this start made, the first copy the file as it was, and no piece beside them that could be taken away.
/// A piece that cannot be taken away is held by a program (a virus scanner looks at what a process left), which no writer can take away either: it is counted and said. Gives how many.
fn after_a_start(round: usize, dir: &Path, base: &str, version: i64, a_number_came_round: bool) -> usize {
    let file = dir.join("config.toml");
    let now = whole_version(&std::fs::read(&file).unwrap(), base).unwrap_or_else(|why| panic!("round {round}: the settings are not whole after a start: {why}"));
    assert_eq!(now, Some(version), "round {round}: the change of this start is not what the file has");
    assert_eq!(std::fs::read(backup_path(&file)).unwrap(), base.as_bytes(), "round {round}: the first copy is not the file as it was");
    let mut held = 0;
    for name in pieces_in(dir) {
        if std::fs::remove_file(dir.join(&name)).is_ok() {
            // A process that was given the number of the one that was killed finds its pieces to be the pieces of a writer that is at work.
            assert!(a_number_came_round, "round {round}: {name} was left by a writer that is gone, and the start after it did not take it away");
        } else {
            held += 1;
        }
    }
    let others: Vec<String> = names_in(dir).into_iter().filter(|name| name != "config.toml" && name != "config.toml.cursio-backup" && !name.ends_with(".part")).collect();
    assert!(others.is_empty(), "round {round}: something else is beside the settings: {others:?}");
    held
}

#[test]
fn a_writer_that_is_killed_while_it_saves_leaves_the_file_whole_and_two_starts_after_it_leave_nothing() {
    if let Some(role) = std::env::var_os(CHILD) {
        as_a_writer(&role.to_string_lossy());
        return;
    }
    // The moments of the kill, in milliseconds after the first new file of the writer is beside the settings: while that file is written, while the first copy is, and about the rename.
    const AFTER_THE_PIECE: [u64; 6] = [0, 4, 10, 20, 35, 60];
    let home = kit::folder("killed-home");
    let top = kit::folder("killed");
    let base = base_text(1_200_000);
    let (mut met_a_piece, mut held, mut came_round) = (0, 0, 0);
    for (round, wait) in AFTER_THE_PIECE.into_iter().enumerate() {
        let dir = top.join(format!("round-{round}"));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        std::fs::write(&file, &base).unwrap();

        let writer = start(KILLED, "loop", &file, &home, 1, Stdio::null());
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        while pieces_in(&dir).is_empty() {
            assert!(Instant::now() < until, "round {round}: the writer made no new file beside the settings in time");
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(wait));
        let killed = writer.kill();

        // What the kill left: the file whole, the copy (if it was made) the file as it was, and no name that is not the file's own or a piece.
        let pieces = pieces_in(&dir);
        let version = whole_version(&std::fs::read(&file).unwrap(), &base).unwrap_or_else(|why| panic!("round {round}: the settings are not whole after the kill: {why}"));
        let copy = backup_path(&file);
        if copy.exists() {
            assert_eq!(std::fs::read(&copy).unwrap(), base.as_bytes(), "round {round}: the first copy is not the file as it was");
        }
        let strange: Vec<String> = names_in(&dir).into_iter().filter(|name| name != "config.toml" && name != "config.toml.cursio-backup" && !name.ends_with(".part")).collect();
        assert!(strange.is_empty(), "round {round}: the kill left {strange:?}");
        eprintln!("round {round}: killed {wait} ms after the first piece; {} piece(s) left beside the file, the file at {version:?}, the copy {}", pieces.len(), if copy.exists() { "is there" } else { "is not there" });
        met_a_piece += usize::from(!pieces.is_empty());

        // The first start after it, and the second.
        let first = start(KILLED, "once", &file, &home, 10_000 + round as i64, Stdio::piped());
        let reused = first.0.id() == killed;
        let (well, said) = finish(first, crate::testkit::slack_for(Duration::from_secs(60)));
        assert!(well, "round {round}: the first start after the kill failed:\n{said}");
        held += after_a_start(round, &dir, &base, 10_000 + round as i64, reused);

        let second = start(KILLED, "once", &file, &home, 20_000 + round as i64, Stdio::piped());
        let reused_again = second.0.id() == killed;
        let (well, said) = finish(second, crate::testkit::slack_for(Duration::from_secs(60)));
        assert!(well, "round {round}: the second start after the kill failed:\n{said}");
        held += after_a_start(round, &dir, &base, 20_000 + round as i64, reused_again);
        came_round += usize::from(reused || reused_again);
    }
    eprintln!("{} kills, {met_a_piece} of them with a piece beside the file; {held} piece(s) held by a program after a start; the number of a killed writer came round {came_round} time(s)", AFTER_THE_PIECE.len());
    assert!(met_a_piece > 0, "no kill came while a new file was beside the settings, so the test showed nothing");
    let _ = std::fs::remove_dir_all(&top);
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn writers_in_three_processes_lose_no_change_that_was_said_to_be_made() {
    if let Some(role) = std::env::var_os(CHILD) {
        as_a_writer(&role.to_string_lossy());
        return;
    }
    const WRITERS: usize = 3;
    let dir = kit::folder("at-once");
    let home = kit::folder("at-once-home");
    let file = dir.join("config.toml");
    let base = base_text(4_000);
    std::fs::write(&file, &base).unwrap();

    let writers: Vec<Writer> = (0..WRITERS).map(|who| start(AT_ONCE, "many", &file, &home, who as i64, Stdio::piped())).collect();
    let mut told = Vec::new();
    for (who, writer) in writers.into_iter().enumerate() {
        let (well, said) = finish(writer, crate::testkit::slack_for(Duration::from_secs(120)));
        assert!(well, "writer {who} failed:\n{said}");
        told.extend(said.lines().filter_map(|line| line.split_once("SAVED ").map(|(_, folder)| folder.trim_end().to_string())));
    }
    assert_eq!(told.len(), WRITERS * SAVES, "each writer was told that each of its changes was made");

    let text = std::fs::read_to_string(&file).unwrap();
    let table: toml::Table = toml::from_str(&text).expect("the file is TOML after the writers");
    let projects = table.get("projects").and_then(|projects| projects.as_table()).expect("the file has the tables of the projects");
    let lost: Vec<&String> = told.iter().filter(|folder| !projects.contains_key(folder.as_str())).collect();
    assert!(lost.is_empty(), "{} of {} changes that were said to be made are not in the file, the first is {:?}", lost.len(), told.len(), lost.first());
    assert!(text.starts_with(&base), "what the person had was changed");
    assert_eq!(std::fs::read(backup_path(&file)).unwrap(), base.as_bytes(), "the first copy is the file as it was");
    assert_eq!(names_in(&dir), ["config.toml", "config.toml.cursio-backup"], "nothing is left beside the settings");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&home);
}
