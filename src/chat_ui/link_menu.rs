//! The menu of a link in a Thread (`chat-link-menu`): `Open link` and `Copy link`, where the right button is let go on a link of what an
//! agent wrote (an answer, a thought or a note). A click keeps its meaning: the left and the middle button open the link through
//! `links::clicked`, which opens only what it may. The menu is what the right button is given where the library says a link was
//! let go on (its handler runs before the message's own, which opens its menu where the button is let go too, `said_row`): a word that
//! is no link, and a span of code that holds an address (the library makes no link of it), open the message's menu as they did.
//!
//! `Open link` is there where a click would open the address (`links::click_opens`); an address that Cursio does not hand to the
//! system (`shortcuts://`, a path that is no file, `#anchor`) has `Copy link` only, so the menu never offers what a click would not do.

use super::small_menu::Line;
use super::*;

/// What the words of the Thread hold on to for a right click on a link: the window's view, to ask it for the menu.
pub(super) type Door = WeakEntity<ChatView>;

/// What the right button is given on a link: the menu of it. True when the menu was asked for, and the click is done with; false for
/// every other click (the left and the middle button open the link, as they did).
pub(super) fn asked(door: &Door, url: &SharedString, event: &ClickEvent, window: &mut Window, cx: &mut App) -> bool {
    let ClickEvent::Mouse(click) = event else { return false };
    if click.up.button != gpui_kit::MouseButton::Right {
        return false;
    }
    let (url, at) = (url.to_string(), click.up.position);
    door.update(cx, |this, cx| this.open_link_menu(url, at, window, cx)).is_ok()
}

/// The lines of the menu of an address: `Open link` where a click on it would open it (and it goes where the setting `Open web links in` says, as a click does), and `Copy link` for every one.
fn lines_of(url: &str, door: &Door) -> Vec<Line> {
    let mut lines = Vec::new();
    if url.trim().is_empty() {
        return lines;
    }
    if crate::links::click_opens(url) {
        let (url, door) = (url.to_string(), door.clone());
        lines.push(Line::new(tr!("Open link"), "open", move |_, cx| view_links::follow(&door, &url, cx)));
    }
    let url = url.to_string();
    lines.push(Line::new(tr!("Copy link"), "copy", move |_, cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(url.clone()))));
    lines
}

impl ChatView {
    /// Opens the menu of the link `url` at `at`.
    pub(super) fn open_link_menu(&mut self, url: String, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let door = cx.weak_entity();
        self.open_small_menu("chat-link-menu", at, lines_of(&url, &door), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_that_a_click_opens_has_both_lines_and_one_that_it_does_not_has_the_copy_only() {
        let names = |url: &str| lines_of(url, &Door::new_invalid()).iter().map(|line| line.name).collect::<Vec<_>>();
        assert_eq!(names("https://example.com/a?b=c#d"), ["open", "copy"]);
        assert_eq!(names("mailto:a@b.c"), ["open", "copy"]);
        for refused in ["shortcuts://run-shortcut?name=x", "smb://host/share", "#a-heading", "docs/page.md", "javascript:alert(1)", "file:///no/such/file.command"] {
            assert_eq!(names(refused), ["copy"], "{refused:?} is copied and never offered to the system");
        }
        assert!(names("").is_empty() && names("  ").is_empty(), "a link that says nothing has nothing to offer");
    }
}
