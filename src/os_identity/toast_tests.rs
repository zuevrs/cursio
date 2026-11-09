//! What GPUI is told of the program for the banners it posts (`build209`, n1). The platform that these tests run on takes a banner as Windows
//! does: none is shown until it has been told who the program is, and it keeps the two words it was told, so what the real platform would be
//! given is read here. No banner of the system is posted and nothing is written anywhere.

use super::*;
use crate::notify::{Kind, Note, Notifier};
use gpui_kit::TestAppContext;

fn note(pane: u32) -> Note {
    Note { machine: None, pane, kind: Kind::Waiting, title: "Claude".into(), body: "Permission: cargo".into() }
}

#[gpui_kit::test]
fn a_banner_is_dropped_until_gpui_is_told_who_the_program_is_and_is_posted_once_it_is(cx: &mut TestAppContext) {
    let mut notifier = Notifier::new(true);
    assert_eq!(cx.app_identity(), None, "nothing is told before the program says it");
    cx.update(|app| assert!(notifier.deliver(note(7), app), "the notifier said it"));
    assert!(cx.shown_system_notifications().is_empty(), "the platform has no identity to post a banner under, and drops it");

    cx.update(|app| tell_gpui(app));
    let told = cx.app_identity().map(|(id, name)| (id.to_string(), name.to_string()));
    assert_eq!(
        told,
        Some((APP_USER_MODEL_ID.to_string(), DISPLAY_NAME.to_string())),
        "GPUI is given the identity of the taskbar and the name of the program"
    );
    assert_eq!(told, Some(("dev.cursio.terminal".to_string(), "Cursio".to_string())), "which are these two words, on every system");

    // Another pane (the first one's gap is not over, which is the notifier's rule and is as it was).
    cx.update(|app| assert!(notifier.deliver(note(8), app)));
    let shown = cx.shown_system_notifications();
    assert_eq!(shown.len(), 1, "a banner told after the identity is posted");
    assert_eq!((shown[0].title.as_ref(), shown[0].body.as_ref()), ("Claude", "Permission: cargo"), "in its own words");
}
