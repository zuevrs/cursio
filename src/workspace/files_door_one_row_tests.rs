//! The door to Files and Changes in the first head of a window in one row (his A1027i, 2026-11-20: he could not find the right sidebar, Files and Git, in his window).
//!
//! His window: the tabs as a list at the left (`tabs = "vertical"`, `tabs_side = "left"`, `tabs_hide = "never"`), the list put away by hand (`sidebar.away`),
//! `chrome_when_list_away = "hover"`, the bar's `bar-new-task` and `bar-board` hidden by the person and `files` not, one Thread pane. In one row no bar is drawn, and the Files button
//! (`bar::files_button`) is a button of the bar, so the window had no button for the panel at all.
//!
//! THE FACT (read in a window of 1180 and of 700 points with the pointer on the first head, before the mend): the head's right end held, from the left, `bar-more` (the list's
//! sign, tip `Window menu`), `chat-find-open` (the magnifier), `pane-move-100` (the `...`) and `pane-close-100` (the cross). `files` was NOT among them (no probe of that name was drawn
//! anywhere in the window). The menu of `bar-more` held `sessions`, `side-eye`, `bar-board`, `bar-schedules`, `bar-subscriptions`, `notices` and `settings`: no `Files and changes`
//! line, because the one menu lists a button only where it is not drawn (`MoreFacts::away`) and `files` was neither hidden nor judged away in one row (`one_row_away`). The menu of the
//! `...` held the pane's lines and the list of notices: none of Files. So no sign and no line of any menu led to the panel (its key, the palette and the View menu did).
//!
//! The mend: the first head of a window in one row draws the button, `files`, at the right end of the head before the window's door, as a sign of the head (it comes with the head and is
//! clear at rest, as the others are) while the head has the room for it; where it has not, or where the person hid the button, it is not drawn and the window's menu has the line
//! (`one_row::files_door_fits`, `one_row_away`).

use super::door_tests::{quiet_workspace, tab_of};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::popover_kit::spots;
use super::pane_view::{ChipFit, HeaderChips, header_fit_with};
use super::*;
use crate::config::{ChromeWhenListAway, TabsHide, TabsLayout, TabsSide};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ElementId, InputEvent as _, TestAppContext};
use std::collections::BTreeMap;
use std::sync::Arc;
use crate::testkit::steps::{point_at, settle_clock as settle};

/// What a window of these tests holds while it is open: the lock of the windows, and a folder of its own for the programs that it looks for (`programs_first::alone`). A window asks where each of
/// its agents' programs is at every frame, and a test has no table of the answers (the app reads them from memory), so each ask is a look in every folder of the computer's PATH for the name with
/// each ending of `PATHEXT`: twelve opens of a file for each folder and each name on a Windows PC. These tests are about the head, and not about what the computer has.
struct Held {
    _lock: crate::probe::WindowGuard,
    _alone: crate::testkit::programs_first::Alone,
}

type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// A newer version, as the notice tells it: the one line that is live in these windows.
fn newer() -> Vec<update_notice::Newer> {
    vec![update_notice::Newer {
        name: "Cursio".to_string(),
        installed: "0.1.0-alpha.1".to_string(),
        newest: "0.1.0-alpha.2".to_string(),
        action: update_notice::Action::OpenPage("https://example.invalid/releases/latest".to_string()),
    }]
}

/// What he hid from the bar: the new task's button and the Board's door. Not `files`.
const HIS_HIDDEN: [&str; 2] = ["bar-new-task", "bar-board"];

/// What the right end of the first head draws, by probe name, from the left, with the pointer on the head: the door to Files, the door to the window's menu, the magnifier of a Thread,
/// the `...` and the cross.
const THE_SIGNS: [&str; 5] = ["files", "bar-more", "chat-find-open", "pane-move-100", "pane-close-100"];

