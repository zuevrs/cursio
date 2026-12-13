//! The empty Thread's room (`newroom`) in a window: where the field stands, what is over it and under it, where it goes for a list of offers
//! or a menu that would reach over the head, what the first message does to it, and what the keyboard finds in it. The window of these tests
//! is the Thread alone (no head over it), so the "pane" is the window and its top is the top of the head that a list must not cover.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::{click_named, Boxes};
use super::menus_and_slash::{claude_settings, slash_window};
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// The window at `width` by `height`, drawn until it settles, and the boxes of what is named in it.
pub(super) fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// `drawn`, and then again once the clock has gone past the glide of the field (`newroom::slide`, 200 ms): a stand that changed is drawn
/// where the field was in the frames of the change and goes on from there over the time of the move, so the place that the field has been
/// laid out at is read after it. A stand that did not change is the same place in both.
fn settled(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    let _ = drawn(window, cx, width, height);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn(window, cx, width, height)
}

/// What the agent says when it is up in `cwd`.
fn hello(cwd: &str) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: cwd.into(), ready: true, session: Some("s1".into()) }
}

/// A window over the empty Thread of an agent that is up in `cwd` (and has said `said` after that).
pub(super) fn room_window(cx: &mut TestAppContext, cwd: &str, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![hello(cwd)];
    events.extend(said);
    slash_window(cx, events)
}

/// A folder named `name` under a folder of this run's own, and a branch in it where `branch` says one (`handoff::branch_of` reads the head
/// of the repository, so a head is all it takes).
fn a_folder(parent: &str, name: &str, branch: Option<&str>) -> String {
    let dir = crate::testkit::scratch::dir("room-window").join(parent).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(branch) = branch {
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(dir.join(".git/HEAD"), format!("ref: refs/heads/{branch}\n")).unwrap();
    }
    dir.to_string_lossy().into_owned()
}

/// `count` commands that the agent says it has, so that a `/` lists as many rows.
fn commands(count: usize) -> Event {
    Event::Commands { items: (1..=count).map(|n| chat::Command { name: format!("tool{n}"), about: "does a thing".into(), hint: None }).collect() }
}

/// The first message of a Thread, as the window hears it.
fn first_message() -> Vec<Event> {
    vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_of(boxes)))
}

fn names_of(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-")).collect()
}

pub(super) fn bottom(one: (f32, f32, f32, f32)) -> f32 {
    one.1 + one.3
}

#[gpui_kit::test]
fn an_empty_thread_has_its_field_in_the_middle_with_one_row_over_it_and_nothing_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = room_window(cx, "/home/someone/projects/a-rather-long-folder-name", Vec::new());
    cx.update_window(handle, |_, window, cx| {
        for (width, height) in [(900.0f32, 700.0f32), (520.0, 600.0), (320.0, 600.0)] {
            let boxes = drawn(window, cx, width, height);
            let (room, field) = (at(&boxes, "chat-state-room"), at(&boxes, "chat-field"));
            // One block, with as much of the pane over it as under it.
            let (over, under) = (room.1, height - bottom(room));
            assert!((over - under).abs() <= 1.5, "{width}x{height}: {over} over the block and {under} under it: {room:?}");
            assert!(field.1 > height / 3.0 && bottom(field) < height * 2.0 / 3.0, "{width}x{height}: the field is in the middle third of the pane: {field:?}");
            // The row is over the field, at the field's left edge. Mended to the new fact (fix394, his A801): the three starters that hung under the field of an agent that told
            // no commands are gone, so nothing hangs under it, for any agent.
            let row = ["chat-new-folder", "chat-new-where", "chat-new-agent"].map(|name| at(&boxes, name));
            assert!(row.iter().all(|one| bottom(*one) <= field.1 + 0.5 && one.1 >= room.1 - 0.5), "{width}x{height}: the row is over the field: {row:?} {field:?}");
            assert!((row[0].0 - field.0).abs() <= S2 + 0.5, "{width}x{height}: the row begins at the field's edge: {:?} {field:?}", row[0]);
            // How the row wraps: the row of the folder, the place and the agent is two lines in a pane as narrow as the phone's.
            let lines = |ones: &[(f32, f32, f32, f32)]| {
                let mut ys: Vec<i32> = ones.iter().map(|one| one.1.round() as i32).collect();
                ys.dedup();
                ys.len()
            };
            let row_lines = lines(&row);
            match width as i32 {
                900 | 520 => assert_eq!(row_lines, 1, "{width}: {row:?}"),
                _ => assert_eq!(row_lines, 2, "{width}: {row:?}"),
            }
            // Nothing hangs out of the pane at its sides.
            assert!(boxes.iter().filter(|(name, _)| name.starts_with("chat-new-") || name.starts_with("chat-state-")).all(|(_, one)| one.0 >= -0.5 && one.0 + one.2 <= width + 0.5));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_field_and_the_row_do_not_move_when_a_list_of_offers_opens_and_when_it_goes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", Vec::new());
    let with = cx
        .update_window(handle, |_, window, cx| {
            let with = drawn(window, cx, 900.0, 700.0);
            // Typing a `/` opens a list over the field. (It took the three starters away, which were what it would cover; they are gone for every agent now: fix394.)
            view.update(cx, |view, cx| view.add_text("/", window, cx));
            with
        })
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let open = drawn(window, cx, 900.0, 700.0);
        assert!(open.contains_key("chat-offers"), "the list is drawn: {:?}", names_of(&open));
        assert_eq!(at(&open, "chat-field"), at(&with, "chat-field"), "and the field has not moved for it");
        assert_eq!(at(&open, "chat-new-folder").1, at(&with, "chat-new-folder").1, "nor the row");
        view.update(cx, |view, cx| view.offer_close(cx));
        let gone = drawn(window, cx, 900.0, 700.0);
        assert!(gone.contains_key("chat-state-room") && !gone.contains_key("chat-offers"), "the room is back when the list is gone: {:?}", names_of(&gone));
        assert_eq!(at(&gone, "chat-field"), at(&with, "chat-field"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_agent_that_told_its_commands_has_the_row_and_the_field_and_no_starters(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = room_window(cx, "/w", vec![commands(3)]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        let (room, field) = (at(&boxes, "chat-state-room"), at(&boxes, "chat-field"));
        assert!(["chat-new-folder", "chat-new-where", "chat-new-agent"].iter().all(|name| bottom(at(&boxes, name)) <= field.1 + 0.5), "the row is over the field");
        assert!(boxes.keys().all(|name| !name.starts_with("chat-state-starter")), "no starters under the field, as for an agent that told none: {:?}", names_of(&boxes));
        let (over, under) = (room.1, 700.0 - bottom(room));
        assert!((over - under).abs() <= 1.5, "and the block is in the middle: {over} over it and {under} under it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_says_the_folder_and_its_branch_and_where_it_runs_and_a_folder_with_no_git_has_no_branch(cx: &mut TestAppContext) {
    let repo = a_folder("with", "alpha", Some("feature/room"));
    let plain = a_folder("without", "alpha", None);
    let (_guard, handle, terminal, view) = room_window(cx, &repo, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let with = drawn(window, cx, 900.0, 700.0);
        let facts = view.read(cx).room_facts(cx);
        assert_eq!((facts.who.as_str(), facts.folder.as_str(), facts.branch.as_deref(), facts.computer.as_deref()), ("Claude Code", "alpha", Some("feature/room"), None));
        // The folder with no repository in it says the folder and no branch word: its box is only as wide as the folder's name.
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello(&plain)], cx));
        let without = drawn(window, cx, 900.0, 700.0);
        let facts = view.read(cx).room_facts(cx);
        assert_eq!((facts.folder.as_str(), facts.branch.as_deref()), ("alpha", None));
        assert!(at(&with, "chat-new-folder").2 > at(&without, "chat-new-folder").2 + 20.0, "the branch is a word of its own in the row: {:?} {:?}", at(&with, "chat-new-folder"), at(&without, "chat-new-folder"));
        // A Computer is named where this Mac was, and its folder is not one that this Mac can read a branch of.
        let this_mac = at(&without, "chat-new-where").2;
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello(&repo)], cx));
        view.update(cx, |view, cx| {
            view.local = false;
            view.set_machine(Some("studio-in-the-attic".to_string()), cx);
        });
        let remote = drawn(window, cx, 900.0, 700.0);
        let facts = view.read(cx).room_facts(cx);
        assert_eq!((facts.computer.as_deref(), facts.branch.as_deref()), (Some("studio-in-the-attic"), None));
        assert!(at(&remote, "chat-new-where").2 > this_mac + 20.0, "the name of the Computer is in the row: {:?} {this_mac}", at(&remote, "chat-new-where"));
    })
    .unwrap();
}

