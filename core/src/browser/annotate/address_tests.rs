//! The address of a page as an agent is told it (`safe_url`), in every shape that the Browser hands over: what must stay (the host, the path, the page numbers, the words of a route) and what must not (a
//! sign-in, a token, the query that a page keeps after a `#`). Each case is a form that a page or a person's typing really has. Every secret here is a marker that no page could have, and every host is one
//! that is reserved for tests. Logic only: no case reads a size, a colour or a word of a look.
use super::*;

/// What no address that is told may hold: it stands where a secret would.
const MARK: &str = "PRIVATE-MARKER";

/// What stands in the place of a value that was left out.
const OUT: &str = "\u{2026}";

/// A sign-in before the host in every form that a browser reads as one, and what is told of the address without it.
const SIGN_IN: [(&str, &str); 14] = [
    ("https://name:PRIVATE-MARKER-1@host.invalid/a/b?page=2", "https://host.invalid/a/b?page=2"),
    ("https://PRIVATE-MARKER-1@host.invalid/a", "https://host.invalid/a"),
    ("https://name:PRIVATE-MARKER-1@host.invalid:8443/a?page=2", "https://host.invalid:8443/a?page=2"),
    ("https://name:p@PRIVATE-MARKER-1@host.invalid/a", "https://host.invalid/a"),
    ("http://name:PRIVATE-MARKER-1@[::1]:8080/a", "http://[::1]:8080/a"),
    ("https://name:PRIVATE-MARKER-1@host.invalid?page=2", "https://host.invalid?page=2"),
    ("ftp://name:PRIVATE-MARKER-1@host.invalid/a", "ftp://host.invalid/a"),
    ("//name:PRIVATE-MARKER-1@host.invalid/a", "//host.invalid/a"),
    ("view-source:https://name:PRIVATE-MARKER-1@host.invalid/a", "view-source:https://host.invalid/a"),
    ("  https://name:PRIVATE-MARKER-1@host.invalid/a  ", "https://host.invalid/a"),
    // More slashes than the two are read by a browser as the two: the sign-in is still the sign-in.
    ("https:///name:PRIVATE-MARKER-1@host.invalid/a", "https:///host.invalid/a"),
    ("https:////name:PRIVATE-MARKER-1@host.invalid/a", "https:////host.invalid/a"),
    // An address that stands in a value or in an anchor is an address, as every address is.
    ("https://host.invalid/a?next=https://name:PRIVATE-MARKER-1@other.invalid/", "https://host.invalid/a?next=https://other.invalid/"),
    ("https://host.invalid/a#https://name:PRIVATE-MARKER-1@other.invalid/", "https://host.invalid/a#https://other.invalid/"),
];

/// Names that a page keeps what only one person should hold under, in any case, and one beside another in a query.
const SECRET_NAMES: [&str; 39] = [
    "token", "access_token", "id_token", "refresh_token", "code", "state", "sig", "key", "api_key", "apikey", "api-key", "sid", "otp", "nonce", "pass", "password", "passwd", "client_secret", "secret",
    "Signature", "X-Amz-Signature", "X-Amz-Credential", "X-Amz-Security-Token", "auth", "authorization", "session", "sessionid", "csrf", "xsrf", "jwt", "bearer", "cookie", "private_key", "TOKEN", "Code",
    "STATE", "Sig", "oauth_verifier", "secret_code",
];

