//! Finding an element of ONE window, telling what is in it, and making one call on the element that was shown: by UI Automation patterns, and by nothing else.

use super::backend::{Do, DoError, Element, Rect};
use super::fake_tests::{DELETE_AT, LEASE, OTHER, Rig, SAVE_AT, WINDOW, button, by_ref, code, edit, element, is_ok, kind, preview_of, work};
use crate::screen::tree::{MOST_ELEMENT_TEXT, MOST_TREE_DEPTH, MOST_TREE_ELEMENTS};
use serde_json::{Value, json};

fn listed(answer: &Value) -> Vec<Value> {
    answer["tree"]["elements"].as_array().cloned().unwrap_or_default()
}

fn named(answer: &Value, name: &str) -> Value {
    listed(answer).into_iter().find(|element| element["name"] == json!(name)).unwrap_or(Value::Null)
}

fn by(selector: Value, action: Value) -> impl Fn(&str, &str, &str) -> Value {
    move |op, generation, frame| work(op, generation, frame, selector.clone(), action.clone())
}

#[test]
fn a_timeout_or_new_password_field_pauses_and_spends_the_review() {
    for (error, expected) in [(DoError::Timeout, "window_timeout"), (DoError::Password, "password")] {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
        rig.fake().failing = Some(error);
        let answer = rig.act(&generation, &frame, 2, "invoke");
        assert_eq!(code(&answer), expected);
        assert_eq!(answer["evidence"]["lease"], "paused");
        assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "paused");
        assert!(rig.fake().done.is_empty());
        assert!(rig.fake().lit.is_none());
    }
}

