//! The bar follows the scale of the interface, as the rest of the chrome does: its lengths are taken from `scale::px`, so at a hundred and ten per cent the card is a tenth wider and taller than at a
//! hundred. The window that holds it is made by the shell from `quick_entry::bar_frame` and `quick_entry::window_height` in real points, and a window of the size it has at a hundred per
//! cent cuts the card at its right edge from the first step above: the Send button, which ends the row, stands outside it, where it can be neither seen nor pressed.

use super::*;
use crate::config::{Density, UiScale};
use crate::quick_entry::{Ask, Chip, Chips, Kind};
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

/// A length of the bar, in real points at the scale that is set.
fn real(points: f64) -> f32 {
    crate::scale::lens(points as f32)
}

#[gpui_kit::test]
fn the_bar_is_whole_in_the_window_that_the_shell_makes_for_it_at_every_scale_of_the_interface(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _whole = Whole;
    // The most that the bar holds: the ask of a waiting agent, eight files, five lines, and a list of more rows than its box has room for.
    let ask = Ask { question: "Overwrite the file that the build wrote?".to_string(), choices: vec!["Yes".to_string(), "No".to_string()], words: true };
    let mut agents = vec![Agent { pane: (None, 1), name: "api".to_string(), place: Some("C:\\Users\\me\\Projects\\cursio".to_string()), kind: Kind::Terminal, look: Look::Waiting, secs: 30, ask: Some(ask) }];
    agents.extend((2..=14).map(|n| Agent { pane: (None, n), name: format!("agent {n}"), place: None, kind: Kind::Terminal, look: Look::Working, secs: 0, ask: None }));
    let mut chips = Chips::default();
    for n in 0..quick_entry::MOST_CHIPS {
        let path = PathBuf::from(format!("C:\\Users\\me\\Pictures\\a-name-of-a-file-that-is-longer-than-its-chip-is-wide-{n}.png"));
        assert_eq!(chips.add(Chip { path, picture: false, size: 1 }), quick_entry::Added::New);
    }
    for percent in (UiScale::LEAST..=UiScale::MOST).step_by(UiScale::STEP as usize) {
        crate::scale::set(UiScale(percent), Density::Comfortable);
        let theme = Theme::new(Appearance::Dark);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::bind_keys(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
        });
        // The window as the shell makes it (`shell/quick.rs`): the frame of the bar on a screen, in real points.
        let frame = quick_entry::bar_frame(crate::panel::FALLBACK.0, quick_entry::window_height());
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(frame.w as f32), gpui_kit::px(frame.h as f32)));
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
        let part = |name: &str| crate::probe::visible_part(name).unwrap_or([0.0; 4]);
        let (card, send, list) = (part("quick-entry-card"), part("quick-entry-send"), part("quick-entry-list"));
        let at = format!("at {percent} per cent, in a window of {:.0} x {:.0} points", frame.w, frame.h);
        assert!(card[2] >= real(quick_entry::WIDTH) - 0.5, "{at}, {:.1} of the {:.1} points of the width of the card are in sight", card[2], real(quick_entry::WIDTH));
        assert!(send[2] >= real(f64::from(SEND)) - 1.0 && send[3] >= real(f64::from(SEND)) - 1.0, "{at}, {:.0} x {:.0} points of the Send button are in sight", send[2].max(0.0), send[3].max(0.0));
        assert!(list[3] >= real(quick_entry::LIST_MOST) - 1.0, "{at}, {:.1} of the {:.1} points of the height of the list are in sight", list[3], real(quick_entry::LIST_MOST));
    }
}