/// The query that a page keeps after a `#` (a page that routes there), the fields that a sign-in leaves there, an anchor that is made of opaque letters, and a value that is an address with a query of its own.
const ROUTES: [(&str, &str); 11] = [
    ("https://host.invalid/#/callback?code=PRIVATE-MARKER-1", "https://host.invalid/#/callback?code=\u{2026}"),
    ("https://host.invalid/#/callback?code=PRIVATE-MARKER-1&state=PRIVATE-MARKER-2", "https://host.invalid/#/callback?code=\u{2026}&state=\u{2026}"),
    ("https://host.invalid/#!/cb?code=PRIVATE-MARKER-1", "https://host.invalid/#!/cb?code=\u{2026}"),
    ("https://host.invalid/a#?code=PRIVATE-MARKER-1&page=2", "https://host.invalid/a#?code=\u{2026}&page=2"),
    ("https://host.invalid/a#access_token=PRIVATE-MARKER-1&token_type=bearer", "https://host.invalid/a#access_token=\u{2026}&token_type=\u{2026}"),
    ("https://host.invalid/a#access_token=PRIVATE-MARKER-1?x=1", "https://host.invalid/a#access_token=\u{2026}"),
    ("https://host.invalid/a#x=1?code=PRIVATE-MARKER-1", "https://host.invalid/a#x=1?code=\u{2026}"),
    ("https://host.invalid/a#ab12cd34ab12cd34ab12cd34ab12cd34ab12cd34", "https://host.invalid/a#\u{2026}"),
    ("https://host.invalid/a#https://other.invalid/x?code=PRIVATE-MARKER-1", "https://host.invalid/a#https://other.invalid/x?code=\u{2026}"),
    // What a page that did not load can have, said whole: the sign-in, a field of the query and a route that carries a field.
    (
        "https://name:PRIVATE-MARKER-1@host.invalid/app?page=2&code=PRIVATE-MARKER-2#/callback?state=PRIVATE-MARKER-3",
        "https://host.invalid/app?page=2&code=\u{2026}#/callback?state=\u{2026}",
    ),
    // The query of an address in a value is read as a query is.
    ("https://host.invalid/a?next=https://other.invalid/cb?code=PRIVATE-MARKER-1", "https://host.invalid/a?next=https://other.invalid/cb?code=\u{2026}"),
];

/// What a person reads in an address and an agent needs: the path, the numbers of a page, the words of a search, an anchor, a route, a port, and the words of any language. None of it changes.
const KEPT: [&str; 14] = [
    "https://host.invalid/docs/guide/page-2",
    "https://host.invalid/list?page=2&per_page=50&sort=name&q=hello+world",
    "https://host.invalid/search?q=why?+not&page=2",
    "https://host.invalid/a#section-2",
    "https://host.invalid/a#/docs/guide/page-2",
    "https://host.invalid/a#/search?q=rust&page=2",
    "https://host.invalid/a#page=2",
    "https://host.invalid:8443/a/b/c.html?lang=ru&v=3",
    "http://127.0.0.1:8939/",
    "file:///tmp/example/page.html",
    "https://host.invalid/\u{434}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b}/\u{441}\u{442}\u{440}\u{430}\u{43d}\u{438}\u{446}\u{430}-2?q=\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}&page=2#\u{440}\u{430}\u{437}\u{434}\u{435}\u{43b}-3",
    "https://host.invalid/\u{6587}\u{6863}/\u{7b2c}2\u{9875}?q=\u{4f60}\u{597d}&page=2",
    "https://host.invalid/a?q=\u{5e9}\u{5dc}\u{5d5}\u{5dd}&page=2",
    "https://host.invalid/a?q=\u{1f642}\u{1f642}\u{1f642}&page=2",
];

/// How many whole characters, as a person counts them, a text has.
fn width(text: &str) -> usize {
    graphemes::clusters(text).count()
}

fn picked(url: &str, title: &str) -> Annotation {
    Annotation {
        n: 1,
        element: "button#go".to_string(),
        selector: "main > button#go".to_string(),
        rect: Rect { x: 1.0, y: 2.0, width: 30.0, height: 10.0 },
        viewport: (900, 640),
        url: url.to_string(),
        title: title.to_string(),
        ..Annotation::default()
    }
}

#[test]
fn a_sign_in_before_the_host_is_never_kept_in_any_form_that_a_browser_reads_as_one() {
    for (raw, told) in SIGN_IN {
        assert_eq!(safe_url(raw), told, "{raw}");
        assert!(!safe_url(raw).contains(MARK), "{raw}");
    }
}

