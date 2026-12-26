//! What was approved to be seen and what was approved to be done are two things: a display is looked at and nothing more, a window is the only place that anything is
//! done, and neither lease can be used as the other.

use super::backend::{Hwnd, Monitor, Process, Rect};
use super::display;
use super::fake_tests::{Fake, LEASE, OTHER, OWN, OWN_PID, Rig, THREAD, WINDOW, code, is_ok, pause_of, preview_of, program, stop_of, window_facts, window_token};
use super::identity::Identity;
use super::revoke::State;
use serde_json::{Value, json};

/// The lease of the display, and of the window in the tests that have both.
const SCREEN: &str = "l2";

/// A change that a test makes to the world.
type Change = fn(&mut Fake);

fn look_at(lease: &str, id: u32) -> Value {
    json!({ "v": 1, "op": "preview", "thread": THREAD, "lease": lease, "window": display::token(id), "scope": "display" })
}

fn hand_back(lease: &str, id: u32, generation: &str) -> Value {
    json!({ "v": 1, "op": "resume", "thread": THREAD, "lease": lease, "window": display::token(id), "scope": "display", "generation": generation })
}

fn aimed(op: &str, lease: &str, window: &str, scope: &str) -> Value {
    json!({
        "v": 1, "op": op, "thread": THREAD, "lease": lease, "window": window, "scope": scope,
        "generation": "g1", "frame": "f1", "selector": { "ref": 2 }, "action": { "kind": "invoke" },
    })
}

fn monitor(id: u32, x: i32, y: i32, w: i32, h: i32, dpi: u32) -> Monitor {
    Monitor { id, rect: Rect::new(x, y, w, h), dpi }
}

fn state_of(rig: &Rig, lease: &str) -> Option<State> {
    rig.adapter.bindings.get(lease).map(|binding| binding.state)
}

/// A window of a program, at the back of the others.
fn add(fake: &mut Fake, hwnd: Hwnd, pid: u32, image: &str, title: &str, rect: Rect) {
    fake.windows.push(window_facts(hwnd, pid, 50, "Class", title, rect));
    fake.programs.entry(pid).or_insert_with(|| Process::Alive(program(pid, 7000, image)));
}

fn titles(answer: &Value) -> Vec<String> {
    answer["tree"]["windows"].as_array().map(|list| list.iter().map(|item| item["title"].as_str().unwrap_or("?").to_string()).collect()).unwrap_or_default()
}

fn nothing_was_touched(rig: &mut Rig) {
    let fake = rig.fake();
    assert_eq!(fake.reads, 0, "no tree was read");
    assert!(fake.lights.iter().all(Option::is_none) && fake.lit.is_none(), "nothing was framed");
    assert!(fake.done.is_empty(), "nothing was done");
}

#[test]
fn a_display_is_listed_front_to_back_and_nothing_inside_a_window_is_read() {
    let mut rig = Rig::new();
    let answer = rig.call(&look_at(LEASE, 1));
    assert!(is_ok(&answer), "{answer}");
    let mail = Identity { hwnd: OTHER, pid: 2100, started: 6000, thread: 21 }.token();
    assert_eq!(
        answer["tree"]["windows"],
        json!([
            { "window": window_token(), "app": "notes.exe", "title": "Notes", "at": [100.0, 100.0, 800.0, 600.0], "front": true },
            { "window": mail, "app": "mail.exe", "title": "Mail", "at": [700.0, 300.0, 600.0, 500.0], "front": false },
        ])
    );
    assert_eq!(answer["tree"]["display"], json!({ "size": [1920.0, 1080.0], "dpi": 96, "scale": 1.0 }));
    assert_eq!((answer["tree"]["withheld"].clone(), answer["tree"]["omitted"].clone()), (json!(0), json!(0)));
    assert_eq!(answer["evidence"], json!({ "display": "d1:1", "scope": "display", "generation": "g1" }), "a display has no frame to pick an element from");
    nothing_was_touched(&mut rig);

    // The window in front is the one that has the keyboard, and the list follows the order of the windows.
    rig.fake().raise(OTHER);
    let answer = rig.call(&look_at(LEASE, 1));
    assert_eq!(titles(&answer), ["Mail", "Notes"]);
    assert_eq!((answer["tree"]["windows"][0]["front"].clone(), answer["tree"]["windows"][1]["front"].clone()), (json!(true), json!(false)));
    nothing_was_touched(&mut rig);
}

