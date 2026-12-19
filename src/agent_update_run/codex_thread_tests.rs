//! An update of Codex is told as one only where the next Thread runs what the line changed, and Codex's Thread has its own order for what it runs: the word that its adapter runs (`CODEX_PATH`) before
//! the word that Cursio's relay runs (`CURSIO_CODEX`) before the copy that is found, the relay standing in the adapter's place only for a file that is Cursio's own. The copies are stand-ins in folders
//! of the test's own (`testkit::fake_update`) and the line is a few lines of shell that the test wrote: no Codex, no adapter, no account is started, the person's environment is made up
//! (`Way::with_words`: none is read), the file that runs is said to be Cursio's or not (`as_cursio`), and every place of the person's own is a folder of the test's.

use super::in_place::tied_to_thread;
use super::*;
use crate::testkit::fake_update::{self, Computer, Install};
use crate::vendors::VendorId;
use std::ffi::OsStr;

/// A time that an update that must end by itself is given, so that a busy machine does not make it a failure of the test.
const AMPLE: Duration = Duration::from_secs(60);

/// The word of the person's environment that Codex's adapter runs.
const ADAPTER: &str = "CODEX_PATH";

/// The word of the person's environment that Cursio's relay runs where the adapter has none.
const RELAY: &str = "CURSIO_CODEX";

/// The press of `Update` of Codex when these copies stand on the PATH in this order, the row showed `0.45.0` and the person's environment holds `words`.
fn press(installs: &[&Install], words: &[(&str, &OsStr)]) -> State {
    let folders: Vec<&Path> = installs.iter().map(|install| install.folder()).collect();
    let dirs: Vec<PathBuf> = folders.iter().map(|folder| folder.to_path_buf()).collect();
    let line = VendorId::Codex.spec().update_line.expect("Codex has a line that updates it");
    in_place(&fake_update::way(&folders, AMPLE).with_words(words), VendorId::Codex, line, &dirs, Some("0.45.0"))
}

/// A copy of Codex that the line updates to `0.46.0`, and one that stays on `0.45.0` where the person pinned it.
fn updated_and_pinned(computer: &Computer) -> (Install, Install) {
    let (updated, pinned) = (computer.install_codex("updated", "0.45.0"), computer.install_codex("pinned", "0.45.0"));
    updated.on_update("echo 0.46.0 > \"$here/version\"");
    (updated, pinned)
}

fn stayed() -> State {
    State::Stayed { still: "0.45.0".into(), elsewhere: None }
}

fn done() -> State {
    State::Done { now: "0.46.0".into() }
}

#[test]
fn the_word_that_the_adapter_runs_comes_before_the_word_of_the_relay() {
    // CODEX_PATH is the adapter's own word: Cursio's relay is not put in front of it, so CURSIO_CODEX is never run, and the copy that stays on the old version is what the Thread runs.
    let computer = Computer::new("codex-adapter-first");
    let (updated, pinned) = updated_and_pinned(&computer);
    let _cursio = fake_update::as_cursio();
    let came = press(&[&updated], &[(ADAPTER, pinned.program().as_os_str()), (RELAY, updated.program().as_os_str())]);
    assert_eq!(came, stayed(), "the Thread runs the program of CODEX_PATH, which the line did not change");
    assert!(!format!("{came:?}").contains("pinned"), "the place that the person named is in no word of the result: {came:?}");
    // The other way round: the adapter's word names the copy that changed, and the relay's word names one that stays, which is never run.
    updated.says("0.45.0");
    let came = press(&[&updated], &[(ADAPTER, updated.program().as_os_str()), (RELAY, pinned.program().as_os_str())]);
    assert_eq!(came, done(), "the Thread runs the program of CODEX_PATH, which the line changed");
}

#[test]
fn the_word_of_the_relay_comes_before_the_copy_that_is_found() {
    let computer = Computer::new("codex-relay-word");
    let (updated, pinned) = updated_and_pinned(&computer);
    let _cursio = fake_update::as_cursio();
    assert_eq!(press(&[&updated], &[(RELAY, pinned.program().as_os_str())]), stayed(), "the relay runs the program of CURSIO_CODEX and not the copy that the line changed");
    updated.says("0.45.0");
    assert_eq!(press(&[&updated], &[(RELAY, updated.program().as_os_str())]), done(), "and where that is the copy that changed the update took");
}

