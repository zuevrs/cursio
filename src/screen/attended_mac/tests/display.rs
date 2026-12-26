//! A whole screen is looked at only with the person's yes, given in steps that are each theirs: the warning, a picture for them alone, and
//! their yes to showing it to one agent in one Thread under one lease. A picture of it is a second ask, made after the yes, looked over
//! again before it is given, and given as bytes and nothing that names a file. Every screen, picture, key and person in these tests is made
//! up: nothing here captures anything, reads a real screen, starts an agent or touches the network.

use super::*;

/// A frame that no look ever gave.
const NEVER_GIVEN: &str = "f1.000000000000000000000000";

/// The reply gives no picture and no word that says one was checked.
fn no_picture_in(reply: &Value) {
    let evidence = &reply["evidence"];
    assert!(["image", "masked", "agreed"].iter().all(|key| evidence.get(*key).is_none()), "{reply}");
}

/// Whether the reply names a place on a disk, in any key or in any text of it: nothing that goes to an agent may.
fn names_a_file(value: &Value, folder: &Path) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(key, inner)| ["path", "file", "url", "uri"].contains(&key.as_str()) || names_a_file(inner, folder)),
        Value::Array(items) => items.iter().any(|item| names_a_file(item, folder)),
        Value::String(text) => text.contains(&*folder.to_string_lossy()) || text.contains(".png") || text.contains("cursio-attended"),
        _ => false,
    }
}

/// The bytes that a standard base64 text stands for, written out here so that what the adapter encodes is read back by something else.
fn unbase64(text: &str) -> Vec<u8> {
    let value = |letter: u8| match letter {
        b'A'..=b'Z' => letter - b'A',
        b'a'..=b'z' => letter - b'a' + 26,
        b'0'..=b'9' => letter - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => 255,
    };
    let mut out = Vec::new();
    for chunk in text.as_bytes().chunks(4) {
        let digits: Vec<u8> = chunk.iter().take_while(|letter| **letter != b'=').map(|letter| value(*letter)).collect();
        assert!(digits.iter().all(|digit| *digit != 255), "not base64: {text}");
        let group = digits.iter().enumerate().fold(0u32, |group, (at, digit)| group | u32::from(*digit) << (18 - 6 * at));
        let bytes = [(group >> 16) as u8, (group >> 8) as u8, group as u8];
        out.extend_from_slice(&bytes[..digits.len().saturating_sub(1)]);
    }
    out
}

/// The person's yes for the lease of the rigs, to the picture they were shown.
fn yes_to(peek: &str) -> ScreenYes {
    ScreenYes { peek: peek.into(), thread: "thread-1".into(), lease: "lease-1".into(), recipient: RECIPIENT.into() }
}

/// A lease on the first of two screens: the second is there to be shown, and to be told from the first.
fn on_two_screens() -> Rig {
    let mut fixture = Fixture::new();
    fixture.displays.push(Display { id: 2, x: 1440.0, y: 0.0, width: 1920.0, height: 1080.0, scale: 1.0 });
    let mut session = Session::new(Arc::new(Interlock::new()));
    let bound = bind_display_in(&fixture, 1).expect("the first screen is there");
    let target = Target::Display { display: bound.window.clone(), generation: bound.generation.clone() };
    let grant = Grant { thread: "thread-1".into(), lease: "lease-1".into(), target, acts: false, seconds: 600 };
    arm_in(&mut session, &mut fixture, grant).expect("armed");
    Rig { session, fixture, bound }
}

#[test]
fn a_screen_is_not_looked_at_until_the_person_said_yes_and_nothing_is_read_or_captured_before() {
    let mut rig = Rig::on_screen();
    let read_before = rig.fixture.displays_read.get();
    for ask in [
        json!({ "scope": "display" }),
        json!({ "scope": "display", "frame": NEVER_GIVEN, "image": true }),
        json!({ "scope": "display", "frame": NEVER_GIVEN, "image": { "max_side": 400, "max_bytes": 50_000 } }),
    ] {
        let reply = rig.ask(rig.request("preview", ask.clone()));
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "needs_approval"), "{ask}: {reply}");
        no_picture_in(&reply);
        assert!(reply["evidence"].get("display").is_none() && reply["evidence"].get("frame").is_none(), "{reply}");
    }
    assert_eq!(
        (rig.fixture.displays_read.get() - read_before, rig.fixture.secure_reads.get(), rig.fixture.pictures_taken, rig.fixture.windows_read.get()),
        (0, 0, 0, 0),
        "not even which screens there are was read"
    );
    // A picture that the person was shown is not their yes to showing it, and neither is a lease for the screen.
    let peek = peek_in(&mut rig.session, &mut rig.fixture, 1, true).expect("the person was shown the screen");
    let reply = rig.ask(rig.request("preview", json!({ "scope": "display" })));
    assert_eq!(code(&reply), "needs_approval", "{reply}");
    assert_eq!(rig.fixture.pictures_taken, 1, "only the picture for the person was made");
    // Nothing the agent writes is a yes: the keys that a yes would be in are not keys of a request.
    // MENDED to the new fact: `recipient` is a key of a request now (the host's word for the agent at the Thread, compared with the agent that the yes names), so it is
    // not in this list any more; what it can and cannot do is in `a_look_at_a_screen_is_for_the_agent_that_the_person_said_yes_to_and_for_no_other`.
    for key in ["yes", "agreed", "masked", "peek", "consent", "approved", "path", "file"] {
        let reply = rig.ask(rig.request("preview", json!({ "scope": "display", key: peek.id })));
        assert_eq!(code(&reply), "unknown_key", "{key}: {reply}");
    }
    assert_eq!(rig.fixture.pictures_taken, 1);
}

