//! The download of the model, shown on a fake road that serves, cuts, lies and stops on cue, and on the real `curl` asking a server of the test's own on this computer.

use super::*;
use crate::speech::local::fake_tests::{Act, Fake, digest, model_bytes, model_of};
use crate::speech::local::store::Store;
use crate::speech::local::verify::Head;
use crate::testkit::release_server::{ReleaseServer, Served, system_curl};
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;

const NOW: u64 = 1_700_000_000;

struct Setup {
    // The folder goes when this does.
    _scratch: Scratch,
    store: Store,
    bytes: Vec<u8>,
    model: Model,
}

fn setup(name: &str, len: usize) -> Setup {
    let scratch = Scratch::new(name);
    let store = Store::new(scratch.path().join("speech"));
    let bytes = model_bytes(len);
    let model = model_of(&bytes);
    Setup { _scratch: scratch, store, bytes, model }
}

fn put_part(s: &Setup, bytes: &[u8]) {
    s.store.make_dir(&s.model).unwrap();
    std::fs::write(s.store.part(&s.model), bytes).unwrap();
}

/// A run with no stop and room, and every event it told.
fn go(s: &Setup, fake: &mut Fake) -> (Outcome, Vec<Event>) {
    go_with(s, fake, Some(u64::MAX), &Cancel::new())
}

fn go_with(s: &Setup, fake: &mut Fake, room: Option<u64>, stop: &Cancel) -> (Outcome, Vec<Event>) {
    let mut events = Vec::new();
    let outcome = run(&s.store, &s.model, fake, &|_| room, NOW, &mut |event| events.push(event), stop);
    if outcome != Outcome::Busy {
        assert!(!s.store.dir(&s.model).join(".lock").exists(), "a run leaves no lock behind: {outcome:?}");
    }
    (outcome, events)
}

fn fetched(events: &[Event]) -> Vec<u64> {
    events.iter().filter_map(|event| if let Event::Fetched { have } = event { Some(*have) } else { None }).collect()
}

fn checked(events: &[Event]) -> Vec<u64> {
    events.iter().filter_map(|event| if let Event::Checking { read } = event { Some(*read) } else { None }).collect()
}

#[test]
fn a_whole_download_is_checked_and_put_in_its_place() {
    let s = setup("fetch-whole", 5000);
    let mut fake = Fake::new(s.bytes.clone(), []);
    let (outcome, events) = go(&s, &mut fake);
    assert_eq!(outcome, Outcome::Installed);
    assert_eq!(s.store.standing(&s.model), Standing::Installed);
    assert_eq!(std::fs::read(s.store.path(&s.model)).unwrap(), s.bytes);
    assert!(!s.store.part(&s.model).exists());
    assert_eq!(events.first(), Some(&Event::Fetching { from: 0 }));
    let got = fetched(&events);
    assert!(got.windows(2).all(|pair| pair[0] < pair[1]) && got.last() == Some(&5000), "{got:?}");
    assert_eq!(checked(&events).last(), Some(&5000));
    let last_fetch = events.iter().rposition(|event| matches!(event, Event::Fetched { .. })).unwrap();
    let first_check = events.iter().position(|event| matches!(event, Event::Checking { .. })).unwrap();
    assert!(last_fetch < first_check, "the check begins when the bytes are all there");
    assert_eq!(fake.calls, [(false, 0)]);
}

#[test]
fn the_room_is_asked_before_a_byte_is_fetched() {
    let s = setup("fetch-room", 5000);
    let mut fake = Fake::new(s.bytes.clone(), []);
    let (outcome, events) = go_with(&s, &mut fake, Some(5000 + MARGIN - 1), &Cancel::new());
    assert_eq!(outcome, Outcome::NoRoom { need: 5000, free: 5000 + MARGIN - 1 });
    assert!(fake.calls.is_empty() && events.is_empty(), "nothing was fetched");
    assert!(!s.store.part(&s.model).exists());
    assert_eq!(s.store.standing(&s.model), Standing::Absent);
    let (outcome, _) = go_with(&s, &mut fake, Some(5000 + MARGIN), &Cancel::new());
    assert_eq!(outcome, Outcome::Installed, "exactly enough is enough");
}

