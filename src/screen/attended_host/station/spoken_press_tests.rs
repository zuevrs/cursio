//! A press for the person's words (`voice_press`) over a station that a test makes in the place of the app's (`isolated`): the real station, controller, policy and agent's adapter, over stand-ins for the
//! platform and for a window with a Save button. What is held here is which words press and which do not: the yes that they were heard under, the Thread and its task, the title, the platform's own refusal
//! and the person's own yes to a step that needs one, what is told of a press that went out, and that nothing is ever asked a second time. No window of the system, no agent and no display is real.

use super::isolated::Isolated;
use super::spoken_press::outcome;
use super::*;
use crate::screen::attended::stand_in::{Machine, OUTLINE, the_mac};
use crate::screen::attended_host::tests::THREAD;

const PANE: u32 = 11;

/// The one button of the stand-in window.
const TITLE: &str = "Save";

/// A flag that nobody has set: the words were not taken back.
fn free() -> AtomicBool {
    AtomicBool::new(false)
}

/// A platform whose window is the stand-in's, with `change` free to say something else of an answer before it is given: it is told the request that was asked and the answer.
fn showing(change: impl Fn(&Value, &mut Value) + Send + Sync + 'static) -> Machine {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let base = the_mac(asked.clone());
    Machine::over(asked, move |request: &Value| {
        let mut answer = base(request);
        change(request, &mut answer);
        answer
    })
}

/// A station with the Thread up, the window lent to it by the person's Go and the right to work it given by the person's own press, and the mark of that yes as the wait for the tool tells it with the words.
fn working(machine: Machine) -> (Isolated, String) {
    let app = Isolated::over(PANE, machine);
    app.up(THREAD);
    app.go(THREAD);
    app.press(ui::Intent::Access(ui::Reach::Work));
    let mark = app.mark(THREAD).expect("a window that is lent is lent under a yes, which has a name");
    (app, mark)
}

/// A window that shows one line more once its button was pressed.
fn changing() -> Machine {
    let pressed = Arc::new(AtomicBool::new(false));
    showing(move |request, answer| {
        if request["op"] == "act" && answer["ok"] == true {
            pressed.store(true, Ordering::SeqCst);
        }
        if request["op"] == "preview" && pressed.load(Ordering::SeqCst) {
            answer["tree"] = json!(format!("{OUTLINE}  [5] AXStaticText \"Saved\" enabled\n"));
            answer["evidence"]["frame"] = json!("f2.0");
            answer["evidence"]["elements"] = json!(5);
        }
    })
}

/// A window with two buttons that have the same title.
fn twice() -> Machine {
    showing(|request, answer| {
        if request["op"] == "preview" && request["scope"] != "display" {
            answer["tree"] = json!("[1] AXWindow \"Notes\" enabled\n  [2] AXButton \"Save\" enabled at 10,8 60x24\n  [3] AXButton \"Save\" enabled at 10,40 60x24\n");
        }
    })
}

/// A window whose one button is another window's cover to the platform: it refuses every press, as the Mac does for a button that another window is over.
fn covered() -> Machine {
    showing(|request, answer| {
        if request["op"] == "act" {
            let reason = "the element is covered by another window, or has no place that could be seen: nothing is pressed under it";
            *answer = json!({ "ok": false, "reason": reason, "evidence": { "code": "occluded", "state": "running" } });
        }
    })
}

/// A window whose one button deletes something, which the policy never lets through without the person's own yes.
fn deleting() -> Machine {
    showing(|request, answer| {
        if request["op"] == "preview" && request["scope"] != "display" {
            answer["tree"] = json!("[1] AXWindow \"Notes\" enabled\n  [2] AXButton \"Delete\" enabled at 10,8 60x24\n");
            answer["evidence"]["element"] = json!({ "ref": 2, "role": "AXButton", "label": "Delete", "enabled": true, "can_press": true, "secure": false, "at": [1, 2, 3, 4] });
        }
    })
}

#[test]
fn words_heard_under_the_yes_that_stands_press_the_one_button_once_and_are_not_proved_by_a_window_that_looks_the_same() {
    let (app, mark) = working(Machine::new());
    assert!(app.acts_made().is_empty(), "nothing was pressed before the words");
    assert_eq!(voice_press(THREAD, &mark, TITLE, &free()), None, "it went out, and the window looks as it did: nothing proves what it did");
    let acts = app.acts_made();
    assert_eq!(acts.len(), 1, "the platform was asked to press once: {acts:?}");
    assert!(acts.iter().all(|act| act["selector"]["ref"] == 2 && act["action"] == "press"), "it was the one button that the title names: {acts:?}");
}