#[test]
fn a_display_lease_looks_and_nothing_else() {
    let mut rig = Rig::new();
    assert!(is_ok(&rig.call(&look_at(LEASE, 1))));
    let token = display::token(1);
    for op in ["show", "act", "replay"] {
        let on_display = rig.call(&aimed(op, LEASE, &token, "display"));
        assert_eq!(code(&on_display), "view_only", "{op}: {on_display}");
        // The same lease for the window that is on it is not that lease.
        let on_window = rig.call(&aimed(op, LEASE, &window_token(), "window"));
        assert_eq!(code(&on_window), "scope_mismatch", "{op}: {on_window}");
        // A name of a display is not the name of a window, in either scope.
        assert_eq!(code(&rig.call(&aimed(op, LEASE, &token, "window"))), "bad_token", "{op}");
        assert_eq!(code(&rig.call(&aimed(op, LEASE, &window_token(), "display"))), "view_only", "{op}");
    }
    nothing_was_touched(&mut rig);
    assert_eq!(state_of(&rig, LEASE), Some(State::Active), "a request for what a display cannot do is not a fault of the display");

    // And the same for a window lease that is asked in the scope of a display.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    let on_display = rig.call(&aimed("act", LEASE, &token, "display"));
    assert_eq!(code(&on_display), "view_only", "{on_display}");
    assert!(rig.fake().done.is_empty());
}

#[test]
fn a_lease_keeps_the_scope_that_it_was_approved_for() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    // The lease of a window is not asked about a display, and the lease of a display is not asked about a window.
    let answer = rig.call(&look_at(LEASE, 1));
    assert_eq!(code(&answer), "scope_mismatch", "{answer}");
    assert!(answer["reason"].as_str().unwrap_or("").contains("window"), "{answer}");
    assert!(is_ok(&rig.call(&look_at(SCREEN, 1))));
    let answer = rig.call(&preview_of(SCREEN));
    assert_eq!(code(&answer), "scope_mismatch", "{answer}");
    assert!(answer["reason"].as_str().unwrap_or("").contains("display"), "{answer}");
    let resume_window = rig.call(&json!({
        "v": 1, "op": "resume", "thread": THREAD, "lease": SCREEN, "window": window_token(), "scope": "window", "generation": "g1",
    }));
    assert_eq!(code(&resume_window), "scope_mismatch", "{resume_window}");
    assert_eq!(code(&rig.call(&hand_back(LEASE, 1, "g1"))), "scope_mismatch");
    assert_eq!(rig.fake().reads, 1, "only the look at the window read a tree");

    // They go on side by side: the display is looked at while the window waits for a go-ahead, and what was shown is still shown.
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert!(is_ok(&rig.call(&look_at(SCREEN, 1))));
    assert!(rig.fake().lit.is_some(), "looking at a display does not take the frame off the window");
    assert!(is_ok(&rig.act(&generation, &frame, 2, "invoke")));
    assert_eq!(rig.fake().done.len(), 1);

    // Ending one does not end the other.
    assert!(is_ok(&rig.call(&stop_of(SCREEN))));
    assert_eq!(state_of(&rig, SCREEN), Some(State::Revoked("stopped")));
    assert_eq!(state_of(&rig, LEASE), Some(State::Active));
    assert_eq!(code(&rig.call(&look_at(SCREEN, 1))), "revoked");
}

#[test]
fn a_display_lease_is_for_one_display_and_one_thread() {
    let mut rig = Rig::new();
    rig.fake().monitors = vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(2, 1920, 0, 1920, 1080, 96)];
    assert!(is_ok(&rig.call(&look_at(LEASE, 1))));
    assert_eq!(code(&rig.call(&look_at(LEASE, 2))), "lease_other_display");
    assert_eq!(code(&rig.call(&hand_back(LEASE, 2, "g1"))), "lease_other_display");
    let other_thread = json!({ "v": 1, "op": "preview", "thread": "t2", "lease": LEASE, "window": display::token(1), "scope": "display" });
    assert_eq!(code(&rig.call(&other_thread)), "lease_other_thread");
    assert_eq!(code(&rig.call(&json!({
        "v": 1, "op": "preview", "thread": THREAD, "lease": LEASE, "window": display::token(1), "scope": "display", "generation": "g9",
    }))), "stale_generation");
    assert!(is_ok(&rig.call(&look_at(LEASE, 1))));
}

