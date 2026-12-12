//! What a helper's session is called by in the Sessions list: the words that another agent asked it, and not the mark that says who sent them (`control::tagged`). The first prompt of such a
//! session carries the mark, and the title is made from that prompt; a saved Thread (`chat::thread_file`) and its preview already leave the mark off, and the list of sessions is the
//! third place that names one by its first words.

use super::project_bound_tests::{claude_file, folder, homes_in, omp_file};
use super::*;

const MARK: &str = "[cursio: from pane 2 (Manager)] ";

#[test]
fn a_prompt_that_another_agent_sent_titles_the_session_by_its_words_and_not_by_its_mark() {
    assert_eq!(title_of("[cursio: from pane 2 (Manager)] Fix the parser").as_deref(), Some("Fix the parser"));
    assert_eq!(title_of("[cursio: from pane 7] Fix the parser").as_deref(), Some("Fix the parser"), "a sender whose pane has no name");
    // The words go over lines, and the title is the first line of them, whichever line the mark is on.
    assert_eq!(title_of("[cursio: from pane 2 (Manager)] First line\nsecond line").as_deref(), Some("First line"));
    assert_eq!(title_of("[cursio: from pane 2 (Manager)] \n\nOn the next line\nsecond").as_deref(), Some("On the next line"));
}

#[test]
fn what_is_no_mark_of_cursio_is_a_title_as_it_was_written() {
    // A person's words that look like a mark are words (`untagged` reads the mark that `tagged` makes and nothing else), and a mark with nothing behind it is no prompt.
    assert_eq!(title_of("[cursio: from pane x] hello").as_deref(), Some("[cursio: from pane x] hello"));
    assert_eq!(title_of("say [cursio: from pane 2 (Manager)] to him").as_deref(), Some("say [cursio: from pane 2 (Manager)] to him"), "only at the front");
    assert_eq!(title_of("[cursio: from pane 2 (Manager)] ").as_deref(), Some("[cursio: from pane 2 (Manager)]"), "a mark alone is the words of a person who typed it");
    // What a program made of a prompt is still no title, when it is what the sender sent.
    assert_eq!(title_of("[cursio: from pane 2 (Manager)] <command-name>/clear</command-name>"), None);
}

#[test]
fn the_name_that_an_agent_gave_a_session_from_its_first_words_has_no_mark_in_it() {
    assert_eq!(name_of("[cursio: from pane 2 (Manager)] Fix the parser").as_deref(), Some("Fix the parser"));
    assert_eq!(name_of("Fix the parser").as_deref(), Some("Fix the parser"));
    assert_eq!(name_of("[cursio: from pane x] Fix the parser").as_deref(), Some("[cursio: from pane x] Fix the parser"));
}

#[test]
fn the_sessions_list_of_a_project_titles_a_helper_by_what_it_was_asked_in_every_agents_file() {
    let dir = folder("sender-title");
    let (now, root) = (SystemTime::now(), dir.join("app"));
    let homes = homes_in(&dir);
    claude_file(&homes.claude, &root, "claude-helper", &format!("{MARK}Fix the parser"), 100, now);
    claude_file(&homes.claude, &root, "claude-person", "Fix the lexer", 200, now);
    omp_file(&homes.omp, &root, "omp-helper", &format!("{MARK}Write the lexer tests"), 300, now);
    let rows = earlier_listed(&root, &homes, 25, now);
    let titled = |id: &str| rows.iter().find(|past| past.id == id).map(|past| past.title.clone());
    assert_eq!(titled("claude-helper").as_deref(), Some("Fix the parser"), "the session of Claude Code that another agent began");
    assert_eq!(titled("claude-person").as_deref(), Some("Fix the lexer"), "a session of a person is as it was");
    assert_eq!(titled("omp-helper").as_deref(), Some("Write the lexer tests"), "the session of omp that another agent began");
    assert!(rows.iter().all(|past| !past.title.contains("cursio: from pane")), "no row of the list has a mark in its title: {:?}", rows.iter().map(|past| &past.title).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&dir);
}