/// A window `width` points wide in his config, whose front tab holds the panes `panes` side by side and another tab, with the list put away or in the layout (`away`), and `hidden`
/// as the saved list of the bar's hidden buttons. The first pane is a Thread (a magnifier in its head, as his is). Mended to the new fact (his A1405, rule 8): the first head draws the button of
/// the window's menu only while a line of that menu is live, so a newer version waits in this window (`newer`).
fn open(cx: &mut TestAppContext, width: f32, panes: &[PaneId], hidden: &[&str], away: bool) -> Scene {
    let guard = Held { _lock: crate::probe::lock_window(), _alone: crate::testkit::programs_first::alone() };
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let panes = panes.to_vec();
    let hidden: Vec<String> = hidden.iter().map(|id| id.to_string()).collect();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Vertical;
                ws.config.tabs_side = TabsSide::Left;
                ws.config.tabs_hide = TabsHide::Never;
                ws.config.chrome_when_list_away = Some(ChromeWhenListAway::Hover);
                ws.config.bar_buttons_hidden = Some(hidden);
                ws.update.rows = newer();
                tab_of(&mut ws, &panes, "front", window, cx);
                tab_of(&mut ws, &[500], "other", window, cx);
                ws.active = 0;
                ws.sidebar.away = away;
                ws
            })
        })
        .expect("a window")
    });
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&100].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[crate::chat::Event::Reset, crate::chat::Event::Hello { who: "OpenCode".into(), cwd: "/w/100".into(), ready: true, session: Some("sess-100".into()) }], cx);
        });
    });
    // The window is in front, as it is while a person points in it: the top row of a window that conceals it comes for a pointer only then (`notify::window_active`, which a script's `active yes`
    // turns on the same way), and with it the head of the first card, so a window that is never in front by itself, as an offscreen one is not, had nothing to point at.
    crate::notify::pretend_active(Some(true));
    cx.run_until_parked();
    settle(cx);
    (guard, handle, view)
}

/// Every control that the last frame drew, by name: its left and top edge, its width and its height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

/// A point of the head's own band, between its ends.
fn on_the_head_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> (f32, f32) {
    let head = spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")];
    (head[0] + head[2] / 2.0, head[1] + head[3] / 2.0)
}

/// The pointer goes onto the head of a pane whose row is concealed (`chrome` says `hover`): over a Thread the row comes from the gutter along the window's top edge alone (its first lines take
/// presses), so the pointer reaches that edge first, above the head, and then goes down onto it.
fn point_on_the_head(cx: &mut TestAppContext, handle: AnyWindowHandle, on_head: (f32, f32)) {
    point_at(cx, handle, (on_head.0, 2.0));
    point_at(cx, handle, on_head);
}

/// A point of the body of the pane, well under its head.
fn in_the_body_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> (f32, f32) {
    let rect = cx.update(|cx| workspace.read(cx).layout.rect_of(pane)).expect("the pane is drawn");
    (rect.x + rect.w / 2.0, rect.y + rect.h - 60.0)
}

/// A press on the control of this name, as the mouse makes it: a double press, since a plain one on a place that drags the window is a press that the test window cannot take
/// (`drag_window`: `start_window_move`), and the button takes either as a click.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    spots(cx, handle, "");
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 2, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 2 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
}

/// Whether the card of Files and Changes is open.
fn card_is_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).files.open)
}

/// What GPUI says of the picture of a button that comes with the head: `Some(drawn)`, or none where the button has no group to wait for (it is drawn).
fn picture(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str, pane: PaneId) -> Option<bool> {
    let id = ElementId::NamedChild(Arc::new(ElementId::from((name, pane))), "picture".into());
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible())).expect("the window is open")
}

/// Whether the picture of a button of the head is drawn, by what `picture` says: it waits for the head's group and the group is pointed at, or it waits for no group (the head is drawn whole, as it
/// is while the window's top row is in, `pane_view`'s `buttons`).
fn shown_in_the_head(picture: Option<bool>) -> bool {
    picture != Some(false)
}

