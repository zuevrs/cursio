//! A window is given to an agent as bytes when the ask names a size and a weight (`image` is an object, which is how the link of the Mac asks): one PNG within them and its
//! size, with the word (`masked`) that nothing protected was in it, which is said only when that is so, and nothing that names a file. It is made for the look that the
//! agent holds and looked at again as it is given. Every window, picture, key and person in these tests is made up: nothing here captures anything, reads a real window,
//! starts an agent or touches the network.

use super::*;
use crate::screen::attended::{self, Adapter as _, Authority, Caller, Host, LeaseFacts};

/// The size and the weight that the link names when the agent names none of its own.
fn the_bound() -> Value {
    json!({ "max_side": 768, "max_bytes": 262_144 })
}

/// The look at the window and then the picture of that look: the two asks of an agent.
fn pictured(rig: &mut Rig, bound: Value) -> Value {
    let frame = rig.frame();
    let asked = rig.request("preview", json!({ "frame": frame, "image": bound }));
    rig.ask(asked)
}

/// Whether the reply names a place on a disk, in any key or in any text of it: nothing that goes to an agent may.
fn names_a_file(value: &Value, folder: &Path) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(key, inner)| ["path", "file", "url", "uri", "available"].contains(&key.as_str()) || names_a_file(inner, folder)),
        Value::Array(items) => items.iter().any(|item| names_a_file(item, folder)),
        Value::String(text) => text.contains(&*folder.to_string_lossy()) || text.contains(".png") || text.contains("cursio-attended"),
        _ => false,
    }
}

/// The bytes that a standard base64 text stands for, with the alphabet, the padding and the length that the link looks for, read here by something other than the adapter's
/// own encoder.
fn unbase64(text: &str) -> Vec<u8> {
    assert!(text.len() % 4 == 0 && text.bytes().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, b'+' | b'/' | b'=')), "not standard base64");
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    for chunk in text.as_bytes().chunks(4) {
        let digits: Vec<u32> = chunk.iter().filter(|letter| **letter != b'=').map(|letter| alphabet.iter().position(|one| one == letter).expect("a letter of the alphabet") as u32).collect();
        let group = digits.iter().enumerate().fold(0u32, |group, (at, digit)| group | digit << (18 - 6 * at));
        out.extend_from_slice(&[(group >> 16) as u8, (group >> 8) as u8, group as u8][..digits.len().saturating_sub(1)]);
    }
    out
}

/// A tree with a password field two groups down, whose value is one that must never be seen.
fn deep_secret() -> Vec<AxNode> {
    let group = node("AXGroup", "", (100.0, 100.0, 300.0, 100.0));
    let mut field = node("AXSecureTextField", "", (120.0, 120.0, 100.0, 20.0));
    field.value = Some("fixture-secret-value".into());
    vec![AxNode { children: vec![AxNode { children: vec![field], ..group.clone() }], ..group }]
}

/// A tree whose walk stopped at the count of elements: what it left unread could be anything.
fn cut_short() -> Vec<AxNode> {
    vec![AxNode { omitted_children: 12, ..node("AXGroup", "", (100.0, 100.0, 500.0, 300.0)) }]
}

/// A tree whose walk stopped at its depth, two groups down.
fn cut_deep() -> Vec<AxNode> {
    let group = node("AXGroup", "", (100.0, 100.0, 500.0, 300.0));
    vec![AxNode { children: vec![AxNode { omitted_children: 1, ..node("AXGroup", "", (110.0, 110.0, 100.0, 100.0)) }], ..group }]
}

/// What a reply that is a refusal does not hold: no picture, no word that one was checked, no tree.
fn gives_nothing(reply: &Value, what: &str) {
    assert_eq!(reply["ok"], false, "{what}: {reply}");
    assert!(reply["evidence"].get("image").is_none() && reply["evidence"].get("masked").is_none(), "{what}: {reply}");
    assert!(reply.get("tree").is_none_or(Value::is_null), "{what}: {reply}");
    assert!(!reply.to_string().contains("fixture-secret-value"), "{what}: {reply}");
}