#[test]
fn the_person_is_warned_first_and_shown_a_picture_for_themselves_that_is_kept_nowhere() {
    let mut rig = Rig::on_screen();
    let read_before = rig.fixture.displays_read.get();
    let refused = peek_in(&mut rig.session, &mut rig.fixture, 1, false).expect_err("the person was not warned");
    assert_eq!(refused.code(), "needs_approval");
    assert!(refused.words().contains("told first"), "{}", refused.words());
    assert_eq!(
        (rig.fixture.pictures_taken, rig.fixture.displays_read.get() - read_before, rig.fixture.secure_reads.get()),
        (0, 0, 0),
        "no warning, no picture, and not even a read of the screens"
    );
    let peek = peek_in(&mut rig.session, &mut rig.fixture, 1, true).expect("shown");
    assert!(peek.id.starts_with("p1.") && peek.id.len() == 19, "{}", peek.id);
    assert_eq!((peek.display.as_str(), peek.generation.as_str()), ("d1.1", rig.bound.generation.as_str()));
    assert_eq!(crate::screen::png_size(&peek.png), Some((peek.width, peek.height)));
    assert_eq!((peek.width, peek.height), (768, 480), "the agent's own default size, so that the person sees what it would be given");
    assert_eq!(Some(peek.png.clone()), rig.fixture.last_png, "the bytes are the picture that was made");
    assert!(!rig.fixture.pictures_in.exists(), "no folder was made for it and no file was written");
    // Another picture is another word, though the screen has not changed.
    let again = peek_in(&mut rig.session, &mut rig.fixture, 1, true).expect("shown again");
    assert_ne!(again.id, peek.id);
    // Only the word, the screen, the setup and the time are held of it: no pixel.
    let held = rig.session.consent().peek.clone().expect("a held word");
    assert_eq!((held.id, held.display, held.generation), (again.id, "d1.1".to_string(), rig.bound.generation.clone()));
    assert!(rig.session.consent().yes.is_none());
}

#[test]
fn a_picture_for_the_person_is_refused_when_the_screen_cannot_be_named_or_pictured_without_risk() {
    type Happens = fn(&mut Fixture);
    let cases: [(&str, Happens, u32, &str, usize); 10] = [
        ("macOS has not let this record the screen", |f| f.record = false, 1, "no_recording", 0),
        ("secure keyboard input is on", |f| f.secure = Some(true), 1, "secret_in_view", 0),
        ("secure keyboard input cannot be told", |f| f.secure = None, 1, "platform", 0),
        ("the platform cannot make it", |f| f.capture_fails = Some("the screen could not be pictured".into()), 1, "platform", 1),
        ("the screen is of no size", |f| f.displays[0].width = 0.0, 1, "display_changed", 0),
        ("the size of the screen is not a number", |f| f.displays[0].height = f64::NAN, 1, "display_changed", 0),
        ("two screens have its number", |f| f.displays.push(Display { x: 1440.0, ..f.displays[0].clone() }), 1, "display_changed", 0),
        ("there is no such screen", |_| {}, 9, "off_screen", 0),
        ("the screens were set up again while it was made", |f| f.displays_change_at.set(Some(f.displays_read.get() + 2)), 1, "display_changed", 1),
        ("secure keyboard input came on while it was made", |f| f.secure_on_at.set(Some(f.secure_reads.get() + 2)), 1, "secret_in_view", 1),
    ];
    for (what, happens, screen, wanted, made) in cases {
        let mut rig = Rig::on_screen();
        happens(&mut rig.fixture);
        let refused = peek_in(&mut rig.session, &mut rig.fixture, screen, true).expect_err(what);
        assert_eq!(refused.code(), wanted, "{what}: {}", refused.words());
        assert_eq!(rig.fixture.pictures_taken, made, "{what}");
        assert!(rig.session.consent().peek.is_none(), "{what}: nothing is held of a picture that was not given");
    }
}