#[test]
fn the_tree_lists_what_the_window_owns_and_leaves_out_what_it_hosts() {
    let mut rig = Rig::new();
    // An element of the same program that belongs to another window is not this window's either.
    let mut ghost = element(20, "Button", "Ghost", "ghost", Rect::new(500, 500, 50, 20));
    ghost.window = OTHER;
    rig.fake().element_mut(1).children.push(ghost);

    let answer = rig.call(&preview_of(LEASE));
    assert!(is_ok(&answer), "{answer}");
    let names: Vec<String> = listed(&answer).iter().map(|element| element["name"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(names, ["Notes", "Save", "Name", "Secret", "Delete"]);
    for (at, element) in listed(&answer).iter().enumerate() {
        assert_eq!(element["ref"], json!(at + 1));
    }
    assert_eq!(answer["tree"]["foreign"], json!(3), "the pane of another program, its button, and the ghost are counted and not told");
    assert_eq!(answer["tree"]["omitted"], json!(0));
    assert_eq!(answer["tree"]["window"]["size"], json!([800.0, 600.0]));
    assert_eq!(answer["tree"]["window"]["dpi"], json!(96));
    assert_eq!(named(&answer, "Save")["at"], json!([20.0, 40.0, 80.0, 30.0]), "places are in the window's own points, from its corner");
    assert_eq!(named(&answer, "Save")["depth"], json!(1));
    assert_eq!(rig.fake().asked, [WINDOW], "only the tree of the approved window was read");
}

#[test]
fn what_an_element_offers_is_what_it_can_be_asked_here_and_now() {
    let mut rig = Rig::new();
    rig.fake().element_mut(5).enabled = false;
    let answer = rig.call(&preview_of(LEASE));
    assert_eq!(named(&answer, "Save")["actions"], json!(["invoke", "focus"]));
    assert_eq!(named(&answer, "Name")["actions"], json!(["set_value", "focus"]));
    assert_eq!(named(&answer, "Name")["value"], json!("draft"));
    assert_eq!(named(&answer, "Notes")["actions"], json!(["focus"]));
    let delete = named(&answer, "Delete");
    assert_eq!(delete["actions"], json!([]), "an element that is off offers nothing");
    assert_eq!(delete["disabled"], json!(true));
    // A password is not told, and it offers the focus only: the person types it.
    let secret = named(&answer, "Secret");
    assert_eq!(secret["secure"], json!(true));
    assert_eq!(secret["actions"], json!(["focus"]));
    assert!(secret.get("value").is_none());
    assert!(!answer.to_string().contains("hunter2"));

    let mut rig = Rig::new();
    rig.fake().element_mut(3).patterns.read_only = true;
    rig.fake().element_mut(2).patterns.toggle = true;
    let answer = rig.call(&preview_of(LEASE));
    assert_eq!(named(&answer, "Name")["actions"], json!(["focus"]), "a field that is read only is not set");
    assert_eq!(named(&answer, "Save")["actions"], json!(["invoke", "toggle", "focus"]));

    // An element that the program says is not on the screen is told so and offers nothing, though it has a place and a pattern.
    let mut rig = Rig::new();
    rig.fake().element_mut(2).offscreen = true;
    let answer = rig.call(&preview_of(LEASE));
    let save = named(&answer, "Save");
    assert_eq!(save["offscreen"], json!(true));
    assert_eq!(save["actions"], json!([]));
    assert!(named(&answer, "Name").get("offscreen").is_none(), "an element that is in sight says nothing of it");
}

#[test]
fn a_click_is_one_call_on_the_element_that_was_shown() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    let shown = rig.show(&generation, &frame, 2, "invoke");
    assert!(is_ok(&shown), "{shown}");
    assert_eq!(shown["evidence"]["element"]["name"], json!("Save"));
    assert_eq!(shown["evidence"]["element"]["id"], json!("save"));
    assert_eq!(shown["evidence"]["action"], json!({ "kind": "invoke" }));
    assert_eq!(shown["evidence"]["app"], json!("notes.exe"));
    assert_eq!(rig.fake().lit, Some(SAVE_AT), "the person is shown which element is meant");
    assert!(rig.fake().done.is_empty(), "showing does nothing");

    let done = rig.act(&generation, &frame, 2, "invoke");
    assert!(is_ok(&done), "{done}");
    assert_eq!(rig.fake().done, vec![(WINDOW, vec![42, 2], Do::Invoke)], "one call on one element of the window");
    assert_eq!(rig.fake().lit, None, "nothing stays framed after the call");
    assert_eq!(done["evidence"]["next"], json!("preview"));

    // The window is not what it was by what was done: the tree that was told is not picked from again.
    let again = rig.show(&generation, &frame, 2, "invoke");
    assert_eq!(code(&again), "stale_frame");
    assert_eq!(rig.fake().done.len(), 1);
}

#[test]
fn what_was_not_shown_is_not_done_and_an_approval_is_used_once() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "not_shown");
    assert!(rig.fake().done.is_empty());

    // Another element than the one that was shown.
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert_eq!(code(&rig.act(&generation, &frame, 5, "invoke")), "not_shown");
    assert!(rig.fake().done.is_empty());
    assert_eq!(rig.fake().lit, None, "a refused act ends what was shown");
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "not_shown", "and so does the approval");

    // Another action than the one that was shown.
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert_eq!(code(&rig.act(&generation, &frame, 2, "focus")), "not_shown");
    assert!(rig.fake().done.is_empty());

    // A second `show` takes the frame, and the approval, from the first.
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert!(is_ok(&rig.show(&generation, &frame, 5, "invoke")));
    assert_eq!(rig.fake().lit, Some(DELETE_AT));
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "not_shown");
    assert!(rig.fake().done.is_empty());
}

#[test]
fn the_generation_and_the_tree_have_to_be_the_ones_that_were_told() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert_eq!(code(&rig.show("g9", &frame, 2, "invoke")), "stale_generation");
    assert_eq!(code(&rig.show(&generation, "f9", 2, "invoke")), "stale_frame");
    assert_eq!(code(&rig.show(&generation, "", 2, "invoke")), "bad_request");

    // A new look is a new tree, and what was shown on the old one is no longer anything that the person saw.
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    let second = rig.call(&preview_of(LEASE));
    let (_, newer) = Rig::tokens(&second);
    assert_eq!(rig.fake().lit, None);
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "stale_frame");
    assert_eq!(code(&rig.act(&generation, &newer, 2, "invoke")), "not_shown");
    assert!(rig.fake().done.is_empty());
}

