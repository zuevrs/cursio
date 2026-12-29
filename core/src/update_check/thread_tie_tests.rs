//! What an update that took is for the program that the next Thread runs (`tie`), and which program that is for Codex (`codex_next`), with the disk, the places and the person's words given as plain values: no
//! file is looked at, no program is started and no environment is read, and every place, word and version below is made up.

use super::thread_tie::{claude_next, codex_line_next, codex_next, named_program, program_next, tie, Next, Tie};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

fn place(name: &str) -> PathBuf {
    std::env::temp_dir().join("made-up-places").join(name).join("claude")
}

/// Two places are one file where they are the same text: nothing is looked at.
fn same(one: &Path, other: &Path) -> bool {
    one == other
}

/// A version is newer where it sorts higher as text of equal length: enough for the made-up `2.1.2` and `2.1.9`.
fn newer(installed: &str, newest: &str) -> bool {
    installed < newest
}

fn never_read(_: &Path) -> Result<String, String> {
    panic!("the program that a Thread runs is read only where it is another file than the one that changed");
}

fn says(version: &'static str) -> impl FnOnce(&Path) -> Result<String, String> {
    move |_| Ok(version.to_string())
}

#[test]
fn a_thread_that_runs_the_copy_that_changed_is_told_as_it_took_and_nothing_is_read() {
    let updated = place("one");
    assert_eq!(tie("2.1.9", &updated, &Next::Found(updated.clone()), same, newer, never_read), Tie::Took);
    assert_eq!(tie("2.1.9", &updated, &Next::Named(updated.clone()), same, newer, never_read), Tie::Took, "the person named the copy that changed");
}

#[test]
fn where_nothing_is_known_of_what_a_thread_runs_the_update_took_and_nothing_is_read() {
    assert_eq!(tie("2.1.9", &place("one"), &Next::Unknown, same, newer, never_read), Tie::Took);
}

#[test]
fn another_file_that_says_the_version_that_the_row_says_is_told_as_it_took() {
    let (updated, other) = (place("one"), place("other"));
    assert_eq!(tie("2.1.9", &updated, &Next::Found(other.clone()), same, newer, says("2.1.9")), Tie::Took);
    assert_eq!(tie("2.1.9", &updated, &Next::Named(other), same, newer, says("2.1.9")), Tie::Took, "a program of the person's own that says the new version is the new version");
}

#[test]
fn an_older_copy_that_a_thread_runs_is_where_the_agent_stayed_and_the_changed_copy_is_named() {
    let (updated, run) = (place("one"), place("other"));
    assert_eq!(
        tie("2.1.9", &updated, &Next::Found(run.clone()), same, newer, says("2.1.2")),
        Tie::Stayed { still: "2.1.2".into(), elsewhere: Some((run, updated)) },
        "the copy that runs first, then the copy that the line changed"
    );
}

#[test]
fn a_thread_that_runs_the_copy_that_changed_under_another_spelling_of_its_place_is_told_as_it_took_on_a_pc_and_nothing_is_read() {
    use std::cell::Cell;
    // The copy that the line changed is the program of the installer; the folders are those of an account whose name is in another alphabet and has a space in it, and no file is on any disk.
    let changed = PathBuf::from(r"C:\Users\Анна Иванова\AppData\Local\Programs\Claude\claude.exe");
    let script = PathBuf::from(r"C:\Users\Анна Иванова\AppData\Roaming\npm\claude.cmd");
    let words = changed.to_string_lossy().into_owned();
    let reads = Cell::new(0);
    let read = |_: &Path| -> Result<String, String> {
        reads.set(reads.get() + 1);
        Ok("2.1.2".to_string())
    };
    // What the Thread runs is named again by the next walk of the PATH: in capitals, between `/`, or in the long form. A PC takes each for the copy that changed (the rule that the update ties a Thread by) and
    // reads nothing; where those are other names the file is another one, and it is read.
    for spelled in [words.to_uppercase(), words.replace('\\', "/"), format!(r"\\?\{words}")] {
        let before = reads.get();
        let came = tie("2.1.9", &changed, &Next::Found(PathBuf::from(&spelled)), crate::agents::copies::same_file, newer, read);
        if cfg!(windows) {
            assert_eq!(came, Tie::Took, "{spelled}");
            assert_eq!(reads.get(), before, "{spelled}: the copy that changed is not asked its version again");
        } else {
            assert_eq!(came, Tie::Stayed { still: "2.1.2".into(), elsewhere: Some((PathBuf::from(&spelled), changed.clone())) }, "{spelled}");
        }
    }
    // The script of npm is another copy on every system: it is read, and what is told is its own version at its own place.
    let before = reads.get();
    let came = tie("2.1.9", &changed, &Next::Found(script.clone()), crate::agents::copies::same_file, newer, read);
    assert_eq!(came, Tie::Stayed { still: "2.1.2".into(), elsewhere: Some((script, changed)) });
    assert_eq!(reads.get(), before + 1);
}

