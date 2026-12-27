//! What the screen holds for a share that goes on (`screen_strip.rs`): when there is a strip and when it grows, which display the marks go over and where a thing is on it, where the
//! strip is first put and how it grows, and what its head says. Pure: no window, and no number of a look is pinned, only what has to hold whatever the sizes are.

use crate::chat_ui::screen_strip::{display_of, first_frame, head_words, in_sight, local, plan, with_height};
use crate::screen::attended_ui as share;
use crate::summon::Frame;

fn live(scope: share::Scope, reach: share::Reach) -> share::Live {
    share::Live { agent: "Codex".into(), scope, reach, frame: None, paused: None, listening: false, marking: None, asking: None, handed: false, turned: None, covered: false }
}

fn window() -> share::Scope {
    share::Scope::Window { id: 102, app: "Notes".into(), title: "Shopping list".into() }
}

fn display() -> share::Scope {
    share::Scope::Display { id: 1, name: "Studio Display".into() }
}

fn mark(rect: share::Rect) -> share::Highlight {
    share::Highlight { rect, label: "Save".into(), says: "here".into(), doing: false }
}

fn ask(rect: share::Rect) -> share::Ask {
    share::Ask {
        id: 7,
        kind: share::AskKind::Target,
        target: share::Target { selector: "save".into(), label: "Save".into(), action: "click".into(), rect },
    }
}

#[test]
fn only_a_share_that_goes_on_has_a_strip() {
    for step in [share::Step::Idle, share::Step::Ended(share::Ended { why: share::EndWhy::Person, scope: None, agent: String::new() })] {
        assert_eq!(plan(&step), None, "{step:?}");
    }
    let going = share::Step::Live(live(window(), share::Reach::Look));
    assert_eq!(plan(&going), Some(crate::chat_ui::screen_strip::Plan { asking: false, pointed: None }));
}

#[test]
fn a_question_makes_the_strip_taller_and_its_element_is_pointed_at_before_a_mark_is() {
    let (here, there) = (share::Rect::new(10.0, 20.0, 30.0, 40.0), share::Rect::new(500.0, 600.0, 70.0, 80.0));
    let mut marked = live(window(), share::Reach::Look);
    marked.marking = Some(mark(here));
    assert_eq!(plan(&share::Step::Live(marked.clone())).map(|plan| (plan.asking, plan.pointed)), Some((false, Some(here))));
    marked.asking = Some(ask(there));
    assert_eq!(plan(&share::Step::Live(marked)).map(|plan| (plan.asking, plan.pointed)), Some((true, Some(there))), "what is asked about is what the person has to answer for");
}

#[test]
fn a_thing_is_on_the_display_that_holds_its_middle_and_is_counted_from_that_displays_corner() {
    // The main display is 1440 by 900 and another is 1920 by 1080 to its right, as the system counts them: up from the bottom of the main one.
    let (main, right) = (Frame { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 }, Frame { x: 1440.0, y: 0.0, w: 1920.0, h: 1080.0 });
    let wholes = [main, right];
    let ceiling = 900.0;
    let on_main = share::Rect::new(100.0, 50.0, 200.0, 100.0);
    let on_right = share::Rect::new(1500.0, 100.0, 200.0, 100.0);
    assert_eq!((display_of(&on_main, &wholes, ceiling), display_of(&on_right, &wholes, ceiling)), (Some(0), Some(1)));
    // Mended to the new fact: a thing that is on none is on no display (it used to be put on the first, where its ring and card would have stood over something else).
    assert_eq!(display_of(&share::Rect::new(-9000.0, -9000.0, 10.0, 10.0), &wholes, ceiling), None, "a thing that is on none is marked nowhere");
    // Counted from the corner of its own display: the same size, and as far from the corner as it is from the display's left and top.
    assert_eq!(local(&on_main, &main, ceiling), on_main);
    assert_eq!(local(&on_right, &right, ceiling).x, on_right.x - right.x);
    // A display above the main one: its top is higher than the main display's, so a thing near its top is at a small number from it.
    let above = Frame { x: 0.0, y: 900.0, w: 1920.0, h: 1080.0 };
    let high = share::Rect::new(10.0, -1000.0, 50.0, 20.0);
    assert_eq!(display_of(&high, &[main, above], ceiling), Some(1));
    let at = local(&high, &above, ceiling);
    assert!(at.y >= 0.0 && at.y + at.h <= above.h, "it lies inside the display that it was found on: {at:?}");
}

#[test]
fn the_strip_is_first_put_inside_the_free_part_of_the_screen_in_its_middle_and_under_the_top() {
    let area = Frame { x: 0.0, y: 40.0, w: 1440.0, h: 836.0 };
    let frame = first_frame(&area, 44.0);
    assert!(frame.x >= area.x && frame.x + frame.w <= area.x + area.w && frame.y >= area.y && frame.y + frame.h <= area.y + area.h, "inside: {frame:?}");
    let (left, right) = (frame.x - area.x, area.x + area.w - (frame.x + frame.w));
    assert!((left - right).abs() <= 1.0, "in the middle across: {frame:?}");
    assert!(frame.y + frame.h < area.y + area.h, "under the top edge, not against it: {frame:?}");
    // A screen narrower than the strip gets a strip that fits it.
    let narrow = first_frame(&Frame { x: 0.0, y: 0.0, w: 300.0, h: 400.0 }, 44.0);
    assert!(narrow.w <= 300.0 && narrow.x >= 0.0, "{narrow:?}");
}

