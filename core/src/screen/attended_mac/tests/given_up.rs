//! A picture that is being made is given up when what asked for it does not stand any more: the program that makes it is ended and waited for, and its file is taken away, before the adapter
//! is given back, and the agent is told that it was interrupted and is given nothing of the picture. The program is a real child process of the test's own (`capture::STAND_IN`: it writes part
//! of a picture and then takes its time, as far as the test goes for ever), so that what is proved is the ending of a process and not a flag. Every window, screen and person in these tests is
//! made up: nothing here runs the system's tool, captures anything, reads a real screen, starts an agent or touches the network.

use super::*;
use crate::testkit::scratch::Scratch;

/// What is done to the lease while the picture is being made, as the host or the person does it.
type Word = fn(&Stage, &Bound);

fn stop(stage: &Stage, _: &Bound) {
    stage.disarm();
}

fn replace(stage: &Stage, _: &Bound) {
    stage.disarm_to_replace();
}

fn take_back(stage: &Stage, _: &Bound) {
    stage.revoke();
}

fn pause(stage: &Stage, bound: &Bound) {
    stage.call(&staged_request(bound, "pause", json!({})));
}

fn words() -> [(&'static str, Word); 4] {
    [("a stop", stop), ("a window that takes its place", replace), ("the control taken back", take_back), ("a pause", pause)]
}

/// A lease on the made-up window, which shows nothing protected, and the look at it that the agent holds. The picture tool is the stand-in, which puts its files in `room`.
fn on_the_window(room: &Scratch) -> (Stage, Bound, String) {
    let stage = Stage::new();
    {
        let mut run = stage.run();
        run.1.trees.insert(STAGE_WINDOW, vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0))]);
        run.1.stand_in_in = Some(room.create().to_path_buf());
    }
    let bound = stage.pick(STAGE_WINDOW).expect("the window of the made-up app is picked");
    stage.arm(grant(&bound, true)).expect("armed");
    let look = stage.call(&staged_request(&bound, "preview", json!({})));
    assert_eq!(look["ok"], true, "{look}");
    let frame = look["evidence"]["frame"].as_str().expect("a frame").to_string();
    (stage, bound, frame)
}

/// Serves `ask` on a thread of its own, waits until the stand-in tool has written part of the picture into `file`, does `word` to the lease as the person does it, and gives the reply.
fn served_until(stage: &Stage, ask: &Value, file: &Path, word: impl FnOnce(), what: &str) -> Value {
    std::thread::scope(|scope| {
        let asking = scope.spawn(|| stage.call(ask));
        assert!(becomes(|| std::fs::metadata(file).is_ok_and(|made| made.len() > 0)), "{what}: the program began to write the picture");
        word();
        asking.join().expect("the ask was served")
    })
}

/// What holds when a picture was given up: the agent is told that it was interrupted and is given nothing of it, and the program was run, ended and waited for and its file taken away, all seen
/// before the adapter was given back to anyone else.
fn is_given_up(stage: &Stage, reply: &Value, what: &str) {
    assert_eq!((reply["ok"].clone(), code(reply)), (json!(false), "interrupted"), "{what}: {reply}");
    assert!(reply["evidence"].get("image").is_none() && reply.get("tree").is_none_or(Value::is_null), "{what}: {reply}");
    let left = stage.run().1.stand_in_left;
    assert_eq!(left, Some(capture::Left { started: true, process_gone: true, file_gone: true }), "{what}: the program was run, and it and its file were gone when the adapter was given back");
}

#[test]
fn a_picture_of_the_window_as_bytes_that_is_being_made_is_given_up_when_the_lease_changes_and_nothing_of_it_is_left_or_given() {
    for (what, word) in words() {
        let room = Scratch::new("given-up-bytes");
        let (stage, bound, frame) = on_the_window(&room);
        let ask = staged_request(&bound, "preview", json!({ "frame": frame, "image": { "max_side": 768, "max_bytes": 262_144 } }));
        let reply = served_until(&stage, &ask, &room.join("window.png"), || word(&stage, &bound), what);
        is_given_up(&stage, &reply, what);
        assert!(stage.run().1.last_png.is_none(), "{what}: no picture was made");
    }
}