/// The names that the last frame drew inside this box, from the left.
fn inside(seen: &BTreeMap<String, [f32; 4]>, head: [f32; 4]) -> Vec<(&str, [f32; 4])> {
    let mut found: Vec<(&str, [f32; 4])> = seen
        .iter()
        .filter(|(_, b)| b[0] >= head[0] - 0.5 && b[0] + b[2] <= head[0] + head[2] + 0.5 && b[1] >= head[1] - 0.5 && b[1] + b[3] <= head[1] + head[3] + 0.5)
        .map(|(name, b)| (name.as_str(), *b))
        .collect();
    found.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    found
}

/// The signs of the first head that are drawn, by name, from the left.
fn signs(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&'static str> {
    let head = seen["pane-head-100"];
    inside(seen, head).into_iter().filter_map(|(name, _)| THE_SIGNS.iter().copied().find(|sign| *sign == name)).collect()
}

/// The lines of the menu that the `bar-more` of a head opens, as `(key, words)`: none where the head carries none.
fn window_lines(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<(String, String)> {
    cx.update(|cx| workspace.read(cx).window_groups_of(id, cx).into_iter().flatten().map(|line| (line.key.to_string(), line.label.to_string())).collect())
}

/// The keys of the lines of a pane's whole menu, the one that the `...` of every head opens.
fn pane_keys(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(id, PaneMenuKind::Head, cx)).keys().into_iter().flatten().map(str::to_string).collect()
    })
}

/// Whether the window's menu has a line for the panel: the line is told by its key and by its words.
fn has_the_line(lines: &[(String, String)]) -> bool {
    lines.iter().any(|(key, words)| key == "files" && words == "Files and changes")
}

/// Step 1 of his A1027i, and the pins of the mend: the door is drawn, in the head's right group, before the window's own, and a press on it opens the card and a second put it away.
/// The window's menu has no line for the panel while the door is drawn, and neither has the `...`. At 1180 and 700 points, with the pointer on the head.
#[gpui_kit::test]
fn in_one_row_the_first_head_draws_the_files_door_before_the_windows_door_and_a_press_opens_the_card_and_a_second_puts_it_away(cx: &mut TestAppContext) {
    for width in [1180.0, 700.0] {
        let (_guard, handle, workspace) = open(cx, width, &[100], &HIS_HIDDEN, true);
        let on_head = on_the_head_of(cx, handle, 100);
        point_on_the_head(cx, handle, on_head);
        let seen = boxes(cx, handle);
        let head = seen["pane-head-100"];
        eprintln!("{width} points, inside the first head from the left: {:?}", inside(&seen, head).iter().map(|(name, b)| format!("{name}@{:.0}", b[0])).collect::<Vec<_>>());
        // The bar is not drawn, and what it held is not where it was.
        for name in ["palette", "sessions", "bar-board", "tab-strip", "strip-free"] {
            assert!(!seen.contains_key(name), "{width}: {name} is the bar's and the bar is not drawn: {:?}", seen.keys().collect::<Vec<_>>());
        }
        assert_eq!(signs(&seen), THE_SIGNS, "{width}: the right end of the first head, from the left: the door to Files, the window's door, the magnifier, the `...`, the cross");
        let door = seen["files"];
        assert!(door[0] >= head[0] && door[0] + door[2] <= head[0] + head[2] && door[1] >= head[1] && door[1] + door[3] <= head[1] + head[3], "{width}: the door is inside the head: {door:?} {head:?}");
        assert!(door[0] + door[2] <= seen["bar-more"][0], "{width}: it stands before the window's door: {door:?} {:?}", seen["bar-more"]);
        assert_eq!((door[2], door[3]), (crate::controls::ICON_BUTTON, crate::controls::ICON_BUTTON), "{width}: a sign of the head, of its size");
        assert!(!seen.contains_key("pane-head-101"), "{width}: one pane");
        // Which line of which menu is `Files and changes`: none while the door is drawn, in the window's menu or in the `...`'s.
        let window = window_lines(cx, &workspace, 100);
        assert!(!window.iter().any(|(key, words)| key == "files" || words == "Files and changes"), "{width}: the window's menu has no line for the panel while the head has its door: {window:?}");
        let pane = pane_keys(cx, &workspace, 100);
        assert!(!pane.iter().any(|key| key == "files" || key == "toggle-files"), "{width}: nor has the pane's: {pane:?}");
        // A press opens the card, the door stays and is lit, a second puts the card away.
        assert!(!card_is_open(cx, &workspace), "{width}: the card is closed at first");
        press(cx, handle, "files");
        assert!(card_is_open(cx, &workspace), "{width}: a press on the door opens the card");
        let open = boxes(cx, handle);
        assert!(open.contains_key("files-close"), "{width}: and the card is drawn: {:?}", open.keys().collect::<Vec<_>>());
        if width > 1000.0 {
            assert!(open.contains_key("files"), "{width}: the door is where it was while the card is open: {:?}", open.keys().collect::<Vec<_>>());
            press(cx, handle, "files");
            assert!(!card_is_open(cx, &workspace), "{width}: a second press puts the card away");
            assert!(!boxes(cx, handle).contains_key("files-close"), "{width}: and it is gone");
        }
    }
}

