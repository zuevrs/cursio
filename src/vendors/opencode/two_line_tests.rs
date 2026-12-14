//! What OpenCode's 2 line changes about its own screen (`Line`, `here.rs`): the words that begin it, the door of a second screen onto a session, and the box of its screens as the
//! reader of a typed-and-not-sent draft sees it. The program is never asked and no real one is started: a test says which line is on the computer (`forced`), and the pictures are
//! the rows of OpenCode 2.4.4's own screens at 110 columns, with the path of the scratch folder it was run in changed for another.

use super::here::forced;
use super::{Line, SPEC};
use crate::chat::{Choose, Setting};
use crate::sessions::Product;
use crate::sessions::join::{Asked, Served, server_answer};
use crate::vendors::draft_frame::{Held, look, read};
use crate::vendors::join::Door;
use crate::vendors::{VendorId, all};

pub(super) const SESSION: &str = "ses_2a0f";
/// A folder on this computer: a screen that is given one begins here, and the line of the program that is on it is what the words are written for.
pub(super) const HERE: Option<&str> = Some("/work/app");

fn setting(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    let choices = values.iter().map(|value| Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }).collect();
    Setting { id: id.into(), name: id.into(), category: category.into(), current: current.into(), choices, note: String::new() }
}

/// A Thread of OpenCode on `model`, in the mode `plan` of its agents.
pub(super) fn picks() -> Vec<Setting> {
    vec![setting("model", "model", "glm-5.3-flash", &["glm-5.3-flash", "big-pickle"]), setting("mode", "mode", "plan", &["build", "plan"])]
}

fn door_words(door: Door) -> (&'static [&'static str], Option<&'static str>) {
    match door {
        Door::Server { attach, password } => (attach, password),
        other => panic!("not a server's door: {other:?}"),
    }
}

// ---- the line that begins the screen ---------------------------------------------------------------

#[test]
fn a_screen_begins_with_the_model_and_the_agent_of_its_thread_only_where_its_program_is_read_as_the_1_line() {
    // Mended to the new fact (the table is `screen_line_tests.rs`): a program that said no version, or was not asked yet, was taken for the 1 line and given both flags, which a program
    // of the 2 line does not take on its screen. Nothing said is nothing read, and a line that is not read is the session's.
    let unread = Product::OpenCode.terminal_with_in(Some(SESSION), &picks(), HERE).expect("a screen");
    assert_eq!(unread, format!("opencode --session {SESSION}"), "a program that is not read is given the session's line and nothing else");
    {
        let _one = forced(Line::One);
        let one = Product::OpenCode.terminal_with_in(Some(SESSION), &picks(), HERE).expect("a screen");
        assert_eq!(one, format!("opencode --model glm-5.3-flash --agent plan --session {SESSION}"), "a program that is read as the 1 line takes both");
    }
    let _two = forced(Line::Two);
    let two = Product::OpenCode.terminal_with_in(Some(SESSION), &picks(), HERE).expect("a screen");
    assert_eq!(two, format!("opencode --session {SESSION}"), "the 2 line has neither flag on its own screen, so the session says the rest");
    assert_eq!(two, Product::OpenCode.terminal(Some(SESSION)).expect("a screen"));
    let new = Product::OpenCode.terminal_with_in(None, &picks(), HERE).expect("a screen");
    assert_eq!(new, "opencode", "a screen for no session is the program alone");
}

#[test]
fn a_screen_on_another_computer_is_the_sessions_line_because_its_program_cannot_be_read_from_here() {
    // Mended to the new fact: it was written for the card as it stands, which is the 1 line's words, for a program that may be of the 2 line.
    let _one = forced(Line::One);
    let there = Product::OpenCode.terminal_with_in(Some(SESSION), &picks(), None).expect("a screen");
    assert_eq!(there, format!("opencode --session {SESSION}"), "what was read here is not what runs there");
}

