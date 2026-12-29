//! A secret that stands right after the end of an escape is taken out as one that stands after a space. The `n` of a `\n` in a JSON text, the `20` of a `%20` in an address and the `0m` that ends a
//! colour stick to the word after them, and must not hide it from the shapes of keys or the names of secrets.

use super::*;

const KEY: &str = "ghp_0123456789abcdefghijklmnopqrstuvwxyz";

#[test]
fn a_key_after_an_escape_is_taken_out_as_it_is_after_a_space() {
    for escape in ["\\n", "\\t", "\\r\\n", "\\b", "\\f", "%20", "%0A", "\u{1b}[0m", "\u{1b}[1;32m"] {
        let text = format!("line one{escape}{KEY}{escape}end");
        assert_eq!(redact(&text), format!("line one{escape}{GONE}{escape}end"), "{escape:?}");
    }
    let text = "path\\nsk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789ABCD";
    assert_eq!(redact(text), format!("path\\n{GONE}"));
}

#[test]
fn a_bearer_token_that_begins_a_line_of_a_json_text_is_taken_out() {
    for escape in ["\\n", "\\t", "\\r"] {
        assert_eq!(redact(&format!("out{escape}Bearer abcdef0123456789")), format!("out{escape}Bearer {GONE}"), "{escape:?}");
    }
    assert_eq!(redact("the\\nbearer of news"), "the\\nbearer of news");
}

#[test]
fn a_name_of_a_secret_after_an_escape_is_known_as_it_is_after_a_space() {
    for (text, left) in [
        ("{\"out\":\"x\\nAPI_KEY=hunter2xyz\"}", format!("{{\"out\":\"x\\nAPI_KEY={GONE}\"}}")),
        ("{\"out\":\"x\\nAUTH=abc123\"}", format!("{{\"out\":\"x\\nAUTH={GONE}\"}}")),
        ("{\"out\":\"x\\tCOOKIE: sid=1\"}", format!("{{\"out\":\"x\\tCOOKIE: {GONE}\"}}")),
        ("a%26auth=abc123 b", format!("a%26auth={GONE} b")),
        ("\u{1b}[0mapi_key=\"Hunter2abc\"", format!("\u{1b}[0mapi_key=\"{GONE}\"")),
    ] {
        assert_eq!(redact(text), left, "{text}");
    }
}

#[test]
fn a_word_that_only_begins_like_the_end_of_an_escape_is_read_as_it_was() {
    for text in ["C:\\new\\temp\\file.txt", "a\\nb", "C:\\tools\\build\\run.exe", "50%off", "100%25 sure", "x[1]=2", "see [0m", "a;5m"] {
        assert_eq!(redact(text), text, "{text}");
    }
    assert_eq!(redact("C:\\token=abc123"), format!("C:\\token={GONE}"));
    assert_eq!(redact("a\\nb=1"), "a\\nb=1");
}
