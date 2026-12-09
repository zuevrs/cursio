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

/// Where in a recording the answer to the person's `nth` message is (the line with the turn's `stopReason`), the first being 0.
fn ending(lines: &[String], nth: usize) -> usize {
    lines.iter().enumerate().filter(|(_, line)| line.contains("\"stopReason\"")).nth(nth).map(|(at, _)| at).expect("the recording has that turn's end")
}

/// The recording with a name for the work given in the second exchange, right after the person's second message: the line that names the session from the note, with these words.
fn named_in_the_second_exchange(lines: &mut Vec<String>, name: &str) {
    let frame = lines[naming(lines, NOTE_START)].replace(NOTE_START, name);
    let second = message(lines, 1);
    lines.insert(second + 1, frame);
}

fn replayed(label: &str, lines: &[String]) -> Vec<String> {
    replay_raw(VendorId::Hermes, &format!("[hermes: hermes/hermes_helper, {label}]"), &lines.join("\n"), false).lines
}

#[test]
fn the_tab_keeps_the_words_of_the_person_when_hermes_names_the_exchange_from_the_note() {
    let lines = replay(VendorId::Hermes, "hermes/hermes_helper").lines;
    assert!(titled(&lines).is_empty(), "no name is told for the summary of the note: {:?}", titled(&lines));
    // Mended to the new fact: a helper that went on after its call is told to the rail with a `task=` of its own (`Told subagent=`), which names no pane; only a `Told state=` line does.
    let named: Vec<&String> = lines.iter().filter(|line| line.starts_with("Told state=") && line.contains(" task=")).collect();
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

/// The turn that the agent named the session from the note in was stopped. The summary of the note is given after a turn that ended well, so none comes, and the name that the agent gives in the next exchange is
/// its name of the work, which is told. (Before, the hold stayed up for ever and this name was taken for the summary that never came.)
#[test]
fn a_name_for_the_work_is_told_when_the_first_turn_was_stopped_and_no_summary_came() {
    let mut lines = recording("hermes/hermes_helper");
    lines.remove(naming(&lines, SUMMARY));
    let first = ending(&lines, 0);
    lines[first] = lines[first].replace("\"end_turn\"", "\"cancelled\"");
    named_in_the_second_exchange(&mut lines, "Read README with a helper");
    let page = replayed("a stopped first turn", &lines);
    assert_eq!(titled(&page), vec!["{\"t\":\"titled\",\"title\":\"Read README with a helper\"}"], "{page:?}");
}

/// The same where the first turn failed: the agent answered it with an error.
#[test]
fn a_name_for_the_work_is_told_when_the_first_turn_failed_and_no_summary_came() {
    let mut lines = recording("hermes/hermes_helper");
    lines.remove(naming(&lines, SUMMARY));
    let first = ending(&lines, 0);
    lines[first] = "{\"jsonrpc\":\"2.0\",\"id\":3,\"error\":{\"code\":-32603,\"message\":\"the model stopped answering\"}}".to_string();
    named_in_the_second_exchange(&mut lines, "Read README with a helper");
    let page = replayed("a failed first turn", &lines);
    assert_eq!(titled(&page), vec!["{\"t\":\"titled\",\"title\":\"Read README with a helper\"}"], "{page:?}");
}

/// What the hold is for stays: the first turn ended well, so the summary of the note is on its way, and a later turn that was stopped before the summary came does not let it through as a name.
#[test]
fn the_summary_is_still_held_when_the_turn_after_a_good_one_was_stopped_before_it_came() {
    let mut lines = recording("hermes/hermes_helper");
    let summary = lines.remove(naming(&lines, SUMMARY));
    let second = ending(&lines, 1);
    lines[second] = lines[second].replace("\"end_turn\"", "\"cancelled\"");
    lines.insert(second + 1, summary);
    let page = replayed("a summary after a stopped second turn", &lines);
    assert!(titled(&page).is_empty(), "the summary is the note's whenever it comes: {:?}", titled(&page));
}

/// The agent gives the start of the note as the name when the turn is already over, and the turn was stopped: no summary comes after a turn that was stopped, so no hold is put up, and the name that the agent
/// gives in the next exchange is its name of the work, which is told. (Before, such a name put up a hold at once that waited for a summary that could not come and took that name for it.)
#[test]
fn a_name_for_the_work_is_told_when_the_note_was_named_after_a_stopped_turn() {
    let mut lines = recording("hermes/hermes_helper");
    let note = lines.remove(naming(&lines, NOTE_START));
    lines.remove(naming(&lines, SUMMARY));
    let first = ending(&lines, 0);
    lines[first] = lines[first].replace("\"end_turn\"", "\"cancelled\"");
    lines.insert(first + 1, note);
    named_in_the_second_exchange(&mut lines, "Read README with a helper");
    let page = replayed("the note named after a stopped turn", &lines);
    assert_eq!(titled(&page), vec!["{\"t\":\"titled\",\"title\":\"Read README with a helper\"}"], "{page:?}");
}

/// The agent gives the start of the note before any turn of the session has run, and the first turn is stopped. A summary can only follow a turn that ends well, so the hold waits for the end of that turn, which lets it go
/// as it does for a name given in the middle of the turn, and the name of the next exchange is told.
#[test]
fn a_name_for_the_work_is_told_when_the_note_was_named_before_a_first_turn_that_was_stopped() {
    let mut lines = recording("hermes/hermes_helper");
    let note = lines.remove(naming(&lines, NOTE_START));
    lines.remove(naming(&lines, SUMMARY));
    let first = message(&lines, 0);
    lines.insert(first, note);
    let end = ending(&lines, 0);
    lines[end] = lines[end].replace("\"end_turn\"", "\"cancelled\"");
    named_in_the_second_exchange(&mut lines, "Read README with a helper");
    let page = replayed("the note named before the first turn, which was stopped", &lines);
    assert_eq!(titled(&page), vec!["{\"t\":\"titled\",\"title\":\"Read README with a helper\"}"], "{page:?}");
}

/// What the hold is for stays: the name that comes after a turn that ended well is the start of the note, whose summary is on its way, and neither is told as a name.
#[test]
fn the_start_of_the_note_and_its_summary_are_both_held_when_the_name_comes_after_a_good_end() {
    let mut lines = recording("hermes/hermes_helper");
    let note = lines.remove(naming(&lines, NOTE_START));
    let first = ending(&lines, 0);
    lines.insert(first + 1, note);
    let page = replayed("the note named after a good end", &lines);
    assert!(titled(&page).is_empty(), "the note's start and its summary are the note's, whenever they come: {:?}", titled(&page));
}
