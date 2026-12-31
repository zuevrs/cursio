//! The recovery that a person lives through when the window an agent works changes under its hand, from the screen button to the next build, as ONE story over the whole chain: the strip,
//! the station, the bridge, the controller, the Mac's words, the real adapter of the agent and the command's own relay, over a platform that has three builds of one program on it (`builds`),
//! each put somewhere else on the screen, and a second Thread with an agent of its own. The person shares a window for a look and the agent points; it asks to work and the person is asked;
//! the window it was asked about goes, or draws something else, while the question waits; the person chooses again and gives the right to work again, on purpose; the agent is asked about a step
//! that cannot be taken back; the person's hands take the window and then both Escapes end it; the program is built once more, and the agent repeats what it did from what it kept, with a look
//! and a yes of the person for each thing that cannot be taken back. What is shown at every turn is what the person has on the strip, and what is pressed is what reached "the screen".
//!
//! The test after the story takes the part of it that is the person's own, and nothing else: no share before the Go, the right to work and the yes to one step given on purpose, and a yes that was
//! given and not used, which lets no call of the agent through between the stop and the close of the share and is not there for the next Go.
//!
//! What this does not reach: a window, the keyboard and the mouse of this Mac, the Mac's own adapter, the system's count of the two Escapes, the person's permissions and a real agent. The
//! platform here answers in the Mac's words and keeps what it was pressed to do; every claim about input is a claim about what was asked of it.

use super::*;

/// The notes window of the first build: three buttons, one of which cannot be taken back.
fn notes_a() -> Build {
    Build { id: 7, window: "w-a", generation: "g-a", drawn: vec![("AXButton", "Save"), ("AXButton", "Delete"), ("AXButton", "Cancel")] }
}

/// The next build: a window of its own, with the buttons in another order.
fn notes_b() -> Build {
    Build { id: 9, window: "w-b", generation: "g-b", drawn: vec![("AXButton", "Cancel"), ("AXButton", "Delete"), ("AXButton", "Save")] }
}

/// The build after that: another window again, and the buttons in a third order.
fn notes_c() -> Build {
    Build { id: 11, window: "w-c", generation: "g-c", drawn: vec![("AXButton", "Cancel"), ("AXButton", "Save"), ("AXButton", "Delete")] }
}

/// The station over the three builds, each put at a place of its own on the screen, and two Threads that each have an agent and a person at them. The person is at the first.
fn desk() -> Fixture {
    let fx = fixture_over(Builds::of(vec![notes_a(), notes_b(), notes_c()]));
    fx.screen.put("w-a", (100.0, 100.0));
    fx.screen.put("w-b", (300.0, 80.0));
    fx.screen.put("w-c", (500.0, 260.0));
    fx.thread(THREAD);
    fx.thread(OTHER);
    fx.station.select(Some(THREAD));
    fx
}

fn delete() -> Value {
    json!({ "role": "AXButton", "name": "Delete" })
}

fn press() -> Value {
    json!({ "kind": "press" })
}

/// What the strip shows of the share that goes on, if one does.
fn live(fx: &Fixture) -> Option<ui::Live> {
    fx.strip.0.locked().live().cloned()
}

/// How the share that the strip shows as over came to be over.
fn how_it_ended(fx: &Fixture) -> Option<ui::EndWhy> {
    match fx.strip.0.locked().step() {
        ui::Step::Ended(ended) => Some(ended.why.clone()),
        _ => None,
    }
}

/// The ring that the strip puts over what the agent pointed at, as the person sees it: what it is called and where on the screen it is.
fn ring(fx: &Fixture) -> Option<(String, ui::Rect)> {
    live(fx).and_then(|live| live.marking).map(|mark| (mark.label, mark.rect))
}

/// The agent points at the button called `name`, in the frame it looked at.
fn points_at(fx: &Fixture, frame: &Value, name: &str) -> (Value, bool) {
    fx.say(IN_THREAD, json!({ "op": "show", "frame": frame, "selector": { "role": "AXButton", "name": name } }))
}

