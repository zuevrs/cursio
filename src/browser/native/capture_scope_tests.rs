//! What the record of failed requests and the note of a picked element take out of a page, fed with what a page's script says as the system's web view hands it over. The words are the same on either
//! system (`capture::decode` and `pick::decode` read them, and nothing here names a web view). What these tests hold to: a message that says more than a request has (a body, headers, cookies, what
//! came back) leaves none of the more in a row or in what goes to an agent; two records fed one stream each take their own words and no other's, though the pages number their requests alike; an ended
//! record takes nothing; a page that is loaded again in an attempt does not cross its old requests into its new ones; and a pick keeps the window it was made in when the width is switched between two, with
//! nothing in it that was not picked. Pure logic: no window, no web view, no file and no connection.
use super::capture::{self, Capture, Outcome, State, Stop, Summary};
use super::pick::{self, Said};
use crate::browser::annotate::{self, Annotation};
use serde_json::{Value, json};

const SECRET: &str = "s3cr3tvalue1234567890abcdef";
/// The words that two records carry: each page's script knows only its own record's.
const FIRST: &str = "cp-first-0123456789ab";
const SECOND: &str = "cp-second-0123456789ab";
/// The word of a pick's session.
const PICK: &str = "n-9d2c";

/// What a page's script says: `message` with the record's word in it, as text.
fn said(nonce: &str, mut message: Value) -> String {
    message["n"] = json!(nonce);
    message.to_string()
}

/// A record hears what a page says at `now` milliseconds from its start: nothing where the word is not its own, and where it is, what the record did with it (the reason it ended, if it did).
fn hears(capture: &mut Capture, now: u64, line: &str) -> Option<Option<Stop>> {
    capture::decode(line, capture.nonce()).map(|seen| capture.observe(now, seen))
}

#[test]
fn a_message_that_says_more_than_a_request_has_leaves_nothing_of_the_more_in_a_row_or_in_what_goes_to_an_agent() {
    let mut capture = Capture::new(FIRST.to_string());
    let page = capture::minimize(&format!("https://app.test/projects/launch?token={SECRET}#frag-{SECRET}"));
    // The script of a system that can see more than ours (a request's body, its headers, the cookies it carried, what came back) may hand the window all of it: a row has five things and takes no other.
    let lines = [
        said(FIRST, json!({"k": "h"})),
        said(
            FIRST,
            json!({
                "k": "s", "i": 1, "m": "post", "u": format!("https://bob:hunter2@api.test/v1/orders?api_key={SECRET}#frag"),
                "body": format!("password={SECRET}"), "postData": SECRET, "cookie": format!("sid={SECRET}"),
                "headers": {"Authorization": format!("Bearer {SECRET}"), "Cookie": format!("sid={SECRET}")},
            }),
        ),
        said(
            FIRST,
            json!({
                "k": "e", "i": 1, "s": 502, "f": format!("https://login.test/callback?code={SECRET}#x"), "d": 70,
                "responseBody": SECRET, "setCookie": format!("sid={SECRET}"), "responseHeaders": {"Set-Cookie": SECRET},
            }),
        ),
    ];
    for (n, line) in lines.iter().enumerate() {
        assert!(hears(&mut capture, 10 * n as u64, line).is_some(), "a message of the record's own word is read: {line}");
    }
    assert_eq!(capture.rows().len(), 1);
    let row = &capture.rows()[0];
    assert_eq!((row.method.as_str(), row.address.as_str(), row.outcome, row.took_ms), ("POST", "https://api.test/v1/orders", Outcome::Status(502), 70));
    assert_eq!(row.to.as_deref(), Some("https://login.test/callback"));
    let kept = format!("{:?}", capture.rows());
    let told = capture::report(&capture.rows().iter().collect::<Vec<_>>(), &page, capture.seen());
    for (place, text) in [("a row", &kept), ("what goes to an agent", &told)] {
        for private in [SECRET, "hunter2", "bob", "password", "Bearer", "Authorization", "Cookie", "sid=", "api_key", "frag-", "code="] {
            assert!(!text.contains(private), "{private:?} is in {place}: {text}");
        }
        assert!(!text.contains(['?', '#', '@']), "an address in {place} has no query, fragment or credentials: {text}");
    }
}

