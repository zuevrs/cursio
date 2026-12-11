//! The row `Microphone input` of Dictation: the Mac chooses the microphone that Dictation listens to, in its Sound settings, so the row is the door to the place where it does, one button that opens
//! that pane.

use super::keyboard_page::point_at;
use super::*;
use crate::screen::SOUND_PANE;
use crate::settings_ui::permissions_page::Fake;

fn dictation(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, std::rc::Rc<std::cell::RefCell<Fake>>) {
    let fake = Fake::saying(crate::screen::Access::ALL, crate::speech::Access::Ready, Some(2));
    let (guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.permissions_system = Box::new(fake.clone());
            cx.notify();
        })
    })
    .expect("the window is open");
    (guard, handle, view, fake)
}

#[gpui_kit::test]
fn the_row_is_one_button_that_opens_the_sound_settings_and_stands_after_the_language(cx: &mut TestAppContext) {
    let (_guard, handle, view, fake) = dictation(cx);
    point_at(cx, handle, &view, "voice-input-open");
    let boxes = drawn(cx, handle);
    let (language, input, button) = (boxes.at("settings-row-language"), boxes.at("settings-row-microphone-input"), boxes.at("voice-input-open"));
    assert!(input.y >= language.bottom() - 1.0, "the row is under the language, never at the top of the page: {language:?} {input:?}");
    assert!((button.middle() - input.middle()).abs() <= 24.0, "the button is on the line of the row's title: {input:?} {button:?}");
    assert!(fake.borrow().opened.is_empty(), "nothing is opened until the button is pressed");
    click(cx, handle, "voice-input-open");
    assert_eq!(fake.borrow().opened, [SOUND_PANE], "the press opens the pane of the Mac's Sound settings, and no other");
    assert!(fake.borrow().asked.is_empty(), "and asks the Mac for nothing");
}

#[gpui_kit::test]
fn the_row_is_found_by_the_words_a_person_would_type_for_the_microphone(cx: &mut TestAppContext) {
    let (_guard, handle, view, _fake) = dictation(cx);
    drawn(cx, handle);
    for typed in ["input device", "microphone", "headset", "sound input"] {
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        assert!(
            found.iter().any(|hit| hit.page == Page::Dictation && hit.title == "Microphone input"),
            "{typed:?} finds `Microphone input` on Dictation; what it finds: {:?}",
            found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()
        );
    }
}