#[test]
fn with_no_word_the_relay_runs_the_copy_that_is_found_and_that_is_the_copy_that_changed() {
    let computer = Computer::new("codex-relay-found");
    let (updated, _pinned) = updated_and_pinned(&computer);
    let _cursio = fake_update::as_cursio();
    assert_eq!(press(&[&updated], &[]), done());
}

#[test]
fn a_copy_that_the_shell_says_it_runs_is_the_one_that_the_relay_is_told_and_it_may_be_an_older_one() {
    // When `Update` is pressed no shell has been asked, so the copy that is found is the first by the order of the folders, and the line changes it. The shell may say later which copy it runs, and the
    // relay is told that one when the Thread begins: the row is told for it, and not for the copy that was found at the press.
    let computer = Computer::new("codex-relay-shell");
    let (updated, other) = updated_and_pinned(&computer);
    let _cursio = fake_update::as_cursio();
    let dirs = [updated.folder().to_path_buf(), other.folder().to_path_buf()];
    let way = fake_update::way(&[updated.folder(), other.folder()], AMPLE);
    let line = VendorId::Codex.spec().update_line.expect("Codex has a line that updates it");
    let came = in_place(&way, VendorId::Codex, line, &dirs, Some("0.45.0"));
    assert_eq!(came, done(), "the copy that the press found was changed, and the relay runs it");
    let _said = fake_update::shell_runs(&[("codex", other.program())]);
    match tied_to_thread(came, &way, VendorId::Codex, Some(updated.program()), &dirs) {
        State::Stayed { still, elsewhere: Some(there) } => {
            assert_eq!(still, "0.45.0");
            assert!(crate::agents::copies::same_file(&there.first, other.program()), "the copy that runs is the one that the shell said");
            assert!(crate::agents::copies::same_file(&there.at, updated.program()) && there.now == "0.46.0", "and the copy that changed is the one that the press found");
        }
        came => panic!("the next Thread starts a copy that the line did not change: {came:?}"),
    }
}

#[test]
fn a_file_that_is_not_cursios_own_has_no_relay_so_the_word_of_the_relay_and_the_places_say_nothing() {
    // The adapter then runs the program that its own package brings, which is not known here: the update is told as it always was, and not for a program that nothing runs.
    let computer = Computer::new("codex-no-relay");
    let (updated, pinned) = updated_and_pinned(&computer);
    assert_eq!(press(&[&updated], &[(RELAY, pinned.program().as_os_str())]), done());
    updated.says("0.45.0");
    assert_eq!(press(&[&updated, &pinned], &[]), done());
    // The word of the adapter is run whatever file runs.
    updated.says("0.45.0");
    assert_eq!(press(&[&updated], &[(ADAPTER, pinned.program().as_os_str())]), stayed());
}

#[test]
fn a_word_that_names_no_whole_place_is_for_the_adapter_or_the_relay_to_find_and_nothing_is_guessed() {
    let computer = Computer::new("codex-words-no-place");
    let (updated, pinned) = updated_and_pinned(&computer);
    let _cursio = fake_update::as_cursio();
    for word in ["", "codex", "bin/codex"] {
        updated.says("0.45.0");
        let came = press(&[&updated, &pinned], &[(ADAPTER, OsStr::new(word)), (RELAY, pinned.program().as_os_str())]);
        assert_eq!(came, done(), "CODEX_PATH {word:?} is the adapter's to find, and the relay is not in front of it: the word of the relay says nothing");
    }
    for word in ["", "codex-beta", "bin/codex"] {
        updated.says("0.45.0");
        let came = press(&[&updated, &pinned], &[(RELAY, OsStr::new(word))]);
        // An empty word names none, so the relay runs the copy that is found, which the line changed; a word that is no whole place is looked up by the relay in the adapter's folders.
        assert_eq!(came, done(), "CURSIO_CODEX {word:?} names no program that Cursio can tell the version of");
    }
}

#[test]
fn a_codex_path_that_is_not_there_is_a_version_that_could_not_be_read() {
    let computer = Computer::new("codex-path-gone");
    let (updated, _pinned) = updated_and_pinned(&computer);
    let gone = computer.root().join("kept-private").join("codex");
    let came = press(&[&updated], &[(ADAPTER, gone.as_os_str())]);
    assert!(matches!(came, State::Failed { .. }), "a Thread would not start from a program that is not there, and the update is not told of: {came:?}");
    assert!(!format!("{came:?}").contains("kept-private"), "the place that the person named is in no word of the result: {came:?}");
}

