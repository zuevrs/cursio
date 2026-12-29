//! What the agent is told of a step that it does in the next build of a program, over the same platform as the recipe's tests: the step is found again by what the element is, the window of
//! the next build is looked at once more after it, and the answer is for that window as it is then. Where the element cannot be told from another, nothing is pressed and the agent is told
//! so before anything is done; once it says which, that one is pressed and that one is answered for.

use super::*;

#[test]
fn a_step_found_again_in_the_next_build_is_answered_with_that_builds_window_as_it_is_after_the_step() {
    let (fx, recipe) = in_the_next_build();
    fx.thread(OTHER);
    let steps = recipe["steps"].as_array().expect("the recipe has steps").clone();
    let tree = fx.look(IN_THREAD);
    let (done, was_error) = fx.does(IN_THREAD, &tree["frame"], &steps[2]);
    assert!(!was_error, "{done}");
    assert_eq!(fx.screen.pressed().last().map(String::as_str), Some("w-b Export"));

    // The window of the next build was looked at once more right after the press, and what the agent is told is of that look and of nothing from the first build.
    let asked = fx.screen.asked.locked().clone();
    let at = asked.iter().rposition(|request| request["op"] == "act").expect("the platform was asked to press");
    let looked = asked.get(at + 1).expect("the platform was asked to look once more after the press");
    assert_eq!((looked["op"].as_str(), looked["window"].as_str(), looked["generation"].as_str()), (Some("preview"), Some("w-b"), Some("g-b")), "{looked}");
    let result = &done["evidence"]["result"];
    assert_eq!(result["status"], "unchanged", "the next build drew the same after the press, and the agent is not told that it changed: {done}");
    assert_eq!((result["target"]["found"].as_bool(), result["target"]["name"].as_str()), (Some(true), Some("Export")), "{done}");
    assert!(result.get("appeared").is_none() && result.get("gone").is_none(), "{done}");
    // No tree of the look goes on with it: what the agent acts on next it looks at again.
    assert!(done.get("tree").is_none(), "{done}");

    // The answer is for the Thread whose call it was: the program of another Thread's pane is told nothing of it.
    let (other, was_error) = fx.say(IN_OTHER, preview());
    assert!(was_error, "{other}");
    let text = other.to_string();
    assert!(!text.contains("\"result\"") && !text.contains("\"earlier\""), "{other}");
}

#[test]
fn two_that_are_alike_in_the_next_build_are_told_before_anything_is_pressed_and_the_one_that_is_named_is_answered_for() {
    let (fx, recipe) = in_the_next_build();
    let steps = recipe["steps"].as_array().expect("the recipe has steps").clone();
    let before = fx.screen.pressed();

    // Open was one button in the first build and is two in the next: the step does not say which, and the agent is told so with nothing done and no result for it to believe.
    let tree = fx.look(IN_THREAD);
    let looked = fx.screen.asked.locked().len();
    let (twice, was_error) = fx.does(IN_THREAD, &tree["frame"], &steps[1]);
    assert!(was_error && code(&twice) == "ambiguous", "{twice}");
    assert!(twice["evidence"].get("result").is_none(), "{twice}");
    assert_eq!(fx.screen.pressed(), before, "nothing was guessed at");
    assert_eq!(fx.screen.asked.locked().len(), looked, "the window was asked nothing for a step that names two");

    // The agent says which: the second of the two. That one is pressed, and the answer is for that one as the window shows it after the press.
    let second = json!({ "role": "AXButton", "name": "Open", "index": 1 });
    let (done, was_error) = fx.acts(IN_THREAD, &tree["frame"], second, json!({ "kind": "press" }));
    assert!(!was_error, "{done}");
    let pressed = fx.screen.pressed();
    assert_eq!(pressed.len(), before.len() + 1);
    assert_eq!(pressed.last().map(String::as_str), Some("w-b Open"));
    let asked = fx.screen.asked.locked().clone();
    let act = asked.iter().rev().find(|request| request["op"] == "act").expect("the platform was asked to press");
    assert_eq!(act["selector"], json!({ "ref": 5 }), "the next build's own number for the second of the two");
    let target = &done["evidence"]["result"]["target"];
    assert_eq!((target["found"].as_bool(), target["name"].as_str()), (Some(true), Some("Open")), "{done}");
}
