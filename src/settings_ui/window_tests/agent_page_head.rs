//! The head of the page of one agent keeps the NAME of the agent whole at any width of the window. The word of how the agent stands and the menu of its accounts are beside the
//! name where the head has the room for all three, and the word goes under the name where it has not: a name is the one thing that the head never gives up (it was cut to
//! `Claud…` and `C…` by the word `Needs one step` and the chip of the account, at every width, and `update_agents_gui.sh` that pins "the name never gives way" saw it).

use super::agent_page::the_page;
use super::welcome_settings::narrow;
use super::*;

/// How wide `text` is on one line at `size` in the window's own font, in points: what the box of a name is measured against (the name itself is set a little heavier, so it is never narrower).
fn width_of(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str, size: f32) -> f32 {
    cx.update_window(handle, |_, window, _| {
        let run = window.text_style().to_run(text.len());
        f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width) / crate::scale::factor()
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_name_in_the_head_is_whole_at_every_width_and_the_word_goes_under_it_when_it_does_not_fit_beside_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _home) = the_page(cx, "agent-page-head-name", &[]);
    let whole = width_of(cx, handle, "Claude Code", 13.5);
    for window_width in [1000.0, 560.0, 384.0] {
        let boxes = narrow(cx, handle, window_width, 760.0);
        let (name, word, column, head) = (boxes.at("agent-page-name"), boxes.at("agent-page-word"), boxes.at("agent-page-column"), boxes.at("agent-page-head"));
        assert!(name.w + 1.0 >= whole, "at {window_width} points the name is {} wide, its text is {whole}: it was cut ({name:?}, {word:?})", name.w);
        assert!(word.x >= name.right() - 0.5 || word.y >= name.bottom() - 0.5, "at {window_width} points the word is over the name: {name:?} {word:?}");
        assert!(word.right() <= column.right() + 0.5, "at {window_width} points the word is out of the head: {word:?} {column:?}");
        if boxes.has("select-agent-page-account") {
            let menu = boxes.at("select-agent-page-account");
            assert!(menu.x >= name.right() - 0.5 && menu.x >= word.right() - 0.5 || menu.y >= name.bottom() - 0.5, "at {window_width} points the menu of accounts is over the name: {name:?} {word:?} {menu:?}");
        }
        // The lines of the head, wherever the word went, are inside the 56 points of it.
        let last = if boxes.has("agent-page-where") { boxes.at("agent-page-where").bottom() } else { word.bottom().max(name.bottom()) };
        assert!(name.y >= head.y - 0.5 && last <= head.bottom() + 0.5, "at {window_width} points the lines are out of the head: {name:?} {word:?} {head:?} (the last line ends at {last})");
    }
}
