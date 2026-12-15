//! The page `Notifications` says it when macOS has refused banners: the switch of banners says yes and nothing is shown, so the row of the page of the permissions (the same name and the same
//! button to the pane of System Settings) stands under it, and only while the system says refused: allowed, never asked and not known say nothing there. macOS is never asked here and no
//! pane is opened: `Fake` says what the system says and keeps what was opened.

use super::*;
use crate::screen::{Access, NOTIFICATIONS_PANE};
use crate::settings_ui::permissions_page::Fake;
use crate::speech;

/// The page `Notifications`, opened over a window that was opened on another page: the Mac is `fake` from the moment the page opens, so that nothing is asked of macOS.
fn page(cx: &mut TestAppContext, fake: &Rc<RefCell<Fake>>) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.permissions_system = Box::new(fake.clone());
            view.go(Page::Notifications, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    (guard, handle, view)
}

/// The window comes back to the front: the system says it was not and then was.
fn comes_back(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let mut away = gpui_kit::VisualTestContext::from_window(handle, cx);
    away.deactivate_window();
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_line_stands_only_while_the_system_says_that_banners_are_refused(cx: &mut TestAppContext) {
    // What the system says of banners: 1 is refused; 0 is that it was never asked, 2 to 4 are the ways of being allowed, and none is that it has not answered yet.
    for (said, line) in [(Some(1), true), (Some(0), false), (Some(2), false), (Some(3), false), (Some(4), false), (None, false)] {
        let fake = Fake::saying(Access::ALL, speech::Access::Ready, said);
        let (_guard, handle, _view) = page(cx, &fake);
        let boxes = drawn(cx, handle);
        let seen = (boxes.has("permission-notifications-standing"), boxes.has("permission-notifications-open"));
        assert_eq!(seen, (line, line), "the system says {said:?}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn the_button_opens_the_pane_of_banners_and_the_line_goes_when_they_are_switched_on(cx: &mut TestAppContext) {
    let fake = Fake::saying(Access::ALL, speech::Access::Ready, Some(1));
    let (_guard, handle, view) = page(cx, &fake);
    click(cx, handle, "permission-notifications-open");
    assert_eq!(fake.borrow().opened, [NOTIFICATIONS_PANE], "the pane where banners are switched on");
    assert!(fake.borrow().asked.is_empty(), "banners are asked by the first banner, and this button asks nothing");
    // The person switches them on in System Settings, and the window comes back to the front.
    fake.borrow_mut().banners = Some(2);
    comes_back(cx, handle);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("permission-notifications-standing") && !boxes.has("permission-notifications-open"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // The line is one of the page's rows for the search too, only while it stands.
    fake.borrow_mut().banners = Some(1);
    comes_back(cx, handle);
    assert!(cx.update(|cx| view.read(cx).banners_refused_searchable().is_some()), "the table of the search has the line while it stands");
    fake.borrow_mut().banners = Some(2);
    comes_back(cx, handle);
    assert!(cx.update(|cx| view.read(cx).banners_refused_searchable().is_none()), "and not once it is gone");
}