/// The agent of the other Thread asks of the window, in each way there is: it is told that nothing is connected, and nothing of the share is in what it is told.
fn the_other_thread_is_told_nothing(fx: &Fixture) {
    let asked = fx.screen.asked.locked().len();
    for call in [preview(), replay(), json!({ "op": "show", "frame": "f1.0", "selector": delete() }), json!({ "op": "act", "frame": "f1.0", "selector": delete(), "action": press() })] {
        let (said, was_error) = fx.say(IN_OTHER, call.clone());
        assert!(was_error && code(&said) == "not_connected", "{call}: {said}");
        let text = said.to_string();
        for never in ["\"result\"", "\"earlier\"", "\"tree\"", "\"recipe\""] {
            assert!(!text.contains(never), "{call}: {text}");
        }
    }
    assert_eq!(fx.screen.asked.locked().len(), asked, "the other Thread's agent reached nothing of the platform");
}

/// What was told of one step, as the agent reads it: the one result that the answer to it carries, and no other.
fn the_result_of(done: &Value) -> &Value {
    assert!(done["evidence"]["result"].is_object(), "the answer to a step that was made tells what it came to: {done}");
    &done["evidence"]["result"]
}

/// Runs the jobs that wait now and none that they give. The person's stop is a job that takes the lease back, and it gives the job that closes the assembly: running only the first leaves the stop
/// carried out and the close not, which is what a call that comes in between finds, for each job runs on a thread of its own in the app.
fn run_only_what_waits(fx: &Fixture) {
    let jobs: Vec<_> = std::mem::take(&mut *fx.queue.locked());
    for job in jobs {
        job();
    }
}

/// How many looks, pointings and steps were asked of the platform after it had been asked `before` things: what reaches the window, of which a stop and a close send none.
fn window_calls_since(fx: &Fixture, before: usize) -> usize {
    fx.screen.asked.locked().iter().skip(before).filter(|request| matches!(request["op"].as_str(), Some("preview" | "show" | "act"))).count()
}