#[test]
fn an_element_is_found_by_what_it_says_of_itself_in_a_tree_read_anew() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    let show = by(json!({ "id": "save" }), kind("invoke"));
    assert!(is_ok(&rig.call(&show("show", &generation, &frame))));
    assert_eq!(rig.fake().lit, Some(SAVE_AT));
    let delete = by(json!({ "name": "Delete", "role": "button" }), kind("invoke"));
    assert!(is_ok(&rig.call(&delete("show", &generation, &frame))), "the role is read without regard to case");
    assert_eq!(rig.fake().lit, Some(DELETE_AT));

    // A number follows the element, not the place it had in the list.
    rig.fake().element_mut(1).children.insert(0, button(30, "Toolbar", "toolbar", Rect::new(110, 110, 50, 20)));
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert_eq!(rig.fake().lit, Some(SAVE_AT));

    for (selector, expected) in [
        (json!({ "name": "Nowhere" }), "not_found"),
        (json!({ "id": "save", "role": "Edit" }), "not_found"),
        (json!({ "ref": 9 }), "not_found"),
    ] {
        let answer = rig.call(&work("show", &generation, &frame, selector.clone(), kind("invoke")));
        assert_eq!(code(&answer), expected, "{selector}");
    }

    // Two elements like that are none: the agent is not left to be lucky.
    rig.fake().element_mut(1).children.push(button(31, "Save", "save-again", Rect::new(300, 400, 80, 30)));
    let answer = rig.call(&work("show", &generation, &frame, json!({ "name": "Save" }), kind("invoke")));
    assert_eq!(code(&answer), "ambiguous");
    assert_eq!(answer["evidence"]["matches"], json!(2));
}

#[test]
fn a_hosted_program_is_not_named_and_nothing_is_done_in_it() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    for selector in [json!({ "name": "Pay" }), json!({ "id": "web" }), json!({ "id": "pay", "role": "Button" }), json!({ "ref": 6 })] {
        let answer = rig.call(&work("show", &generation, &frame, selector.clone(), kind("invoke")));
        assert_eq!(code(&answer), "not_found", "{selector}");
    }
    assert!(rig.fake().done.is_empty());
    assert_eq!(rig.fake().lit, None);
}

#[test]
fn a_number_is_believed_only_while_the_element_is_what_it_was() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    rig.fake().element_mut(2).name = "Discard".into();
    assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "element_changed");

    rig.fake().element_mut(2).name = "Save".into();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.fake().element_mut(1).children.retain(|child| child.runtime_id != [42, 2]);
    assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "element_gone");
    assert_eq!(code(&rig.show(&generation, &frame, 9, "invoke")), "not_found");
    assert!(rig.fake().done.is_empty());
}

#[test]
fn an_element_that_cannot_be_asked_is_not_shown() {
    type Change = fn(&mut Element);
    let cases: [(&str, usize, &str, Change); 7] = [
        ("disabled_element", 2, "invoke", |element| element.enabled = false),
        ("offscreen_element", 2, "invoke", |element| element.offscreen = true),
        ("offscreen_element", 2, "invoke", |element| element.rect = None),
        ("offscreen_element", 2, "invoke", |element| element.rect = Some(Rect::new(0, 0, 0, 0))),
        ("no_pattern", 2, "toggle", |_| {}),
        ("no_pattern", 3, "invoke", |_| {}),
        ("no_pattern", 3, "set_value", |element| element.patterns.read_only = true),
    ];
    for (expected, number, action, change) in cases {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        let id = i32::try_from(number).unwrap_or(0);
        change(rig.fake().element_mut(id));
        let request = if action == "set_value" { json!({ "kind": "set_value", "text": "x" }) } else { kind(action) };
        let answer = rig.call(&work("show", &generation, &frame, by_ref(number), request));
        assert_eq!(code(&answer), expected, "{answer}");
        assert_eq!(rig.fake().lit, None);
    }
}

#[test]
fn a_password_is_only_ever_focused() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    for action in ["invoke", "toggle", "select", "expand"] {
        assert_eq!(code(&rig.show(&generation, &frame, 4, action)), "password", "{action}");
    }
    let set = work("show", &generation, &frame, by_ref(4), json!({ "kind": "set_value", "text": "hunter3" }));
    assert_eq!(code(&rig.call(&set)), "password");
    assert!(rig.fake().done.is_empty());
    // The person can be given the field: the keyboard goes there, and they type.
    assert!(is_ok(&rig.show(&generation, &frame, 4, "focus")));
    assert!(is_ok(&rig.act(&generation, &frame, 4, "focus")));
    assert_eq!(rig.fake().done, vec![(WINDOW, vec![42, 4], Do::Focus)]);
}

