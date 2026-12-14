//! The rows of Computers and Automations are reached with the Tab key (P3-1 of the third audit): a row that opens is a stop with the
//! ring, Enter and Space open it and shut it again as a press does, and the button that adds a computer and the templates to start from are stops too.
//! Until then Tab went over the buttons and the switches and never to a row, so Details, Forget, Run now, Edit and Delete could be
//! reached with the mouse only.

use super::*;

/// A key as a hand presses it: down and up, through the window's own dispatch. Enter and Space on the one that has the keyboard are a
/// click when the key comes up, so a key that only went down would not be a press.
pub(super) fn tap(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
        window.dispatch_event(
            gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }),
            cx,
        );
        window.dispatch_event(gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent { keystroke }), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// Who has the keyboard, as the window says it, and whether its ring is drawn.
pub(super) fn keyboard_is(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (String, bool) {
    let said = said(cx, view);
    let line = said.lines().find_map(|line| line.trim().strip_prefix("keyboard: ")).expect("the window says where the keyboard is");
    match line.strip_suffix(" (ring)") {
        Some(name) => (name.to_string(), true),
        None => (line.to_string(), false),
    }
}

/// The stops that Tab comes to, one press after the other, until it comes round to where it began (or `most` presses).
fn walk(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, most: usize) -> Vec<(String, bool)> {
    let mut stops = Vec::new();
    for _ in 0..most {
        tap(cx, handle, "tab");
        let now = keyboard_is(cx, view);
        if stops.len() > 3 && now.0 == "search" {
            break;
        }
        stops.push(now);
    }
    stops
}

/// Tab until the keyboard is on `name`, as far as `most` presses: whether it got there.
pub(super) fn tab_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str, most: usize) -> bool {
    (0..most).any(|_| {
        tap(cx, handle, "tab");
        keyboard_is(cx, view).0 == name
    })
}

/// How many stops Tab passes on the way to `name`.
fn stops_before(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> usize {
    let mut between = 0;
    while between < 60 {
        tap(cx, handle, "tab");
        if keyboard_is(cx, view).0 == name {
            break;
        }
        between += 1;
    }
    between
}

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// Where a stop stands in what a walk saw.
fn at(stops: &[(String, bool)], name: &str) -> usize {
    stops.iter().position(|(stop, _)| stop == name).unwrap_or_else(|| panic!("Tab never came to {name}: {stops:?}"))
}

/// A computer's line is a stop, with the ring, and in the order the lines are drawn (this Mac first); Enter opens the line and Space
/// puts it away; what is under an open line (its buttons) is reached by Tab from the line; and the button that adds a computer is a stop under the list.
#[gpui_kit::test]
fn tab_comes_to_each_computer_row_and_to_the_add_button_and_enter_and_space_open_and_shut_a_row(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("studio", "me@studio"), machine("denied", "me@denied"), machine("away", "me@away")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.builds.insert("studio".to_string(), remote::Build::Same);
            view.standing.insert("studio".to_string(), Standing::Reached(None));
            view.standing.insert("denied".to_string(), Standing::Failed(remote::explain("me@denied: Permission denied (publickey).", "me@denied")));
            view.standing.insert("away".to_string(), Standing::Failed(remote::explain("ssh: connect to host away port 22: Operation timed out", "me@away")));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle);

    let stops = walk(cx, handle, &view, 80);
    let rows = ["machine-row-this-mac", "machine-row-0", "machine-row-1", "machine-row-2"];
    let places: Vec<usize> = rows.iter().map(|row| at(&stops, row)).collect();
    assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "the rows are stops in the order they are drawn: {places:?} in {stops:?}");
    assert!(at(&stops, "machine-add-open") > places[3], "the button that adds a computer is under the list: {stops:?}");
    for name in rows.iter().copied().chain(["machine-add-open"]) {
        assert!(stops.iter().any(|(stop, ring)| stop == name && *ring), "the ring is drawn on {name}: {stops:?}");
    }
    // The buttons of the strips (Try again) are stops too, as they were: the rows come between them in the order of the page.
    assert!(stops.iter().filter(|(name, _)| name == "other").count() >= 2, "the buttons are stops too: {stops:?}");

    // Enter on the second computer opens its line, and Space puts it away again.
    assert!(tab_to(cx, handle, &view, "machine-row-1", 80), "Tab comes to the second computer's row");
    tap(cx, handle, "enter");
    let told = said(cx, &view);
    assert!(told.contains("denied: Needs a login") && told.contains("| open"), "Enter on the row opens it: {told}");
    assert_eq!(keyboard_is(cx, &view), ("machine-row-1".to_string(), true), "the keyboard stays on the row that was opened");
    // What is under the line is reached from it: Tab goes on into the buttons before the next row.
    let open_walk = stops_before(cx, handle, &view, "machine-row-2");
    // Back to the row (Shift-Tab goes back the same way), and Space shuts it.
    assert!(
        (0..80).any(|_| {
            tap(cx, handle, "shift-tab");
            keyboard_is(cx, &view).0 == "machine-row-1"
        }),
        "Shift-Tab comes back to the row"
    );
    tap(cx, handle, "space");
    let told = said(cx, &view);
    assert!(!told.contains("| open"), "Space on the row puts it away: {told}");
    let shut_walk = stops_before(cx, handle, &view, "machine-row-2");
    assert!(open_walk > shut_walk, "an open row has stops of its own between it and the next row ({open_walk} against {shut_walk})");

    // Enter on the button that adds a computer opens the form with the keyboard in the field of where ssh goes, and Escape puts the empty form away.
    assert!(tab_to(cx, handle, &view, "machine-add-open", 80), "Tab comes to the button that adds a computer");
    assert!(!cx.update(|cx| view.read(cx).computers.adding));
    tap(cx, handle, "enter");
    assert!(cx.update(|cx| view.read(cx).computers.adding), "Enter on the button opens the form");
    let at_the_address = cx.update_window(handle, |_, window, cx| view.read(cx).machine_host.read(cx).focus.is_focused(window)).expect("the window is open");
    assert!(at_the_address, "the keyboard is in the field of where ssh goes");
    tap(cx, handle, "escape");
    assert!(!cx.update(|cx| view.read(cx).computers.adding), "and Escape puts the form away, with the button back under the list");
}