#[test]
fn a_computer_that_does_not_say_its_room_is_not_refused() {
    let s = setup("fetch-room-unknown", 3000);
    let mut fake = Fake::new(s.bytes.clone(), []);
    assert_eq!(go_with(&s, &mut fake, None, &Cancel::new()).0, Outcome::Installed);
}

#[test]
fn the_room_that_is_needed_is_only_what_is_still_to_come() {
    let s = setup("fetch-room-rest", 5000);
    put_part(&s, &s.bytes[..3000]);
    let mut fake = Fake::new(s.bytes.clone(), []);
    let (outcome, _) = go_with(&s, &mut fake, Some(2000 + MARGIN - 1), &Cancel::new());
    assert_eq!(outcome, Outcome::NoRoom { need: 2000, free: 2000 + MARGIN - 1 });
    assert_eq!(s.store.standing(&s.model), Standing::Partial { have: 3000 }, "what was fetched is kept");
    assert_eq!(go_with(&s, &mut fake, Some(2000 + MARGIN), &Cancel::new()).0, Outcome::Installed);
}

#[test]
fn an_interrupted_download_is_kept_and_a_retry_goes_on_from_it() {
    let s = setup("fetch-retry", 5000);
    let cut = Fault::Road("the connection dropped".into());
    let mut fake = Fake::new(s.bytes.clone(), [Act::Cut(1200, cut.clone()), Act::Whole]);
    let (first, _) = go(&s, &mut fake);
    assert_eq!(first, Outcome::Failed { fault: cut, kept: 1200 });
    assert_eq!(s.store.standing(&s.model), Standing::Partial { have: 1200 });
    assert!(!s.store.path(&s.model).exists(), "nothing is in the model's place until it is whole and checked");
    let (second, events) = go(&s, &mut fake);
    assert_eq!(second, Outcome::Installed);
    assert_eq!(fake.calls, [(false, 0), (true, 1200)], "the retry asked to go on from where the part ended");
    assert_eq!(events.first(), Some(&Event::Fetching { from: 1200 }));
    assert_eq!(std::fs::read(s.store.path(&s.model)).unwrap(), s.bytes);
}

#[test]
fn a_stop_keeps_the_part_and_the_next_press_goes_on_from_it() {
    let s = setup("fetch-stop", 5000);
    let mut fake = Fake::new(s.bytes.clone(), []);
    let stop = Cancel::new();
    let held = stop.clone();
    let mut events = Vec::new();
    let outcome = run(&s.store, &s.model, &mut fake, &|_| None, NOW, &mut |event| {
        events.push(event);
        if matches!(event, Event::Fetched { .. }) {
            held.cancel();
        }
    }, &stop);
    let Outcome::Stopped { kept } = outcome else { panic!("{outcome:?}") };
    assert!(kept > 0 && kept < 5000, "a first piece came and no more: {kept}");
    assert_eq!(s.store.standing(&s.model), Standing::Partial { have: kept });
    let (again, _) = go(&s, &mut fake);
    assert_eq!(again, Outcome::Installed);
    assert_eq!(fake.calls, [(false, 0), (true, kept)]);
}

#[test]
fn a_stop_that_was_given_before_the_run_fetches_nothing() {
    let s = setup("fetch-stop-first", 2000);
    let stop = Cancel::new();
    stop.cancel();
    let mut fake = Fake::new(s.bytes.clone(), []);
    let (outcome, events) = go_with(&s, &mut fake, None, &stop);
    assert_eq!(outcome, Outcome::Stopped { kept: 0 });
    assert!(fake.calls.is_empty() && events.is_empty());
}

#[test]
fn bytes_that_are_not_the_model_are_taken_away_and_never_installed_or_tried_again() {
    let s = setup("fetch-garbage", 5000);
    let mut fake = Fake::new(s.bytes.clone(), [Act::Garbage]);
    let (outcome, _) = go(&s, &mut fake);
    let Outcome::Damaged(Wrong::Digest { want, got }) = outcome else { panic!("{outcome:?}") };
    assert_eq!(want, s.model.sha256);
    assert_ne!(got, digest(&s.bytes));
    assert!(!s.store.part(&s.model).exists() && !s.store.path(&s.model).exists(), "nothing of it is kept");
    assert_eq!(s.store.standing(&s.model), Standing::Absent);
    assert_eq!(fake.calls.len(), 1, "nothing is fetched again by itself");
}