#[test]
fn a_picture_of_the_window_that_is_kept_as_a_file_is_given_up_when_the_lease_changes_and_nothing_of_it_is_left_or_given() {
    for (what, word) in words() {
        let room = Scratch::new("given-up-file");
        let (stage, bound, frame) = on_the_window(&room);
        // The file of the first picture is named by the adapter in the folder of the pictures, which is the made-up Mac's own.
        let file = stage.run().1.pictures_in.join(format!("window-{STAGE_WINDOW}-1.png"));
        let ask = staged_request(&bound, "preview", json!({ "frame": frame, "image": true }));
        let reply = served_until(&stage, &ask, &file, || word(&stage, &bound), what);
        is_given_up(&stage, &reply, what);
        assert!(!reply.to_string().contains("window-41"), "{what}: nothing names a file: {reply}");
        assert!(!file.exists(), "{what}: the file is not there when it is looked for again");
    }
}

#[test]
fn a_picture_of_a_screen_that_is_being_made_is_given_up_when_the_lease_changes_and_nothing_of_it_is_left_or_given() {
    for (what, word) in words() {
        let room = Scratch::new("given-up-screen");
        let stage = Stage::new();
        // The person is shown the screen with a made-up picture, says yes, and a lease for it is armed: only then is the picture tool the stand-in.
        let bound = stage.pick_display(1).expect("the screen is there");
        let peek = stage.peek(1, true).expect("shown");
        let target = Target::Display { display: bound.window.clone(), generation: bound.generation.clone() };
        stage.arm(Grant { thread: "thread-1".into(), lease: "lease-1".into(), target, acts: false, seconds: 600 }).expect("armed");
        stage
            .confirm(ScreenYes { peek: peek.id.clone(), thread: "thread-1".into(), lease: "lease-1".into(), recipient: RECIPIENT.into() })
            .expect("the person said yes to the picture that was shown");
        stage.run().1.stand_in_in = Some(room.create().to_path_buf());
        let ask = |more: Value| {
            let mut request = json!({
                "v": 1, "op": "preview", "thread": "thread-1", "lease": "lease-1", "window": bound.window, "generation": bound.generation,
                "scope": "display", "recipient": RECIPIENT,
            });
            if let (Some(into), Some(from)) = (request.as_object_mut(), more.as_object()) {
                into.extend(from.clone());
            }
            request
        };
        let looked = stage.call(&ask(json!({})));
        assert_eq!(looked["ok"], true, "{what}: {looked}");
        let frame = looked["evidence"]["frame"].as_str().expect("a frame").to_string();
        let reply = served_until(&stage, &ask(json!({ "frame": frame, "image": { "max_side": 320 } })), &room.join("screen.png"), || word(&stage, &bound), what);
        is_given_up(&stage, &reply, what);
        assert!(["image", "masked", "agreed"].iter().all(|key| reply["evidence"].get(*key).is_none()), "{what}: {reply}");
    }
}

#[test]
fn a_picture_that_the_tool_could_not_make_for_another_reason_is_still_the_systems_failure_and_not_an_interruption() {
    // Nothing changed in the lease: a tool that fails is a failure of the platform, as it was, and the lease goes on.
    let mut rig = Rig::armed(true);
    a_canvas(&mut rig);
    rig.fixture.capture_fails = Some("the tool failed".into());
    let frame = rig.frame();
    let asked = rig.request("preview", json!({ "frame": frame, "image": { "max_side": 768, "max_bytes": 262_144 } }));
    let reply = rig.ask(asked);
    assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "platform"), "{reply}");
    assert_eq!(rig.session.state(), State::Running, "the lease goes on");
}
