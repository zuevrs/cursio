//! A picture counted by what became of it, over a fake window and no real screen, agent, client or capture. A picture is counted when it is offered, with the id that the
//! one it is for answers with. One that it refuses (stale, of a kind it cannot take, unmasked, for another recipient, too large) was never given, so it goes back to the yes and
//! its screen may be pictured again; and none of that gives a yes more than it allows: the first word on a picture is the only one, it is the host's and never an agent's, it is
//! for an open offer of the lease that made it, and a yes gives back only so many.

use super::budget::{Asked, shape};
use super::fake::Fake;
use super::rig::Rig;
use super::{Asker, Authority, Cause, Grant, MOST_IMAGE_RETRIES, MOST_IMAGES, MOST_LOOKS_PER_MINUTE, Receipt, Signal, Stats};
use crate::testkit::slack_for;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::mpsc;
use std::sync::{Arc, Barrier, Mutex};
use std::time::Duration;

const THREAD: &str = "thread-1";

/// What a receiver can say for a picture it did not take: every reason, so that none is left to count as given.
const CAUSES: [Cause; 6] = [Cause::Stale, Cause::Unsupported, Cause::Unmasked, Cause::Recipient, Cause::Oversized, Cause::Other];

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("none")
}

fn over() -> (Rig, Grant) {
    let rig = Rig::over(Fake::new("Fixture").with_picture(10));
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    (rig, grant)
}

/// A look at the window that asks for the picture of `frame`.
fn picture_of(rig: &Rig, grant: &Grant, frame: &Value) -> Value {
    rig.ask(
        &Rig::agent(THREAD),
        json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame, "image": true }),
    )
}

/// The id that an offered picture came with: what the one it is for answers with.
fn id_of(reply: &Value) -> String {
    reply["evidence"]["receipt"].as_str().unwrap_or_else(|| panic!("a picture is offered with an id: {reply}")).to_string()
}

/// The frame of what the agent holds first.
fn first_screen(rig: &Rig, grant: &Grant) -> Value {
    rig.look(THREAD, grant)["frame"].clone()
}

/// The screen changes and the agent reads it again: the frame it holds now.
fn next_screen(rig: &Rig, grant: &Grant) -> Value {
    rig.fake.change();
    let looked = rig.look(THREAD, grant);
    assert_eq!(looked["ok"], true, "{looked}");
    looked["frame"].clone()
}

/// How many more pictures the yes gives, each of a screen that is new and with no word said on any: what is left of it.
fn left(rig: &Rig, grant: &Grant) -> u32 {
    let mut given = 0;
    loop {
        let reply = picture_of(rig, grant, &next_screen(rig, grant));
        if reply["ok"] != true {
            assert_eq!(code(&reply), "budget", "{reply}");
            return given;
        }
        given += 1;
    }
}

fn counts(rig: &Rig) -> (u32, u32) {
    let stats = rig.controller.stats(THREAD);
    (stats.images, stats.images_given_back)
}

#[test]
fn a_picture_is_counted_when_it_is_offered_and_comes_with_the_id_that_its_receiver_answers_with() {
    let (rig, grant) = over();
    let looked = rig.look(THREAD, &grant);
    assert!(looked["evidence"].get("receipt").is_none(), "a look with no picture in it has nothing to answer for: {looked}");
    let frame = looked["frame"].clone();
    let offered = picture_of(&rig, &grant, &frame);
    assert_eq!(offered["ok"], true, "{offered}");
    assert!(offered["evidence"]["image"].is_object(), "{offered}");
    let id = id_of(&offered);
    assert!(!id.is_empty());
    assert_eq!(counts(&rig), (1, 0), "counted at once: a receiver that says nothing has been given it");
    // Another screen is another picture, and has an id of its own.
    let other = picture_of(&rig, &grant, &next_screen(&rig, &grant));
    assert_ne!(id_of(&other), id);
    assert_eq!(counts(&rig), (2, 0));
}

#[test]
fn a_picture_that_is_held_back_has_no_id_and_is_not_counted() {
    let (rig, grant) = over();
    let frame = first_screen(&rig, &grant);
    // A bound of 1 holds back the 4 by 3 picture of the backend.
    let held = rig.ask(
        &Rig::agent(THREAD),
        json!({
            "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
            "image": { "max_side": 1, "max_bytes": 1 },
        }),
    );
    assert_eq!(held["ok"], true, "{held}");
    assert!(held["evidence"].get("image").is_none() && held["evidence"].get("receipt").is_none(), "{held}");
    assert_eq!(counts(&rig), (0, 0));
}