#[test]
fn a_line_that_failed_or_changed_nothing_is_told_so_whatever_a_thread_would_run() {
    let computer = Computer::new("codex-not-done");
    let (updated, pinned) = updated_and_pinned(&computer);
    updated.on_update("exit 3");
    let words = [(ADAPTER, pinned.program().as_os_str())];
    assert!(matches!(press(&[&updated], &words), State::Failed { .. }), "a line that failed stays a failure whatever a Thread would run");
    updated.on_update("");
    assert_eq!(press(&[&updated], &words), stayed(), "a line that changed nothing is told as it was, and the program that was named adds no word to it");
}

#[test]
fn the_row_never_says_a_version_that_the_program_of_the_next_thread_does_not_say() {
    // Every order of the two words and of the file that runs, with the copy that the line changed and a copy that stays: a `Done` is only ever for what the Thread runs.
    let computer = Computer::new("codex-never-untied");
    let (updated, pinned) = updated_and_pinned(&computer);
    let says = |program: &Path| crate::update_check::agents::read_exactly(VendorId::Codex, program).expect("a stand-in copy says its version");
    let places = [None, Some(updated.program()), Some(pinned.program())];
    for adapter in places {
        for relay in places {
            for is_cursio in [false, true] {
                let _cursio = is_cursio.then(fake_update::as_cursio);
                updated.says("0.45.0");
                let words: Vec<(&str, &OsStr)> = adapter.map(|program| (ADAPTER, program.as_os_str())).into_iter().chain(relay.map(|program| (RELAY, program.as_os_str()))).collect();
                let came = press(&[&updated], &words);
                // The program that the Thread runs: the adapter's word, else the relay's word where the relay is there, else the copy that is found (which is the one that the line changed).
                let runs = adapter.or(relay.filter(|_| is_cursio)).or(is_cursio.then_some(updated.program()));
                match (&came, runs) {
                    (State::Done { now }, Some(runs)) => assert_eq!(&says(runs), now, "words {adapter:?} {relay:?}, Cursio's own {is_cursio}: the row says {now} for a program that says another"),
                    (State::Done { .. }, None) => assert!(adapter.is_none() && !is_cursio, "a Done where no program is known is only for a Thread of the adapter's own package"),
                    (State::Stayed { still, .. }, Some(runs)) => assert_eq!(&says(runs), still, "words {adapter:?} {relay:?}, Cursio's own {is_cursio}"),
                    (came, runs) => panic!("words {adapter:?} {relay:?}, Cursio's own {is_cursio}: {came:?} where the Thread runs {runs:?}"),
                }
            }
        }
    }
}

/// `press` where the person's setup starts Codex by the line `line` (made-up words, as `[agent_program]` gives them); empty where the card's own line starts it.
fn press_by(line: &[&str], installs: &[&Install], words: &[(&str, &OsStr)]) -> State {
    let folders: Vec<&Path> = installs.iter().map(|install| install.folder()).collect();
    let dirs: Vec<PathBuf> = folders.iter().map(|folder| folder.to_path_buf()).collect();
    let update = VendorId::Codex.spec().update_line.expect("Codex has a line that updates it");
    let way = fake_update::way(&folders, AMPLE).with_words(words).with_line(line.iter().map(|word| word.to_string()).collect());
    in_place(&way, VendorId::Codex, update, &dirs, Some("0.45.0"))
}

#[test]
fn a_line_of_the_persons_own_that_is_not_the_package_leaves_the_update_as_it_was_told_whatever_the_words_hold() {
    // `[agent_program] codex = "/made/up/forks/codex-acp"`: Cursio puts no relay in front of a fork, so the word of the relay and the copy that is found are programs that this Thread does not run, and what
    // the fork runs is not known here. The package at another version, and the card's own line, have the relay.
    let computer = Computer::new("codex-own-line");
    let (updated, pinned) = updated_and_pinned(&computer);
    let _cursio = fake_update::as_cursio();
    let relay = [(RELAY, pinned.program().as_os_str())];
    assert_eq!(press_by(&["/made/up/forks/codex-acp"], &[&updated], &relay), done(), "a fork: nothing is known of what it runs, and the update stands as it was told");
    updated.says("0.45.0");
    assert_eq!(press_by(&["npx", "-y", "@agentclientprotocol/codex-acp@2.12.0"], &[&updated], &relay), stayed(), "the package at another version has the relay, which runs the program that the person named");
    updated.says("0.45.0");
    assert_eq!(press_by(&[], &[&updated], &relay), stayed(), "and so has the card's own line, as it always did");
}