#[test]
fn a_name_is_read_in_the_spelling_of_its_scope_and_in_one_spelling() {
    for id in [0, 1, 0xff, 0x1_0000, u32::MAX] {
        assert_eq!(display::parse(&display::token(id)).ok(), Some(id), "{id}");
    }
    let bad = [
        "", "d1", "d1:", "d1:01", "d1:00", "D1:1", "d1:A", "d1:1 ", " d1:1", "d1:1:2", "d1:-1", "d1:+1", "d1:0x1", "d1:100000000", "d2:1", "w1:1", "d1:1\n", "d1:g",
        "d1:\u{661}",
    ];
    for text in bad {
        assert!(display::parse(text).is_err(), "{text:?}");
    }

    let mut rig = Rig::new();
    let wrong = [
        ("window", display::token(1)),
        ("display", window_token()),
        ("display", "d1:01".to_string()),
        ("window", "d1:1".to_string()),
    ];
    for (scope, name) in wrong {
        let request = json!({ "v": 1, "op": "preview", "thread": THREAD, "lease": LEASE, "window": name, "scope": scope });
        assert_eq!(code(&rig.call(&request)), "bad_token", "{scope} {name}");
    }
    assert!(rig.adapter.bindings.is_empty(), "a refused name makes no lease");
    nothing_was_touched(&mut rig);
}

#[test]
fn a_display_that_is_not_there_or_not_as_approved_ends_the_lease() {
    // The first look at a display that does not exist makes no lease.
    let mut rig = Rig::new();
    assert_eq!(code(&rig.call(&look_at(LEASE, 9))), "display_gone");
    assert!(rig.adapter.bindings.is_empty());
    // Nor does the first look at one whose pixels are of no known size, or at one among monitors that cannot be: a lease is made for what can be believed.
    for dpi in [0, 47, 961] {
        let mut rig = Rig::new();
        rig.fake().monitors[0].dpi = dpi;
        assert_eq!(code(&rig.call(&look_at(LEASE, 1))), "dpi_unknown", "{dpi}");
        assert!(rig.adapter.bindings.is_empty());
    }
    let mut rig = Rig::new();
    rig.fake().monitors.push(monitor(2, 10, 10, 100, 100, 96));
    assert_eq!(code(&rig.call(&look_at(LEASE, 1))), "screen_layout");
    assert!(rig.adapter.bindings.is_empty());

    let changes: [(&str, Change); 6] = [
        ("display_gone", |fake| fake.monitors.clear()),
        ("display_gone", |fake| fake.monitors[0].id = 7),
        ("display_changed", |fake| fake.monitors[0].rect.w = 1600),
        ("display_changed", |fake| fake.monitors[0].rect.x = 1),
        ("display_changed", |fake| fake.monitors[0].dpi = 144),
        ("display_changed", |fake| fake.monitors[0].rect.h = 1081),
    ];
    for (expected, change) in changes {
        let mut rig = Rig::new();
        assert!(is_ok(&rig.call(&look_at(LEASE, 1))));
        change(rig.fake());
        let answer = rig.call(&look_at(LEASE, 1));
        assert_eq!(code(&answer), expected, "{answer}");
        assert_eq!(answer["evidence"]["lease"], json!("revoked"));
        assert_eq!(state_of(&rig, LEASE), Some(State::Revoked(expected)));
        // It does not come back when the display does.
        *rig.fake() = Fake::new();
        let again = rig.call(&look_at(LEASE, 1));
        assert_eq!((code(&again), again["evidence"]["since"].clone()), ("revoked".to_string(), json!(expected)));
        assert_eq!(code(&rig.call(&hand_back(LEASE, 1, "g1"))), "revoked");
    }
}

