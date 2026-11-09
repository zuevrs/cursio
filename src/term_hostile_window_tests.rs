//! What the window's own readers do with what a program printed: a link it marked (OSC 8) or wrote out, the file address a link names,
//! and the name a tab is given from a title. Each is fed addresses and lines that no one meant: spaces and control characters, a host of
//! 70,000 letters, `%00`, `%2e%2e/`, a path that is not text, and ten megabytes of any of them.

use crate::lines::testing::{feed, terminal};
use crate::links::{allowed, find_addresses, link_at, local_file};
use crate::tabs;
use crate::testkit::mutate;
use alacritty_terminal::index::{Column, Line, Point};
use std::path::PathBuf;

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

/// A file that is there, for the tests that are asked about the file an address names. What each gives is the path as a `file:` address writes it, the same
/// with two `..` in front written as escaped dots, the file as the program says it, and the file as it says the one with the dots: `/etc/hosts` on a Unix,
/// where every machine has it, and on Windows, which has no such file, one that the test makes, with the drive in front (`/C:/Users/me/hosts`).
struct There {
    address: String,
    dotted_address: String,
    file: PathBuf,
    dotted_file: PathBuf,
}

fn a_file_that_is_there() -> There {
    if cfg!(windows) {
        let file = crate::testkit::scratch::fresh("term-hostile").join("hosts");
        std::fs::write(&file, "127.0.0.1 localhost\n").unwrap();
        let text = file.display().to_string();
        let (drive, rest) = text.split_at(2);
        let slashed = rest.replace('\\', "/");
        There {
            address: format!("/{drive}{slashed}"),
            dotted_address: format!("/{drive}/%2e%2e/%2e%2e{slashed}"),
            dotted_file: PathBuf::from(format!("{drive}\\..\\..{rest}")),
            file,
        }
    } else {
        There {
            address: "/etc/hosts".to_string(),
            dotted_address: "/%2e%2e/%2e%2e/etc/hosts".to_string(),
            file: PathBuf::from("/etc/hosts"),
            dotted_file: PathBuf::from("/../../etc/hosts"),
        }
    }
}

#[test]
fn only_a_web_address_is_a_link_that_a_click_opens() {
    let yes = ["https://a.b/c", " \t https://a.b/c", "HTTPS://A.B", "mailto:a@b.c", "ftp://h/f", "http://x"];
    let no = [
        "",
        "  ",
        "https://",
        "https:",
        "javascript:alert(1)",
        "file:///etc/hosts",
        "data:text/html;base64,AAAA",
        "x-apple.systempreferences:com.apple.preference",
        "\u{202e}https://a.b",
        "ht\0tps://a.b",
        "cursio-mark:prompt",
    ];
    for uri in yes {
        assert!(allowed(uri), "{uri:?}");
    }
    for uri in no {
        assert!(!allowed(uri), "{uri:?}");
    }
    let host = "h".repeat(70_000);
    assert!(allowed(&format!("https://{host}.example/")));
    let ten = format!("https://{}", "a".repeat(10 << 20));
    assert!(mutate::within("allowed on an address of 10 MB", 2, || allowed(&ten)));
}

#[test]
fn a_file_link_is_a_file_here_that_the_decoded_address_names_and_nothing_a_program_dresses_up_as_one() {
    let there = a_file_that_is_there();
    let path = there.address.as_str();
    let hosts = Some(there.file.clone());
    assert_eq!(local_file(&format!("file://{path}")), hosts);
    assert_eq!(local_file(&format!("file://localhost{path}")), hosts);
    assert_eq!(local_file(&format!("  file://{path}")), hosts);
    assert_eq!(local_file(&format!("file://{}", path.replace("hosts", "ho%73ts"))), hosts);
    // Written with dots that are escaped, the address is found as it is written, and the file is the one the plain address names.
    assert_eq!(local_file(&format!("file://{}", there.dotted_address)), Some(there.dotted_file.clone()));
    let long_host = format!("file://{}{path}", "h".repeat(70_000));
    let long_path = format!("file:///{}", "a".repeat(10 << 20));
    let not_here = [
        format!("file://{path}%00"),
        format!("file://{}", path.replace("/hosts", "/%00hosts")),
        format!("file://{path}%0a"),
        format!("file://{path}%1b%5b2J"),
        format!("file://{path}%"),
        format!("file://{path}%4"),
        format!("file://{path}%zz"),
        format!("file://{path}%+7"),
        "file:///%ff%fe".to_string(),
        format!("file://{path}\u{202e}"),
        format!("file://evil.example{path}"),
        format!("file://evil.example.local{path}"),
        "file://".to_string(),
        format!("file:{path}"),
        format!("file:{}", path.trim_start_matches('/')),
        "file:///no/such/folder/for/a/link/to/name".to_string(),
        long_host,
    ];
    for uri in &not_here {
        assert_eq!(local_file(uri), None, "{uri:?}");
    }
    assert_eq!(mutate::within("a file address with a path of 10 MB", 2, || local_file(&long_path)), None);
}