#[test]
fn a_value_is_set_as_it_was_shown_and_is_not_told_back() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    let set = |text: &str| json!({ "kind": "set_value", "text": text });
    let shown = rig.call(&work("show", &generation, &frame, by_ref(3), set("hello")));
    assert!(is_ok(&shown), "{shown}");
    assert_eq!(shown["evidence"]["action"], json!({ "kind": "set_value", "chars": 5 }));
    assert!(!shown.to_string().contains("hello"));

    // The text is part of what was approved.
    let other = rig.call(&work("act", &generation, &frame, by_ref(3), set("goodbye")));
    assert_eq!(code(&other), "not_shown");
    assert!(rig.fake().done.is_empty());

    assert!(is_ok(&rig.call(&work("show", &generation, &frame, by_ref(3), set("hello")))));
    let done = rig.call(&work("act", &generation, &frame, by_ref(3), set("hello")));
    assert!(is_ok(&done), "{done}");
    assert!(!done.to_string().contains("hello"));
    assert_eq!(rig.fake().done, vec![(WINDOW, vec![42, 3], Do::SetValue("hello".into()))]);
    assert_eq!(rig.fake().element_mut(3).value.as_deref(), Some("hello"));
}

fn chain(depth: usize) -> Element {
    let at = Rect::new(110, 110, 50, 50);
    let id = |level: usize| 100 + i32::try_from(level).unwrap_or(0);
    let mut inner = element(id(depth), "Pane", "level", "", at);
    for level in (1..depth).rev() {
        let mut outer = element(id(level), "Pane", "level", "", at);
        outer.children.push(inner);
        inner = outer;
    }
    inner
}

#[test]
fn the_tree_is_told_to_the_bounds_of_the_screen_command_and_no_further() {
    // Deeper than the bound: the elements below it are counted and not told.
    let mut rig = Rig::new();
    rig.fake().element_mut(1).children = vec![chain(12)];
    let answer = rig.call(&preview_of(LEASE));
    let elements = listed(&answer);
    assert_eq!(elements.len(), MOST_TREE_DEPTH);
    assert_eq!(elements.last().map(|element| element["depth"].clone()), Some(json!(MOST_TREE_DEPTH - 1)));
    assert_eq!(answer["tree"]["omitted"], json!(12 - (MOST_TREE_DEPTH - 1)));

    // More than the bound: the first ones are told, in order, and the rest can be named by nobody.
    let mut rig = Rig::new();
    let many: Vec<Element> = (0..MOST_TREE_ELEMENTS + 50)
        .map(|n| button(200 + i32::try_from(n).unwrap_or(0), &format!("b{n}"), "", Rect::new(110, 110, 20, 20)))
        .collect();
    rig.fake().element_mut(1).children = many;
    let answer = rig.call(&preview_of(LEASE));
    let (generation, frame) = Rig::tokens(&answer);
    assert_eq!(listed(&answer).len(), MOST_TREE_ELEMENTS);
    // The window itself is one of the elements that are told, so one of its children is not.
    assert_eq!(answer["tree"]["omitted"], json!(50 + 1));
    assert!(is_ok(&rig.show(&generation, &frame, MOST_TREE_ELEMENTS, "invoke")), "the last one that was told can be picked");
    let past = rig.call(&work("show", &generation, &frame, json!({ "name": format!("b{}", MOST_TREE_ELEMENTS + 10) }), kind("invoke")));
    assert_eq!(code(&past), "not_found", "one that was not told cannot");
}

#[test]
fn what_the_target_says_of_itself_is_made_safe_to_say() {
    let mut rig = Rig::new();
    rig.fake().element_mut(2).name = format!("Sa\u{202E}ve\n\tnow\u{200B}{}", "x".repeat(500));
    rig.fake().window_mut(WINDOW).title = "Not\u{0}es\u{1b}[31m\r\nsecond line".into();
    let answer = rig.call(&preview_of(LEASE));
    let save = listed(&answer).into_iter().find(|element| element["ref"] == json!(2)).unwrap_or(Value::Null);
    let text = save["name"].as_str().unwrap_or("");
    assert!(text.starts_with("Save now"), "{text}");
    assert!(text.chars().count() <= MOST_ELEMENT_TEXT);
    assert!(!text.chars().any(|c| c.is_control() || c == '\u{202E}' || c == '\u{200B}'));
    let title = answer["tree"]["window"]["title"].as_str().unwrap_or("");
    assert!(!title.chars().any(char::is_control), "{title:?}");
    assert!(title.contains("second line"));
}

