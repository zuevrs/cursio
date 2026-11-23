//! The flash of a refusal (b3414, `controls::refusal_flash`): a field that is refused has, for as long as the refusal stands, the red that fades over its well, which a script finds by `ID-flash`; a field that is
//! not refused has none; the red is whole at the start, gone at the end and never comes back in between; and where motion is not wanted there is no flash at all, the red well and the words under it being what
//! is seen. What the red looks like (its two strengths, its time) is not pinned here: these tests say that there is a flash, whose it is, and that it ends.

use super::cursor_rows::into_view;
use super::*;

/// Types into one of the two fields of the selection's colours, as a hand does after pressing it.
fn type_into(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &'static str, text: &str) {
    into_view(cx, handle, view, name);
    click(cx, handle, name);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let field = if name == "selection-bg-field" { view.selection.bg.clone() } else { view.selection.fg.clone() };
            field.update(cx, |field, cx| {
                field.clear(window, cx);
                field.type_text(text, window, cx);
            });
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

fn use_the_colours(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    into_view(cx, handle, view, "selection-colours-use");
    click(cx, handle, "selection-colours-use");
    drawn(cx, handle)
}

#[gpui_kit::test]
fn a_field_that_is_refused_has_a_flash_over_its_well_and_the_field_beside_it_has_none_and_it_goes_with_the_refusal(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    into_view(cx, handle, &view, "selection-bg-field");
    let calm = drawn(cx, handle);
    for name in ["selection-bg-field-flash", "selection-fg-field-flash"] {
        assert!(!calm.has(name), "{name} is drawn though nothing is refused");
    }
    // A word that is no colour is refused and told under its field, and the field has the flash; the field beside it holds a colour and has none.
    type_into(cx, handle, &view, "selection-bg-field", "navy");
    type_into(cx, handle, &view, "selection-fg-field", "#ffffff");
    let refused = use_the_colours(cx, handle, &view);
    assert!(refused.has("selection-bg-field-flash"), "the refused field has the flash; what is drawn: {:?}", refused.0.keys().filter(|name| name.contains("selection")).collect::<Vec<_>>());
    assert!(!refused.has("selection-fg-field-flash"), "the field that holds a colour has none");
    // It is laid over the well: inside the box of the field, and the whole of it.
    let (field, flash) = (refused.at("selection-bg-field"), refused.at("selection-bg-field-flash"));
    assert!(flash.x >= field.x - 0.5 && flash.right() <= field.right() + 0.5 && flash.y >= field.y - 0.5 && flash.bottom() <= field.bottom() + 0.5, "the flash is not over the field: {flash:?} {field:?}");
    assert!(flash.w >= field.w - 1.0 && flash.h >= field.h - 1.0, "and covers it: {flash:?} {field:?}");
    // Time goes by: the flash has run its course, and it is still the refused field's (it is a red of no strength by then, and the refusal is what stands).
    crate::widgets::advance_clock(controls::REFUSAL_FLASH * 2);
    let later = drawn(cx, handle);
    assert!(later.has("selection-bg-field-flash") && !later.has("selection-fg-field-flash"), "the flash goes with the refusal and not with the time");
    // A colour is written: the refusal goes, and the flash with it.
    type_into(cx, handle, &view, "selection-bg-field", "#264f78");
    let mended = use_the_colours(cx, handle, &view);
    assert!(!mended.has("selection-bg-field-flash"), "a field that is not refused has no flash: {:?}", mended.0.keys().filter(|name| name.contains("selection")).collect::<Vec<_>>());
}

#[test]
fn the_red_is_whole_at_the_start_and_gone_at_the_end_and_never_comes_back_in_between() {
    assert_eq!(controls::refusal_left(0.0), 1.0);
    assert_eq!(controls::refusal_left(1.0), 0.0);
    let mut before = 1.0;
    for step in 0..=40 {
        let now = controls::refusal_left(step as f32 / 40.0);
        assert!(now <= before, "the red at step {step} is {now}, more than the {before} before it");
        before = now;
    }
    // What is asked of it outside its time is its start and its end.
    assert_eq!((controls::refusal_left(-3.0), controls::refusal_left(7.0)), (1.0, 0.0));
}

#[test]
fn where_motion_is_not_wanted_there_is_no_flash_and_where_it_is_there_is_one() {
    let theme = crate::theme::Theme::new(crate::theme::Appearance::Dark);
    assert!(controls::refusal_flash_when(false, "a-field", &theme).is_none(), "the red well and its words are what is seen without motion");
    assert!(controls::refusal_flash_when(true, "a-field", &theme).is_some());
}
