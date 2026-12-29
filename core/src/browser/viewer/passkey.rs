//! A page that asks for a passkey or a security key, which this browser cannot give: it holds none of the person's, and the system's way to one
//! (the sheet that Safari and Chrome show) is not open to a browser that a program drives. The block cannot see the refusal either: the
//! `NotAllowedError` is the page's own, and no event of the browser says it (`Page.javascriptDialogOpening` is for alert, confirm and prompt, and
//! the `WebAuthn` domain speaks only of a virtual authenticator that handled a request). So what is left is to read what the page says: a page that
//! stood at one address for five seconds and speaks of a passkey or a security key beside a way to sign in is offered a way to the person's own
//! browser, where those work (`Header::Passkey`; the card is the window's).

use std::time::{Duration, Instant};

/// How long a page stands at one address before it is read, so that a page that only passes (a redirect on the way to a sign-in page) is not.
pub const DWELL: Duration = Duration::from_secs(5);
/// How much of the page's text is looked at.
pub const READ: usize = 40_000;
/// What the page runs to give its text.
pub const PAGE_TEXT: &str = "document.body ? document.body.innerText.slice(0, 40000) : ''";

/// What a page says of a key that it would take, in lower case: English, and Russian in the cases that a page puts it in. A part of a word is
/// enough (`passkeys`, `security keys`). A bounded list: the card is an offer, so it errs towards silence, and another language is a row here.
const KEYS: [&str; 8] = ["passkey", "security key", "\u{43a}\u{43b}\u{44e}\u{447} \u{434}\u{43e}\u{441}\u{442}\u{443}\u{43f}\u{430}", "\u{43a}\u{43b}\u{44e}\u{447}\u{43e}\u{43c} \u{434}\u{43e}\u{441}\u{442}\u{443}\u{43f}\u{430}", "\u{43a}\u{43b}\u{44e}\u{447}\u{430} \u{434}\u{43e}\u{441}\u{442}\u{443}\u{43f}\u{430}", "\u{43a}\u{43b}\u{44e}\u{447} \u{431}\u{435}\u{437}\u{43e}\u{43f}\u{430}\u{441}\u{43d}\u{43e}\u{441}\u{442}\u{438}", "\u{43a}\u{43b}\u{44e}\u{447}\u{43e}\u{43c} \u{431}\u{435}\u{437}\u{43e}\u{43f}\u{430}\u{441}\u{43d}\u{43e}\u{441}\u{442}\u{438}", "\u{43a}\u{43b}\u{44e}\u{447}\u{430} \u{431}\u{435}\u{437}\u{43e}\u{43f}\u{430}\u{441}\u{43d}\u{43e}\u{441}\u{442}\u{438}"];
/// What says that the page is a place to sign in.
const SIGN_IN: [&str; 8] = ["sign in", "sign-in", "signin", "log in", "log-in", "login", "\u{432}\u{43e}\u{439}\u{442}\u{438}", "\u{432}\u{445}\u{43e}\u{434}"];

/// Whether the text of a page speaks of a key that it would take and offers a way to sign in.
pub fn asks_for_a_key(text: &str) -> bool {
    let lower: String = text.chars().take(READ).collect::<String>().to_lowercase();
    KEYS.iter().any(|word| lower.contains(word)) && SIGN_IN.iter().any(|word| lower.contains(word))
}

/// One address, and since when it has stood, so that a page is read once after it has stood still.
#[derive(Default)]
pub struct Dwell {
    url: String,
    since: Option<Instant>,
    read: bool,
}

impl Dwell {
    /// Whether the page at `url` is to be read now: it is a web page, it has stood at this address for `DWELL`, and it has not been read at it.
    /// Asked again and again, it says yes once for each address that stands long enough.
    pub fn due(&mut self, url: &str, now: Instant) -> bool {
        if url != self.url {
            self.url = url.to_string();
            self.since = Some(now);
            self.read = false;
        }
        if self.read || !(url.starts_with("https://") || url.starts_with("http://")) {
            return false;
        }
        let stood = now.saturating_duration_since(self.since.unwrap_or(now));
        if stood >= DWELL {
            self.read = true;
        }
        self.read
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_that_speaks_of_a_key_beside_a_way_to_sign_in_is_one_that_asks_for_it() {
        for asks in [
            "Sign in with a passkey",
            "Welcome back\nUse your security key to Log in",
            "LOGIN \u{2014} Passkeys are supported",
            "Sign-in options: password, passkey, or a security key",
            "\u{412}\u{43e}\u{439}\u{442}\u{438} \u{441} \u{43a}\u{43b}\u{44e}\u{447}\u{43e}\u{43c} \u{434}\u{43e}\u{441}\u{442}\u{443}\u{43f}\u{430}",
            "Use your security keys, then sign in",
        ] {
            assert!(asks_for_a_key(asks), "{asks:?}");
        }
        for asks_not in [
            "",
            "Sign in",
            "Log in with your password",
            "How passkeys work: an essay",
            "Buy a security key for your keys and your door lock",
            "a pass key and a key to sign in",
            "Cookies and sessions",
        ] {
            assert!(!asks_for_a_key(asks_not), "{asks_not:?}");
        }
    }

    #[test]
    fn only_the_start_of_a_page_is_read_and_a_huge_page_is_no_harder_to_read() {
        let mut text = "x ".repeat(READ);
        text.push_str("sign in with a passkey");
        assert!(!asks_for_a_key(&text), "the end of a very long page is not read");
        let early = format!("Sign in with a passkey {}", "x ".repeat(READ));
        assert!(asks_for_a_key(&early));
    }

    #[test]
    fn a_page_is_read_once_when_it_has_stood_at_one_address_for_five_seconds() {
        let start = Instant::now();
        let mut dwell = Dwell::default();
        let page = "https://example.com/signin";
        assert!(!dwell.due(page, start));
        assert!(!dwell.due(page, start + DWELL - Duration::from_millis(1)), "not yet");
        assert!(dwell.due(page, start + DWELL), "five seconds");
        assert!(!dwell.due(page, start + DWELL + Duration::from_secs(60)), "once for this address");
        // Another address begins again, and a page that is left before it stood long enough is not read.
        let other = "https://example.com/signin?step=2";
        assert!(!dwell.due(other, start + Duration::from_secs(70)));
        assert!(!dwell.due(page, start + Duration::from_secs(72)), "back at the first one: the count begins again");
        assert!(dwell.due(page, start + Duration::from_secs(72) + DWELL));
    }

    #[test]
    fn what_is_not_a_web_page_is_never_read() {
        let start = Instant::now();
        let mut dwell = Dwell::default();
        for address in ["", "about:blank", "file:///etc/passwd", "data:text/html,sign in passkey", "chrome://settings", "javascript:alert(1)"] {
            assert!(!dwell.due(address, start), "{address:?}");
            assert!(!dwell.due(address, start + DWELL * 4), "{address:?}");
        }
    }
}
