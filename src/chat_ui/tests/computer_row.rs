//! The words of a call of computer use, with no window (b3377, Cursor's `Using computer`): which calls are one, what the row says of the call at work and gone, what the caption of the picture that
//! it carries says and where the pointer was. Pure: `chat_tools` has the facts and `rich::server_row` the row; `window_tests/computer_row.rs` is what the window draws of them. The words are
//! compared with the constants that say them, so that a word of the row changes in one place.

use crate::chat::{Tool, ToolState};
use crate::chat_tools::{self as tools, SCREENSHOT, SCREENSHOT_FULL, USED_COMPUTER, USING_COMPUTER};
use crate::chat_ui::rich::{ServerRow, server_row};

fn using() -> &'static str {
    tr!(USING_COMPUTER)
}

fn used() -> &'static str {
    tr!(USED_COMPUTER)
}

fn shot() -> &'static str {
    tr!(SCREENSHOT)
}

fn full() -> &'static str {
    tr!(SCREENSHOT_FULL)
}

fn running(kind: &str, title: &str) -> Tool {
    Tool {
        id: "c1".into(),
        title: title.into(),
        kind: kind.into(),
        state: ToolState::Running,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    }
}

fn computer(row: ServerRow) -> (&'static str, Option<String>) {
    match row {
        ServerRow::Computer { verb, name } => (verb, name),
        other => panic!("not the row of computer use: {other:?}"),
    }
}

#[test]
fn the_screen_tools_of_cursio_and_a_computer_tool_of_any_server_are_computer_use_and_no_other_call_is() {
    // Cursio's own tools of the screen, in either agent's wording of a tool of a server.
    for title in ["mcp__cursio__screen_click", "mcp__cursio__screen_screenshot", "Tool: cursio/screen_type", "mcp__cursio__screen_windows", "mcp__cursio__screen_tree", "Tool: cursio/screen_drag"] {
        assert!(tools::computer_use(title), "{title}");
    }
    // The tool that computer use is called by on a server of its own, with the case, the underscores and the date of its version put aside.
    for title in ["mcp__desk__computer", "mcp__desk__computer_use", "Tool: desk/computer_20250124", "mcp__desk__ComputerUse", "mcp__desk__computer-use"] {
        assert!(tools::computer_use(title), "{title}");
    }
    // Every tool of a server that is called for computer use is one, whatever the tool is called.
    for title in ["mcp__computer-use__take_screenshot", "Tool: computer_use/left_click", "mcp__Computer-Use__type"] {
        assert!(tools::computer_use(title), "{title}");
    }
    // Any other tool of Cursio's, a name that only begins like the tool of a computer, the screen tools' name on another server, the same names with no server, and nothing.
    for title in [
        "mcp__cursio__pane_list",
        "mcp__cursio__machines",
        "mcp__cursio__screens",
        "mcp__cursio2__screen_click",
        "mcp__desk__screen_click",
        "mcp__desk__computers",
        "mcp__desk__computer_list",
        "mcp__computer-user__click",
        "mcp__computers__list",
        "screen_click",
        "computer",
        "Bash",
        "",
    ] {
        assert!(!tools::computer_use(title), "{title}");
    }
}