#[test]
fn an_id_that_a_backend_sent_is_not_passed_on_and_the_controller_gives_its_own() {
    let picture = json!({ "mime": "image/png", "width": 4, "height": 3, "data": "AAAA" });
    let asked = Some(Asked { bound: None, hidden: false });
    let shaped = shape(None, Some(json!({ "image": picture, "receipt": "picture-1", "masked": true })), asked);
    assert!(shaped.picture);
    let evidence = shaped.evidence.expect("the evidence is kept");
    assert!(evidence.get("receipt").is_none(), "an id is the controller's alone: {evidence}");
    assert!(evidence.get("image").is_some(), "{evidence}");
    let unasked = shape(None, Some(json!({ "receipt": "picture-1" })), None);
    assert!(unasked.evidence.expect("the evidence is kept").get("receipt").is_none());
}

#[test]
fn a_picture_that_its_receiver_refuses_is_given_back_whatever_the_reason_and_its_screen_may_be_pictured_again() {
    for cause in CAUSES {
        let (rig, grant) = over();
        let frame = first_screen(&rig, &grant);
        let id = id_of(&picture_of(&rig, &grant, &frame));
        // Until there is a word it is given, and a screen is pictured once.
        assert_eq!(code(&picture_of(&rig, &grant, &frame)), "budget", "{cause:?}");
        let logged = rig.log.locked().len();
        assert!(rig.controller.receipt(THREAD, &id, Receipt::Refused(cause)), "{cause:?}: the first word is news");
        assert_eq!(counts(&rig), (0, 1), "{cause:?}: it was not given, so it is not counted as given");
        assert!(rig.log.locked()[logged..].iter().any(|line| line.contains(cause.word())), "{cause:?}: the log says why: {}", rig.logged());
        // The same screen, with nothing changed since: it is pictured again, and the new picture has an id of its own.
        let again = picture_of(&rig, &grant, &frame);
        assert_eq!(again["ok"], true, "{cause:?}: {again}");
        assert_ne!(id_of(&again), id, "{cause:?}");
        assert_eq!(counts(&rig), (1, 1), "{cause:?}");
    }
}

#[test]
fn a_stale_picture_that_is_given_back_frees_its_place_in_the_yes_and_not_the_screen_that_was_left() {
    let (rig, grant) = over();
    let old = first_screen(&rig, &grant);
    let id = id_of(&picture_of(&rig, &grant, &old));
    // The screen changed and was read again while the picture was on its way, and its receiver saw that it was of the screen before.
    let new = next_screen(&rig, &grant);
    assert!(rig.controller.receipt(THREAD, &id, Receipt::Refused(Cause::Stale)));
    assert_eq!(counts(&rig), (0, 1));
    let behind = picture_of(&rig, &grant, &old);
    assert_eq!(code(&behind), "stale", "a picture is of the screen that was seen last, whatever was given back: {behind}");
    assert_eq!(counts(&rig), (0, 1), "a picture that was refused by the core is not counted");
    assert_eq!(picture_of(&rig, &grant, &new)["ok"], true);
    assert_eq!(counts(&rig), (1, 1));
}

#[test]
fn a_picture_that_was_taken_stays_counted_and_no_later_word_changes_it() {
    let (rig, grant) = over();
    let frame = first_screen(&rig, &grant);
    let id = id_of(&picture_of(&rig, &grant, &frame));
    assert!(rig.controller.receipt(THREAD, &id, Receipt::Taken));
    for said in [Receipt::Taken, Receipt::Taken, Receipt::Refused(Cause::Stale), Receipt::Refused(Cause::Other)] {
        assert!(!rig.controller.receipt(THREAD, &id, said), "{said:?}: it has its word, and the first word is the only one");
    }
    assert_eq!(counts(&rig), (1, 0));
    assert_eq!(code(&picture_of(&rig, &grant, &frame)), "budget", "a screen that was given is not pictured twice");
}

#[test]
fn the_first_word_on_a_picture_is_the_only_one_and_a_refusal_is_given_back_once() {
    let (rig, grant) = over();
    let first = id_of(&picture_of(&rig, &grant, &first_screen(&rig, &grant)));
    let second = id_of(&picture_of(&rig, &grant, &next_screen(&rig, &grant)));
    assert_ne!(first, second);
    assert!(rig.controller.receipt(THREAD, &first, Receipt::Refused(Cause::Unmasked)));
    for _ in 0..3 {
        assert!(!rig.controller.receipt(THREAD, &first, Receipt::Refused(Cause::Unmasked)), "the same refusal again is nothing");
    }
    assert!(!rig.controller.receipt(THREAD, &first, Receipt::Taken), "a refusal is not taken back");
    assert_eq!(counts(&rig), (1, 1), "the second picture is still counted: the first was given back once and not four times");
    assert_eq!(left(&rig, &grant), MOST_IMAGES - 1);
}

