//! An element that was picked on a page in the browser (its Inspect button), as the field of a Thread takes it: one chip named by what was
//! picked (`textarea#text - ya.ru`) over the words that the agent gets in full, and, where the browser cut the element's picture out of
//! the page, a chip of that picture. Twelve lines of attributes in the field hid what the person was writing; a chip is a card, like the
//! ones of an attached file and of an `@` mention, and the words are the file that goes along.
//!
//! What is decided (how the chip is called, what it says when it is rested on, what the words say of the picture) is a plain function
//! with a test; the window's side is `ChatView::add_element` (`view_draft.rs`).

use super::context::{Kind, Snapshot};
use std::path::PathBuf;

/// The most characters of an element's name on its chip: `div.hero-title` is 14, a class that is a sentence is cut.
const MOST_NAME: usize = 28;
/// The most characters of the page's host after it.
const MOST_HOST: usize = 24;
/// How many lines of the words the chip shows when it is rested on, and how wide each of them may be.
const TIP_LINES: usize = 8;
const TIP_WIDTH: usize = 100;
/// What the line that tells of the element's picture begins with: it is where the words that the person picked end.
const PICTURE_WORDS: &str = "Element screenshot (";

/// The picture of an element that the browser cut out of its page: the file it was kept in and its size in pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementShot {
    pub path: PathBuf,
    pub size: (u32, u32),
}

/// What the browser tells of an element that was picked: the words that describe it (the agent gets all of them), the parts that name
/// it as the host of the page told them (what the element is called in short, the address of the page) so that its chip is not named by
/// reading them back out of the words, and its picture where one was cut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickedElement {
    pub words: String,
    pub name: String,
    pub url: String,
    pub picture: Option<ElementShot>,
}

impl PickedElement {
    /// The words as they go where there is no chip: to a Terminal agent, to the clipboard, into the box that edits an earlier message and
    /// to a Thread on another computer. All of them, and the picture as the place of its file, as they always were.
    pub fn text(&self) -> String {
        self.words_with(None)
    }

    /// What goes along under the chip: the words, all of them, and the line of the picture. A picture that goes as a chip of its own is
    /// told by the name of its file (`attached_as`), so that the agent can tell it from the file of the words; one that does not is told
    /// by where it is.
    pub fn snapshot(&self, attached_as: Option<&str>) -> Snapshot {
        let mut text = self.words_with(attached_as);
        text.push('\n');
        Snapshot { kind: Kind::Element, label: label(&self.name, &self.url), text }
    }

    fn words_with(&self, attached_as: Option<&str>) -> String {
        let Some(shot) = &self.picture else { return self.words.clone() };
        let (width, height) = shot.size;
        match attached_as {
            Some(name) => format!("{}\n{PICTURE_WORDS}{width} x {height} px): {name} (attached)", self.words),
            None => format!("{}\n{PICTURE_WORDS}{width} x {height} px): {}", self.words, shot.path.display()),
        }
    }
}

/// A text of at most `most` characters: longer is cut, with an ellipsis for the last of them. It is cut between whole clusters, never in
/// the middle of one (an id may be in any script, and a name may have an emoji with joiners or a letter with its accents).
fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let mut kept = crate::graphemes::head(text, most.saturating_sub(1)).to_string();
    kept.push('\u{2026}');
    kept
}

/// The host that a page's address names, for the chip: what stands between `://` and the next `/`, `?` or `#`, with its port, and not the
/// sign-in that may stand before it (a name and a word are not for a chip). None where the address has no host: `about:blank`, a `data:`
/// page, a file on the disk, a thing that is no address at all.
pub fn host_of_page(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    if scheme.is_empty() || !scheme.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.')) {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    (!host.is_empty() && !host.chars().any(|ch| ch.is_whitespace() || ch.is_control())).then(|| host.to_string())
}

/// What the chip of a picked element is called: what the element is called in short (`textarea#text`, `button.save`, `div.hero-title`:
/// its tag, with its id or else its first class), cut to 28 characters, and the host of its page after it when the page has one:
/// `textarea#text - ya.ru`. An element the host of the page did not name (an older host) is called `element`.
pub fn label(name: &str, url: &str) -> String {
    let name = name.trim();
    let name = if name.is_empty() { "element".to_string() } else { cut(name, MOST_NAME) };
    match host_of_page(url) {
        Some(host) => format!("{name} - {}", cut(&host, MOST_HOST)),
        None => name,
    }
}