/// The door follows the head's rest rule (`AtRest`): clear while the pointer is not on the head, drawn while it is, and it stays where it is for the pointer to come; while the card it opens
/// is open it is drawn whatever the pointer does, lit in the text's colour as the bar's button is (`reveal_over_the_head`).
#[gpui_kit::test]
fn the_files_door_is_clear_at_rest_drawn_with_the_pointer_on_the_head_and_never_clear_while_its_card_is_open(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1180.0, &[100], &HIS_HIDDEN, true);
    let body = in_the_body_of(cx, &workspace, 100);
    point_at(cx, handle, body);
    let at_rest = boxes(cx, handle);
    assert_eq!(signs(&at_rest), THE_SIGNS, "the door is in the head at rest, where a script finds it: {:?}", at_rest.keys().collect::<Vec<_>>());
    assert_eq!(picture(cx, handle, "pane-files", 100), Some(false), "but its picture is not drawn while the pointer is somewhere else");
    // Mended to the new fact (his A1405, rule 8): the window's door is drawn only for what is live (a newer version waits in this window), and then it does not wait for the pointer: it stays in sight with its dot.
    assert_eq!(picture(cx, handle, "bar-more", 100), None, "the window's door, which what is live brought back, is not clear at rest");
    let head = on_the_head_of(cx, handle, 100);
    point_on_the_head(cx, handle, head);
    let pointed = boxes(cx, handle);
    // MENDED to the new fact (`chrome`, A1374: the head of a card at the window's top comes and goes with the row of the window's buttons): the pointer that came down onto the head from the gutter has the row in,
    // and a head that is drawn whole with the row waits for no group (`picture` says none), where a head that the row does not hold is drawn by the pointer on it (`Some(true)`). Either way the door is drawn.
    assert!(shown_in_the_head(picture(cx, handle, "pane-files", 100)), "the pointer on the head brings it, with the head's other signs");
    assert!(shown_in_the_head(picture(cx, handle, "bar-more", 100)), "and the window's door");
    for name in THE_SIGNS {
        assert_eq!(at_rest[name], pointed[name], "{name}: nothing jumps when the pointer comes");
    }
    // At rest it wears the frame's rest ink, as the signs beside it do, and the quiet ink once the pointer is on it; it is lit, in the text's colour, while its card is open.
    let theme = cx.update(|cx| workspace.read(cx).theme);
    let inks = |cx: &mut TestAppContext| {
        crate::controls::forget_pictures();
        for _ in 0..2 {
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
            settle(cx);
        }
        crate::controls::pictures_drawn()
    };
    let told = inks(cx);
    assert_eq!(told.get("pane-files-100").copied(), Some((theme.chrome_rest, Some(theme.text_dim))), "at rest it wears the ink of the frame: {:?}", told.get("pane-files-100"));
    assert_eq!(told.get("pane-files-100"), told.get("bar-more-100"), "as the window's door does");
    press(cx, handle, "files");
    // MENDED to the new fact (`chrome`, rule 8): the door is in the head, which is part of the row that `hover` conceals, so with the pointer in the body it goes with the row; the pointer stays on the head here.
    boxes(cx, handle);
    assert!(card_is_open(cx, &workspace));
    assert_eq!(picture(cx, handle, "pane-files", 100), None, "while its card is open it waits for no group: it is drawn, with the pointer on the head");
    assert_eq!(inks(cx).get("pane-files-100").copied(), Some((theme.text, None)), "and it is lit, the text's colour");
    press(cx, handle, "files");
    point_at(cx, handle, body);
    boxes(cx, handle);
    assert!(!card_is_open(cx, &workspace));
    assert_eq!(picture(cx, handle, "pane-files", 100), Some(false), "the card is away and the door is clear again at rest");
}