#[test]
fn only_opencode_is_changed_by_its_line_and_the_model_flag_a_helper_is_started_with_follows_it() {
    let _two = forced(Line::Two);
    for id in all() {
        let card = id.spec();
        if *id == VendorId::OpenCode {
            continue;
        }
        assert_eq!(card.terminal_model_flag_here(), card.terminal_model_flag, "{id:?}");
        assert_eq!(card.terminal_model_flag_read(), card.terminal_model_flag, "{id:?}");
        assert_eq!(card.join_here(), card.join, "{id:?}");
    }
    assert_eq!(SPEC.terminal_model_flag_here(), None);
    assert_eq!(SPEC.terminal_model_flag_read(), None);
    assert_eq!(crate::catalogue::terminal_model_flag(VendorId::OpenCode), None, "a helper started in a Terminal pane with a model is told that the card has no flag for it");
    drop(_two);
    // Mended to the new fact: with nothing read the helper's flag was the card's `--model`, the 1 line's, and is none now. The question of whether a model can be carried into a start at all
    // (`terminal_model_flag_here`) still answers with the card's flag, as it takes the program for the 1 line.
    assert_eq!(SPEC.terminal_model_flag_here(), Some("--model"));
    assert_eq!(SPEC.terminal_model_flag_read(), None);
    assert_eq!(crate::catalogue::terminal_model_flag(VendorId::OpenCode), None, "a program that is not read is told no flag");
    let _one = forced(Line::One);
    assert_eq!(SPEC.terminal_model_flag_read(), Some("--model"));
    assert_eq!(crate::catalogue::terminal_model_flag(VendorId::OpenCode), Some("--model"), "a program that is read as the 1 line takes it");
}

#[test]
fn the_line_is_taken_for_the_1_line_wherever_nothing_has_said_otherwise_and_is_read_only_where_something_has() {
    assert_eq!(Line::here(), Line::One);
    assert_eq!(Line::known_here(), None, "taken for the 1 line is not read as the 1 line");
    let _two = forced(Line::Two);
    assert_eq!(Line::here(), Line::Two);
    assert_eq!(Line::known_here(), Some(Line::Two));
    drop(_two);
    assert_eq!(Line::here(), Line::One, "a test's say ends with it");
    assert_eq!(Line::known_here(), None);
}

// ---- the door of a second screen -------------------------------------------------------------------

#[test]
fn a_second_screen_is_attach_on_the_1_line_and_server_and_session_on_the_2_line() {
    let served = Served { address: "http://127.0.0.1:4096".to_string(), password: false };
    let ask = |door: Door, served: &Served| {
        let (attach, password) = door_words(door);
        server_answer(Product::OpenCode, SESSION, attach, password, Some(served), |_| false)
    };
    assert_eq!(ask(SPEC.join_here(), &served), Asked::Screen(format!("opencode attach http://127.0.0.1:4096 --session {SESSION}")));
    let _two = forced(Line::Two);
    assert_eq!(ask(SPEC.join_here(), &served), Asked::Screen(format!("opencode --server http://127.0.0.1:4096 --session {SESSION}")));
    // Whether `serve` can be given a password is not known, so the door names no variable and a screen is never held back for want of one that Cursio made up.
    assert_eq!(door_words(SPEC.join_here()).1, None);
    let guarded = Served { password: true, ..served };
    assert_eq!(ask(SPEC.join_here(), &guarded), Asked::Screen(format!("opencode --server http://127.0.0.1:4096 --session {SESSION}")));
    // An address that is not one, or an id that cannot be typed, is refused as on the 1 line.
    assert_eq!(ask(SPEC.join_here(), &Served { address: "http://x:1 --dir /".to_string(), password: false }), Asked::NoAddress);
}

// ---- the box of its screens ------------------------------------------------------------------------

/// A picture of OpenCode 2.4.4's own screen at 110 columns, 33 rows: the rows that were drawn, each with its number from the top, and nothing on the others.
fn picture(rows: &[(usize, &str)]) -> String {
    let mut lines = vec![String::new(); 33];
    for (number, row) in rows {
        lines[number - 1] = row.to_string();
    }
    lines.join("\n") + "\n"
}

/// The first screen: the mark of the program, the box with its placeholder, the path beside the hint row under its edge, and the version on the last row.
const START: &[(usize, &str)] = &[
    (12, "                                                                     ▄"),
    (13, "                                    █▀▀█ █▀▀█ █▀▀█ █▀▀▄ █▀▀▀ █▀▀█ █▀▀█ █▀▀█"),
    (14, "                                    █  █ █  █ █▀▀▀ █  █ █    █  █ █  █ █▀▀▀"),
    (15, "                                    ▀▀▀▀ █▀▀▀ ▀▀▀▀ ▀▀▀▀ ▀▀▀▀ ▀▀▀▀ ▀▀▀▀ ▀▀▀▀"),
    (18, "                  ┃"),
    (19, "                  ┃  Ask anything… \"What is the tech stack of this project?\""),
    (20, "                  ┃"),
    (21, "                  ┃  Build · glm-5.3-flash router"),
    (22, "                  ╹▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀"),
    (23, "                  /home/me/work/app                         shift+tab agents  ctrl+p commands"),
    (33, "                                                                                                       2.4.4"),
];

