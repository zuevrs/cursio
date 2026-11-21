//! Where a tab goes and what a page says of its going (rows 12 to 17 of the plan for the Windows page).
//!
//! GOING SOMEWHERE (row 12). The window tells a tab to go to an address, back, forward, to load again or to stop (`Go`), and the page does it with the five calls that the web view has for it (`Browse`: the
//! system's own is the web view of the page, a test's writes what it is asked). An address is gone to only where it is a page of the web (`allowed_page`, the rule that the Mac's page has for the same
//! words): a page is never told to go to a file of the computer, to a script or to a program, whoever asks, and the page stays as it is when it is asked to. The address is the one that is typed, with no space
//! round it.

use super::super::Go;
use super::super::model::allowed_page;
use super::web::its;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use windows::core::{HSTRING, PCWSTR};

/// The five things that a page does to go somewhere. A call that the page refuses comes back as its words.
pub(super) trait Browse {
    fn navigate(&self, url: &str) -> Result<(), String>;
    fn back(&self) -> Result<(), String>;
    fn forward(&self) -> Result<(), String>;
    fn reload(&self) -> Result<(), String>;
    fn stop(&self) -> Result<(), String>;
}

impl Browse for ICoreWebView2 {
    fn navigate(&self, url: &str) -> Result<(), String> {
        let text = HSTRING::from(url);
        // SAFETY: a call on an interface that is alive, from the thread that made it; the text is NUL-ended and outlives the call, which copies it.
        unsafe { self.Navigate(PCWSTR(text.as_ptr())) }.map_err(its("Navigate"))
    }

    fn back(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.GoBack() }.map_err(its("GoBack"))
    }

    fn forward(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.GoForward() }.map_err(its("GoForward"))
    }

    fn reload(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.Reload() }.map_err(its("Reload"))
    }

    fn stop(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.Stop() }.map_err(its("Stop"))
    }
}

/// A tab is told to go: the page does it, or does nothing where the address is not one that a page may go to.
pub(super) fn go(page: &dyn Browse, to: &Go) -> Result<(), String> {
    match to {
        Go::Url(url) if allowed_page(url) => page.navigate(url.trim()),
        Go::Url(_) => Ok(()),
        Go::Back => page.back(),
        Go::Forward => page.forward(),
        Go::Reload => page.reload(),
        Go::Stop => page.stop(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// A page that writes what it is asked, and refuses where it is told to, as a web view that is closing does.
    #[derive(Default)]
    struct Calls {
        log: RefCell<Vec<String>>,
        refuses: Cell<bool>,
    }

    impl Calls {
        fn said(&self, line: String) -> Result<(), String> {
            self.log.borrow_mut().push(line);
            if self.refuses.get() { Err("the web view is closing".to_string()) } else { Ok(()) }
        }

        fn lines(&self) -> Vec<String> {
            self.log.borrow_mut().drain(..).collect()
        }
    }

    impl Browse for Calls {
        fn navigate(&self, url: &str) -> Result<(), String> {
            self.said(format!("navigate {url}"))
        }

        fn back(&self) -> Result<(), String> {
            self.said("back".to_string())
        }

        fn forward(&self) -> Result<(), String> {
            self.said("forward".to_string())
        }

        fn reload(&self) -> Result<(), String> {
            self.said("reload".to_string())
        }

        fn stop(&self) -> Result<(), String> {
            self.said("stop".to_string())
        }
    }

    #[test]
    fn each_word_of_go_is_one_call_of_the_page() {
        let page = Calls::default();
        for (to, call) in [
            (Go::Url("https://example.com/a?b=c#d".to_string()), "navigate https://example.com/a?b=c#d"),
            (Go::Back, "back"),
            (Go::Forward, "forward"),
            (Go::Reload, "reload"),
            (Go::Stop, "stop"),
        ] {
            assert_eq!(go(&page, &to), Ok(()), "{to:?}");
            assert_eq!(page.lines(), [call], "{to:?}");
        }
    }

    #[test]
    fn the_address_that_a_page_goes_to_is_the_one_typed_with_no_space_round_it() {
        let page = Calls::default();
        assert_eq!(go(&page, &Go::Url("  http://example.com/x  ".to_string())), Ok(()));
        assert_eq!(page.lines(), ["navigate http://example.com/x"]);
    }

    #[test]
    fn an_address_that_is_no_page_of_the_web_is_not_gone_to_and_is_no_failure() {
        let page = Calls::default();
        for none in ["", "   ", "about:blank", "file:///C:/Windows/win.ini", "javascript:alert(1)", "data:text/html,<b>x</b>", "https://user@elsewhere.example/", "ftp://example.com/", "edge://settings", "example.com"] {
            assert_eq!(go(&page, &Go::Url(none.to_string())), Ok(()), "{none:?}: the page stays as it is");
        }
        assert!(page.lines().is_empty(), "no call was made for an address that a page may not go to");
    }

    #[test]
    fn a_call_that_the_page_refuses_is_its_words_and_no_other_call_is_made() {
        let page = Calls::default();
        page.refuses.set(true);
        for to in [Go::Url("https://example.com/".to_string()), Go::Back, Go::Forward, Go::Reload, Go::Stop] {
            assert_eq!(go(&page, &to), Err("the web view is closing".to_string()), "{to:?}");
            assert_eq!(page.lines().len(), 1, "{to:?}: one call");
        }
    }
}
