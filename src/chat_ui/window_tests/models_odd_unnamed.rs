//! A model that the agent never named, in the window: where the agent says no model in use (the `current` of its setting is empty) the chip of the model has words, the agent's
//! own word for its default where its list has one and `Default` where it has none, for each of the eleven dialects of `chat_options::fixtures`. No agent runs: it is told by
//! hand. The same shapes as data are `tests/models_odd_shapes.rs`.

use super::menus_and_slash::drawn_again;
use super::models_odd_menu::{dialects, step, tell};
use super::*;
use crate::chat_options;
use crate::testkit::chat_options::fixtures;

/// The agent's settings with no model in use.
fn with_no_model_in_use(mut items: Vec<chat::Setting>) -> Vec<chat::Setting> {
    for model in items.iter_mut().filter(|setting| setting.id == "model" || setting.category == "model") {
        model.current = String::new();
    }
    items
}

#[gpui_kit::test]
fn the_chip_of_a_model_that_the_agent_never_named_has_words_in_every_dialect(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (mut seen, mut blank, mut wrong) = (0, Vec::new(), Vec::new());
    for (label, who, said) in dialects() {
        let items = with_no_model_in_use(fixtures::learned(&said));
        let control = chat_options::footer(who, &items).model.unwrap_or_else(|| panic!("{label}: a chip of the model"));
        let boxes = step(cx, handle, |window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            tell(window, cx, &terminal, &view, who, &items);
            drawn_again(window, cx)
        });
        let Some(name) = boxes.get("chat-model-name").copied() else {
            blank.push(format!("{label}: the chip has no box for the name"));
            continue;
        };
        seen += 1;
        // The box of the words has a width where there are words, and none where the chip says nothing.
        if name.2 < 1.0 {
            blank.push(format!("{label}: the box of the name is {name:?} and the chip says {:?}", control.chip));
        }
        // The agent's own word for its default where its list has one, else `Default`: the words that it says when it names the default as the model in use.
        let own = control.rows.iter().map(|row| row.title.as_str()).find(|title| chat_options::is_usual(title) && !title.trim().is_empty()).unwrap_or("Default");
        if control.chip != own {
            wrong.push(format!("{label}: the chip says {:?} and the word for the default is {own:?}", control.chip));
        }
    }
    eprintln!("a model that was never named: {seen} chips, blank in {blank:?}");
    assert!(seen >= 10, "the chips were drawn ({seen})");
    assert!(blank.is_empty(), "{blank:#?}");
    assert!(wrong.is_empty(), "{wrong:#?}");
}