#[test]
fn the_yes_is_for_the_picture_that_was_shown_this_screen_this_thread_this_lease_and_the_person_is_asked_once() {
    let mut rig = Rig::on_screen();
    let peek = peek_in(&mut rig.session, &mut rig.fixture, 1, true).expect("shown");
    let yes = yes_to(&peek.id);
    let cases: [(&str, ScreenYes, &str); 7] = [
        ("another picture", ScreenYes { peek: "p1.0000000000000000".into(), ..yes.clone() }, "needs_approval"),
        ("no picture", ScreenYes { peek: String::new(), ..yes.clone() }, "bad_request"),
        ("another Thread", ScreenYes { thread: "thread-9".into(), ..yes.clone() }, "context_mismatch"),
        ("another lease", ScreenYes { lease: "lease-9".into(), ..yes.clone() }, "context_mismatch"),
        ("no agent named", ScreenYes { recipient: String::new(), ..yes.clone() }, "bad_request"),
        ("an agent named by a sentence", ScreenYes { recipient: "the agent that is asking".into(), ..yes.clone() }, "bad_request"),
        ("a Thread named by a path", ScreenYes { thread: "../thread-1".into(), ..yes.clone() }, "bad_request"),
    ];
    for (what, wrong, wanted) in cases {
        let refused = confirm_in(&mut rig.session, &rig.fixture, wrong).expect_err(what);
        assert_eq!(refused.code(), wanted, "{what}");
        assert!(rig.session.consent().yes.is_none(), "{what}: no yes was kept");
        let reply = rig.ask(rig.request("preview", json!({ "scope": "display" })));
        assert_eq!(code(&reply), "needs_approval", "{what}: {reply}");
    }
    // A picture of another screen of the computer is not a picture of this one, though the setup is the same.
    let mut two = on_two_screens();
    let other = peek_in(&mut two.session, &mut two.fixture, 2, true).expect("the second screen was shown");
    assert_eq!(other.generation, two.bound.generation, "the setup is of all the screens");
    let refused = confirm_in(&mut two.session, &two.fixture, yes_to(&other.id)).expect_err("a picture of another screen");
    assert_eq!(refused.code(), "needs_approval");
    // Nor is a picture of the screens as they were set up before: whatever word it has, it is not one of them as they are now.
    let mut old = Rig::on_screen();
    let shown = peek_in(&mut old.session, &mut old.fixture, 1, true).expect("shown");
    let held = old.session.consent().peek.clone().expect("a picture was shown");
    old.session.consent().peek = Some(Peeked { generation: "c1.0000000000000000".into(), ..held });
    let refused = confirm_in(&mut old.session, &old.fixture, yes_to(&shown.id)).expect_err("a picture of the screens as they were");
    assert_eq!(refused.code(), "needs_approval");
    assert!(old.session.consent().yes.is_none());
    // The yes that was asked for is given, kept for this lease and for the agent that was named, and the picture is spent with it.
    confirm_in(&mut rig.session, &rig.fixture, yes.clone()).expect("the person said yes");
    let kept = rig.session.consent().yes.clone().expect("a yes");
    assert_eq!(
        (kept.thread.as_str(), kept.lease.as_str(), kept.display.as_str(), kept.generation.as_str(), kept.recipient.as_str()),
        ("thread-1", "lease-1", "d1.1", rig.bound.generation.as_str(), RECIPIENT)
    );
    assert!(rig.session.consent().peek.is_none(), "one picture is one yes");
    let again = confirm_in(&mut rig.session, &rig.fixture, yes).expect_err("the same picture twice");
    assert_eq!(again.code(), "needs_approval");
    assert_eq!(rig.ask(rig.request("preview", json!({ "scope": "display" })))["ok"], true);
}

#[test]
fn a_yes_is_refused_for_a_picture_that_is_old_or_of_screens_that_changed_and_for_a_lease_that_is_not_running() {
    let mut rig = Rig::on_screen();
    let peek = peek_in(&mut rig.session, &mut rig.fixture, 1, true).expect("shown");
    rig.fixture.clock += PEEK_VALID_MS + 1;
    let refused = confirm_in(&mut rig.session, &rig.fixture, yes_to(&peek.id)).expect_err("a picture shown too long ago");
    assert_eq!(refused.code(), "needs_approval");
    // The picture that was shown is of the screens as they were: they are checked again at the yes.
    let mut rig = Rig::on_screen();
    let peek = peek_in(&mut rig.session, &mut rig.fixture, 1, true).expect("shown");
    rig.fixture.displays[0].scale = 1.0;
    let refused = confirm_in(&mut rig.session, &rig.fixture, yes_to(&peek.id)).expect_err("the screen is set up again");
    assert_eq!(refused.code(), "display_changed");
    // A yes is for a lease that is armed, runs, and is for a screen.
    let mut idle = Session::new(Arc::new(Interlock::new()));
    let refused = confirm_in(&mut idle, &Fixture::new(), yes_to("p1.0000000000000000")).expect_err("no lease");
    assert_eq!(refused.code(), "not_armed");
    let mut window = Rig::armed(false);
    let refused = confirm_in(&mut window.session, &window.fixture, yes_to("p1.0000000000000000")).expect_err("a lease for a window");
    assert_eq!(refused.code(), "scope");
    type Happens = fn(&mut Rig);
    let leases: [(&str, Happens, &str); 3] = [
        ("taken back", |r| { r.session.interlock.revoke(); }, "revoked"),
        ("paused", |r| { r.session.interlock.pause(Why::Asked); }, "paused"),
        ("over", |r| r.fixture.clock += 601_000, "expired"),
    ];
    for (what, happens, wanted) in leases {
        let mut rig = Rig::on_screen();
        let peek = peek_in(&mut rig.session, &mut rig.fixture, 1, true).expect("shown");
        happens(&mut rig);
        let refused = confirm_in(&mut rig.session, &rig.fixture, yes_to(&peek.id)).expect_err(what);
        assert_eq!(refused.code(), wanted, "{what}");
        assert!(rig.session.consent().yes.is_none(), "{what}");
    }
}

#[test]
fn a_look_at_the_screen_says_which_one_it_is_and_gives_a_frame_and_no_picture_and_no_file() {
    let mut rig = Rig::on_shown_screen();
    let reply = rig.ask(rig.request("preview", json!({ "scope": "display" })));
    assert_eq!(reply["ok"], true, "{reply}");
    let evidence = &reply["evidence"];
    assert_eq!((evidence["window"].as_str(), evidence["generation"].as_str()), (Some("d1.1"), Some(rig.bound.generation.as_str())));
    assert_eq!((evidence["app"].as_str(), evidence["title"].as_str()), (Some("Screen 1"), Some("1440 x 900 points, scale 2")));
    assert_eq!(evidence["display"], json!({ "at": [0.0, 0.0, 1440.0, 900.0], "scale": 2.0 }));
    assert!(reply.get("tree").is_none());
    no_picture_in(&reply);
    assert!(!names_a_file(&reply, &rig.fixture.pictures_in), "{reply}");
    assert_eq!((rig.fixture.pictures_taken, rig.fixture.secure_reads.get()), (0, 0), "a look makes no picture and asks nothing of the keyboard");
    // The same look is the same word; a pause and a go on make it old; and the person's yes lasts through them, for the lease is the same.
    let frame = rig.screen_frame();
    assert_eq!(evidence["frame"], json!(frame));
    rig.ask(rig.request("pause", json!({})));
    rig.session.interlock.allow_resume();
    assert_eq!(rig.ask(rig.request("resume", json!({ "scope": "display" })))["ok"], true);
    let old = rig.screen_picture(&frame, json!(true));
    assert_eq!(code(&old), "stale_frame", "{old}");
    assert_eq!(rig.fixture.pictures_taken, 0);
    let new = rig.screen_frame();
    assert_ne!(new, frame);
    assert_eq!(rig.screen_picture(&new, json!(true))["ok"], true);
}