#[test]
fn a_display_that_comes_back_is_looked_at_again_under_a_new_lease_and_the_old_lease_stays_ended() {
    let mut rig = Rig::new();
    assert!(is_ok(&rig.call(&look_at(LEASE, 1))));
    // The display is unplugged: the look that comes next ends the lease.
    rig.fake().monitors.clear();
    assert_eq!(code(&rig.call(&look_at(LEASE, 1))), "display_gone");
    // It is plugged in again as it was, and the lease that was made for it before is no more: a look under it is told so, and makes nothing.
    *rig.fake() = Fake::new();
    assert_eq!(code(&rig.call(&look_at(LEASE, 1))), "revoked");
    assert_eq!(code(&rig.call(&hand_back(LEASE, 1, "g1"))), "revoked");
    assert!(is_ok(&rig.call(&stop_of(LEASE))), "a stop of what is over is no trouble");

    // The person says yes again: a lease of another name is made, for the display that is there now, and it looks and does nothing else.
    let retry = rig.call(&look_at(SCREEN, 1));
    assert!(is_ok(&retry), "{retry}");
    assert_eq!((state_of(&rig, SCREEN), state_of(&rig, LEASE)), (Some(State::Active), Some(State::Revoked("display_gone"))));
    assert_eq!(code(&rig.call(&aimed("act", SCREEN, &display::token(1), "display"))), "view_only");
    // The new lease is held to what the display is now: when that changes it ends, and the old one is not made new by it.
    rig.fake().monitors[0].dpi = 144;
    assert_eq!(code(&rig.call(&look_at(SCREEN, 1))), "display_changed");
    assert_eq!(code(&rig.call(&look_at(LEASE, 1))), "revoked");
    nothing_was_touched(&mut rig);
}

#[test]
fn a_display_look_is_paused_when_the_screen_is_not_the_persons_and_goes_on_when_it_is_handed_back() {
    let cases: [(&str, Change, Change); 4] = [
        ("dpi_unknown", |fake| fake.monitors[0].dpi = 0, |fake| fake.monitors[0].dpi = 96),
        ("locked", |fake| fake.calm = false, |fake| fake.calm = true),
        ("dpi_unaware", |fake| fake.aware = false, |fake| fake.aware = true),
        ("screen_layout", |fake| fake.monitors.push(monitor(2, 10, 10, 100, 100, 96)), |fake| fake.monitors.truncate(1)),
    ];
    for (expected, break_it, mend_it) in cases {
        let mut rig = Rig::new();
        assert!(is_ok(&rig.call(&look_at(LEASE, 1))));
        break_it(rig.fake());
        let answer = rig.call(&look_at(LEASE, 1));
        assert_eq!(code(&answer), expected, "{answer}");
        assert_eq!(answer["evidence"]["lease"], json!("paused"));
        assert_eq!(state_of(&rig, LEASE), Some(State::Paused(expected)));
        assert_eq!(code(&rig.call(&look_at(LEASE, 1))), "paused", "{expected}");

        // Handed back while it is still wrong: it stays paused, and for the first reason.
        assert_eq!(code(&rig.call(&hand_back(LEASE, 1, "g1"))), expected);
        assert_eq!(state_of(&rig, LEASE), Some(State::Paused(expected)));
        mend_it(rig.fake());
        let resumed = rig.call(&hand_back(LEASE, 1, "g1"));
        assert!(is_ok(&resumed), "{expected}: {resumed}");
        assert_eq!(resumed["evidence"]["generation"], json!("g2"));
        assert_eq!(code(&rig.call(&hand_back(LEASE, 1, "g2"))), "not_paused");
        let stale = json!({ "v": 1, "op": "preview", "thread": THREAD, "lease": LEASE, "window": display::token(1), "scope": "display", "generation": "g1" });
        assert_eq!(code(&rig.call(&stale)), "stale_generation");
        assert!(is_ok(&rig.call(&look_at(LEASE, 1))));
    }
}