#[test]
fn the_row_of_a_call_says_using_computer_while_it_goes_and_used_computer_after_it_and_names_the_tool_that_has_a_name_of_its_own() {
    let at_work = computer(server_row("mcp__cursio__screen_click", Some("x: 1, y: 2"), ToolState::Running));
    assert_eq!(at_work, (using(), Some("screen_click".to_string())));
    // The call went well, or the person stopped it: the row says it was used.
    for state in [ToolState::Done, ToolState::Stopped] {
        assert_eq!(computer(server_row("Tool: cursio/screen_click", None, state)), (used(), Some("screen_click".to_string())), "{state:?}");
    }
    assert_ne!(using(), used());
    // Mended to the new fact: a call that went wrong was no use of the computer, and its row says it was attempted, in the words of the one table of the failed verbs (`attempted_words`) that the
    // row of every other call asks, whichever tool of the screen it is; only a call that failed says it.
    let attempted = tools::attempted_words("computer", ToolState::Failed).expect("the table has words for a call of computer use that failed");
    assert_ne!(attempted, used());
    assert_eq!(computer(server_row("Tool: cursio/screen_click", None, ToolState::Failed)), (attempted, Some("screen_click".to_string())));
    assert_eq!(computer(server_row("mcp__desk__computer", None, ToolState::Failed)), (attempted, None));
    for state in [ToolState::Running, ToolState::Done, ToolState::Stopped] {
        assert_eq!(tools::attempted_words("computer", state), None, "{state:?}: only a call that failed says it was attempted");
    }
    // The tool that is the computer itself has no name of its own to say after the verb: the verb says it.
    assert_eq!(computer(server_row("mcp__desk__computer", Some("action: key"), ToolState::Done)), (used(), None));
    assert_eq!(computer(server_row("mcp__desk__computer_20250124", None, ToolState::Running)), (using(), None));
    // A tool of a server that is called for computer use has its own name, which says what it does.
    assert_eq!(computer(server_row("mcp__computer-use__take_screenshot", None, ToolState::Done)), (used(), Some("take_screenshot".to_string())));
    // A tool that is no computer use is a row of two names, as it was.
    assert!(matches!(server_row("mcp__cursio__pane_list", None, ToolState::Running), ServerRow::Tool { .. }));
    assert!(matches!(server_row("mcp__desk__screen_click", None, ToolState::Done), ServerRow::Tool { .. }));
}

#[test]
fn the_line_over_the_field_says_using_computer_for_a_call_that_goes_on_and_nothing_new_for_any_other() {
    assert_eq!(tools::step_words(&running("other", "mcp__cursio__screen_screenshot")).as_deref(), Some(using()));
    assert_eq!(tools::step_words(&running("other", "Tool: desk/computer")).as_deref(), Some(using()));
    // A call that is done is no step that goes on; a tool of a server that is no computer use says the names it said.
    let done = Tool { state: ToolState::Done, ..running("other", "mcp__cursio__screen_screenshot") };
    assert_eq!(tools::step_words(&done), None);
    let other = tools::step_words(&running("other", "mcp__cursio__pane_list")).unwrap();
    assert!(other.contains("pane_list") && other != using(), "{other}");
}

#[test]
fn the_place_of_the_pointer_is_what_the_call_was_given_and_only_where_it_was_given_both_numbers() {
    assert_eq!(tools::pointer_of("x: 412, y: 220, window: 12"), Some((412, 220)));
    assert_eq!(tools::pointer_of("window: 12, x: 5.6, y: -3"), Some((6, -3)), "whole points, rounded, and a place left of the screen's corner stays as it is");
    assert_eq!(tools::pointer_of("from_x: 1, from_y: 2, to_x: 30, to_y: 40, +1 more"), Some((30, 40)), "a drag ends where it lets go");
    assert_eq!(tools::pointer_of("x: 5"), None, "one number is no place");
    assert_eq!(tools::pointer_of("ref: 3, window: 5"), None, "an element is no place");
    assert_eq!(tools::pointer_of("x: left, y: 2"), None);
    assert_eq!(tools::pointer_of("max: 1, y: 2"), None, "a key that only ends like x is no x");
    assert_eq!(tools::pointer_of(""), None);
    // The numbers are in the words that say it, in the order that a place is said.
    let said = tools::position_words((412, 220));
    assert!(said.find("412").unwrap() < said.find("220").unwrap(), "{said}");
}

#[test]
fn the_caption_of_a_picture_says_full_where_no_window_app_region_or_zoom_is_named() {
    for named in ["window: 12", "app: Safari", "region: [4]", "x: 1, zoom: 2"] {
        assert_eq!(tools::screenshot_caption(Some(named)), shot(), "{named}");
    }
    for bare in [None, Some(""), Some("x: 1, y: 2"), Some("action: screenshot"), Some("windows: 3")] {
        assert_eq!(tools::screenshot_caption(bare), full(), "{bare:?}");
    }
    assert_ne!(shot(), full());
    assert!(full().starts_with(shot()), "the full one says what the other says, and one word more");
}