#[test]
fn a_window_is_given_as_bytes_within_the_size_and_weight_that_were_named_and_nothing_names_a_file() {
    let mut rig = Rig::armed(true);
    add_decoys(&mut rig.fixture);
    a_canvas(&mut rig);
    let frame = rig.frame();
    let asked = rig.request("preview", json!({ "frame": frame, "image": the_bound() }));
    let reply = rig.ask(asked);
    assert_eq!(reply["ok"], true, "{reply}");
    let evidence = &reply["evidence"];
    // Of the window and the generation that were lent and the frame that was asked for: what the link compares with what it lent.
    assert_eq!(evidence["window"], json!(rig.bound.window), "{reply}");
    assert_eq!(evidence["generation"], json!(rig.bound.generation), "{reply}");
    assert_eq!(evidence["frame"], json!(frame), "{reply}");
    // With the word that nothing protected was in view, and none of its own for the person's yes: the yes to a window is the lease.
    assert_eq!(evidence["masked"], true, "{reply}");
    assert!(evidence.get("agreed").is_none(), "{reply}");
    assert!(reply["tree"].as_str().is_some(), "the tree goes with the picture: {reply}");
    // Bytes with a size, and nothing else of the picture: the bytes that the platform made, within what was named.
    let image = evidence["image"].as_object().expect("a picture");
    let mut keys: Vec<&str> = image.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["data", "height", "mime", "width"], "{reply}");
    assert_eq!(image["mime"], "image/png");
    let png = unbase64(image["data"].as_str().expect("bytes"));
    assert_eq!(Some(png.clone()), rig.fixture.last_png, "the bytes are the picture that was made");
    let (width, height) = (image["width"].as_u64().expect("a width"), image["height"].as_u64().expect("a height"));
    assert_eq!(crate::screen::png_size(&png).map(|(wide, high)| (u64::from(wide), u64::from(high))), Some((width, height)));
    assert!(width >= 1 && height >= 1 && width.max(height) <= 768 && png.len() <= 262_144, "{width} x {height}, {} bytes", png.len());
    // None of it is a file: nothing in the reply names a place on a disk, nothing was written or kept, and no folder was made.
    assert!(!names_a_file(&reply, &rig.fixture.pictures_in), "{reply}");
    assert!(rig.session.pictures.kept.is_empty() && rig.session.pictures.made == 0, "none is kept");
    assert!(!rig.fixture.pictures_in.exists() && rig.fixture.picture_dirs_asked == 0, "no folder was made for it and no file was written");
    assert_eq!((rig.fixture.pictures_taken, rig.fixture.pictured_ids.clone()), (1, vec![FIXTURE_WINDOW]));
    only_the_approved_window_was_touched(&rig, "a picture that is given");
    // The lease goes on, and the next look is pictured too: nothing was spent.
    let again = pictured(&mut rig, the_bound());
    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(rig.fixture.pictures_taken, 2);
}

#[test]
fn the_size_and_weight_that_were_named_are_what_the_platform_is_held_to_and_a_picture_that_breaks_them_is_not_given() {
    // A window as big as a display, so that it is the bound that makes its picture smaller.
    let table = [
        ("a size that was named", json!({ "max_side": 500, "max_bytes": 100_000 }), 500),
        ("more than is ever made", json!({ "max_side": 99_999, "max_bytes": 99_999_999_999_u64 }), SCREEN_MOST_SIDE),
        ("nothing named", json!({}), SCREEN_SIDE),
    ];
    for (what, bound, side) in table {
        let mut rig = Rig::armed(true);
        rig.fixture.windows[0].width = 3000.0;
        rig.fixture.windows[0].height = 2000.0;
        a_canvas(&mut rig);
        let reply = pictured(&mut rig, bound);
        assert_eq!(reply["ok"], true, "{what}: {reply}");
        let png = unbase64(reply["evidence"]["image"]["data"].as_str().expect("bytes"));
        let (wide, high) = crate::screen::png_size(&png).expect("a PNG");
        assert_eq!(wide.max(high), side, "{what}: the longest side is what was named, and never more than is ever made");
    }
    // The platform is held to it: what it makes past the bound, or cannot make within it, is not given.
    type Setup = fn(&mut Fixture);
    let broken: [(&str, Setup, Value); 4] = [
        ("the platform makes it longer than it was asked to", |f| f.png_ignores_bounds = true, json!({ "max_side": 500, "max_bytes": 100_000 })),
        (
            "the platform makes it heavier than it was asked to",
            |f| {
                f.png_ignores_bounds = true;
                f.png_weight = 400_000;
            },
            json!({ "max_side": 1568, "max_bytes": 100_000 }),
        ),
        ("the platform cannot make it so light", |f| f.png_weight = 50_000, json!({ "max_side": 768, "max_bytes": 10_000 })),
        ("the platform cannot make it at all", |f| f.capture_fails = Some("the window could not be pictured".into()), the_bound()),
    ];
    for (what, setup, bound) in broken {
        let mut rig = Rig::armed(true);
        a_canvas(&mut rig);
        setup(&mut rig.fixture);
        let reply = pictured(&mut rig, bound);
        assert_eq!(code(&reply), "platform", "{what}: {reply}");
        gives_nothing(&reply, what);
        assert_eq!(rig.fixture.pictures_taken, 1, "{what}: it was asked for, and not given");
    }
}