#[test]
fn from_the_screen_button_to_the_next_build_nothing_old_is_kept_and_every_new_yes_is_asked_for_and_the_other_thread_is_told_nothing() {
    let fx = desk();

    // 1. The screen button and a share for a look: the agent looks and points, and the person is shown the ring at the place the element has on the screen. Nothing is pressed.
    fx.go(THREAD, window_of(7));
    assert_eq!(live(&fx).map(|live| live.reach), Some(ui::Reach::Look), "the first yes is for a look and no more");
    assert_eq!(fx.screen.arms.locked().last().cloned(), Some(("w-a".to_string(), false)), "the platform was told to look only");
    let first_look = fx.look(IN_THREAD);
    let (pointed, was_error) = points_at(&fx, &first_look["frame"], "Delete");
    assert!(!was_error, "{pointed}");
    assert_eq!(ring(&fx), Some(("Delete".to_string(), ui::Rect::new(110.0, 190.0, 80.0, 24.0))), "the ring is over the button where it is on the screen");
    assert!(fx.screen.pressed().is_empty(), "pointing is no input");
    // The person cannot give this window to the other Thread's agent, and its agent is told nothing.
    let busy = fx.strip.0.locked().choose(OTHER, ui::Recipient { agent: "Claude".to_string(), computer: None }, window_of(7), ui::Asked::Person);
    assert_eq!(busy, Err(ui::Cannot::Busy), "there is one share, and it is the first Thread's");
    the_other_thread_is_told_nothing(&fx);

    // 2. The agent asks to press: the window was given for a look, so the person is asked whether it may work it. That question is what waits.
    let (viewing, was_error) = fx.presses(IN_THREAD, &first_look["frame"], "Delete");
    assert!(was_error && code(&viewing) == "view_only", "{viewing}");
    let waiting = fx.question().expect("the person is asked whether the agent may work the window");
    assert!(matches!(waiting.kind, ui::AskKind::Work), "{waiting:?}");
    assert!(fx.screen.pressed().is_empty());

    // 3. The target changes while the question waits: the program is built again, and the window it was about is gone. The agent that asks next is told so; the share and its question are over,
    // and a press of the old Allow, which is all the person has left of it, asks nothing of anybody.
    fx.screen.quits("w-a");
    let (gone, was_error) = fx.say(IN_THREAD, preview());
    assert!(was_error && code(&gone) == "window_gone", "{gone}");
    fx.settle();
    assert!(!fx.station.is_open());
    assert_eq!(how_it_ended(&fx), Some(ui::EndWhy::WindowGone), "the person is told that the window went");
    assert!(live(&fx).is_none() && ring(&fx).is_none(), "no ring and no question are left of a window that is gone");
    assert!(fx.strip.0.locked().intend(ui::Intent::Allow(waiting.id)).is_none(), "the old Allow is no yes to anything");
    for call in [preview(), json!({ "op": "act", "frame": first_look["frame"], "selector": delete(), "action": press() })] {
        let (closed, was_error) = fx.say(IN_THREAD, call);
        assert!(was_error && code(&closed) == "not_connected", "{closed}");
    }
    assert!(fx.screen.pressed().is_empty(), "nothing was pressed in the window that went, and nothing in any other");
    the_other_thread_is_told_nothing(&fx);

    // 4. The person chooses the window of the next build, for a look again. What the agent held of the first is nothing to it: its look is old, and it is asked afresh whether it may work.
    fx.go(THREAD, window_of(9));
    assert_eq!(fx.screen.arms.locked().last().cloned(), Some(("w-b".to_string(), false)), "the platform was told to look only, as for any first share");
    assert_eq!(live(&fx).map(|live| (live.reach, live.marking, live.asking)), Some((ui::Reach::Look, None, None)), "no ring and no question came over from the share before");
    let second_look = fx.look(IN_THREAD);
    assert_eq!(second_look["window"], "w-b");
    assert_ne!(second_look["frame"], first_look["frame"]);
    let (old, was_error) = fx.presses(IN_THREAD, &first_look["frame"], "Delete");
    assert!(was_error && code(&old) == "look_first", "{old}");
    let (viewing, was_error) = fx.presses(IN_THREAD, &second_look["frame"], "Delete");
    assert!(was_error && code(&viewing) == "view_only", "{viewing}");
    let asked_again = fx.question().expect("the person is asked again, for this window");
    assert!(matches!(asked_again.kind, ui::AskKind::Work), "{asked_again:?}");
    assert_ne!(asked_again.id, waiting.id, "it is a question of its own");

    // 5. The person gives the right to work, on purpose. It is a new lease: what the agent looked at before it is not what it holds, and the yes is for no step in particular.
    fx.answers(true);
    assert_eq!(fx.screen.arms.locked().last().cloned(), Some(("w-b".to_string(), true)), "the platform is told that it may act only after this yes");
    assert_eq!(live(&fx).map(|live| live.reach), Some(ui::Reach::Work));
    let (blind, was_error) = fx.presses(IN_THREAD, &second_look["frame"], "Delete");
    assert!(was_error && code(&blind) == "stale", "{blind}");
    assert!(fx.screen.pressed().is_empty(), "a yes to work the window is no yes to a step");

    // 6. A step that cannot be taken back is asked of the person. The window draws something else while the question waits: the question is of a screen that is not there any more, so it is
    // not left standing, and the yes the person might still press for it is no yes to the screen that is there.
    let third_look = fx.look(IN_THREAD);
    let (asked, was_error) = fx.acts(IN_THREAD, &third_look["frame"], delete(), press());
    assert!(was_error && code(&asked) == "needs_approval", "{asked}");
    let old_question = fx.question().expect("the person is asked about the step");
    assert!(matches!(old_question.kind, ui::AskKind::Risky(ui::Risk::Delete)), "{old_question:?}");
    fx.screen.redraws("w-b", vec![("AXButton", "Cancel"), ("AXButton", "Archive"), ("AXButton", "Delete"), ("AXButton", "Save")]);
    let fourth_look = fx.look(IN_THREAD);
    assert_ne!(fourth_look["frame"], third_look["frame"], "the window is another look now");
    assert!(fx.question().is_none(), "the question about the screen as it was is not asked of the person any more");
    fx.station.request(ui::Request::Answer { ask: old_question.id, allow: true });
    fx.settle();
    let (again, was_error) = fx.acts(IN_THREAD, &fourth_look["frame"], delete(), press());
    assert!(was_error && code(&again) == "needs_approval", "a yes that came late is no yes to the screen that is there: {again}");
    assert!(fx.screen.pressed().is_empty(), "nothing was pressed on the yes for the screen that was");
    let new_question = fx.question().expect("the person is asked about the screen as it is now");
    assert_ne!(new_question.id, old_question.id);

    // 7. The person says yes to this one, and it is made once, and the agent is told what it came to, once. The yes is used up.
    fx.answers(true);
    let (done, was_error) = fx.acts(IN_THREAD, &fourth_look["frame"], delete(), press());
    assert!(!was_error, "{done}");
    assert_eq!(fx.screen.pressed(), ["w-b Delete"]);
    assert_eq!(the_result_of(&done)["target"]["name"], "Delete");
    let (next, _) = fx.say(IN_THREAD, preview());
    assert!(next["evidence"].get("result").is_none() && next["evidence"].get("earlier").is_none(), "the result of a step is told with that step and not again: {next}");
    the_other_thread_is_told_nothing(&fx);
    let recipe = fx.recipe(IN_THREAD);
    assert_eq!(recipe["steps"].as_array().map(Vec::len), Some(1), "{recipe}");

    // 8. The agent asks about the step once more. While the person is asked, their hands take the window: the question goes, the step is not made, and it is not made when they let go either,
    // since what the agent looked at was the screen as it was before their hands were on it.
    let fifth_look = fx.look(IN_THREAD);
    let (asked, was_error) = fx.acts(IN_THREAD, &fifth_look["frame"], delete(), press());
    assert!(was_error && code(&asked) == "needs_approval", "the yes of before is used up: {asked}");
    assert!(fx.question().is_some());
    fx.screen.stands(Standing::Paused(PausedBy::Manual));
    fx.station.poll();
    assert_eq!(live(&fx).map(|live| (live.paused, live.asking)), Some((Some(ui::PauseWhy::Typing), None)), "the person's hands hold the share back, and what was asked is dropped");
    let (held, was_error) = fx.acts(IN_THREAD, &fifth_look["frame"], delete(), press());
    assert!(was_error && code(&held) == "paused", "{held}");
    let (held, was_error) = fx.say(IN_THREAD, preview());
    assert!(was_error && code(&held) == "paused", "{held}");
    assert_eq!(fx.screen.pressed(), ["w-b Delete"], "nothing was pressed while the person's hands were on the window");
    fx.screen.stands(Standing::Running);
    fx.press(ui::Intent::Resume);
    // Pausing forgets the pre-pause frame (`look_first` / `stale_frame`), so the agent must preview again before acting.
    let (blind, was_error) = fx.acts(IN_THREAD, &fifth_look["frame"], delete(), press());
    assert!(was_error && code(&blind) == "look_first", "the agent looks again before it does anything: {blind}");

    // 9. Both Escapes: the platform says that the person took the window back. The share is over, and said to be over by the keys; every call of the agent that follows is refused where it
    // comes in, and nothing more is asked of the platform for it.
    fx.screen.stands(Standing::Escaped);
    fx.station.poll();
    fx.settle();
    assert_eq!(how_it_ended(&fx), Some(ui::EndWhy::DoubleEscape));
    assert!(!fx.station.is_open());
    let (pressed, asked) = (fx.screen.pressed(), fx.screen.asked.locked().len());
    for call in [preview(), replay(), json!({ "op": "act", "frame": fifth_look["frame"], "selector": delete(), "action": press() }), json!({ "op": "show", "frame": fifth_look["frame"], "selector": delete() })] {
        let (closed, was_error) = fx.say(IN_THREAD, call.clone());
        assert!(was_error && code(&closed) == "not_connected", "{call}: {closed}");
    }
    assert_eq!((fx.screen.pressed(), fx.screen.asked.locked().len()), (pressed, asked), "no input and no look was asked of the window after the stop");
    the_other_thread_is_told_nothing(&fx);

    // 10. The program is built again: another window, another place on the screen, another order. The person shares it, and the agent repeats what it did from the steps it kept, each after a look
    // of its own at what is there. It is asked again whether it may work, and again about the step that cannot be taken back.
    fx.screen.quits("w-b");
    fx.go(THREAD, window_of(11));
    let new_look = fx.look(IN_THREAD);
    assert_eq!((new_look["window"].as_str(), new_look["generation"].as_str()), (Some("w-c"), Some("g-c")));
    assert!(![&first_look["frame"], &second_look["frame"], &fourth_look["frame"], &fifth_look["frame"]].contains(&&new_look["frame"]), "a frame of an earlier build is not one of this");
    let (pointed, was_error) = points_at(&fx, &new_look["frame"], "Delete");
    assert!(!was_error, "{pointed}");
    assert_eq!(ring(&fx), Some(("Delete".to_string(), ui::Rect::new(510.0, 380.0, 80.0, 24.0))), "the ring is over the button where this build has it on the screen, not where the first did");
    let steps = recipe["steps"].as_array().expect("the agent kept its recipe").clone();
    let (viewing, was_error) = fx.does(IN_THREAD, &new_look["frame"], &steps[0]);
    assert!(was_error && code(&viewing) == "view_only", "{viewing}");
    fx.answers(true);
    let new_look = fx.look(IN_THREAD);
    let (asked, was_error) = fx.does(IN_THREAD, &new_look["frame"], &steps[0]);
    assert!(was_error && code(&asked) == "needs_approval", "the yes of the first build was for that one: {asked}");
    assert_eq!(fx.screen.pressed(), ["w-b Delete"], "the repeat has made nothing yet");
    fx.answers(true);
    let (done, was_error) = fx.does(IN_THREAD, &new_look["frame"], &steps[0]);
    assert!(!was_error, "{done}");
    assert_eq!(fx.screen.pressed(), ["w-b Delete", "w-c Delete"], "one press in each build, and the second after its own yes");
    let act = fx.screen.asked.locked().iter().rev().find(|request| request["op"] == "act").cloned().expect("the platform was asked to press");
    assert_eq!(act["selector"], json!({ "ref": 4 }), "the new build's own number for the button");
    assert_eq!(the_result_of(&done)["target"]["name"], "Delete");

    // 11. In the end the other Thread has been told nothing, and the person's Stop ends the last share and leaves no way in.
    the_other_thread_is_told_nothing(&fx);
    fx.press(ui::Intent::Stop);
    let pressed = fx.screen.pressed();
    let (closed, was_error) = fx.does(IN_THREAD, &new_look["frame"], &steps[0]);
    assert!(was_error && code(&closed) == "not_connected", "{closed}");
    assert_eq!(fx.screen.pressed(), pressed, "no input after the stop");
}