#[test]
fn something_that_is_not_a_model_at_all_is_told_by_its_head() {
    let s = setup("fetch-not-a-model", 3000);
    let mut fake = Fake::new(vec![b'x'; 3000], []);
    let (outcome, _) = go(&s, &mut fake);
    assert_eq!(outcome, Outcome::Damaged(Wrong::Head(Head::Mark)));
    assert_eq!(s.store.standing(&s.model), Standing::Absent);
}

#[test]
fn a_server_that_ignores_the_range_makes_a_part_that_is_too_big_and_it_is_taken_away() {
    let s = setup("fetch-ignored-range", 2000);
    put_part(&s, &s.bytes[..700]);
    let mut fake = Fake::new(s.bytes.clone(), [Act::IgnoresRange]);
    let (outcome, _) = go(&s, &mut fake);
    assert_eq!(outcome, Outcome::Damaged(Wrong::Size { want: 2000, got: 2700 }));
    assert_eq!(s.store.standing(&s.model), Standing::Absent);
}

#[test]
fn a_short_answer_that_says_all_is_well_is_incomplete_and_is_kept() {
    let s = setup("fetch-short", 4000);
    let mut fake = Fake::new(s.bytes.clone(), [Act::Short(1000)]);
    assert_eq!(go(&s, &mut fake).0, Outcome::Failed { fault: Fault::Incomplete, kept: 1000 });
    assert_eq!(s.store.standing(&s.model), Standing::Partial { have: 1000 });
}

#[test]
fn every_failure_of_the_road_is_told_once_and_nothing_is_tried_again() {
    for fault in [
        Fault::Road("no network".into()),
        Fault::Gone,
        Fault::Foreign,
        Fault::Disk("no space left on the device".into()),
        Fault::TooBig,
        Fault::NotStarted("curl was not found".into()),
    ] {
        let s = setup("fetch-faults", 2000);
        let mut fake = Fake::new(s.bytes.clone(), [Act::Fail(fault.clone())]);
        let (outcome, _) = go(&s, &mut fake);
        assert_eq!(outcome, Outcome::Failed { fault: fault.clone(), kept: 0 }, "{fault:?}");
        assert_eq!(fake.calls.len(), 1, "{fault:?}");
        assert_eq!(s.store.standing(&s.model), Standing::Absent, "{fault:?}");
    }
}

#[test]
fn a_model_that_is_in_its_place_is_not_fetched_again() {
    let s = setup("fetch-already", 2500);
    let mut fake = Fake::new(s.bytes.clone(), []);
    assert_eq!(go(&s, &mut fake).0, Outcome::Installed);
    assert_eq!(go(&s, &mut fake).0, Outcome::Already);
    assert_eq!(fake.calls.len(), 1);
}

#[test]
fn a_file_that_a_person_copied_in_is_checked_and_is_not_fetched_over() {
    let s = setup("fetch-copied", 2500);
    s.store.make_dir(&s.model).unwrap();
    std::fs::write(s.store.path(&s.model), &s.bytes).unwrap();
    let mut fake = Fake::new(s.bytes.clone(), []);
    assert_eq!(go(&s, &mut fake).0, Outcome::Installed);
    assert!(fake.calls.is_empty());
    assert_eq!(s.store.standing(&s.model), Standing::Installed);

    let other = setup("fetch-copied-bad", 2500);
    other.store.make_dir(&other.model).unwrap();
    let mut changed = other.bytes.clone();
    changed[1500] ^= 0x55;
    std::fs::write(other.store.path(&other.model), &changed).unwrap();
    let mut fake = Fake::new(other.bytes.clone(), []);
    let (outcome, _) = go(&other, &mut fake);
    assert!(matches!(outcome, Outcome::Damaged(Wrong::Digest { .. })), "{outcome:?}");
    assert!(fake.calls.is_empty(), "it is the person's file: nothing is fetched over it");
    assert_eq!(std::fs::read(other.store.path(&other.model)).unwrap(), changed, "and it is not removed");
}

