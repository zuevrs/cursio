//! The window is where the person is, before anything is shown or done in it: the screen is theirs, the window is shown and in front, nothing of its own program blocks it,
//! nothing lies over what is framed, and all of that is looked at again at the last moment before the call.

use super::backend::Rect;
use super::fake_tests::{Fake, LEASE, OTHER, Rig, SAVE_AT, WINDOW, code, is_ok, preview_of, resume_of};
use super::revoke::State;
use serde_json::json;

type Change = fn(&mut Fake);

/// Puts the other window over a place, in front of the first in the order of the windows, without giving it the keyboard.
fn cover(fake: &mut Fake, over: Rect) {
    fake.window_mut(OTHER).rect = over;
    fake.windows.sort_by_key(|window| window.hwnd != OTHER);
}

/// What takes the window off the person's screen.
fn unseen() -> [(&'static str, Change); 4] {
    [
        ("minimized", |fake| fake.window_mut(WINDOW).minimized = true),
        ("hidden", |fake| fake.window_mut(WINDOW).visible = false),
        ("cloaked", |fake| fake.window_mut(WINDOW).cloaked = true),
        ("locked", |fake| fake.calm = false),
    ]
}

/// What leaves the window on the screen and takes the keyboard, or the sight of the element, from it.
fn not_in_front() -> [(&'static str, Change); 6] {
    [
        ("not_foreground", |fake| fake.front = Some(OTHER)),
        ("not_foreground", |fake| fake.front = None),
        ("blocked", |fake| fake.window_mut(WINDOW).enabled = false),
        ("covered", |fake| cover(fake, SAVE_AT)),
        // Over a corner of the element and not over its middle: what the person approves is still partly hidden.
        ("covered", |fake| cover(fake, Rect::new(130, 140, 20, 20))),
        // Over the whole window, a window that is also in front of it in the order and has not the keyboard.
        ("covered", |fake| cover(fake, Rect::new(0, 0, 1920, 1080))),
    ]
}

fn state_of(rig: &Rig) -> Option<State> {
    rig.adapter.bindings.get(LEASE).map(|binding| binding.state)
}

#[test]
fn an_element_is_not_shown_when_the_window_is_not_where_the_person_is() {
    for (expected, change) in unseen().into_iter().chain(not_in_front()) {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        change(rig.fake());
        let answer = rig.show(&generation, &frame, 2, "invoke");
        assert_eq!(code(&answer), expected, "{answer}");
        assert_eq!(answer["evidence"]["lease"], json!("paused"), "{expected} pauses the lease");
        assert_eq!(rig.fake().lit, None, "{expected}");
        assert_eq!(state_of(&rig), Some(State::Paused(expected)));

        // A pause is a pause until the work is handed back, whatever the window does next.
        *rig.fake() = Fake::new();
        assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "paused", "{expected}");
        assert_eq!(code(&rig.call(&preview_of(LEASE))), "paused", "{expected}");
        assert!(rig.fake().done.is_empty(), "{expected}");
    }
}

#[test]
fn what_was_approved_is_not_done_when_the_window_has_left_the_person() {
    for (expected, change) in unseen().into_iter().chain(not_in_front()) {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")), "{expected}");
        assert_eq!(rig.fake().lit, Some(SAVE_AT));
        change(rig.fake());
        let answer = rig.act(&generation, &frame, 2, "invoke");
        assert_eq!(code(&answer), expected, "{answer}");
        assert!(rig.fake().done.is_empty(), "{expected}: nothing was called");
        assert_eq!(rig.fake().lit, None, "{expected}: nothing stays framed");
        assert_eq!(state_of(&rig), Some(State::Paused(expected)));

        // The approval went with the screen that it was given for: the person hands the work back, the agent looks again, and what is shown is shown again.
        *rig.fake() = Fake::new();
        let resumed = rig.call(&resume_of(&generation));
        assert!(is_ok(&resumed), "{expected}: {resumed}");
        let next = resumed["evidence"]["generation"].as_str().unwrap_or("").to_string();
        let (_, frame) = Rig::tokens(&rig.call(&preview_of(LEASE)));
        assert_eq!(code(&rig.act(&next, &frame, 2, "invoke")), "not_shown", "{expected}");
        assert!(rig.fake().done.is_empty(), "{expected}");
    }
}

#[test]
fn a_window_is_looked_at_when_it_is_on_the_screen_even_if_it_is_not_in_front() {
    for (expected, change) in unseen() {
        let mut rig = Rig::new();
        rig.open();
        change(rig.fake());
        let answer = rig.call(&preview_of(LEASE));
        assert_eq!(code(&answer), expected, "{answer}");
        assert_eq!(state_of(&rig), Some(State::Paused(expected)));
    }
    for (expected, change) in not_in_front() {
        let mut rig = Rig::new();
        rig.open();
        change(rig.fake());
        let answer = rig.call(&preview_of(LEASE));
        assert!(is_ok(&answer), "{expected}: reading a tree needs a window that is shown, not one that is in front: {answer}");
        assert_eq!(state_of(&rig), Some(State::Active), "{expected}");
    }
}

#[test]
fn the_last_look_is_after_the_tree_is_read_and_before_the_call() {
    type Flip = fn(&mut Fake, usize);
    // `open` reads once, `show` reads once, and `act` reads a third time: the world changes right after that read.
    let flips: [(&str, Flip); 5] = [
        ("not_foreground", |fake, n| {
            if n == 3 {
                fake.front = Some(OTHER);
            }
        }),
        ("minimized", |fake, n| {
            if n == 3 {
                fake.window_mut(WINDOW).minimized = true;
            }
        }),
        ("locked", |fake, n| {
            if n == 3 {
                fake.calm = false;
            }
        }),
        ("covered", |fake, n| {
            if n == 3 {
                cover(fake, SAVE_AT);
            }
        }),
        ("stale_frame", |fake, n| {
            if n == 3 {
                fake.window_mut(WINDOW).rect.x += 1;
            }
        }),
    ];
    for (expected, flip) in flips {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
        rig.fake().on_read = Some(Box::new(flip));
        let answer = rig.act(&generation, &frame, 2, "invoke");
        assert_eq!(code(&answer), expected, "{answer}");
        assert!(rig.fake().done.is_empty(), "{expected}: the window changed after it was last looked at, and before the call");
        assert_eq!(rig.fake().lit, None, "{expected}");
    }
}

#[test]
fn a_window_that_moved_is_not_the_screen_that_was_shown() {
    // The window moved by one pixel after the tree was told: every place in the tree is another place now.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    rig.fake().window_mut(WINDOW).rect.y += 1;
    let answer = rig.show(&generation, &frame, 2, "invoke");
    assert_eq!(code(&answer), "stale_frame", "{answer}");
    assert_eq!(state_of(&rig), Some(State::Active), "nothing is wrong with the window, so the lease is not paused");
    assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "stale_frame", "the tree is not picked from again");
    let (generation, frame) = Rig::tokens(&rig.call(&preview_of(LEASE)));
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert_eq!(rig.fake().lit, Some(Rect::new(SAVE_AT.x, SAVE_AT.y, SAVE_AT.w, SAVE_AT.h)));
}

#[test]
fn an_element_is_framed_only_if_most_of_it_is_in_its_window() {
    // Five eighths of it is in the frame of the window: what is framed is that part.
    let mut rig = Rig::new();
    rig.fake().element_mut(2).rect = Some(Rect::new(850, 140, 80, 30));
    let (generation, frame) = rig.open();
    let shown = rig.show(&generation, &frame, 2, "invoke");
    assert!(is_ok(&shown), "{shown}");
    assert_eq!(rig.fake().lit, Some(Rect::new(850, 140, 50, 30)));

    // Three eighths of it: not seen.
    rig.fake().element_mut(2).rect = Some(Rect::new(870, 140, 80, 30));
    let answer = rig.show(&generation, &frame, 2, "invoke");
    assert_eq!(code(&answer), "offscreen_element", "{answer}");
    assert_eq!(rig.fake().lit, Some(Rect::new(850, 140, 50, 30)), "a refused show leaves what was shown as it was");
    assert_eq!(state_of(&rig), Some(State::Active), "an element that is out of sight is not a fault of the window");

    // Wholly outside the frame.
    rig.fake().element_mut(2).rect = Some(Rect::new(2000, 140, 80, 30));
    assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "offscreen_element");
}
