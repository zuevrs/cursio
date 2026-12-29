//! The `file:` addresses that Finder and the Dock hand to the app, as `open_door::path_of_url` reads them (build84, c4).

use super::*;

#[test]
fn a_file_address_is_read_as_finder_and_the_dock_give_it() {
    for (url, path) in [
        ("file:///Users/me/My%20App/", "/Users/me/My App"),
        ("file:///Users/me/work", "/Users/me/work"),
        ("file://localhost/tmp/x/", "/tmp/x"),
        ("file:///", "/"),
        ("  file:///tmp/a%0Ab  ", "/tmp/a\nb"),
        ("file:///tmp/caf%C3%A9", "/tmp/caf\u{e9}"),
        ("file:///tmp/100%25", "/tmp/100%"),
    ] {
        assert_eq!(path_of_url(url), Some(PathBuf::from(path)), "{url}");
    }
    for url in [
        "",
        "http://example.com/a",
        "https://x/y",
        "file:relative",
        "file://other.example/tmp",
        "file://localhostile/x",
        "file:///tmp/%zz",
        "file:///tmp/a%00b",
        "/tmp/plain",
        "tmp",
    ] {
        assert_eq!(path_of_url(url), None, "{url}");
    }
}
