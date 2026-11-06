//! What a Thread says in a narrow pane (`narrow`, `build158_thread_narrow_rules`). The window of these tests is the Thread alone, so the Thread's width
//! is the window's. That the words fit the field at every width is pinned with the measured widths in `tests::narrow_rules`; here it is that the
//! words follow the width that the window draws, both ways.

use super::menus_and_slash::slash_window;
use super::*;

#[gpui_kit::test]
fn the_field_says_the_words_of_the_width_of_its_thread(cx: &mut TestAppContext) {
    // An agent that has told its commands has the longest words (`Ask anything, @ for files, / for commands`), one that has not has the short ones.
    for commands in [false, true] {
        let said = if commands {
            vec![Event::Commands { items: (1..=3).map(|n| chat::Command { name: format!("tool{n}"), about: "does a thing".into(), hint: None }).collect() }]
        } else {
            Vec::new()
        };
        let (_guard, handle, _terminal, view) = slash_window(cx, said);
        let files = "Ask anything, @ for files";
        let wide = if commands { "Ask anything, @ for files, / for commands" } else { files };
        cx.update_window(handle, |_, window, cx| {
            // One width of each class that works, both sides of the edge between Medium and Small (a Thread of 254 points stands in a pane of 280),
            // and the way back: the words follow the pane as it is dragged, and none is left over from a width that it no longer has.
            for (width, words) in [(520.0f32, wide), (300.0, files), (260.0, files), (250.0, "Ask anything"), (200.0, "Ask anything"), (260.0, files), (520.0, wide)] {
                window.resize(gpui_kit::size(px(width), px(600.0)));
                window.bounds_changed(cx);
                // The width is read from the frame before, and the words follow it a frame later.
                for _ in 0..4 {
                    window.render_frame(cx);
                }
                assert_eq!(view.read(cx).says, words, "a Thread of {width} points, an agent with commands: {commands}");
            }
        })
        .unwrap();
    }
}
