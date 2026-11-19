//! The page that a visual is shown as, and what a card knows of its web view (`visual::html`), as plain facts with no window and no web view: the document that is handed over (its policy first,
//! the colours as variables and nothing else of ours), the caps on size and height, what a message of the page's watch script is, and what a card does with what it hears (its height, its count of
//! refused asks, the silence of a page that stopped answering) read at times that the tests make up.

use super::html::*;
use crate::chat_ui::mermaid;
use std::time::{Duration, Instant};

fn colors() -> mermaid::Colors {
    mermaid::Colors {
        text: "#d4d4d4".into(),
        dim: "#9a9a9a".into(),
        line: "#707070".into(),
        fill: "#2a2a2a".into(),
        stroke: "#5a8fd8".into(),
        ground: "#1e1e1e".into(),
        frame: "#232a35".into(),
    }
}

fn page(source: &str) -> Page {
    Page::of(source, &colors(), true).expect("a page")
}

#[test]
fn the_policy_comes_before_anything_the_agent_wrote_and_the_head_has_no_address_of_its_own() {
    let source = "<h1 id=\"mine\">A chart</h1><script>draw()</script>";
    let document = page(source).document;
    assert!(document.starts_with("<!doctype html>"), "{document}");
    let policy = document.find("Content-Security-Policy").expect("the policy is in the page");
    let agent = document.find("<h1 id=\"mine\">").expect("the source is in the page");
    assert!(policy < agent, "the policy comes first: {document}");
    assert_eq!(document.matches("Content-Security-Policy").count(), 1);
    assert!(document.contains(&format!("content=\"{POLICY}\"")), "the policy is written as it is");
    for directive in ["default-src 'none'", "connect-src 'none'", "frame-src 'none'", "worker-src 'none'", "object-src 'none'", "form-action 'none'", "base-uri 'none'", "img-src data:", "font-src data:", "media-src data:"] {
        assert!(POLICY.contains(directive), "the policy says {directive}: {POLICY}");
    }
    // Scripts and styles are the ones inside the page and nothing is an address: no directive names one.
    assert!(POLICY.contains("script-src 'unsafe-inline'") && POLICY.contains("style-src 'unsafe-inline'"));
    assert!(!POLICY.contains("http") && !POLICY.contains('*') && !POLICY.contains("self"), "{POLICY}");
    let head = &document[..agent];
    assert!(!head.contains("://"), "the page's own head names no address: {head}");
    assert!(document.ends_with("</body></html>"), "{document}");
}

#[test]
fn the_colours_of_the_ground_are_variables_and_a_colour_that_is_not_a_hex_is_not_written() {
    let document = page("<p>x</p>").document;
    for variable in ["--ink:#d4d4d4", "--dim:#9a9a9a", "--line:#707070", "--fill:#2a2a2a", "--accent:#5a8fd8", "--ground:#1e1e1e", "--frame:#232a35", "color-scheme:dark"] {
        assert!(document.contains(variable), "{variable}: {document}");
    }
    let light = Page::of("<p>x</p>", &colors(), false).unwrap().document;
    assert!(light.contains("color-scheme:light") && !light.contains("color-scheme:dark"), "{light}");
    // A colour that is written into a style is `#rrggbb` and nothing else: a value that closes the rule is replaced, not written.
    let mut hostile = colors();
    hostile.text = "red}body{display:none".into();
    let document = Page::of("<p>x</p>", &hostile, true).unwrap().document;
    assert!(!document.contains("display:none") && !document.contains("red}"), "{document}");
    assert!(document.contains("--ink:#808080"), "the fallback stands in its place: {document}");
}

#[test]
fn nothing_is_nothing_to_draw_and_a_page_of_five_megabytes_is_not_given_to_a_view() {
    assert_eq!(Page::of("", &colors(), true), Err(Unfit::Empty));
    assert_eq!(Page::of("  \n\t ", &colors(), true), Err(Unfit::Empty));
    let five = "a".repeat(5 * 1024 * 1024);
    assert_eq!(Page::of(&five, &colors(), true), Err(Unfit::TooBig(5 * 1024 * 1024)));
    // The cap is exact: the most is a page, one byte more is not.
    assert!(Page::of(&"a".repeat(MOST_HTML), &colors(), true).is_ok());
    assert_eq!(Page::of(&"a".repeat(MOST_HTML + 1), &colors(), true), Err(Unfit::TooBig(MOST_HTML + 1)));
    // Said in words, with the size in the unit that a person reads.
    assert_eq!(Unfit::Empty.words(), "Nothing to draw");
    assert_eq!(Unfit::TooBig(5 * 1024 * 1024).words(), "Too large to draw (over 256 KB)");
}