#[test]
fn a_program_that_the_person_named_is_where_the_agent_stayed_and_is_never_named_back() {
    let (updated, named) = (place("one"), place("named-by-the-person"));
    let came = tie("2.1.9", &updated, &Next::Named(named.clone()), same, newer, says("2.1.2"));
    assert_eq!(came, Tie::Stayed { still: "2.1.2".into(), elsewhere: None });
    let told = format!("{came:?} {:?}", Next::Named(named));
    assert!(!told.contains("named-by-the-person"), "no place of the person's own is in what is told or logged: {told}");
}

#[test]
fn a_program_that_says_a_higher_version_than_the_one_that_changed_is_not_named_as_another_copy() {
    let (updated, run) = (place("one"), place("other"));
    assert_eq!(
        tie("2.1.9", &updated, &Next::Found(run), same, newer, says("3.0.0")),
        Tie::Stayed { still: "3.0.0".into(), elsewhere: None },
        "the copy that runs is not older, so the row has no other copy to send the person to"
    );
}

#[test]
fn a_program_that_does_not_say_its_version_is_told_as_one_that_could_not_be_read_and_why() {
    let (updated, run) = (place("one"), place("other"));
    let silent = |_: &Path| Err("it did not answer".to_string());
    assert_eq!(tie("2.1.9", &updated, &Next::Found(run.clone()), same, newer, silent), Tie::Unread { why: "it did not answer".into() });
    assert_eq!(tie("2.1.9", &updated, &Next::Named(run), same, newer, silent), Tie::Unread { why: "it did not answer".into() });
}

#[test]
fn a_word_names_a_program_only_as_a_whole_place() {
    let whole = place("named");
    assert_eq!(named_program(whole.as_os_str()), Some(whole));
    assert_eq!(named_program(OsStr::new("")), None, "an empty word names none: the adapter takes it for none");
    assert_eq!(named_program(OsStr::new("claude")), None, "a bare name is found by the adapter's own rules");
    assert_eq!(named_program(OsStr::new("bin/claude")), None, "a place that is relative to the folder of a Thread is the adapter's to find");
}

fn codex(name: &str) -> PathBuf {
    std::env::temp_dir().join("made-up-places").join(name).join("codex")
}

/// What the next Thread of Codex runs where the person's environment holds `adapter` as `CODEX_PATH` and `relay` as `CURSIO_CODEX`, this file is Cursio's own or not, and the places have `found`.
fn runs(adapter: Option<&str>, relay: Option<&str>, is_cursio: bool, found: Option<&PathBuf>) -> Next {
    codex_next(adapter.map(OsStr::new), relay.map(OsStr::new), is_cursio, found.cloned())
}

#[test]
fn the_word_that_the_adapter_runs_comes_before_the_relays_and_before_any_copy_that_is_found() {
    let (adapter, relay, found) = (codex("adapter-word"), codex("relay-word"), codex("found"));
    let (adapter_word, relay_word) = (adapter.to_str().unwrap(), relay.to_str().unwrap());
    for is_cursio in [true, false] {
        assert_eq!(runs(Some(adapter_word), Some(relay_word), is_cursio, Some(&found)), Next::Named(adapter.clone()), "CODEX_PATH wins over CURSIO_CODEX and the places (Cursio's own: {is_cursio})");
        assert_eq!(runs(Some(adapter_word), None, is_cursio, None), Next::Named(adapter.clone()), "and needs neither of them");
    }
}

