//! The words of the Changes panel are kept for one folder on one computer and for no other: a repository and its worktrees are told apart, so are the computers, and the three kinds of words of
//! a folder are three files. A file says what it was last told whatever the order of the typing, the pauses and the closes, so that a write that comes late never brings older words back. The
//! folder of drafts is the test's own (`use_test_draft_dir`).

use super::*;
use crate::testkit::scrollsave::use_test_draft_dir;

/// The places that a person with one repository has open at once: the repository, a worktree that stands beside it, one inside it, and a folder whose name begins with the same letters.
const LOOKALIKES: [&str; 4] = ["/work/app", "/work/app-fix", "/work/app/.worktrees/fix", "/work/app2"];

fn words_for(root: &str) -> String {
    format!("words for {root}")
}

#[test]
fn a_repository_and_its_worktrees_each_keep_their_own_message() {
    let drafts = use_test_draft_dir("typed-worktrees");
    let state = drafts.path();
    let mut typed = Typed::default();
    for root in LOOKALIKES {
        typed.write_commit(state, "", Path::new(root), &words_for(root));
    }
    let files: HashSet<PathBuf> = LOOKALIKES.iter().map(|root| scrollsave::draft_path(state, &commit_key("", Path::new(root)))).collect();
    assert_eq!(files.len(), LOOKALIKES.len(), "each folder has a file of its own");
    for root in LOOKALIKES {
        assert_eq!(Typed::default().take_back_commit(state, "", Path::new(root), true), Some(words_for(root)), "{root}");
    }

    // The commit of one of them takes its words and no others'.
    typed.write_commit(state, "", Path::new(LOOKALIKES[1]), "");
    assert!(Typed::default().take_back_commit(state, "", Path::new(LOOKALIKES[1]), true).is_none());
    for root in [LOOKALIKES[0], LOOKALIKES[2], LOOKALIKES[3]] {
        assert_eq!(Typed::default().take_back_commit(state, "", Path::new(root), true), Some(words_for(root)), "{root}");
    }
}

#[test]
fn the_same_folder_on_two_computers_keeps_two_messages() {
    let drafts = use_test_draft_dir("typed-machines-message");
    let state = drafts.path();
    let root = Path::new("/home/me/project");
    Typed::default().write_commit(state, "", root, "here");
    Typed::default().write_commit(state, "work", root, "there");
    assert_eq!(Typed::default().take_back_commit(state, "", root, true).as_deref(), Some("here"));
    assert_eq!(Typed::default().take_back_commit(state, "work", root, true).as_deref(), Some("there"));

    Typed::default().write_commit(state, "work", root, "");
    assert_eq!(Typed::default().take_back_commit(state, "", root, true).as_deref(), Some("here"), "the words of this computer stay when the other's go");
    assert!(Typed::default().take_back_commit(state, "work", root, true).is_none());
}

#[test]
fn the_three_kinds_of_words_of_one_folder_are_three_files_and_none_is_read_as_another() {
    let drafts = use_test_draft_dir("typed-three-kinds");
    let state = drafts.path();
    let root = Path::new("/work/project");
    let keys = [review_key("", root), commit_key("", root), unsaid_key("", root)];
    let files: HashSet<PathBuf> = keys.iter().map(|key| scrollsave::draft_path(state, key)).collect();
    assert_eq!(files.len(), 3);

    Typed::default().write_commit(state, "", root, "a message that is no comment");
    let mut typed = Typed::default();
    assert!(typed.take_back_review(state, "", root, false).is_none(), "a message is not read as the comments of a review");
    assert!(typed.take_back_unsaid(state, "", root, false).is_none(), "nor as words typed for a line");
    assert_eq!(Typed::default().take_back_commit(state, "", root, true).as_deref(), Some("a message that is no comment"));
}

/// The words that a box can hold, in the shapes that matter: none, blanks, one line, a message with a body, and the same with a space more.
const BOXES: [&str; 6] = ["", "  \n ", "a", "ab", "ab\n\ncd", "ab\n\ncd "];

/// Whatever the order of the typing and of the writes, a file says what the box held at the last write, and a write asked for words that the file holds already is not asked for at all
/// (`commit_stale`). The writes are those of the pause and of the close, and a write that is late asks what the box holds now, so it never writes what the box held before: this is that, over a
/// run of a few hundred steps on three folders that is the same on every machine.
#[test]
fn a_file_says_what_it_was_last_told_whatever_the_order_of_the_typing_and_the_writes() {
    let drafts = use_test_draft_dir("typed-order");
    let state = drafts.path();
    let roots = [Path::new("/work/one"), Path::new("/work/two"), Path::new("/work/three")];
    let mut typed = Typed::default();
    let mut file_says: [&str; 3] = [""; 3];
    let mut seed = 0x2545_f491_u32;
    let mut next = move |n: usize| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) as usize % n
    };
    for step in 0..300 {
        let (at, words) = (next(roots.len()), BOXES[next(BOXES.len())]);
        let kept = if words.trim().is_empty() { "" } else { words };
        assert_eq!(typed.commit_stale(roots[at], words), file_says[at] != kept, "step {step}: stale is whether the file is not what the box says");
        // The pause (or the close) is over for one step in three: it writes what is asked, if it is asked.
        if next(3) == 0 && typed.commit_stale(roots[at], words) {
            typed.write_commit(state, "", roots[at], words);
            file_says[at] = kept;
        }
        for (root, says) in roots.iter().zip(file_says) {
            assert_eq!(read_commit(state, "", root).as_deref().unwrap_or(""), says, "step {step}: the file of {} says what it was last told", root.display());
        }
    }
}