#[test]
fn two_records_fed_one_stream_take_only_their_own_words_even_where_the_pages_count_alike_and_an_ended_one_takes_nothing() {
    let mut first = Capture::new(FIRST.to_string());
    let mut second = Capture::new(SECOND.to_string());
    // Two tabs' pages say things at the same moments, and both number their requests from 1.
    let stream = [
        said(FIRST, json!({"k": "h"})),
        said(SECOND, json!({"k": "h"})),
        said(FIRST, json!({"k": "s", "i": 1, "m": "GET", "u": "https://one.test/a"})),
        said(SECOND, json!({"k": "s", "i": 1, "m": "PUT", "u": "https://two.test/b"})),
        said(SECOND, json!({"k": "e", "i": 1, "s": 500, "d": 20})),
        said(FIRST, json!({"k": "e", "i": 1, "s": 404, "d": 10})),
    ];
    for (n, line) in stream.iter().enumerate() {
        let now = 100 * n as u64;
        let taken = [hears(&mut first, now, line).is_some(), hears(&mut second, now, line).is_some()];
        assert_eq!(taken.iter().filter(|taken| **taken).count(), 1, "each message is one record's and no other's: {line}");
    }
    assert_eq!((first.rows().len(), second.rows().len()), (1, 1));
    let (one, two) = (&first.rows()[0], &second.rows()[0]);
    assert_eq!((one.method.as_str(), one.address.as_str(), one.outcome), ("GET", "https://one.test/a", Outcome::Status(404)));
    assert_eq!((two.method.as_str(), two.address.as_str(), two.outcome), ("PUT", "https://two.test/b", Outcome::Status(500)));

    // The first record ends where its page was left. What its page says afterwards is nothing, whatever it says, and the other record goes on as it was.
    assert_eq!(first.stop(Stop::Left), Some(Stop::Left));
    let before = (first.state(), first.seen(), first.rows().to_vec(), first.summary());
    assert_eq!((before.0, before.3), (State::Ended(Stop::Left), Some(Summary::Failed { failed: 1, seen: 1 })));
    let late = [
        said(FIRST, json!({"k": "s", "i": 2, "m": "GET", "u": "https://one.test/late"})),
        said(FIRST, json!({"k": "e", "i": 2, "s": 500, "d": 1})),
        said(FIRST, json!({"k": "x", "i": 2, "w": "net", "d": 1})),
        said(FIRST, json!({"k": "e", "i": 1, "s": 503, "d": 1})),
    ];
    for line in &late {
        assert_eq!(hears(&mut first, 1_000, line), Some(None), "the word is still the record's, and the record does nothing with it: {line}");
    }
    assert_eq!(first.tick(100_000), None);
    assert_eq!(first.stop(Stop::Stopped), None, "an ended record ends once");
    assert_eq!((first.state(), first.seen(), first.rows().to_vec(), first.summary()), before);
    assert_eq!(second.state(), State::Armed);
    assert_eq!(second.rows().len(), 1);
}

#[test]
fn a_page_that_is_loaded_again_in_the_attempt_numbers_its_requests_from_one_and_no_old_request_is_taken_for_a_new_one() {
    let mut capture = Capture::new(FIRST.to_string());
    let lines = [
        said(FIRST, json!({"k": "h"})),
        said(FIRST, json!({"k": "s", "i": 1, "m": "GET", "u": "https://app.test/old"})),
        // The page is loaded again: its script says that it is in place once more, and the request that was in flight never ends.
        said(FIRST, json!({"k": "h"})),
        said(FIRST, json!({"k": "s", "i": 1, "m": "GET", "u": "https://app.test/new"})),
        said(FIRST, json!({"k": "e", "i": 1, "s": 500, "d": 30})),
    ];
    for (n, line) in lines.iter().enumerate() {
        assert!(hears(&mut capture, 10 * n as u64, line).is_some());
    }
    assert!(capture.hooked());
    assert_eq!(capture.seen(), 2);
    assert_eq!(capture.rows().len(), 1);
    assert_eq!(capture.rows()[0].address, "https://app.test/new", "the request that failed is the one that began last under that number");
    assert_eq!(capture.unfinished(), 0, "and the old one is not left waiting");
}

