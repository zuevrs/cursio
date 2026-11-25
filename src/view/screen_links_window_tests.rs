//! The links of a pane's screen for the list `Open a link on the screen...` (`links::screen`, b3628), in a window of GPUI's test platform: the pane lists what a Command-click on its screen would
//! open, nearest the foot first; a pick of a path asks the window to open the file at its line (`TerminalViewEvent::OpenFile`) and a pick of an address hands it to the system, as the click does;
//! a link that a program marked is listed by its words; a kind of link that the setting `app_links` says `Never` to is not listed; and a pane whose program is the way to another computer lists
//! no path of its screen. The panes are stand-ins whose sessions are closed: no shell, no agent and no pty is used.
use super::path_link_window_tests::Pane;
use super::*;
use crate::links::screen::Found;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// A folder with a file in a folder of it.
fn project(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = crate::os_fs::canonical(scratch.create()).expect("the folder is there");
    std::fs::create_dir_all(root.join("src")).expect("a folder");
    std::fs::write(root.join("src/main.rs"), "fn main() {}\n").expect("a file");
    (scratch, root)
}

fn listed(cx: &mut TestAppContext, pane: &Pane) -> Vec<Found> {
    cx.update(|cx| pane.view.read(cx).screen_links(cx))
}

fn shown(found: &[Found]) -> Vec<String> {
    found.iter().map(|each| each.shown.clone()).collect()
}

fn pick(cx: &mut TestAppContext, pane: &Pane, found: &Found) {
    cx.update(|cx| pane.view.update(cx, |view, cx| view.open_found(found, cx)));
}

#[gpui_kit::test]
fn the_pane_lists_the_links_of_its_screen_the_one_nearest_the_foot_first_and_a_pick_opens_it_as_a_click_does(cx: &mut TestAppContext) {
    let (_scratch, root) = project("screen-links-view");
    let pane = Pane::open(cx, 31);
    pane.runs(cx, &root, None);
    pane.show(cx, "see src/main.rs:12 and https://example.com/x\r\nagain https://example.com/x and https://example.com/y\r\n");
    let found = listed(cx, &pane);
    assert_eq!(
        shown(&found),
        ["https://example.com/y", "https://example.com/x", "src/main.rs:12"],
        "the foot first; an address that stands twice is listed once, at its place nearest the foot"
    );
    // A path is the window's to open, at its line, and nothing is handed to the system.
    // Joined a part at a time: a `/` in a name that is joined to the folder stays a `/` on Windows, and what the window is asked to open is the path as that system spells it, with `\`.
    pick(cx, &pane, &found[2]);
    assert_eq!(pane.seen(), [format!("open {}:12", root.join("src").join("main.rs").display())]);
    assert_eq!(cx.opened_url(), None, "a file is never given to the system's `open`");
    // An address is opened as a click on it would open it.
    pick(cx, &pane, &found[0]);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/y"));
    assert_eq!(pane.seen().len(), 1, "and it asks the window for no file");
}

#[gpui_kit::test]
fn a_link_that_a_program_marked_is_listed_by_its_words_and_one_that_is_never_opened_is_left_out(cx: &mut TestAppContext) {
    let (_scratch, root) = project("screen-links-marked");
    let pane = Pane::open(cx, 32);
    pane.runs(cx, &root, None);
    pane.show(
        cx,
        "\x1b]8;;https://docs.example/guide\x07read the guide\x1b]8;;\x07 or \x1b]8;;javascript:alert(1)\x07click me\x1b]8;;\x07 or \x1b]8;;vscode://file/a.rs\x07open it\x1b]8;;\x07\r\n",
    );
    let found = listed(cx, &pane);
    assert_eq!(shown(&found), ["open it", "read the guide"], "a script is no link, and the link of another program is one while the setting asks first");
    assert_eq!(found[1].uri, "https://docs.example/guide", "what is opened is the address the program marked, and not its words");
    pick(cx, &pane, &found[1]);
    assert_eq!(cx.opened_url().as_deref(), Some("https://docs.example/guide"));
    cx.update(|cx| pane.view.update(cx, |view, _| view.app_links = crate::config::AppLinks::Never));
    assert_eq!(shown(&listed(cx, &pane)), ["read the guide"], "Never leaves the link of another program as text, in the list as under the pointer");
}

#[gpui_kit::test]
fn a_pane_whose_program_is_the_way_to_another_computer_lists_no_path_of_its_screen(cx: &mut TestAppContext) {
    let (_scratch, root) = project("screen-links-ssh");
    let pane = Pane::open(cx, 33);
    pane.runs(cx, &root, None);
    pane.show(cx, "src/main.rs and https://example.com/x\r\n");
    assert_eq!(shown(&listed(cx, &pane)), ["https://example.com/x", "src/main.rs"], "here the path is a file of this folder");
    pane.runs(cx, &root, Some("ssh"));
    assert_eq!(shown(&listed(cx, &pane)), ["https://example.com/x"], "there it is the other computer's, and a file of the same name here is not the one it means");
}
