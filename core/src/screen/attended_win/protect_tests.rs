//! Windows that are never driven: refused when they are first named, ended when a lease's window turns into one, and nothing of them is told.

use super::backend::{Process, Rect, TreeError};
use super::fake_tests::{Fake, LEASE, OWN, OWN_PID, Rig, THREAD, WINDOW, by_ref, code, is_ok, kind, notes_tree, pause_of, preview_of, resume_of, window_facts, window_token, work};
use super::identity::Identity;
use super::revoke::State;
use serde_json::json;

type Make = fn(&mut Fake);

/// What makes the window of the fixture (its program is number 2000) one that is never a target, and what is said of it. All of these can be so of a window at any time.
fn never() -> [(&'static str, Make); 15] {
    [
        ("elevated", |fake| fake.program_mut(2000).elevated = true),
        ("protected", |fake| fake.program_mut(2000).protected = true),
        ("other_user", |fake| fake.program_mut(2000).same_user = false),
        ("other_user", |fake| fake.program_mut(2000).same_session = false),
        ("system_surface", |fake| fake.program_mut(2000).image = "consent.exe".into()),
        ("system_surface", |fake| fake.program_mut(2000).image = "C:\\Windows\\System32\\LogonUI.EXE".into()),
        ("capture_blocked", |fake| fake.window_mut(WINDOW).capture_blocked = true),
        ("own_window", |fake| fake.program_mut(2000).image = "Cursio.EXE".into()),
        ("own_window", |fake| fake.program_mut(2000).image = "c:/apps/cursio/cursio.exe".into()),
        ("inaccessible", |fake| {
            fake.programs.insert(2000, Process::Denied);
        }),
        ("inaccessible", |fake| fake.program_mut(2000).image = String::new()),
        ("inaccessible", |fake| fake.program_mut(2000).image = " \t ".into()),
        ("process_gone", |fake| {
            fake.programs.remove(&2000);
        }),
        ("window_gone", |fake| fake.windows.retain(|window| window.hwnd != WINDOW)),
        ("process_replaced", |fake| fake.program_mut(2000).started += 1),
    ]
}

fn state_of(rig: &Rig) -> Option<State> {
    rig.adapter.bindings.get(LEASE).map(|binding| binding.state)
}

#[test]
fn a_window_that_is_never_a_target_is_refused_at_the_first_look_and_nothing_is_told_of_it() {
    let mut cases = never().to_vec();
    // By the class of the window, whatever program hosts it, and whatever case the class is in.
    cases.push(("system_surface", |fake| fake.window_mut(WINDOW).class = "Credential Dialog Xaml Host".into()));
    cases.push(("system_surface", |fake| fake.window_mut(WINDOW).class = "credential dialog xaml host".into()));
    cases.push(("system_surface", |fake| fake.window_mut(WINDOW).class = "$$$Secure UAP Dummy Window Class For Interaction".into()));
    for (expected, make) in cases {
        let mut rig = Rig::new();
        make(rig.fake());
        let answer = rig.call(&preview_of(LEASE));
        assert_eq!(code(&answer), expected, "{answer}");
        assert!(rig.adapter.bindings.is_empty(), "{expected}: no lease is made for it");
        assert_eq!(rig.fake().reads, 0, "{expected}: nothing inside it is read");
        let said = answer.to_string();
        for private in ["Notes", "notes.exe", "consent", "LogonUI", "Credential", "Secure UAP", "Cursio.EXE", "cursio/", &window_token()] {
            assert!(!said.contains(private), "{expected}: {private} is told: {said}");
        }
    }

    // Cursio's own program, by its number and not by what its file is called.
    let mut rig = Rig::new();
    rig.fake().windows.push(window_facts(OWN, OWN_PID, 50, "Class", "Approve this action", Rect::new(300, 300, 400, 300)));
    rig.fake().program_mut(OWN_PID).image = "renamed.exe".into();
    let own = Identity { hwnd: OWN, pid: OWN_PID, started: 100, thread: 50 }.token();
    let answer = rig.call(&json!({ "v": 1, "op": "preview", "thread": THREAD, "lease": LEASE, "window": own, "scope": "window" }));
    assert_eq!(code(&answer), "own_window", "{answer}");
    assert_eq!(answer["reason"], json!(crate::screen::OWN_WINDOW_REFUSAL));
    assert!(!answer.to_string().contains("Approve this action") && !answer.to_string().contains("renamed"));
    assert!(rig.adapter.bindings.is_empty() && rig.fake().reads == 0);
}

#[test]
fn a_lease_ends_when_its_window_turns_into_one_that_is_never_a_target() {
    for (expected, make) in never() {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")), "{expected}");
        make(rig.fake());
        let answer = rig.act(&generation, &frame, 2, "invoke");
        assert_eq!(code(&answer), expected, "{answer}");
        assert_eq!(answer["evidence"]["lease"], json!("revoked"), "{expected}");
        assert!(rig.fake().done.is_empty(), "{expected}: nothing was called");
        assert_eq!(rig.fake().lit, None, "{expected}: nothing stays framed");
        assert_eq!(state_of(&rig), Some(State::Revoked(expected)));

        // It does not come back when the window does: a lease that ended is a lease that ended.
        *rig.fake() = Fake::new();
        let again = [
            rig.show(&generation, &frame, 2, "invoke"),
            rig.act(&generation, &frame, 2, "invoke"),
            rig.call(&preview_of(LEASE)),
            rig.call(&resume_of(&generation)),
        ];
        for answer in again {
            assert_eq!(code(&answer), "revoked", "{expected}: {answer}");
            assert_eq!(answer["evidence"]["since"], json!(expected));
        }
        assert!(rig.fake().done.is_empty() && rig.fake().reads == 0, "{expected}");
    }

    // A window whose class is not the class that was approved is another window, before it is anything else.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    rig.fake().window_mut(WINDOW).class = "Credential Dialog Xaml Host".into();
    assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "window_reused");
}