#[test]
fn a_codex_path_that_names_no_whole_place_is_the_adapters_to_find_and_nothing_below_it_is_asked() {
    let (relay, found) = (codex("relay-word"), codex("found"));
    for word in ["", "codex", "bin/codex", "./codex"] {
        assert_eq!(
            runs(Some(word), Some(relay.to_str().unwrap()), true, Some(&found)),
            Next::Unknown,
            "the word {word:?} is the adapter's; the relay is not put in front of it, so its word and the places say nothing of what runs"
        );
    }
}

#[test]
fn without_a_codex_path_the_relay_runs_its_word_then_the_copy_that_is_found_and_only_in_cursios_own_file() {
    let (relay, found) = (codex("relay-word"), codex("found"));
    let relay_word = relay.to_str().unwrap();
    assert_eq!(runs(None, Some(relay_word), true, Some(&found)), Next::Named(relay.clone()), "the relay's word comes before the copy that is found");
    assert_eq!(runs(None, Some(relay_word), true, None), Next::Named(relay.clone()), "and needs no copy");
    assert_eq!(runs(None, None, true, Some(&found)), Next::Found(found.clone()), "with no word the relay runs the copy that the places have");
    assert_eq!(runs(None, Some(""), true, Some(&found)), Next::Found(found.clone()), "an empty word names none");
    assert_eq!(runs(None, Some(relay_word), false, Some(&found)), Next::Unknown, "any file that is not Cursio's own has no relay: the adapter runs the program of its package");
    assert_eq!(runs(None, None, false, Some(&found)), Next::Unknown);
}

#[test]
fn a_relay_word_that_names_no_whole_place_is_not_taken_for_none_and_no_copy_is_guessed_in_its_stead() {
    let found = codex("found");
    for word in ["codex", "codex-beta", "bin/codex", "./codex"] {
        assert_eq!(runs(None, Some(word), true, Some(&found)), Next::Unknown, "the relay looks {word:?} up in the adapter's own folders: what it finds is not known here");
    }
}

#[test]
fn where_the_relay_has_nothing_to_run_but_the_bare_name_nothing_is_known() {
    assert_eq!(runs(None, None, true, None), Next::Unknown, "no word and no copy: the relay runs the bare `codex` of the adapter's own folder");
    assert_eq!(runs(None, Some(""), true, None), Next::Unknown);
}

#[cfg(unix)]
#[test]
fn a_place_that_is_not_text_is_read_as_the_relay_reads_it() {
    use std::os::unix::ffi::OsStringExt;
    let bytes = std::ffi::OsString::from_vec(b"/made-up-places/\xff/codex".to_vec());
    let (found, odd) = (codex("found"), PathBuf::from(&bytes));
    // `CURSIO_CODEX` that is not text is none to the relay (`env::var` fails), so the copy that is found stands.
    assert_eq!(codex_next(None, Some(bytes.as_os_str()), true, Some(found.clone())), Next::Found(found.clone()));
    // A copy that is found at a place that is not text is left to the bare name (`program_among`), which is not known here.
    assert_eq!(codex_next(None, None, true, Some(odd)), Next::Unknown);
    // `CODEX_PATH` is the adapter's own word, and the adapter reads whatever bytes it is given.
    assert_eq!(codex_next(Some(bytes.as_os_str()), None, false, None), Next::Named(PathBuf::from(&bytes)));
}

