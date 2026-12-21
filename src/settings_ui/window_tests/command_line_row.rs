//! The Command line row of the Terminal page (build84, c1) in a window: where it stands, what each state draws, and what its buttons
//! do to a made-up Mac (`command_link::world`: a disk in memory, so no test touches a real PATH, a real folder or a real login shell).
//! What the words are for each state is `command_row/tests.rs`; this is the part that needs the window.

use super::*;
use crate::command_link::world::Made;
use crate::testkit::command_link::world::choose;
use crate::command_link::LINK_FILE;

/// A window on the Terminal page of this made-up Mac.
fn on_terminal(cx: &mut TestAppContext, made: Made) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    choose(made);
    settings_window(cx, Page::Terminal, &Config::default())
}

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again.
fn page_down_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn(cx, handle);
    let (body, at) = (first.at("settings-body"), first.at(name));
    let gone = cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y + gone - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

fn the_row_says(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find(|line| line.trim_start().starts_with("command line: ")).unwrap_or("").trim().to_string()
}

#[gpui_kit::test]
fn the_row_is_on_the_page_and_the_search_finds_it_with_the_same_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = on_terminal(cx, Made::Missing);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = flat_items(view.items(Page::Terminal, window, cx));
            // DELETED (rule 8, pins of look): that the heading `Commands` is on the page and the row is the first under it. The head of a group is the quiet name of its rows inside `More` now.
            let Some(Item::Row(row)) = items.iter().find(|item| matches!(item, Item::Row(row) if row.title == "Command line")) else { panic!("the page has the row `Command line`") };
            let words = row.detail.as_ref().map(|(words, _)| words.to_string());
            assert_eq!(words.as_deref(), Some("Lets any terminal run cursio: a link in ~/.local/bin"));

            let searched = view.searchable_of(Page::Terminal);
            let found = searched.iter().find(|entry| entry.0 == "Command line").expect("the search lists the row");
            assert_eq!(Some(found.1.as_str()), words.as_deref(), "the search shows the words the page shows");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_missing_command_shows_one_install_button_and_a_press_links_it_and_offers_the_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = on_terminal(cx, Made::Missing);
    let first = page_down_to(cx, handle, &view, "command-line-install");
    assert!(!first.has("command-line-remove") && !first.has("command-line-repair"), "only the way forward is offered: {:?}", first.0.keys().collect::<Vec<_>>());
    assert_eq!(the_row_says(cx, &view), "command line: missing, place ~/.local/bin");

    click(cx, handle, "command-line-install");
    let after = page_down_to(cx, handle, &view, "command-line-remove");
    assert!(!after.has("command-line-install"), "a linked command has nothing left to install");
    // (The file of the link is the one of the system: `cursio`, and `cursio.exe` on Windows.)
    assert_eq!(
        the_row_says(cx, &view),
        format!("command line: linked, ~/.local/bin/{LINK_FILE}, said \"Linked cursio at ~/.local/bin/{LINK_FILE}: type cursio in a terminal.\"")
    );

    click(cx, handle, "command-line-remove");
    drawn(cx, handle);
    // build115 t6: a Remove is the person's word that Cursio makes no link by itself again, and the row says so (`command_link::first_run`).
    assert_eq!(
        the_row_says(cx, &view),
        format!("command line: missing, place ~/.local/bin, removed by you, said \"Removed the link at ~/.local/bin/{LINK_FILE}.\""),
        "the link is gone and the row offers the install again"
    );
}

#[gpui_kit::test]
fn a_stale_link_is_mended_by_repair_and_the_row_then_says_it_goes_to_this_app(cx: &mut TestAppContext) {
    let (_guard, handle, view) = on_terminal(cx, Made::Stale);
    let first = page_down_to(cx, handle, &view, "command-line-repair");
    assert!(first.has("command-line-remove"), "the person may also take it away");
    assert!(first.at("command-line-repair").x < first.at("command-line-remove").x, "the way forward is first");
    assert_eq!(
        the_row_says(cx, &view),
        format!("command line: stale, ~/.local/bin/{LINK_FILE} to /Applications/Cursio Old.app/Contents/MacOS/cursio")
    );

    click(cx, handle, "command-line-repair");
    page_down_to(cx, handle, &view, "command-line-remove");
    assert_eq!(
        the_row_says(cx, &view),
        format!("command line: linked, ~/.local/bin/{LINK_FILE}, said \"Mended the link at ~/.local/bin/{LINK_FILE}: it goes to this Cursio again.\"")
    );
}

