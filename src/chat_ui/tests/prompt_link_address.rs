//! The address that is typed in the box of a link: the name of a site with no scheme is given one, anything else goes as it was typed, and blank words are no address. What the
//! box does with it (the link goes behind the selected words as one step of undo) is `window_tests/link_editor.rs`.

use crate::chat_ui::prompt_marks::typed_address;

#[test]
fn the_name_of_a_site_is_given_a_scheme_and_what_has_one_is_left_as_it_was() {
    let cases = [
        ("example.com", "https://example.com"),
        ("  example.com/docs?a=1#top  ", "https://example.com/docs?a=1#top"),
        ("www.example.co.uk", "https://www.example.co.uk"),
        ("EXAMPLE.COM", "https://EXAMPLE.COM"),
        ("https://example.com", "https://example.com"),
        ("http://a.b/c", "http://a.b/c"),
        ("mailto:me@example.com", "mailto:me@example.com"),
        ("file:///tmp/x", "file:///tmp/x"),
    ];
    for (typed, address) in cases {
        assert_eq!(typed_address(typed).as_deref(), Some(address), "{typed:?}");
    }
}

#[test]
fn a_path_an_anchor_or_a_name_that_ends_as_a_file_does_is_a_path_and_not_a_site() {
    for typed in ["readme.md", "docs/readme.md", "./notes.txt", "../src/main.rs", "#anchor", "/etc/hosts", "~/x.toml", "Cargo.lock", "1.5", "a.b", "localhost:3000", "my site.com"] {
        assert_eq!(typed_address(typed).as_deref(), Some(typed), "{typed:?}");
    }
}

#[test]
fn blank_words_are_no_address() {
    for typed in ["", " ", "   \t  ", "\n"] {
        assert_eq!(typed_address(typed), None, "{typed:?}");
    }
}

#[test]
fn no_words_make_it_panic() {
    for typed in ["...", ".", "a.", ".com", "é.com", "🦀.rs", "a..b", "http://", "-.-", "a-.b-"] {
        let _ = typed_address(typed);
    }
    assert_eq!(typed_address("é.com").as_deref(), Some("é.com"), "a letter that is no ASCII is not a name of a site: it goes as it was typed");
}
