//! What the save at the close of a pane leaves of the words in its prompt bar, against what is still on its way to the disk. The pause in the typing asks the writer of drafts (`later`) for a save and
//! goes on; the close of the pane saves what the field holds at once (`write_draft_in`, from `PromptBar::keep_words`), and that first waits for what was asked. So the words of the close are the
//! last on the disk, whoever asked before them: the older ask of the same bar, and the ask of another bar in the same folder, whose key it writes too. A field that was emptied leaves no
//! draft, whatever was still to be written. The writer is held back at its next ask (`later::hold_back`) so that each order is the one that a slow disk makes, and not the one that a quick disk
//! happens to.

use super::*;
use crate::atomic_file::kit;
use std::time::Duration;

fn keys(of: &[&str]) -> Vec<String> {
    of.iter().map(|key| (*key).to_string()).collect()
}

/// What the file of a draft holds, as the next start finds it: read as a file, so that nothing waits for the writer.
fn on_disk(state: &Path, key: &str) -> Option<String> {
    fs::read(draft_path(state, key)).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// The names of the files in the folder of drafts. A folder that is not there has none.
fn names(state: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(drafts_folder(state)).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// Runs `call` on a thread of its own, as the close of a pane runs on the window's, and gives the writer that is held back the time that a slow disk takes. The thread is the test's to join once
/// the writer is let go.
fn started<T: Send + 'static>(call: impl FnOnce() -> T + Send + 'static) -> std::thread::JoinHandle<T> {
    let running = std::thread::spawn(call);
    std::thread::sleep(Duration::from_millis(40));
    running
}

#[test]
fn the_save_at_a_close_is_not_taken_back_by_an_older_ask_of_the_same_bar() {
    let state = kit::folder("close-save-same-bar");
    let bar = keys(&["prompt-pane:61", "prompt-cwd:/work/close-save"]);
    let gate = later::hold_back();
    // The pause of a moment ago asked for its words, and the disk is behind with them.
    write_draft_later(state.clone(), bar.clone(), "git log --onel".into());
    // The pane is closed with the words that were typed after: the save of the close waits for the line.
    let closing = started({
        let (state, bar) = (state.clone(), bar.clone());
        move || write_draft_in(&state, &bar, "git log --oneline -5")
    });
    assert!(!closing.is_finished(), "the save of the close does not go past an ask that is still to be written");
    drop(gate);
    closing.join().unwrap().unwrap();
    for key in &bar {
        assert_eq!(on_disk(&state, key).as_deref(), Some("git log --oneline -5"), "under {key}: the words of the close stand, and the older ask is not written over them");
    }
    assert_eq!(read_draft_in(&state, &bar).as_deref(), Some("git log --oneline -5"));
    assert!(names(&state).iter().all(|name| name.ends_with(".draft")), "nothing of a write is left beside the drafts: {:?}", names(&state));
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn the_save_at_a_close_goes_after_the_older_ask_of_another_bar_in_the_same_folder() {
    let state = kit::folder("close-save-two-bars");
    // Two panes in one folder keep their own words by their numbers and share the key of the folder, which is what a bar that is opened there next is given.
    let (first, second) = (keys(&["prompt-pane:62", "prompt-cwd:/work/close-save"]), keys(&["prompt-pane:63", "prompt-cwd:/work/close-save"]));
    let gate = later::hold_back();
    write_draft_later(state.clone(), first.clone(), "words of the first bar".into());
    let closing = started({
        let (state, second) = (state.clone(), second.clone());
        move || write_draft_in(&state, &second, "words of the second bar, typed last")
    });
    assert!(!closing.is_finished(), "the save of the close waits for the ask of the other bar");
    drop(gate);
    closing.join().unwrap().unwrap();
    assert_eq!(on_disk(&state, "prompt-pane:62").as_deref(), Some("words of the first bar"), "the first bar's own words were written, and not lost to the close");
    assert_eq!(on_disk(&state, "prompt-pane:63").as_deref(), Some("words of the second bar, typed last"));
    assert_eq!(on_disk(&state, "prompt-cwd:/work/close-save").as_deref(), Some("words of the second bar, typed last"), "the folder keeps the words that were saved last, as it did when each was written in its turn");
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn a_field_that_was_emptied_before_the_close_leaves_no_draft_whatever_was_still_to_be_written() {
    let state = kit::folder("close-save-emptied");
    let bar = keys(&["prompt-pane:64", "prompt-cwd:/work/close-save-empty"]);
    // The words were written once, then a pause asked for them again and the disk is behind.
    write_draft_in(&state, &bar, "cargo test").unwrap();
    assert_eq!(read_draft_in(&state, &bar).as_deref(), Some("cargo test"));
    let gate = later::hold_back();
    write_draft_later(state.clone(), bar.clone(), "cargo test --release".into());
    // Then they were deleted down to a space and the pane was closed before the pause was over: the close saves what the field holds.
    let closing = started({
        let (state, bar) = (state.clone(), bar.clone());
        move || write_draft_in(&state, &bar, " ")
    });
    assert!(!closing.is_finished(), "the save of the close waits for the ask that is still to be written");
    drop(gate);
    closing.join().unwrap().unwrap();
    assert_eq!(names(&state), Vec::<String>::new(), "no file of the words that were deleted is left, under either key");
    assert_eq!(read_draft_in(&state, &bar), None, "and the next start finds nothing to put back");
    let _ = fs::remove_dir_all(&state);
}