/// What a head of a window in one row was, in one scene of the table of `a_narrow_first_head_gives_the_files_door_up_first`.
#[derive(Debug)]
struct Head {
    /// How wide the first card is.
    card: f32,
    /// How wide the pane is as the layout has it, which is what `doors_taken` is asked of (`render_pane`): the head stands inside it, a little narrower.
    rect: f32,
    door: bool,
    window_door: bool,
    dots: bool,
    close: bool,
    /// The window's menu has the line `Files and changes`.
    line: bool,
    /// What the corner takes from the head's room in this frame.
    corner: f32,
}

fn read_the_head(cx: &mut TestAppContext, width: f32, panes: &[PaneId], card_open: bool) -> Head {
    let (_guard, handle, workspace) = open(cx, width, panes, &HIS_HIDDEN, true);
    if card_open {
        cx.update(|cx| workspace.update(cx, |ws, _| ws.files.open = true));
    }
    let seen = boxes(cx, handle);
    let head = seen["pane-head-100"];
    let within = |name: &str| seen.get(name).is_some_and(|b| b[0] >= head[0] - 0.5 && b[0] + b[2] <= head[0] + head[2] + 0.5);
    let (corner, rect) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.corner_taken(ws.corner_of_pane(100)), ws.layout.rect_of(100).map_or(0.0, |rect| rect.w))
    });
    Head {
        card: head[2],
        rect,
        door: within("files"),
        window_door: within("bar-more"),
        dots: within("pane-move-100"),
        close: within("pane-close-100"),
        line: has_the_line(&window_lines(cx, &workspace, 100)),
        corner,
    }
}