#[gpui_kit::test]
fn a_link_that_another_install_keeps_is_said_to_stay_before_a_press_and_has_repair_and_no_remove(cx: &mut TestAppContext) {
    let (_guard, handle, view) = on_terminal(cx, Made::Another);
    let first = page_down_to(cx, handle, &view, "command-line-repair");
    assert!(!first.has("command-line-remove"), "a Remove would leave the link where it is, so the row offers none: {:?}", first.0.keys().collect::<Vec<_>>());
    assert!(!first.has("command-line-install"), "a link is there already");
    assert_eq!(
        the_row_says(cx, &view),
        format!("command line: stale, ~/.local/bin/{LINK_FILE} to /Applications/Cursio Beta.app/Contents/MacOS/cursio kept by another install")
    );
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = flat_items(view.items(Page::Terminal, window, cx));
            let Some(Item::Row(row)) = items.iter().find(|item| matches!(item, Item::Row(row) if row.title == "Command line")) else { panic!("the page has the row `Command line`") };
            let words = row.detail.as_ref().map(|(words, _)| words.to_string()).unwrap_or_default();
            assert!(words.contains("another install of Cursio, so Cursio leaves it as it is"), "the row says before a press that the link stays: {words}");
        })
    })
    .unwrap();

    // Repair is its own button and the person's own word: it puts this app over the link.
    click(cx, handle, "command-line-repair");
    page_down_to(cx, handle, &view, "command-line-remove");
    assert_eq!(
        the_row_says(cx, &view),
        format!("command line: linked, ~/.local/bin/{LINK_FILE}, said \"Mended the link at ~/.local/bin/{LINK_FILE}: it goes to this Cursio again.\"")
    );
}

#[gpui_kit::test]
fn with_no_place_to_link_the_row_offers_the_command_to_copy_and_a_press_copies_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = on_terminal(cx, Made::NoPlace);
    let first = page_down_to(cx, handle, &view, "command-line-copy");
    assert!(!first.has("command-line-install"), "an install that cannot be done is not offered");
    assert_eq!(the_row_says(cx, &view), "command line: missing, no place");

    click(cx, handle, "command-line-copy");
    let copied = cx.read_from_clipboard().and_then(|item| item.text()).expect("the command was copied");
    // The place that the made-up Mac names is joined with the separator of the system, and the words of the test are told with `/`. A Unix links with `ln -sf`
    // (and `sudo`, where it is no folder of the person's), Windows with the `New-Item` of PowerShell, into the folder that a person of Windows has (`~\.local\bin`).
    let wanted = if cfg!(windows) {
        "New-Item -ItemType SymbolicLink -Force -Path '/Users/demo/.local/bin/cursio.exe' -Target '/Applications/Cursio.app/Contents/MacOS/cursio'"
    } else {
        "sudo ln -sf '/Applications/Cursio.app/Contents/MacOS/cursio' '/usr/local/bin/cursio'"
    };
    assert_eq!(crate::os_paths::with_slashes(&copied), wanted);
    assert!(the_row_says(cx, &view).contains("said \"Copied: paste it in a terminal and press Return\""), "{}", the_row_says(cx, &view));
}

#[gpui_kit::test]
fn a_command_of_somebody_elses_is_said_and_never_touched(cx: &mut TestAppContext) {
    let (_guard, handle, view) = on_terminal(cx, Made::Elsewhere);
    let first = page_down_to(cx, handle, &view, "settings-body");
    for button in ["command-line-install", "command-line-repair", "command-line-remove", "command-line-copy"] {
        assert!(!first.has(button), "{button} would touch a file that is not Cursio's");
    }
    assert_eq!(crate::os_paths::with_slashes(&the_row_says(cx, &view)), format!("command line: elsewhere, /opt/homebrew/bin/{LINK_FILE}"));
}

#[gpui_kit::test]
fn a_shell_that_does_not_answer_can_be_asked_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = on_terminal(cx, Made::Unknown);
    page_down_to(cx, handle, &view, "command-line-again");
    assert_eq!(the_row_says(cx, &view), "command line: unknown");
    // Asking again reads the Mac anew: a Mac that answers now is the one the test chose next.
    choose(Made::Missing);
    click(cx, handle, "command-line-again");
    page_down_to(cx, handle, &view, "command-line-install");
    assert_eq!(the_row_says(cx, &view), "command line: missing, place ~/.local/bin");
}

#[gpui_kit::test]
fn a_cursio_outside_applications_says_so_and_touches_nothing_and_offers_only_the_line_to_run_by_hand(cx: &mut TestAppContext) {
    // build115 t6: a copy that stands in an ordinary folder (the made-up one is in Downloads) is left alone, with its reason in one line and, where a link to
    // it would last, the line for a person to run: a button that copies it, and none that would touch the disk. Before, the row offered nothing at all.
    let (_guard, handle, view) = on_terminal(cx, Made::Outside);
    let first = page_down_to(cx, handle, &view, "settings-body");
    for button in ["command-line-install", "command-line-repair", "command-line-remove", "command-line-again"] {
        assert!(!first.has(button), "{button} would make, mend or take away a link of a copy that is not in Applications");
    }
    let first = page_down_to(cx, handle, &view, "command-line-copy");
    assert!(first.has("command-line-copy"), "the line to run by hand is the one thing it offers: {:?}", first.0.keys().filter(|name| name.starts_with("command-line")).collect::<Vec<_>>());
    assert_eq!(the_row_says(cx, &view), "command line: not in applications, in another folder");
}

#[gpui_kit::test]
fn what_a_press_said_is_let_go_when_the_page_is_shown_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = on_terminal(cx, Made::Missing);
    page_down_to(cx, handle, &view, "command-line-install");
    click(cx, handle, "command-line-install");
    assert!(the_row_says(cx, &view).contains("said \""), "{}", the_row_says(cx, &view));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Terminal, window, cx))).unwrap();
    drawn(cx, handle);
    assert_eq!(the_row_says(cx, &view), format!("command line: linked, ~/.local/bin/{LINK_FILE}"), "the state is read again, and the old words are gone");
}
