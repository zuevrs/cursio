//! The family of the words of the window (`ui_font`): naming one paints it over the library's theme at once, no name puts the library's own back, a change of look keeps the one that was named, and a window
//! that never named one is drawn as it always was. The panes and the code name their own family where they are drawn and are not this one. The kit's test application is in its test support, which the
//! offscreen build brings in: the window-only build has none.

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn a_family_that_is_named_is_what_the_library_draws_the_window_in_and_no_name_puts_its_own_back(cx: &mut gpui_kit::TestAppContext) {
    use super::*;
    cx.update(|cx| {
        gpui_kit::init(cx);
        apply_component_theme(&Theme::dark(), cx);
        let usual = window_family_now(cx);
        // Not named: nothing is kept and nothing moves.
        set_window_font("", cx);
        assert_eq!(window_family_now(cx), usual, "no family named changes nothing");
        set_window_font("  Window Stand-in Sans  ", cx);
        assert_eq!(window_family_now(cx), "Window Stand-in Sans", "the name, with no spaces round it, is the family of the window");
        set_window_font("   ", cx);
        assert_eq!(window_family_now(cx), usual, "spaces name none: the library's own family is back");
    });
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn a_change_of_look_keeps_the_family_that_was_named(cx: &mut gpui_kit::TestAppContext) {
    use super::*;
    cx.update(|cx| {
        gpui_kit::init(cx);
        apply_component_theme(&Theme::dark(), cx);
        set_window_font("Window Stand-in Sans", cx);
        for scheme in schemes::all() {
            apply_component_theme(&Theme::from_scheme(scheme), cx);
            assert_eq!(window_family_now(cx), "Window Stand-in Sans", "{}: the look changed and the family is the one that was named", scheme.name);
        }
    });
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn a_family_named_before_the_library_is_started_is_painted_when_its_theme_is_loaded(cx: &mut gpui_kit::TestAppContext) {
    use super::*;
    cx.update(|cx| {
        // As at the start of the app: the file is read, the family is named, and the look is applied after.
        set_window_font("Window Stand-in Sans", cx);
        gpui_kit::init(cx);
        apply_component_theme(&Theme::light(), cx);
        assert_eq!(window_family_now(cx), "Window Stand-in Sans", "a name that was kept is painted when the theme is");
    });
}