#[test]
fn a_size_or_weight_that_is_not_understood_is_refused_before_anything_is_captured_and_only_a_look_takes_a_picture() {
    let mut rig = Rig::armed(true);
    a_canvas(&mut rig);
    let frame = rig.frame();
    let reads = rig.fixture.trees_read.get();
    let table = [
        ("a key that is not a bound", json!({ "max_side": 100, "side": 100 }), "unknown_key"),
        ("a place for the picture", json!({ "max_side": 100, "path": "/tmp/window.png" }), "unknown_key"),
        ("a size of nothing", json!({ "max_side": 0 }), "bad_request"),
        ("a weight that is a word", json!({ "max_bytes": "all" }), "bad_request"),
        ("a size that is a fraction", json!({ "max_side": 99.5 }), "bad_request"),
        ("a size below nothing", json!({ "max_side": -5 }), "bad_request"),
    ];
    for (what, bound, wanted) in table {
        let asked = rig.request("preview", json!({ "frame": frame, "image": bound }));
        let reply = rig.ask(asked);
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), wanted), "{what}: {reply}");
    }
    // Only a look takes a picture, whatever it is bounded by: the rest of the ops are refused for the key, and nothing is done by them.
    let save = json!({ "role": "AXButton", "label": "Save" });
    for op in ["show", "act", "replay"] {
        let asked = rig.request(op, json!({ "frame": frame, "image": the_bound(), "selector": save, "action": "press" }));
        assert_eq!(code(&rig.ask(asked)), "bad_request", "{op}");
    }
    assert!(rig.fixture.pressed.is_empty());
    assert_eq!(
        (rig.fixture.pictures_taken, rig.fixture.pictured_ids.len(), rig.fixture.trees_read.get()),
        (0, 0, reads),
        "nothing was looked at or captured for any of them"
    );
}

#[test]
fn nothing_protected_can_be_in_a_window_that_is_given_and_what_cannot_be_told_is_refused_before_anything_is_captured() {
    // What is so of the window and of the computer when the picture is asked for, and the word that it is refused in: `masked` is said of none of them.
    type Setup = fn(&mut Fixture);
    let cases: [(&str, Setup, &str); 7] = [
        (
            "a password field is in the window",
            |f| {
                f.trees.insert(FIXTURE_WINDOW, form());
            },
            "secret_in_view",
        ),
        (
            "a password field is in it, two groups down",
            |f| {
                f.trees.insert(FIXTURE_WINDOW, deep_secret());
            },
            "secret_in_view",
        ),
        (
            "its elements were cut short by their count",
            |f| {
                f.trees.insert(FIXTURE_WINDOW, cut_short());
            },
            "platform",
        ),
        (
            "its elements were cut short by their depth",
            |f| {
                f.trees.insert(FIXTURE_WINDOW, cut_deep());
            },
            "platform",
        ),
        ("secure keyboard input is on", |f| f.secure = Some(true), "secret_in_view"),
        ("secure keyboard input cannot be told", |f| f.secure = None, "platform"),
        ("macOS has not let this record the screen", |f| f.record = false, "no_recording"),
    ];
    for (what, setup, wanted) in cases {
        let mut rig = Rig::armed(true);
        a_canvas(&mut rig);
        setup(&mut rig.fixture);
        let reply = pictured(&mut rig, the_bound());
        assert_eq!(code(&reply), wanted, "{what}: {reply}");
        gives_nothing(&reply, what);
        assert_eq!((rig.fixture.pictures_taken, rig.fixture.pictured_ids.len()), (0, 0), "{what}: nothing was captured");
        // The lease is not spent by it: once what refused the picture is gone, the next look is pictured.
        a_canvas(&mut rig);
        (rig.fixture.secure, rig.fixture.record) = (Some(false), true);
        let again = pictured(&mut rig, the_bound());
        assert_eq!(again["ok"], true, "{what}: {again}");
        assert_eq!(rig.fixture.pictures_taken, 1, "{what}");
    }
    // The look goes on all the same, with the field in the tree and its value not in it.
    let mut rig = Rig::armed(true);
    rig.fixture.trees.insert(FIXTURE_WINDOW, deep_secret());
    let reply = rig.ask(rig.request("preview", json!({})));
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(!reply.to_string().contains("fixture-secret-value"), "{reply}");
}