/// The door gives way first in a head that has not the room for it, and the head keeps what it cannot do without: its name, the window's door, its `...` and its cross. The scenes are windows
/// the layout makes, and the first card of those is never narrower than the layout's own least, so at 1180, 700 and 560 points a head of one or two panes (the card of Files open or away) has the room,
/// and the head of one of three panes at 700 points has it only where the corner leaves it (a Mac's corner takes 121 of its 336 points since its buttons are discs of 24, and took 131; where it leaves the head less than the door needs the door gives way and the window's menu has the
/// line; the first run on a Mac showed that "every head has the room" had only been read on Windows): the window draws the door exactly where `files_door_fits` says, the door and the line `Files and changes` are the two ways to one thing (exactly one is there), and
/// wherever the door is drawn the name of a Thread's head is drawn too. A head that has not the room (`head_row::HEAD_LEAST` beyond the two doors) is asked of the frames of a window of
/// 700 and of 560 points (`doors_taken`, which `render_pane` asks of the card's own width): it keeps the window's door and has not the Files door.
#[gpui_kit::test]
fn a_narrow_first_head_gives_the_files_door_up_first_and_keeps_its_name_the_dots_and_the_windows_door(cx: &mut TestAppContext) {
    let scenes: [(f32, &[PaneId], bool); 8] = [
        (1180.0, &[100], false),
        (1180.0, &[100, 101], false),
        (1180.0, &[100], true),
        (700.0, &[100], false),
        (700.0, &[100, 101, 102], false),
        (700.0, &[100], true),
        (560.0, &[100], false),
        (560.0, &[100], true),
    ];
    let thread = HeaderChips { heading_chars: 8, find: true, ..Default::default() };
    let mut told = Vec::new();
    let mut cards = Vec::new();
    for (width, panes, card_open) in scenes {
        let head = read_the_head(cx, width, panes, card_open);
        let what = format!("{width} points, {} panes, card of Files {}", panes.len(), if card_open { "open" } else { "away" });
        eprintln!("{what}: {head:?}");
        // What a head cannot do without is never given up for the door: the window's door, the `...` and the cross are drawn in every head of the table.
        assert!(head.window_door && head.dots && head.close, "{what}: {head:?}");
        // The door and the line are the two ways to one thing: exactly one is there.
        assert_ne!(head.door, head.line, "{what}: the door is drawn or the window's menu has the line, never both and never neither: {head:?}");
        // Mended to the new fact (the capsule-size pack, rule 8): the draw asks `files_door_fits` of the pane's own width (`doors_taken(id, rect.w)`) and not of the head's, which stands a few points
        // inside it; the head of three panes at 700 points now has the corner's room less by what the two buttons of the pill lost, so the two widths fall on either side of the threshold.
        assert_eq!(head.door, super::one_row::files_door_fits(head.rect - head.corner), "{what}: the door is drawn where the head has the room for it: {head:?}");
        if head.door {
            // With the door and the window's door out of the room, the head keeps its name.
            let fit = header_fit_with(head.card - head.corner - 2.0 * super::one_row::DOOR_ROOM, thread, 0);
            assert_ne!(fit.name, ChipFit::Hidden, "{what}: the door is drawn and the name of the head is not: {head:?} {fit:?}");
        }
        told.push((what, head.door));
        cards.push(head.card);
    }
    // A head of one or two panes has the room for the door at every width of the table but one. The head of one of three panes at 700 points is a third of the window: whether its card keeps the room
    // beyond the corner depends on the corner (a Mac's takes 121 of its 336 points, a Windows window's is smaller), and what it has is already asserted above for each scene (the door where
    // `files_door_fits` says, the line where it is not), so no claim is made about that one scene beyond the rule.
    // The work panel is half of the room (his A1089a, rule 8), so at 700 points with its card open the panel is 342 and the head is left 332. Whether that has the room for the door beyond the corner is the
    // corner's, as for the head of three panes: a Mac's corner leaves it none and the window's menu has the line (the door and the line are one thing, asserted above), a Windows window's corner is smaller and
    // leaves it. Where the card is away, or the window is 560 and the panel has no room, the head has it on every system.
    assert!(
        told.iter().zip(scenes).all(|((_, door), (width, panes, card_open))| panes.len() > 2 || (width == 700.0 && card_open) || *door),
        "a head of one or two panes has the room for the door at every width of the table but the one that has the panel at its half beside it: {told:?}"
    );
    assert!(cards[5] < cards[3], "700 points: the panel of Files takes its half, so the head beside it is left less than the head of the same window with the card away: {cards:?}");
    // A head that has the least beyond the two doors has both; one that has a point less gives the Files door up and keeps the window's: in the frame of a window of 700 points and of 560.
    for width in [700.0, 560.0] {
        let (_guard, handle, workspace) = open(cx, width, &[100], &HIS_HIDDEN, true);
        boxes(cx, handle);
        let (kept, given_up) = cx.update(|cx| {
            let ws = workspace.read(cx);
            let corner = ws.corner_taken(ws.corner_of_pane(100));
            let least = super::head_row::HEAD_LEAST + 2.0 * super::one_row::DOOR_ROOM;
            (ws.doors_taken(100, corner + least), ws.doors_taken(100, corner + least - 1.0))
        });
        assert_eq!(kept, (2.0 * super::one_row::DOOR_ROOM, true), "{width} points: a head that keeps its least beyond the two doors has both");
        assert_eq!(given_up, (super::one_row::DOOR_ROOM, false), "{width} points: a head with a point less gives the Files door up and keeps the window's");
    }
}

