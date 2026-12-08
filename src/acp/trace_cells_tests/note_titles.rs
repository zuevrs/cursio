//! The name of a tab for an agent that names an exchange from Cursio's own note (Hermes Agent, Devin): the pane keeps the person's own words until the agent names real work.
//!
//! The wire is the recording of Hermes Agent (`hermes/hermes_helper`): its first name for the session is the start of the note, cut with an ellipsis, and its second one, about two seconds after the end of the turn, is a summary of
//! the note and names no work. A case that no recording has (the summary after a message that was queued behind the turn has begun, a name for the third exchange) takes the file and moves or adds one line of it.

use super::*;

const NOTE_START: &str = "Cursio, the app this Thread runs in, tells you\u{2026}";
const SUMMARY: &str = "Understanding Cursio thread environment";

/// The `titled` lines of a replay: the names that a window is told.
fn titled(lines: &[String]) -> Vec<&String> {
    lines.iter().filter(|line| line.starts_with("{\"t\":\"titled\"")).collect()
}

/// The lines of a recording of the corpus as they are.
fn recording(trace: &str) -> Vec<String> {
    let path = traces_dir().join(format!("{trace}.jsonl"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display())).lines().map(str::to_string).collect()
}

/// Where in a recording the line that gives the session this name is.
fn naming(lines: &[String], name: &str) -> usize {
    lines.iter().position(|line| line.contains(&format!("\"title\":\"{name}\""))).unwrap_or_else(|| panic!("the recording names the session {name:?}"))
}

/// Where in a recording the person's `nth` message is, the first being 0.
fn message(lines: &[String], nth: usize) -> usize {
    lines.iter().enumerate().filter(|(_, line)| line.contains("\"person\":\"say\"")).nth(nth).map(|(at, _)| at).expect("the recording has that message")
}

fn replayed(label: &str, lines: &[String]) -> Vec<String> {
    replay_raw(VendorId::Hermes, &format!("[hermes: hermes/hermes_helper, {label}]"), &lines.join("\n"), false).lines
}

#[test]
fn the_tab_keeps_the_words_of_the_person_when_hermes_names_the_exchange_from_the_note() {
    let lines = replay(VendorId::Hermes, "hermes/hermes_helper").lines;
    assert!(titled(&lines).is_empty(), "no name is told for the summary of the note: {:?}", titled(&lines));
    let named: Vec<&String> = lines.iter().filter(|line| line.starts_with("Told") && line.contains(" task=")).collect();
    assert_eq!(named.len(), 3, "each message of the person names the pane once, and nothing else does: {named:?}");
    assert!(named[0].starts_with("Told state=Working task=\"Use delegate_task to have a sub-agent read README.md"), "the first words of the person are the name: {}", named[0]);
    assert!(named.iter().all(|line| line.starts_with("Told state=Working task=\"Use delegate_task")), "{named:?}");
}

/// A message that was queued behind the turn begins the moment the turn ends, and the summary comes about two seconds later, in the second exchange (`hermes/hermes_attachments`: the person's second message is at 1.3 s, the name at 1.9 s).
#[test]
fn the_summary_of_the_note_is_held_when_the_next_message_has_already_begun() {
    let mut lines = recording("hermes/hermes_helper");
    let summary = lines.remove(naming(&lines, SUMMARY));
    let second = message(&lines, 1);
    lines.insert(second + 1, summary);
    let page = replayed("the summary after the second message", &lines);
    assert!(titled(&page).is_empty(), "the summary is the note's whenever it comes: {:?}", titled(&page));
}

#[test]
fn a_name_after_the_summary_of_the_note_is_the_name_of_the_work() {
    let mut lines = recording("hermes/hermes_helper");
    let frame = lines[naming(&lines, NOTE_START)].replace(NOTE_START, "Parallel and background helpers");
    let third = message(&lines, 2);
    lines.insert(third + 1, frame);
    let page = replayed("a name in the third exchange", &lines);
    assert_eq!(titled(&page), vec!["{\"t\":\"titled\",\"title\":\"Parallel and background helpers\"}"], "{page:?}");
    let said = page.iter().rposition(|line| line.starts_with("Person says")).expect("the third message");
    assert!(page.iter().position(|line| line.starts_with("{\"t\":\"titled\"")).is_some_and(|at| at > said), "it is the third exchange's name");
    assert!(page.iter().any(|line| line.starts_with("Told") && line.contains("task=\"Parallel and background helpers\"")), "the pane is called by it: {page:?}");
}

/// Hostile: an agent that has not given the start of the note as a name has shown nothing of naming from it, so its first name is taken whatever words it holds.
#[test]
fn a_first_name_is_taken_when_the_agent_has_not_shown_that_it_names_from_the_note() {
    let mut lines = recording("hermes/hermes_helper");
    let at = naming(&lines, SUMMARY);
    let summary = lines[at].replace(SUMMARY, "Read README with a helper");
    lines[at] = summary;
    lines.remove(naming(&lines, NOTE_START));
    let page = replayed("no start of the note", &lines);
    assert_eq!(titled(&page), vec!["{\"t\":\"titled\",\"title\":\"Read README with a helper\"}"], "{page:?}");
}

/// Hostile: the names of the first exchange of an agent whose recording carries no note are told as they were, and so are Hermes Agent's own (`hermes_attachments` names its session twice, neither from the note).
#[test]
fn the_names_of_agents_that_do_not_name_from_the_note_are_taken() {
    for (vendor, trace, names) in [
        (VendorId::Droid, "droid/droid_helper", 1),
        (VendorId::Grok, "grok/grok_helper", 1),
        (VendorId::Grok, "grok/grok_title", 1),
        (VendorId::Antigravity, "antigravity/antigravity_helper", 1),
        (VendorId::OpenCode, "opencode/opencode_helpers", 1),
        (VendorId::Hermes, "hermes/hermes_attachments", 2),
    ] {
        let lines = replay(vendor, trace).lines;
        assert_eq!(titled(&lines).len(), names, "[{trace}] {:?}", titled(&lines));
    }
}

/// The summary is held once: a session that the agent names a second time, after the summary, is told the name.
#[test]
fn only_one_name_is_held_for_the_note() {
    let mut lines = recording("hermes/hermes_helper");
    let again = lines[naming(&lines, SUMMARY)].replace(SUMMARY, "Read README twice");
    let at = naming(&lines, SUMMARY);
    lines.insert(at + 1, again);
    let page = replayed("two names after the note", &lines);
    assert_eq!(titled(&page), vec!["{\"t\":\"titled\",\"title\":\"Read README twice\"}"], "{page:?}");
}