#[test]
fn windows_that_are_never_a_target_are_counted_and_not_described() {
    let mut rig = Rig::new();
    let behind = Rect::new(300, 300, 400, 300);
    add(rig.fake(), OWN, OWN_PID, "cursio.exe", "Approve this action", behind);
    add(rig.fake(), 0x501, 2200, "adminconsole.exe", "Admin Console", behind);
    add(rig.fake(), 0x502, 2300, "guard.exe", "Protected Thing", behind);
    add(rig.fake(), 0x503, 2400, "othersnotes.exe", "Other User Notes", behind);
    add(rig.fake(), 0x504, 2450, "sessionnotes.exe", "Other Session Notes", behind);
    add(rig.fake(), 0x505, 2000, "notes.exe", "Bank Statement", behind);
    add(rig.fake(), 0x506, 2500, "consent.exe", "User Account Control", behind);
    add(rig.fake(), 0x507, 9999, "ghost.exe", "Ghost Window", behind);
    add(rig.fake(), 0x508, 2600, "denied.exe", "Denied Thing", behind);
    rig.fake().program_mut(2200).elevated = true;
    rig.fake().program_mut(2300).protected = true;
    rig.fake().program_mut(2400).same_user = false;
    rig.fake().program_mut(2450).same_session = false;
    rig.fake().window_mut(0x505).capture_blocked = true;
    rig.fake().programs.remove(&9999);
    rig.fake().programs.insert(2600, Process::Denied);

    let answer = rig.call(&look_at(LEASE, 1));
    assert!(is_ok(&answer), "{answer}");
    assert_eq!(titles(&answer), ["Notes", "Mail"]);
    assert_eq!(answer["tree"]["withheld"], json!(9));
    let said = answer.to_string();
    for secret in [
        "Approve this action", "Admin Console", "adminconsole", "Protected Thing", "guard.exe", "Other User Notes", "othersnotes", "Other Session Notes", "sessionnotes",
        "Bank Statement", "User Account Control", "consent.exe", "Ghost Window", "ghost.exe", "Denied Thing", "denied.exe",
    ] {
        assert!(!said.contains(secret), "{secret} is told: {said}");
    }
    for hwnd in [OWN, 0x501, 0x502, 0x503, 0x504, 0x505, 0x506, 0x507, 0x508] {
        assert!(!said.contains(&format!("w1:{hwnd:x}:")), "the name of window {hwnd:x} is told: {said}");
    }
    nothing_was_touched(&mut rig);

    // A name from the list is the name that a lease of that window is made with, and a window that is not in it cannot be made one.
    let listed = answer["tree"]["windows"][0]["window"].as_str().unwrap_or("").to_string();
    let request = json!({ "v": 1, "op": "preview", "thread": THREAD, "lease": "l3", "window": listed, "scope": "window" });
    assert!(is_ok(&rig.call(&request)));
    let own = Identity { hwnd: OWN, pid: OWN_PID, started: 100, thread: 50 }.token();
    let request = json!({ "v": 1, "op": "preview", "thread": THREAD, "lease": "l4", "window": own, "scope": "window" });
    assert_eq!(code(&rig.call(&request)), "own_window");
}

#[test]
fn only_what_is_on_the_display_is_listed() {
    let mut rig = Rig::new();
    let (first, second) = (Rect::new(1500, 100, 800, 600), Rect::new(2000, 150, 900, 600));
    rig.fake().monitors = vec![monitor(1, 0, 0, 1920, 1080, 96), monitor(2, 1920, 0, 2880, 1620, 144)];
    add(rig.fake(), 0x601, 2000, "notes.exe", "Wide", first);
    add(rig.fake(), 0x602, 2000, "notes.exe", "Right", second);
    add(rig.fake(), 0x603, 2000, "notes.exe", "Minimized", Rect::new(10, 10, 300, 300));
    add(rig.fake(), 0x604, 2000, "notes.exe", "Hidden", Rect::new(10, 10, 300, 300));
    add(rig.fake(), 0x605, 2000, "notes.exe", "Cloaked", Rect::new(10, 10, 300, 300));
    add(rig.fake(), 0x606, 2000, "notes.exe", "Nowhere", Rect::new(9000, 10, 300, 300));
    add(rig.fake(), 0x607, 2000, "notes.exe", "Part of a window", Rect::new(10, 10, 300, 300));
    rig.fake().window_mut(0x603).minimized = true;
    rig.fake().window_mut(0x604).visible = false;
    rig.fake().window_mut(0x605).cloaked = true;
    rig.fake().window_mut(0x607).root = WINDOW;
    rig.fake().ghosts = vec![0x999, 0x998];

    let one = rig.call(&look_at(LEASE, 1));
    assert!(is_ok(&one), "{one}");
    assert_eq!(titles(&one), ["Notes", "Mail", "Wide"]);
    assert_eq!(one["tree"]["windows"][2]["at"], json!([1500.0, 100.0, 420.0, 600.0]), "what is on this display of it");
    assert_eq!(one["tree"]["withheld"], json!(0), "a window that is not shown is not a window that is held back");

    let two = rig.call(&look_at(SCREEN, 2));
    assert!(is_ok(&two), "{two}");
    assert_eq!(titles(&two), ["Wide", "Right"]);
    // In the points of the second display, which counts at 150 percent, from its corner.
    assert_eq!(two["tree"]["windows"][0]["at"], json!([0.0, 66.7, 253.3, 400.0]));
    assert_eq!(two["tree"]["windows"][1]["at"], json!([53.3, 100.0, 600.0, 400.0]));
    assert_eq!(two["tree"]["display"], json!({ "size": [1920.0, 1080.0], "dpi": 144, "scale": 1.5 }));
    assert_eq!(two["evidence"]["display"], json!("d1:2"));
    nothing_was_touched(&mut rig);
}