#[test]
fn what_came_into_the_window_or_took_it_over_while_the_picture_was_made_refuses_it_and_none_of_it_is_given() {
    type Happens = fn(&mut Fixture);
    let cases: [(&str, Happens, &str); 11] = [
        ("it was closed", |f| f.windows.retain(|window| window.id != FIXTURE_WINDOW), "window_gone"),
        (
            "another process came to have its number",
            |f| {
                f.windows[0].pid = 9100;
                f.started.insert(9100, FIXTURE_STARTED);
            },
            "window_gone",
        ),
        (
            "its process was started again under the same pid",
            |f| {
                f.started.insert(FIXTURE_PID, FIXTURE_STARTED + 5);
            },
            "window_gone",
        ),
        ("it was made wider", |f| f.windows[0].width += 40.0, "stale_frame"),
        ("it was moved", |f| f.windows[0].x += 30.0, "stale_frame"),
        (
            "a window of the same app, title and place came",
            |f| {
                let twin = Window { id: 61, ..f.windows[0].clone() };
                f.windows.push(twin);
            },
            "window_ambiguous",
        ),
        (
            "a password field came into it",
            |f| f.trees.get_mut(&FIXTURE_WINDOW).expect("a tree").push(node("AXSecureTextField", "Passphrase", (120.0, 190.0, 200.0, 24.0))),
            "secret_in_view",
        ),
        (
            "something else came into it",
            |f| f.trees.get_mut(&FIXTURE_WINDOW).expect("a tree").push(button("New", (120.0, 100.0, 50.0, 20.0))),
            "stale_frame",
        ),
        ("its elements were cut short", |f| f.trees.get_mut(&FIXTURE_WINDOW).expect("a tree")[0].omitted_children = 4, "platform"),
        ("secure keyboard input came on", |f| f.secure_on_at.set(Some(f.secure_reads.get() + 1)), "secret_in_view"),
        ("the lease ran out", |f| f.clock += 601_000, "expired"),
    ];
    for (what, happens, wanted) in cases {
        let mut rig = Rig::armed(true);
        a_canvas(&mut rig);
        let frame = rig.frame();
        rig.fixture.while_pictured = Some(Box::new(happens));
        let asked = rig.request("preview", json!({ "frame": frame, "image": the_bound() }));
        let reply = rig.ask(asked);
        assert_eq!(code(&reply), wanted, "{what}: {reply}");
        gives_nothing(&reply, what);
        assert_eq!(rig.fixture.pictures_taken, 1, "{what}: it was asked for, and not given");
        assert!(rig.session.pictures.kept.is_empty() && !rig.fixture.pictures_in.exists(), "{what}: nothing is kept or left on the disk");
        only_the_approved_window_was_touched(&rig, what);
        // A window that is gone, or whose number another process has, stays refused, and nothing of any other window is looked at: no other is taken for it.
        if wanted == "window_gone" {
            let reads = rig.fixture.trees_read.get();
            let look = rig.ask(rig.request("preview", json!({})));
            assert_eq!(code(&look), "window_gone", "{what}: {look}");
            assert_eq!(rig.fixture.trees_read.get(), reads, "{what}: nothing of another window was read");
        }
    }
    // The person's hands came in while it was made: the lease is held back, and nothing is given.
    let mut rig = Rig::armed(true);
    a_canvas(&mut rig);
    rig.fixture.takes_over = Some(rig.session.interlock.clone());
    let reply = pictured(&mut rig, the_bound());
    assert_eq!(code(&reply), "interrupted", "{reply}");
    gives_nothing(&reply, "the person took the mouse");
    assert_eq!(state_of(&rig), State::Paused(Why::Manual));
    assert!(rig.session.pictures.kept.is_empty() && !rig.fixture.pictures_in.exists());
}

