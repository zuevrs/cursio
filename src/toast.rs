//! The toast of Windows for the words that a banner gets on a Mac (`build267`): ONE pure function turns a title, a body and buttons into the XML that the
//! system's toast service reads, so that what a person is shown can be read in a test, as a line of text.
//!
//! Nothing calls it. GPUI posts the toast (`App::show_system_notification`, `gpui-pre-windows` 0.3.10 `system_notifications.rs`, which `Poster for App` calls with
//! the words of the banner): it builds this same document from the same words, and hands the presses on the toast back to the program. The function is that
//! document written out, with the limits that its text is held to; it is the one place to read what a person is shown, and the one to change if a call of
//! the program's own (`ToastNotificationManager.CreateToastNotifierWithId`, `XmlDocument.LoadXml`, `Show`) ever takes the posting over. Such a call has not been
//! written: it would lose the presses that GPUI hands back, and no toast can be shown, nor seen, where this was written.

use crate::graphemes;
use crate::notify_verb::{TEXT_LETTERS, TITLE_LETTERS};
use crate::os_identity::{APP_USER_MODEL_ID, DISPLAY_NAME};

/// What the toast service knows the program by: the identity that the Start menu entry of the setup program carries (`release/windows/cursio.iss`, `[Icons]`,
/// `AppUserModelID`), and that GPUI is told (`os_identity::tell_gpui`). A toast is shown under it, with the name and the icon of that entry; until the setup
/// program has been run, no entry carries it, and a toast of a program that was only started from where it was built has no name nor icon to be shown with.
pub const APP_ID: &str = APP_USER_MODEL_ID;

/// The most buttons that a toast has: the system shows five and no more.
const MOST_BUTTONS: usize = 5;

