//! The address field searches (`browser_search`, b280, his form of 2026-10-27: DuckDuckGo). What is typed in the FIELD and is no address is searched
//! for there; what is an address is the page it always was; `cursio browser open` and the agent's tool keep the strict rule of `browser::address`
//! (a phrase is refused, a word is a host) and so does the viewer for what comes to it (`page_address`). A test here never reaches the engine: it
//! reads the address that the field comes to, and nothing opens it.

use super::*;
use crate::browser_protocol::{address, is_file_path};

/// The address of the engine that a file which names none gives the field: DuckDuckGo, as it always was (`SearchEngine::default`; the test below holds them together).
const SEARCH_ADDRESS: &str = "https://duckduckgo.com/?q=";

/// What the field comes to for a search: the engine's address and the query.
fn search(query: &str) -> String {
    format!("{SEARCH_ADDRESS}{query}")
}

/// `(typed, the page it comes to)`: what a person writes as an address, and the field's word for it is `super::address`'s, as it was.
const PAGES: &[(&str, &str)] = &[
    ("example.com", "https://example.com"),
    ("example.com/path", "https://example.com/path"),
    ("example.com/a?b=c#d", "https://example.com/a?b=c#d"),
    ("example.com:3000", "https://example.com:3000"),
    ("sub.example.co.uk", "https://sub.example.co.uk"),
    ("EXAMPLE.COM", "https://EXAMPLE.COM"),
    ("пример.рф", "https://пример.рф"),
    ("https://example.com", "https://example.com"),
    ("http://example.com/", "http://example.com/"),
    ("HTTP://X/Y", "HTTP://X/Y"),
    ("https://x", "https://x"),
    ("about:blank", "about:blank"),
    ("localhost", "http://localhost"),
    ("localhost:3000", "http://localhost:3000"),
    ("LOCALHOST:3000/a?b=c#d", "http://LOCALHOST:3000/a?b=c#d"),
    ("app.localhost", "http://app.localhost"),
    ("127.0.0.1", "http://127.0.0.1"),
    ("127.0.0.1:8080/x", "http://127.0.0.1:8080/x"),
    ("192.168.1.20:8080", "http://192.168.1.20:8080"),
    ("8.8.8.8", "https://8.8.8.8"),
    ("[::1]:3000", "http://[::1]:3000"),
    ("[2001:db8::1]:8080", "https://[2001:db8::1]:8080"),
    ("nas:8080", "http://nas:8080"),
    ("devbox:5173/index.html", "http://devbox:5173/index.html"),
    // A word with a path is a path that a host serves, as it was.
    ("intranet/wiki", "https://intranet/wiki"),
    ("rust/book", "https://rust/book"),
    // A user in front of the host is not part of it.
    ("me@example.com", "https://me@example.com"),
];

/// `(typed, the query of the search it comes to)`: what is no address.
const SEARCHES: &[(&str, &str)] = &[
    ("how to cook rice", "how+to+cook+rice"),
    ("  how   to\tcook\nrice  ", "how+to+cook+rice"),
    // One word that is no host: `address` took each for the host of that name; the field asks the engine.
    ("rust", "rust"),
    ("cursio", "cursio"),
    ("notlocal", "notlocal"),
    ("Rust", "Rust"),
    ("what is rust?", "what+is+rust%3F"),
    ("rust?", "rust%3F"),
    // A phrase that has something address-like in it is still a phrase.
    ("example.com is down", "example.com+is+down"),
    ("localhost:3000 will not start", "localhost%3A3000+will+not+start"),
    ("https://example.com is what", "https%3A%2F%2Fexample.com+is+what"),
    // Every byte that is not a letter, a digit or one of `-._~` is escaped, so nothing typed is more than a word of the query.
    ("?", "%3F"),
    ("#", "%23"),
    ("&", "%26"),
    ("=", "%3D"),
    ("/", "%2F"),
    ("a&b=c", "a%26b%3Dc"),
    ("a?b=c&d=e#f", "a%3Fb%3Dc%26d%3De%23f"),
    ("100%", "100%25"),
    ("%41", "%2541"),
    ("%", "%25"),
    ("c++", "c%2B%2B"),
    ("a+b", "a%2Bb"),
    ("quote\"s and 'ticks'", "quote%22s+and+%27ticks%27"),
    ("<script>alert(1)</script>", "%3Cscript%3Ealert%281%29%3C%2Fscript%3E"),
    ("a.b-c_d~e", "a.b-c_d~e"),
    // The words of another language, and what is not a letter at all.
    ("привет мир", "%D0%BF%D1%80%D0%B8%D0%B2%D0%B5%D1%82+%D0%BC%D0%B8%D1%80"),
    ("naïve café", "na%C3%AFve+caf%C3%A9"),
    ("日本語", "%E6%97%A5%E6%9C%AC%E8%AA%9E"),
    ("\u{1f980} crab", "%F0%9F%A6%80+crab"),
    ("e\u{301}", "e%CC%81"),
    // White space of every kind is a space, and a control character is one too.
    ("a\u{a0}b", "a+b"),
    ("a\u{2003}b\u{3000}c", "a+b+c"),
    ("a\u{0}b", "a+b"),
    ("\u{7}bell", "bell"),
    ("a\u{1b}[31mred", "a+%5B31mred"),
    ("line one\r\nline two", "line+one+line+two"),
];

