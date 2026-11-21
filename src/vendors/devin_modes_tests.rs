//! The five modes that `session/new` of the real Devin CLI offered (version 3000.14.30821, 2026-11-21, in three runs and in a window of Cursio): `accept-edits` (its menu calls it Code, and a new session
//! began in it), `smart`, `ask`, `plan` and `bypass` (its menu calls it `Bypass Pe...`, a name that the record cut), one test for each. A Thread that says it is in one of them is read by the
//! mode, over the words its start line had (`power::reading_of`); what each mode lets Devin do without asking is the page of its commands that the program carries (read 2026-11-21), because no
//! run of a mode was made: the ids and the names are seen, and the meaning of each stands on that page and says so in the row.

use super::VendorId;
use super::power::{Level, mode_level, mode_row, reading_of, verdict_in};

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// The ladder has no order of its own (`Unknown` is not a step of it), so "as much as" is said here: the same level, or above it.
fn at_least(level: Level, floor: Level) -> bool {
    level == floor || level.above(floor)
}

/// What the row of `id` must say, and what that does to a Manager whose Thread is in the mode: its reading is the mode's whatever the start line was (the lowest start line and the highest
/// are both tried), and a helper that asks for more than the mode lets is refused.
fn the_mode(id: &str, name: &str, level: Level) {
    let card = VendorId::Devin.spec();
    let row = mode_row(card, id).unwrap_or_else(|| panic!("{id}: the card has no row for a mode that a session offered"));
    assert_eq!((row.id, row.name, row.level), (id, name, level), "{id}");
    assert_eq!(mode_level(card, id), level, "{id}");
    assert!(row.why.contains("session/new") && row.why.contains("2026-11-21"), "{id}: the row says the id was seen on a real session: {}", row.why);
    assert!(row.why.contains("CLI commands page (read on 2026-11-21"), "{id}: and that what it lets Devin do is the page's, the copy that the program carries: {}", row.why);

    for start in ["devin", "devin --permission-mode dangerous", "devin --permission-mode accept-edits"] {
        let reading = reading_of(&words(start), Some(id)).unwrap_or_else(|| panic!("{start}: it names Devin"));
        assert_eq!(reading.level, level, "{id} over `{start}`: the mode that it is in now is what it may do now");
        assert_eq!(reading.by_mode.map(|by| by.id), Some(id), "{id} over `{start}`: and the reading says that the mode decided");
    }

    let manager = words("devin");
    for (asked, allowed) in [(Level::Safe, true), (Level::Edits, at_least(level, Level::Edits)), (Level::Full, at_least(level, Level::Full))] {
        let said = verdict_in(asked, "Manager", Some(manager.as_slice()), Some(id));
        assert_eq!(said.is_ok(), allowed, "{id}: a helper that asks for {asked:?} from a Manager in this mode: {said:?}");
    }
}

#[test]
fn accept_edits_lets_it_change_files_and_asks_for_a_command() {
    // The menu of the real program calls this mode Code (`{"id": "accept-edits", "name": "Code"}`), so that is the name in lower case, as the field says; it said `accept edits` before the
    // names were seen.
    the_mode("accept-edits", "code", Level::Edits);
}

#[test]
fn smart_is_read_as_claude_codes_auto_is_files_change_without_asking() {
    the_mode("smart", "smart", Level::Edits);
}

#[test]
fn ask_is_read_only_and_so_safe() {
    the_mode("ask", "ask", Level::Safe);
}

#[test]
fn plan_proposes_and_changes_nothing_and_so_is_safe() {
    the_mode("plan", "plan", Level::Safe);
}

#[test]
fn bypass_approves_every_permission_and_so_is_full() {
    the_mode("bypass", "bypass", Level::Full);
}

#[test]
fn a_mode_that_no_session_offered_is_read_by_the_start_words_and_not_guessed() {
    for id in ["normal", "dangerous", "autonomous", "default", "Plan", "accept_edits", ""] {
        let reading = reading_of(&words("devin --permission-mode accept-edits"), Some(id)).expect("it names Devin");
        assert_eq!((reading.level, reading.by_mode.is_none()), (Level::Edits, true), "{id:?}: the words it began with decide");
    }
    let reading = reading_of(&words("devin"), None).expect("it names Devin");
    assert_eq!((reading.level, reading.by_mode.is_none()), (Level::Safe, true), "no mode heard: the words decide, and a plain start asks");
}

#[test]
fn a_manager_that_answers_every_ask_by_itself_is_full_whatever_its_mode_says() {
    let reading = reading_of(&words("cursio acp --approve all --name Devin -- devin acp"), Some("plan")).expect("it names Devin");
    assert_eq!((reading.level, reading.by_mode.is_none()), (Level::Full, true), "Cursio's own word answers the asks in plan mode too");
}