#[test]
fn a_picture_is_of_the_look_that_the_agent_holds_and_of_the_window_where_it_was_looked_at() {
    let mut rig = Rig::armed(true);
    a_canvas(&mut rig);
    let old = rig.frame();
    // The window changed after the look that the agent holds, and a frame that was never given is no look either.
    rig.fixture.trees.get_mut(&FIXTURE_WINDOW).expect("a tree").push(button("New", (100.0, 100.0, 50.0, 20.0)));
    for frame in [old, "f1.000000000000000000000000".to_string()] {
        let asked = rig.request("preview", json!({ "frame": frame, "image": the_bound() }));
        let reply = rig.ask(asked);
        assert_eq!(code(&reply), "stale_frame", "{reply}");
        gives_nothing(&reply, "a frame that is not the look");
    }
    // A picture is of a frame: a request that names none is not one.
    let asked = rig.request("preview", json!({ "image": the_bound() }));
    assert_eq!(code(&rig.ask(asked)), "bad_request");
    assert_eq!(rig.fixture.pictures_taken, 0);
    // The look as it is now is pictured.
    assert_eq!(pictured(&mut rig, the_bound())["ok"], true);
    assert_eq!(rig.fixture.pictures_taken, 1);
    // A window that moved while its elements were read is found out before anything is made.
    let mut rig = Rig::armed(true);
    a_canvas(&mut rig);
    let frame = rig.frame();
    let reads = rig.fixture.windows_read.get();
    rig.fixture.window_moves_at.set(Some(reads + 2));
    let asked = rig.request("preview", json!({ "frame": frame, "image": the_bound() }));
    let reply = rig.ask(asked);
    assert_eq!(code(&reply), "stale_frame", "{reply}");
    assert_eq!(rig.fixture.pictures_taken, 0, "nothing was made of a window that was not where it was looked at");
}

#[test]
fn a_window_that_changed_size_while_it_was_pictured_is_refused_and_the_next_look_is_pictured_at_its_new_size() {
    let mut rig = Rig::armed(true);
    a_canvas(&mut rig);
    let frame = rig.frame();
    rig.fixture.while_pictured = Some(Box::new(|f: &mut Fixture| f.windows[0].width += 40.0));
    let asked = rig.request("preview", json!({ "frame": frame, "image": the_bound() }));
    let reply = rig.ask(asked);
    assert_eq!(code(&reply), "stale_frame", "{reply}");
    gives_nothing(&reply, "a window that was made wider while it was pictured");
    // It is that wide now: the next look is of it, and so is its picture, in the proportion of the window as it is (640 by 400).
    let again = pictured(&mut rig, the_bound());
    assert_eq!(again["ok"], true, "{again}");
    let image = &again["evidence"]["image"];
    let (width, height) = (image["width"].as_u64().expect("a width"), image["height"].as_u64().expect("a height"));
    assert_eq!(width * 400, height * 640, "{width} x {height}");
    assert_eq!(rig.fixture.pictures_taken, 2);
}

#[test]
fn a_window_that_is_covered_is_given_as_its_own_picture_by_its_number_and_is_still_not_pointed_at() {
    let mut rig = Rig::armed(true);
    rig.fixture.trees.insert(FIXTURE_WINDOW, vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0)), button("Save", (120.0, 240.0, 80.0, 28.0))]);
    // A window of another app over all of it.
    rig.fixture.put_in_front(90, (100.0, 80.0, 600.0, 400.0), 1.0);
    let frame = rig.frame();
    let asked = rig.request("preview", json!({ "frame": frame, "image": the_bound() }));
    let reply = rig.ask(asked);
    assert_eq!(reply["ok"], true, "{reply}");
    let image = &reply["evidence"]["image"];
    let (width, height) = (image["width"].as_u64().expect("a width"), image["height"].as_u64().expect("a height"));
    assert_eq!(width * 400, height * 600, "the window's own proportion, whatever is over it ({width} x {height})");
    assert_eq!(rig.fixture.pictured_ids, vec![FIXTURE_WINDOW], "it is asked for by its number, and nothing else is pictured");
    // What a person could not see is not pointed at.
    let save = json!({ "role": "AXButton", "label": "Save" });
    let show = rig.request("show", json!({ "frame": frame, "selector": save }));
    assert_eq!(code(&rig.ask(show)), "occluded");
}