#[test]
fn an_attempt_with_escaped_addresses_a_redirect_and_a_cancel_then_a_retry_gives_the_prompt_only_the_rows_chosen_with_their_status_and_time() {
    let page = capture::minimize(&format!("https://bob:hunter2@app.test/projects/launch?token={SECRET}#frag-{SECRET}"));
    let private = [SECRET, "hunter2", "bob", "jane", "example.com", "api_key", "code=", "Authorization", "frag-", "?", "#", "@"];
    let nothing_private = |place: &str, text: &str| {
        for what in private {
            assert!(!text.contains(what), "{what:?} is in {place}: {text}");
        }
    };
    let mut first = Capture::new(FIRST.to_string());
    let attempt = [
        said(FIRST, json!({"k": "h"})),
        // An order that is answered with a refusal after a redirect to a sign-in whose address carries an escaped query; its path says a word that leads to a secret, spelled with an escape.
        said(FIRST, json!({"k": "s", "i": 1, "m": "post", "u": format!("https://api.test/v1/%72eset/{SECRET}/orders?api_key={SECRET}"), "body": SECRET})),
        said(
            FIRST,
            json!({"k": "e", "i": 1, "s": 401, "f": format!("https://login.test/cb%3Fcode%3D{SECRET}%23x"), "d": 412, "headers": {"Authorization": SECRET}}),
        ),
        // A request for the address of a person, escaped twice, that times out.
        said(FIRST, json!({"k": "s", "i": 2, "m": "GET", "u": "https://api.test/users/jane%2540example.com/profile"})),
        said(FIRST, json!({"k": "x", "i": 2, "w": "timeout", "d": 30000})),
        // The page gives one request up itself, and one goes well: neither is a row.
        said(FIRST, json!({"k": "s", "i": 3, "m": "GET", "u": "https://api.test/poll"})),
        said(FIRST, json!({"k": "x", "i": 3, "w": "abort", "d": 5})),
        said(FIRST, json!({"k": "s", "i": 4, "m": "GET", "u": "https://api.test/ok"})),
        said(FIRST, json!({"k": "e", "i": 4, "s": 200, "d": 9})),
    ];
    for (n, line) in attempt.iter().enumerate() {
        assert!(hears(&mut first, 10 * n as u64, line).is_some(), "{line}");
    }
    assert_eq!(first.stop(Stop::Stopped), Some(Stop::Stopped), "the person cancels it");
    assert_eq!(first.summary(), Some(Summary::Failed { failed: 2, seen: 4 }));
    let both: Vec<&capture::Row> = first.rows().iter().collect();
    let told = capture::report(&both, &page, first.seen());
    nothing_private("what both rows say", &told);
    assert!(
        told.contains("1. POST https://api.test/v1/%72eset/\u{2026}/orders: status 401, 412 ms (after a redirect to https://login.test/\u{2026})\n2. GET https://api.test/users/\u{2026}/profile: no answer (timed out), 30000 ms\n"),
        "the status and the time of each row go with it, and what the escapes said is gone: {told}"
    );
    assert!(told.starts_with("Failed requests recorded in the browser on https://app.test/projects/launch (2 of 4 requests seen):\n"), "{told}");

    // What the first page says after the cancel is the first record's and nobody else's, and the retry starts from nothing with a word of its own.
    let late = [
        said(FIRST, json!({"k": "s", "i": 5, "m": "GET", "u": "https://api.test/late"})),
        said(FIRST, json!({"k": "e", "i": 5, "s": 500, "d": 1})),
        said(FIRST, json!({"k": "x", "i": 2, "w": "net", "d": 1})),
    ];
    let mut retry = Capture::new(SECOND.to_string());
    assert_eq!((retry.state(), retry.seen(), retry.rows().len()), (State::Armed, 0, 0));
    let before = (first.state(), first.seen(), first.rows().to_vec());
    for line in &late {
        assert_eq!(hears(&mut first, 1_000, line), Some(None), "an ended record hears its own word and does nothing with it: {line}");
        assert_eq!(hears(&mut retry, 1_000, line), None, "the word of the cancelled record is nothing to the retry: {line}");
    }
    assert_eq!((first.state(), first.seen(), first.rows().to_vec()), before);
    assert_eq!((retry.seen(), retry.rows().len()), (0, 0));

    let again = [
        said(SECOND, json!({"k": "h"})),
        said(SECOND, json!({"k": "s", "i": 1, "m": "POST", "u": format!("https://api.test/v1/orders?api_key={SECRET}")})),
        said(SECOND, json!({"k": "e", "i": 1, "s": 503, "d": 77})),
    ];
    for (n, line) in again.iter().enumerate() {
        assert!(hears(&mut retry, 10 * n as u64, line).is_some(), "{line}");
    }
    assert_eq!(retry.stop(Stop::Done), Some(Stop::Done));
    let chosen = [&retry.rows()[0]];
    let told = capture::report(&chosen, &page, retry.seen());
    nothing_private("what the retry says", &told);
    assert!(told.contains("1. POST https://api.test/v1/orders: status 503, 77 ms\n"), "{told}");
    assert!(!told.contains("412") && !told.contains("timed out") && !told.contains("login.test") && !told.contains("late"), "nothing of the cancelled attempt is in the retry's: {told}");
}

