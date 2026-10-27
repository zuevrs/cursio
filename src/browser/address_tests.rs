//! What a person types in the address field (and what an agent gives `cursio browser open`) and the address it comes to: a page on this
//! computer or on its own network is spoken to with `http`, for nothing there has a certificate, and every other name with `https`.
//! One table, so that a failure names every row that is wrong at once.

use super::*;

/// `(typed, what it comes to)`. A row that was wrong before `address` told a place of the network from the internet says so.
const TABLE: &[(&str, &str)] = &[
    // What a person types most, and what never was wrong.
    ("example.com", "https://example.com"),
    ("example.com/path", "https://example.com/path"),
    ("example.com:3000", "https://example.com:3000"),
    ("example.com:3000/a?b=c#d", "https://example.com:3000/a?b=c#d"),
    ("cursio", "https://cursio"),
    ("intranet/wiki", "https://intranet/wiki"),
    ("8.8.8.8", "https://8.8.8.8"),
    ("8.8.8.8:8080", "https://8.8.8.8:8080"),
    ("[2001:db8::1]:8080", "https://[2001:db8::1]:8080"),
    ("https://x", "https://x"),
    ("http://x", "http://x"),
    ("HTTP://X/Y", "HTTP://X/Y"),
    ("about:blank", "about:blank"),
    // The computer itself: it always got `http`, in the three spellings that it knew.
    ("localhost", "http://localhost"),
    ("localhost:3000", "http://localhost:3000"),
    ("localhost:3000/a?b=c#d", "http://localhost:3000/a?b=c#d"),
    ("127.0.0.1", "http://127.0.0.1"),
    ("127.0.0.1:9000", "http://127.0.0.1:9000"),
    ("[::1]:3000", "http://[::1]:3000"),
    ("[::1]", "http://[::1]"),
    // Wrong: a name that says it is the computer's own, or one that a network gives out for itself (RED before the mend).
    ("app.localhost:3000", "http://app.localhost:3000"),
    ("app.localhost", "http://app.localhost"),
    ("LOCALHOST:3000", "http://LOCALHOST:3000"),
    ("my-mac.local:5173", "http://my-mac.local:5173"),
    ("my-mac.local", "http://my-mac.local"),
    ("My-Mac.Local/x", "http://My-Mac.Local/x"),
    // Wrong: an address of the private ranges, with a port and without (RED before the mend).
    ("192.168.1.20:8080", "http://192.168.1.20:8080"),
    ("192.168.1.20", "http://192.168.1.20"),
    ("10.0.0.5", "http://10.0.0.5"),
    ("10.255.255.255:81", "http://10.255.255.255:81"),
    ("172.16.0.1", "http://172.16.0.1"),
    ("172.31.255.254:80", "http://172.31.255.254:80"),
    ("169.254.169.254", "http://169.254.169.254"),
    // The edges of those ranges are as they are: what is next to them is the internet's.
    ("172.15.255.255", "https://172.15.255.255"),
    ("172.32.0.1", "https://172.32.0.1"),
    ("192.169.0.1", "https://192.169.0.1"),
    ("11.0.0.1", "https://11.0.0.1"),
    ("169.253.0.1", "https://169.253.0.1"),
    // Wrong: a machine of the network by the one word of its name, which only has a port to say it is not the internet's (RED before the mend).
    ("nas:8080", "http://nas:8080"),
    ("devbox:5173/index.html", "http://devbox:5173/index.html"),
    // Wrong: a name that only BEGINS like the computer's (`localhost`, `127.`) was sent to `http` by its first letters (RED before the mend);
    // and a name that only ends in the letters of a network's, without the dot before them, was never one.
    ("localhost.example.com", "https://localhost.example.com"),
    ("localhostage.com", "https://localhostage.com"),
    ("127.example.org", "https://127.example.org"),
    ("mylocal.com", "https://mylocal.com"),
    ("notlocal", "https://notlocal"),
    ("a.mylocalhost", "https://a.mylocalhost"),
];

#[test]
fn a_page_of_this_computer_or_of_its_network_is_http_and_every_other_name_is_https() {
    let wrong: Vec<String> = TABLE
        .iter()
        .filter_map(|&(typed, wanted)| match address(typed) {
            Ok(got) if got == wanted => None,
            got => Some(format!("{typed:?} came to {got:?}, wanted {wanted:?}")),
        })
        .collect();
    assert!(wrong.is_empty(), "{} of {} rows are wrong:\n{}", wrong.len(), TABLE.len(), wrong.join("\n"));
}

#[test]
fn what_is_not_an_address_is_still_none_whatever_the_network_is() {
    // A word is not searched for and a phrase is refused, as before; no address of the network turns one into a page.
    assert!(address("how to cook rice").is_err());
    assert!(address("192.168.1.20 8080").is_err());
    assert!(address("").is_err());
    assert!(address("   ").is_err());
    assert!(address("javascript:alert(1)").is_err());
    assert!(address("chrome://settings").is_err());
    // A scheme that is not a page is refused, whatever the word after it is.
    assert!(address("mailto:me@my-mac.local").is_err());
}

#[test]
fn the_address_field_and_the_command_come_to_the_same_page() {
    use super::stream::typed_address;
    for typed in ["app.localhost:3000", "my-mac.local:5173", "192.168.1.20:8080", "10.0.0.5", "nas:8080", "example.com", "localhost:3000"] {
        assert_eq!(typed_address(typed), address(typed), "{typed}");
    }
    // MENDED (b280, `browser_search`): the field used to say the more of what it refuses (`is_err`), and now it searches what is no address; the
    // command still refuses it (`what_is_not_an_address_is_still_none_whatever_the_network_is`), so the two come to the same page only where
    // there is a page. `field_search_tests` has the whole table.
    assert!(typed_address("how to cook rice").is_ok_and(|url| url.starts_with("https://duckduckgo.com/?q=")));
    assert!(address("how to cook rice").is_err());
}
