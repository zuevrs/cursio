//! The words of a banner on their way to the toast, by the two ways that a banner is told to the system: plain (`Poster::post`) and with the picture of the agent it is about (`Poster::post_pictured`).
//! Windows posts a picture beside GPUI's own post only where `picture::post` is ready, and it is not ready there, so a banner that wears a picture is told as the plain one, with the words it has, and the
//! toast is made of those. What a reader makes of the toast of each must be the same, whatever the words are. GPUI's platform for tests keeps the banners it is told and posts none to the system.

use super::reader_tests::read_back;
use super::*;
use crate::notify::{Kind, Note, Notifier, picture};
use crate::testkit::hostile;
use gpui_kit::{SystemNotification, TestAppContext};

/// The picture of an agent, as the tests of the banners dress one.
fn look() -> picture::Look {
    picture::Look {
        face: crate::widgets::Face::Logo(crate::vendors::VendorId::Claude.spec().logo),
        tint: crate::widgets::Tint::from(0xd97757),
        theme: crate::theme::Theme::new(crate::theme::Appearance::Dark),
    }
}

fn note(pane: u32, title: &str, body: &str) -> Note {
    Note { machine: None, pane, anchor: None, kind: Kind::Waiting, title: title.to_string(), body: body.to_string() }
}

/// The toast for a banner that the system was told: its title and body and the buttons it was given, as they were told.
fn toast_of(notification: &SystemNotification) -> String {
    let buttons: Vec<(&str, &str)> = notification.actions.iter().map(|action| (action.id.as_ref(), action.label.as_ref())).collect();
    xml(&notification.title, &notification.body, &buttons)
}

#[gpui_kit::test]
fn a_banner_that_wears_a_picture_has_the_toast_of_the_same_words_as_one_that_does_not(cx: &mut TestAppContext) {
    cx.update(|app| crate::os_identity::tell_gpui(app));
    let mut notifier = Notifier::new(true);
    let texts = hostile::texts();
    for (n, (name, text)) in texts.iter().enumerate() {
        let pane = u32::try_from(2 * n + 1).expect("a pane number");
        let (plain, pictured) = (note(pane, text, text), note(pane + 1, text, text));
        let tag = pictured.tag();
        cx.update(|app| {
            assert!(notifier.deliver(plain, app), "`{name}` told plain");
            notifier.dress(tag, Some(look()));
            assert!(notifier.deliver(pictured, app), "`{name}` told with its picture");
        });
    }
    let shown = cx.shown_system_notifications();
    assert_eq!(shown.len(), 2 * texts.len(), "each banner was told to the system once, and none was told twice");
    for (pair, (name, text)) in shown.chunks(2).zip(&texts) {
        let [plain, pictured] = pair else { panic!("`{name}`: two banners") };
        assert_eq!((plain.title.as_ref(), plain.body.as_ref()), (text.as_str(), text.as_str()), "`{name}`: the words that were told are the banner's own");
        assert_eq!((&pictured.title, &pictured.body, &pictured.actions), (&plain.title, &plain.body, &plain.actions), "`{name}`: the same words, and the same buttons");
        let (said_plain, said_pictured) = (toast_of(plain), toast_of(pictured));
        assert_eq!(said_pictured, said_plain, "`{name}`: the same toast");
        read_back(&said_plain).unwrap_or_else(|why| panic!("`{name}`: {why}: {said_plain}"));
    }
}

#[gpui_kit::test]
fn the_buttons_of_a_banner_that_wears_a_picture_are_those_of_the_toast_in_the_same_order(cx: &mut TestAppContext) {
    cx.update(|app| crate::os_identity::tell_gpui(app));
    let mut notifier = Notifier::new(true);
    let line = "Run `cargo test`";
    let body = format!("Permission: {line}");
    for (pane, dressed) in [(3, false), (4, true)] {
        let asking = note(pane, "Claude \u{b7} api", &body);
        if dressed {
            notifier.dress(asking.tag(), Some(look()));
        }
        cx.update(|app| assert!(notifier.ask(&format!(":{pane}#1"), asking, true, Some(line), app), "pane {pane}"));
    }
    let toasts: Vec<String> = cx.shown_system_notifications().iter().map(toast_of).collect();
    let [plain, pictured] = &toasts[..] else { panic!("two banners, and not {}", toasts.len()) };
    assert_eq!(pictured, plain, "the same toast, with or without the picture");
    let seen = read_back(plain).expect("a toast that is well formed");
    assert_eq!(seen.texts, ["Claude \u{b7} api", body.as_str()]);
    let buttons: Vec<(&str, &str)> = seen.actions.iter().map(|(label, id)| (id.as_str(), label.as_str())).collect();
    assert_eq!(buttons, [("allow", "Allow"), ("deny", "Deny"), ("open", "Open")]);
}
