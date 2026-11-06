//! The sign of Find in the head of a pane that shows a Thread (design19_find_strip): where it stands, which heads have it, what a press on it
//! does, what Escape and Command-F do after it, and the line of the pane's menu that stands in for it where the head has no room. The
//! widths at which the sign gives way are the table of `pane_view::tests`; that the Thread's column starts at its own top is
//! `chat_ui::window_tests::find_strip`. The window is GPUI's test platform; a press goes through the real input path, with the keys bound
//! as the app binds them.
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::menus::{PaneMenuKind, pane_menu_lines};
use crate::workspace::popover_kit::{click, drawn, spots, window};
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// How far the first row of a Thread stands under the top of its column: one `S4` of the Thread's type table (`chat_ui.rs`).
const FIRST_ROW_BELOW_THE_TOP: f32 = 16.0;

/// A window of `width` points with one tab of the panes `ids` side by side (stand-ins: nothing runs in them), the keys bound as the app
/// binds them and the keyboard in the first pane. Two panes in a window of 380 points are 190 each: too narrow for the sign.
fn find_window(cx: &mut TestAppContext, width: f32, ids: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let ids = ids.to_vec();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "find", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    resize(cx, handle, width);
    (guard, handle, workspace)
}

/// The window is `width` points wide (and 700 high) and drawn once: what a person's drag of the window's edge does.
fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// What the agent says of a session that is ready: a first question and its answer, so that the Thread has a list to find in.
fn a_thread(pane: PaneId) -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("find-{pane}")) },
        crate::chat::Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        crate::chat::Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The pane `pane` hears `events`, and the window is drawn again.
fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, events: &[crate::chat::Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A key of the keyboard, through the real input path, and the frames that it asks for.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(key, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Whether the bar of the find of a Thread is drawn.
fn bar_is_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    drawn(cx, handle, "chat-find-").contains(&"chat-find-bar".to_string())
}

/// Whether the bar of the find of the Thread in this pane is open with the keyboard in its field.
fn bar_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update_window(handle, |_, window, cx| {
        workspace.read(cx).panes[&pane].chat.as_ref().is_some_and(|chat| chat.read(cx).find_has_keyboard(window, cx))
    })
    .expect("the window is open")
}

/// Whether the keyboard is in this pane's line to write in (or its screen): where it goes back to when the bar is shut.
fn keyboard_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).panes[&pane].focus_handle(cx).contains_focused(window, cx)).expect("the window is open")
}

/// The keys of the lines of the head menu of this pane, in the order they are shown.
fn head_menu_keys(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(pane, PaneMenuKind::Head, cx)).groups.into_iter().flatten().map(|line| line.key).collect()
    })
}

/// Whether the head menu of this pane has the line that does what the sign does.
fn menu_has_the_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    head_menu_keys(cx, workspace, pane).contains(&"find-in-thread".to_string())
}

#[gpui_kit::test]
fn the_head_of_a_thread_has_the_sign_of_find_on_the_line_of_its_signs_before_the_switch_and_a_shell_head_has_none(cx: &mut TestAppContext) {
    // The first pane is a Thread, the second a plain shell: each is 750 points wide, so that the head of the Thread has room for the sign.
    let (_guard, handle, workspace) = find_window(cx, 1500.0, &[91, 92]);
    hear(cx, handle, &workspace, 91, &a_thread(91));
    let find = spots(cx, handle, "chat-find-");
    let sign = *find.get("chat-find-open").unwrap_or_else(|| panic!("the head of the Thread has no sign of Find; what is drawn: {find:?}"));
    let heads = spots(cx, handle, "pane-");
    let (head, switch, more) = (heads["pane-head-91"], heads["pane-term-91"], heads["pane-move-91"]);
    let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
    // One button of the head's size, on the line of the head's others, and before the switch to the Terminal.
    assert!(near(sign[2], controls::ICON_BUTTON) && near(sign[3], controls::ICON_BUTTON), "{sign:?}");
    assert_eq!((sign[2], sign[3]), (switch[2], switch[3]), "the sign is as big as the switch: {sign:?} {switch:?}");
    assert!(near(sign[1], switch[1]) && near(sign[1], more[1]), "the sign is on the line of the switch and of the `...`: {sign:?} {switch:?} {more:?}");
    assert!(sign[0] + sign[2] <= switch[0], "the sign is before the switch: {sign:?} {switch:?}");
    // And it is in the head of the pane that has the Thread: inside the band of the head, and in the left half, where that pane is.
    assert!(sign[0] >= head[0] && sign[0] + sign[2] <= head[0] + head[2], "inside the head: {sign:?} {head:?}");
    assert!(sign[1] >= head[1] && sign[1] + sign[3] <= head[1] + head[3], "inside the head: {sign:?} {head:?}");
    assert!(sign[0] < 750.0, "in the first pane, the Thread's: {sign:?}");
    // The shell beside it has no Thread to find in, no switch to one, and no sign: the only name is the Thread's.
    assert!(!heads.contains_key("pane-term-92") && !heads.contains_key("pane-chat-92"), "{:?}", heads.keys().collect::<Vec<_>>());
    // The head had room, so its menu has no line for what the sign does, and the shell's has none either.
    assert!(!menu_has_the_line(cx, &workspace, 91) && !menu_has_the_line(cx, &workspace, 92));
}

