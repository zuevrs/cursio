//! The two interface styles in the window (`build119`, t1): the palette's page of two names with the one worn marked, a pick on it that wears the
//! style and asks the shell to write BOTH keys (the same pick the cards of the settings make), `Toggle Glass` as the same move with its old title
//! kept, and what `describe` says so that a script can wait for it. The window is GPUI's test platform; the pane is a stand-in.
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::config::InterfaceStyle;
use crate::palette::{Command, PaletteEvent, Show};
use gpui_kit::TestAppContext;
use std::{cell::RefCell, rc::Rc};

/// The settings the workspace asks the shell to write, in order, while the returned handle is kept.
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Rc<RefCell<Vec<Pick>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let ears = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                ears.borrow_mut().push(pick.clone());
            }
        })
    });
    (heard, listening)
}

fn told(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    workspace.read_with(cx, |ws, cx| ws.describe(cx))
}

#[gpui_kit::test]
fn the_command_opens_a_page_of_two_names_and_the_one_worn_is_marked(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ChangeInterfaceStyle, window, cx))).unwrap();
    cx.run_until_parked();
    let page = workspace
        .read_with(cx, |ws, cx| ws.palette.as_ref().map(|palette| palette.read(cx).describe(cx)))
        .expect("the page of styles is open");
    assert!(page.contains("palette: styles"), "{page}");
    let row = |title: &str| page.lines().find(|line| line.contains(title)).unwrap_or_else(|| panic!("no row {title}:\n{page}")).to_string();
    assert!(!row("Glass").contains("in use"), "Glass is not worn at first:\n{page}");
    assert!(row("Classic").contains("in use") && row("Classic").contains('>'), "Classic is worn, and the keys are on it:\n{page}");
    assert_eq!(page.lines().filter(|line| line.contains("[classic") || line.contains("[glass")).count(), 2, "two names, no more:\n{page}");
}

#[gpui_kit::test]
fn the_row_of_the_command_says_the_style_that_is_worn_at_its_right_and_has_a_chevron(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    let row = |cx: &mut TestAppContext| workspace.read_with(cx, |ws, _| ws.command_entry(Command::ChangeInterfaceStyle, &[]));
    let entry = row(cx);
    assert_eq!((entry.title.as_str(), entry.show.clone()), ("Change interface style\u{2026}", Show::Value("Classic".to_string())));
    assert!(Command::ChangeInterfaceStyle.opens_a_list(), "its row ends in a chevron: it shows a page");
    workspace.update(cx, |ws, _| ws.look.glass = true);
    assert_eq!(row(cx).show, Show::Value("Glass".to_string()));
}

#[gpui_kit::test]
fn a_pick_on_the_page_wears_the_style_and_asks_for_one_pick_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let (heard, _listening) = listen(cx, &workspace);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_styles(window, cx))).unwrap();
    cx.run_until_parked();
    let palette = workspace.read_with(cx, |ws, _| ws.palette.clone()).expect("the page is open");
    // What Return on the row of Glass says.
    palette.update(cx, |_, cx| cx.emit(PaletteEvent::Run { choice: Choice::Style(InterfaceStyle::Glass), alternate: false, other: false }));
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [Pick::InterfaceStyle(InterfaceStyle::Glass)], "one pick, which writes both keys (`config_edit`)");
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "the page is put away by the pick");
    let (asked, glass_theme) = workspace.read_with(cx, |ws, _| (ws.look.glass, ws.theme.glass));
    assert!(asked, "the window is asked for Glass");
    assert_eq!(glass_theme, crate::access::glass_on(true), "and wears it where it can (Reduce transparency and an unsupported build do not)");
    assert!(told(cx, &workspace).contains("\ninterface style: glass\n"), "{}", told(cx, &workspace));
}

#[gpui_kit::test]
fn toggle_glass_is_the_same_move_and_is_still_found_by_its_old_words(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let (heard, _listening) = listen(cx, &workspace);
    let title = |cx: &mut TestAppContext| workspace.read_with(cx, |ws, _| ws.command_entry(Command::ToggleGlass, &[]).title);
    // Mended to the NEW fact: the switch says the style it goes to, `Interface style: Glass` while the window is classic, and `translucent` is one of its words still.
    assert_eq!(title(cx), "Interface style: Glass", "a script that types `translucent` still reaches it");
    assert!(Command::ToggleGlass.keywords().split(' ').any(|word| word == "translucent"));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ToggleGlass, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(title(cx), "Interface style: Classic");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ToggleGlass, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [Pick::InterfaceStyle(InterfaceStyle::Glass), Pick::InterfaceStyle(InterfaceStyle::Classic)]);
    assert_eq!(title(cx), "Interface style: Glass");
    assert!(told(cx, &workspace).contains("\ninterface style: classic\n"), "{}", told(cx, &workspace));
}

#[gpui_kit::test]
fn two_windows_told_the_same_style_wear_the_same_theme_and_a_window_told_twice_changes_nothing(cx: &mut TestAppContext) {
    // The shell tells every window of the machine what the file now says; the window lock lets a test open one window, so the second
    // workspace stands in the same one (each has its own look, which is all that is read).
    let (_guard, handle, one) = window(cx, quiet_workspace);
    let other = handle.update(cx, |_, window, cx| cx.new(|cx| quiet_workspace(window, cx))).unwrap();
    let theme = |cx: &mut TestAppContext, workspace: &Entity<Workspace>| workspace.read_with(cx, |ws, _| ws.theme);
    let before = theme(cx, &other);
    // The style is changed in one window: the other keeps wearing what it wore until the shell tells it (the file is what both read).
    handle.update(cx, |_, window, cx| one.update(cx, |ws, cx| ws.set_interface_style(InterfaceStyle::Glass, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(theme(cx, &other), before, "a window is changed by what it is told");
    handle.update(cx, |_, window, cx| other.update(cx, |ws, cx| ws.set_interface_style(InterfaceStyle::Glass, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(theme(cx, &one), theme(cx, &other), "told the same, the two wear the same theme");
    let worn = theme(cx, &other);
    handle.update(cx, |_, window, cx| other.update(cx, |ws, cx| ws.set_interface_style(InterfaceStyle::Glass, window, cx))).unwrap();
    assert_eq!(theme(cx, &other), worn, "told again, nothing changes");
}
