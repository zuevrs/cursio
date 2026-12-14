//! The empty lists of Customize (`build172_customize_one_place`, C5): the seven texts, the one action of each kind, and the lines that say why a
//! list is empty when that is for a reason of the person's own. The home that the view looks at is a folder that a test made, never the person's.

use super::*;
use crate::settings_ui::customize::tests::{type_search, Stand};
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;

#[test]
fn the_seven_texts_follow_the_rules_of_every_empty_place_and_say_nothing_banned() {
    for sort in Sort::ALL {
        let said = say(sort);
        for (what, text) in [("title", said.title), ("about", said.about), ("example", said.example)] {
            assert!(!text.is_empty(), "{sort:?}: the {what} is empty");
        }
        // The rules of the window's empty places (`controls/states_look_tests.rs`): the sentence and the line under it end with no full stop, the
        // ellipsis is one letter, and the sentence starts with a capital and is one sentence.
        for (what, text) in [("title", said.title), ("about", said.about)] {
            assert!(!text.ends_with('.') && !text.ends_with('!') && !text.contains("..."), "{sort:?} {what} ends with a full stop: {text}");
        }
        assert!(said.title.chars().next().is_some_and(char::is_uppercase), "{sort:?}: {}", said.title);
        assert!(!said.title.contains(". "), "{sort:?}: a title is one sentence: {}", said.title);
        assert!(said.title.chars().count() <= 40, "{sort:?}: the sentence is a line: {}", said.title);
        // Words that the window does not say: a package is not a `bundle`, and the old name of the orchestration is gone (Rig).
        let whole = format!("{} {} {}", said.title, said.about, said.example);
        let words: Vec<&str> = whole.split(|ch: char| !ch.is_alphanumeric()).collect();
        assert!(!whole.to_lowercase().contains("bundle"), "{sort:?}: {whole}");
        assert!(!words.iter().any(|word| word.eq_ignore_ascii_case("rig") || word.eq_ignore_ascii_case("rigs")), "{sort:?}: {whole}");
    }
    // The seven are in the one fixed order of the pills. MENDED: the sixth pill says Subagents, as the window says it everywhere since helpers became subagents; the order stands.
    let first: Vec<&str> = Sort::ALL.iter().map(|sort| say(*sort).title.split(' ').next().unwrap_or_default()).collect();
    assert_eq!(first, ["Teach", "Give", "Rules", "Prompts", "What", "Subagents", "Add-ons"]);
}

#[test]
fn the_examples_of_the_kinds_that_add_to_the_library_are_the_ones_its_forms_take() {
    assert_eq!(say(Sort::Skills).example, library_page::example_of(store::Kind::Skill));
    assert_eq!(say(Sort::Servers).example, library_page::example_of(store::Kind::Server));
    // A command is a prompt of the library, and the blank in it is written the way the library asks for: two braces.
    assert_eq!(say(Sort::Commands).example, library_page::example_of(store::Kind::Prompt));
    assert!(say(Sort::Commands).example.contains("{{file}}"));
}

#[test]
fn each_kind_has_one_action_the_door_of_the_kind_and_documentation_only_for_the_two_that_have_none() {
    let mut docs = Vec::new();
    for sort in Sort::ALL {
        let (label, press) = press_of(sort).unwrap_or_else(|| panic!("{sort:?} has no action"));
        match press {
            Press::Docs(address) => {
                docs.push(sort);
                assert_eq!(label, "Documentation");
                assert!(address.starts_with("https://") && !address.contains(char::is_whitespace), "{address}");
                assert_eq!(door_of(sort), None, "{sort:?} has a door of its own, so it does not send a person to read");
            }
            Press::Door(door) => assert_eq!(door_of(sort), Some((label, door)), "{sort:?}"),
        }
    }
    assert_eq!(docs, [Sort::Subagents, Sort::Plugins]);
}

#[gpui_kit::test]
fn an_empty_pill_says_what_the_kind_is_with_its_example_and_one_action_and_the_row_over_it_has_no_door(cx: &mut TestAppContext) {
    let stand = Stand::new("empty-pill");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-rules");
    let boxes = drawn(cx, handle);
    for name in ["customize-empty", "customize-empty-title", "customize-empty-hint", "customize-empty-example", "customize-empty-door"] {
        assert!(boxes.has(name), "no {name}: {:?}", boxes.0.keys().filter(|key| key.starts_with("customize")).collect::<Vec<_>>());
    }
    assert!(!boxes.has("customize-door"), "the door of the pill is the block's button: a place has one action");
    // The example is a line of its own, under the hint and over the button.
    let (hint, example, door) = (boxes.at("customize-empty-hint"), boxes.at("customize-empty-example"), boxes.at("customize-empty-door"));
    assert!(example.y >= hint.bottom() - 0.5 && door.y >= example.bottom() - 0.5, "{hint:?} {example:?} {door:?}");
    let seen = said(cx, &view);
    // The pin of the words that follow the title is DELETED (a pin of a word of the window, rule 8): the line is the title and a line under it.
    assert!(seen.contains("customize empty: Rules every session starts with | "), "{seen}");
    // A pill whose door adds to the library puts its button in the block as well, and a press opens the form of the kind.
    click(cx, handle, "customize-pill-servers");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-empty-door") && !boxes.has("customize-door"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "customize-empty-door");
    let seen = said(cx, &view);
    assert!(seen.contains("library form: server") && seen.contains("form: open"), "{seen}");
}

#[gpui_kit::test]
fn subagents_and_plugins_have_documentation_and_no_door(cx: &mut TestAppContext) {
    let stand = Stand::new("empty-docs");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, _view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    for pill in ["customize-pill-subagents", "customize-pill-plugins"] {
        click(cx, handle, pill);
        let boxes = drawn(cx, handle);
        assert!(boxes.has("customize-empty-door"), "{pill}: Documentation is the block's button");
        assert!(!boxes.has("customize-door"), "{pill}: the kinds that an agent keeps for itself have no door in the row");
    }
}

#[gpui_kit::test]
fn a_list_that_is_empty_for_a_reason_of_the_persons_own_says_that_reason_and_has_no_example(cx: &mut TestAppContext) {
    let stand = Stand::new("empty-reason");
    stand.skill(".claude", "review", "Reads a change");
    stand.skill(".codex", "other", "Something else");
    // Mended to the new fact: the agents are chips of their own and a row opens beside the list in the sheet; the page of the settings window has one pane at a time, with the agents in one chip.
    let (_guard, handle, view) = crate::settings_ui::customize::tests::the_sheet(cx);
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    // Words that match nothing: said, with the words, and the door stays in the row where it was.
    type_search(cx, handle, &view, "zzzz");
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("customize empty: No skills match | Nothing of this kind matches: zzzz"), "{seen}");
    assert!(boxes.has("customize-empty") && !boxes.has("customize-empty-example") && !boxes.has("customize-empty-door"), "{seen}");
    assert!(boxes.has("customize-door"), "the door stays in the row");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.customize_escape(window, cx))).expect("the window is open");
    // An agent that Cursio does not read for this kind: the line says it, with nothing of the library's to add. MENDED to the new fact: Codex's own screen manages plugins, so the empty card is not a
    // dead end any more: its one button starts Codex there (`customize-empty-manage`) and its example is the word to type, not a thing to add.
    click(cx, handle, "customize-pill-plugins");
    click(cx, handle, "customize-agent-codex");
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("customize empty: Cursio does not read the plugins of Codex yet"), "{seen}");
    assert!(boxes.has("customize-empty-manage") && !boxes.has("customize-empty-door"), "{seen}");
}