#[test]
fn the_call_is_refused_by_the_program_or_the_window_and_the_answer_says_so() {
    for (failing, expected) in [
        (DoError::Changed, "element_changed"),
        (DoError::Denied, "denied"),
        (DoError::Failed("COM \u{7}error".into()), "perform_failed"),
    ] {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
        rig.fake().failing = Some(failing);
        let answer = rig.act(&generation, &frame, 2, "invoke");
        assert_eq!(code(&answer), expected, "{answer}");
        assert!(!answer["reason"].as_str().unwrap_or("").chars().any(char::is_control), "{answer}");
        assert!(rig.fake().done.is_empty());
        assert_eq!(rig.fake().lit, None);
    }
    // A window that went away between the last look and the call ends the lease.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.fake().failing = Some(DoError::Gone);
    let answer = rig.act(&generation, &frame, 2, "invoke");
    assert_eq!(code(&answer), "window_gone");
    assert_eq!(answer["evidence"]["lease"], json!("revoked"));
}

#[test]
fn an_edit_is_found_among_what_the_window_owns() {
    let mut rig = Rig::new();
    rig.fake().element_mut(1).children.push(edit(40, "Search", "search", Rect::new(300, 140, 200, 30), ""));
    let answer = rig.call(&preview_of(LEASE));
    assert_eq!(named(&answer, "Search")["actions"], json!(["set_value", "focus"]));
    assert!(named(&answer, "Search").get("value").is_none(), "an empty value is left out");
}

#[test]
fn a_reused_or_moved_control_spends_the_approval_without_invoking() {
    for replace in [false, true] {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
        if replace {
            rig.fake().element_mut(2).automation_id.push('2');
        } else {
            rig.fake().element_mut(2).rect.as_mut().expect("visible button").x += 1;
        }
        assert!(!is_ok(&rig.act(&generation, &frame, 2, "invoke")));
        assert!(rig.fake().done.is_empty());
    }
}

#[test]
fn the_same_runtime_id_cannot_gain_an_action_from_a_new_provider_read() {
    let mut rig = Rig::new();
    rig.fake().element_mut(2).patterns.invoke = false;
    let (generation, frame) = rig.open();
    rig.fake().element_mut(2).patterns.invoke = true;
    assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "element_changed");
    assert!(rig.fake().lit.is_none());
    assert!(rig.fake().done.is_empty());
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert!(is_ok(&rig.act(&generation, &frame, 2, "invoke")));
}

#[test]
fn an_unconfirmed_invoke_requires_observation_before_retry() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.fake().failing = Some(DoError::Failed("provider disconnected".into()));
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "perform_failed");
    assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "stale_frame");
    rig.fake().failing = None;
    let (generation, next) = rig.open();
    assert!(is_ok(&rig.show(&generation, &next, 2, "invoke")));
    assert!(is_ok(&rig.act(&generation, &next, 2, "invoke")));
    assert_eq!(rig.fake().done.len(), 1);
}

#[test]
fn an_ambiguous_observation_cannot_be_repaired_by_removing_one_control() {
    let mut rig = Rig::new();
    let duplicate = rig.fake().element_mut(2).clone();
    rig.fake().element_mut(1).children.push(duplicate);
    let (generation, frame) = rig.open();
    rig.fake().element_mut(1).children.pop();
    assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "ambiguous");
    assert!(rig.fake().lit.is_none());
    assert!(rig.fake().done.is_empty());
}

#[test]
fn a_unique_match_today_does_not_resolve_yesterdays_ambiguous_label() {
    let mut rig = Rig::new();
    rig.fake().element_mut(5).name = "Save".into();
    let (generation, frame) = rig.open();
    rig.fake().element_mut(1).children.remove(3);
    let show = by(json!({ "name": "Save" }), kind("invoke"));
    assert_eq!(code(&rig.call(&show("show", &generation, &frame))), "ambiguous");
    assert!(rig.fake().lit.is_none());
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.call(&show("show", &generation, &frame))));
    assert!(is_ok(&rig.call(&show("act", &generation, &frame))));
    assert_eq!(rig.fake().done.len(), 1);
}