#[test]
fn after_a_press_the_look_from_before_is_no_look_to_picture_by_and_the_next_look_is_pictured_as_the_window_is_now() {
    let mut rig = Rig::armed(true);
    rig.fixture.trees.insert(FIXTURE_WINDOW, vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0)), button("Save", (120.0, 240.0, 80.0, 28.0))]);
    let save = json!({ "role": "AXButton", "label": "Save" });
    let frame = rig.frame();
    let asked = rig.request("preview", json!({ "frame": frame, "image": the_bound() }));
    let before = rig.ask(asked);
    assert_eq!(before["ok"], true, "{before}");
    let press = rig.request("act", json!({ "frame": frame, "selector": save, "action": "press" }));
    let pressed = rig.ask(press);
    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(rig.fixture.pressed.len(), 1);
    // The press is made and the window shows something new. The look from before is no look to picture it by, and nothing is made for it.
    rig.fixture.trees.get_mut(&FIXTURE_WINDOW).expect("a tree").push(node("AXStaticText", "Saved", (120.0, 300.0, 80.0, 20.0)));
    let asked = rig.request("preview", json!({ "frame": frame, "image": the_bound() }));
    let stale = rig.ask(asked);
    assert_eq!(code(&stale), "stale_frame", "{stale}");
    gives_nothing(&stale, "the look from before the press");
    assert_eq!(rig.fixture.pictures_taken, 1, "nothing was made for the old look");
    // A new look is one, and what is given for it is made now, of that look and no other: nothing from before was kept to be given instead.
    let fresh = rig.frame();
    assert_ne!(fresh, frame);
    let asked = rig.request("preview", json!({ "frame": fresh, "image": the_bound() }));
    let after = rig.ask(asked);
    assert_eq!(after["ok"], true, "{after}");
    assert_eq!(after["evidence"]["frame"], json!(fresh), "{after}");
    assert_eq!(after["evidence"]["masked"], true, "{after}");
    assert_eq!(rig.fixture.pictures_taken, 2);
    assert!(rig.session.pictures.kept.is_empty() && !rig.fixture.pictures_in.exists());
}

#[test]
fn a_window_asked_for_with_only_true_is_still_a_file_and_says_nothing_of_masked() {
    let mut rig = Rig::armed(true);
    a_canvas(&mut rig);
    let frame = rig.frame();
    let asked = rig.request("preview", json!({ "frame": frame, "image": true }));
    let reply = rig.ask(asked);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["evidence"]["image"]["available"], true, "{reply}");
    assert!(reply["evidence"]["image"].get("data").is_none() && reply["evidence"].get("masked").is_none(), "{reply}");
    assert_eq!(rig.fixture.pictures_taken, 1);
}

/// A folder of the test's own for the files of pictures, taken away with it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("cursio-attended-test-bytes-{}-{made}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a folder of the test's own");
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A file that holds the head of a PNG of the size that is given and made-up pixels that weigh more the larger the picture is: what the system's tool would leave.
fn made_up(file: &Path, wide: u32, high: u32) {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend_from_slice(&wide.to_be_bytes());
    png.extend_from_slice(&high.to_be_bytes());
    png.extend_from_slice(&[8, 6, 0, 0, 0]);
    let weight = (u64::from(wide) * u64::from(high) / 50) as usize + 40;
    png.extend(b"made-up pixels ".iter().copied().cycle().take(weight));
    std::fs::write(file, png).expect("a file of the test's own");
}

/// What the system's tool does to a file when it is asked for a side: the picture is made no longer than that, in its own proportion, and never larger than it was.
fn made_smaller(file: &Path, side: u32) {
    let Some((wide, high)) = png_header(file) else { return };
    let longest = wide.max(high);
    if longest > side {
        let scaled = |part: u32| (u64::from(part) * u64::from(side) / u64::from(longest)).max(1) as u32;
        made_up(file, scaled(wide), scaled(high));
    }
}

