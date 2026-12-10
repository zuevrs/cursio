//! The question that a press on a link in the Thread's words asks first (b3266; Cursor's `Open external link?`): a web address of another computer is not opened by a press at once. A card
//! over the Thread says where it leads, whole, and `Open Link` opens it where the setting `Open web links in` says (`open_link`); `Cancel`, Escape and a press beside the card let it go.
//! The card takes the keyboard while it is up (Return is `Open Link`, Escape is `Cancel`) and gives it back to the field when it goes. What the menu of a link does (`Open link`), and what a chip or a
//! card of a tool opens, are the person's own choice of that address, and ask nothing.

use super::*;

/// How wide the card is, at most, in points.
const WIDTH: f32 = 440.0;

/// The question that waits for its answer: the address, and the handle that holds the keyboard while the card is up.
pub(super) struct LinkAsk {
    url: String,
    focus: FocusHandle,
}

/// Whether `url` is a web address (`http` or `https`) of this computer itself: `localhost`, a name under it, an address of the loopback (`127.…`, `::1`) or `0.0.0.0`. A page that
/// a person is making is not a link to another place.
fn is_this_computer(url: &str) -> bool {
    let rest = url.trim().split_once("://").map_or("", |(_, rest)| rest);
    // A browser reads a backslash of a web address as a slash, so the host ends at it as well: in `evil.example\@localhost` the host is `evil.example`, and not what follows the `@`.
    let authority = &rest[..rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len())];
    // What stands before an `@` is a name for the page, and the host is what follows it.
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = match authority.strip_prefix('[') {
        Some(inner) => inner.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    }
    .to_ascii_lowercase();
    host == "localhost" || host.ends_with(".localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback() || ip.is_unspecified())
}

/// Whether `url` is an issue or a pull request of the repository that this project's own GitHub remote is: GitHub has answered for it through the folder's `gh` (`issue_chip::known`), and
/// a link to any other repository is never asked about, so only the project's own work has an answer. That is the person's own page, not another place, and it is not a question when it is pressed.
fn is_own_work(url: &str) -> bool {
    super::issue_chip::ref_of_url(url).is_some_and(|each| super::issue_chip::known(&each).is_some())
}

/// Whether a press on `url` asks first: a web address of another computer, except an issue or a pull request of the project's own remote (`is_own_work`), which is opened where the setting
/// `Open web links in` says, as the chip of the same link does. Everything that is no web address (a `mailto:`, a `file:` link) goes on as it did.
pub(super) fn asks_first(url: &str) -> bool {
    crate::links::allowed(url) && crate::links::apps::is_web(url) && !is_this_computer(url) && !is_own_work(url)
}

/// The address as the card says it: as it was written, with the marks that are not letters (a control, and those that turn the text round it) shown as a replacement mark, so that the card says
/// the address that is opened and not another one.
fn said_whole(url: &str) -> String {
    let turns = |ch: char| matches!(ch, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}');
    url.trim().chars().map(|ch| if ch.is_control() || turns(ch) { '\u{fffd}' } else { ch }).collect()
}

/// What a press on a link of the words of the Thread does, from a place that holds the Thread's view as its `door` (a row of the words, the one of a side): the view asks first or opens it
/// (`ChatView::press_link`). A view that is gone leaves the address to what a click may open (`links::clicked`), as `view_links::follow` does.
pub(super) fn press(door: &WeakEntity<ChatView>, url: &str, window: &mut Window, cx: &mut App) {
    if door.update(cx, |view, cx| view.press_link(url, window, cx)).is_err() {
        crate::links::clicked(url, cx);
    }
}

impl ChatView {
    /// What a press on a link in the words of the Thread does: a web address of another computer asks first (`link_ask_layer`), and the others go where `open_link` takes them.
    pub(super) fn press_link(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The rows of a side are drawn by a view of their own that has no card: the Thread that the side is beside asks.
        if let Some(thread) = self.thread_beside()
            && thread.update(cx, |thread, cx| thread.press_link(url, window, cx)).is_ok()
        {
            return;
        }
        // A destination that is a path of the folder (`[main.rs](src/main.rs#L12)`) shows the file in the window, as a chip does.
        if let Some(said) = super::file_chip::file_of_link(url)
            && self.open_linked_file(&said, cx)
        {
            return;
        }
        if asks_first(url) {
            let focus = cx.focus_handle();
            self.link_ask = Some(LinkAsk { url: url.trim().to_string(), focus: focus.clone() });
            // The keyboard goes to the card when the press that asked is over: the words that were pressed take it for themselves as the press ends.
            cx.defer_in(window, move |_, window, cx| window.focus(&focus, cx));
            cx.notify();
        } else {
            self.open_link(url, cx);
        }
    }

