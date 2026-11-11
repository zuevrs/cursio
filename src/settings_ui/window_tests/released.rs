//! The settings are made again each time they are opened over the window and are put away by dropping them (`Shell::close_settings`):
//! nothing of the ones that were may stay. A window that opened and put them away fifty times held fifty of them, if a handle of the
//! view lived on in something that outlasts it (a callback on the window or the app, a task that loops, a list that only grows).

use super::*;

/// What the shell does with the settings: they are drawn over the window while it holds them, and gone when it lets go.
struct Over {
    settings: Option<Entity<SettingsView>>,
}

impl Render for Over {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(self.settings.clone())
    }
}

#[gpui_kit::test]
fn settings_that_are_opened_and_put_away_again_and_again_are_let_go_of(cx: &mut TestAppContext) {
    let guard = lock_window();
    let _ = &guard;
    // Mended to the new fact (build242, item 3): slot 0 is General and was Appearance. The test draws the page that stands first, whichever it is.
    set_last_page_idx(0);
    tools_page::set_test_limits(Some(false));
    let config = Config::default();
    let theme = Theme::new(Appearance::Dark);
    let (handle, over) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Over { settings: None })).expect("a window")
    });
    let mut weak = Vec::new();
    for _ in 0..10 {
        cx.update_window(handle, |_, window, cx| {
            let settings = cx.new(|cx| SettingsView::new(&config, theme, ThemeChoice::Auto, window, cx));
            weak.push(settings.downgrade());
            over.update(cx, |over, cx| {
                over.settings = Some(settings);
                cx.notify();
            });
        })
        .expect("the window is open");
        drawn(cx, handle);
        cx.update_window(handle, |_, _, cx| {
            over.update(cx, |over, cx| {
                over.settings = None;
                cx.notify();
            });
        })
        .expect("the window is open");
        drawn(cx, handle);
    }
    cx.run_until_parked();
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    cx.run_until_parked();
    let alive = weak.iter().filter(|settings| settings.upgrade().is_some()).count();
    assert_eq!(alive, 0, "{alive} of {} settings that were put away are still alive", weak.len());
}