#[test]
fn a_picture_is_a_second_ask_for_the_frame_and_goes_as_bytes_bounded_with_no_path() {
    let mut rig = Rig::on_shown_screen();
    let frame = rig.screen_frame();
    let reply = rig.screen_picture(&frame, json!(true));
    assert_eq!(reply["ok"], true, "{reply}");
    let evidence = &reply["evidence"];
    let image = evidence["image"].as_object().expect("an image");
    let mut keys: Vec<&str> = image.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["data", "height", "mime", "width"], "only what a picture is");
    assert_eq!((image["mime"].as_str(), image["width"].as_u64(), image["height"].as_u64()), (Some("image/png"), Some(768), Some(480)));
    let png = rig.fixture.last_png.clone().expect("a picture was made");
    assert_eq!(unbase64(image["data"].as_str().expect("data")), png, "what is given is what was made");
    assert!(png.len() <= SCREEN_BYTES as usize);
    assert_eq!((evidence["masked"].clone(), evidence["agreed"].clone()), (json!(true), json!(true)));
    assert_eq!(evidence["frame"], json!(frame));
    assert_eq!((rig.fixture.pictures_taken, rig.fixture.pictured_screens.clone()), (1, vec![1]));
    assert!(!names_a_file(&reply, &rig.fixture.pictures_in), "no key, and no text, names a file: {reply}");
    assert!(!rig.fixture.pictures_in.exists() && rig.session.pictures.kept.is_empty(), "nothing was written, or kept");
    assert_eq!(rig.session.pictures.made, 0, "and none of the window's pictures was counted");
    // The size and the weight that the agent can take are held to.
    let reply = rig.screen_picture(&frame, json!({ "max_side": 400, "max_bytes": 100_000 }));
    let image = &reply["evidence"]["image"];
    assert_eq!((image["width"].as_u64(), image["height"].as_u64()), (Some(400), Some(250)), "{reply}");
    let reply = rig.screen_picture(&frame, json!({ "max_side": 99_999, "max_bytes": 1_000_000_000_000u64 }));
    assert_eq!(reply["evidence"]["image"]["width"].as_u64(), Some(u64::from(SCREEN_MOST_SIDE)), "never past what is ever made: {reply}");
    // A weight that the screen cannot be made to is a refusal, and nothing is given.
    let reply = rig.screen_picture(&frame, json!({ "max_bytes": 100 }));
    assert_eq!(code(&reply), "platform", "{reply}");
    no_picture_in(&reply);
    // And the platform that does not keep to the bound it was given is not believed: what is over it is dropped.
    rig.fixture.png_ignores_bounds = true;
    let reply = rig.screen_picture(&frame, json!(true));
    assert_eq!(code(&reply), "platform", "{reply}");
    no_picture_in(&reply);
}

