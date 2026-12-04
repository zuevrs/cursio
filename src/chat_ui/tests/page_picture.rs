//! Which picture ends a turn (`page_picture::of_turn`): the last one that a call of a browser tool gave back in that turn, where the row of the call is behind a shut line,
//! and no other. The window that draws it is `window_tests/page_picture.rs`.

use super::*;
use crate::chat_ui::page_picture::{names_a_page_picture, of_turn, of_turn_now};

const SHOT: &str = "mcp__cursio__browser_screenshot";

fn user() -> Item {
    Item::User { text: "look at the page".into(), queued: false, files: Vec::new() }
}

fn said() -> Item {
    Item::Said("The page has a form.".into())
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 3 }
}

/// A call that went well, with the picture of a file of this name in what it printed when it has one.
fn call(id: &str, title: &str, picture: Option<&str>) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: "other".into(),
        state: ToolState::Done,
        details: picture.map(|name| vec![Detail::Output(format!("![image](file:///kept/{name})"))]).unwrap_or_default(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn opened(id: &str) -> Item {
    call(id, "mcp__cursio__browser_open", None)
}

fn shot(id: &str, name: &str) -> Item {
    call(id, SHOT, Some(name))
}

fn slots_of(items: &[Item]) -> Vec<Slot> {
    slots_when(Thoughts::On, Calls::Every, 0, items, &[], &chat_tools::Tree::of(items), 0, &[], None)
}

/// What ends the turn that the last footer of `items` ends, as the rows of `items` are set (`slots_when`).
fn page(items: &[Item]) -> Option<String> {
    let footer = items.iter().rposition(|item| matches!(item, Item::Footer { .. })).expect("a turn that ends");
    of_turn(items, &slots_of(items), footer).map(str::to_string)
}

/// The same, with the last call changed after the rows were set: a call that went another way than the rows were set for.
fn page_with_last_call_changed(items: &[Item], change: impl FnOnce(&mut Tool)) -> Option<String> {
    let footer = items.iter().rposition(|item| matches!(item, Item::Footer { .. })).expect("a turn that ends");
    let slots = slots_of(items);
    let mut items = items.to_vec();
    let last = items.iter_mut().rev().find_map(|item| if let Item::Tool(tool) = item { Some(tool) } else { None }).expect("a call");
    change(last);
    of_turn(&items, &slots, footer).map(str::to_string)
}

#[test]
fn the_last_picture_of_a_page_in_a_shut_run_is_the_one_that_ends_the_turn() {
    let items = vec![user(), opened("a"), shot("b", "first.png"), opened("c"), shot("d", "last.png"), said(), footer()];
    assert_eq!(page(&items).as_deref(), Some("file:///kept/last.png"));
}

#[test]
fn a_call_that_gave_no_picture_is_passed_over_for_the_one_before_it() {
    let items = vec![user(), opened("a"), shot("b", "first.png"), call("c", SHOT, None), said(), footer()];
    assert_eq!(page(&items).as_deref(), Some("file:///kept/first.png"));
}

#[test]
fn each_turn_has_its_own_picture_and_the_turn_before_is_not_looked_at() {
    let items = vec![
        user(),
        opened("a"),
        shot("b", "one.png"),
        said(),
        footer(),
        user(),
        opened("c"),
        call("d", "mcp__cursio__browser_snapshot", None),
        said(),
        footer(),
    ];
    let slots = slots_of(&items);
    assert_eq!(of_turn(&items, &slots, 4), Some("file:///kept/one.png"));
    assert_eq!(of_turn(&items, &slots, 9), None, "the second turn took no picture, and the first one's is not its");
}

#[test]
fn a_row_that_is_in_sight_at_rest_is_not_shown_again() {
    // One call and nothing else with it is a row of its own, and so is a run of work that the agent said nothing after: neither is a shut line.
    assert_eq!(page(&[user(), shot("a", "alone.png"), said(), footer()]), None, "a call that stands alone");
    assert_eq!(page(&[user(), opened("a"), shot("b", "open.png"), footer()]), None, "a run that the agent said nothing after, which stays open");
}

#[test]
fn a_line_of_work_that_was_opened_shows_the_row_of_the_call_and_the_end_of_the_turn_does_not_show_its_picture_again() {
    // The work is the items 1 to 3, one line that is shut at rest. `open` is what the view says of a run (`ChatView::run_open`): the item that it begins at, and whether it is shut at rest.
    let items = vec![user(), opened("a"), shot("b", "page.png"), opened("c"), said(), footer()];
    let slots = slots_of(&items);
    assert!(slots[1].shut && matches!(slots[1].shown, Shown::Run(_)), "the work is one shut line: {:?}", slots[1]);
    assert_eq!(of_turn(&items, &slots, 5), Some("file:///kept/page.png"), "at rest the line is shut");
    assert_eq!(of_turn_now(&items, &slots, 5, |_, _| false), Some("file:///kept/page.png"), "the line is shut");
    assert_eq!(of_turn_now(&items, &slots, 5, |first, _| first == 1), None, "the line was opened: the row of the call has the picture");
    assert_eq!(of_turn_now(&items, &slots, 5, |first, _| first == 7), Some("file:///kept/page.png"), "a line that begins at another item is open and this one is not");
}

#[test]
fn what_is_no_picture_of_a_page_or_did_not_go_well_is_not_the_end_of_the_turn() {
    let turn = |taken: Item| vec![user(), opened("a"), taken, said(), footer()];
    assert_eq!(page(&turn(call("b", "mcp__cursio__screen_screenshot", Some("screen.png")))), None, "a picture of the screen");
    assert_eq!(page(&turn(call("b", "Read screenshot.png", Some("read.png")))), None, "a picture that was read from a file");
    // The rows are set for a call that went well, and the call is then told to have gone another way: the rule is what is looked at.
    let items = turn(shot("b", "later.png"));
    assert_eq!(page(&items).as_deref(), Some("file:///kept/later.png"), "the call as it was set");
    assert_eq!(page_with_last_call_changed(&items, |tool| tool.state = ToolState::Failed), None, "a call that failed");
    assert_eq!(page_with_last_call_changed(&items, |tool| tool.state = ToolState::Stopped), None, "a call that the person stopped");
    assert_eq!(page_with_last_call_changed(&items, |tool| tool.parent = Some("agent-1".into())), None, "a step of a child agent");
}

#[test]
fn the_end_of_a_turn_is_measured_again_when_a_picture_of_a_page_comes_to_it() {
    // The same turn twice, the screenshot call with no picture and with one: the rows of the work are the same, and so are the words of the footer.
    let signed = |items: Vec<Item>| {
        let log = chat::ChatLog { items: items.into(), ..Default::default() };
        let slots = slots_of(&log.items);
        *crate::chat_ui::rows::signatures_from(&log, &slots, 0).last().expect("the rows of the turn")
    };
    let without = signed(vec![user(), opened("a"), call("b", SHOT, None), said(), footer()]);
    let with = signed(vec![user(), opened("a"), shot("b", "page.png"), said(), footer()]);
    assert_ne!(with, without, "the end of the turn has a row more once the picture is there");
    assert_eq!(signed(vec![user(), opened("a"), shot("b", "other.png"), said(), footer()]), signed(vec![user(), opened("a"), shot("b", "other.png"), said(), footer()]));
    assert_ne!(signed(vec![user(), opened("a"), shot("b", "other.png"), said(), footer()]), with, "and it is another row for another picture");
}

#[test]
fn the_name_of_a_call_says_a_picture_of_a_page_as_each_agent_words_it() {
    for title in ["mcp__cursio__browser_screenshot", "Tool: cursio/browser_screenshot", "mcp__playwright__browser_take_screenshot", "cursio_Browser_Screenshot"] {
        assert!(names_a_page_picture(title), "{title}");
    }
    for title in ["mcp__cursio__screen_screenshot", "mcp__cursio__browser_snapshot", "mcp__cursio__browser_open", "Read screenshot.png", "Bash"] {
        assert!(!names_a_page_picture(title), "{title}");
    }
}

#[test]
fn the_tool_of_a_browser_server_that_is_called_take_screenshot_says_a_picture_of_a_page_as_each_agent_words_it() {
    // The server of Chrome's DevTools has the tool `take_screenshot` and no word `browser` in the name of it: the server that it is of says what it takes a picture of.
    let missed: Vec<&str> = [
        "mcp__chrome-devtools__take_screenshot",
        "mcp__plugin_chrome-devtools-mcp_chrome-devtools__take_screenshot",
        "chrome-devtools: take_screenshot",
        "Tool: chrome-devtools/take_screenshot",
        "chrome-devtools_take_screenshot",
    ]
    .into_iter()
    .filter(|title| !names_a_page_picture(title))
    .collect();
    assert!(missed.is_empty(), "these names of a call say a picture of a page and were not taken for it: {missed:?}");
}

#[test]
fn a_take_screenshot_of_no_browser_and_what_stands_beside_one_of_a_browser_are_no_picture_of_a_page() {
    let taken: Vec<&str> = [
        // A tool of that name with no server, and the servers that take a picture of the screen.
        "take_screenshot",
        "mcp__screenshot__take_screenshot",
        "mcp__computer-use__take_screenshot",
        "computer-use: take_screenshot",
        // The words of a page, a call that takes no picture, and a read of a picture that is in a file of that name.
        "mcp__chrome-devtools__take_snapshot",
        "mcp__chrome-devtools__navigate_page",
        "chrome-devtools: take_memory_snapshot",
        "Read chrome-devtools/take_screenshot.png",
    ]
    .into_iter()
    .filter(|title| names_a_page_picture(title))
    .collect();
    assert!(taken.is_empty(), "these names of a call are no picture of a page and were taken for one: {taken:?}");
}

#[test]
fn the_picture_that_a_call_of_the_chrome_devtools_server_gave_ends_the_turn_as_the_one_of_the_tools_of_cursio_does() {
    let items = vec![user(), opened("a"), call("b", "mcp__chrome-devtools__take_screenshot", Some("devtools.png")), opened("c"), said(), footer()];
    assert_eq!(page(&items).as_deref(), Some("file:///kept/devtools.png"));
    // And the call of a server that takes a picture of the screen, with the same words for its tool, ends nothing.
    let screen = vec![user(), opened("a"), call("b", "mcp__screenshot__take_screenshot", Some("screen.png")), opened("c"), said(), footer()];
    assert_eq!(page(&screen), None);
}
