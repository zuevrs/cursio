//! The session that a brief says the work came from, and the sessions that a Thread was continued from, read back out of its pointers (`session_of_brief`,
//! `sessions_before`): what the lists of earlier sessions leave out while a tab that was continued carries their talk, for a Thread that was continued before the
//! window kept them (`chat_kept::Kept::carried`).

use super::*;
use std::path::Path;

/// The brief that a hand-off from `product` writes, as the window makes it.
fn brief_of(product: &str, session: Option<&str>, mode: HandoffMode) -> String {
    let origin = Origin { product: product.to_string(), session: session.map(str::to_string), folder: "/work/app".to_string(), branch: Some("main".to_string()) };
    Brief::from(&View { origin, items: &[], changed: &[] }).to_markdown_for(mode, &Extras::default(), DEFAULT_LIMIT)
}

/// A folder of the test's own that briefs are saved in, as `handoffs/` is.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-brief-session-{name}-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A brief saved in `dir` and the pointer that the new agent's first message makes to it.
fn saved(dir: &Path, from: &str, session: Option<&str>, at: u64) -> String {
    let path = save(dir, from, "Antigravity", &brief_of(from, session, HandoffMode::Full), at).unwrap();
    first_prompt(from, "/work/app", Where::File(&path))
}

#[test]
fn a_brief_says_the_session_it_came_from_in_every_mode() {
    for mode in [HandoffMode::Full, HandoffMode::SummaryAndDiff, HandoffMode::PlanOnly] {
        let markdown = brief_of("omp", Some("01a22245-0f3c-4e1b-9a77-5c0d2b8e6f10"), mode);
        assert_eq!(session_of_brief(&markdown).as_deref(), Some("01a22245-0f3c-4e1b-9a77-5c0d2b8e6f10"), "{mode:?}: {markdown}");
        assert_eq!(session_of_brief(&brief_of("omp", None, mode)), None, "{mode:?}: an agent that had said no session leaves none");
    }
}

#[test]
fn a_word_that_is_no_session_id_is_no_session() {
    for said in ["abc; rm -rf /", "-x", "two words", "", "a/b", &"x".repeat(201)] {
        let markdown = format!("# Handoff brief\n\n- Folder: /w\n- Came from: omp, session {said}\n");
        assert_eq!(session_of_brief(&markdown), None, "{said:?}");
    }
    // The line is looked for at the top only: a line of that shape far down the brief is some other text.
    let far = format!("# Handoff brief\n{}\n- Came from: omp, session late-1\n", "filler\n".repeat(BRIEF_HEAD_LINES));
    assert_eq!(session_of_brief(&far), None);
    // A name of an agent that has the words in it still gives the id after the last of them.
    assert_eq!(session_of_brief("- Came from: odd, session name, session real-2\n").as_deref(), Some("real-2"));
}

#[test]
fn each_pointer_names_the_session_its_switch_came_from_oldest_first_and_each_once() {
    let dir = folder("pointers");
    let first = saved(&dir, "omp", Some("old-a"), 1_791_900_000);
    let second = saved(&dir, "Claude Code", Some("old-b"), 1_791_900_100);
    let texts = [first.as_str(), "an ordinary message", second.as_str(), first.as_str()];
    assert_eq!(sessions_before(texts, &dir), ["old-a", "old-b"]);
}

#[test]
fn a_brief_that_is_inside_the_message_is_read_from_it() {
    let inline = first_prompt("omp", "/work/app", Where::Inline(&brief_of("omp", Some("old-inline"), HandoffMode::Full)));
    assert_eq!(sessions_before([inline.as_str()], Path::new("/nowhere")), ["old-inline"]);
}

#[test]
fn a_pointer_to_a_file_that_is_not_in_the_folder_of_the_briefs_is_not_read() {
    let (dir, other) = (folder("briefs"), folder("elsewhere"));
    let there = saved(&other, "omp", Some("not-ours"), 1_791_900_000);
    assert!(sessions_before([there.as_str()], &dir).is_empty(), "the words of a message send the window to no file that it did not write");
    assert_eq!(sessions_before([there.as_str()], &other), ["not-ours"], "and the same pointer is read where the briefs are");
}

#[test]
fn a_brief_that_is_gone_or_says_no_session_and_words_that_are_no_pointer_add_nothing() {
    let dir = folder("nothing");
    let none = saved(&dir, "omp", None, 1_791_900_000);
    let gone = first_prompt("omp", "/work/app", Where::File(&dir.join("20261128T000000Z-omp-to-codex.md")));
    let typed = "You are continuing work that was started in a new job, and I need a CV that says so.";
    assert!(sessions_before([none.as_str(), gone.as_str(), typed, ""], &dir).is_empty());
}