#[test]
fn a_request_that_hides_a_word_that_leads_to_a_secret_in_escapes_leaves_all_that_follows_it_out_of_the_row_the_redirect_and_the_prompt() {
    let short = "S3CR3T";
    let page = capture::minimize("https://app.test/projects/launch");
    let mut capture = Capture::new(FIRST.to_string());
    let attempt = [
        said(FIRST, json!({"k": "h"})),
        // A refused order whose address says `reset` in more escapes than are read, redirected to a sign-in whose address has an escaped separator that ends with the same word.
        said(FIRST, json!({"k": "s", "i": 1, "m": "POST", "u": format!("https://api.test/v1/%25252572eset/{short}/orders")})),
        said(FIRST, json!({"k": "e", "i": 1, "s": 401, "f": format!("https://login.test/cb/x%2Freset/{short}/done"), "d": 412})),
        // The same word with escapes that are read to the end leads to the next part and no further; a public address is kept whole.
        said(FIRST, json!({"k": "s", "i": 2, "m": "GET", "u": format!("https://api.test/v1/%72eset/{short}/status")})),
        said(FIRST, json!({"k": "x", "i": 2, "w": "timeout", "d": 30000})),
        said(FIRST, json!({"k": "s", "i": 3, "m": "GET", "u": "https://cdn.test/files/my%20file%281%29.txt/info?sig=abc"})),
        said(FIRST, json!({"k": "e", "i": 3, "s": 404, "d": 9})),
    ];
    for (n, line) in attempt.iter().enumerate() {
        assert!(hears(&mut capture, 10 * n as u64, line).is_some(), "{line}");
    }
    assert_eq!(capture.stop(Stop::Done), Some(Stop::Done));
    let row = |method: &str, address: &str, to: Option<&str>, outcome: Outcome, took_ms: u32| capture::Row {
        method: method.to_string(),
        address: address.to_string(),
        to: to.map(str::to_string),
        outcome,
        took_ms,
    };
    assert_eq!(
        capture.rows().to_vec(),
        vec![
            row("POST", "https://api.test/v1/\u{2026}", Some("https://login.test/cb/\u{2026}"), Outcome::Status(401), 412),
            row("GET", "https://api.test/v1/%72eset/\u{2026}/status", None, Outcome::Failed(capture::Why::Timeout), 30000),
            row("GET", "https://cdn.test/files/my%20file%281%29.txt/info", None, Outcome::Status(404), 9),
        ],
        "what leads to a secret, and all that follows it, is a gap; status and time stay"
    );
    let chosen: Vec<&capture::Row> = capture.rows().iter().collect();
    let told = capture::report(&chosen, &page, capture.seen());
    assert!(!told.contains(short) && !told.contains("72eset/S") && !told.contains("%2Freset"), "nothing that leads to a secret, or what it leads to, is in the prompt: {told}");
    assert!(told.contains("1. POST https://api.test/v1/\u{2026}: status 401, 412 ms (after a redirect to https://login.test/cb/\u{2026})\n"), "{told}");
    assert!(told.contains("3. GET https://cdn.test/files/my%20file%281%29.txt/info: status 404, 9 ms\n"), "{told}");
}