#[test]
fn a_picture_is_made_smaller_a_quarter_at_a_time_until_it_is_light_enough_and_a_failure_names_no_file() {
    let folder = Folder::new();
    let file = folder.0.join("window.png");
    let place = folder.0.to_string_lossy().to_string();
    // As light as it is at the side that was named: it is asked for that side, and no other.
    made_up(&file, 1200, 800);
    let mut sides = Vec::new();
    let png = fit_png(&file, 768, 1_000_000, &|| true, |path, side| {
        sides.push(side);
        made_smaller(path, side);
    })
    .expect("a picture");
    assert_eq!(sides, [768]);
    assert_eq!(crate::screen::png_size(&png), Some((768, 512)));
    // Too heavy at that side: a quarter smaller, and again, and it stops at the first that is light enough.
    made_up(&file, 1200, 800);
    let mut sides = Vec::new();
    let png = fit_png(&file, 768, 5_000, &|| true, |path, side| {
        sides.push(side);
        made_smaller(path, side);
    })
    .expect("a picture");
    assert_eq!(sides, [768, 576]);
    assert!(png.len() <= 5_000 && crate::screen::png_size(&png).is_some_and(|(wide, high)| wide.max(high) <= 576), "{} bytes", png.len());
    // Too heavy at every side that still says something: it is not made, and the words do not say where the file was.
    made_up(&file, 1200, 800);
    let mut sides = Vec::new();
    let why = fit_png(&file, 768, 1_000, &|| true, |path, side| {
        sides.push(side);
        made_smaller(path, side);
    })
    .expect_err("too heavy");
    assert_eq!(sides, [768, 576, 432, 324], "a quarter at a time, and no further than a side that says something");
    assert!(sides.windows(2).all(|pair| pair[1] < pair[0]) && sides.iter().all(|side| *side >= SCREEN_LEAST_SIDE));
    assert!(!why.contains(&place) && !why.contains(".png"), "{why}");
    // A file that is not there, and one that is far too large to be a picture of a window, are not read, and say nothing of where they were.
    let gone = fit_png(&folder.0.join("gone.png"), 768, 1_000_000, &|| true, |_, _| {}).expect_err("no file");
    assert!(!gone.contains(&place) && !gone.contains(".png"), "{gone}");
    let huge = folder.0.join("huge.png");
    std::fs::File::create(&huge).and_then(|made| made.set_len(SCREEN_MOST_READ + 1)).expect("a sparse file");
    let far = fit_png(&huge, 768, u64::MAX, &|| true, |_, _| {}).expect_err("too large");
    assert!(!far.contains(&place) && !far.contains(".png"), "{far}");
}

#[test]
fn what_the_link_of_the_mac_asks_for_a_window_is_answered_with_a_picture_that_the_link_gives_on() {
    // The link of the Mac as the host builds it, over this adapter and the made-up window: it asks as it asks the Mac, and what it takes of the answer is all that goes on.
    let stage = Arc::new(Stage::new());
    let bound = stage.pick(STAGE_WINDOW).expect("the window is there");
    stage.run().1.trees.insert(FIXTURE_WINDOW, vec![node("AXGroup", "", (100.0, 100.0, 500.0, 300.0))]);
    let target = Target::Window { window: bound.window.clone(), generation: bound.generation.clone() };
    stage.arm(Grant { thread: "t1".into(), lease: "lease-1".into(), target, acts: true, seconds: 600 }).expect("armed");
    let mac = attended::Mac::new({
        let stage = stage.clone();
        move |request: &Value| stage.call(request)
    });
    mac.seat("t1", "agent-1");
    let call = |frame: Option<&str>, op: &str, more: Value| -> Value {
        let lease = LeaseFacts {
            id: "lease-1".to_string(),
            thread: "t1".to_string(),
            window: bound.window.clone(),
            generation: bound.generation.clone(),
            frame: frame.map(str::to_string),
            scope: attended::Scope::Window,
            authority: Authority::Do,
            left_ms: 1_000,
            paused: false,
        };
        let host = Host { thread: "t1".to_string(), caller: Caller::Agent, now_ms: 5, lease: Some(lease), target: None };
        let mut request = json!({ "v": 1, "op": op, "lease": "lease-1", "window": bound.window, "generation": bound.generation, "scope": "window" });
        for (key, value) in more.as_object().into_iter().flatten() {
            request[key.as_str()] = value.clone();
        }
        request["host"] = host.to_value();
        request
    };
    // A look first, as an agent makes it: the frame that it gives is the one that a picture is asked for.
    let looked = mac.handle(&call(None, "preview", json!({})));
    assert_eq!(looked["ok"], true, "{looked}");
    let frame = looked["frame"].as_str().expect("a frame").to_string();
    let said = mac.handle(&call(Some(&frame), "preview", json!({ "frame": frame, "image": the_bound() })));
    assert_eq!(said["ok"], true, "{said}");
    let asked = stage.asked().last().cloned().expect("the Mac was asked");
    assert_eq!(
        asked,
        json!({
            "v": 1, "op": "preview", "thread": "t1", "lease": "lease-1", "window": bound.window, "generation": bound.generation,
            "frame": frame, "scope": "window", "image": { "max_side": 768, "max_bytes": 262_144 }
        }),
        "the Mac is asked for bytes within a bound, as a look is asked, and for no agent by name"
    );
    // What the link gives on is bytes with a size and the word that nothing protected was in view, of what was lent and the frame that was asked for.
    let image = said["evidence"]["image"].as_object().expect("a picture");
    let mut keys: Vec<&str> = image.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["data", "height", "mime", "width"], "{said}");
    assert_eq!(said["evidence"]["masked"], true, "{said}");
    assert_eq!((said["window"].as_str(), said["generation"].as_str(), said["frame"].as_str()), (Some(bound.window.as_str()), Some(bound.generation.as_str()), Some(frame.as_str())));
    assert!(!said.to_string().contains("\"path\"") && !said.to_string().contains(".png"), "{said}");
    // A window that shows a password, and one whose elements cannot be read to the end, are refused by the link in its own words, with no picture in them.
    for (what, tree, wanted) in [("a password field", form(), "protected"), ("elements cut short", cut_short(), "failed")] {
        stage.run().1.trees.insert(FIXTURE_WINDOW, tree);
        let looked = mac.handle(&call(None, "preview", json!({})));
        assert_eq!(looked["ok"], true, "{what}: {looked}");
        let frame = looked["frame"].as_str().expect("a frame").to_string();
        let said = mac.handle(&call(Some(&frame), "preview", json!({ "frame": frame, "image": the_bound() })));
        assert_eq!((said["ok"].clone(), said["code"].as_str()), (json!(false), Some(wanted)), "{what}: {said}");
        assert!(!said.to_string().contains("\"image\"") && !said.to_string().contains("fixture-secret-value"), "{what}: {said}");
    }
}