#[test]
fn a_provider_change_after_the_last_read_cannot_redirect_an_approval() {
    use super::fake_tests::Fake;
    let changes: [fn(&mut Fake); 7] = [
        |fake| fake.window_mut(WINDOW).title = "Another document".into(),
        |fake| fake.element_mut(3).focused = true,
        |fake| fake.element_mut(5).name = "Save".into(),
        |fake| fake.window_mut(WINDOW).dpi = 144,
        |fake| fake.element_mut(1).children.clear(),
        |fake| {
            let mut other = fake.element_mut(2).clone();
            other.name = "Different".into();
            fake.element_mut(1).children.push(other);
        },
        |fake| fake.element_mut(2).patterns.invoke = false,
    ];
    for change in changes {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
        rig.fake().before_perform = Some(Box::new(change));
        assert!(!is_ok(&rig.act(&generation, &frame, 2, "invoke")));
        assert!(!is_ok(&rig.act(&generation, &frame, 2, "invoke")));
        assert!(rig.fake().lit.is_none());
        assert!(rig.fake().done.is_empty());
    }
}

#[test]
fn a_failed_refresh_drops_the_highlight_and_cannot_reuse_the_old_tree() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.fake().on_read = Some(Box::new(|fake, _| fake.window_mut(WINDOW).title = "Another document".into()));
    assert_eq!(code(&rig.call(&preview_of(LEASE))), "stale_frame");
    assert!(rig.fake().lit.is_none());
    rig.fake().on_read = None;
    rig.fake().window_mut(WINDOW).title = "Notes".into();
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "stale_frame");
    assert!(rig.fake().done.is_empty());
    let (generation, fresh) = rig.open();
    assert!(is_ok(&rig.show(&generation, &fresh, 2, "invoke")));
    assert!(is_ok(&rig.act(&generation, &fresh, 2, "invoke")));
    assert_eq!(rig.fake().done.len(), 1);
}

#[test]
fn moving_a_group_at_dispatch_requires_a_fresh_look_and_approval() {
    let mut rig = Rig::new();
    let root = rig.fake().element_mut(1);
    let mut group = element(71, "Group", "", "", SAVE_AT);
    group.children.push(root.children.remove(0));
    let mut container = element(72, "Pane", "", "", SAVE_AT);
    container.children.push(group);
    root.children.insert(0, container);
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 4, "invoke")));
    rig.fake().before_perform = Some(Box::new(|fake| {
        fake.element_mut(72).runtime_id.push(17);
    }));
    assert_eq!(code(&rig.act(&generation, &frame, 4, "invoke")), "element_changed");
    assert!(rig.fake().done.is_empty());
    assert!(!is_ok(&rig.act(&generation, &frame, 4, "invoke")));
    assert!(!is_ok(&rig.show(&generation, &frame, 4, "invoke")));
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 4, "invoke")));
    assert!(is_ok(&rig.act(&generation, &frame, 4, "invoke")));
    assert_eq!(rig.fake().done.len(), 1);
}

#[test]
fn a_late_edit_cannot_overwrite_a_persons_same_prefix_replacement() {
    let mut rig = Rig::new();
    let original = "a".repeat(MOST_ELEMENT_TEXT + 1);
    rig.fake().element_mut(3).edit_before = Some(original.clone());
    let (generation, frame) = rig.open();
    let request = |op, frame: &str| work(op, &generation, frame, by_ref(3), json!({ "kind": "set_value", "text": "revised" }));
    assert!(is_ok(&rig.call(&request("show", &frame))));
    rig.fake().before_perform = Some(Box::new(move |fake| fake.element_mut(3).edit_before = Some(original + "b")));
    assert_eq!(code(&rig.call(&request("act", &frame))), "element_changed");
    assert!(rig.fake().done.is_empty());
    let (_, fresh) = rig.open();
    assert!(is_ok(&rig.call(&request("show", &fresh))));
    assert!(is_ok(&rig.call(&request("act", &fresh))));
    assert_eq!(rig.fake().done.len(), 1);
}

#[test]
fn rehosting_the_leaf_or_its_group_in_a_sibling_hwnd_cancels_the_call() {
    for parent in [false, true] {
        let mut rig = Rig::new();
        let control = if parent { 1 } else { 2 };
        rig.fake().element_mut(control).native = 904;
        let (generation, frame) = rig.open();
        assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
        rig.fake().before_perform = Some(Box::new(move |fake| fake.element_mut(control).native += 1));
        assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "element_changed");
        assert!(rig.fake().done.is_empty());
    }
}