fn text(words: &str) -> Value {
    json!({"nodeType": 3, "nodeName": "#text", "nodeValue": words})
}

fn element(tag: &str, attributes: &[(&str, &str)], children: Vec<Value>) -> Value {
    let flat: Vec<&str> = attributes.iter().flat_map(|(name, value)| [*name, *value]).collect();
    json!({"nodeType": 1, "nodeName": tag.to_uppercase(), "localName": tag, "attributes": flat, "childNodeCount": children.len(), "children": children})
}

/// A pick as the page's script says it: where the person clicked, the window that the page was in, the element, and things beside it that a pick does not say and that nothing may take.
fn pick_message(window: (u32, u32), node: Value) -> String {
    json!({
        "k": "pick", "nonce": PICK, "x": 40, "y": 60, "shift": false, "vw": window.0, "vh": window.1,
        "node": node, "quad": [10, 20, 210, 20, 210, 60, 10, 60], "role": "button", "name": "Buy now",
        "reading": {"chain": [["div", "app", "root"], ["body", "", ""], ["html", "", ""]], "editable": false, "selector": "#buy", "radius": 6, "styles": []},
        "cookie": format!("sid={SECRET}"), "storage": {"token": SECRET}, "neighbours": [format!("<input type=password value={SECRET}>")],
    })
    .to_string()
}

#[test]
fn a_pick_keeps_the_window_it_was_made_in_when_the_width_is_switched_between_two_picks_and_nothing_that_was_not_picked_comes_with_it() {
    let button = element("button", &[("id", "buy"), ("class", "primary")], vec![text("Buy now")]);
    let address = format!("https://shop.example/plans?token={SECRET}&page=2#access_token={SECRET}");
    let picked_at = |window: (u32, u32), n: u32| {
        let message = pick_message(window, button.clone());
        let Some(Said::Picked(picked)) = pick::decode(&message, PICK) else { panic!("not a pick: {message}") };
        assert_eq!(picked.viewport, window, "the page's own window is what the pick says it was made in");
        let (annotation, _) = pick::read(&picked, &address, "Plans").expect("an element with a box");
        Annotation { n, ..annotation }
    };
    // A phone's width, then the same element at a tablet's: two picks, each of the window it was made in.
    let phone = picked_at((390, 760), 1);
    let tablet = picked_at((768, 900), 2);
    assert_eq!((phone.viewport, tablet.viewport), ((390, 760), (768, 900)));
    let block = annotate::block_of(&[phone.clone(), tablet.clone()]);
    assert!(block.contains("in a 390\u{d7}760 viewport") && block.contains("in a 768\u{d7}900 viewport"), "each element says the window it was picked in: {block}");
    // What is kept under a chip comes back as it was written, window and all.
    let kept = Annotation::from_file_text(&phone.file_text()).expect("a file that Cursio wrote");
    assert_eq!((kept.n, kept.viewport), (1, (390, 760)));
    // Nothing that the page said beside the element, and nothing that a sign-in leaves in its address, is in what goes to an agent.
    for (place, shown) in [("the block", block), ("the file of the first chip", phone.file_text()), ("the file of the second chip", tablet.file_text())] {
        for private in [SECRET, "sid=", "neighbours"] {
            assert!(!shown.contains(private), "{private:?} is in {place}: {shown}");
        }
    }
}