#[gpui_kit::test]
fn the_head_of_a_terminal_has_no_sign_of_find_and_no_line_for_it_at_any_width(cx: &mut TestAppContext) {
    for width in [1500.0, 860.0, 380.0] {
        // Claude on its own screen has the door to a Thread, and a plain shell has none: neither shows a Thread, so neither has the sign.
        for (pane, process) in [(71, Some("claude")), (72, None)] {
            let (_guard, handle, workspace) = find_window(cx, width, &[pane]);
            cx.update(|cx| {
                let screen = workspace.read(cx).panes[&pane].terminal.clone();
                screen.update(cx, |terminal, _| terminal.process = process.map(str::to_string));
            });
            let heads = spots(cx, handle, "pane-");
            assert_eq!(heads.contains_key(&format!("pane-chat-{pane}")), process.is_some(), "the screen of an agent has the door to its Thread at {width}: {:?}", heads.keys().collect::<Vec<_>>());
            assert!(!spots(cx, handle, "chat-find-").contains_key("chat-find-open"), "no sign in the head of a Terminal at {width}");
            assert!(!menu_has_the_line(cx, &workspace, pane), "no line for it at {width}");
        }
    }
}

#[gpui_kit::test]
fn a_pane_too_narrow_for_the_sign_has_a_line_in_its_head_menu_with_the_key_that_does_what_the_sign_does(cx: &mut TestAppContext) {
    // The Thread is the first of two panes in a window of 440 points: 220 wide, which is under every head's table (229) and over the 200 points
    // under which a Thread gives up (build160 item 7: the pane says `Needs more room` and draws neither list nor bar, so no bar can open there; the
    // test stood at 190 before it, and a press on the line in such a pane is the fault b990 files).
    let (_guard, handle, workspace) = find_window(cx, 440.0, &[91, 92]);
    hear(cx, handle, &workspace, 91, &a_thread(91));
    let heads = spots(cx, handle, "pane-");
    assert!(heads["pane-head-91"][2] < 229.0, "the head is under the narrowest the table has a sign for: {:?}", heads["pane-head-91"]);
    assert!(!spots(cx, handle, "chat-find-").contains_key("chat-find-open"), "the head has no room for the sign");
    // The line is in the menu of the head: its words, its key (the one that opens the same bar), and it can be pressed.
    let at = gpui_kit::point(gpui_kit::px(200.0), gpui_kit::px(120.0));
    let lines = cx
        .update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let lines: Vec<_> = pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(91, PaneMenuKind::Head, cx))
                    .groups
                    .into_iter()
                    .flatten()
                    .filter(|line| line.key == "find-in-thread")
                    .map(|line| (line.label, line.shortcut, line.enabled))
                    .collect();
                ws.open_head_menu(91, at, window, cx);
                lines
            })
        })
        .expect("the window is open");
    assert_eq!(lines, [("Find in this Thread".to_string(), "\u{2318}F", true)]);
    let menu = drawn(cx, handle, "pane-menu-");
    assert!(menu.contains(&"pane-menu-find-in-thread".to_string()), "{menu:?}");
    // The line does what Command-F does: the menu is put away, the bar of the Thread is open, and the keyboard is in its field.
    click(cx, handle, "pane-menu-", "pane-menu-find-in-thread");
    cx.update(|cx| assert!(workspace.read(cx).pane_menu.is_none(), "the menu is put away"));
    assert!(bar_is_drawn(cx, handle), "the bar of the find is open");
    assert!(bar_has_the_keyboard(cx, handle, &workspace, 91), "and the keyboard is in it");
}

