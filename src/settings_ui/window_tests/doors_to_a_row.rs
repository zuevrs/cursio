//! The other doors into the settings that name a page or a row (fix118 s3), as the window calls them when something outside the settings asks
//! (the palette, a note, the bar's popover): each is opened in a window of 900 by 700 and in the narrow form of 520 by 560, and what it names (the
//! form that takes the keyboard, the list that is lit) must be in the page's window when the page has come to rest. A door that names only a page
//! stays at the top of it.

use super::lit_rows_walk::{NARROW, WIDE, rich, start};
use super::*;
use std::time::Duration;

type Door = Box<dyn Fn(&mut SettingsView, &mut Window, &mut Context<SettingsView>)>;

/// A fresh window of this size, the door called as the window calls it, the page let settle and drawn: what it drew, what it says of itself, and
/// how far the page is taken down.
fn through(cx: &mut TestAppContext, size: (f32, f32), config: &Config, door: &Door) -> (Drawn, String, f32) {
    let (_guard, handle, view) = start(cx, config, size, false);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| door(view, window, cx))).expect("the window is open");
    drawn(cx, handle);
    crate::widgets::advance_clock(Duration::from_millis(500));
    let boxes = drawn(cx, handle);
    let (told, gone) = (said(cx, &view), cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y)));
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    (boxes, told, gone)
}

/// Whether the control is in the page's window: all of it, or its top where it is taller than the window.
fn in_sight(boxes: &Drawn, name: &str) -> Result<(), String> {
    let body = boxes.at("settings-body");
    let Some(at) = boxes.0.get(name).copied() else { return Err(format!("{name} is not drawn")) };
    let seen = if at.h > body.h { at.y >= body.y - 0.5 && at.y < body.bottom() } else { at.y >= body.y - 0.5 && at.bottom() <= body.bottom() + 0.5 };
    if seen { Ok(()) } else { Err(format!("{name} {at:?} is not in the window {body:?}")) }
}

/// The door of the palette's Teach My Agents About Cursio, with the page as it is once the look at the computer is back (the window asks for the page and then the files are read): the
/// first agent is here, and the frame `Cursio in the agent` that the door lights is in its page.
fn teach_door() -> Door {
    Box::new(|view, window, cx| {
        view.show_teach(window, cx);
        let home = super::agent_list::home_of("door-teach");
        let agents = super::agent_list::entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, crate::catalogue::State::Ready)).collect();
        super::agent_list::put_in_view(view, agents, &home, cx);
    })
}

/// Every door that names a control: what it is called, the control it names (by its probe name), and the call.
fn doors(computer: &'static str) -> Vec<(String, String, Door)> {
    let case = |name: &str, target: &str, door: Door| (name.to_string(), target.to_string(), door);
    let ix = |last: bool| if last { "5" } else { "0" };
    let row = format!("machine-row-{}", ix(computer == "m6"));
    vec![
        case("show_teach (Teach My Agents About Cursio)", "settings-lit", teach_door()),
        case("show_chat_agents (Add a Chat Agent)", "catalogue-add-name", Box::new(|view, window, cx| view.show_chat_agents(window, cx))),
        case("show_machines (Open Computers, Add a Computer)", "machine-host", Box::new(|view, window, cx| view.show_machines(window, cx))),
        case("show_computer Forward", "forward-local", Box::new(move |view, window, cx| view.show_computer(computer, Computing::Forward, window, cx))),
        case("show_computer Send", "files-here", Box::new(move |view, window, cx| view.show_computer(computer, Computing::Send, window, cx))),
        case("show_computer Fetch", "files-there", Box::new(move |view, window, cx| view.show_computer(computer, Computing::Fetch, window, cx))),
        case(
            "show_computer Download",
            "files-here",
            Box::new(move |view, window, cx| view.show_computer(computer, Computing::Download("/srv/x.log".to_string()), window, cx)),
        ),
        case(
            "show_computer Upload",
            "files-here",
            Box::new(move |view, window, cx| view.show_computer(computer, Computing::Upload { file: "/Users/me/x.log".to_string(), folder: "/srv".to_string() }, window, cx)),
        ),
        case("show_computer Update", &row, Box::new(move |view, window, cx| view.show_computer(computer, Computing::Update, window, cx))),
        // The `Edit in Settings` of the menu of a computer's heading in the list (b3339): its line, open.
        case("show_computer Show", &row, Box::new(move |view, window, cx| view.show_computer(computer, Computing::Show, window, cx))),
        case("show_schedules (the empty form)", "schedule-form-name", Box::new(|view, window, cx| view.show_schedules(Some(NEW_FORM), window, cx))),
        case("show_schedules (a template's form)", "schedule-form-name", Box::new(|view, window, cx| view.show_schedules(Some(0), window, cx))),
    ]
}

/// A file with this many computers, `m1` to `m6`.
fn computers(count: usize) -> Config {
    let machines: String = (1..=count).map(|n| format!("[[machine]]\nname = \"m{n}\"\nhost = \"me@m{n}\"\n")).collect();
    Config::parse(&machines).expect("a valid file")
}