#[test]
fn a_late_word_on_a_picture_that_was_given_back_does_not_touch_the_picture_that_came_after_it() {
    let (rig, grant) = over();
    let frame = first_screen(&rig, &grant);
    let first = id_of(&picture_of(&rig, &grant, &frame));
    assert!(rig.controller.receipt(THREAD, &first, Receipt::Refused(Cause::Stale)));
    // The same screen, pictured again: the second picture is counted, and the first one's words arrive late.
    let second = id_of(&picture_of(&rig, &grant, &frame));
    for said in [Receipt::Refused(Cause::Stale), Receipt::Taken, Receipt::Refused(Cause::Other)] {
        assert!(!rig.controller.receipt(THREAD, &first, said), "{said:?}");
    }
    assert_eq!(counts(&rig), (1, 1));
    assert_eq!(code(&picture_of(&rig, &grant, &frame)), "budget", "the second picture is still the one that was given for this screen");
    // The second has its word still to say.
    assert!(rig.controller.receipt(THREAD, &second, Receipt::Refused(Cause::Oversized)));
    assert_eq!(counts(&rig), (0, 2));
    assert_eq!(picture_of(&rig, &grant, &frame)["ok"], true);
}

#[test]
fn a_word_that_is_not_for_an_open_offer_of_the_lease_of_this_thread_is_nothing() {
    let (rig, grant) = over();
    rig.open("thread-2");
    let frame = first_screen(&rig, &grant);
    let id = id_of(&picture_of(&rig, &grant, &frame));
    let long = "x".repeat(100_000);
    let cases = [
        ("another Thread that is open", "thread-2", id.as_str()),
        ("a Thread that is not open", "nobody", id.as_str()),
        ("no Thread", "", id.as_str()),
        ("no id", THREAD, ""),
        ("an id that was never offered", THREAD, "picture-9999"),
        ("the lease's own id", THREAD, grant.lease.as_str()),
        ("an id that is far too long", THREAD, long.as_str()),
    ];
    for (what, thread, said_id) in cases {
        for said in [Receipt::Refused(Cause::Other), Receipt::Taken] {
            assert!(!rig.controller.receipt(thread, said_id, said), "{what}: {said:?}");
        }
    }
    assert_eq!(counts(&rig), (1, 0));
    assert_eq!(code(&picture_of(&rig, &grant, &frame)), "budget", "the picture is still given");
    assert_eq!(rig.controller.stats("thread-2"), Stats::default(), "nothing of it reached the other Thread");
}

#[test]
fn a_picture_of_a_lease_that_is_over_is_not_given_back_to_the_lease_that_follows_it() {
    let (rig, grant) = over();
    let old = id_of(&picture_of(&rig, &grant, &first_screen(&rig, &grant)));
    assert!(rig.controller.signal(Signal::Stop));
    assert!(!rig.controller.receipt(THREAD, &old, Receipt::Refused(Cause::Stale)), "nothing is lent to the Thread now");
    // A new yes, and a picture of its own.
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = first_screen(&rig, &grant);
    let fresh = id_of(&picture_of(&rig, &grant, &frame));
    assert_ne!(fresh, old);
    for said in [Receipt::Refused(Cause::Stale), Receipt::Taken] {
        assert!(!rig.controller.receipt(THREAD, &old, said), "the word is for the yes that is over: {said:?}");
    }
    assert_eq!(counts(&rig), (2, 0), "the Thread's count is of its life, and nothing was given back");
    assert_eq!(code(&picture_of(&rig, &grant, &frame)), "budget");
    assert_eq!(left(&rig, &grant), MOST_IMAGES - 1, "the new yes has its own pictures, and has used one");
    // A Thread that is over has no word to say at all.
    rig.controller.thread_ended(THREAD);
    assert!(!rig.controller.receipt(THREAD, &fresh, Receipt::Refused(Cause::Other)));
    assert_eq!(rig.controller.stats(THREAD), Stats::default());
}