#[test]
fn a_press_is_told_as_done_only_where_the_window_was_seen_to_change_after_it() {
    let (app, mark) = working(changing());
    assert_eq!(voice_press(THREAD, &mark, TITLE, &free()), Some(true), "the window showed one line more after the press");
    assert_eq!(app.acts_made().len(), 1, "and it was asked once");
}

#[test]
fn words_heard_under_a_yes_that_went_press_nothing_under_the_one_that_took_its_place() {
    let (app, first) = working(Machine::new());
    app.stop();
    assert_eq!(voice_press(THREAD, &first, TITLE, &free()), Some(false), "nothing is lent after a stop");

    app.go(THREAD);
    app.press(ui::Intent::Access(ui::Reach::Work));
    let second = app.mark(THREAD).expect("a yes");
    assert_ne!(first, second, "another Go is another yes, even for the same window");
    assert_eq!(voice_press(THREAD, &first, TITLE, &free()), Some(false), "the yes that the words were heard under is not the one that stands, and is not followed to it");
    assert!(app.acts_made().is_empty(), "nothing was pressed under either");

    assert_eq!(voice_press(THREAD, &second, TITLE, &free()), None, "the yes that stands is pressed under when it is the one that the words name");
    assert_eq!(app.acts_made().len(), 1);
}

#[test]
fn a_window_that_is_lent_for_looking_only_is_not_pressed_for_words() {
    let (app, _) = working(Machine::new());
    app.press(ui::Intent::Access(ui::Reach::Look));
    let looking = app.mark(THREAD).expect("a yes to look");
    assert_eq!(voice_press(THREAD, &looking, TITLE, &free()), Some(false), "the person lent it for a look, and what is said gives no right to work it");
    assert!(app.acts_made().is_empty());
}

#[test]
fn words_of_a_thread_that_is_not_the_one_in_front_press_nothing() {
    let (app, mark) = working(Machine::new());
    assert_eq!(voice_press("thread-9", &mark, TITLE, &free()), Some(false), "a Thread that the window never told of");

    app.up(super::tests::OTHER);
    assert_eq!(voice_press(THREAD, &mark, TITLE, &free()), Some(false), "another Thread is the one in front");
    assert!(app.acts_made().is_empty());
}

#[test]
fn what_was_lent_to_an_agent_that_was_switched_for_another_is_not_pressed_for_words() {
    let (app, mark) = working(Machine::new());
    // The window says that another agent runs in the Thread: the end of what was lent to the one that went is posted, and has not run yet.
    app.agent_is_told_but_not_settled(THREAD, "codex");
    assert_eq!(voice_press(THREAD, &mark, TITLE, &free()), Some(false), "the yes was the person's to the agent that went, and not to the one that came");
    assert!(app.acts_made().is_empty());

    app.settle();
    assert_eq!(voice_press(THREAD, &mark, TITLE, &free()), Some(false), "and once that end has run nothing is lent at all");
    assert!(app.acts_made().is_empty());
}

#[test]
fn a_title_that_names_no_button_or_a_field_or_nothing_presses_nothing() {
    let (app, mark) = working(Machine::new());
    for title in ["Name", "Password", "Cancel", "Save as", " ", ""] {
        assert_eq!(voice_press(THREAD, &mark, title, &free()), Some(false), "`{title}` names no button of the window");
    }
    assert!(app.acts_made().is_empty(), "nothing was pressed for any of them");
}

#[test]
fn two_buttons_with_the_one_title_are_not_told_apart_by_guessing() {
    let (app, mark) = working(twice());
    assert_eq!(voice_press(THREAD, &mark, TITLE, &free()), Some(false), "the person is asked which, and nothing is pressed");
    assert!(app.acts_made().is_empty());
}

#[test]
fn a_window_that_is_another_by_the_time_it_is_looked_at_is_not_pressed_and_not_followed_to() {
    let another = Arc::new(AtomicBool::new(false));
    let machine = showing({
        let another = another.clone();
        move |request, answer| {
            if request["op"] == "preview" && another.load(Ordering::SeqCst) {
                answer["evidence"]["generation"] = json!("g2");
            }
        }
    });
    let (app, mark) = working(machine);
    another.store(true, Ordering::SeqCst);
    assert_eq!(voice_press(THREAD, &mark, TITLE, &free()), Some(false), "the window that is there is not the one that was lent");
    assert!(app.acts_made().is_empty(), "so nothing was pressed in it");
    assert_eq!(voice_press(THREAD, &mark, TITLE, &free()), Some(false), "and the words are not bound to what is there instead: the yes ended with the window that it was for");
    assert!(app.acts_made().is_empty());
}