#[test]
fn a_codex_that_the_person_named_is_where_the_update_stayed_and_is_not_named_back() {
    // The update changed the copy that is found, and the word of the person's own names another file that says the old version.
    let (found, named) = (codex("found"), codex("pinned-by-the-person"));
    let next = runs(Some(named.to_str().unwrap()), None, false, Some(&found));
    let came = tie("0.46.0", &found, &next, same, newer, says("0.45.0"));
    assert_eq!(came, Tie::Stayed { still: "0.45.0".into(), elsewhere: None });
    let told = format!("{came:?} {next:?}");
    assert!(!told.contains("pinned-by-the-person"), "no place of the person's own is in what is told or logged: {told}");
    // The relay's word, and the word of the adapter that comes first, are read as the one that runs: the one that says the new version leaves the update done.
    let (pinned, other) = (codex("pinned"), codex("other"));
    let next = runs(Some(pinned.to_str().unwrap()), Some(other.to_str().unwrap()), true, Some(&found));
    assert_eq!(tie("0.46.0", &found, &next, same, newer, says("0.46.0")), Tie::Took, "what runs is the adapter's word, and it says the new version");
    let next = runs(None, Some(other.to_str().unwrap()), true, Some(&found));
    assert_eq!(tie("0.46.0", &found, &next, same, newer, says("0.45.0")), Tie::Stayed { still: "0.45.0".into(), elsewhere: None }, "what runs is the relay's word");
}

// ---- a Thread that the person's own line starts: the facts of the line are handed in as plain values ------------------------------------------------------------------------------------------

#[test]
fn a_line_that_the_card_knows_is_told_as_the_cards_own_line_is() {
    let (handed, theirs) = (place("handed"), place("theirs"));
    assert_eq!(claude_next(true, Some(handed.clone()), None), Next::Found(handed.clone()), "no word of the person's: the copy that Cursio hands the adapter");
    assert_eq!(claude_next(true, None, Some(theirs.as_os_str())), Next::Named(theirs.clone()), "a whole place of the person's: the adapter runs it as it is");
    for word in ["", "claude", "bin/claude"] {
        assert_eq!(claude_next(true, None, Some(OsStr::new(word))), Next::Unknown, "the word {word:?} names no place that is told apart");
    }
    assert_eq!(claude_next(true, None, None), Next::Unknown, "no copy handed and no word: none is known");
}

#[test]
fn a_line_that_the_card_does_not_know_says_nothing_of_the_program_whatever_the_person_named_or_is_handed() {
    let (handed, theirs) = (place("handed"), place("theirs"));
    assert_eq!(claude_next(false, None, Some(theirs.as_os_str())), Next::Unknown, "a wrapper reads no word of Claude Code's");
    assert_eq!(claude_next(false, Some(handed), Some(theirs.as_os_str())), Next::Unknown, "and is handed no copy");
}

#[test]
fn only_a_line_that_runs_the_package_of_codex_has_the_relay_in_front_of_its_adapter() {
    let (found, adapter, relay) = (place("found"), place("adapter"), place("relay"));
    let cases = [
        (None, None, true),
        (None, None, false),
        (None, Some(relay.as_os_str()), true),
        (Some(adapter.as_os_str()), Some(relay.as_os_str()), true),
        (Some(OsStr::new("codex")), None, true),
        (Some(OsStr::new("")), Some(relay.as_os_str()), true),
    ];
    for (adapter_word, relay_word, is_cursio) in cases {
        assert_eq!(
            codex_line_next(true, adapter_word, relay_word, is_cursio, Some(found.clone())),
            codex_next(adapter_word, relay_word, is_cursio, Some(found.clone())),
            "the package's line is asked the card's order: {adapter_word:?} {relay_word:?} {is_cursio}"
        );
        assert_eq!(
            codex_line_next(false, adapter_word, relay_word, is_cursio, Some(found.clone())),
            Next::Unknown,
            "any other line runs what it carries, whatever the person's environment holds: {adapter_word:?} {relay_word:?} {is_cursio}"
        );
    }
}

#[test]
fn an_agent_that_is_its_own_program_is_known_only_where_the_line_names_its_file_by_a_whole_place() {
    let nightly = place("nightly");
    assert_eq!(program_next(Some(nightly.as_os_str()), true), Next::Named(nightly.clone()));
    for first in [Some(OsStr::new("gemini")), Some(OsStr::new("./gemini")), Some(OsStr::new("bin/gemini")), Some(OsStr::new("")), None] {
        assert_eq!(program_next(first, true), Next::Unknown, "{first:?}: a bare name is looked up by the Thread's own PATH, and a place that is relative is no whole place");
    }
    assert_eq!(program_next(Some(nightly.as_os_str()), false), Next::Unknown, "a launcher or a wrapper runs what it was written to run");
}

