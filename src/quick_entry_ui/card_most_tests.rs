//! The window of the quick-entry bar never changes size: it is as tall as the card at its tallest and the list under it at its tallest (`quick_entry::window_height`). The card is no taller
//! than `quick_entry::CARD_MOST` with all that it can hold at once, the ask of a waiting agent, the most files that go with a message and the field at its five lines; a card that is
//! taller pushes the list under it past the end of the window, where its last rows are cut off.

use super::*;
use crate::quick_entry::{Ask, Chip, Chips, Kind};
use crate::theme::Appearance;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

#[gpui_kit::test]
fn the_card_with_all_that_it_can_hold_is_no_taller_than_its_most(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
    });
    let ask = Ask { question: "Overwrite the file that the build wrote?".to_string(), choices: vec!["Yes".to_string(), "No".to_string()], words: true };
    let waiting = Agent { pane: (None, 1), name: "api".to_string(), place: Some("C:\\Users\\me\\Projects\\cursio".to_string()), kind: Kind::Terminal, look: Look::Waiting, secs: 30, ask: Some(ask) };
    let mut chips = Chips::default();
    for n in 0..quick_entry::MOST_CHIPS {
        // A name longer than a chip is wide, so that each chip is as wide as it gets and the files stand in the fewest to a row.
        let path = PathBuf::from(format!("C:\\Users\\me\\Pictures\\a-name-of-a-file-that-is-longer-than-its-chip-is-wide-{n}.png"));
        assert_eq!(chips.add(Chip { path, picture: false, size: 1 }), quick_entry::Added::New);
    }
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px((quick_entry::WIDTH + 2.0 * quick_entry::MARGIN) as f32), gpui_kit::px(quick_entry::window_height() as f32)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| {
            view.set_agents(vec![waiting], Vec::new(), vec![(None, 1)], None, window, cx);
            view.preset("one\ntwo\nthree\nfour\nfive\nsix\nseven", window, cx);
            view.preset_chips(chips, cx);
        });
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
    let part = |name: &str| crate::probe::visible_part(name).unwrap_or([0.0; 4]);
    // What makes the card as tall as it gets is all there: the ask, the eight files in two rows, and the field with its five lines.
    assert!(part("quick-entry-choice-1")[3] > 0.0, "the ask is on the card");
    let (first, last) = (part("quick-entry-chip-1"), part("quick-entry-chip-8"));
    assert!(first[3] > 0.0 && last[3] > 0.0 && last[1] > first[1], "the eight files are on the bar, the last in a row below the first: {first:?} {last:?}");
    let field = part("quick-entry-field")[3];
    assert!(field >= quick_entry::field_height(quick_entry::MOST_LINES) as f32 - 0.5, "the field has its five lines, and is {field:.1} points tall");
    let card = part("quick-entry-card")[3];
    assert!(card <= quick_entry::CARD_MOST as f32 + 0.5, "the card with an ask, {} files and five lines is {card:.1} points tall, and the most is {}", quick_entry::MOST_CHIPS, quick_entry::CARD_MOST);
}