#[test]
fn a_press_that_the_platform_refuses_as_covered_is_told_as_refused_and_is_never_asked_again() {
    let (app, mark) = working(covered());
    assert!(press_result(THREAD, &mark, TITLE, &free()).is_err());
    assert_eq!(app.acts_made().len(), 1, "the platform was asked once");
    assert_eq!(voice_press(THREAD, &mark, TITLE, &free()), Some(false), "the same words again do not press: the person asks the agent again");
    assert_eq!(app.acts_made().len(), 1, "and the platform was not asked a second time");
}

#[test]
fn a_press_that_needs_the_persons_own_yes_is_refused_and_not_sent() {
    let (app, mark) = working(deleting());
    assert_eq!(voice_press(THREAD, &mark, "Delete", &free()), Some(false), "what cannot be taken back is asked of the person on their screen");
    assert!(app.acts_made().is_empty(), "and the platform was not asked to press it");
}

#[test]
fn words_taken_back_before_or_while_the_window_is_looked_at_press_nothing() {
    let (app, mark) = working(Machine::new());
    assert_eq!(voice_press(THREAD, &mark, TITLE, &AtomicBool::new(true)), Some(false), "taken back before anything was done");
    assert!(app.acts_made().is_empty());
    drop(app);

    // Taken back while the window is looked at: the look is done, and the press is not asked for.
    let taken_back = Arc::new(AtomicBool::new(false));
    let looking = Arc::new(AtomicBool::new(false));
    let machine = showing({
        let (taken_back, looking) = (taken_back.clone(), looking.clone());
        move |request, _| {
            if request["op"] == "preview" && looking.load(Ordering::SeqCst) {
                taken_back.store(true, Ordering::SeqCst);
            }
        }
    });
    let (app, mark) = working(machine);
    looking.store(true, Ordering::SeqCst);
    assert_eq!(voice_press(THREAD, &mark, TITLE, &taken_back), Some(false), "the words were taken back after the look and before the press");
    assert!(app.acts_made().is_empty(), "so the platform was never asked to press");
}

#[test]
fn a_second_press_that_comes_while_one_is_being_made_is_refused_and_the_first_goes_once() {
    let mark_of_it = Arc::new(Mutex::new(String::new()));
    let looking = Arc::new(AtomicBool::new(false));
    let during = Arc::new(Mutex::new(Vec::new()));
    let machine = showing({
        let (mark_of_it, looking, during) = (mark_of_it.clone(), looking.clone(), during.clone());
        move |request, _| {
            // Inject just one repeat. The press observes the window several times, including after the action.
            if request["op"] == "preview" && looking.swap(false, Ordering::SeqCst) {
                let mark = mark_of_it.locked().clone();
                during.locked().push(voice_press(THREAD, &mark, TITLE, &AtomicBool::new(false)));
            }
        }
    });
    let (app, mark) = working(machine);
    *mark_of_it.locked() = mark.clone();
    looking.store(true, Ordering::SeqCst);
    assert_eq!(voice_press(THREAD, &mark, TITLE, &free()), None, "the first press went out and is not proved by a window that looks the same");
    assert_eq!(*during.locked(), vec![Some(false)], "the second was refused where it was made, and not queued behind the first");
    assert_eq!(app.acts_made().len(), 1, "one press in all");

    looking.store(false, Ordering::SeqCst);
    assert_eq!(voice_press(THREAD, &mark, TITLE, &free()), None, "once the first is over the next words press again: the person said them");
    assert_eq!(app.acts_made().len(), 2);
}

#[test]
fn what_a_press_came_to_is_told_by_what_was_proved_and_by_whether_it_was_sent() {
    let step = |status: &str| json!({ "ok": true, "reason": "", "evidence": { "result": { "status": status } } });
    assert_eq!(outcome(&step("changed"), true), Some(true), "a window that changed after the press");
    for status in ["unchanged", "gone", "unverified", "something else"] {
        assert_eq!(outcome(&step(status), true), None, "`{status}` is a press that went out and is not proved");
    }
    assert_eq!(outcome(&json!({ "ok": true, "reason": "" }), true), None, "a step with no word of what the look after it came to is not proved");
    assert_eq!(outcome(&step("changed"), false), None, "an answer of a press that was never asked of the window proves nothing");

    let refused = |code: &str| json!({ "ok": false, "reason": "no", "evidence": { "code": code } });
    assert_eq!(outcome(&refused("no_match"), false), Some(false), "a title that names no button, before the window was asked");
    assert_eq!(outcome(&refused("cancelled"), false), Some(false), "words that were taken back");
    for code in ["failed", "needs_approval", "denied", "stale", "protected", "paused", "wrong_lease", "unbound"] {
        assert_eq!(outcome(&refused(code), true), Some(false), "`{code}` is a refusal of a press that was not made");
    }
    assert_eq!(outcome(&refused("window_gone"), true), None, "a window that is gone may have been closed by the press itself");
    let lapsed = json!({ "ok": false, "reason": "the lease ended", "evidence": { "code": "revoked", "sent": true } });
    assert_eq!(outcome(&lapsed, true), None, "a step that went out and whose window was not checked after it is not a refusal");
    assert_eq!(outcome(&json!({ "ok": false, "reason": "no" }), true), None, "a refusal with no word of why is not told apart from the rest");
    assert_eq!(outcome(&json!("not an answer"), true), None, "what is not an answer, after the window was asked, is not told");
    assert_eq!(outcome(&json!("not an answer"), false), Some(false), "and before it was asked, nothing was pressed");
}