#[test]
fn a_field_named_like_a_secret_keeps_its_name_and_not_its_value_in_any_case_and_any_place() {
    for name in SECRET_NAMES {
        let raw = format!("https://host.invalid/a/b?page=2&{name}={MARK}-2&per_page=50");
        assert_eq!(safe_url(&raw), format!("https://host.invalid/a/b?page=2&{name}={OUT}&per_page=50"), "{name}");
        // The same name in the query of a route, which a page keeps after the `#`.
        let route = format!("https://host.invalid/#/callback?{name}={MARK}-3&page=2");
        assert_eq!(safe_url(&route), format!("https://host.invalid/#/callback?{name}={OUT}&page=2"), "{name}");
    }
    // One name again and again, and fields that a `;` parts as a `&` does.
    assert_eq!(
        safe_url("https://host.invalid/a?token=PRIVATE-MARKER-1&x=1&token=PRIVATE-MARKER-2&token=PRIVATE-MARKER-3"),
        "https://host.invalid/a?token=\u{2026}&x=1&token=\u{2026}&token=\u{2026}"
    );
    assert_eq!(safe_url("https://host.invalid/a?x=1;token=PRIVATE-MARKER-1"), "https://host.invalid/a?x=1&token=\u{2026}");
    // A path that is the value of a field has a query of its own, and a value that is in a language is as secret as any when its name says so.
    assert_eq!(safe_url("https://host.invalid/a?next=/cb?code=PRIVATE-MARKER-1&page=2"), "https://host.invalid/a?next=/cb?code=\u{2026}&page=2");
    assert_eq!(safe_url("https://host.invalid/a?token=\u{79d8}\u{5bc6}-PRIVATE-MARKER-1&q=\u{4f60}\u{597d}"), "https://host.invalid/a?token=\u{2026}&q=\u{4f60}\u{597d}");
}

#[test]
fn the_query_that_a_page_keeps_after_a_hash_is_read_as_a_query_is() {
    for (raw, told) in ROUTES {
        assert_eq!(safe_url(raw), told, "{raw}");
        assert!(!safe_url(raw).contains(MARK), "{raw}");
    }
}

#[test]
fn the_path_the_numbers_of_a_page_and_the_words_of_a_person_are_what_they_were() {
    for kept in KEPT {
        assert_eq!(safe_url(kept), kept);
    }
}

#[test]
fn a_name_longer_than_a_name_is_read_whole_and_a_cut_never_lets_a_secret_through() {
    // A key of a length that nobody gives a field, with the word that names a secret at its end, at every length from where the name of an attribute is read to where the address is cut.
    for letters in [0, 20, 57, 58, 59, 60, 61, 70, 90, 200, 600, 1100] {
        let raw = format!("https://host.invalid/a?page=2&{}token={MARK}-1&per_page=50", "a".repeat(letters));
        let told = safe_url(&raw);
        assert!(!told.contains(MARK), "{letters}: {told}");
        assert!(told.starts_with("https://host.invalid/a?page=2"), "{letters}: {told}");
    }
    // The address is cut to a length, and more is kept of it than that before it is read: at every length around those two and with the secret before, among, past and where the cut falls.
    for total in [250usize, 299, 300, 301, 1199, 1200, 1201, 1500, 5000] {
        let filler = "z".repeat(total.saturating_sub(40));
        let path = "p".repeat(total);
        for raw in [
            format!("https://host.invalid/a?token={MARK}-1&page=2&{filler}=1"),
            format!("https://host.invalid/a?page=2&{filler}=1&token={MARK}-2"),
            format!("https://host.invalid/a?page=2&x={filler}&code={MARK}-3&page=3"),
            format!("https://name:{MARK}-4@host.invalid/{path}?page=2"),
            format!("https://host.invalid/{path}#/callback?code={MARK}-5"),
            format!("https://host.invalid/{path}?token={MARK}-6"),
            format!("https://host.invalid/\u{434}{path}?q=\u{1f642}\u{200d}\u{1f642}&token={MARK}-7"),
        ] {
            let told = safe_url(&raw);
            assert!(!told.contains(MARK), "{total}: {told}");
            assert!(width(&told) <= MOST_URL, "{total}: {} characters", width(&told));
            assert!(told.starts_with("https://host.invalid/"), "{total}: {told}");
        }
    }
    // An address that fits is not shortened, and one that does not is cut once, within the limit, and says so.
    let fits = format!("https://host.invalid/{}", "p".repeat(MOST_URL - "https://host.invalid/".len()));
    assert_eq!(safe_url(&fits), fits);
    let cut = safe_url(&format!("{fits}p"));
    assert_eq!(width(&cut), MOST_URL);
    assert!(cut.ends_with(OUT) && cut.starts_with("https://host.invalid/ppp"), "{cut}");
}