#[test]
fn an_update_is_told_for_the_program_that_a_line_of_the_persons_own_names_and_for_no_other() {
    let (updated, nightly) = (place("updated"), place("nightly"));
    let by_line = |first: &Path, is_card_program: bool| program_next(Some(first.as_os_str()), is_card_program);
    assert_eq!(
        tie("2.1.9", &updated, &by_line(&nightly, true), same, newer, says("2.1.3")),
        Tie::Stayed { still: "2.1.3".to_string(), elsewhere: None },
        "the file that the line names says the old version: the update did not reach it, and its place is not told back"
    );
    assert_eq!(tie("2.1.9", &updated, &by_line(&nightly, true), same, newer, says("2.1.9")), Tie::Took, "it says the new one: the update took for the Thread");
    assert_eq!(tie("2.1.9", &updated, &by_line(&updated, true), same, newer, never_read), Tie::Took, "the line names the copy that changed, and nothing is read");
    assert_eq!(tie("2.1.9", &updated, &by_line(&nightly, false), same, newer, never_read), Tie::Took, "a wrapper's program is not known: the update stands as it was told, and nothing is read");
    assert_eq!(tie("2.1.9", &updated, &by_line(&nightly, true), same, newer, |_| Err("it did not answer".to_string())), Tie::Unread { why: "it did not answer".to_string() }, "a file that says no version is told so");
}

#[test]
fn wrappers_are_programs_only_on_the_right_platform() {
    use super::thread_tie::launch_name;
    for name in ["OMP.CMD", "omp.exe", "omp.bat", "omp.ps1", "omp.com"] {
        assert!(launch_name("omp", name, true));
        assert!(!launch_name("omp", name, false));
    }
    for name in ["omp", "omp.js", "omp.cmd.exe", "other.exe"] {
        assert!(!launch_name("omp", name, true));
    }
}

#[cfg(unix)]
#[test]
fn the_next_launch_uses_the_highest_readable_release() {
    use super::thread_tie::best_copy;
    use std::process::Command;
    use std::os::unix::fs::OpenOptionsExt;
    use std::io::Write;
    let root = std::env::temp_dir().join(format!("omp-conflict-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let mut copies = Vec::new();
    for version in ["18.6.1", "19.1.0", "19.10.0", "19.2.0", "broken"] {
        let dir = root.join(version);
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("omp");
        let mut file = std::fs::OpenOptions::new().create_new(true).write(true).mode(0o700).open(&path).unwrap();
        writeln!(file, "#!/bin/sh\necho {version}").unwrap();
        copies.push(path);
    }
    let read = |file: &Path| {
        let out = Command::new(file).env_clear().arg("--version").output().unwrap();
        Ok(String::from_utf8(out.stdout).unwrap().trim().to_owned())
    };
    let old = &copies[0];
    assert_eq!(best_copy(old, &read(old).unwrap(), &copies, read, crate::update_version::is_newer), Some((copies[2].clone(), "19.10.0".into())));
    assert_eq!(best_copy(&copies[2], "19.10.0", &copies, read, crate::update_version::is_newer), None);
}

#[test]
fn a_saved_windows_wrapper_must_still_be_an_exact_candidate_on_restart() {
    use super::thread_tie::eligible;
    let folder = if cfg!(windows) { PathBuf::from(r"C:\Tools With Spaces") } else { PathBuf::from("/tools with spaces") };
    let wrapper = folder.join("omp.cmd");
    let names = || vec!["omp.exe".into(), "omp.cmd".into()];
    assert_eq!(eligible("omp", &wrapper, &[folder.clone()], names(), true, |path| path == wrapper), Some(wrapper.clone()));
    assert_eq!(eligible("omp", &wrapper, &[], names(), true, |_| true), None);
    assert_eq!(eligible("omp", &wrapper, &[folder.clone()], names(), true, |_| false), None);
    assert_eq!(eligible("omp", &folder.join("other.cmd"), &[folder.clone()], names(), true, |_| true), None);
    assert_eq!(eligible("omp", &wrapper, &[folder], vec!["omp.exe".into()], true, |_| true), None);
}
