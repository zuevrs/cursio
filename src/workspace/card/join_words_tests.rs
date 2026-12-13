//! What `Join a session...` says (`build273_one_server_many_screens`, t4): the row of a session, the line of a list with none in it and the one line for each way a press can fail,
//! as the plain functions of `join_words` give them. No window: the words are pinned here letter for letter, and what the lines never hold is pinned with them (a line is one line,
//! and a line about a door that needs a token holds the name of the variable and never a token).

use super::*;
use crate::testkit::sessions::Known;
use crate::sessions::join::Asked;
use crate::sessions::{Doing, Product, Running};
use std::time::Duration;

fn running(product: Product, title: &str, began: Option<u64>, doing: Option<Doing>, now: SystemTime) -> Running {
    Running {
        product,
        id: "session-id".into(),
        folder: PathBuf::from("/work/app"),
        title: title.into(),
        since: began.map(|began| now - Duration::from_secs(began)),
        at: began.map_or(UNIX_EPOCH, |_| now),
        known: Known::Pid,
        file: None,
        doing,
    }
}

/// A moment well after the epoch, so that an age is a number of minutes and not a guess.
fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

#[test]
fn a_row_says_whose_session_it_is_whether_it_runs_or_waits_and_since_when() {
    let now = now();
    let codex = running(Product::Codex, "Fix the loader", Some(12 * 60), None, now);
    assert_eq!(row_detail(&codex, now), format!("{} \u{b7} running \u{b7} since 12m", Product::Codex.name()));
    let claude = running(Product::Claude, "Refactor the parser", Some(3 * 3600), Some(Doing::Waiting), now);
    assert_eq!(row_detail(&claude, now), format!("{} \u{b7} waiting \u{b7} since 3h", Product::Claude.name()));
    let fresh = running(Product::Codex, "Fix the loader", Some(20), Some(Doing::Working), now);
    assert_eq!(row_detail(&fresh, now), format!("{} \u{b7} running \u{b7} since <1m", Product::Codex.name()), "a session that works is running, as one that is idle is");
    // Where nothing says when it began, the row says nothing of it, and does not make a time up.
    let unknown = running(Product::Codex, "Fix the loader", None, None, now);
    assert_eq!(row_detail(&unknown, now), format!("{} \u{b7} running", Product::Codex.name()));
}

#[test]
fn only_a_session_that_asks_something_of_the_person_is_waiting() {
    for doing in [Doing::Working, Doing::Command, Doing::Idle, Doing::Background, Doing::Open] {
        assert_eq!(state_word(Some(doing)), "running", "{doing:?}");
    }
    assert_eq!(state_word(None), "running");
    assert_eq!(state_word(Some(Doing::Waiting)), "waiting");
}

#[test]
fn a_session_is_called_by_the_name_the_person_gave_it_else_the_agents_else_the_agents_own() {
    let now = now();
    let one = running(Product::Codex, "Fix the loader", Some(60), None, now);
    assert_eq!(name_of(&one, Some("Loader")), "Loader");
    assert_eq!(name_of(&one, Some("  ")), "Fix the loader", "a name of nothing but spaces is no name");
    assert_eq!(name_of(&one, None), "Fix the loader");
    let nameless = running(Product::Codex, "", Some(60), None, now);
    assert_eq!(name_of(&nameless, None), Product::Codex.name());
}

#[test]
fn a_name_that_is_long_or_has_a_break_in_it_is_cut_to_a_line() {
    let long = "Make the loader read the whole of the file in one go and then say how many lines there were";
    let line = ended(long);
    assert_eq!(line, "Make the loader read the whole of the fi\u{2026} is not running any more, so there is nothing to join");
    let broken = ended("Fix the loader\nthen the cache\r\nand more");
    assert!(!broken.contains('\n') && !broken.contains('\r'), "{broken:?}");
    assert_eq!(broken, "Fix the loader then the cache and more is not running any more, so there is nothing to join");
    assert_eq!(asking("Codex", "Fix the loader"), "Asking Codex about Fix the loader\u{2026}");
}