#[test]
fn a_nul_in_the_source_does_not_end_the_document_and_the_key_follows_what_the_page_was_made_of() {
    let document = page("a\0b").document;
    assert!(!document.contains('\0') && document.contains("a\u{fffd}b"), "{document:?}");
    let first = page("<p>one</p>");
    assert_eq!(first.key, page("<p>one</p>").key, "the same source in the same colours is the same page");
    assert_ne!(first.key, page("<p>two</p>").key, "another source is another page");
    assert_ne!(first.key, Page::of("<p>one</p>", &colors(), false).unwrap().key, "another look is another page");
    let mut other = colors();
    other.ground = "#ffffff".into();
    assert_ne!(first.key, Page::of("<p>one</p>", &other, true).unwrap().key, "other colours are another page");
}

#[test]
fn the_card_is_as_tall_as_the_page_says_within_a_least_and_a_most() {
    assert_eq!(height_of(300.2), 301.0);
    assert_eq!(height_of(LEAST_HEIGHT as f64), LEAST_HEIGHT);
    assert_eq!(height_of(0.0), LEAST_HEIGHT);
    assert_eq!(height_of(-40.0), LEAST_HEIGHT);
    assert_eq!(height_of(1.0e9), MOST_HEIGHT);
    assert_eq!(height_of(f64::MAX), MOST_HEIGHT);
    assert_eq!(height_of(f64::NAN), FIRST_HEIGHT);
    assert_eq!(height_of(f64::INFINITY), FIRST_HEIGHT);
    assert_eq!(height_of(f64::NEG_INFINITY), FIRST_HEIGHT);
    const { assert!(LEAST_HEIGHT < FIRST_HEIGHT && FIRST_HEIGHT < MOST_HEIGHT) };
}

#[test]
fn what_the_watch_script_says_is_read_as_a_height_a_count_and_the_directive_that_refused() {
    assert_eq!(from_page("b 120 0 -"), Some(Event::Beat { height: 120.0, refused: 0, last: None }));
    assert_eq!(from_page("b 120.5 3 connect-src"), Some(Event::Beat { height: 120.5, refused: 3, last: Some(Why::Network) }));
    assert_eq!(from_page("b 80 1 img-src"), Some(Event::Beat { height: 80.0, refused: 1, last: Some(Why::Network) }));
    assert_eq!(from_page("b 80 1 form-action"), Some(Event::Beat { height: 80.0, refused: 1, last: Some(Why::Form) }));
    assert_eq!(from_page("b 80 1 base-uri"), Some(Event::Beat { height: 80.0, refused: 1, last: Some(Why::Other) }));
    assert_eq!(from_page("b 80 2 window-open"), Some(Event::Beat { height: 80.0, refused: 2, last: Some(Why::Window) }), "a window that a script asked for is counted as one");
    assert_eq!(from_page("b 80 1 sandbox"), Some(Event::Beat { height: 80.0, refused: 1, last: None }), "a directive that refuses no ask is not named");
    assert_eq!(from_page("b 80 5000000 -"), Some(Event::Beat { height: 80.0, refused: 1_000_000, last: None }), "a count is held to a million");
}

#[test]
fn a_message_that_is_not_the_watch_scripts_is_nothing() {
    let long = format!("b 1 0 {}", "x".repeat(200));
    for message in ["", "b", "b 1", "b 1 0", "b x 0 -", "b 1 x -", "b 1 -1 -", "b 1 0 - extra", "a 1 2 3", "B 1 0 -", " b 1 0 -", "b  1 0 -", "hello", "{\"b\":1}", long.as_str()] {
        assert_eq!(from_page(message), None, "{message:?}");
    }
}

#[test]
fn a_height_that_is_no_height_is_heard_and_changes_nothing() {
    let now = Instant::now();
    let mut live = Live::begin(now);
    assert_eq!((live.phase.clone(), live.height), (Phase::Loading, FIRST_HEIGHT));
    // The first message comes before the page has a body: it says it is there and says no height.
    assert_eq!(live.hear(Event::Beat { height: 0.0, refused: 0, last: None }, now), Change::Drawn);
    assert_eq!((live.phase.clone(), live.height), (Phase::Running, FIRST_HEIGHT));
    for height in [f64::NAN, f64::INFINITY, -5.0, 0.4] {
        assert_eq!(live.hear(Event::Beat { height, refused: 0, last: None }, now), Change::Nothing, "{height}");
        assert_eq!(live.height, FIRST_HEIGHT, "{height}");
    }
    assert_eq!(from_page("b 1e400 0 -"), Some(Event::Beat { height: f64::INFINITY, refused: 0, last: None }));
}