/// A person who hid the button of the bar has no door in the head: it is the window's menu that has the line (the calm set that has it away is the same: `Hidden::has`).
#[gpui_kit::test]
fn with_files_hidden_by_the_person_the_head_has_no_door_and_the_windows_menu_has_the_line_that_opens_the_card(cx: &mut TestAppContext) {
    let hidden = ["bar-new-task", "bar-board", "files"];
    let (_guard, handle, workspace) = open(cx, 1180.0, &[100], &hidden, true);
    let on_head = on_the_head_of(cx, handle, 100);
    point_on_the_head(cx, handle, on_head);
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("files"), "the person hid it: {:?}", seen.keys().collect::<Vec<_>>());
    assert_eq!(signs(&seen), ["bar-more", "chat-find-open", "pane-move-100", "pane-close-100"], "the head is as it was");
    let lines = window_lines(cx, &workspace, 100);
    let keys: Vec<&str> = lines.iter().map(|(key, _)| key.as_str()).collect();
    assert!(has_the_line(&lines), "the line `Files and changes` is in the window's menu: {lines:?}");
    // The buttons that are not drawn come first, in the order of the bar's table: the Board's door, then the panel's.
    assert_eq!(keys.iter().position(|key| *key == "files"), keys.iter().position(|key| *key == "bar-board").map(|at| at + 1), "the hidden buttons are the first lines: {keys:?}");
    // The line is the door: it opens the card.
    press(cx, handle, "bar-more");
    press(cx, handle, "pane-menu-files");
    assert!(card_is_open(cx, &workspace), "the line opened the card of Files and Changes");
}

/// A window that had the door loses it when the person hides the button, and has the line in the next frame.
#[gpui_kit::test]
fn a_person_who_hides_the_button_while_the_head_has_its_door_loses_the_door_and_gets_the_line(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1180.0, &[100], &HIS_HIDDEN, true);
    let seen = boxes(cx, handle);
    assert!(seen.contains_key("files") && !has_the_line(&window_lines(cx, &workspace, 100)), "the door is drawn and the menu has no line: {:?}", seen.keys().collect::<Vec<_>>());
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.bar_buttons_hidden = Some(["bar-new-task", "bar-board", "files"].iter().map(|id| id.to_string()).collect());
            cx.notify();
        })
    });
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("files") && has_the_line(&window_lines(cx, &workspace, 100)), "the door is gone and the menu has the line: {:?}", seen.keys().collect::<Vec<_>>());
}

/// A frame with the list in the layout has the bar's buttons over the heads, and the bar's Files button is the one door (his A949f): the first head does not draw a second, and it is as it
/// was, with no window's door, which only a head that has no bar carries.
#[gpui_kit::test]
fn with_the_list_in_the_layout_the_bar_has_the_only_files_button_and_the_head_draws_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1180.0, &[100], &HIS_HIDDEN, false);
    let on_head = on_the_head_of(cx, handle, 100);
    point_on_the_head(cx, handle, on_head);
    let seen = boxes(cx, handle);
    crate::controls::forget_pictures();
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        settle(cx);
    }
    let told = crate::controls::pictures_drawn();
    assert!(told.contains_key("files"), "the bar's button is drawn: {:?}", told.keys().collect::<Vec<_>>());
    assert!(!told.contains_key("pane-files-100"), "and the head draws none of its own: {:?}", told.keys().collect::<Vec<_>>());
    assert!(!told.contains_key("bar-more-100"), "no window's door in the head either: {:?}", told.keys().collect::<Vec<_>>());
    for name in ["chat-find-open", "pane-move-100", "pane-close-100"] {
        assert!(seen.contains_key(name), "{name} is the head's own and stays: {:?}", seen.keys().collect::<Vec<_>>());
    }
    assert!(window_lines(cx, &workspace, 100).is_empty(), "the head carries none of the window's lines");
}

/// How much of two boxes (left, top, width, height) lies over each other, in square points.
fn overlap(a: [f32; 4], b: [f32; 4]) -> f32 {
    let (w, h) = ((a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]), (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]));
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