#[test]
fn a_late_yes_for_a_step_that_was_asked_on_a_screen_that_has_changed_is_no_yes_to_the_screen_that_is_there() {
    let fx = desk();
    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    let before = fx.look(IN_THREAD);
    let (asked, was_error) = fx.acts(IN_THREAD, &before["frame"], delete(), press());
    assert!(was_error && code(&asked) == "needs_approval", "{asked}");
    let old = fx.question().expect("the person is asked");

    // The window draws something else, and the agent looks again. The person's press of Allow still comes, as one that was on its way does.
    fx.screen.redraws("w-a", vec![("AXButton", "Save"), ("AXButton", "Archive"), ("AXButton", "Delete"), ("AXButton", "Cancel")]);
    let after = fx.look(IN_THREAD);
    assert_ne!(after["frame"], before["frame"]);
    assert!(fx.question().is_none(), "the person is not left to answer about a screen that is gone");
    fx.station.request(ui::Request::Answer { ask: old.id, allow: true });
    fx.settle();

    // The agent asks about the same step on the screen that is there: the person is asked, and the press waits for that.
    let (again, was_error) = fx.acts(IN_THREAD, &after["frame"], delete(), press());
    assert!(was_error && code(&again) == "needs_approval", "{again}");
    assert!(fx.screen.pressed().is_empty());
    let new = fx.question().expect("asked again");
    assert_ne!(new.id, old.id);
    // And that yes is used on this step once: the same step on the next look is asked about again.
    fx.answers(true);
    let (done, was_error) = fx.acts(IN_THREAD, &after["frame"], delete(), press());
    assert!(!was_error, "{done}");
    let next = fx.look(IN_THREAD);
    let (twice, was_error) = fx.acts(IN_THREAD, &next["frame"], delete(), press());
    assert!(was_error && code(&twice) == "needs_approval", "{twice}");
    assert_eq!(fx.screen.pressed(), ["w-a Delete"]);
}