#[test]
fn what_a_person_writes_as_an_address_is_the_page_it_was() {
    let wrong: Vec<String> = PAGES
        .iter()
        .filter_map(|&(typed, page)| match typed_address(typed) {
            Ok(got) if got == page => None,
            got => Some(format!("{typed:?} came to {got:?}, wanted {page:?}")),
        })
        .collect();
    assert!(wrong.is_empty(), "{} of {} rows are wrong:\n{}", wrong.len(), PAGES.len(), wrong.join("\n"));
}

#[test]
fn what_is_no_address_is_searched_for_with_every_byte_that_is_not_plain_escaped() {
    let wrong: Vec<String> = SEARCHES
        .iter()
        .filter_map(|&(typed, query)| match typed_address(typed) {
            Ok(got) if got == search(query) => None,
            got => Some(format!("{typed:?} came to {got:?}, wanted {:?}", search(query))),
        })
        .collect();
    assert!(wrong.is_empty(), "{} of {} rows are wrong:\n{}", wrong.len(), SEARCHES.len(), wrong.join("\n"));
}

#[test]
fn the_engine_that_nothing_names_is_duckduckgo_and_the_words_are_the_only_thing_that_is_sent_to_it() {
    assert_eq!(SEARCH_ADDRESS, SearchEngine::default().address());
    for &(typed, _) in SEARCHES {
        let url = typed_address(typed).expect("a search");
        let query = url.strip_prefix(SEARCH_ADDRESS).unwrap_or_else(|| panic!("{typed:?}: {url}"));
        assert!(!query.is_empty(), "{typed:?}: an empty query");
        assert!(query.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"%+._~-".contains(&byte)), "{typed:?}: a byte that is not plain in {query}");
        // A percent sign is always the start of two hexadecimal digits in capitals, so that the engine reads back what was typed.
        let mut bytes = query.bytes().peekable();
        while let Some(byte) = bytes.next() {
            if byte == b'%' {
                let pair = [bytes.next().unwrap_or(b'?'), bytes.next().unwrap_or(b'?')];
                assert!(pair.iter().all(|digit| digit.is_ascii_digit() || (b'A'..=b'F').contains(digit)), "{typed:?}: a broken escape in {query}");
            }
        }
    }
}

#[test]
fn what_the_field_came_to_is_what_the_viewer_and_the_field_accept_again() {
    // The window sends the address that the field came to, and the viewer holds it to the page rule: a search must pass both, and unchanged.
    for &(typed, _) in SEARCHES {
        let url = typed_address(typed).expect("a search");
        assert_eq!(typed_address(&url).as_deref(), Ok(url.as_str()), "{typed:?}: the field again");
        assert_eq!(page_address(&url).as_deref(), Ok(url.as_str()), "{typed:?}: the viewer");
    }
    for &(typed, _) in PAGES {
        let url = typed_address(typed).expect("a page");
        assert_eq!(page_address(&url).as_deref(), Ok(url.as_str()), "{typed:?}: the viewer");
    }
}