/// b902: where a Thread runs on this Mac is said in the word that the list of tabs and the bar use for it: `This Mac`, or the name that the settings give it.
#[gpui_kit::test]
fn the_row_says_this_mac_in_the_word_the_list_of_tabs_uses_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let plain = at(&drawn(window, cx, 900.0, 700.0), "chat-new-where").2;
        assert_eq!(view.read(cx).room_facts(cx).this_mac, "This Mac", "until the window says otherwise it is the word that the list of tabs has");
        view.update(cx, |view, cx| view.set_this_mac("Studio upstairs in the corner", cx));
        let named = at(&drawn(window, cx, 900.0, 700.0), "chat-new-where").2;
        assert_eq!(view.read(cx).room_facts(cx).this_mac, "Studio upstairs in the corner");
        assert!(named > plain + 40.0, "the row says the name that was given: {named} wide, against {plain} for This Mac");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_agent_in_the_row_is_plain_words_until_the_head_has_a_door_for_it_and_then_a_press_or_enter_asks_for_the_door_at_its_foot(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", Vec::new());
    let heard = Rc::new(RefCell::new(Vec::new()));
    let kept = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::HandOff(at) = event {
                kept.borrow_mut().push((f32::from(at.x), f32::from(at.y)));
            }
        })
    });
    // No window has said how to ask: the agent is words, with nothing to press.
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
        click_named(window, cx, "chat-new-agent");
        assert_eq!(crate::controls::stop_here(window), None, "and it is no stop of the Tab key");
    })
    .unwrap();
    cx.run_until_parked();
    assert!(heard.borrow().is_empty(), "a press on words asks for nothing: {:?}", heard.borrow());
    // The head has a door for it: a press asks the window for that door, at the left of the control and two points under it.
    view.update(cx, |view, _| view.set_door_source(Rc::new(|_| true)));
    let door = cx
        .update_window(handle, |_, window, cx| {
            let boxes = drawn(window, cx, 900.0, 700.0);
            click_named(window, cx, "chat-new-agent");
            at(&boxes, "chat-new-agent")
        })
        .unwrap();
    cx.run_until_parked();
    let first = *heard.borrow().first().expect("a press on the agent asks for the door");
    assert!((first.0 - door.0).abs() <= 1.5 && (first.1 - (bottom(door) + 2.0)).abs() <= 1.5, "at {first:?} for a control at {door:?}");
    // The keyboard asks the same door at the same place.
    heard.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| {
        let to_the_field = view.read(cx).focus.clone();
        window.focus(&to_the_field, cx);
        window.render_frame(cx);
        for _ in 0..60 {
            if crate::controls::stop_here(window).as_deref() == Some("chat-new-agent") {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-new-agent"), "Tab reaches the agent");
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().as_slice(), [first], "Enter asks the same door at the same place");
}

#[gpui_kit::test]
fn tab_goes_from_the_agent_to_the_field_and_through_the_bar_and_round_and_escape_goes_back_to_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", vec![claude_settings("default")]);
    view.update(cx, |view, _| view.set_door_source(Rc::new(|_| true)));
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
        let here = |window: &Window, cx: &App| match crate::controls::stop_here(window) {
            Some(name) => name,
            None if view.read(cx).focus.is_focused(window) => "field".to_string(),
            None => "nowhere".to_string(),
        };
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        let mut seen = Vec::new();
        for _ in 0..40 {
            window.press("tab", cx);
            window.render_frame(cx);
            let name = here(window, cx);
            if seen.contains(&name) {
                break;
            }
            seen.push(name);
        }
        let place = |name: &str| seen.iter().position(|one| one == name).unwrap_or_else(|| panic!("Tab never stops at {name}: {seen:?}"));
        // Mended to the new fact (fix394): the three starters were stops between the bar and the agent; the bar is followed by the agent now.
        assert!(place("chat-setting-model") < place("chat-new-agent"), "the bar, and round to the agent, which is the stop before the field: {seen:?}");
        assert!(seen.iter().all(|name| !name.starts_with("chat-state-starter")), "and no starter is a stop of the Tab key: {seen:?}");
        assert_eq!(seen.get(place("chat-new-agent") + 1).map(String::as_str), Some("field"), "and from the agent to the field: {seen:?}");
        // Escape from a chip of the bar goes back to the field, as it does from every control of the pane.
        for _ in 0..40 {
            if here(window, cx) == "chat-setting-model" {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(here(window, cx), "chat-setting-model");
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(here(window, cx), "field", "Escape goes back to the field");
    })
    .unwrap();
}

