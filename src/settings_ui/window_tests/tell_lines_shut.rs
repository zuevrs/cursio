//! The five lines of the session-start note are drawn only while the note itself is on (`calm::dependents`): with the note off none of them is on the page, so nothing of them can be pressed or
//! written; with it on, a press on a switch and one on the words of its row each write the key of that line.

use super::agents_told::page_down_to;
use super::*;
use crate::hint::Line;
use crate::settings_ui::teach_page::tell_line_words;

#[gpui_kit::test]
fn with_the_note_off_its_five_lines_are_not_drawn_and_with_it_on_the_same_press_writes(cx: &mut TestAppContext) {
    {
        // The window lock is held by a window for as long as its guard lives: the first window is let go of before the second one opens.
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
        let boxes = super::agents_calm::open_more(cx, handle, &view);
        for line in Line::SWITCHED {
            let words = tell_line_words(line);
            assert!(!boxes.has(words.probe), "with the note off, {} is not drawn: {:?}", words.probe, boxes.0.keys().filter(|name| name.starts_with("tell-")).collect::<Vec<_>>());
        }
    }
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config { tell_agents: true, ..Config::default() });
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let mut every = Vec::new();
    for line in Line::SWITCHED {
        let words = tell_line_words(line);
        page_down_to(cx, handle, &view, words.probe);
        click(cx, handle, words.probe);
        click(cx, handle, &format!("settings-row-{}", crate::probe::slug(words.title, || "row".to_string())));
        // All five start on, so a press turns the line off, and the words of its row do the same.
        every.push(Pick::TellLine(line, false));
        every.push(Pick::TellLine(line, false));
    }
    assert_eq!(*picked.borrow(), every, "with the note on, each press writes the key of its line");
}