#[test]
fn the_check_is_made_for_every_operation_that_looks_or_acts() {
    // Looking again.
    let mut rig = Rig::new();
    rig.open();
    rig.fake().program_mut(2000).elevated = true;
    assert_eq!(code(&rig.call(&preview_of(LEASE))), "elevated");
    assert_eq!(rig.fake().reads, 1, "the window that is elevated was not read again");

    // Showing.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    rig.fake().program_mut(2000).protected = true;
    assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "protected");
    assert_eq!(rig.fake().lit, None);

    // Replaying.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.fake().window_mut(WINDOW).capture_blocked = true;
    assert_eq!(code(&rig.call(&work("replay", &generation, &frame, by_ref(2), kind("invoke")))), "capture_blocked");
    assert!(rig.fake().done.is_empty());

    // Taking the work back after a pause: a window that cannot be worked in is not worked in, and the lease is over.
    let mut rig = Rig::new();
    let (generation, _) = rig.open();
    assert!(is_ok(&rig.call(&pause_of(LEASE))));
    rig.fake().program_mut(2000).same_user = false;
    assert_eq!(code(&rig.call(&resume_of(&generation))), "other_user");
    assert_eq!(state_of(&rig), Some(State::Revoked("other_user")));
}

#[test]
fn an_unresponsive_or_protected_tree_needs_a_fresh_look_after_resume() {
    for (error, cause) in [(TreeError::Timeout, "window_timeout"), (TreeError::Password, "password")] {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        rig.fake().trees.insert(WINDOW, Err(error));
        let answer = rig.show(&generation, &frame, 2, "invoke");
        assert_eq!(code(&answer), cause);
        assert_eq!(state_of(&rig), Some(State::Paused(cause)));
        rig.fake().trees.insert(WINDOW, Ok(notes_tree()));
        assert!(is_ok(&rig.call(&resume_of(&generation))));
        assert!(!is_ok(&rig.act(&generation, &frame, 2, "invoke")));
        assert!(rig.fake().done.is_empty());
    }
}

#[test]
fn a_tree_that_windows_will_not_give_ends_the_lease_and_one_that_failed_does_not() {
    // At the first look nothing is made.
    for error in [TreeError::Denied, TreeError::Gone, TreeError::Failed("no".into())] {
        let mut rig = Rig::new();
        rig.fake().trees.insert(WINDOW, Err(error));
        assert!(!is_ok(&rig.call(&preview_of(LEASE))));
        assert!(rig.adapter.bindings.is_empty());
    }

    // Later, a window that cannot be read, or has gone, is over.
    for (expected, error) in [("inaccessible", TreeError::Denied), ("window_gone", TreeError::Gone)] {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        rig.fake().trees.insert(WINDOW, Err(error));
        let answer = rig.show(&generation, &frame, 2, "invoke");
        assert_eq!(code(&answer), expected, "{answer}");
        assert_eq!(state_of(&rig), Some(State::Revoked(expected)));
    }

    // A read that failed is only that request, and what it says of itself is made safe.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    let why = format!("{}\u{7}\n{}", "boom ".repeat(2000), "\u{202E}tail");
    rig.fake().trees.insert(WINDOW, Err(TreeError::Failed(why)));
    let answer = rig.show(&generation, &frame, 2, "invoke");
    assert_eq!(code(&answer), "tree_failed", "{answer}");
    let reason = answer["reason"].as_str().unwrap_or("");
    assert!(!reason.chars().any(|c| c.is_control() || c == '\u{202E}'), "{reason:?}");
    assert!(reason.chars().count() <= 300, "{}", reason.chars().count());
    assert_eq!(state_of(&rig), Some(State::Active));
    rig.fake().trees.insert(WINDOW, Ok(notes_tree()));
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")), "the same lease works when the window can be read again");
}

#[test]
fn what_a_window_is_called_does_not_decide_whether_it_is_driven() {
    // A program that is not the system's, with a title that looks like a prompt of the system, is that program: its title is its own word.
    let mut rig = Rig::new();
    rig.fake().window_mut(WINDOW).title = "User Account Control".into();
    assert!(is_ok(&rig.call(&preview_of(LEASE))));

    // And a prompt of the system is not made an ordinary window by a title that says so.
    let mut rig = Rig::new();
    rig.fake().program_mut(2000).image = "consent.exe".into();
    rig.fake().window_mut(WINDOW).title = "Notes".into();
    assert_eq!(code(&rig.call(&preview_of(LEASE))), "system_surface");
}