#[test]
fn every_way_that_a_press_fails_is_one_line_that_names_the_agent_and_says_what_is_the_matter() {
    let now = now();
    let codex = running(Product::Codex, "Fix the loader", Some(60), None, now);
    let cursor = running(Product::Cursor, "Port the cache", Some(60), None, now);
    let opencode = running(Product::OpenCode, "Add the cache", Some(60), None, now);
    let said = |row: &Running, asked: Asked| refusal(row, &name_of(row, None), &asked);
    assert_eq!(said(&codex, Asked::Ended).as_deref(), Some("Fix the loader is not running any more, so there is nothing to join"));
    assert_eq!(
        said(&codex, Asked::NoServer).as_deref(),
        Some("Codex has no shared server running, so a second screen for Fix the loader would start another Codex on it")
    );
    // Mended to the new fact: the shared server is reached on Windows too, so `NotHere` is no answer of Codex's door, and what the words say of a door that is nowhere is the general line.
    assert_eq!(said(&codex, Asked::NotHere).as_deref(), Some("Codex has no way to its sessions on this computer"));
    assert_eq!(
        said(&cursor, Asked::NotHere).as_deref(),
        Some(format!("{} keeps its sessions in tmux, which Cursio did not find on this computer", Product::Cursor.name()).as_str())
    );
    assert_eq!(
        said(&opencode, Asked::NoAddress).as_deref(),
        Some(format!("Cursio does not know where {}\u{2019}s server is: only the line that started it says", Product::OpenCode.name()).as_str())
    );
    assert_eq!(
        said(&codex, Asked::Unsaid("permission denied".to_string())).as_deref(),
        Some("Codex did not say whether Fix the loader still runs: permission denied")
    );
    assert_eq!(said(&codex, Asked::Screen("codex resume session-id".to_string())), None, "a screen is no refusal");
    for asked in [Asked::Ended, Asked::NoServer, Asked::NotHere, Asked::NoAddress, Asked::Token("OPENCODE_SERVER_PASSWORD"), Asked::Unsaid("it did not answer in time".to_string())] {
        for row in [&codex, &cursor, &opencode] {
            let line = said(row, asked.clone()).expect("a refusal");
            assert!(!line.contains('\n') && !line.trim().is_empty(), "{asked:?}: {line:?}");
        }
    }
}

#[test]
fn the_line_of_a_door_that_needs_a_token_has_the_agent_and_the_variable_and_no_token() {
    let now = now();
    let opencode = running(Product::OpenCode, "Add the cache", Some(60), None, now);
    let line = refusal(&opencode, "Add the cache", &Asked::Token("OPENCODE_SERVER_PASSWORD")).expect("a refusal");
    assert_eq!(line, format!("{} asks for a password to join: set OPENCODE_SERVER_PASSWORD before Cursio starts, then join again", Product::OpenCode.name()));
    // A token is only ever asked for by the name of the variable: there is nothing else in the answer to say, and nothing of the person's environment in the line.
    assert!(line.starts_with(Product::OpenCode.name()) && line.contains("OPENCODE_SERVER_PASSWORD"));
}

#[test]
fn a_list_with_nothing_in_it_says_so_and_names_the_agents_that_could_not_be_read() {
    assert_eq!(nothing(&[]), "No other session is running on this computer");
    assert_eq!(nothing(&["Codex"]), "No other session is running on this computer. What runs in Codex could not be read.");
    assert_eq!(nothing(&["Codex", "omp"]), "No other session is running on this computer. What runs in Codex and omp could not be read.");
}

#[test]
fn a_window_on_another_computer_says_where_its_sessions_are_joined() {
    assert_eq!(far("devbox"), "This window is on devbox: the sessions that run there are joined from the Cursio on it");
    assert_eq!(READING, "Reading what runs\u{2026}");
}

#[test]
fn an_agent_with_no_door_says_why_in_the_words_of_its_card() {
    for product in Product::all() {
        let Door::Nothing { why } = product.spec().join else { continue };
        let line = no_door(product.name(), why);
        assert!(line.starts_with(&format!("{} has no second screen: ", product.name())), "{line}");
        assert!(!line.contains('\n') && !why.is_empty(), "{line}");
    }
}