#[test]
fn the_command_the_tool_and_the_viewer_keep_the_strict_rule_and_search_for_nothing() {
    // `browser::address` is what `cursio browser open` and the agent's tool use, and it is as it was: a phrase is refused, a word is a host.
    assert!(address("how to cook rice").is_err());
    assert!(address("what is rust?").is_err());
    assert_eq!(address("rust").as_deref(), Ok("https://rust"));
    assert_eq!(address("cursio").as_deref(), Ok("https://cursio"));
    // And the viewer holds what comes to it from anywhere else to the page rule: nothing is searched for there either.
    for typed in ["how to cook rice", "what is rust?", "two words", "a\u{0}b"] {
        assert!(page_address(typed).expect_err("refused").contains("nothing is searched"), "{typed:?}");
    }
    assert_eq!(page_address("rust").as_deref(), Ok("https://rust"));
    assert_eq!(page_address("example.com").as_deref(), Ok("https://example.com"));
    assert_eq!(page_address(""), Err("Type an address.".to_string()));
    assert!(page_address("file:///etc/passwd").is_err());
    assert!(page_address("javascript:alert(1)").is_err());
}

#[test]
fn files_and_script_are_refused_whatever_else_is_typed_with_them_and_are_never_searched_for() {
    for typed in [
        "file:///etc/passwd",
        "FILE:///etc/passwd",
        "file:/etc/passwd",
        "file: how to open a file",
        "File:Cargo.toml",
        "data:text/html,<b>hi</b>",
        "DATA:text/plain,hi",
        "data: structures in rust",
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        "javascript: alert(1)",
        "  javascript:void(0)  ",
    ] {
        let said = typed_address(typed).expect_err(typed);
        assert!(said.contains("Files of this computer") || said.contains("Only pages"), "{typed:?}: {said}");
        assert!(!said.contains("duckduckgo"), "{typed:?}: {said}");
    }
    // A scheme that is no page is refused as the command refuses it, and no word that has none is taken for one.
    for typed in ["ftp://example.com", "mailto:me@example.com", "chrome://settings", "view-source:https://example.com", "tel:+123"] {
        assert!(typed_address(typed).is_err(), "{typed:?}");
    }
    // A colon is not a scheme where a phrase has it, or a port.
    assert_eq!(typed_address("rust: the book").as_deref(), Ok(search("rust%3A+the+book").as_str()));
    assert_eq!(typed_address("a:1 b").as_deref(), Ok(search("a%3A1+b").as_str()));
}