#[test]
fn a_listing_is_bounded_and_what_it_says_of_a_window_is_made_safe() {
    let mut rig = Rig::new();
    let at = Rect::new(10, 10, 300, 300);
    let hostile = "Pay\u{7} now\n\u{202E}txet\u{200B}\tdone";
    add(rig.fake(), 0x700, 2000, "notes.exe", hostile, at);
    add(rig.fake(), 0x701, 2000, "notes.exe", &"w".repeat(5000), at);
    for n in 0..120 {
        add(rig.fake(), 0x800 + n, 2000, "notes.exe", "More", at);
    }
    let answer = rig.call(&look_at(LEASE, 1));
    assert!(is_ok(&answer), "{answer}");
    let list = answer["tree"]["windows"].as_array().cloned().unwrap_or_default();
    assert_eq!(list.len(), display::MOST_LISTED);
    assert_eq!(answer["tree"]["omitted"], json!(2 + 2 + 120 - display::MOST_LISTED));
    assert_eq!(list[2]["title"], json!("Pay now txet done"));
    let long = list[3]["title"].as_str().unwrap_or("");
    assert!(long.chars().count() <= 200 && long.starts_with("www"), "{}", long.chars().count());
    for item in &list {
        for key in ["app", "title"] {
            let text = item[key].as_str().unwrap_or("");
            assert!(!text.chars().any(|c| c.is_control() || ('\u{202A}'..='\u{202E}').contains(&c) || c == '\u{200B}'), "{text:?}");
        }
    }

    // A listing that is longer than any list that is asked about is cut, and the rest is counted.
    let mut rig = Rig::new();
    for n in 0..2100 {
        add(rig.fake(), 0x1_0000 + n, 2000, "notes.exe", "Many", at);
    }
    let answer = rig.call(&look_at(LEASE, 1));
    assert!(is_ok(&answer), "{answer}");
    assert_eq!(answer["tree"]["windows"].as_array().map(Vec::len), Some(display::MOST_LISTED));
    assert_eq!(answer["tree"]["omitted"], json!(2 + 2100 - display::MOST_LISTED));
}

#[test]
fn a_display_lease_obeys_the_pause_and_the_stop_like_any_other() {
    let mut rig = Rig::new();
    assert!(is_ok(&rig.call(&look_at(LEASE, 1))));
    assert!(is_ok(&rig.call(&pause_of(LEASE))));
    assert_eq!(code(&rig.call(&look_at(LEASE, 1))), "paused");
    assert!(is_ok(&rig.call(&hand_back(LEASE, 1, "g1"))));
    assert!(is_ok(&rig.call(&look_at(LEASE, 1))));
    assert!(is_ok(&rig.call(&json!({ "v": 1, "op": "stop" }))));
    assert_eq!(state_of(&rig, LEASE), Some(State::Revoked("stopped")));
    assert_eq!(code(&rig.call(&look_at(LEASE, 1))), "revoked");
    nothing_was_touched(&mut rig);
}

#[test]
fn nothing_is_looked_at_before_a_backend_is_wired() {
    let mut rig = Rig::new();
    rig.fake().wired = false;
    assert_eq!(code(&rig.call(&look_at(LEASE, 1))), "unwired");
    assert!(rig.adapter.bindings.is_empty());
    nothing_was_touched(&mut rig);
}