#[test]
fn a_picture_that_is_asked_for_badly_or_of_a_look_that_is_not_held_is_refused_and_nothing_is_captured() {
    let mut rig = Rig::on_shown_screen();
    let frame = rig.screen_frame();
    let cases = [
        ("no frame", json!({ "scope": "display", "image": true }), "bad_request"),
        ("a frame that was never given", json!({ "scope": "display", "frame": NEVER_GIVEN, "image": true }), "stale_frame"),
        ("a word and not a flag", json!({ "scope": "display", "frame": frame, "image": "yes" }), "bad_request"),
        ("a size that is not a number", json!({ "scope": "display", "frame": frame, "image": { "max_side": "big" } }), "bad_request"),
        ("a size of nothing", json!({ "scope": "display", "frame": frame, "image": { "max_side": 0 } }), "bad_request"),
        ("a weight below one", json!({ "scope": "display", "frame": frame, "image": { "max_bytes": 0 } }), "bad_request"),
        ("a bound that is not known", json!({ "scope": "display", "frame": frame, "image": { "max_pixels": 9 } }), "unknown_key"),
        ("a path to put it in", json!({ "scope": "display", "frame": frame, "image": true, "path": "/tmp/a.png" }), "unknown_key"),
        ("a place on the screen", json!({ "scope": "display", "frame": frame, "image": true, "x": 3, "y": 4 }), "unknown_key"),
        ("an element to name", json!({ "scope": "display", "frame": frame, "image": true, "selector": { "ref": 1 } }), "bad_request"),
        ("a screen that is a window's ask", json!({ "scope": "window", "frame": frame, "image": true }), "scope"),
    ];
    for (what, ask, wanted) in cases {
        let reply = rig.ask(rig.request("preview", ask));
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), wanted), "{what}: {reply}");
        no_picture_in(&reply);
    }
    // Only a look takes a picture of a screen.
    for op in ["show", "act", "replay"] {
        let ask = rig.request(op, json!({ "scope": "display", "frame": frame, "image": true, "selector": { "ref": 1 }, "action": "press" }));
        assert_eq!(code(&rig.ask(ask)), "bad_request", "{op}");
    }
    assert_eq!((rig.fixture.pictures_taken, rig.fixture.secure_reads.get()), (0, 0), "nothing was captured, and the keyboard was not asked about");
    // The bound is read as it is said and never past what is ever made.
    let bound = |text: &str| serde_json::from_str::<Value>(text).ok().and_then(|value| value.as_object().cloned());
    let wide = Fit::parse(&bound(r#"{"max_side": 99999, "max_bytes": 99999999999}"#).expect("an object")).expect("read");
    assert_eq!(wide, Fit { side: SCREEN_MOST_SIDE, bytes: SCREEN_MOST_BYTES });
    let named = Fit::parse(&bound(r#"{"max_side": 500}"#).expect("an object")).expect("read");
    assert_eq!(named, Fit { side: 500, bytes: SCREEN_BYTES }, "what is not named is the default");
}

#[test]
fn a_picture_is_looked_at_again_before_it_is_made_and_nothing_is_captured_when_what_allowed_it_is_gone() {
    type Happens = fn(&mut Rig);
    let cases: [(&str, Happens, &str); 11] = [
        ("the person took their yes back", |r| r.session.consent().forget(), "needs_approval"),
        ("the person took the lease back", |r| { r.session.interlock.revoke(); }, "revoked"),
        ("the lease was paused", |r| { r.session.interlock.pause(Why::Asked); }, "paused"),
        ("the lease ran out", |r| r.fixture.clock += 601_000, "expired"),
        ("a screen was set up again", |r| r.fixture.displays[0].scale = 1.0, "display_changed"),
        ("a screen was plugged in", |r| r.fixture.displays.push(Display { id: 2, x: 1440.0, y: 0.0, width: 1920.0, height: 1080.0, scale: 1.0 }), "display_changed"),
        ("the screen is gone", |r| r.fixture.displays.clear(), "off_screen"),
        ("two screens have its number", |r| r.fixture.displays.push(Display { x: 1440.0, ..r.fixture.displays[0].clone() }), "display_changed"),
        ("secure keyboard input is on", |r| r.fixture.secure = Some(true), "secret_in_view"),
        ("secure keyboard input cannot be told", |r| r.fixture.secure = None, "platform"),
        ("macOS took the permission to record away", |r| r.fixture.record = false, "no_recording"),
    ];
    for (what, happens, wanted) in cases {
        let mut rig = Rig::on_shown_screen();
        let frame = rig.screen_frame();
        happens(&mut rig);
        let reply = rig.screen_picture(&frame, json!(true));
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), wanted), "{what}: {reply}");
        no_picture_in(&reply);
        assert_eq!((rig.fixture.pictures_taken, rig.fixture.last_png.is_none()), (0, true), "{what}: nothing was captured");
    }
    // The screens are read again right before the capture, and not only at the start of the ask: a change in between is seen there, nothing is
    // captured, and the yes that was for the screens as they were is over.
    let mut rig = Rig::on_shown_screen();
    let frame = rig.screen_frame();
    let reads = rig.fixture.displays_read.get();
    rig.fixture.displays_change_at.set(Some(reads + 2));
    let reply = rig.screen_picture(&frame, json!(true));
    assert_eq!(code(&reply), "display_changed", "{reply}");
    assert_eq!(rig.fixture.displays_read.get(), reads + 2, "it was the read right before the capture that showed the change");
    assert_eq!(rig.fixture.pictures_taken, 0, "nothing was captured");
    assert!(rig.session.consent().yes.is_none(), "the yes does not outlive the screens it was for");
}

#[test]
fn a_picture_that_was_made_is_looked_at_again_before_it_is_given_and_dropped_when_what_allowed_it_changed() {
    type Hook = fn(&Rig) -> Change;
    let cases: [(&str, Hook, &str); 9] = [
        (
            "the person took their yes back while it was made",
            |r| {
                let consent = r.session.consent.clone();
                Box::new(move |_| consent.lock().unwrap_or_else(PoisonError::into_inner).forget())
            },
            "needs_approval",
        ),
        (
            "the person took the lease back while it was made",
            |r| {
                let interlock = r.session.interlock.clone();
                Box::new(move |_| {
                    interlock.revoke();
                })
            },
            "interrupted",
        ),
        (
            "the person took the mouse while it was made",
            |r| {
                let interlock = r.session.interlock.clone();
                Box::new(move |_| {
                    interlock.pause(Why::Manual);
                })
            },
            "interrupted",
        ),
        ("the lease ran out while it was made", |_| Box::new(|f| f.clock += 601_000), "expired"),
        ("a screen was set up again while it was made", |_| Box::new(|f| f.displays[0].scale = 1.0), "display_changed"),
        ("the screen was taken out while it was made", |_| Box::new(|f| f.displays.clear()), "off_screen"),
        ("secure keyboard input came on while it was made", |_| Box::new(|f| f.secure = Some(true)), "secret_in_view"),
        ("secure keyboard input could no longer be told", |_| Box::new(|f| f.secure = None), "platform"),
        ("the platform made a picture larger than it was asked", |_| Box::new(|f| f.png_ignores_bounds = true), "platform"),
    ];
    for (what, hook, wanted) in cases {
        let mut rig = Rig::on_shown_screen();
        let frame = rig.screen_frame();
        rig.fixture.during_capture = Some(hook(&rig));
        let reply = rig.screen_picture(&frame, json!(true));
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), wanted), "{what}: {reply}");
        no_picture_in(&reply);
        let made = rig.fixture.last_png.clone().map(|png| crate::mcp::base64(&png)).unwrap_or_else(|| "none".into());
        assert_eq!(rig.fixture.pictures_taken, 1, "{what}: it was made");
        assert!(!reply.to_string().contains(&made[..made.len().min(40)]), "{what}: and none of it is in the reply");
        assert!(!names_a_file(&reply, &rig.fixture.pictures_in), "{what}: {reply}");
        // A screen that changed ends the yes, as does taking it back; what passes (a password being typed, a platform that said no) keeps it.
        let ended = matches!(wanted, "display_changed" | "off_screen" | "needs_approval");
        let passes = matches!(wanted, "secret_in_view" | "platform");
        assert!(!ended || rig.session.consent().yes.is_none(), "{what}: the yes is over");
        assert!(!passes || rig.session.consent().yes.is_some(), "{what}: the yes is kept");
    }
}