#[test]
fn the_card_is_measured_again_when_the_height_changes_and_not_when_it_stays() {
    let now = Instant::now();
    let mut live = Live::begin(now);
    assert_eq!(live.hear(Event::Beat { height: 300.0, refused: 0, last: None }, now), Change::Height, "the first height is a change");
    assert_eq!(live.height, 300.0);
    assert_eq!(live.hear(Event::Beat { height: 300.0, refused: 0, last: None }, now), Change::Nothing);
    assert_eq!(live.hear(Event::Beat { height: 300.4, refused: 0, last: None }, now), Change::Height, "a height is whole points, rounded up: 301 is not 300");
    assert_eq!(live.height, 301.0);
    assert_eq!(live.hear(Event::Beat { height: 5000.0, refused: 0, last: None }, now), Change::Height);
    assert_eq!(live.height, MOST_HEIGHT, "a page that is taller than the most is cut at it");
    assert_eq!(live.hear(Event::Beat { height: 9000.0, refused: 0, last: None }, now), Change::Nothing, "and stays at it");
    assert_eq!(live.hear(Event::Beat { height: 10.0, refused: 0, last: None }, now), Change::Height);
    assert_eq!(live.height, LEAST_HEIGHT);
}

#[test]
fn what_was_refused_is_counted_by_the_host_and_by_the_page_and_the_count_of_the_page_only_grows() {
    let now = Instant::now();
    let mut live = Live::begin(now);
    assert_eq!(live.refused(), 0);
    assert_eq!(refused_line(live.refused()), None, "nothing refused says nothing");
    assert_eq!(live.hear(Event::Refused(Why::Link), now), Change::Height, "the line under the page appears: the card is taller");
    assert_eq!((live.refused(), live.last), (1, Some(Why::Link)));
    assert_eq!(live.hear(Event::Refused(Why::Form), now), Change::Drawn, "the next one only changes the words of the line");
    assert_eq!((live.refused(), live.last), (2, Some(Why::Form)));
    let mut by_page = Live::begin(now);
    assert_eq!(by_page.hear(Event::Beat { height: 200.0, refused: 1, last: Some(Why::Network) }, now), Change::Height, "the first refusal that the page counted is the same");
    assert_eq!(by_page.hear(Event::Beat { height: 200.0, refused: 2, last: Some(Why::Network) }, now), Change::Drawn);
    assert_eq!(live.hear(Event::Beat { height: 100.0, refused: 3, last: Some(Why::Network) }, now), Change::Height);
    assert_eq!((live.refused(), live.last), (5, Some(Why::Network)), "the page's own 3 and the host's 2");
    // A count that went down is the page's mistake or an older message: it is not taken back.
    assert_eq!(live.hear(Event::Beat { height: 100.0, refused: 2, last: Some(Why::Form) }, now), Change::Nothing);
    assert_eq!((live.refused(), live.last), (5, Some(Why::Network)));
    // One more of the page's own is a change of what the card says and not of its height.
    assert_eq!(live.hear(Event::Beat { height: 100.0, refused: 5, last: None }, now), Change::Drawn);
    assert_eq!((live.refused(), live.last), (7, Some(Why::Network)), "no directive named: the last stays what it was");
    assert_eq!(refused_line(1).as_deref(), Some("No network here: 1 request refused"));
    assert_eq!(refused_line(7).as_deref(), Some("No network here: 7 requests refused"));
    let mut loud = Live::begin(now);
    for _ in 0..10 {
        loud.hear(Event::Refused(Why::Network), now);
    }
    loud.hear(Event::Beat { height: 100.0, refused: u32::MAX, last: None }, now);
    assert_eq!(loud.refused(), u32::MAX, "the sum saturates and does not wrap");
}

