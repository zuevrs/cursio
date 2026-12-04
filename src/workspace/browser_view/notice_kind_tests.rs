//! What a line of the foot of the Browser is, information or a refusal, is said by whoever says it, in any language (b3813). The foot used to tell by how the English words began (`is_info_notice`), so
//! a line that a window in Russian said was drawn in the colour of a trouble, and the picker's own lines had to be known by the words the window has for them.
use super::head_like_thread_tests::native_browser;
use super::Notice;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_notice_in_another_language_is_still_drawn_as_information_and_a_refusal_in_it_as_a_refusal(cx: &mut TestAppContext) {
    let ((_guard, _handle, ws), _pane) = native_browser(cx);
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let said = |cx: &mut TestAppContext, text: &str, kind: Notice| {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.browser_say(text.to_string(), kind, cx)));
        cx.update(|cx| ws.read(cx).browser_foot())
    };
    // Words that no English beginning names: the old reading took the first for a refusal, as it took any line that was not one of the English beginnings it knew.
    let added = "\u{42d}\u{43b}\u{435}\u{43c}\u{435}\u{43d}\u{442} \u{434}\u{43e}\u{431}\u{430}\u{432}\u{43b}\u{435}\u{43d} \u{432} \u{437}\u{430}\u{43f}\u{440}\u{43e}\u{441} (Claude Code)";
    assert_eq!(said(cx, added, Notice::Info), Some((added.to_string(), Notice::Info)), "information, whatever the language of its words");
    let refused = "\u{421}\u{442}\u{440}\u{430}\u{43d}\u{438}\u{446}\u{430} \u{43d}\u{435} \u{43e}\u{442}\u{43a}\u{440}\u{44b}\u{43b}\u{430}\u{441}\u{44c}";
    assert_eq!(said(cx, refused, Notice::Trouble), Some((refused.to_string(), Notice::Trouble)), "and a refusal is a refusal even when its words are no English ones");
    // An English line that the old reading knew by its beginning is what its maker says it is: the kind is the maker's, not the words'.
    assert_eq!(said(cx, "Added 2 console errors to the prompt", Notice::Trouble).map(|(_, kind)| kind), Some(Notice::Trouble));

    // The two kinds are drawn in two inks: the quiet one of a line of information and the colour of a trouble.
    cx.update(|cx| {
        let theme = ws.read(cx).theme;
        assert_eq!(Notice::Info.ink(&theme), theme.text_dim);
        assert_eq!(Notice::Trouble.ink(&theme), theme.danger);
        assert_ne!(theme.text_dim, theme.danger);
    });
}