#[gpui_kit::test]
fn every_door_that_takes_the_keyboard_to_a_control_has_it_in_sight_at_both_sizes(cx: &mut TestAppContext) {
    let mut failed = Vec::new();
    for (size_name, size) in [("900 x 700", WIDE), ("520 x 560", NARROW)] {
        for (door, target, call) in doors("DevBox") {
            let (boxes, told, _) = through(cx, size, &rich(), &call);
            let page = told.lines().find(|line| line.trim_start().starts_with("page: ")).unwrap_or("page: ?").trim().to_string();
            let seen = in_sight(&boxes, &target);
            eprintln!("DOOR {size_name} {door}: {page}; {}", match &seen { Ok(()) => "in sight".to_string(), Err(why) => why.clone() });
            if let Err(why) = seen {
                failed.push(format!("{size_name} {door}: {why}"));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[gpui_kit::test]
fn the_forms_under_a_long_list_of_computers_are_in_sight_when_a_door_names_them(cx: &mut TestAppContext) {
    // Six computers: the last one's line, and the forms that open under it, stand far down the page, which the doors above leave at its top.
    let mut failed = Vec::new();
    for (size_name, size) in [("900 x 700", WIDE), ("520 x 560", NARROW)] {
        for (door, target, call) in doors("m6").into_iter().filter(|(door, ..)| door.starts_with("show_computer") || door.starts_with("show_machines")) {
            let (boxes, _, gone) = through(cx, size, &computers(6), &call);
            let seen = in_sight(&boxes, &target);
            eprintln!("DOOR six computers {size_name} {door}: taken down by {gone:.0}; {}", match &seen { Ok(()) => "in sight".to_string(), Err(why) => why.clone() });
            if let Err(why) = seen {
                failed.push(format!("{size_name} {door}: {why}"));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[gpui_kit::test]
fn a_door_that_names_a_control_that_is_in_sight_already_leaves_the_page_where_it_is(cx: &mut TestAppContext) {
    // The page is never moved for nothing: one computer, the host field is in sight at the top.
    for (door, _, call) in doors("DevBox").into_iter().filter(|(door, ..)| door.starts_with("show_machines")) {
        let (_, _, gone) = through(cx, WIDE, &rich(), &call);
        assert_eq!(gone, 0.0, "{door}");
    }
}

#[gpui_kit::test]
fn the_doors_that_name_only_a_page_open_it_at_its_top(cx: &mut TestAppContext) {
    let pages: Vec<(&str, &str, Door)> = vec![
        ("show_tools", "page: tools", Box::new(|view, window, cx| view.show_tools(window, cx))),
        ("show_plugins", "page: plugins", Box::new(|view, window, cx| view.show_plugins(window, cx))),
        ("show_schedules (no form)", "page: schedules", Box::new(|view, window, cx| view.show_schedules(None, window, cx))),
    ];
    for (size_name, size) in [("900 x 700", WIDE), ("520 x 560", NARROW)] {
        for (door, page, call) in &pages {
            let (_, told, gone) = through(cx, size, &rich(), call);
            assert!(told.contains(page), "{size_name} {door}: {told}");
            assert_eq!(gone, 0.0, "{size_name} {door}: a page is opened at its top");
        }
    }
}

#[gpui_kit::test]
fn the_door_that_teaches_agents_lights_the_frame_of_cursio_in_the_agent_and_says_so(cx: &mut TestAppContext) {
    for size in [WIDE, NARROW] {
        let door = teach_door();
        let (boxes, told, _) = through(cx, size, &rich(), &door);
        assert!(told.contains("  lit: Cursio in the agent on agents\n"), "{size:?}: {told}");
        assert_eq!(in_sight(&boxes, "settings-lit"), Ok(()), "{size:?}");
    }
}

#[gpui_kit::test]
fn without_the_bring_two_doors_leave_their_form_under_the_fold(cx: &mut TestAppContext) {
    // The faults that the bring mends, as the page went before it: Add a Chat Agent opens its form far under the list of agents at both sizes,
    // and a computer low in a long list has the form of its files under the fold of the narrow window.
    let _old = crate::settings_ui::lit_row::old_way();
    let mut missed = Vec::new();
    for (size_name, size) in [("900 x 700", WIDE), ("520 x 560", NARROW)] {
        for (door, target, call) in doors("m6") {
            let config = if door.starts_with("show_chat_agents") { rich() } else { computers(6) };
            if !door.starts_with("show_chat_agents") && !door.starts_with("show_computer") {
                continue;
            }
            let (boxes, ..) = through(cx, size, &config, &call);
            if in_sight(&boxes, &target).is_err() {
                missed.push(format!("{size_name} {door}"));
            }
        }
    }
    eprintln!("DOOR old way misses: {missed:?}");
    assert!(missed.iter().any(|door| door.contains("show_chat_agents") && door.starts_with("900")), "{missed:?}");
    assert!(missed.iter().any(|door| door.contains("show_chat_agents") && door.starts_with("520")), "{missed:?}");
    assert!(missed.iter().any(|door| door.contains("show_computer") && door.starts_with("520")), "{missed:?}");
}