#[test]
fn a_ring_is_over_the_place_the_element_has_when_it_is_pointed_at_and_not_over_the_place_it_had() {
    let fx = desk();
    fx.go(THREAD, window_of(7));
    let look = fx.look(IN_THREAD);
    let (pointed, was_error) = points_at(&fx, &look["frame"], "Delete");
    assert!(!was_error, "{pointed}");
    assert_eq!(ring(&fx), Some(("Delete".to_string(), ui::Rect::new(110.0, 190.0, 80.0, 24.0))));

    // The window is put elsewhere on the screen by anything but the person's hands: what it draws is the same, so the look is the same one, and the point that follows is rung where the
    // button is now.
    fx.screen.put("w-a", (400.0, 300.0));
    let (pointed, was_error) = points_at(&fx, &look["frame"], "Delete");
    assert!(!was_error, "{pointed}");
    assert_eq!(ring(&fx), Some(("Delete".to_string(), ui::Rect::new(410.0, 390.0, 80.0, 24.0))), "the ring follows the element to the place it has now");

    // The window draws something else, and the agent that points again at what it saw is told that it is not as it was: the ring that stands was drawn for a screen that is not there, and
    // is not left over what is there in its place. A look rings nothing; the point that follows it rings the place the element has now.
    fx.screen.redraws("w-a", vec![("AXButton", "Archive"), ("AXButton", "Save"), ("AXButton", "Delete"), ("AXButton", "Cancel")]);
    let (old, was_error) = points_at(&fx, &look["frame"], "Delete");
    assert!(was_error && code(&old) == "stale", "{old}");
    assert_eq!(ring(&fx), None, "a ring is for the screen it was drawn for");
    let changed = fx.look(IN_THREAD);
    assert_ne!(changed["frame"], look["frame"]);
    assert_eq!(ring(&fx), None, "a look does not bring a ring back");
    let (pointed, was_error) = points_at(&fx, &changed["frame"], "Delete");
    assert!(!was_error, "{pointed}");
    assert_eq!(ring(&fx), Some(("Delete".to_string(), ui::Rect::new(410.0, 420.0, 80.0, 24.0))), "the place the button has in the layout that is there");
    assert!(fx.screen.pressed().is_empty());
}