#[test]
fn a_damaged_model_in_its_place_is_told_and_is_not_fetched_over() {
    let s = setup("fetch-damaged-in-place", 2500);
    s.store.make_dir(&s.model).unwrap();
    std::fs::write(s.store.path(&s.model), &s.bytes[..2000]).unwrap();
    let mut fake = Fake::new(s.bytes.clone(), []);
    assert_eq!(go(&s, &mut fake).0, Outcome::Damaged(Wrong::Size { want: 2500, got: 2000 }));
    assert!(fake.calls.is_empty());
    assert!(s.store.path(&s.model).exists());
}

#[test]
fn two_downloads_are_one() {
    let s = setup("fetch-busy", 2000);
    s.store.make_dir(&s.model).unwrap();
    let held = download::take(&s.store.dir(&s.model)).unwrap().expect("the lock is free");
    let mut fake = Fake::new(s.bytes.clone(), []);
    assert_eq!(go(&s, &mut fake).0, Outcome::Busy);
    assert!(fake.calls.is_empty());
    drop(held);
    assert_eq!(go(&s, &mut fake).0, Outcome::Installed);
}

#[test]
fn a_part_that_is_bigger_than_the_model_is_thrown_away_and_the_fetch_begins_again() {
    let s = setup("fetch-big-part", 2000);
    put_part(&s, &model_bytes(2600));
    let mut fake = Fake::new(s.bytes.clone(), []);
    assert_eq!(go(&s, &mut fake).0, Outcome::Installed);
    assert_eq!(fake.calls, [(false, 0)]);
}

#[test]
fn a_part_that_is_whole_is_checked_without_a_fetch() {
    let s = setup("fetch-whole-part", 3000);
    put_part(&s, &s.bytes);
    let mut fake = Fake::new(s.bytes.clone(), []);
    assert_eq!(go(&s, &mut fake).0, Outcome::Installed);
    assert!(fake.calls.is_empty());

    let bad = setup("fetch-whole-bad-part", 3000);
    let mut changed = bad.bytes.clone();
    changed[2500] ^= 1;
    put_part(&bad, &changed);
    let mut fake = Fake::new(bad.bytes.clone(), []);
    let (outcome, _) = go(&bad, &mut fake);
    assert!(matches!(outcome, Outcome::Damaged(Wrong::Digest { .. })), "{outcome:?}");
    assert!(fake.calls.is_empty());
    assert_eq!(bad.store.standing(&bad.model), Standing::Absent, "a part that fails its check is not kept");
}

#[test]
fn a_stop_during_the_check_keeps_the_whole_part_and_the_next_press_installs_it() {
    let s = setup("fetch-stop-check", 3000);
    put_part(&s, &s.bytes);
    let stop = Cancel::new();
    let held = stop.clone();
    let mut fake = Fake::new(s.bytes.clone(), []);
    let outcome = run(&s.store, &s.model, &mut fake, &|_| None, NOW, &mut |event| {
        if matches!(event, Event::Checking { .. }) {
            held.cancel();
        }
    }, &stop);
    assert_eq!(outcome, Outcome::Stopped { kept: 3000 });
    assert_eq!(s.store.standing(&s.model), Standing::Partial { have: 3000 });
    assert_eq!(go(&s, &mut fake).0, Outcome::Installed);
    assert!(fake.calls.is_empty(), "the bytes were there: nothing was fetched");
}

#[test]
fn a_place_that_cannot_be_made_is_told_in_the_systems_words() {
    let scratch = Scratch::new("fetch-blocked");
    let file = scratch.create().join("a-file");
    std::fs::write(&file, b"x").unwrap();
    let store = Store::new(file.join("speech"));
    let bytes = model_bytes(1000);
    let model = model_of(&bytes);
    let mut fake = Fake::new(bytes, []);
    let outcome = run(&store, &model, &mut fake, &|_| None, NOW, &mut |_| {}, &Cancel::new());
    assert!(matches!(outcome, Outcome::Blocked(ref why) if !why.is_empty()), "{outcome:?}");
    assert!(fake.calls.is_empty());
}