/// What a head carries of its pane, by probe name, where it is drawn: its tile, its name with its caret (the name's door), its `...` and its cross.
fn pieces_of(seen: &BTreeMap<String, [f32; 4]>, id: PaneId) -> Vec<(String, [f32; 4])> {
    [format!("pane-head-tile-{id}"), format!("pane-head-name-{id}"), format!("pane-head-door-{id}"), format!("pane-move-{id}"), format!("pane-close-{id}")]
        .into_iter()
        .filter_map(|name| seen.get(&name).map(|spot| (name, *spot)))
        .collect()
}

/// No piece of a head stands twice (b4482, `pack_head_and_bar_leftovers_1130`, row 2): the single head of his window is pinned above; here are a split of two panes and one of three, with the
/// card of Files and Changes shut and open. Each head is a place of its own, every piece of a pane stands inside the head that has its number, the window's signs that the first head carries are
/// among them, and no two pieces are drawn over each other. The card's own cross at the right end covers none of them. What is read is where things stand, never how they look.
#[gpui_kit::test]
fn in_a_split_each_head_has_its_pieces_once_inside_itself_and_none_is_drawn_over_another_with_the_card_of_files_shut_or_open(cx: &mut TestAppContext) {
    for panes in [vec![100, 101], vec![100, 101, 102]] {
        for card in [false, true] {
            let (_guard, handle, workspace) = open(cx, 1180.0, &panes, &HIS_HIDDEN, true);
            if card {
                cx.update(|cx| workspace.update(cx, |ws, _| ws.files.open = true));
            }
            let seen = boxes(cx, handle);
            let says = format!("{} panes, the card of Files {}", panes.len(), if card { "open" } else { "shut" });
            let heads: Vec<(PaneId, [f32; 4])> = panes.iter().map(|id| (*id, seen[&format!("pane-head-{id}")])).collect();
            for (at, (id, head)) in heads.iter().enumerate() {
                for (other, other_head) in &heads[at + 1..] {
                    assert!(overlap(*head, *other_head) <= 1.0, "{says}: the heads of {id} and {other} are two places: {head:?} {other_head:?}");
                }
            }
            let mut drawn: Vec<(String, [f32; 4])> = Vec::new();
            for (id, head) in &heads {
                let pieces = pieces_of(&seen, *id);
                assert!(pieces.iter().any(|(name, _)| name.starts_with("pane-close-")), "{says}: the head of {id} has its cross: {pieces:?}");
                for (name, spot) in &pieces {
                    let within = spot[0] >= head[0] - 0.5 && spot[0] + spot[2] <= head[0] + head[2] + 0.5 && spot[1] >= head[1] - 0.5 && spot[1] + spot[3] <= head[1] + head[3] + 0.5;
                    assert!(within, "{says}: {name} stands inside the head of its own pane: {spot:?} {head:?}");
                }
                // The name's door is its caret, drawn inside the name's own box (`pane-head-door-N` in `pane-head-name-N`), so it lies over the name by design.
                drawn.extend(pieces.into_iter().filter(|(name, _)| !name.starts_with("pane-head-door-")));
            }
            for name in ["files", "bar-more", "chat-find-open"] {
                if let Some(spot) = seen.get(name) {
                    drawn.push((name.to_string(), *spot));
                }
            }
            for (at, (a, spot_a)) in drawn.iter().enumerate() {
                for (b, spot_b) in &drawn[at + 1..] {
                    assert!(overlap(*spot_a, *spot_b) <= 1.0, "{says}: {a} and {b} are drawn over each other: {spot_a:?} {spot_b:?}");
                }
            }
            if card {
                let close = *seen.get("files-close").unwrap_or_else(|| panic!("{says}: the card has its cross: {:?}", seen.keys().collect::<Vec<_>>()));
                for (name, spot) in &drawn {
                    assert!(overlap(close, *spot) <= 1.0, "{says}: the card's cross covers {name}: {close:?} {spot:?}");
                }
            }
        }
    }
}