#[gpui_kit::test]
fn a_thread_given_up_for_want_of_room_has_no_find_line_in_its_head_menu_and_has_it_again_when_the_pane_is_widened(cx: &mut TestAppContext) {
    // b990: under 200 points the Thread is the card `Needs more room` and draws neither its list nor its bar (`chat_ui::give_up`), so the line
    // `Find in this Thread` opened a bar that was never drawn. Two panes in 380 points are 190 each; in 440 they are 220, where the Thread works.
    let (_guard, handle, workspace) = find_window(cx, 380.0, &[91, 92]);
    hear(cx, handle, &workspace, 91, &a_thread(91));
    assert!(drawn(cx, handle, "chat-give-up").contains(&"chat-give-up".to_string()), "the Thread of a pane of 190 points is the card that says it has no room");
    assert!(!menu_has_the_line(cx, &workspace, 91), "no line for a bar that cannot be drawn");
    // The menu that is opened has none either, whatever way it is asked for.
    let at = gpui_kit::point(gpui_kit::px(100.0), gpui_kit::px(120.0));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_head_menu(91, at, window, cx))).expect("the window is open");
    let menu = drawn(cx, handle, "pane-menu-");
    assert!(!menu.is_empty() && !menu.contains(&"pane-menu-find-in-thread".to_string()), "the menu is open and has no line for Find: {menu:?}");
    // The pane is widened to 220 points: the card is gone, the Thread has its list again, and the line is back.
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.pane_menu = None;
        cx.notify();
    }));
    resize(cx, handle, 440.0);
    assert!(drawn(cx, handle, "chat-give-up").is_empty(), "at 220 points the Thread works");
    assert!(menu_has_the_line(cx, &workspace, 91), "and the line for Find is in the menu again");
}

#[gpui_kit::test]
fn a_press_on_the_sign_opens_the_bar_as_command_f_does_escape_shuts_it_and_the_key_opens_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = find_window(cx, 860.0, &[91]);
    hear(cx, handle, &workspace, 91, &a_thread(91));
    assert!(spots(cx, handle, "chat-find-").contains_key("chat-find-open"), "the sign is there at 860 points");
    assert!(!bar_is_drawn(cx, handle), "the bar is shut at first");
    // The press opens the bar, and the keyboard goes into its field.
    click(cx, handle, "chat-find-", "chat-find-open");
    assert!(bar_is_drawn(cx, handle), "a press on the sign opens the bar");
    assert!(bar_has_the_keyboard(cx, handle, &workspace, 91), "and the keyboard is in its field");
    // Escape shuts it, and the keyboard is where it was before: in the line to write in.
    press(cx, handle, "escape");
    assert!(!bar_is_drawn(cx, handle), "Escape shuts the bar");
    assert!(!bar_has_the_keyboard(cx, handle, &workspace, 91) && keyboard_in(cx, handle, &workspace, 91), "the keyboard is back in the pane");
    // The key is the other way to the same bar, and it is still there.
    press(cx, handle, "cmd-f");
    assert!(bar_is_drawn(cx, handle), "Command-F opens the same bar");
    assert!(bar_has_the_keyboard(cx, handle, &workspace, 91));
    press(cx, handle, "escape");
    assert!(!bar_is_drawn(cx, handle));
    // A second press while the bar is open is what Command-F is then too: the bar stays and the keyboard comes back to it.
    click(cx, handle, "chat-find-", "chat-find-open");
    click(cx, handle, "chat-find-", "chat-find-open");
    assert!(bar_is_drawn(cx, handle) && bar_has_the_keyboard(cx, handle, &workspace, 91), "a second press does not shut the bar");
}