/// What the chip says when it is rested on instead of where its file is kept: the first lines of the words (the page, the element, its
/// selector, its box, its styles), each cut, up to eight of them. Not the element's HTML nor the line of its picture: they are for the
/// agent, and the person picked the element, which these lines name. None where the words say nothing.
pub fn tip(words: &str) -> Option<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in words.lines().map(str::trim_end).filter(|line| !line.is_empty()) {
        if line == "HTML:" || line.starts_with(PICTURE_WORDS) {
            break;
        }
        if lines.len() == TIP_LINES {
            lines.push("\u{2026}".to_string());
            break;
        }
        lines.push(cut(line, TIP_WIDTH));
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::super::context::kind_of_file;
    use super::*;
    use std::path::Path;

    const WORDS: &str = "Inspected element at (957, 421) on https://ya.ru/:\nElement: <textarea id=\"text\" class=\"input\">\nSelector: html > body > textarea#text\nBounds: (24, 96) 120x36px\nStyles: display: block; color: rgb(0, 0, 0)\nHTML:\n<textarea id=\"text\" class=\"input\"></textarea>";

    fn picked(picture: Option<ElementShot>) -> PickedElement {
        PickedElement { words: WORDS.into(), name: "textarea#text".into(), url: "https://ya.ru/".into(), picture }
    }

    #[test]
    fn an_element_is_called_by_its_tag_with_its_id_or_first_class_and_by_the_host_of_its_page() {
        assert_eq!(label("textarea#text", "https://ya.ru/"), "textarea#text - ya.ru");
        assert_eq!(label("button.save", "https://example.com/app?x=1#top"), "button.save - example.com");
        assert_eq!(label("div.hero-title", "http://localhost:3000/"), "div.hero-title - localhost:3000");
        // Neither an id nor a class: the tag.
        assert_eq!(label("div", "https://ya.ru/"), "div - ya.ru");
        // The host of the page was not told, or the page has none.
        for none in ["", "about:blank", "file:///Users/me/index.html", "data:text/html,<p>x</p>", "not an address"] {
            assert_eq!(label("button.save", none), "button.save", "{none:?}");
        }
        // An older host told no name: the chip is not left with none.
        assert_eq!(label("", "https://ya.ru/"), "element - ya.ru");
        assert_eq!(label("  ", ""), "element");
    }

    #[test]
    fn a_long_name_is_cut_to_28_characters_between_characters_and_in_any_script() {
        let long = format!("div.{}", "a-very-long-class-name-".repeat(5));
        let called = label(&long, "https://ya.ru/");
        assert_eq!(called.chars().filter(|ch| *ch != '\u{2026}').count(), 28 - 1 + " - ya.ru".chars().count());
        assert!(called.starts_with("div.a-very-long-class-name-") && called.ends_with("\u{2026} - ya.ru"), "{called}");
        let name_part = called.split(" - ").next().unwrap();
        assert_eq!(name_part.chars().count(), 28, "{name_part}");
        // A name of exactly 28 is whole.
        let whole = "x".repeat(28);
        assert_eq!(label(&whole, ""), whole);
        assert_eq!(label(&"x".repeat(29), ""), format!("{}\u{2026}", "x".repeat(27)));
        // Cyrillic, where a character is two bytes: the cut is not in the middle of one, and the id is whole when it fits.
        assert_eq!(label("div#заголовок", "https://яндекс.рф/"), "div#заголовок - яндекс.рф");
        let cyrillic = label(&format!("div#{}", "очень-длинный-идентификатор-".repeat(3)), "");
        assert_eq!(cyrillic.chars().count(), 28, "{cyrillic}");
        assert!(cyrillic.ends_with('\u{2026}') && cyrillic.starts_with("div#очень-длинный"), "{cyrillic}");
    }

    #[test]
    fn the_host_is_what_the_address_names_with_its_port_and_not_the_sign_in_before_it() {
        assert_eq!(host_of_page("https://ya.ru/"), Some("ya.ru".into()));
        assert_eq!(host_of_page("http://127.0.0.1:5173/index.html"), Some("127.0.0.1:5173".into()));
        assert_eq!(host_of_page("https://docs.rs?q=1"), Some("docs.rs".into()));
        assert_eq!(host_of_page("http://[::1]:8080/"), Some("[::1]:8080".into()));
        assert_eq!(host_of_page("https://me:secret@example.com/private"), Some("example.com".into()), "a sign-in is not shown");
        assert_eq!(host_of_page("  https://ya.ru/  "), Some("ya.ru".into()));
        for none in ["", "ya.ru", "about:blank", "file:///etc/hosts", "://ya.ru", "ht tp://ya.ru", "https://", "https://a b/"] {
            assert_eq!(host_of_page(none), None, "{none:?}");
        }
        // A long host is cut on the chip.
        let long = "a-host-name-that-is-much-too-long.example.com";
        assert_eq!(label("div", &format!("https://{long}/")), format!("div - {}\u{2026}", long.chars().take(MOST_HOST - 1).collect::<String>()));
    }

    #[test]
    fn a_file_that_was_kept_for_an_element_is_known_again_by_its_name_and_a_picture_is_not_an_element() {
        let dir = Path::new("/tmp/cursio-context");
        assert_eq!(kind_of_file("/tmp/cursio-context/element-3fa2b1c4d5e6.md", dir), Some(Kind::Element));
        assert_eq!(kind_of_file("/tmp/cursio-context/shot-3fa2b1c4d5e6.png", dir), None);
        assert_eq!(kind_of_file("/tmp/other/element-3fa2.md", dir), None);
        assert_eq!(Kind::Element.word(), "element");
        assert_eq!((Kind::Element.title(), Kind::Element.extension()), ("Element", "md"));
        assert_eq!(Kind::Element.icon(), crate::assets::SCAN, "the glyph of the Inspect button");
        assert!(Kind::ALL.contains(&Kind::Element));
        // Every kind is told by its own word, so that no file is taken for the kind of another.
        for kind in Kind::ALL {
            let path = format!("/tmp/cursio-context/{}-3fa2.{}", kind.word(), kind.extension());
            assert_eq!(kind_of_file(&path, dir), Some(kind), "{path}");
        }
    }

    #[test]
    fn the_tip_is_the_first_lines_of_the_words_and_not_the_html_nor_the_picture() {
        let shown = tip(WORDS).expect("a tip");
        let lines: Vec<&str> = shown.lines().collect();
        assert_eq!(lines.len(), 5, "{shown}");
        assert_eq!(lines[0], "Inspected element at (957, 421) on https://ya.ru/:");
        assert_eq!(lines[1], "Element: <textarea id=\"text\" class=\"input\">");
        assert_eq!(lines[2], "Selector: html > body > textarea#text");
        assert_eq!(lines[3], "Bounds: (24, 96) 120x36px");
        assert!(lines[4].starts_with("Styles: "), "{shown}");
        assert!(!shown.contains("HTML") && !shown.contains("<textarea id=\"text\" class=\"input\"></textarea>"), "{shown}");
        // The picture's line ends the words that were picked.
        let with_picture = "Inspected element at (1, 2):\nElement: <b>\nElement screenshot (10 x 10 px): /tmp/a.png";
        assert_eq!(tip(with_picture).as_deref(), Some("Inspected element at (1, 2):\nElement: <b>"));
        // A long line is cut, and so many lines are: eight, and a mark that there are more.
        let wide = format!("Styles: {}", "x".repeat(300));
        let cut_tip = tip(&wide).unwrap();
        assert_eq!(cut_tip.chars().count(), TIP_WIDTH);
        assert!(cut_tip.ends_with('\u{2026}'));
        let many = (1..=20).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");
        let many_tip = tip(&many).unwrap();
        assert_eq!(many_tip.lines().count(), TIP_LINES + 1);
        assert!(many_tip.starts_with("line 1\n") && many_tip.ends_with("line 8\n\u{2026}"), "{many_tip}");
        // Words that say nothing say nothing.
        assert_eq!(tip(""), None);
        assert_eq!(tip("\n  \n"), None);
        assert_eq!(tip("HTML:\n<div>"), None);
    }

    #[test]
    fn the_words_go_whole_and_the_picture_is_told_by_the_name_of_its_file_or_by_where_it_is() {
        let shot = ElementShot { path: PathBuf::from("/tmp/cursio-browser-501/shot-1.png"), size: (120, 36) };
        let with = picked(Some(shot));
        // Where there is no chip: as they always were, with the place of the file.
        assert_eq!(with.text(), format!("{WORDS}\nElement screenshot (120 x 36 px): /tmp/cursio-browser-501/shot-1.png"));
        assert_eq!(picked(None).text(), WORDS);
        // Under the chip, the picture goes as a chip of its own and the words call it by the name of its file.
        let chip = with.snapshot(Some("shot-3fa2b1c4d5e6.png"));
        assert_eq!((chip.kind, chip.label.as_str()), (Kind::Element, "textarea#text - ya.ru"));
        assert_eq!(chip.text, format!("{WORDS}\nElement screenshot (120 x 36 px): shot-3fa2b1c4d5e6.png (attached)\n"));
        // A picture that does not go as a chip is where it is, as in the text.
        assert_eq!(with.snapshot(None).text, format!("{}\n", with.text()));
        // No picture: the words are the file, to the last line.
        assert_eq!(picked(None).snapshot(None).text, format!("{WORDS}\n"));
        assert_eq!(picked(None).snapshot(Some("never.png")).text, format!("{WORDS}\n"), "no picture, no line about one");
    }

    #[test]
    fn what_the_words_say_when_rested_on_is_in_the_kind_and_the_others_say_where_their_file_is() {
        assert_eq!(Kind::Element.tip(WORDS), tip(WORDS));
        for kind in [Kind::Diff, Kind::Terminal, Kind::Folder, Kind::Url, Kind::Symbol] {
            assert_eq!(kind.tip(WORDS), None, "{kind:?}");
        }
    }
}