/// `(typed, whether it is the path of a file of a computer)`: a drive path and a share path are, in every way a person writes them, and nothing that is an address or words to look for is.
const PATHS: &[(&str, bool)] = &[
    (r"C:\x", true),
    (r"c:\Users\me\a.html", true),
    ("C:/x", true),
    ("d:/notes/a.html", true),
    (r"C:\", true),
    ("C:", true),
    // A space in a path does not make it words to look for.
    (r"C:\Program Files\app\index.html", true),
    (r"\\host\share", true),
    (r"\\host\share\a b.html", true),
    (r"\\?\C:\x", true),
    ("  C:\\x  ", true),
    // What a person writes as an address, and words, are not paths: a port is not a drive, a scheme of two letters or more is no drive, and a path of this system is searched as it was.
    ("c:5000", false),
    ("c:5000/a", false),
    ("localhost:3000", false),
    ("example.com", false),
    ("https://x", false),
    ("ab:\\x", false),
    ("rust: the book", false),
    ("a:b", false),
    ("/path", false),
    ("a\\b", false),
];

#[test]
fn a_drive_path_and_a_share_path_are_files_refused_as_file_pages_are_and_never_taken_for_a_scheme_or_searched_for() {
    let mut wrong: Vec<String> = Vec::new();
    for &(typed, is_path) in PATHS {
        let typed_trimmed = typed.trim();
        if is_file_path(typed_trimmed) != is_path {
            wrong.push(format!("{typed:?}: is_file_path says {}", !is_path));
        }
        let field = typed_address(typed);
        let command = address(typed);
        let viewer = page_address(typed);
        if is_path {
            let refused = Err(FILES_REFUSED.to_string());
            if field != refused {
                wrong.push(format!("{typed:?}: the field came to {field:?}"));
            }
            if command != refused {
                wrong.push(format!("{typed:?}: the command came to {command:?}"));
            }
            // The viewer asks for no space before it asks what the line is, so a path with one is refused for that.
            if viewer.is_ok() || (!typed_trimmed.contains(' ') && viewer != refused) {
                wrong.push(format!("{typed:?}: the viewer came to {viewer:?}"));
            }
        } else if field == Err(FILES_REFUSED.to_string()) || command == Err(FILES_REFUSED.to_string()) {
            wrong.push(format!("{typed:?}: refused as a file, and it is none"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} rows are wrong:\n{}", wrong.len(), PATHS.len(), wrong.join("\n"));
}

#[test]
fn nothing_typed_is_a_search_for_nothing() {
    for typed in ["", " ", "   ", "\t", "\n\n", "\u{a0}", "\u{3000}\u{3000}", "\u{0}", "\u{7}\u{1b}", "\u{0}\u{0}\u{0}"] {
        assert_eq!(typed_address(typed), Err("Type an address.".to_string()), "{typed:?}");
    }
}

#[test]
fn a_search_is_as_long_as_a_question_and_no_longer() {
    // 500 letters are searched for, 501 are not: a paste of a page is not a question, and a line of that length is not put on the wire.
    let most = "a".repeat(SEARCH_LETTERS);
    assert_eq!(typed_address(&most), Ok(search(&most)));
    let one_more = "a".repeat(SEARCH_LETTERS + 1);
    let said = typed_address(&one_more).expect_err("too long");
    assert!(said.contains("too long") && said.contains(&SEARCH_LETTERS.to_string()), "{said}");
    // What counts is the words that are sent: the white space that is squeezed out does not count, and a letter is a letter in any script.
    let spaced = format!("{}{}", "a ".repeat(SEARCH_LETTERS / 2), "\n\n\n   ");
    assert!(typed_address(&spaced).is_ok());
    assert!(typed_address(&"\u{1f980}".repeat(SEARCH_LETTERS)).is_ok());
    assert!(typed_address(&"\u{1f980}".repeat(SEARCH_LETTERS + 1)).is_err());
    // A paste of a megabyte is refused, and no line of that length is made of it.
    assert!(typed_address(&"word ".repeat(200_000)).is_err());
    // A very long ADDRESS is still an address (the page rule has never had a length), and is not turned into a search.
    let long = format!("{}.example.com", "a".repeat(5_000));
    assert_eq!(typed_address(&long), Ok(format!("https://{long}")));
}

#[test]
fn every_control_character_and_every_kind_of_space_is_a_space_and_none_is_sent_as_it_was() {
    let mut tried = 0;
    for code in (0_u32..=0x1f).chain(0x7f..=0x9f).chain([0xa0, 0x2028, 0x2029, 0x3000, 0xfeff, 0x200b]) {
        let Some(ch) = char::from_u32(code) else { continue };
        let url = typed_address(&format!("a{ch}b")).unwrap_or_else(|why| panic!("U+{code:04X}: {why}"));
        let query = url.strip_prefix(SEARCH_ADDRESS).unwrap_or_else(|| panic!("U+{code:04X}: {url}"));
        // The character is a space, or is escaped as the bytes of its UTF-8, and the two letters stand on either side of it.
        assert!(query.starts_with('a') && query.ends_with('b'), "U+{code:04X}: {query}");
        assert!(query.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"%+".contains(&byte)), "U+{code:04X}: {query}");
        assert!(!url.contains(ch) || ch.is_ascii_alphanumeric(), "U+{code:04X}: it is in {url}");
        tried += 1;
    }
    assert!(tried > 60, "{tried}");
}

#[test]
fn what_is_shaped_like_an_address_but_has_no_host_in_it_is_a_search() {
    // The shapes that are NOT a host however they are dressed: nothing before a port, a path, a query or a fragment, an at sign with no dot after
    // it, brackets that hold no address, and characters that no name has. (A dot between letters is a host, as it was.)
    for (typed, query) in [
        (":8080", "%3A8080"),
        ("/path", "%2Fpath"),
        ("?q=rust", "%3Fq%3Drust"),
        ("#top", "%23top"),
        ("exa!mple.com", "exa%21mple.com"),
        ("exa\"mple.com", "exa%22mple.com"),
        ("a@b", "a%40b"),
        ("@", "%40"),
        ("[", "%5B"),
        ("[]", "%5B%5D"),
    ] {
        assert_eq!(typed_address(typed), Ok(search(query)), "{typed:?}");
    }
}