#[test]
fn a_receiver_that_says_nothing_never_gets_more_than_the_yes_allows() {
    let (rig, grant) = over();
    let mut frame = first_screen(&rig, &grant);
    for given in 1..=MOST_IMAGES {
        let reply = picture_of(&rig, &grant, &frame);
        assert_eq!(reply["ok"], true, "{given}: {reply}");
        assert_eq!(counts(&rig), (given, 0));
        frame = next_screen(&rig, &grant);
    }
    let over = picture_of(&rig, &grant, &frame);
    assert_eq!(code(&over), "budget", "{over}");
    assert_eq!(counts(&rig), (MOST_IMAGES, 0));
}

#[test]
fn a_yes_gives_back_so_many_refused_pictures_and_no_more() {
    let (rig, grant) = over();
    let mut frame = first_screen(&rig, &grant);
    let mut offers = 0;
    loop {
        let reply = picture_of(&rig, &grant, &frame);
        if reply["ok"] != true {
            assert_eq!(code(&reply), "budget", "{reply}");
            break;
        }
        offers += 1;
        assert!(rig.controller.receipt(THREAD, &id_of(&reply), Receipt::Refused(Cause::Unsupported)), "each is a first word, and news");
        frame = next_screen(&rig, &grant);
        assert!(offers <= MOST_IMAGES + MOST_IMAGE_RETRIES, "the yes is never asked for more");
    }
    assert_eq!(offers, MOST_IMAGES + MOST_IMAGE_RETRIES, "so many given back, and then every offer is counted again");
    assert_eq!(counts(&rig), (MOST_IMAGES, MOST_IMAGE_RETRIES));
    // And the yes has no picture left, for the screen that is held now or for any other.
    let frame = first_screen(&rig, &grant);
    assert_eq!(code(&picture_of(&rig, &grant, &frame)), "budget");
}

#[test]
fn giving_a_picture_back_gives_back_no_look_of_the_minute_and_lifts_no_hold() {
    let (rig, grant) = over();
    let frame = first_screen(&rig, &grant);
    let id = id_of(&picture_of(&rig, &grant, &frame));
    // The picture was a look, and so was every one since: the minute is spent.
    for _ in 2..MOST_LOOKS_PER_MINUTE {
        assert_eq!(rig.look(THREAD, &grant)["ok"], true);
    }
    assert!(rig.controller.receipt(THREAD, &id, Receipt::Refused(Cause::Stale)));
    let asked = rig.fake.seen().len();
    let spent = picture_of(&rig, &grant, &frame);
    assert_eq!(code(&spent), "budget", "{spent}");
    assert_eq!(rig.fake.seen().len(), asked, "the window was not asked");
    rig.wait(60_000);
    let next = picture_of(&rig, &grant, &frame);
    assert_eq!(next["ok"], true, "the minute went by, and the picture was given back: {next}");

    // A window that is held back stays held back: a word on a picture takes no power away and gives none.
    let id = id_of(&next);
    assert!(rig.controller.signal(Signal::ManualInput));
    assert!(rig.controller.receipt(THREAD, &id, Receipt::Refused(Cause::Other)), "the word is still heard: it only takes from what was given");
    let held = picture_of(&rig, &grant, &frame);
    assert_eq!(held["ok"], false, "{held}");
    assert!(rig.controller.state(THREAD).lent.is_some_and(|lent| lent.held.is_some()), "still held");
}

