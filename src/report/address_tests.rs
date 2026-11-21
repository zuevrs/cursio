//! The password in the address of a place is taken out whatever marks it is made of. An address allows `)` and `'` in its user part, so neither ends the address while an `@` is
//! still to come in the same word, and where one does end it, the address that follows it is read as it was.

use super::*;

#[test]
fn a_password_with_a_closing_bracket_or_a_quote_in_it_is_taken_out_whole() {
    for (text, left) in [
        ("https://me:pa)ss@devbox/work", format!("https://me:{GONE}@devbox/work")),
        ("ssh://me:p'ass@devbox", format!("ssh://me:{GONE}@devbox")),
        ("fatal: unable to access 'https://me:(hunter2)@devbox/work.git/': timed out", format!("fatal: unable to access 'https://me:{GONE}@devbox/work.git/': timed out")),
        ("(https://me:pa)ss@devbox)", format!("(https://me:{GONE}@devbox)")),
        ("(https://a.com)https://me:pa)ss@b.com", format!("(https://a.com)https://me:{GONE}@b.com")),
    ] {
        assert_eq!(redact(text), left, "{text}");
    }
}

#[test]
fn an_address_in_brackets_or_quotes_is_read_as_it_was_and_so_is_the_one_after_it() {
    for text in [
        "(see https://example.com/docs)",
        "(https://example.com)",
        "(https://a.com)(https://b.com/x)",
        "(https://a.com)https://b.com",
        "'https://a.com'",
        "git@github.com:me/a.git (https://github.com)",
    ] {
        assert_eq!(redact(text), text, "{text}");
    }
    assert_eq!(redact("(https://a.com)(https://me:pw@b.com/x)"), format!("(https://a.com)(https://me:{GONE}@b.com/x)"));
    assert_eq!(redact("(https://me:pw@a.com)https://you:pw2@b.com"), format!("(https://me:{GONE}@a.com)https://you:{GONE}@b.com"));
}