#[test]
fn a_question_about_one_thing_is_taken_back_when_the_agent_asks_about_another_and_a_yes_for_the_first_is_no_yes_for_the_second() {
    let fx = desk();
    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    fx.screen.redraws("w-a", vec![("AXButton", "Save"), ("AXButton", "Delete"), ("AXButton", "Send")]);
    let look = fx.look(IN_THREAD);
    let send = json!({ "role": "AXButton", "name": "Send" });
    let (asked, was_error) = fx.acts(IN_THREAD, &look["frame"], delete(), press());
    assert!(was_error && code(&asked) == "needs_approval", "{asked}");
    let first = fx.question().expect("the person is asked about the first thing");
    assert!(matches!(first.kind, ui::AskKind::Risky(ui::Risk::Delete)), "{first:?}");

    // The agent turns to another thing that cannot be taken back: the person is asked about that and about nothing else, and the first question is not left standing beside it.
    let (asked, was_error) = fx.acts(IN_THREAD, &look["frame"], send.clone(), press());
    assert!(was_error && code(&asked) == "needs_approval", "{asked}");
    let second = fx.question().expect("the person is asked about the other thing");
    assert!(matches!(second.kind, ui::AskKind::Risky(ui::Risk::Send)), "{second:?}");
    assert_ne!(second.id, first.id);

    // A press of the first Allow, which was on its way, is no yes to anything: the second question stands, and nothing is pressed.
    fx.station.request(ui::Request::Answer { ask: first.id, allow: true });
    fx.settle();
    assert_eq!(fx.question().map(|ask| ask.id), Some(second.id), "the question that is asked is still the second");
    assert!(fx.screen.pressed().is_empty());

    // The yes that the person gives is for the thing they were asked about and for no other: the first thing is asked about again, as it never was said yes to.
    fx.answers(true);
    let (done, was_error) = fx.acts(IN_THREAD, &look["frame"], send, press());
    assert!(!was_error, "{done}");
    assert_eq!(fx.screen.pressed(), ["w-a Send"]);
    assert_eq!(the_result_of(&done)["target"]["name"], "Send");
    let next = fx.look(IN_THREAD);
    let (again, was_error) = fx.acts(IN_THREAD, &next["frame"], delete(), press());
    assert!(was_error && code(&again) == "needs_approval", "the yes for the other thing was no yes for this: {again}");
    assert_eq!(fx.screen.pressed(), ["w-a Send"]);
    the_other_thread_is_told_nothing(&fx);
}