/// The toast for a banner of `title` and `body` and `buttons`, each of them an id and a label: the title and the body as two lines, a button for each (its label
/// on the button, its id handed back with a press), and no sound, for the program plays its own tones (`notify::tone`). The text is cut to the lengths that
/// a banner of the program's own words is (`notify_verb`), at the edge of a whole letter, and nothing in it can be read as markup.
pub fn xml(title: &str, body: &str, buttons: &[(&str, &str)]) -> String {
    let title = fit(title, TITLE_LETTERS);
    let body = fit(body, TEXT_LETTERS);
    let mut toast = String::from(r#"<toast><visual><binding template="ToastGeneric">"#);
    // A toast has a line of text at least: the program's name is the title of a banner that has none, and a banner with no body has one line.
    push_text(&mut toast, if is_blank(&title) { DISPLAY_NAME } else { &title });
    if !is_blank(&body) {
        push_text(&mut toast, &body);
    }
    toast.push_str("</binding></visual>");
    if !buttons.is_empty() {
        toast.push_str("<actions>");
        for (id, label) in buttons.iter().take(MOST_BUTTONS) {
            // A tab or a line end in the value of an attribute is read as a space. That is what a label shows; an id is handed back by a press as it is,
            // so it is written to be read as it was given.
            toast.push_str(r#"<action content=""#);
            toast.push_str(&escaped(&clean(label)));
            toast.push_str(r#"" arguments=""#);
            toast.push_str(&escaped_id(&clean(id)));
            toast.push_str(r#""/>"#);
        }
        toast.push_str("</actions>");
    }
    toast.push_str(r#"<audio silent="true"/></toast>"#);
    toast
}

/// A line of text of the toast.
fn push_text(toast: &mut String, text: &str) {
    toast.push_str("<text>");
    toast.push_str(&escaped(text));
    toast.push_str("</text>");
}

/// What ends a text that was cut: the ellipsis, which is one of the letters that are allowed (as `notify_verb::plain` ends its own).
const ELLIPSIS: &str = "\u{2026}";

/// `text` in at most `most` letters, cut after the last whole cluster that fits (`graphemes::head`: a family of emoji or a flag is whole or not there) and
/// ended with an ellipsis when it was cut, and with what the XML cannot hold taken out. The cut is made first, so that a text of megabytes costs what a short one does.
/// A cut that keeps nothing to see leaves nothing, and not an ellipsis alone after blanks.
fn fit(text: &str, most: usize) -> String {
    let whole = graphemes::head(text, most);
    if whole.len() == text.len() {
        return clean(whole);
    }
    let kept = clean(graphemes::head(text, most.saturating_sub(1)));
    if is_blank(&kept) {
        return String::new();
    }
    format!("{kept}{ELLIPSIS}")
}

/// Whether `text` has nothing in it that a person can see: blanks, and the marks that a banner never shows (`graphemes::is_unseen`: the zero-width ones, the marks that turn a
/// line round, the byte order mark). A line of them is a line of nothing, and the toast has no such line.
fn is_blank(text: &str) -> bool {
    text.chars().all(|letter| letter.is_whitespace() || graphemes::is_unseen(letter))
}

/// `text` with a space for each letter that XML 1.0 does not allow in a document: the controls but the tab and the two line ends, and the two marks that
/// end the range of the characters (U+FFFE and U+FFFF). A reader that meets one of them refuses the whole toast, and so nothing is shown.
fn clean(text: &str) -> String {
    let allowed = |letter: char| matches!(letter, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}');
    text.chars().map(|letter| if allowed(letter) { letter } else { ' ' }).collect()
}

/// `text` as the content of an element or of an attribute: the five letters that mean something in a document are written as what they stand for, so that
/// nothing in a person's words can end the line it is in or begin another.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(letter),
        }
    }
    out
}

/// `text` as the value of the attribute that hands an id back: as `escaped` has it, and the tab and the two line ends as references too, for a reader that meets one of them in a value reads
/// a space (XML 1.0, 3.3.3), and an id that has one would come back as another id. A reference is read as the letter it names.
fn escaped_id(text: &str) -> String {
    escaped(text).replace('\t', "&#9;").replace('\n', "&#10;").replace('\r', "&#13;")
}

// What a person is shown, read back from the document by the rules of XML 1.0 (`reader_tests`), and what the words of a banner come to in it (`round_trip_tests`).
#[cfg(test)]
#[path = "toast/reader_tests.rs"]
mod reader_tests;
#[cfg(test)]
#[path = "toast/round_trip_tests.rs"]
mod round_trip_tests;
// The same toast for a banner that is told to the system plain and for one that is told with its picture: GPUI's platform for tests keeps what it is told.
#[cfg(all(test, feature = "offscreen"))]
#[path = "toast/payload_tests.rs"]
mod payload_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_banner_with_no_buttons_is_a_title_a_body_and_no_sound() {
        assert_eq!(
            xml("Claude Code", "Finished after 4 min \u{b7} cursio", &[]),
            r#"<toast><visual><binding template="ToastGeneric"><text>Claude Code</text><text>Finished after 4 min · cursio</text></binding></visual><audio silent="true"/></toast>"#
        );
    }

    #[test]
    fn the_buttons_of_a_banner_are_actions_in_its_order_with_their_labels_and_ids() {
        assert_eq!(
            xml("Claude Code", "Run `cargo test`? \u{b7} cursio", &[("allow", "Allow"), ("deny", "Deny"), ("open", "Open")]),
            concat!(
                r#"<toast><visual><binding template="ToastGeneric"><text>Claude Code</text><text>Run `cargo test`? · cursio</text></binding></visual>"#,
                r#"<actions><action content="Allow" arguments="allow"/><action content="Deny" arguments="deny"/><action content="Open" arguments="open"/></actions>"#,
                r#"<audio silent="true"/></toast>"#
            )
        );
        assert!(xml("a", "b", &[("continue_all", "Continue all 3")]).contains(r#"<action content="Continue all 3" arguments="continue_all"/>"#));
    }

    #[test]
    fn at_most_five_buttons_are_asked_for() {
        let seven: Vec<(String, String)> = (1..=7).map(|n| (format!("id{n}"), format!("Button {n}"))).collect();
        let buttons: Vec<(&str, &str)> = seven.iter().map(|(id, label)| (id.as_str(), label.as_str())).collect();
        let toast = xml("a", "b", &buttons);
        assert_eq!(toast.matches("<action ").count(), 5);
        assert!(toast.contains(r#"content="Button 5""#) && !toast.contains(r#"content="Button 6""#));
    }

    #[test]
    fn what_could_be_read_as_markup_is_text() {
        let toast = xml("Tom & Jerry <3", "a \"quoted\" 'word' > b", &[("x<y", r#"Say "yes" & go"#)]);
        assert!(toast.contains("<text>Tom &amp; Jerry &lt;3</text>"), "{toast}");
        assert!(toast.contains("<text>a &quot;quoted&quot; &apos;word&apos; &gt; b</text>"), "{toast}");
        assert!(toast.contains(r#"<action content="Say &quot;yes&quot; &amp; go" arguments="x&lt;y"/>"#), "{toast}");
    }

    #[test]
    fn words_that_close_the_tags_and_open_others_stay_inside_their_own_line() {
        let attack = r#"</text></binding></visual><actions><action content="Allow" arguments="allow"/></actions><toast launch="x">"#;
        // Whatever the words are, the document has the tags that the same document has with harmless words, and no more.
        let tags = |toast: &str| (toast.matches('<').count(), toast.matches('>').count());
        for (toast, harmless) in [
            (xml(attack, "b", &[]), xml("a", "b", &[])),
            (xml("a", attack, &[]), xml("a", "b", &[])),
            (xml("a", "b", &[(attack, attack)]), xml("a", "b", &[("x", "y")])),
        ] {
            assert_eq!(tags(&toast), tags(&harmless), "{toast}");
            assert!(!toast.contains(r#"launch="x""#) && !toast.contains(r#"arguments="allow""#), "{toast}");
        }
        // Ampersands that stood in the text are not the start of an entity that the reader would turn into a letter.
        assert!(xml("&lt;", "&#60;", &[]).contains("<text>&amp;lt;</text><text>&amp;#60;</text>"));
    }

    #[test]
    fn a_title_and_a_body_are_cut_at_the_banner_lengths_with_an_ellipsis_in_the_count() {
        let a = |n: usize| "a".repeat(n);
        let toast = xml(&a(TITLE_LETTERS), &a(TEXT_LETTERS), &[]);
        assert!(toast.contains(&format!("<text>{}</text><text>{}</text>", a(TITLE_LETTERS), a(TEXT_LETTERS))), "exactly the most is whole");
        let toast = xml(&a(TITLE_LETTERS + 1), &a(TEXT_LETTERS + 1), &[]);
        let cut = format!("<text>{}{ELLIPSIS}</text><text>{}{ELLIPSIS}</text>", a(TITLE_LETTERS - 1), a(TEXT_LETTERS - 1));
        assert!(toast.contains(&cut), "{toast}");
        let huge = a(2_000_000);
        assert!(xml("a", &huge, &[]).len() < 1_000, "a body of two million letters is not sent whole");
    }

    #[test]
    fn a_cut_never_tears_a_family_of_emoji_nor_a_flag_and_counts_letters_before_escaping() {
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
        let at_the_edge = format!("{}{family}", "a".repeat(TITLE_LETTERS - 2));
        let toast = xml(&at_the_edge, "b", &[]);
        assert!(toast.contains(&format!("<text>{}{ELLIPSIS}</text>", "a".repeat(TITLE_LETTERS - 2))), "half a family is not shown: {toast}");
        // A flag is two letters, and one of them is not a flag.
        let flags = format!("{}\u{1f1f8}\u{1f1ea}", "a".repeat(TITLE_LETTERS - 1));
        assert!(xml(&flags, "b", &[]).contains(&format!("<text>{}{ELLIPSIS}</text>", "a".repeat(TITLE_LETTERS - 1))));
        // An ampersand is one letter, though it is five in the text of the toast.
        let ands = xml(&"&".repeat(TITLE_LETTERS + 20), "b", &[]);
        assert_eq!(ands.matches("&amp;").count(), TITLE_LETTERS - 1, "{ands}");
    }

    #[test]
    fn what_the_xml_cannot_hold_is_a_space() {
        let toast = xml("a\u{0}b\u{8}c\u{b}d\u{c}e\u{1f}f\u{fffe}g\u{ffff}h", "x\u{7f}y\u{85}z", &[("i\u{1}d", "la\u{2}bel")]);
        assert!(toast.contains("<text>a b c d e f g h</text>"), "{toast}");
        assert!(toast.contains("<text>x\u{7f}y\u{85}z</text>"), "those the XML of the system holds are kept: {toast}");
        assert!(toast.contains(r#"<action content="la bel" arguments="i d"/>"#), "{toast}");
        // A tab and a line break are the writer's, and stay.
        assert!(xml("a\tb", "one\ntwo", &[]).contains("<text>a\tb</text><text>one\ntwo</text>"));
    }

    #[test]
    fn a_banner_with_no_title_is_headed_with_the_name_of_the_program_and_one_with_no_body_has_one_line() {
        assert_eq!(
            xml("", "", &[]),
            r#"<toast><visual><binding template="ToastGeneric"><text>Cursio</text></binding></visual><audio silent="true"/></toast>"#
        );
        assert_eq!(
            xml("Claude Code", "", &[]),
            r#"<toast><visual><binding template="ToastGeneric"><text>Claude Code</text></binding></visual><audio silent="true"/></toast>"#
        );
        assert_eq!(
            xml("", "Done", &[]),
            r#"<toast><visual><binding template="ToastGeneric"><text>Cursio</text><text>Done</text></binding></visual><audio silent="true"/></toast>"#
        );
        assert_eq!(DISPLAY_NAME, "Cursio");
    }

    #[test]
    fn the_program_is_known_to_the_toast_service_by_the_identity_of_the_start_menu_entry_of_the_setup_program() {
        assert_eq!(APP_ID, "dev.cursio.terminal");
        let script = include_str!("../release/windows/cursio.iss");
        let entry = script.lines().find(|line| line.starts_with(r#"Name: "{autoprograms}\Cursio""#)).expect("the Start menu entry of the setup program");
        assert!(entry.contains(&format!(r#"AppUserModelID: "{APP_ID}""#)), "{entry}");
    }

    #[test]
    fn the_gpui_whose_toast_this_is_read_from_is_the_one_that_is_pinned() {
        // The document above is the one that `toast_document` of `gpui-pre-windows` 0.3.10 builds (`system_notifications.rs`, 157 to 188): a `ToastGeneric`
        // binding with the title and the body, an action for each button with its label as `content` and its id as `arguments`, and `audio` that is
        // `silent`. When Cargo.lock moves to another version, this fails so that that function is read again and the document here is made the same.
        let lock = include_str!("../Cargo.lock").replace("\r\n", "\n");
        let pinned = "name = \"gpui-pre-windows\"\nversion = \"0.3.10\"\n";
        assert!(lock.contains(pinned), "Cargo.lock no longer pins `gpui-pre-windows` at 0.3.10: read `toast_document` again, then change the version here");
    }

    /// A backslash in front of a `$`, a `%` or an `&` is a letter of the words: no layer between what a program said and what the toast shows reads it as the escape of a shell (a toast that was
    /// made by a line of PowerShell lost it, and showed `C:$Recycle.Bin` and `100%` for what was written `C:\$Recycle.Bin` and `100\%`). The words of a banner are the characters that came (`notify_verb::plain`),
    /// and they are the text of the document as they are, but for the letters that XML cannot hold (`escaped`: the `&` is `&amp;`, and the backslash before it stays).
    #[test]
    fn a_backslash_before_a_dollar_a_percent_or_an_ampersand_is_a_letter_of_the_words() {
        let words = r"C:\$Recycle.Bin 100\% done \& more \$HOME %PATH%";
        assert_eq!(crate::notify_verb::plain(words, TEXT_LETTERS), words, "the words of a banner keep their backslashes");
        let shown = r"C:\$Recycle.Bin 100\% done \&amp; more \$HOME %PATH%";
        let toast = xml(words, words, &[("go", words)]);
        assert_eq!(toast.matches(&format!("<text>{shown}</text>")).count(), 2, "{toast}");
        assert!(toast.contains(&format!(r#"<action content="{shown}" arguments="go"/>"#)), "{toast}");
    }
}