#[test]
fn an_address_that_was_made_safe_is_the_same_when_it_is_made_safe_again() {
    let mut every: Vec<String> = SIGN_IN.iter().map(|(raw, _)| raw.to_string()).chain(ROUTES.iter().map(|(raw, _)| raw.to_string())).chain(KEPT.iter().map(|kept| kept.to_string())).collect();
    every.extend(SECRET_NAMES.iter().map(|name| format!("https://host.invalid/a?page=2&{name}={MARK}-1&per_page=50#/x?{name}={MARK}-2")));
    every.push(format!("https://host.invalid/a?page=2&{}=1&token={MARK}-3", "z".repeat(1300)));
    every.push(format!("https://host.invalid/{}?token={MARK}-4", "p".repeat(400)));
    for raw in every {
        let once = safe_url(&raw);
        assert_eq!(safe_url(&once), once, "{raw}");
    }
}

#[test]
fn a_note_under_a_chip_and_the_block_say_the_safe_address_whoever_wrote_the_note() {
    const URL: &str = "https://name:PRIVATE-MARKER-1@host.invalid/app?page=2&code=PRIVATE-MARKER-2#/callback?state=PRIVATE-MARKER-3";
    const TITLE: &str = "Sign in https://host.invalid/app?token=PRIVATE-MARKER-4";
    const TOLD_URL: &str = "https://host.invalid/app?page=2&code=\u{2026}#/callback?state=\u{2026}";
    const TOLD_TITLE: &str = "Sign in https://host.invalid/app?token=\u{2026}";
    let page_line = format!("Page: {TOLD_TITLE} ({TOLD_URL})");
    // Written by the window: what the file holds is already safe, and what is read from it is the same.
    let written = picked(URL, TITLE).file_text();
    assert!(!written.contains(MARK), "{written}");
    let read = Annotation::from_file_text(&written).expect("a note of ours");
    assert_eq!((read.url.as_str(), read.title.as_str()), (TOLD_URL, TOLD_TITLE));
    assert_eq!(read, read.bounded());
    // Written by hand, or by a build that kept more of the address: what is read is made safe as it is read, and the block is made of what was read.
    let by_hand = format!(r#"{{"n":1,"element":"button#go","url":"{URL}","title":"{TITLE}"}}"#);
    let read = Annotation::from_file_text(&by_hand).expect("a note of ours");
    assert_eq!((read.url.as_str(), read.title.as_str()), (TOLD_URL, TOLD_TITLE));
    for block in [block_of(&[read]), block_of(&[picked(URL, TITLE)])] {
        assert!(!block.contains(MARK), "{block}");
        assert!(block.contains(&page_line), "{block}");
    }
    // Taking a note back and putting it away again does not bring the address back.
    let again = Annotation::from_file_text(&Annotation::from_file_text(&by_hand).expect("a note of ours").file_text()).expect("a note of ours");
    assert_eq!((again.url.as_str(), again.title.as_str()), (TOLD_URL, TOLD_TITLE));
    // The tip of a chip says nothing of the address, whatever it was.
    assert!(!tip_of(&picked(URL, TITLE)).contains(MARK));
}