#[test]
fn a_stop_while_the_person_is_asked_leaves_nothing_of_the_question_for_the_window_that_is_chosen_next() {
    let fx = desk();
    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    let before = fx.look(IN_THREAD);
    let (asked, was_error) = fx.acts(IN_THREAD, &before["frame"], delete(), press());
    assert!(was_error && code(&asked) == "needs_approval", "{asked}");
    let old = fx.question().expect("the person is asked");

    // The person stops the share instead of answering. The Allow that was on its way finds nothing, and the agent that asks again is told that nothing is connected.
    fx.press(ui::Intent::Stop);
    assert!(!fx.station.is_open() && live(&fx).is_none());
    fx.station.request(ui::Request::Answer { ask: old.id, allow: true });
    fx.settle();
    let (closed, was_error) = fx.acts(IN_THREAD, &before["frame"], delete(), press());
    assert!(was_error && code(&closed) == "not_connected", "{closed}");
    assert!(fx.screen.pressed().is_empty());

    // The person chooses the next build's window instead and gives it for work. The look of the first is no look of this, the step is asked about afresh, the yes that was on its way is
    // still no yes, and the one that is given now is for this window.
    fx.go(THREAD, window_of(9));
    fx.work(window_of(9));
    let next = fx.look(IN_THREAD);
    assert_eq!(next["window"], "w-b");
    let (old_look, was_error) = fx.acts(IN_THREAD, &before["frame"], delete(), press());
    assert!(was_error && code(&old_look) == "look_first", "{old_look}");
    let (asked, was_error) = fx.acts(IN_THREAD, &next["frame"], delete(), press());
    assert!(was_error && code(&asked) == "needs_approval", "{asked}");
    let new = fx.question().expect("the person is asked about this window");
    assert_ne!(new.id, old.id);
    fx.station.request(ui::Request::Answer { ask: old.id, allow: true });
    fx.settle();
    assert_eq!(fx.question().map(|ask| ask.id), Some(new.id), "the question that is asked is the new one");
    assert!(fx.screen.pressed().is_empty());
    fx.answers(true);
    let (done, was_error) = fx.acts(IN_THREAD, &next["frame"], delete(), press());
    assert!(!was_error, "{done}");
    assert_eq!(fx.screen.pressed(), ["w-b Delete"], "one press, in the window that was chosen, after its own yes");
    the_other_thread_is_told_nothing(&fx);
}