#[test]
fn nothing_an_agent_sends_gives_a_picture_back() {
    let (rig, grant) = over();
    let frame = first_screen(&rig, &grant);
    let id = id_of(&picture_of(&rig, &grant, &frame));
    let with = |more: Value| {
        let mut request = json!({ "v": 1, "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame });
        for (key, value) in more.as_object().into_iter().flatten() {
            request[key.as_str()] = value.clone();
        }
        request
    };
    let tries = [
        with(json!({ "op": "receipt", "id": id, "said": "refused" })),
        with(json!({ "op": "receipt", "receipt": id })),
        with(json!({ "op": "preview", "receipt": id })),
        with(json!({ "op": "preview", "image": true, "receipt": { "id": id, "said": "refused" } })),
        with(json!({ "op": "preview", "image": { "max_side": 512, "max_bytes": 1_000, "receipt": id } })),
        with(json!({ "op": "preview", "image": true, "refused": id })),
        with(json!({ "op": "preview", "image": false, "not_taken": id })),
    ];
    for asker in [Rig::agent(THREAD), Rig::person(), Asker::new(THREAD, super::Caller::Bot)] {
        for request in &tries {
            let reply = rig.controller.handle(&asker, request);
            assert_eq!(reply["ok"], false, "{request}: {reply}");
        }
    }
    assert_eq!(counts(&rig), (1, 0));
    assert_eq!(code(&picture_of(&rig, &grant, &frame)), "budget", "the picture is still given for its screen");
    // Its receiver can still say what became of it.
    assert!(rig.controller.receipt(THREAD, &id, Receipt::Refused(Cause::Unsupported)));
}

#[test]
fn many_words_at_once_on_one_picture_settle_it_once() {
    let (rig, grant) = over();
    let first = id_of(&picture_of(&rig, &grant, &first_screen(&rig, &grant)));
    let _second = id_of(&picture_of(&rig, &grant, &next_screen(&rig, &grant)));
    let said = [Receipt::Taken, Receipt::Refused(Cause::Stale), Receipt::Refused(Cause::Recipient), Receipt::Refused(Cause::Other)];
    let start = Barrier::new(16);
    let news: u32 = std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..16)
            .map(|at| {
                let (rig, first, start) = (&rig, &first, &start);
                scope.spawn(move || {
                    start.wait();
                    u32::from(rig.controller.receipt(THREAD, first, said[at % said.len()]))
                })
            })
            .collect();
        jobs.into_iter().map(|job| job.join().expect("a word on a picture does not panic")).sum()
    });
    assert_eq!(news, 1, "one word was the first, whoever said it");
    let stats = rig.controller.stats(THREAD);
    // Taken or refused, the first picture was settled once: given back once, or not at all. The second stays counted.
    assert_eq!(stats.images + stats.images_given_back, 2, "{stats:?}");
    assert!(stats.images_given_back <= 1, "{stats:?}");
    assert_eq!(left(&rig, &grant), MOST_IMAGES - stats.images);
}

#[test]
fn words_and_asks_at_once_never_take_a_yes_past_its_bounds() {
    let (rig, grant) = over();
    let (send, hear) = mpsc::channel::<String>();
    let hear = Mutex::new(hear);
    let (offers, news) = std::thread::scope(|scope| {
        // Two receivers refuse what they are told of, and each word is said twice: the second is a duplicate that comes in with the first.
        let receivers: Vec<_> = (0..2)
            .map(|_| {
                let (rig, hear) = (&rig, &hear);
                scope.spawn(move || {
                    let mut news = 0;
                    loop {
                        let told = hear.locked().recv();
                        let Ok(id) = told else { return news };
                        for _ in 0..2 {
                            news += u32::from(rig.controller.receipt(THREAD, &id, Receipt::Refused(Cause::Oversized)));
                        }
                    }
                })
            })
            .collect();
        let mut offers = 0;
        let mut frame = first_screen(&rig, &grant);
        loop {
            let reply = picture_of(&rig, &grant, &frame);
            if reply["ok"] != true {
                assert_eq!(code(&reply), "budget", "{reply}");
                break;
            }
            offers += 1;
            send.send(id_of(&reply)).expect("the receivers listen");
            frame = next_screen(&rig, &grant);
            assert!(offers <= MOST_IMAGES + MOST_IMAGE_RETRIES, "the yes is never asked for more");
        }
        drop(send);
        let news: u32 = receivers.into_iter().map(|job| job.join().expect("a word on a picture does not panic")).sum();
        (offers, news)
    });
    let stats = rig.controller.stats(THREAD);
    assert_eq!(news, offers, "each picture had one first word, and the duplicates were nothing");
    assert_eq!(stats.images + stats.images_given_back, offers, "every picture is counted once: as given, or as given back ({stats:?})");
    assert!(stats.images <= MOST_IMAGES && stats.images_given_back <= MOST_IMAGE_RETRIES, "{stats:?}");
}

#[test]
fn a_word_on_a_picture_is_heard_while_a_request_is_in_the_middle_of_the_window() {
    let (rig, grant) = over();
    let frame = first_screen(&rig, &grant);
    let id = id_of(&picture_of(&rig, &grant, &frame));
    // The policy thinks about a click, and while it does the picture's receiver says it did not take it: that must not wait for the click.
    let heard = Arc::new(Mutex::new(Vec::new()));
    *rig.during.locked() = Some(Arc::new({
        let (controller, heard) = (rig.controller.clone(), heard.clone());
        move || {
            let (controller, id) = (controller.clone(), id.clone());
            let (tell, hear) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = tell.send(controller.receipt(THREAD, &id, Receipt::Refused(Cause::Stale)));
            });
            heard.locked().push(hear.recv_timeout(slack_for(Duration::from_secs(20))).ok());
        }
    }));
    let clicked = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(clicked["ok"], true, "{clicked}");
    assert_eq!(*heard.locked(), [Some(true)], "the word was heard in the middle of the request, and was news");
    assert_eq!(counts(&rig), (0, 1));
}