#[test]
fn a_strip_that_grows_keeps_its_top_edge_wherever_the_person_put_it() {
    let put = Frame { x: 321.0, y: 512.0, w: 440.0, h: 44.0 };
    for height in [44.0, 90.0, 200.0, 33.0] {
        let grown = with_height(&put, height);
        assert_eq!((grown.x, grown.w, grown.h), (put.x, put.w, height));
        assert!((grown.y + grown.h - (put.y + put.h)).abs() < 1e-9, "the top edge is where it was at {height}: {grown:?}");
    }
}

#[test]
fn a_strip_that_a_question_opens_downwards_is_lifted_until_it_is_inside_its_display_and_is_otherwise_left_where_it_is() {
    let main = Frame { x: 0.0, y: 40.0, w: 1440.0, h: 836.0 };
    let second = Frame { x: 1440.0, y: 100.0, w: 1920.0, h: 1000.0 };
    let frees = [main, second];
    let inside = |frame: &Frame, free: &Frame| frame.x >= free.x && frame.x + frame.w <= free.x + free.w && frame.y >= free.y && frame.y + frame.h <= free.y + free.h;
    // Put low on either display, the question grows it below the bottom: it is brought back by what was missing, and not moved any other way.
    for (free, put) in [(main, Frame { x: 321.0, y: 50.0, w: 440.0, h: 44.0 }), (second, Frame { x: 1800.0, y: 110.0, w: 440.0, h: 44.0 })] {
        let grown = with_height(&put, 200.0);
        assert!(grown.y < free.y, "the question grows it below the display: {grown:?}");
        let seen = in_sight(&grown, &frees);
        assert!(inside(&seen, &free), "inside its own display: {seen:?}");
        assert_eq!((seen.x, seen.w, seen.h), (grown.x, grown.w, grown.h), "only lifted: {seen:?}");
        assert!((seen.y - free.y).abs() < 1e-9, "by as much as was missing: {seen:?}");
    }
    let high = Frame { x: 321.0, y: 700.0, w: 440.0, h: 44.0 };
    assert_eq!(in_sight(&with_height(&high, 200.0), &frees), with_height(&high, 200.0), "a strip that stands high keeps its place at any height");
    let low = with_height(&Frame { x: 321.0, y: 50.0, w: 440.0, h: 44.0 }, 200.0);
    assert_eq!(in_sight(&low, &[]), low, "where no display is known there is nothing to keep it in");
}

#[test]
fn the_head_says_who_sees_what_and_whether_it_stands_still() {
    let looking = live(window(), share::Reach::Look);
    let working = live(window(), share::Reach::Work);
    let whole = live(display(), share::Reach::Look);
    let mut paused = live(window(), share::Reach::Look);
    paused.paused = Some(share::PauseWhy::Typing);
    let said: Vec<String> = [&looking, &working, &whole, &paused].iter().map(|live| head_words(live)).collect();
    assert!(said.iter().all(|words| !words.trim().is_empty()), "{said:?}");
    let mut once = said.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), said.len(), "each state says its own: {said:?}");
    assert!(said[..3].iter().all(|words| words.contains("Codex")), "who is looking is always said: {said:?}");
    assert!(said[0].contains("Notes"), "and what, for a window: {}", said[0]);
    // Why it stands still is said, and is different for each cause.
    let why = |why| {
        let mut live = live(window(), share::Reach::Look);
        live.paused = Some(why);
        head_words(&live)
    };
    let causes = [share::PauseWhy::Person, share::PauseWhy::Typing, share::PauseWhy::Speaking, share::PauseWhy::Away, share::PauseWhy::Changed, share::PauseWhy::Agent];
    let mut by_cause: Vec<String> = causes.iter().map(|cause| why(*cause)).collect();
    by_cause.sort();
    by_cause.dedup();
    assert_eq!(by_cause.len(), causes.len(), "{by_cause:?}");
}

#[test]
fn a_window_whose_place_is_not_known_is_not_rung() {
    let mut asked = live(window(), share::Reach::Look);
    asked.asking = Some(ask(share::Rect::default()));
    assert_eq!(plan(&share::Step::Live(asked)).map(|plan| (plan.asking, plan.pointed)), Some((true, None)), "the strip asks, and nothing is marked on the screen");
}

#[test]
fn what_a_press_was_turned_away_for_is_said_with_the_platforms_reason_until_something_else_is_pressed() {
    let mut turned = live(window(), share::Reach::Look);
    turned.paused = Some(share::PauseWhy::Person);
    let resting = head_words(&turned);
    for (what, why) in [(share::Turned::Front("Notes would not come forward".into()), "Notes would not come forward"), (share::Turned::Resume("the window is gone".into()), "the window is gone")] {
        turned.turned = Some(what);
        let said = head_words(&turned);
        assert!(said.contains(why), "the reason is the platform's own: {said}");
        assert_ne!(said, resting, "and it is said in place of what the strip said before");
    }
    // A scope that names no app still says why.
    let mut anywhere = live(display(), share::Reach::Look);
    anywhere.turned = Some(share::Turned::Front("the screen has no app".into()));
    assert!(head_words(&anywhere).contains("the screen has no app"));
    turned.turned = None;
    assert_eq!(head_words(&turned), resting, "once something else is pressed the strip says what it said");
}
