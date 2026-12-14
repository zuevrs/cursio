//! The words of the card that asks before a paste that would run (`build134_rex_small_words`, row 9 of Rex's 40 small things): the card says in one
//! sentence what is wrong, and the button that goes on says that it goes on despite it. The sentence is pinned against the rule that shows the
//! card, since a line that says "bracketed paste is off" where it is on, or "each line" for one line, would be false.

use super::*;

#[test]
fn the_card_names_the_danger_in_one_sentence_and_the_button_goes_on_despite_it() {
    assert!(PASTE_DANGER.starts_with("Bracketed paste is off") && PASTE_DANGER.contains("each line will run"), "{PASTE_DANGER}");
    assert_eq!(PASTE_DANGER.matches('.').count(), 1, "one sentence: {PASTE_DANGER}");
    assert!(!PASTE_DANGER.contains('!') && !PASTE_ANYWAY.contains('!'));
    assert_eq!(PASTE_ANYWAY, "Paste anyway");
    // The sentence is true whenever the card is shown: it asks only with bracketed paste off, the switch on and two lines or more.
    assert_eq!(needs_paste_confirm("echo one\necho two\n", false, true), Some(2));
    assert_eq!(needs_paste_confirm("echo one\necho two\n", true, true), None, "with bracketed paste on the sentence would be false");
    assert_eq!(needs_paste_confirm("echo one\n", false, true), None, "one line has no `each line` to run before a look");
    assert_eq!(needs_paste_confirm("echo one\necho two\n", false, false), None, "and the person's switch off asks nothing");
    // Nothing, 5,000 characters, emoji and a trailing space on one line never make the card: it is for lines.
    let huge = "x".repeat(5_000);
    for text in ["", " ", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} ", huge.as_str()] {
        assert_eq!(needs_paste_confirm(text, false, true), None, "{:?}", text.chars().take(8).collect::<String>());
    }
}

#[test]
fn the_card_writes_what_a_person_cannot_see_by_its_code_and_says_so_in_one_sentence() {
    // An escape and a mark that makes the rest of a line run backwards are what the card is told of, not what it draws.
    assert_eq!(paste_card_words("echo \x1b[31mred\nsecond\u{202e}line\n", 2).to_string(), "echo <U+001B>[31mred\nsecond<U+202E>line");
    // A line is cut at seventy-two characters first and written after, so that the cut is never made in the middle of a code.
    let long = format!("{}\x1bbbbbb\nc", "a".repeat(70));
    assert_eq!(paste_card_words(&long, 2).to_string(), format!("{}<U+001B>b\u{2026}\nc", "a".repeat(70)));
    assert_eq!(paste_card_words("тест\nписьмо שלום\n", 2).to_string(), "тест\nписьмо שלום");
    assert_eq!(PASTE_HIDDEN.matches('.').count(), 1, "one sentence: {PASTE_HIDDEN}");
    assert!(!PASTE_HIDDEN.contains('!'));
}

#[test]
fn a_line_is_written_by_code_only_where_it_holds_a_character_that_is_hidden() {
    assert_eq!(by_code("a\x1bb"), "a<U+001B>b");
    assert_eq!(by_code("\x03\x04\x1a"), "<U+0003><U+0004><U+001A>");
    assert_eq!(by_code("x\x7fy\0"), "x<U+007F>y<U+0000>");
    // The mark that makes the rest of a line run backwards, and the others that turn the direction.
    assert_eq!(by_code("ls\u{202e}gnp.txt"), "ls<U+202E>gnp.txt");
    assert_eq!(by_code("a\u{200f}b\u{200e}c\u{2067}d\u{2069}e\u{61c}f\u{202a}g\u{202c}"), "a<U+200F>b<U+200E>c<U+2067>d<U+2069>e<U+061C>f<U+202A>g<U+202C>");
    // Letters of a script that runs from the right, Russian, a tab and a capital are as they are, and are not copied.
    for text in ["שלום עולם", "مرحبا", "a\tb", "Ёлка", "", "1.5 ./ [];',.", "e\u{301}", "\u{85}"] {
        assert!(matches!(by_code(text), std::borrow::Cow::Borrowed(t) if t == text), "{text:?}");
        assert!(!holds_hidden(text), "{text:?}");
    }
    for (text, holds) in [("a\x1bb", true), ("a\u{202e}b", true), ("\u{200f}", true), ("a\x7f", true), ("plain", false)] {
        assert_eq!(holds_hidden(text), holds, "{text:?}");
        assert_eq!(holds_hidden(text), by_code(text) != text, "{text:?}: the card changes what it says exactly where there is one");
    }
}

/// What the card of a paste that waits asks of the allocator for one frame. The card is made again at every frame that is drawn while it stands (the pointer
/// over its buttons, the blink of the cursor), so a paste of megabytes may not be read through, or its lines listed, for each of them: the number of its lines and its
/// first four are what the card says, and they are read once, when the paste is held.
#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_card_of_a_paste_that_waits_is_made_for_a_frame_by_the_same_work_whatever_the_paste_holds(cx: &mut gpui_kit::TestAppContext) {
    use crate::session::Session;
    use crate::testkit::alloc::asked_by;
    use crate::theme::Appearance;
    use gpui_kit::{AppContext as _, px};

    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = crate::testkit::wire::pane_info_for_test(78);
    let theme = Theme::new(Appearance::Dark);
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
    session.unregister(78);
    let (_handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx)))
            .expect("a window")
    });
    // The first card of a window finds what it draws with (a megabyte of requests, once): that one is not a frame of the card.
    cx.update(|cx| {
        view.update(cx, |v, cx| {
            v.paste_string("echo one\necho two\n", cx);
            assert!(v.paste_confirm_view(cx).is_some());
            v.cancel_paste(cx);
        })
    });
    let mut asked = Vec::new();
    for lines in [1_000_usize, 8_000, 64_000] {
        let text = (0..lines).map(|n| format!("echo line {n}")).collect::<Vec<_>>().join("\n");
        cx.update(|cx| {
            view.update(cx, |v, cx| {
                v.paste_string(&text, cx);
                assert_eq!(v.pending_paste.as_deref().map(str::len), Some(text.len()), "the paste of {lines} lines waits for a word");
            })
        });
        let (made, bytes) = cx.update(|cx| view.update(cx, |v, cx| asked_by(|| v.paste_confirm_view(cx).is_some())));
        assert!(made, "the card of the paste of {lines} lines is made");
        asked.push(bytes);
        cx.update(|cx| view.update(cx, |v, cx| v.cancel_paste(cx)));
    }
    assert!(
        asked[2] <= asked[0] + (16 << 10),
        "a frame of the card asked the allocator for {asked:?} bytes for pastes of 1,000, 8,000 and 64,000 lines: the work of a frame grows with the paste, and a paste of 20 MB is read through for each frame that is drawn"
    );
}
