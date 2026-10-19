use super::window_tests::*;

#[gpui_kit::test]
fn rendering_the_appearance_page_twice_asks_for_the_fonts_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    cx.background_executor.run_until_parked();
    crate::termfont::reset_font_lookup_count();
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, _| {
            view.mono = None;
            view.mono_looking = None;
        });
    })
    .expect("the window is open");

    // Render the Appearance page twice before the background font lookup completes:
    // the current font is shown while the list is not there yet, and the lookup is started once.
    cx.update_window(handle, |_, window, cx| {
        crate::probe::forget();
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert!(
        crate::probe::drawn_of("font-menlo").is_some() && crate::probe::drawn_of("font-sf-mono").is_none(),
        "the page shows its current font while the font list is still on the way"
    );

    // Let the background executor finish discovering fonts and notify the view, then render twice more.
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    let _boxes_second = drawn(cx, handle);
    assert!(
        boxes.has("font-sf-mono") && boxes.has("font-menlo") && boxes.has("font-monaco"),
        "once the background lookup completes, the Appearance page offers the discovered fonts"
    );
    assert_eq!(
        crate::termfont::font_lookup_count(),
        1,
        "rendering the Appearance page multiple times asks for the fonts only once"
    );
}