#[test]
fn a_picture_is_looked_at_a_last_time_right_before_it_is_given_and_nothing_goes_when_the_yes_or_the_lease_is_gone_by_then() {
    type Hook = fn(&Rig) -> Box<dyn FnOnce() + Send>;
    let cases: [(&str, Hook, &str); 2] = [
        (
            "the person took their yes back at the last",
            |r| {
                let consent = r.session.consent.clone();
                Box::new(move || consent.lock().unwrap_or_else(PoisonError::into_inner).forget())
            },
            "needs_approval",
        ),
        (
            "the person took the lease back at the last",
            |r| {
                let interlock = r.session.interlock.clone();
                Box::new(move || {
                    interlock.revoke();
                })
            },
            "interrupted",
        ),
    ];
    for (what, hook, wanted) in cases {
        let mut rig = Rig::on_shown_screen();
        let frame = rig.screen_frame();
        // The keyboard is looked at before the picture is made and again after it: the second look is the last.
        let last = rig.fixture.secure_reads.get() + 2;
        *rig.fixture.at_secure_read.borrow_mut() = Some((last, hook(&rig)));
        let reply = rig.screen_picture(&frame, json!(true));
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), wanted), "{what}: {reply}");
        no_picture_in(&reply);
        assert_eq!(rig.fixture.pictures_taken, 1, "{what}: it was made, and dropped");
        assert_eq!(rig.fixture.secure_reads.get(), 2, "{what}: that was the last look");
    }
}

#[test]
fn a_refusal_for_what_passes_keeps_the_yes_and_a_change_of_the_screens_ends_it_for_good() {
    let mut rig = Rig::on_shown_screen();
    let frame = rig.screen_frame();
    // Things that pass: refused each time, and the same ask is given its picture when they are over.
    rig.fixture.secure = Some(true);
    assert_eq!(code(&rig.screen_picture(&frame, json!(true))), "secret_in_view");
    rig.fixture.secure = Some(false);
    rig.fixture.record = false;
    assert_eq!(code(&rig.screen_picture(&frame, json!(true))), "no_recording");
    rig.fixture.record = true;
    // Losing recording permission retires every outstanding frame, but not consent to this screen.
    assert_eq!(code(&rig.screen_picture(&frame, json!(true))), "stale_frame");
    let renewed = rig.screen_frame();
    assert_ne!(renewed, frame);
    let frame = renewed;
    rig.fixture.capture_fails = Some("the screen could not be pictured".into());
    assert_eq!(code(&rig.screen_picture(&frame, json!(true))), "platform");
    rig.fixture.capture_fails = None;
    assert_eq!(code(&rig.screen_picture(NEVER_GIVEN, json!(true))), "stale_frame");
    assert_eq!(rig.screen_picture(&frame, json!(true))["ok"], true, "the yes was kept through all of them");
    // A change of the screens ends it: they come back as they were, and the person is asked again, with a picture of their own.
    rig.fixture.displays[0].scale = 1.0;
    assert_eq!(code(&rig.screen_picture(&frame, json!(true))), "display_changed");
    rig.fixture.displays[0].scale = 2.0;
    assert_eq!(code(&rig.screen_picture(&frame, json!(true))), "needs_approval", "the yes does not come back with the screen");
    assert_eq!(code(&rig.ask(rig.request("preview", json!({ "scope": "display" })))), "needs_approval");
    rig.agree();
    let frame = rig.screen_frame();
    assert_eq!(rig.screen_picture(&frame, json!(true))["ok"], true);
}