/// A screen in a session: the strip of sessions on top, a message that was sent and its answer, and the box at the foot with the path and the size of the context under its edge.
const SESSION_SCREEN: &[(usize, &str)] = &[
    (1, "   PONG reply test               +"),
    (3, "  ┃"),
    (4, "  ┃  Reply with the single word PONG and nothing else."),
    (5, "  ┃"),
    (7, "     + 1 thought"),
    (9, "     PONG"),
    (11, "     Build · glm-5.3-flash · 4.0s · 212.1 tok/s"),
    (28, "  ┃"),
    (29, "  ┃"),
    (30, "  ┃"),
    (31, "  ┃  Build · glm-5.3-flash router"),
    (32, "  ╹▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀"),
    (33, "  /home/me/work/app                                                               6.3K (3%)  ctrl+p commands"),
];

/// `rows` with the row that holds the words of the box (`at`, its number) put in place by one row for each of `words`, under the bar that it had: the rows under it move down.
fn typed(rows: &[(usize, &str)], at: usize, words: &[&str]) -> String {
    let bar_margin = rows.iter().find(|(number, _)| *number == at).map(|(_, row)| row.chars().take_while(|ch| *ch == ' ').count()).expect("the row of the words");
    let pad = " ".repeat(bar_margin);
    let moved = words.len().max(1) - 1;
    let mut out: Vec<(usize, String)> = Vec::new();
    for (number, row) in rows {
        match *number {
            number if number < at => out.push((number, row.to_string())),
            number if number == at => {
                for (index, word) in words.iter().enumerate() {
                    out.push((at + index, if word.is_empty() { format!("{pad}┃") } else { format!("{pad}┃  {word}") }));
                }
            }
            number => out.push((number + moved, row.to_string())),
        }
    }
    let mut lines = vec![String::new(); 33 + moved];
    for (number, row) in out {
        lines[number - 1] = row;
    }
    lines.join("\n") + "\n"
}

#[test]
fn the_box_of_the_first_screen_of_the_2_line_is_empty_where_it_shows_its_placeholder_and_holds_what_is_typed() {
    let frame = &super::DRAFT_FRAME;
    assert_eq!(look(frame, &picture(START), 110), Held::Nothing, "the placeholder is the box's own words and a person's none");
    assert_eq!(read(frame, &picture(START), 110), None);
    // The path stands on the row under the edge, beside the hint: it is no bar and no part of the box, and no word of it is taken for what was typed.
    let one = typed(START, 19, &["fix the parser"]);
    assert_eq!(read(frame, &one, 110).as_deref(), Some("fix the parser"));
    let two = typed(START, 19, &["first row", "second row"]);
    assert_eq!(read(frame, &two, 110).as_deref(), Some("first row\nsecond row"));
    // What looks like the placeholder but is more is words.
    let more = typed(START, 19, &["Ask anything… \"What is it?\" and more"]);
    assert_eq!(look(frame, &more, 110), Held::Words("Ask anything… \"What is it?\" and more".to_string()));
}

#[test]
fn the_box_of_a_session_of_the_2_line_is_read_beside_the_message_that_was_sent_and_the_size_of_the_context() {
    let frame = &super::DRAFT_FRAME;
    assert_eq!(look(frame, &picture(SESSION_SCREEN), 110), Held::Nothing);
    let one = typed(SESSION_SCREEN, 29, &["fix the parser"]);
    assert_eq!(read(frame, &one, 110).as_deref(), Some("fix the parser"));
    let two = typed(SESSION_SCREEN, 29, &["first row", "second row"]);
    assert_eq!(read(frame, &two, 110).as_deref(), Some("first row\nsecond row"));
    // The message that was sent has the same bars far above, and is nothing of the box.
    assert!(!read(frame, &one, 110).unwrap_or_default().contains("PONG"));
}