#[gpui_kit::test]
fn every_named_control_of_the_empty_room_is_24_points_each_way_to_hit_in_a_wide_pane_and_a_narrow_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_window(cx, "/home/someone/projects/a-rather-long-folder-name", Vec::new());
    view.update(cx, |view, _| view.set_door_source(Rc::new(|_| true)));
    cx.update_window(handle, |_, window, cx| {
        for (width, height) in [(900.0f32, 700.0f32), (320.0, 600.0)] {
            let boxes = drawn(window, cx, width, height);
            for name in ["chat-new-folder", "chat-new-where", "chat-new-agent"] {
                assert!(boxes.contains_key(name), "{name} is drawn at {width}: {:?}", names_of(&boxes));
            }
            let misses = crate::controls::under_hit(super::super::hit_tests::NOT_PRESSED);
            assert!(misses.is_empty(), "controls of the empty room under {} points a side at {width}:\n{}", crate::controls::HIT, misses.join("\n"));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_door_never_leaves_its_pane_at_200(cx: &mut TestAppContext) {
    // The row at its longest: a folder with a long name and a branch, the place, and an agent whose head has a door (a caret after its name). Each part
    // was `flex_none` with a width of its own, so in a pane narrower than the part it hung out of the pane and took the door's caret with it.
    let cwd = a_folder("narrow", "a-rather-long-folder-name", Some("a-long-branch-name"));
    let (_guard, handle, _terminal, view) = room_window(cx, &cwd, Vec::new());
    view.update(cx, |view, _| view.set_door_source(Rc::new(|_| true)));
    // Mended to the new fact (build160 item 6): in a pane this narrow the place is said only where another computer is open (`room_row`), so the window says
    // one is, and the row has all three parts that the test measures.
    view.update(cx, |view, _| view.set_computers_source(Rc::new(|_| true)));
    cx.update_window(handle, |_, window, cx| {
        // Mended to the new fact (build160 item 7): the narrowest pane that the layout makes is 140 points (`layout::MIN_PANE`), but a Thread under 200 gives up
        // and draws a card in place of the row (`give_up`, tested in `narrow`), so the narrowest row there is is that of a pane of 200 (a Thread of 174: a pane
        // keeps 26 round it), and one of 216.
        for width in [174.0f32, 190.0] {
            let boxes = drawn(window, cx, width, 600.0);
            // Mended to the new fact (build160 item 5): the row ends at the column's margin, which is 8 in a pane this narrow (`narrow::margin`), not 16.
            let margin = crate::chat_ui::narrow::margin(crate::chat_ui::narrow::class_of_thread(width));
            // Mended to the new fact (b972): in a row this narrow only the parts that fit whole stand, the agent first, so the long folder and the place are not
            // there; the agent is, and what is drawn stands inside the column.
            assert!(boxes.contains_key("chat-new-agent"), "{width}: the agent is in the row: {:?}", names_of(&boxes));
            for name in ["chat-new-folder", "chat-new-where", "chat-new-agent"] {
                let Some(&(left, _, wide, _)) = boxes.get(name) else { continue };
                assert!(
                    left >= -0.5 && left + wide <= width - margin + 0.5,
                    "{width}: `{name}` stands from {left} to {} and the row ends at {}: {:?}",
                    left + wide,
                    width - margin,
                    names_of(&boxes)
                );
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_room_row_is_one_line_in_a_small_pane(cx: &mut TestAppContext) {
    // The row at its longest: a folder with a long name and a branch, the place, and an agent whose head has a door. In a Small pane (a Thread of 174 to 253
    // points, a pane of 200 to 279) it is the folder and the agent on ONE line, with no branch (the study's Q4, build160 item 6); each part cuts its words to
    // the line, and from a Medium pane the row is as it was, with the branch and the place.
    // Mended to the new fact (b972): the folder is `abc`, short enough to stand beside the agent from a Thread of 253 (in a narrower line it is left out, which
    // `the_agent_keeps_its_name_whole_and_the_folder_stands_only_where_it_fits_whole` holds: it was 226 until the folder became a chip with a caret, build321); the long folder
    // of the row at its longest is not in a Small line at all.
    let cwd = a_folder("small", "abc", Some("a-long-branch-name"));
    let (_guard, handle, _terminal, view) = room_window(cx, &cwd, Vec::new());
    view.update(cx, |view, _| view.set_door_source(Rc::new(|_| true)));
    cx.update_window(handle, |_, window, cx| {
        for width in [174.0f32, 200.0, 226.0, 253.0] {
            let boxes = drawn(window, cx, width, 600.0);
            assert!(!boxes.contains_key("chat-new-branch"), "{width}: no branch in a Small pane: {:?}", names_of(&boxes));
            // The parts that stand are on one line, inside the column (its margin is 8 here).
            let stood: Vec<_> = ["chat-new-folder", "chat-new-where", "chat-new-agent"].iter().filter_map(|name| boxes.get(*name).map(|one| (*name, *one))).collect();
            let middle = |one: (f32, f32, f32, f32)| one.1 + one.3 / 2.0;
            for (name, one) in &stood {
                assert!((middle(*one) - middle(stood[stood.len() - 1].1)).abs() <= 1.0, "{width}: `{name}` is on the line of the agent: {stood:?}");
                assert!(one.0 >= S2 - 0.5 && one.0 + one.2 <= width - S2 + 0.5, "{width}: `{name}` stays inside the column: {one:?}");
            }
            assert!(stood.iter().any(|(name, _)| *name == "chat-new-agent"), "{width}: the agent is in the row: {stood:?}");
        }
        for width in [254.0f32, 320.0, 520.0] {
            let boxes = drawn(window, cx, width, 600.0);
            assert!(boxes.contains_key("chat-new-branch"), "{width}: a Medium or Wide pane keeps the branch: {:?}", names_of(&boxes));
            assert!(boxes.contains_key("chat-new-where"), "{width}: and the place: {:?}", names_of(&boxes));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_agent_keeps_its_name_whole_and_the_folder_stands_only_where_it_fits_whole(cx: &mut TestAppContext) {
    // b972 (build160's `Seen, not mended`): in a Thread of 174 to 200 points the one line has no room for the folder and the agent, and the two shrank
    // together, the folder to `a…` and the agent to `Claud…`, which said nothing. The agent is the first part (`narrow::one_line`): it keeps its whole name, and
    // the folder stands only where it fits whole beside it. The test platform sets every letter 7.2 points wide, so the agent with its mark, name and caret is
    // 136 points, the folder `abc` with its mark 56, and the line is 158, 184, 210 and 237 at the four widths.
    // Mended to the new fact (build321_new_tab_pickers_work, the owner's A931d): the folder is a chip that opens the list of folders now, with a caret after its words
    // (`room_picker`), 18 points wider, 74 with its mark. It fits beside the agent (136, the 4 between them and 74: 214) from a line of 237, a Thread of 253, and no longer
    // at 226, where the line is 210: the row leaves the folder out there as it leaves it out in a narrower line, whole or not at all.
    let cwd = a_folder("agent-first", "abc", None);
    let (_guard, handle, _terminal, view) = room_window(cx, &cwd, Vec::new());
    view.update(cx, |view, _| view.set_door_source(Rc::new(|_| true)));
    cx.update_window(handle, |_, window, cx| {
        // What the two parts are drawn at where they have room: a Thread of 300.
        let roomy = drawn(window, cx, 300.0, 600.0);
        let (door, folder) = (at(&roomy, "chat-new-agent").2, at(&roomy, "chat-new-folder").2);
        for (width, stands) in [(174.0f32, false), (200.0, false), (226.0, false), (253.0, true)] {
            let boxes = drawn(window, cx, width, 600.0);
            let agent = at(&boxes, "chat-new-agent");
            assert!(agent.2 >= door - 0.5, "{width}: the agent keeps its whole name: {agent:?} where a door is {door} wide");
            assert!(agent.0 + agent.2 <= width - S2 + 0.5, "{width}: and stays inside the column: {agent:?}");
            assert_eq!(boxes.contains_key("chat-new-folder"), stands, "{width}: the folder stands where it fits and not before: {:?}", names_of(&boxes));
            if let Some(&one) = boxes.get("chat-new-folder") {
                assert!(one.2 >= folder - 0.5, "{width}: it stands whole and not cut: {one:?} against {folder}");
                assert!((one.1 + one.3 / 2.0 - (agent.1 + agent.3 / 2.0)).abs() <= 1.0, "{width}: on the line of the agent: {one:?} {agent:?}");
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn this_mac_is_not_said_when_there_is_no_other_computer(cx: &mut TestAppContext) {
    // In a Small pane `This Mac` is said only where it tells one place from another: the Thread runs on another computer, or the window has another computer
    // open. A Thread here, in a window with no other computer, does not say where it is: there is no other place it could be.
    // Mended to the new fact (b972): the place stands only where it fits whole beside the agent, and the test platform's letters are wider than the system's,
    // so the Thread is 253 points, the widest that is Small, where `This Mac` and the agent both fit.
    let cwd = a_folder("small", "alpha", None);
    let (_guard, handle, _terminal, view) = room_window(cx, &cwd, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let alone = drawn(window, cx, 253.0, 600.0);
        assert!(!alone.contains_key("chat-new-where"), "no other computer: `This Mac` is not said: {:?}", names_of(&alone));
        // The window has another computer open: the place is said again.
        view.update(cx, |view, _| view.set_computers_source(Rc::new(|_| true)));
        let beside = drawn(window, cx, 253.0, 600.0);
        assert!(beside.contains_key("chat-new-where"), "another computer is open: `This Mac` is said: {:?}", names_of(&beside));
        view.update(cx, |view, _| view.set_computers_source(Rc::new(|_| false)));
        // A Thread that runs on another computer says which, whatever the window knows.
        view.update(cx, |view, cx| view.set_machine(Some("devbox".to_string()), cx));
        let there = drawn(window, cx, 253.0, 600.0);
        assert!(there.contains_key("chat-new-where"), "the Thread runs on devbox: the place is said: {:?}", names_of(&there));
        view.update(cx, |view, cx| view.set_machine(None, cx));
        // A pane that has room says it as it always did.
        let wide = drawn(window, cx, 320.0, 600.0);
        assert!(wide.contains_key("chat-new-where"), "a Medium pane says the place: {:?}", names_of(&wide));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_list_that_would_reach_over_the_head_brings_the_field_down_and_it_is_back_when_the_list_is_gone(cx: &mut TestAppContext) {
    // Eight commands, so that the list is tall: more than 300 points, and that and the 8 under it again under the top of the pane to clear it.
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", vec![commands(8)]);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 520.0);
        view.update(cx, |view, cx| view.add_text("/", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        // The field goes down by a glide now (`new_room_glide` holds the way): the list is never over the head in the frames of it, and the
        // field is at the foot where the time of the glide is gone, which is what `settled` reads. (It stood at the foot in the very frame of
        // the change until 2026-10-23.)
        let open = settled(window, cx, 900.0, 520.0);
        let list = at(&open, "chat-offers");
        assert!(list.1 >= -0.5, "the list stands inside the pane and does not reach over its head: {list:?}");
        assert!(!open.contains_key("chat-state-room"), "the field is not in the middle: {:?}", names_of(&open));
        let field = at(&open, "chat-field");
        assert!(520.0 - bottom(field) < 40.0, "it is at the foot, where it is in every Thread: {field:?}");
        assert!(bottom(list) <= field.1 + 0.5, "with the list over it");
        assert!((list.3 - view.read(cx).open_list_height().expect("a list is open")).abs() <= 1.5, "the height that the rule is given is the height that is drawn: {list:?}");
        view.update(cx, |view, cx| view.offer_close(cx));
        let gone = drawn(window, cx, 900.0, 520.0);
        assert!(gone.contains_key("chat-state-room"), "the room is back when the list is gone: {:?}", names_of(&gone));
        assert!(!gone.contains_key("chat-offers"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_list_that_clears_the_head_leaves_the_field_where_it_is_in_a_tall_pane_and_the_row_is_never_covered(cx: &mut TestAppContext) {
    // Mended for `/copy`, `/skills` and `/help` (b2398, b2400, b2401): the window lists them itself, so a bare `/` has two parts with a head over each, and the list of these eight commands is
    // 371 points tall (two heads, 48 points, more than it was). The pane that clears it is 960 tall and no longer 836: the list stands 79 points under the top of it.
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", vec![commands(8)]);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 1320.0, 960.0);
        view.update(cx, |view, cx| view.add_text("/", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let open = drawn(window, cx, 1320.0, 960.0);
        let (list, field, room) = (at(&open, "chat-offers"), at(&open, "chat-field"), at(&open, "chat-state-room"));
        assert!(list.1 > 40.0, "the list has the head's room over it: {list:?}");
        assert!(room.1 + 16.0 < field.1 && field.1 > 960.0 / 3.0 && bottom(field) < 960.0 * 2.0 / 3.0, "the field stayed in the middle: {field:?} {room:?}");
        assert!(bottom(list) <= field.1 + 0.5, "the list stands over the card of the field");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_rule_that_brings_the_field_down_is_the_height_of_the_list_and_the_room_over_the_field(cx: &mut TestAppContext) {
    // A list stands 8 points over the card, and is `open_list_height` tall: the field comes down where that does not fit between the card and the top of the pane. Mended with build305 (the
    // owner's A910, way C): the place of the card in the middle was a sum of the heights of its block (the row of 32, 3 more, the card and the foot row under it) and the block is no longer that
    // sum at every height, so it is read where the window puts the card with no list open (the frame that the rule itself measures, `anchor`), after the move of the field has ended.
    // Mended for `/copy`, `/skills` and `/help` (b2398, b2400, b2401): the list of these eight commands is 371 tall now (a head over each of its two parts), which fits over the card from a pane of
    // about 800 up, so a height of 900 is tried as well, and the line is still crossed.
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", vec![commands(8)]);
    let mut stands = Vec::new();
    for height in [520.0f32, 580.0, 680.0, 760.0, 900.0] {
        let card_top = cx
            .update_window(handle, |_, window, cx| {
                let closed = settled(window, cx, 900.0, height);
                let top = crate::probe::drawn_of("chat-field").map_or_else(|| at(&closed, "chat-field").1, |(_, y, ..)| y);
                view.update(cx, |view, cx| view.add_text("/", window, cx));
                top
            })
            .unwrap();
        cx.run_until_parked();
        let stood = cx
            .update_window(handle, |_, window, cx| {
                let open = drawn(window, cx, 900.0, height);
                let list = view.read(cx).open_list_height().expect("a list is open");
                view.update(cx, |view, cx| {
                    view.composer.update(cx, |input, cx| input.set_value("", window, cx));
                    view.offer_close(cx);
                });
                let _ = drawn(window, cx, 900.0, height);
                (height, open.contains_key("chat-state-room"), card_top - S2 - list >= 0.0, card_top, list)
            })
            .unwrap();
        stands.push(stood);
    }
    for (height, in_the_middle, fits, ..) in &stands {
        assert_eq!(in_the_middle, fits, "at {height}: the field is in the middle exactly where the list fits over it (height, in the middle, fits, the card's top, the list): {stands:?}");
    }
    assert!(stands.iter().any(|stood| stood.1) && stands.iter().any(|stood| !stood.1), "the line is crossed by the heights that were tried: {stands:?}");
}

#[gpui_kit::test]
fn a_menu_of_the_footer_brings_the_field_down_in_a_pane_too_short_for_it_and_does_not_in_a_tall_one(cx: &mut TestAppContext) {
    // Mended for `build16_form_calm`: the bar has a chip of the mode only while it is not the usual, so this Thread is in Plan, and the menu is
    // the one of that chip (the model's chip opens the same kind of menu: `model_menu.rs` holds how that one is placed).
    // Mended again for `build115` t1: a menu is as tall as its plan says and no longer 360 whatever it holds, so the three plain modes of
    // `claude_settings` (a menu of 104 points) have room over their chip in a pane of 520 and the field stays (`new_room_menu` holds that);
    // the mode here has ten values, a menu of about 355, which has none. (Mended to the new fact: the rows of a menu are lower now, so eight values come to about 290, which has room over
    // the chip in a pane of 520; and a menu that is no more than `MENU_CLAMP_SLACK` too tall for the room over its chip is held to that room and scrolls, so the field comes down only in a
    // pane whose room is that much short of the menu: 460 points here, as in `new_room_menu`.)
    // Mended for the chip of the access: Claude's chip opens its three levels, a short menu that has room over it in a pane of 520, so this Thread is an agent that has no levels
    // (Cursor Agent), whose chip opens the ten values of its own list.
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![Event::Hello { who: "Cursor Agent".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }, super::new_room_menu::claude_with_modes(10)]);
    // A pane of 460: the room over the chip of a mode is about 210, which is more than the clamp's slack short of a menu of 355.
    cx.update_window(handle, |_, window, cx| {
        let before = drawn(window, cx, 900.0, 460.0);
        assert!(before.contains_key("chat-state-room"), "the room is in the middle with no menu open: {:?}", names_of(&before));
        click_named(window, cx, "chat-setting-mode");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).placing.menu, "the menu is open and the Thread knows it");
        // At the foot where the glide of the field is over (`settled`), not in the frame of the change, as it was until 2026-10-23.
        let open = settled(window, cx, 900.0, 460.0);
        assert!(!open.contains_key("chat-state-room"), "the field is at the foot while the menu is open: {:?}", names_of(&open));
        assert!(bottom(at(&open, "chat-field")) > 460.0 - 40.0 - 40.0, "and it stands at the foot of the pane, not in the middle");
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(!view.read(cx).placing.menu, "the menu is shut");
        let gone = drawn(window, cx, 900.0, 460.0);
        assert!(gone.contains_key("chat-state-room"), "the room is back when the menu is shut: {:?}", names_of(&gone));
        // A tall pane has room over the card for any menu: it opens where the field is.
        let tall = drawn(window, cx, 900.0, 840.0);
        let field = at(&tall, "chat-field");
        click_named(window, cx, "chat-setting-mode");
        let _ = field;
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).placing.menu);
        let open = drawn(window, cx, 900.0, 840.0);
        assert!(open.contains_key("chat-state-room"), "the field stays in the middle of a tall pane: {:?}", names_of(&open));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chip_of_the_footer_is_where_the_menu_rule_says_it_is(cx: &mut TestAppContext) {
    // The rule for a menu says how far under the card's top the chips are and how far over a chip a menu ends; a menu that is drawn says the
    // same, for the two that the footer has: the model and the mode (a mode that is the usual has no chip since `build16_form_calm`: this Thread is
    // in Plan).
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", vec![claude_settings("plan")]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 840.0);
        let (field, chip) = (at(&boxes, "chat-field"), at(&boxes, "chat-setting-mode"));
        // Mended to the new fact (the owner's A1395: the line under the card is gone): the chip is a control of the card's row and stands in the card, `field::model_under_in` under its top, as
        // the rule says (a menu clears the CARD, and `model_menu_gap` holds it from the chip by that distance).
        let under = field::model_under_in(view.read(cx).row.shape, field.3);
        assert!((chip.1 - field.1 - under).abs() <= 1.0, "the chip is {} under the card's top, the rule says so: {field:?} {chip:?}", chip.1 - field.1);
        click_named(window, cx, "chat-setting-mode");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let open = drawn(window, cx, 900.0, 840.0);
        let (card, last) = (at(&open, "chat-field"), at(&open, "chat-setting-mode-plan"));
        let over = card.1 - bottom(last);
        assert!((0.0..=super::super::newroom::MENU_OVER_CHIP + 6.0).contains(&over), "the menu ends {over} over the card that its chip stands in: {card:?} {last:?}");
    })
    .unwrap();
}

// This was `the_first_message_moves_the_field_to_the_foot_in_that_one_frame_...` until 2026-10-23: the field went to the foot in the frame
// after the message. It glides there now (`newroom::slide`, held by `new_room_glide`): in that frame the Thread is laid out as it stays and the
// field is drawn where it stood, and it is at the foot where the time of the glide is gone. The rest of the pin is as it was.
#[gpui_kit::test]
fn the_first_message_lays_the_thread_out_in_that_one_frame_and_the_field_glides_down_and_leaves_the_thread_as_it_would_have_been(cx: &mut TestAppContext) {
    for (width, height) in [(900.0f32, 600.0f32), (1320.0, 836.0)] {
        // The Thread that was empty, and gets its first message...
        let (stood, arrived, grown) = {
            let (_guard, handle, terminal, view) = room_window(cx, "/w", Vec::new());
            cx.update_window(handle, |_, window, cx| {
                let before = drawn(window, cx, width, height);
                assert!(before.contains_key("chat-state-room"));
                terminal.update(cx, |terminal, cx| terminal.hears(&first_message(), cx));
                view.update(cx, |view, cx| view.sync(cx));
                // ...one frame after it, nothing is in the middle: no row, and the field is on its way to the foot.
                crate::probe::forget();
                window.render_frame(cx);
                let one = boxes_drawn();
                assert!(!one.contains_key("chat-state-room") && !one.contains_key("chat-new-folder"), "{width}x{height}: {:?}", names_of(&one));
                // The message comes in with a short rise of its own (`motion`) and the field comes down: both are over when the clock has gone
                // past them.
                crate::widgets::advance_clock(std::time::Duration::from_millis(600));
                let settled = drawn(window, cx, width, height);
                (before.get("chat-field").copied(), one, settled)
            })
            .unwrap()
        };
        // ...is the Thread that began with it.
        let (_guard, handle, _terminal, _view) = room_window(cx, "/w", first_message());
        let born = cx
            .update_window(handle, |_, window, cx| {
                crate::widgets::advance_clock(std::time::Duration::from_millis(600));
                drawn(window, cx, width, height)
            })
            .unwrap();
        for name in ["chat-field", "chat-transcript", "msg-box-0", "chat-send", "chat-stop"] {
            let (a, b, c) = (arrived.get(name), grown.get(name), born.get(name));
            let near = |x: Option<&(f32, f32, f32, f32)>, y: Option<&(f32, f32, f32, f32)>| match (x, y) {
                (Some(x), Some(y)) => (x.0 - y.0).abs() <= 1.0 && (x.1 - y.1).abs() <= 1.0 && (x.2 - y.2).abs() <= 1.0 && (x.3 - y.3).abs() <= 1.0,
                (None, None) => true,
                _ => false,
            };
            assert!(near(b, c), "{width}x{height}: {name} settles at {b:?} and the Thread that began with the message has it at {c:?}");
            // The frame after the message draws the field where it stood, and is then on its way to where the Thread that began with the
            // message has it (the glide starts at the instant of that frame, so it has not moved a point).
            if name == "chat-field" {
                assert!(near(a, stood.as_ref()), "{width}x{height}: the field is where it stood in the frame after the message: {a:?} and {stood:?}");
                assert!(!near(a, c), "{width}x{height}: and that is not the foot: {a:?} and {c:?}");
            }
        }
    }
}

#[gpui_kit::test]
fn while_the_agent_starts_the_field_is_already_in_the_middle_and_does_not_move_when_it_is_up(cx: &mut TestAppContext) {
    // `Reset` and a `Hello` that is not ready: the program has been asked for and has not said it is up.
    let starting = vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None }];
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, _view) = slash_window(cx, starting);
    cx.update_window(handle, |_, window, cx| {
        // Mended by build81 b3 and again by build240 (his A709): the line of the start comes `START_AFTER` after the start began (two seconds then, six since fix478, his A998d; `live_line::START_AFTER`):
        // the first frame has the field and no line, and the field stands where it will stand when the line has come and when the agent is up.
        let first = drawn(window, cx, 900.0, 700.0);
        assert!(!first.contains_key("chat-starting"), "the first frame says nothing yet: {:?}", names_of(&first));
        widgets::advance_clock(crate::chat_ui::live_line::START_AFTER);
        let waiting = drawn(window, cx, 900.0, 700.0);
        assert_eq!(at(&waiting, "chat-field"), at(&first, "chat-field"), "the field did not move for the line");
        let (room, field) = (at(&waiting, "chat-state-room"), at(&waiting, "chat-field"));
        assert!(field.1 > 700.0 / 3.0 && bottom(field) < 700.0 * 2.0 / 3.0, "the field is in the middle while the agent starts: {field:?}");
        let line = at(&waiting, "chat-starting");
        assert!(line.1 >= bottom(field) - 0.5 && bottom(line) <= bottom(room) + 60.0, "one quiet line says it under the field: {line:?} {field:?}");
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello("/w")], cx));
        let up = drawn(window, cx, 900.0, 700.0);
        assert_eq!(at(&up, "chat-field"), field, "the field did not move when the agent was up");
        assert!(!up.contains_key("chat-starting"), "the line is gone, and nothing hangs in its place: {:?}", names_of(&up));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_with_something_in_it_and_the_states_that_are_not_the_plain_room_keep_the_field_at_the_foot(cx: &mut TestAppContext) {
    // What the states draw is the states' own, and the field is at the foot, as it is in a Thread that has something in it.
    let at_the_foot = |boxes: &Boxes, height: f32, what: &str| {
        // (A Thread that began anew has the room that it always had, which is named as the new room's block is: the row is the new room's.)
        assert!(!boxes.contains_key("chat-new-folder") && !boxes.contains_key("chat-new-agent"), "{what}: no row of the new room: {:?}", names_of(boxes));
        assert!(what.contains("anew") || !boxes.contains_key("chat-state-room"), "{what}: no room of the new Thread: {:?}", names_of(boxes));
        if let Some(field) = boxes.get("chat-field") {
            assert!(height - bottom(*field) < 60.0, "{what}: the field is at the foot: {field:?}");
        }
    };
    // Something said.
    {
        let (_guard, handle, _terminal, _view) = room_window(cx, "/w", vec![Event::User { text: "hi".into(), queued: false, files: Vec::new() }, Event::Said { text: "Hello.".into(), fresh: true }]);
        cx.update_window(handle, |_, window, cx| at_the_foot(&drawn(window, cx, 900.0, 700.0), 700.0, "a Thread with a message in it")).unwrap();
    }
    // Loading a session.
    {
        let (_guard, handle, _terminal, _view) = room_window(cx, "/w", vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("sess-9".into()) }]);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn(window, cx, 900.0, 700.0);
            at_the_foot(&boxes, 700.0, "loading a session");
            assert!(boxes.keys().any(|name| name.starts_with("chat-state-")), "the wait for the session is drawn by the states: {:?}", names_of(&boxes));
        })
        .unwrap();
    }
    // A Thread that began anew keeps the room it always had, and its line.
    {
        let (_guard, handle, terminal, _view) = room_window(cx, "/w", Vec::new());
        terminal.update(cx, |terminal, _| terminal.begins_anew());
        cx.update_window(handle, |_, window, cx| {
            // The window drew once before the Thread was told that it began anew, so the field came down from the middle by a glide and is at
            // the foot where the time of it is gone (`settled`; it was at the foot in the first frame here until 2026-10-23).
            let boxes = settled(window, cx, 900.0, 700.0);
            at_the_foot(&boxes, 700.0, "a Thread that began anew");
            assert!(boxes.contains_key("chat-state-anew") && boxes.contains_key("chat-state-room"), "its own room and its line: {:?}", names_of(&boxes));
        })
        .unwrap();
    }
    // A Thread that ended.
    {
        let (_guard, handle, _terminal, _view) = room_window(cx, "/w", vec![Event::Over]);
        cx.update_window(handle, |_, window, cx| at_the_foot(&drawn(window, cx, 900.0, 700.0), 700.0, "a Thread that ended")).unwrap();
    }
}

#[gpui_kit::test]
fn the_block_stands_on_a_whole_point_in_a_pane_of_any_height(cx: &mut TestAppContext) {
    // The room over the block and the room under it are equal, so a pane with an odd room left puts the card on a half point (and the
    // edges of the card and the controls in it with it): one point under the block (`pad_for`) takes the half away, in the frames after.
    let (_guard, handle, _terminal, _view) = room_window(cx, "/w", Vec::new());
    cx.update_window(handle, |_, window, cx| {
        for height in [700.0f32, 701.0, 702.0, 703.0, 640.0, 641.0] {
            let _ = drawn(window, cx, 900.0, height);
            let (_, y, ..) = crate::probe::drawn_of("chat-field").expect("the field is drawn");
            assert_eq!(y.fract(), 0.0, "the card of the field is at {y} in a pane {height} high");
            let (_, y, w, h, ..) = crate::probe::drawn_of("chat-state-room").expect("the block is drawn");
            assert_eq!(y.fract(), 0.0, "and so is the block, at {y} in a pane {height} high");
            assert_eq!(h.fract(), 0.0, "{w} by {h}: and it is a whole number of points high");
        }
    })
    .unwrap();
}

/// The window at `height` after `text` was written in the field, drawn until the room settles (`pad_for` takes a frame or two to).
fn written_in(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) -> Boxes {
    view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(text, window, cx)));
    for _ in 0..4 {
        window.render_frame(cx);
    }
    // The card goes between the one row and the stacked card over a glide (`field_row`), and the room round the middle follows it: the clock goes past it.
    super::field_glide::settle(window, cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

#[gpui_kit::test]
fn the_field_grows_round_the_middle_so_the_row_rises_and_the_foot_of_the_card_goes_down_by_half_of_it_each(cx: &mut TestAppContext) {
    // The block is as much over the middle as under it: a card that grows by some points takes half of them from the room over it (the row
    // rises) and half from the room under it (the foot of the card goes down; the starters that hung from it are gone, fix394).
    let (_guard, handle, _terminal, view) = room_window(cx, "/w", Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(900.0), px(860.0)));
        window.bounds_changed(cx);
        let rest = written_in(&view, "", window, cx);
        let centre = |boxes: &Boxes| {
            let room = at(boxes, "chat-state-room");
            room.1 + room.3 / 2.0
        };
        // The card is the one row of 40 at rest and the stacked card from two lines: it grows by what the rows make it, less the 40 it was. Mended to the new fact (the most rows are seventeen in a
        // pane of this height, `field::most_rows`; they were ten): ten rows are ten now, the last that was held to the cap, and the cap itself is read in `zone_s13_numbers`.
        for (rows, shown) in [(5usize, 5usize), (10, 10)] {
            let now = written_in(&view, &super::composer_and_bar::written(rows), window, cx);
            let (before, after) = (at(&rest, "chat-field"), at(&now, "chat-field"));
            let grown_by = field::height(shown, 1, field::LINE) - field::ONE_ROW;
            assert!((after.3 - before.3 - grown_by).abs() <= 1.0, "{rows} rows: the card grew from {} to {}, by {grown_by}", before.3, after.3);
            let half = grown_by / 2.0;
            let row = |boxes: &Boxes| at(boxes, "chat-new-folder").1;
            assert!((row(&rest) - row(&now) - half).abs() <= 1.5, "{rows} rows: the row rose from {} to {}, by half of {grown_by}", row(&rest), row(&now));
            assert!((bottom(after) - bottom(before) - half).abs() <= 1.5, "{rows} rows: the foot of the card went down from {} to {}", bottom(before), bottom(after));
            assert!((centre(&now) - centre(&rest)).abs() <= 1.5, "{rows} rows: the block stays where it is centred: {} then {}", centre(&rest), centre(&now));
            // And nothing runs into anything: the row is over the card.
            assert!(bottom(at(&now, "chat-new-folder")) <= after.1 + 0.5, "{rows} rows: {:?}", names_of(&now));
        }
        // Back to nothing written, it is where it was.
        let back = written_in(&view, "", window, cx);
        assert!((at(&back, "chat-field").1 - at(&rest, "chat-field").1).abs() <= 1.0, "an empty field is where it was");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_attached_file_grows_the_card_round_the_middle_and_stays_inside_it(cx: &mut TestAppContext) {
    // A file that goes along with the message is a card inside the field's own card (the solid ones; the dashed chips of suggestions are over it).
    let folder = a_folder("attached", "proj", None);
    std::fs::write(std::path::Path::new(&folder).join("notes.txt"), "one\ntwo\n").unwrap();
    let (_guard, handle, _terminal, view) = room_window(cx, &folder, Vec::new());
    let rest = cx
        .update_window(handle, |_, window, cx| {
            let rest = drawn(window, cx, 900.0, 800.0);
            view.update(cx, |view, cx| view.attach(&[std::path::Path::new(&folder).join("notes.txt")], cx));
            rest
        })
        .unwrap();
    cx.update_window(handle, |_, window, cx| {
        // A file makes the card the stacked one, which it goes to over a glide: read at its end.
        let now = settled(window, cx, 900.0, 800.0);
        let (before, card, file) = (at(&rest, "chat-field"), at(&now, "chat-field"), at(&now, "chat-file-0"));
        assert!(card.3 > before.3 + 20.0, "the card grew for the file: {} then {}", before.3, card.3);
        assert!(file.0 >= card.0 && file.1 >= card.1 && file.0 + file.2 <= card.0 + card.2 + 0.5 && bottom(file) <= bottom(card), "the file is inside the card: {file:?} in {card:?}");
        let (old_room, room) = (at(&rest, "chat-state-room"), at(&now, "chat-state-room"));
        assert!(((old_room.1 + old_room.3 / 2.0) - (room.1 + room.3 / 2.0)).abs() <= 1.5, "and the block stays centred: {old_room:?} then {room:?}");
        assert!(bottom(at(&now, "chat-new-folder")) <= card.1 + 0.5, "the row is over the card: {:?}", names_of(&now));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_suggested_file_stands_between_the_row_and_the_card_and_covers_neither_and_is_a_hit_tall(cx: &mut TestAppContext) {
    // What r52 put over the field: dashed chips that suggest a file; since build125 they are the card of the chip `Files 1` of the row over the field,
    // and the chip is what stands between the row of the room and the card. (A Thread with nothing in it has no suggestion of its own, as the
    // suggestions come from what the Thread did; a test puts one there.)
    let folder = a_folder("suggested", "proj", None);
    std::fs::create_dir_all(std::path::Path::new(&folder).join("src")).unwrap();
    std::fs::write(std::path::Path::new(&folder).join("src/lib.rs"), "fn main() {}\n").unwrap();
    let (_guard, handle, _terminal, view) = room_window(cx, &folder, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let rest = drawn(window, cx, 900.0, 800.0);
        view.update(cx, |view, cx| view.set_suggested_files(vec!["src/lib.rs".to_string()], cx));
        let now = drawn(window, cx, 900.0, 800.0);
        let (row, chip, card) = (at(&now, "chat-new-folder"), at(&now, "chat-foot-chip-files"), at(&now, "chat-field"));
        // Pinned to the new fact (fix206): the chip stands ON the card's top edge, half over it, in a line that takes no room, so the row of the room keeps
        // its 8 points clear of the line (`room_row`) and the chip is under the row, with the card as far under its middle as the line's half height.
        assert!(bottom(row) + S2 <= chip.1 + 0.5, "the chip is under the row, 8 points clear of it: {row:?} {chip:?}");
        // Mended to the newest fact (build326, his A948e of 2026-11-17): the chip is in the strip that stands ON the card's top edge, in the middle of it.
        assert!((chip.1 + chip.3 / 2.0 - super::files_strip_docked::strip_middle(card)).abs() <= 1.0, "and in the strip on the card's top edge: {chip:?} {card:?}");
        assert!(chip.3 >= crate::controls::HIT - 0.5, "a hit tall: {chip:?}");
        let (old_room, room) = (at(&rest, "chat-state-room"), at(&now, "chat-state-room"));
        assert!(((old_room.1 + old_room.3 / 2.0) - (room.1 + room.3 / 2.0)).abs() <= 1.5, "the block stays centred with the chip in it: {old_room:?} then {room:?}");
    })
    .unwrap();
}