#[test]
fn a_yes_belongs_to_its_lease_and_a_new_lease_or_a_window_or_a_yes_for_another_is_none() {
    // The end of the lease ends the yes, and a new lease for the same screen and the same Thread has none of its own yet.
    let mut rig = Rig::on_shown_screen();
    assert_eq!(rig.ask(rig.request("preview", json!({ "scope": "display" })))["ok"], true);
    rig.ask(rig.request("stop", json!({})));
    assert!(rig.session.consent().yes.is_none() && rig.session.consent().peek.is_none());
    let target = Target::Display { display: rig.bound.window.clone(), generation: rig.bound.generation.clone() };
    let again = Grant { thread: "thread-1".into(), lease: "lease-2".into(), target, acts: false, seconds: 600 };
    arm_in(&mut rig.session, &mut rig.fixture, again).expect("armed again");
    let reply = rig.ask(rig.request("preview", json!({ "scope": "display", "lease": "lease-2" })));
    assert_eq!(code(&reply), "needs_approval", "{reply}");
    // A yes that is for anything else than the lease that is armed is dropped, and no look is given for it.
    let mut rig = Rig::on_shown_screen();
    let right = rig.session.consent().yes.clone().expect("a yes");
    for (what, wrong) in [
        ("another lease", Yes { lease: "lease-9".into(), ..right.clone() }),
        ("another Thread", Yes { thread: "thread-9".into(), ..right.clone() }),
        ("another screen", Yes { display: "d1.2".into(), ..right.clone() }),
        ("another setup of the screens", Yes { generation: "c1.0000000000000000".into(), ..right.clone() }),
    ] {
        rig.session.consent().yes = Some(wrong);
        let reply = rig.ask(rig.request("preview", json!({ "scope": "display" })));
        assert_eq!(code(&reply), "needs_approval", "{what}: {reply}");
        assert!(rig.session.consent().yes.is_none(), "{what}: it is dropped, so that it cannot come back");
        rig.session.consent().yes = Some(right.clone());
    }
    // A lease for a window has no yes of this kind to keep: arming one drops whatever was said or shown.
    let mut rig = Rig::on_shown_screen();
    rig.ask(rig.request("stop", json!({})));
    peek_in(&mut rig.session, &mut rig.fixture, 1, true).expect("shown");
    let bound = bind_in(&mut rig.session, &rig.fixture, FIXTURE_WINDOW).expect("the window is there");
    arm_in(&mut rig.session, &mut rig.fixture, grant(&bound, false)).expect("armed");
    assert!(rig.session.consent().yes.is_none() && rig.session.consent().peek.is_none());
    // The same lease armed for the screen keeps what the person was shown (it is of the screen) and no yes, even one that was left behind by a
    // path that did not end the lease the way a stop does.
    rig.ask(rig.request("stop", json!({})));
    peek_in(&mut rig.session, &mut rig.fixture, 1, true).expect("shown");
    rig.session.consent().yes = Some(right.clone());
    let bound = bind_display_in(&rig.fixture, 1).expect("bound");
    let target = Target::Display { display: bound.window, generation: bound.generation };
    arm_in(&mut rig.session, &mut rig.fixture, Grant { thread: "thread-1".into(), lease: "lease-1".into(), target, acts: false, seconds: 600 }).expect("armed");
    assert!(rig.session.consent().yes.is_none() && rig.session.consent().peek.is_some());
}

#[test]
fn a_look_at_a_screen_is_for_the_agent_that_the_person_said_yes_to_and_for_no_other() {
    let mut rig = Rig::on_shown_screen();
    // A request that does not say which agent asks is not served, and the yes stays as it was: that is for the host to mend.
    let reply = rig.ask(rig.request("preview", json!({ "scope": "display", "recipient": null })));
    assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "context_mismatch"), "{reply}");
    assert!(rig.session.consent().yes.is_some());
    assert_eq!(rig.ask(rig.request("preview", json!({ "scope": "display" })))["ok"], true, "the agent that the person said yes to is served");
    // Another agent is not, and the yes is dropped, so that nothing is given to either until the person is asked again.
    let frame = rig.screen_frame();
    let taken = rig.fixture.pictures_taken;
    let other = rig.request("preview", json!({ "scope": "display", "frame": frame, "image": true, "recipient": "recipient-2" }));
    let reply = rig.ask(other);
    assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "context_mismatch"), "{reply}");
    assert_eq!(rig.fixture.pictures_taken, taken, "nothing was captured for another agent");
    assert!(rig.session.consent().yes.is_none());
    assert_eq!(code(&rig.screen_picture(&frame, json!(true))), "needs_approval", "the agent that the person said yes to has none either now");
    // The person says yes again, to the other agent, and it is that agent alone that is served.
    let peek = peek_in(&mut rig.session, &mut rig.fixture, 1, true).expect("shown again");
    confirm_in(&mut rig.session, &rig.fixture, ScreenYes { recipient: "recipient-2".into(), ..yes_to(&peek.id) }).expect("said yes to the other agent");
    assert_eq!(rig.ask(rig.request("preview", json!({ "scope": "display", "recipient": "recipient-2" })))["ok"], true);
    assert_eq!(code(&rig.ask(rig.request("preview", json!({ "scope": "display" })))), "context_mismatch", "the first agent is not served by it");
    // A recipient is a plain word, and it is named in a look at a screen and in no other.
    for (what, recipient) in [("a word with a space", json!("a b")), ("a long word", json!("x".repeat(MOST_ID + 1))), ("a number", json!(7)), ("an empty word", json!(""))] {
        let reply = rig.ask(rig.request("preview", json!({ "scope": "display", "recipient": recipient })));
        assert_eq!(code(&reply), "bad_request", "{what}: {reply}");
    }
    let mut window = Rig::armed(false);
    let reply = window.ask(window.request("preview", json!({ "recipient": RECIPIENT })));
    assert_eq!(code(&reply), "bad_request", "{reply}");
}