#[test]
fn revoked_during_capture_discards_bytes_and_a_fresh_authorized_retry_uses_the_same_window() {
    for recording in [true, false] {
        let mut rig = Rig::armed(false);
        a_canvas(&mut rig);
        rig.fixture.while_pictured = Some(Box::new(move |fixture| {
            if recording {
                fixture.record = false;
            } else {
                fixture.control = false;
            }
        }));
        let denied = pictured(&mut rig, the_bound());
        assert_eq!(code(&denied), if recording { "no_recording" } else { "no_accessibility" });
        assert!(denied.get("evidence").is_none());
        rig.fixture.control = true;
        rig.fixture.record = true;
        rig.fixture.move_window(FIXTURE_WINDOW, 20.0);
        rig.fixture.displays[0].scale = 1.0;
        assert_eq!(pictured(&mut rig, the_bound())["ok"], true);
        assert_eq!(rig.fixture.pictured_ids, [FIXTURE_WINDOW, FIXTURE_WINDOW]);
        assert!(rig.fixture.pictured_screens.is_empty());
    }
}

#[test]
fn cancellation_during_scaling_stops_before_reading_or_retrying() {
    let folder = Folder::new();
    let file = folder.0.join("cancel.png");
    made_up(&file, 900, 600);
    let active = std::cell::Cell::new(true);
    let result = fit_png(&file, 768, 1_000_000, &|| active.get(), |_, _| active.set(false));
    assert!(result.is_err());
    assert!(fit_png(&file, 900, 1_000_000, &|| true, |_, _| {}).is_ok());
}

#[test]
fn a_foreign_thread_cannot_reuse_the_selected_windows_frame() {
    let mut rig = Rig::armed(false);
    a_canvas(&mut rig);
    let frame = rig.frame();
    let ask = rig.request("preview", json!({ "frame": frame, "image": the_bound() }));
    let mut foreign = ask.clone();
    foreign["thread"] = json!("thread-2");
    assert_eq!(code(&rig.ask(foreign)), "context_mismatch");
    assert!(rig.fixture.pictured_ids.is_empty());
    assert_eq!(rig.ask(ask)["ok"], true);
    assert_eq!(rig.fixture.pictured_ids, [FIXTURE_WINDOW]);
    assert!(rig.fixture.pictured_screens.is_empty());
}

#[test]
fn movement_during_the_final_tree_read_discards_the_capture() {
    let mut rig = Rig::armed(false);
    a_canvas(&mut rig);
    rig.fixture.while_pictured = Some(Box::new(|fixture| {
        // The first enumeration checks the capture. The second checks the completed AX read.
        fixture.window_moves_at.set(Some(fixture.windows_read.get() + 2));
    }));
    let reply = pictured(&mut rig, the_bound());
    assert_eq!(code(&reply), "stale_frame");
    gives_nothing(&reply, "moved during inspection");
    rig.fixture.window_moves_at.set(None);
    assert_eq!(pictured(&mut rig, the_bound())["ok"], true);
    assert_eq!(rig.fixture.pictured_ids, [FIXTURE_WINDOW, FIXTURE_WINDOW]);
    assert!(rig.fixture.pictured_screens.is_empty());
}