#[test]
fn a_yes_that_was_given_and_not_used_lets_no_late_call_through_between_the_stop_and_the_close_and_is_not_there_for_the_next_go() {
    let fx = desk();

    // 1. Nothing is lent before the person's Go, whatever the agent calls: it is told that nothing is connected, the person is shown and asked nothing for it, and the window is not touched.
    for call in [preview(), json!({ "op": "act", "frame": "f1.0", "selector": delete(), "action": press() })] {
        let (said, was_error) = fx.say(IN_THREAD, call.clone());
        assert!(was_error && code(&said) == "not_connected", "{call}: {said}");
    }
    assert!(window_calls_since(&fx, 0) == 0 && fx.screen.arms.locked().is_empty() && fx.screen.pressed().is_empty(), "the window was not touched");
    let idle = matches!(fx.strip.0.locked().step(), ui::Step::Idle);
    assert!(idle && fx.question().is_none(), "and nothing was shown or asked");

    // 2. The person's Go lends the window for a look. A press under it is refused and asks the person for the right to work, which is theirs to give: until they give it nothing is armed to
    // act and nothing is pressed.
    fx.go(THREAD, window_of(7));
    let tree = fx.look(IN_THREAD);
    let (viewing, was_error) = fx.presses(IN_THREAD, &tree["frame"], "Delete");
    assert!(was_error && code(&viewing) == "view_only", "{viewing}");
    assert!(matches!(fx.question().map(|ask| ask.kind), Some(ui::AskKind::Work)));
    assert!(fx.screen.arms.locked().iter().all(|(_, acts)| !acts), "the platform was armed for a look and for nothing else");
    assert!(fx.screen.pressed().is_empty());

    // 3. The person gives it, on purpose. The agent looks again and asks to press what cannot be taken back: the person is asked about that one thing, by its name, and nothing is pressed.
    fx.answers(true);
    assert_eq!(fx.screen.arms.locked().last().cloned(), Some(("w-a".to_string(), true)));
    let frame = fx.look(IN_THREAD)["frame"].clone();
    let (waits, was_error) = fx.presses(IN_THREAD, &frame, "Delete");
    assert!(was_error && code(&waits) == "needs_approval", "{waits}");
    let asked = fx.question().expect("the person is asked about the step");
    assert!(matches!(asked.kind, ui::AskKind::Risky(ui::Risk::Delete)), "{asked:?}");
    assert_eq!(asked.target.label, "Delete", "the question names the one thing that it is about");
    assert!(fx.screen.pressed().is_empty());

    // 4. The person says yes to that, and nothing is pressed on it: the yes waits for the agent to ask again. Then the person presses Stop, and the strip shows the end at once. What ends the share
    // is two jobs, the lease being taken back and the assembly being closed after it, and in the app each runs on a thread of its own. Only the first is run here, so that what a late call
    // finds between the two is seen: the yes that was given and the frame that it was asked on are all that the agent has, and it is refused, and nothing of the window is in the refusal.
    fx.answers(true);
    assert!(fx.screen.pressed().is_empty(), "a yes is no press");
    let stop = fx.strip.0.locked().intend(ui::Intent::Stop).expect("a stop asks");
    assert_eq!(how_it_ended(&fx), Some(ui::EndWhy::Person), "the person is shown the end at once");
    fx.station.request(stop);
    run_only_what_waits(&fx);
    let asked_before = fx.screen.asked.locked().len();
    let (late, was_error) = fx.presses(IN_THREAD, &frame, "Delete");
    assert!(was_error, "the late press is refused: {late}");
    assert!(late["evidence"].get("result").is_none() && late.get("tree").is_none(), "and nothing of the window is told with the refusal: {late}");
    assert_eq!((fx.screen.pressed().len(), window_calls_since(&fx, asked_before)), (0, 0), "no input reached the window");

    // 5. The assembly is closed after it: the same call is told that nothing is connected, and the window is asked nothing for it.
    fx.settle();
    assert!(!fx.station.is_open());
    let asked_after_the_close = fx.screen.asked.locked().len();
    let (closed, was_error) = fx.presses(IN_THREAD, &frame, "Delete");
    assert!(was_error && code(&closed) == "not_connected", "{closed}");
    assert_eq!((fx.screen.pressed().len(), window_calls_since(&fx, asked_after_the_close)), (0, 0), "the call was refused before the window");

    // 6. The next Go lends the same window for a look again, and the answer that was given before the stop is not there: the agent is refused a press under the look, the person gives the right
    // to work again, and the press of the same thing asks the person again. Nothing was pressed on the old yes.
    fx.go(THREAD, window_of(7));
    let tree = fx.look(IN_THREAD);
    let (viewing, was_error) = fx.presses(IN_THREAD, &tree["frame"], "Delete");
    assert!(was_error && code(&viewing) == "view_only", "{viewing}");
    fx.answers(true);
    let frame = fx.look(IN_THREAD)["frame"].clone();
    let (again, was_error) = fx.presses(IN_THREAD, &frame, "Delete");
    assert!(was_error && code(&again) == "needs_approval", "the yes that was given before the stop is not kept for this share: {again}");
    assert!(fx.screen.pressed().is_empty(), "nothing was pressed on it");
    fx.press(ui::Intent::Stop);
    assert!(!fx.station.is_open());
    the_other_thread_is_told_nothing(&fx);
}