#[test]
fn nothing_is_pressed_typed_or_read_of_a_window_for_a_screen_and_no_ask_of_it_is_taken_for_a_yes() {
    let mut rig = Rig::on_shown_screen();
    let frame = rig.screen_frame();
    for op in ["act", "replay"] {
        let ask = rig.request(op, json!({ "scope": "display", "frame": frame, "selector": { "ref": 1 }, "action": "press" }));
        assert_eq!(code(&rig.ask(ask)), "view_only", "{op}");
    }
    let show = rig.request("show", json!({ "scope": "display", "selector": { "ref": 1 } }));
    assert_eq!(code(&rig.ask(show)), "scope");
    // A look at the window of the same Thread is not of this lease.
    assert_eq!(code(&rig.ask(rig.request("preview", json!({})))), "scope");
    let reply = rig.screen_picture(&frame, json!(true));
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(rig.fixture.pressed.is_empty() && rig.fixture.pressed_objects.is_empty());
    assert_eq!((rig.fixture.trees_read.get(), rig.fixture.read_ids.borrow().len(), rig.fixture.windows_read.get()), (0, 0, 0), "no window was read");
    assert!(rig.fixture.log.iter().all(|line| !line.contains("press")), "{:?}", rig.fixture.log);
}

#[test]
fn the_screens_are_listed_once_and_sound_or_the_one_that_was_named_is_not_any_of_them() {
    let one = Display { id: 1, x: 0.0, y: 0.0, width: 1440.0, height: 900.0, scale: 2.0 };
    assert!(one.is_sound());
    let two = Display { id: 2, x: 1440.0, ..one.clone() };
    assert_eq!(the_display(2, &[one.clone(), two.clone()]).expect("there once"), two);
    for (what, display, wanted) in [
        ("no size", Display { width: 0.0, ..one.clone() }, "display_changed"),
        ("a size of less than a point", Display { height: 0.5, ..one.clone() }, "display_changed"),
        ("a size that is not a number", Display { width: f64::NAN, ..one.clone() }, "display_changed"),
        ("a place that is not finite", Display { x: f64::INFINITY, ..one.clone() }, "display_changed"),
        ("a scale that is not told", Display { scale: 0.0, ..one.clone() }, "display_changed"),
        ("a scale that is not one", Display { scale: 9.0, ..one.clone() }, "display_changed"),
    ] {
        assert!(!display.is_sound(), "{what}");
        assert_eq!(the_display(1, &[display]).expect_err(what).code(), wanted, "{what}");
    }
    assert_eq!(the_display(1, &[one.clone(), one.clone()]).expect_err("two of one number").code(), "display_changed");
    assert_eq!(the_display(3, &[one.clone(), two]).expect_err("no such screen").code(), "off_screen");
    // What is made is checked against what was asked: not a PNG, a picture of nothing, and one that is too long or too heavy are refused.
    let fit = Fit { side: 100, bytes: 1_000 };
    let png = |wide: u32, high: u32, weight: usize| {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&wide.to_be_bytes());
        png.extend_from_slice(&high.to_be_bytes());
        png.resize(weight, 0);
        png
    };
    assert_eq!(checked_picture(&png(100, 60, 500), fit).expect("as asked"), (100, 60));
    for (what, picture) in [
        ("not a PNG", b"GIF89a, and then a picture that is not one at all, long enough to read".to_vec()),
        ("too short to say", vec![1, 2, 3]),
        ("of nothing", png(0, 60, 500)),
        ("too long", png(101, 60, 500)),
        ("too heavy", png(100, 60, 1_001)),
    ] {
        assert_eq!(checked_picture(&picture, fit).expect_err(what).code(), "platform", "{what}");
    }
}

#[test]
fn the_host_shows_the_warning_and_the_picture_and_then_arms_the_lease_and_asks_for_the_yes_and_can_take_it_back_at_once() {
    let stage = Stage::new();
    let bound = stage.pick_display(1).expect("the screen is there");
    assert_eq!(bound.window, "d1.1");
    // The warning is the host's, and comes first.
    assert!(stage.peek(1, false).is_err());
    let peek = stage.peek(1, true).expect("shown");
    let target = Target::Display { display: bound.window.clone(), generation: bound.generation.clone() };
    stage.arm(Grant { thread: "thread-1".into(), lease: "lease-1".into(), target, acts: false, seconds: 600 }).expect("armed");
    let ask = |more: Value| {
        let mut request = json!({
            "v": 1, "op": "preview", "thread": "thread-1", "lease": "lease-1", "window": bound.window, "generation": bound.generation,
            "scope": "display", "recipient": RECIPIENT,
        });
        if let (Some(into), Some(from)) = (request.as_object_mut(), more.as_object()) {
            into.extend(from.clone());
        }
        stage.call(&request)
    };
    assert_eq!(code(&ask(json!({}))), "needs_approval", "armed, and not yet said yes to");
    stage.confirm(yes_to(&peek.id)).expect("the person said yes to the picture that was shown before the lease was armed");
    let looked = ask(json!({}));
    assert_eq!(looked["ok"], true, "{looked}");
    let frame = looked["evidence"]["frame"].as_str().expect("a frame").to_string();
    let pictured = ask(json!({ "frame": frame, "image": { "max_side": 320 } }));
    assert_eq!(pictured["ok"], true, "{pictured}");
    assert_eq!(pictured["evidence"]["image"]["width"].as_u64(), Some(320));
    // The person takes it back: nothing more is given, for this look or any.
    stage.withdraw();
    assert_eq!(code(&ask(json!({ "frame": frame, "image": true }))), "needs_approval");
    assert_eq!(code(&ask(json!({}))), "needs_approval");
    stage.disarm();
    assert_eq!(stage.state_and_cause().0, State::Idle);
}

#[test]
fn what_the_host_takes_back_is_taken_from_the_session_that_the_door_serves() {
    // `withdraw_screen` never waits for a request that is being served, so it reaches the consent by its own handle: that handle must be the very one
    // that the session behind `handle` holds, or a yes that was taken back would go on being served. (Nothing here touches what the door was lent.)
    assert!(Arc::ptr_eq(&lock_session().consent, &CONSENT));
}