#[test]
fn a_page_that_stops_answering_is_cut_after_the_silence_it_may_have_and_says_so() {
    let began = Instant::now();
    let mut live = Live::begin(began);
    // A page that has not said anything yet has longer: it is being loaded.
    assert!(!live.check(began + SILENT_FOR), "six seconds of silence is not the end of a page that has not been heard");
    assert!(!live.check(began + FIRST_BEAT_WITHIN - Duration::from_millis(1)));
    assert!(live.check(began + FIRST_BEAT_WITHIN), "ten seconds with no word is the end of it");
    assert_eq!(live.stopped(), Some(&Stop::Silent));
    assert_eq!(Stop::Silent.words(), "Stopped: it did not answer");
    assert!(!live.check(began + FIRST_BEAT_WITHIN * 2), "a page that was stopped is not stopped again");
    // A page that spoke has the shorter silence, counted from its last word.
    let mut live = Live::begin(began);
    let spoke = began + Duration::from_secs(2);
    live.hear(Event::Beat { height: 100.0, refused: 0, last: None }, spoke);
    assert!(!live.check(spoke + SILENT_FOR - Duration::from_millis(1)));
    assert!(live.check(spoke + SILENT_FOR));
    // What a stopped page says after that is not heard: it stays as it was stopped.
    let height = live.height;
    assert_eq!(live.hear(Event::Beat { height: 400.0, refused: 9, last: Some(Why::Network) }, spoke + SILENT_FOR), Change::Nothing);
    assert_eq!((live.height, live.refused(), live.stopped()), (height, 0, Some(&Stop::Silent)));
}

#[test]
fn a_page_that_keeps_talking_is_never_cut_and_one_that_is_shown_again_has_its_time_again() {
    let began = Instant::now();
    let mut live = Live::begin(began);
    let mut now = began;
    for _ in 0..40 {
        now += BEAT;
        live.hear(Event::Beat { height: 100.0, refused: 0, last: None }, now);
        assert!(!live.check(now + BEAT), "a page that told 0.5 s ago is alive");
    }
    assert_eq!(live.stopped(), None);
    // It was put away (scrolled out, another tab in front) for a minute, and is shown again: the silence of the minute is not held against it.
    let later = now + Duration::from_secs(60);
    live.shown_again(later);
    assert!(!live.check(later + SILENT_FOR - Duration::from_millis(1)));
    assert!(live.check(later + SILENT_FOR), "and from then on it has the silence that a page has");
}

#[test]
fn a_view_that_ended_or_could_not_be_made_stops_the_card_and_says_why() {
    let now = Instant::now();
    let mut crashed = Live::begin(now);
    assert_eq!(crashed.hear(Event::Crashed, now), Change::Height, "the card is measured again: it is its source now");
    assert_eq!(crashed.stopped(), Some(&Stop::Crashed));
    assert_eq!(Stop::Crashed.words(), "Stopped: its web view ended");
    let mut failed = Live::begin(now);
    failed.hear(Event::Failed("the system has no web view".into()), now);
    assert_eq!(failed.stopped(), Some(&Stop::Failed("the system has no web view".into())));
    assert_eq!(Stop::Failed("the system has no web view".into()).words(), "Stopped: the system has no web view");
    // A reason that is long is cut, as a line of a card is.
    let long = Stop::Failed("w".repeat(500)).words();
    assert!(long.chars().count() < 200, "{long}");
    // The load that finished is not a change of what the card says, but it is a word from the page's side.
    let mut loaded = Live::begin(now);
    assert_eq!(loaded.hear(Event::Loaded, now), Change::Drawn, "the view was hidden until it was loaded: the card puts it in");
    assert_eq!(loaded.phase, Phase::Loading, "only the page's own word makes it run");
}

#[test]
fn a_view_that_is_made_again_keeps_its_height_and_its_count_and_gets_the_time_of_a_new_one() {
    let began = Instant::now();
    let mut live = Live::begin(began);
    live.hear(Event::Beat { height: 250.0, refused: 2, last: Some(Why::Network) }, began);
    let again = began + Duration::from_secs(100);
    live.reopen(again);
    assert_eq!((live.phase.clone(), live.height, live.refused()), (Phase::Loading, 250.0, 2), "it loads again at the height that it had, so that the card does not jump");
    assert!(!live.check(again + SILENT_FOR), "and has the longer time of a page that has not been heard");
    assert!(live.check(again + FIRST_BEAT_WITHIN));
    // A card that was stopped stays stopped: a view is not made again for it.
    live.reopen(again + FIRST_BEAT_WITHIN * 2);
    assert_eq!(live.stopped(), Some(&Stop::Silent));
}
