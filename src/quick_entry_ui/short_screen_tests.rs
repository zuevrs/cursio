//! A screen that is shorter than the bar at the scale of the interface: a laptop of 768 points at 125 per cent and at the most that the setting allows (140), and a screen of 768 pixels that the system
//! shows at 125 and at 150 per cent, which is 614 and 512 points. There the margins, the card and the list at its longest are together taller than the screen. The window that the shell makes is no
//! taller than the screen (`quick_entry::bar_frame`), the card keeps all its height, and the list takes what is left of the window and scrolls inside it, so that the foot of the list is never under the
//! edge of the screen, where its last rows can neither be seen nor reached.

use super::*;
use crate::config::{Density, UiScale};
use crate::quick_entry::{Ask, Chip, Chips, Kind};
use crate::summon::Frame;
use crate::theme::Appearance;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// The scale of this test's thread goes back to a hundred whatever happens in the test.
struct Whole;

impl Drop for Whole {
    fn drop(&mut self) {
        crate::scale::set(UiScale(UiScale::WHOLE), Density::Comfortable);
    }
}

#[gpui_kit::test]
fn on_a_short_screen_the_window_fits_it_and_the_list_scrolls_inside_what_is_left(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _whole = Whole;
    // The card at its tallest and a list of more rows than any window of these screens has room for, as the test of the scales has them.
    let ask = Ask { question: "Overwrite the file that the build wrote?".to_string(), choices: vec!["Yes".to_string(), "No".to_string()], words: true };
    let mut agents = vec![Agent { pane: (None, 1), name: "api".to_string(), place: Some("C:\\Users\\me\\Projects\\cursio".to_string()), kind: Kind::Terminal, look: Look::Waiting, secs: 30, ask: Some(ask) }];
    agents.extend((2..=14).map(|n| Agent { pane: (None, n), name: format!("agent {n}"), place: None, kind: Kind::Terminal, look: Look::Working, secs: 0, ask: None }));
    let mut chips = Chips::default();
    for n in 0..quick_entry::MOST_CHIPS {
        let path = PathBuf::from(format!("C:\\Users\\me\\Pictures\\a-name-of-a-file-that-is-longer-than-its-chip-is-wide-{n}.png"));
        assert_eq!(chips.add(Chip { path, picture: false, size: 1 }), quick_entry::Added::New);
    }
    let mut problems: Vec<String> = Vec::new();
    // The scale of the interface and the height of the screen in points.
    for (percent, tall) in [(125, 768.0), (UiScale::MOST, 768.0), (UiScale::WHOLE, 614.0), (UiScale::WHOLE, 512.0)] {
        crate::scale::set(UiScale(percent), Density::Comfortable);
        let screen = Frame { x: 0.0, y: 0.0, w: 1366.0, h: tall };
        let theme = Theme::new(Appearance::Dark);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::bind_keys(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
        });
        // The window as the shell makes it (`shell/quick.rs`): the frame of the bar on the screen, in real points.
        let frame = quick_entry::bar_frame(screen, quick_entry::window_height());
        let at = format!("at {percent} per cent on a screen of {tall:.0} points");
        if frame.y < screen.y || frame.y + frame.h > screen.y + screen.h {
            problems.push(format!("{at}: the window stands from {:.0} to {:.0}", frame.y, frame.y + frame.h));
        }
        // What is drawn inside is read in a window that is as tall as the screen at most, so that a window that was made too tall does not hide what the layout does.
        let height = frame.h.min(screen.h);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(frame.w as f32), gpui_kit::px(height as f32)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                view.set_agents(agents.clone(), Vec::new(), vec![(None, 1)], None, window, cx);
                view.preset("one\ntwo\nthree\nfour\nfive\nsix\nseven", window, cx);
                view.preset_chips(chips.clone(), cx);
                view.press("tab", Mods::default(), window, cx);
            });
            for _ in 0..4 {
                window.render_frame(cx);
            }
        })
        .expect("the window is open");
        let drawn = |name: &str| crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn {at}"));
        let seen = |name: &str| crate::probe::visible_part(name).unwrap_or([0.0; 4]);
        let (card, list) = (drawn("quick-entry-card"), drawn("quick-entry-list"));
        let (card_seen, list_seen) = (seen("quick-entry-card"), seen("quick-entry-list"));
        if (card_seen[3] - card.3).abs() >= 1.0 {
            problems.push(format!("{at}: the card is cut, {:.1} of its {:.1} points are in sight", card_seen[3], card.3));
        }
        if (list_seen[3] - list.3).abs() >= 1.0 || list.1 + list.3 > height as f32 + 0.5 {
            problems.push(format!("{at}: the list is cut: it ends at {:.1} in a window that ends at {:.1}, and {:.1} of its {:.1} points are in sight", list.1 + list.3, height, list_seen[3], list.3));
        }
        if cx.read(|cx| view.read(cx).list_scroll.max_offset().y <= gpui_kit::px(0.0)) {
            problems.push(format!("{at}: the rows that do not fit cannot be reached by scrolling inside the list"));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