    /// Lets the question go, and says whether there was one. The keyboard goes back to the field where the card had it.
    pub(super) fn close_link_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ask) = self.link_ask.take() else { return false };
        if ask.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        cx.notify();
        true
    }

    /// `Open Link`: the address is opened, and the question goes. Says whether there was a question.
    pub(super) fn confirm_link_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(url) = self.link_ask.as_ref().map(|ask| ask.url.clone()) else { return false };
        self.close_link_ask(window, cx);
        self.open_link(&url, cx);
        true
    }

    /// The card over the Thread while a link waits to be opened: a scrim that holds the pointer and lets the question go where it is pressed, and the card with the address and the two answers.
    pub(super) fn link_ask_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ask = self.link_ask.as_ref()?;
        let theme = self.theme;
        let (cancel, open) = (cx.weak_entity(), cx.weak_entity());
        let words = div().flex().flex_col().gap(px(S2)).child(div().text_size(px(META + 2.0)).text_color(theme.text).child(tr!("Open external link?"))).child(named(
            div().min_w_0().text_size(px(META + 1.0)).text_color(dim(theme)).font_family(self.mono.clone()).child(SharedString::from(said_whole(&ask.url))),
            || "chat-link-ask-address".to_string(),
        ));
        let answers = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(S2))
            .child(named(
                thread_card::action(("link-ask-cancel", 0), "link-ask-cancel", tr!("Cancel"), dim(theme)).on_click(move |_: &ClickEvent, window, cx| {
                    cancel.update(cx, |this, cx| this.close_link_ask(window, cx)).ok();
                }),
                || "chat-link-ask-cancel".to_string(),
            ))
            .child(named(
                thread_card::action(("link-ask-open", 0), "link-ask-open", tr!("Open link"), theme.text).on_click(move |_: &ClickEvent, window, cx| {
                    open.update(cx, |this, cx| this.confirm_link_ask(window, cx)).ok();
                }),
                || "chat-link-ask-open".to_string(),
            ));
        let card = div()
            .w_full()
            .max_w(px(WIDTH))
            .flex()
            .flex_col()
            .gap(px(S4))
            .p(px(S4))
            .elevated(&theme, design::SHEET)
            .track_focus(&ask.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let done = match event.keystroke.key.as_str() {
                    "escape" => this.close_link_ask(window, cx),
                    "enter" => this.confirm_link_ask(window, cx),
                    _ => false,
                };
                if done {
                    cx.stop_propagation();
                }
            }))
            // A press inside the card is not a press on the scrim.
            .on_mouse_down(MouseButton::Left, |_: &gpui_kit::MouseDownEvent, _, cx| cx.stop_propagation())
            .child(words)
            .child(answers);
        Some(
            named(
                div()
                    .id("chat-link-ask")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .p(px(S5))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme.scrim)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| {
                            this.close_link_ask(window, cx);
                        }),
                    )
                    .child(crate::controls::arrive(card, "chat-link-ask-arrive")),
                || "chat-link-ask".to_string(),
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_web_address_of_another_computer_asks_first_and_this_computers_own_and_what_is_no_web_address_do_not() {
        for url in ["https://example.com/a?b=c#d", "http://example.org", "https://docs.rs/gpui", "https://good.example@evil.example/", "https://localhost.evil.example/", "https://127.evil.example/"] {
            assert!(asks_first(url), "{url}");
        }
        for url in [
            "http://localhost:3000/",
            "https://localhost",
            "http://app.localhost:8080/x",
            "http://127.0.0.1:8080/",
            "http://127.1.2.3/",
            "http://[::1]:8000/",
            "http://0.0.0.0:5000",
            "http://user@localhost/",
            "mailto:a@b.c",
            "file:///tmp/a.md",
            "#anchor",
            "docs/page.md",
            "javascript:alert(1)",
            "",
        ] {
            assert!(!asks_first(url), "{url}");
        }
    }

    /// What GitHub answered for is kept by the process, shared by every test: this test names a repository of its own.
    #[test]
    fn an_issue_or_a_pull_request_of_the_projects_own_remote_does_not_ask_and_the_same_of_any_other_repository_does() {
        use super::super::issue_chip::{self, Known, Ref, Standing};
        let own = Ref { owner: "link-ask-own".into(), repo: "widgets".into(), number: 7, pull: true };
        let url = own.address();
        assert!(asks_first(&url), "nothing is known of it yet: it is a page of a stranger");
        issue_chip::remember(&own, Known { pull: true, title: "Fix the loader".into(), standing: Standing::Open });
        assert!(!asks_first(&url), "GitHub answered for it, so it is a pull request of the project's own remote");
        assert!(!asks_first(&format!("{url}/files#diff-1")), "what follows the number is another page of the same pull request");
        assert!(!asks_first(&url.replace("link-ask-own", "LINK-ASK-OWN")), "GitHub does not tell the cases of a name apart, and neither does the answer");
        assert!(asks_first("https://github.com/link-ask-own/other/pull/7"), "another repository of the same owner asks");
        assert!(asks_first("https://github.com/link-ask-own/widgets/pull/8"), "another number of the same repository was not answered for");
        assert!(asks_first("https://github.com/link-ask-own/widgets/commit/7"), "a commit is not an issue or a pull request");
        assert!(asks_first("https://example.com/link-ask-own/widgets/pull/7"), "and only github.com is the remote that is asked");
    }

    #[test]
    fn the_card_says_the_address_whole_and_shows_the_marks_that_turn_the_text_as_a_replacement_mark() {
        assert_eq!(said_whole("  https://example.com/a  "), "https://example.com/a");
        assert_eq!(said_whole("https://example.com/\u{202e}gpj.exe"), "https://example.com/\u{fffd}gpj.exe");
        assert_eq!(said_whole("https://example.com/a\nb"), "https://example.com/a\u{fffd}b");
    }
}