#[test]
fn coverage_requires_a_dispatched_unsent_refusal_under_the_original_grant() {
    let (app, mark) = working(covered());
    let ask = |owner: &str, lease: &str| press_result(owner, lease, TITLE, &free());
    assert_eq!(ask("elsewhere", &mark), Ok(Some(false)));
    assert_eq!(ask(THREAD, &format!("{mark}-old")), Ok(Some(false)));
    assert!(app.acts_made().is_empty());
    assert!(ask(THREAD, &mark).is_err());
    assert_eq!(app.acts_made().len(), 1);
    app.agent_is_told_but_not_settled(THREAD, "codex");
    assert_eq!(ask(THREAD, &mark), Ok(Some(false)));
    app.settle();
    assert_eq!(app.acts_made().len(), 1);
}

#[test]
fn the_reason_is_never_read_from_platform_prose_or_an_uncertain_dispatch() {
    use super::spoken_press::result;
    let mut reply = json!({"ok":false, "reason":"occluded", "evidence":{"code":"failed"}});
    assert_eq!(result(&reply, true), Ok(Some(false)));
    reply["evidence"]["code"] = json!(Code::Occluded.word());
    assert_eq!(result(&reply, false), Ok(Some(false)));
    reply["evidence"]["sent"] = json!(true);
    assert_eq!(result(&reply, true), Ok(None));
    reply["evidence"]["sent"] = json!(false);
    reply["evidence"]["result"] = json!({"status":"changed"});
    assert_eq!(result(&reply, true), Ok(None));
    reply["ok"] = json!(true);
    assert_eq!(result(&reply, true), Ok(None));
}

#[test]
fn a_window_handoff_stops_at_coverage_and_never_follows_a_new_lease() {
    use crate::screen::attended::SpokenResult;
    let (app, mark) = working(covered());
    let ask = |cancelled| window_handoff(THREAD, &mark, &format!("Press button {TITLE}"), Arc::new(AtomicBool::new(cancelled)), None);
    assert!(ask(true).is_none());
    assert!(app.acts_made().is_empty());
    assert_eq!(ask(false), Some(SpokenResult::Covered(0)));
    assert_eq!(app.acts_made().len(), 1);
    app.stop();
    assert!(ask(false).is_none());
    app.go(THREAD);
    app.press(ui::Intent::Access(ui::Reach::Work));
    assert_ne!(app.mark(THREAD).as_deref(), Some(mark.as_str()));
    assert!(ask(false).is_none());
    assert_eq!(app.acts_made().len(), 1);
}

#[test]
fn the_tool_reports_coverage_and_does_not_repeat_a_failed_dispatch() {
    let (app, _) = working(covered());
    assert!(app.lists_the_tool());
    let ask = || app.calls(json!({ "op": "act", "button": TITLE }));
    let (reply, failed) = ask();
    assert!(failed && reply["ok"] == false);
    assert_eq!(reply["evidence"]["code"], Code::Occluded.word());
    assert_eq!(app.acts_made().len(), 1);
    assert!(ask().1);
    assert_eq!(app.acts_made().len(), 1);
}

#[test]
fn the_handoff_preserves_the_verified_prefix_and_drops_the_unreached_tail() {
    use crate::screen::attended::SpokenResult;
    let changed = AtomicBool::new(false);
    let machine = showing(move |request, answer| {
        if request["op"] == "preview" && changed.load(Ordering::Acquire) {
            answer["tree"] = json!(OUTLINE.replace(TITLE, "Outline"));
            answer["evidence"]["frame"] = json!("f2.0");
            answer["evidence"]["element"]["label"] = json!("Outline");
        }
        if request["op"] == "act" && changed.swap(true, Ordering::AcqRel) {
            *answer = json!({"ok":false, "evidence":{"state":"running", "code":"occluded"}});
        }
    });
    let (app, mark) = working(machine);
    let words = format!("Press button {TITLE} then press button Outline then press button Zoom");
    let result = window_handoff(THREAD, &mark, &words, Arc::new(free()), None);
    assert_eq!(result, Some(SpokenResult::Covered(1)));
    assert_eq!(app.acts_made().len(), 2);
}