/// An automation's line is a stop followed by its own switch; Enter opens it (its history, Run now, Edit and Delete are then reached by
/// Tab) and Space puts it away; on an empty page the four templates to start from are stops, and Enter on one opens the form with it.
#[gpui_kit::test]
fn tab_comes_to_each_automation_row_and_to_each_template_and_enter_and_space_open_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    drawn(cx, handle);
    let stops = walk(cx, handle, &view, 60);
    let order: Vec<usize> = ["schedule-row-1", "schedule-switch-1", "schedule-row-2", "schedule-switch-2"].iter().map(|name| at(&stops, name)).collect();
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "a row, then its own switch, then the next row: {order:?} in {stops:?}");
    assert!(stops.iter().any(|(name, ring)| name == "schedule-row-1" && *ring) && stops.iter().any(|(name, ring)| name == "schedule-row-2" && *ring), "{stops:?}");

    assert!(tab_to(cx, handle, &view, "schedule-row-1", 60), "Tab comes to the first rule");
    assert!(!said(cx, &view).contains("history shown"));
    tap(cx, handle, "enter");
    assert!(said(cx, &view).contains("1: nightly") && said(cx, &view).contains("| history shown"), "Enter opens the rule: {}", said(cx, &view));
    // Its buttons are under the line and Tab reaches them: Run now, Edit and Delete come before the next row.
    let after = walk(cx, handle, &view, 12);
    assert!(after.iter().take_while(|(name, _)| name != "schedule-row-2").count() >= 3, "the opened rule's buttons are stops: {after:?}");
    assert!(
        (0..80).any(|_| {
            tap(cx, handle, "shift-tab");
            keyboard_is(cx, &view).0 == "schedule-row-1"
        }),
        "Shift-Tab comes back to the rule"
    );
    tap(cx, handle, "space");
    assert!(!said(cx, &view).contains("history shown"), "Space puts it away: {}", said(cx, &view));
    drop(_guard);

    // With no rule the four templates are stops, in the order they are drawn, and Enter on one opens the form.
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &Config::default());
    drawn(cx, handle);
    let stops = walk(cx, handle, &view, 40);
    let templates: Vec<usize> = ["schedule-tpl-triage", "schedule-tpl-tests", "schedule-tpl-health", "schedule-tpl-changelog"]
        .iter()
        .filter_map(|name| stops.iter().position(|(stop, ring)| stop == name && *ring))
        .collect();
    assert_eq!(templates.len(), 4, "each template is a stop with a ring: {stops:?}");
    assert!(templates.windows(2).all(|pair| pair[0] < pair[1]), "in the order they are drawn: {stops:?}");
    assert!(!cx.update(|cx| view.read(cx).schedules.form.open));
    assert!(tab_to(cx, handle, &view, "schedule-tpl-triage", 40), "Tab comes to the first template");
    tap(cx, handle, "enter");
    assert!(cx.update(|cx| view.read(cx).schedules.form.open), "Enter on a template opens the form");
}