#[test]
fn only_the_repositorys_hosts_are_followed_and_only_over_https() {
    let asked = "https://huggingface.co/x/y/resolve/rev/file.gguf";
    for (location, want) in [
        ("https://cas-bridge.xethub.hf.co/a/b?X-Amz=1&y=2", Some("https://cas-bridge.xethub.hf.co/a/b?X-Amz=1&y=2")),
        ("HTTPS://CDN-LFS.HuggingFace.co/path", Some("https://cdn-lfs.huggingface.co/path")),
        ("/api/resolve-cache/models/x/y/file.gguf", Some("https://huggingface.co/api/resolve-cache/models/x/y/file.gguf")),
        ("http://cas-bridge.xethub.hf.co/a", None),
        ("https://example.com/a", None),
        ("https://huggingface.co.example.com/a", None),
        ("https://user@huggingface.co/a", None),
        ("https://huggingface.co:8443/a", None),
        ("https://huggingface.co", None),
        ("//example.com/a", None),
        ("https://huggingface.co/a b", None),
        ("https://huggingface.co/a\nb", None),
        ("", None),
        ("   ", None),
    ] {
        assert_eq!(followed(location, asked).as_deref(), want, "{location:?}");
    }
    assert_eq!(followed(&format!("https://huggingface.co/{}", "a".repeat(5000)), asked), None, "an address of thousands of characters is none");
    assert_eq!(followed("/x", "https://example.com/y"), None, "a path goes on from a host only if the host is the repository's");
}

#[test]
fn the_first_answer_is_read_for_its_status_and_where_it_sends() {
    assert_eq!(status_and_location("HTTP/2 302 \r\nlocation: https://a.hf.co/x\r\ncontent-length: 0\r\n\r\n"), (302, Some("https://a.hf.co/x")));
    assert_eq!(status_and_location("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n"), (200, None));
    assert_eq!(status_and_location("HTTP/1.1 404 Not Found\r\n\r\n"), (404, None));
    assert_eq!(status_and_location(""), (0, None));
    assert_eq!(status_and_location("HTTP/1.1 301 Moved\r\nLOCATION:   /a/b  \r\n\r\nlocation: https://later.example/"), (301, Some("/a/b")), "only the head is read");
}

// ---- the real curl, asking a server of the test's own on this computer ----------------------------------------------------

const PATH: &str = "/models/fake.gguf";

/// The model of `bytes`, at the address of a server of the test's own.
fn at(server: &ReleaseServer, bytes: &[u8]) -> Model {
    Model { url: Box::leak(format!("{}{PATH}", server.origin()).into_boxed_str()), ..model_of(bytes) }
}

fn curl() -> Curl {
    Curl::local(system_curl())
}

fn real_run(s: &Setup, model: &Model, stop: &Cancel, tell: &mut dyn FnMut(Event)) -> Outcome {
    run(&s.store, model, &mut curl(), &|_| None, NOW, tell, stop)
}

#[test]
fn the_real_curl_fetches_the_model_and_the_check_passes() {
    let s = setup("fetch-curl-whole", 300_000);
    let server = ReleaseServer::start(vec![(PATH.to_string(), s.bytes.clone())]);
    let model = at(&server, &s.bytes);
    let mut events = Vec::new();
    assert_eq!(real_run(&s, &model, &Cancel::new(), &mut |event| events.push(event)), Outcome::Installed);
    assert_eq!(std::fs::read(s.store.path(&model)).unwrap(), s.bytes);
    assert!(server.asked().contains(&format!("GET {PATH}")), "{:?}", server.asked());
    assert_eq!(fetched(&events).last(), Some(&300_000));
}

#[test]
fn the_real_curl_goes_on_from_the_part_that_a_cut_connection_left() {
    let s = setup("fetch-curl-resume", 200_000);
    let server = ReleaseServer::serving(vec![(PATH.to_string(), vec![Served::Drops { body: s.bytes.clone(), after: 90_000 }, Served::Whole(s.bytes.clone())])]);
    let model = at(&server, &s.bytes);
    let first = real_run(&s, &model, &Cancel::new(), &mut |_| {});
    let Outcome::Failed { fault: Fault::Road(_), kept } = first else { panic!("{first:?}") };
    assert!(kept > 0 && kept < 200_000, "the first part of it was kept: {kept}");
    assert_eq!(real_run(&s, &model, &Cancel::new(), &mut |_| {}), Outcome::Installed);
    assert_eq!(server.ranges(), [(PATH.to_string(), kept)], "the second ask went on from where the part ended");
    assert_eq!(std::fs::read(s.store.path(&model)).unwrap(), s.bytes);
}