#[gpui_kit::test]
fn the_sign_of_a_pane_that_has_not_the_keyboard_opens_the_bar_of_its_own_thread(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = find_window(cx, 1500.0, &[91, 92]);
    hear(cx, handle, &workspace, 91, &a_thread(91));
    hear(cx, handle, &workspace, 92, &a_thread(92));
    // Both heads draw the sign, under the one name that scripts know it by: the head that is drawn last is the one that is found.
    let sign = spots(cx, handle, "chat-find-")["chat-find-open"];
    let (owner, other) = if sign[0] < 750.0 { (91, 92) } else { (92, 91) };
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_pane(other, window, cx))).expect("the window is open");
    assert!(keyboard_in(cx, handle, &workspace, other) && !keyboard_in(cx, handle, &workspace, owner));
    click(cx, handle, "chat-find-", "chat-find-open");
    assert!(bar_has_the_keyboard(cx, handle, &workspace, owner), "the bar of the Thread whose sign it was is open, with the keyboard in it");
    assert!(!bar_has_the_keyboard(cx, handle, &workspace, other) && !keyboard_in(cx, handle, &workspace, other), "and the other Thread has not the keyboard");
    let bar = spots(cx, handle, "chat-find-").get("chat-find-bar").copied().expect("a press on the sign opens a bar");
    assert_eq!(bar[0] < 750.0, owner == 91, "the bar is drawn in the pane whose sign it was: {bar:?} {sign:?}");
}

#[gpui_kit::test]
fn a_thread_that_loads_its_session_has_no_sign_and_no_line_and_gets_one_of_them_when_its_list_is_there(cx: &mut TestAppContext) {
    // 1500 points: the head has room for the sign. 440 points, two panes: the Thread's is 220 wide, and has the line in its menu. MENDED to the new fact (b990):
    // this stood at 380 points, a pane of 190, which the Thread gives up (`Needs more room`): it has no bar to open there and so no line for it either.
    for (width, panes) in [(1500.0, &[91][..]), (440.0, &[91, 92][..])] {
        let (_guard, handle, workspace) = find_window(cx, width, panes);
        // The pane went back to a session and the agent has not said that it is ready: the Thread draws what is loading, and no list.
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&91].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.resumes("old-1".to_string()));
        });
        let loading = [
            crate::chat::Event::Reset,
            crate::chat::Event::Hello { who: "Claude".into(), cwd: "/w/91".into(), ready: false, session: Some("old-1".into()) },
        ];
        hear(cx, handle, &workspace, 91, &loading);
        let list_is_hidden = cx.update(|cx| workspace.read(cx).panes[&91].chat.as_ref().is_some_and(|chat| !chat.read(cx).can_find(cx)));
        assert!(list_is_hidden, "the Thread is loading at {width}, and has no list to find in");
        assert!(!spots(cx, handle, "chat-find-").contains_key("chat-find-open"), "no sign while it loads at {width}");
        assert!(!menu_has_the_line(cx, &workspace, 91), "no line while it loads at {width}");
        // Ready, it has a list: the sign is there where the head has room, and the line where it has not, never both and never neither.
        hear(cx, handle, &workspace, 91, &a_thread(91));
        let (sign, line) = (spots(cx, handle, "chat-find-").contains_key("chat-find-open"), menu_has_the_line(cx, &workspace, 91));
        assert_eq!((sign, line), (width > 1000.0, width < 1000.0), "at {width}: the sign, the line");
    }
}

#[gpui_kit::test]
fn the_list_of_a_thread_starts_under_its_head_and_the_first_row_is_one_margin_of_the_type_table_below_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = find_window(cx, 860.0, &[91]);
    hear(cx, handle, &workspace, 91, &a_thread(91));
    let head = spots(cx, handle, "pane-head-91")["pane-head-91"];
    let list = spots(cx, handle, "chat-transcript")["chat-transcript"];
    let first = spots(cx, handle, "msg-row-0")["msg-row-0"];
    // Nothing stands between the head and the list: the strip that held the Find button was 34 points of it.
    assert_eq!(list[1], head[1] + head[3], "the list starts at the lower edge of the head: {head:?} {list:?}");
    assert_eq!(first[1] - list[1], FIRST_ROW_BELOW_THE_TOP, "the first row stands one margin under the top of the list: {list:?} {first:?}");
}