#[test]
fn a_new_page_requires_a_fresh_semantic_choice_and_permission_to_act_on_it() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    let receipt = rig.act(&generation, &frame, 2, "invoke");
    assert!(is_ok(&receipt));
    let mut replacement = rig.fake().element_mut(2).clone();
    replacement.runtime_id.push(81);
    replacement.name = "Προβολή 記録".into();
    replacement.enabled = false;
    let choose = by(json!({ "role": replacement.role, "name": replacement.name }), kind("invoke"));
    let old = std::mem::replace(rig.fake().element_mut(2), replacement.clone());
    rig.fake().element_mut(1).children.reverse();
    assert!(!is_ok(&rig.call(&choose("show", &generation, &frame))));
    let (generation, disabled) = rig.open();
    assert_eq!(code(&rig.call(&choose("show", &generation, &disabled))), "disabled_element");
    let children = &mut rig.fake().element_mut(1).children;
    let next = children.iter_mut().find(|item| item.runtime_id == replacement.runtime_id).unwrap();
    next.enabled = true;
    next.focused = true;
    assert!(!is_ok(&rig.call(&choose("show", &generation, &disabled))));
    let (generation, fresh) = rig.open();
    assert!(is_ok(&rig.call(&choose("show", &generation, &fresh))));
    let done = rig.call(&choose("act", &generation, &fresh));
    assert!(is_ok(&done), "{done}");
    assert_eq!(done["evidence"]["element"]["name"], replacement.name);
    assert_eq!(rig.fake().done, vec![(WINDOW, old.runtime_id, Do::Invoke), (WINDOW, replacement.runtime_id, Do::Invoke)]);
}

#[test]
fn scroll_binds_direction_and_observation_and_consumes_the_pending_step() {
    use super::backend::Vertical;
    let mut rig = Rig::new();
    let scroll = |lines: i32| by(by_ref(3), json!({ "kind": "scroll", "lines": lines }));
    let (generation, frame) = rig.open();
    assert!(!is_ok(&rig.call(&scroll(1)("show", &generation, &frame))));
    rig.fake().element_mut(3).patterns.vertical = Vertical::read(51.375);
    assert!(!is_ok(&rig.call(&scroll(1)("show", &generation, &frame))));
    let (generation, frame) = rig.open();
    let offered = rig.call(&scroll(-1)("show", &generation, &frame));
    assert!(is_ok(&offered), "{offered}");
    assert_eq!(offered["evidence"]["action"]["lines"], -1);
    assert!(!is_ok(&rig.call(&scroll(1)("act", &generation, &frame))));
    assert!(!is_ok(&rig.call(&scroll(-1)("act", &generation, &frame))));
    assert!(rig.fake().done.is_empty());
    for lines in [-1, 1] {
        let (generation, frame) = rig.open();
        assert!(is_ok(&rig.call(&scroll(lines)("show", &generation, &frame))));
        let confirmed = rig.call(&scroll(lines)("act", &generation, &frame));
        assert!(is_ok(&confirmed), "{confirmed}");
        assert!(!is_ok(&rig.call(&scroll(lines)("act", &generation, &frame))));
    }
    assert_eq!(rig.fake().done, [(WINDOW, vec![42, 3], Do::Scroll(-1)), (WINDOW, vec![42, 3], Do::Scroll(1))]);
}

#[test]
fn scroll_cannot_survive_a_new_provider_position_lease_or_secret_at_dispatch() {
    use super::backend::Vertical;
    use super::fake_tests::Fake;
    let changes: [fn(&mut Fake); 7] = [
        |fake| fake.element_mut(3).patterns.vertical = None,
        |fake| fake.element_mut(3).patterns.vertical = Vertical::read(80.2),
        |fake| fake.element_mut(3).password = true,
        |fake| fake.element_mut(3).window = OTHER,
        |fake| fake.element_mut(3).runtime_id.push(71),
        |fake| fake.window_mut(WINDOW).title.push('λ'),
        |fake| fake.window_mut(WINDOW).capture_blocked = true,
    ];
    for change in changes {
        let mut rig = Rig::new();
        rig.fake().element_mut(3).patterns.vertical = Vertical::read(21.25);
        let (generation, frame) = rig.open();
        let scroll = by(by_ref(3), json!({ "kind": "scroll", "lines": 1 }));
        assert!(is_ok(&rig.call(&scroll("show", &generation, &frame))));
        rig.fake().before_perform = Some(Box::new(change));
        assert!(!is_ok(&rig.call(&scroll("act", &generation, &frame))));
        assert!(rig.fake().done.is_empty());
    }
}