#[test]
fn the_pointer_over_a_link_a_program_made_is_told_what_is_there_and_nothing_outside_the_screen() {
    let mut term = terminal(40, 6);
    let hosts = format!("file://{}", a_file_that_is_there().address);
    feed(
        &mut term,
        &format!(
            "\x1b]8;;https://a.b/c d\x1b\\link text\x1b]8;;\x1b\\ \x1b]8;;javascript:alert(1)\x1b\\js\x1b]8;;\x1b\\ \
             \x1b]8;id=x;{hosts}\x1b\\hosts\x1b]8;;\x1b\\\r\nsee https://example.com/a and https://second.example.\r\n"
        ),
    );
    let over = |line: i32, column: usize| link_at(&term, at(line, column)).map(|link| link.uri);
    assert_eq!(over(0, 0).as_deref(), Some("https://a.b/c d"));
    assert_eq!(over(0, 8).as_deref(), Some("https://a.b/c d"));
    assert_eq!(over(0, 9), None);
    assert_eq!(over(0, 10), None, "a link to a script is no link");
    assert_eq!(over(0, 13).as_deref(), Some(hosts.as_str()));
    assert_eq!(over(1, 6).as_deref(), Some("https://example.com/a"));
    assert_eq!(over(1, 30).as_deref(), Some("https://second.example"));
    for line in [-1000, -1, 0, 1, 5, 6, 1000, i32::MIN, i32::MAX] {
        for column in [0usize, 1, 9, 10, 20, 39, 40, 41, 1_000_000, usize::MAX] {
            let found = link_at(&term, at(line, column));
            if !(0..6).contains(&line) || column >= 40 {
                assert!(found.is_none(), "a link at line {line}, column {column}, outside the screen");
            }
        }
    }
}

#[test]
fn a_link_whose_address_is_ten_megabytes_costs_a_hover_what_it_is_worth() {
    let mut term = terminal(40, 6);
    let uri = format!("https://{}", "a".repeat(10 << 20));
    feed(&mut term, &format!("\x1b]8;;{uri}\x1b\\link text\x1b]8;;\x1b\\\r\n"));
    drop(uri);
    mutate::within("ten hovers over a link of 10 MB", 3, || {
        for column in 0..10 {
            assert!(link_at(&term, at(0, column)).is_some() == (column < 9));
        }
    });
}

#[test]
fn a_line_that_never_ends_costs_a_hover_what_the_rows_of_it_are_worth() {
    let mut term = terminal(80, 10);
    feed(&mut term, &format!("see https://example.com/a {}\r\n", "x".repeat(60_000)));
    mutate::within("a hover over a line of 60,000 letters", 3, || {
        for column in 0..80 {
            link_at(&term, at(0, column));
        }
    });
}

#[test]
fn addresses_are_found_in_a_line_of_a_megabyte_of_anything_in_time_that_grows_with_the_line() {
    let shapes: Vec<(&str, String)> = vec![
        ("a scheme and a blank, repeated", "https:// ".repeat(110_000)),
        ("one address of a megabyte", format!("https://{}", "a".repeat(1 << 20))),
        ("a million closing brackets", format!("https://a{}", ")".repeat(1 << 20))),
        ("a million opening brackets", format!("https://a{}", "(".repeat(1 << 20))),
        ("a million square brackets", format!("https://a{}", "][".repeat(500_000))),
        ("a million full stops", format!("https://a{}", ".".repeat(1 << 20))),
        ("schemes with no end", "http://".repeat(150_000)),
        ("many short addresses", "http://a ".repeat(120_000)),
        ("mailto glued", "mailto:".repeat(150_000)),
        ("capitals", "HTTPS://A ".repeat(100_000)),
    ];
    for (what, text) in shapes {
        let chars: Vec<char> = text.chars().collect();
        let found = mutate::within(what, 3, || find_addresses(&chars));
        for range in &found {
            assert!(range.start < range.end && range.end <= chars.len(), "{what}: {range:?}");
        }
        for pair in found.windows(2) {
            assert!(pair[0].end <= pair[1].start, "{what}: {pair:?} overlap or run backwards");
        }
    }
}

#[test]
fn the_name_a_tab_is_given_from_what_was_typed_or_set_is_one_visible_line_in_time_that_grows_with_it() {
    let rtl = "\u{202e}gpj.txt";
    assert_eq!(tabs::clean_name(rtl).as_deref(), Some("gpj.txt"));
    let one_line = |name: &str| tabs::clean_name(name).is_none_or(|name| !name.chars().any(|ch| ch.is_control() || ch == '\n'));
    for name in ["a\nb", "a\x1b[2Jb", "a\0b", "\u{85}", "a\u{2028}b", "\u{feff}a", "a\u{7f}"] {
        assert!(one_line(name), "{name:?}");
    }
    let ten = "word ".repeat(2 << 20);
    let name = mutate::within("a name of ten megabytes of words", 2, || tabs::clean_name(&ten)).expect("a name");
    assert_eq!(name.chars().count(), tabs::MAX_NAME);
    assert!(name.ends_with('\u{2026}'));
    let lines = "\n".repeat(10 << 20);
    assert_eq!(mutate::within("a name of ten megabytes of line feeds", 2, || tabs::clean_name(&lines)), None);
    // The title that a program sets is tidied the same way and cut at its own, longer, limit.
    assert_eq!(tabs::clean_title(rtl).as_deref(), Some("gpj.txt"));
    let title = mutate::within("a title of ten megabytes of words", 2, || tabs::clean_title(&ten)).expect("a title");
    assert_eq!(title.chars().count(), tabs::MAX_TITLE);
    assert!(title.ends_with('\u{2026}'));
    assert_eq!(mutate::within("a title of ten megabytes of line feeds", 2, || tabs::clean_title(&lines)), None);
}