#[test]
fn a_stop_ends_the_real_curl_at_once_and_keeps_the_part() {
    let s = setup("fetch-curl-stop", 200_000);
    let server = ReleaseServer::serving(vec![(PATH.to_string(), vec![Served::Stalls { body: s.bytes.clone(), after: 60_000, stall: Duration::from_secs(60) }])]);
    let model = at(&server, &s.bytes);
    let stop = Cancel::new();
    let held = stop.clone();
    let began = Instant::now();
    let outcome = real_run(&s, &model, &stop, &mut |event| {
        if matches!(event, Event::Fetched { have } if have > 0) {
            held.cancel();
        }
    });
    let Outcome::Stopped { kept } = outcome else { panic!("{outcome:?}") };
    assert!(began.elapsed() < slack_for(Duration::from_secs(20)), "the program was ended, not waited for until its stall was over");
    assert!(kept > 0 && kept < 200_000, "{kept}");
    assert_eq!(s.store.standing(&model), Standing::Partial { have: kept });
}

#[test]
fn a_file_that_the_address_does_not_have_is_gone_and_nothing_is_kept() {
    let s = setup("fetch-curl-gone", 1000);
    let server = ReleaseServer::serving(vec![(PATH.to_string(), vec![Served::Status(404, Vec::new())])]);
    let model = at(&server, &s.bytes);
    assert_eq!(real_run(&s, &model, &Cancel::new(), &mut |_| {}), Outcome::Failed { fault: Fault::Gone, kept: 0 });
}

#[test]
fn the_real_curl_follows_a_redirect_that_the_server_gives() {
    let s = setup("fetch-curl-redirect", 100_000);
    let server = ReleaseServer::serving(vec![(PATH.to_string(), vec![Served::Redirect("/store/elsewhere.gguf".into())]), ("/store/elsewhere.gguf".to_string(), vec![Served::Whole(s.bytes.clone())])]);
    let model = at(&server, &s.bytes);
    assert_eq!(real_run(&s, &model, &Cancel::new(), &mut |_| {}), Outcome::Installed);
}

#[test]
fn the_real_curl_that_is_not_there_is_told_as_not_started() {
    let s = setup("fetch-curl-missing", 1000);
    let server = ReleaseServer::start(vec![(PATH.to_string(), s.bytes.clone())]);
    let model = at(&server, &s.bytes);
    let outcome = run(&s.store, &model, &mut Curl::local("no-such-curl-program-for-speech"), &|_| None, NOW, &mut |_| {}, &Cancel::new());
    assert!(matches!(outcome, Outcome::Failed { fault: Fault::NotStarted(_), kept: 0 }), "{outcome:?}");
}

#[test]
fn checking_a_disappeared_model_never_fetches_or_overwrites_a_partial_replacement() {
    let s = setup("check-replacement", 1024);
    s.store.make_dir(&s.model).unwrap();
    let path = s.store.path(&s.model);
    std::fs::write(&path, &s.bytes).unwrap();
    assert_eq!(s.store.standing(&s.model), Standing::Unverified);
    std::fs::remove_file(&path).unwrap();
    let inspect = || check(&s.store, &s.model, NOW, &mut |event| assert!(matches!(event, Event::Checking { .. })), &Cancel::new());
    assert_eq!(inspect(), Outcome::Changed);
    put_part(&s, &s.bytes[..500]);
    assert_eq!(inspect(), Outcome::Changed);
    assert_eq!(std::fs::read(s.store.part(&s.model)).unwrap(), s.bytes[..500]);
    std::fs::write(&path, &s.bytes).unwrap();
    assert_eq!(inspect(), Outcome::Installed);
    assert_eq!(inspect(), Outcome::Already);
}
