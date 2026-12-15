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
            // Mended with build305 (the owner's A910: the words are the row's, and the row has the voice and the send at its right, and the model's chip where the agent has one): where the card is
            // the ROW the words are the longest of the pane's class that FIT the room the row leaves (`ChatView::hint_class`), and a line fits where its width, the 11 points that a line is kept short by (`field::FIT_SAFETY`)
            // and the kit's 4 at each side are within the room (`field::fits_one_line`): at 300 points the room is a bar of 252 less the `+`, the voice, the send and the model's chip, and the middle
            // words (25 letters, 9 points each in the test's text, 225 and 19 more) do not fit it, so the short ones are what a pane of 300 says. The longest (41 letters, 369 and 19: 388) did not fit
            // what a pane of 520 leaves either (372 less the chip), which is what the test read as a fact before the words shared the row: the widest pane (900: the column is 780, the bar 764) is
            // where they come. Under a pane of about 268 the card is the STACKED one (`field::shape`), whose words have the card's whole width and are the pane's class as they were
            // (`hint_class` leaves the class alone there): 260 points says the middle words again, as the pass of an agent with no commands saw.
            // Mended to the new fact (the owner's A959, P2: with nothing written the bare microphone is not in the row, the one in Send's place is, so the row has 32 points more for the words and
            // stands down to a pane of about 236): the card at rest is still the ROW at 260, and the words are the longest that fit its room, the short ones, as at 300.
            for (width, words) in [(900.0f32, wide), (300.0, "Ask anything"), (260.0, "Ask anything"), (250.0, "Ask anything"), (200.0, "Ask anything"), (260.0, "Ask anything"), (900.0, wide)] {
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
