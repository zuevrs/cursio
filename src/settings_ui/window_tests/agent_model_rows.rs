//! The two lines of the models in the fold of the page of one agent (`agent_page::texts`, behind the row `Models` of the group `Program and models` in More; they stood under the Model row before the rows of how it starts were kept to the ones that start a Thread): `Model id`, a field for a model that the agent's list does not have, which is
//! written as the `model` of the person's own table for the agent, and `Models in the list`, a chip for each model that the agent listed, which leaves the model out of the lists of models or
//! puts it back (`[model_hidden]`). The fold of the models is shut until a press opens it, and open for an agent whose lists leave a model out. What a press picks is heard from the window; nothing is written and no agent is run. What agents listed is kept by the process, so these windows use the
//! agent that no other test of the page lists models for, and the list is said inside the window's lock, as the rows of the models do (`agent_page_starts`).

use super::agent_list::scrolled_to;
use super::agent_page::{open_agent_models, open_agent_more, pick, pick_open, set_config, the_page};
use super::*;
use crate::config::StartWord;

/// A press on a line of the models. They are the last lines of the page, under the edge of the window, so the page is taken down to the line first, as a person would, and again before each
/// press, because a press draws the page again from its top.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    scrolled_to(cx, handle, view, name);
    click(cx, handle, name);
}

fn names(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().collect()
}

fn ids(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// The page of Grok after it listed two models (the page is read when the agent is picked, so another agent is picked and then this one), with More open and the fold of the models still shut.
fn grok_with_two_models_shut(cx: &mut TestAppContext, name: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, Drawn) {
    let (guard, handle, view, _home) = the_page(cx, name, &[]);
    crate::testkit::small_jobs::forget("grok");
    crate::small_jobs::read("grok", vec![("alpha".to_string(), "Alpha".to_string()), ("beta".to_string(), "Beta".to_string())]);
    pick(cx, handle, "codex");
    let boxes = pick_open(cx, handle, &view, "grok");
    (guard, handle, view, boxes)
}

/// The same page with the fold of the models open.
fn grok_with_two_models(cx: &mut TestAppContext, name: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, Drawn) {
    let (guard, handle, view, _shut) = grok_with_two_models_shut(cx, name);
    let boxes = open_agent_models(cx, handle, &view);
    (guard, handle, view, boxes)
}

#[gpui_kit::test]
fn the_lines_stand_in_the_fold_under_the_rows_of_how_it_starts_and_say_how_many_models_the_lists_show(cx: &mut TestAppContext) {
    // Mended to the new fact: the two lines are rarely changed, so they are behind the fold of the page, in a fold of their own (`Models`), and stand UNDER the rows that start a Thread (Model, Effort,
    // Mode), not between them.
    let (_guard, _handle, view, boxes) = grok_with_two_models(cx, "agent-model-rows-where");
    let (model, id, shown) = (boxes.at("agent-page-model-row"), boxes.at("agent-page-model-id"), boxes.at("agent-page-model-shown-line"));
    assert!(id.y >= model.bottom() - 0.5 && shown.y >= id.bottom() - 0.5, "the Model row, the id, then the models: {model:?} {id:?} {shown:?}");
    for next in ["agent-page-effort-row", "agent-page-mode-row"] {
        if boxes.has(next) {
            assert!(boxes.at(next).bottom() <= id.y + 0.5, "{next} is above the models: {id:?} {:?}", boxes.at(next));
        }
    }
    assert!(boxes.has("settings-advanced-agent-models") && boxes.at("settings-advanced-agent-models").y < id.y, "the fold row is over the lines it holds: {:?}", names(&boxes));
    assert!(boxes.has("agent-page-model-id-field") && boxes.has("agent-page-model-id-use"), "{:?}", names(&boxes));
    assert!(boxes.has("agent-page-model-shown-alpha") && boxes.has("agent-page-model-shown-beta") && !boxes.has("agent-page-model-shown-all"), "{:?}", names(&boxes));
    let seen = said(cx, &view);
    assert!(seen.contains("    start models shown: 2 of 2\n") && seen.contains("    start model id: none\n"), "{seen}");
}

#[gpui_kit::test]
fn the_models_are_behind_a_fold_of_their_own_that_a_press_opens_and_that_is_open_where_a_model_is_left_out(cx: &mut TestAppContext) {
    let (_guard, handle, view, shut) = grok_with_two_models_shut(cx, "agent-model-rows-fold");
    // Shut: the row of the fold is there, and neither the typed id nor a chip is drawn.
    assert!(shut.has("settings-advanced-agent-models"), "{:?}", names(&shut));
    assert!(!shut.has("agent-page-model-id") && !shut.has("agent-page-model-shown-alpha"), "{:?}", names(&shut));
    // A press on the row opens it, and a second one shuts it again.
    press(cx, handle, &view, "settings-advanced-agent-models");
    let open = drawn(cx, handle);
    assert!(open.has("agent-page-model-id-field") && open.has("agent-page-model-shown-alpha"), "{:?}", names(&open));
    press(cx, handle, &view, "settings-advanced-agent-models");
    assert!(!drawn(cx, handle).has("agent-page-model-id"), "a second press shuts it");
    // The file leaves a model out: the page of that agent opens with the fold open, as what a person set is never behind a line to find; the page of another agent opens it shut.
    set_config(cx, handle, &view, Config::parse("[model_hidden]\ngrok = [\"alpha\"]\n").unwrap());
    pick(cx, handle, "codex");
    pick_open(cx, handle, &view, "grok");
    assert!(drawn(cx, handle).has("agent-page-model-shown-all"), "the model that is left out is in sight");
    pick(cx, handle, "codex");
    assert!(!open_agent_more(cx, handle, &view).has("agent-page-model-shown-all"), "another agent's models are not shown on its page");
}

#[gpui_kit::test]
fn a_press_on_a_chip_picks_the_models_that_are_left_out_with_it_and_show_all_puts_them_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, _boxes) = grok_with_two_models(cx, "agent-model-rows-chips");
    let (picked, _listening) = listen(cx, &view);
    press(cx, handle, &view, "agent-page-model-shown-alpha");
    assert_eq!(*picked.borrow(), [Pick::ModelHidden("grok", ids(&["alpha"]))]);
    // The file says it: the lists show one of two, and the other press adds to what is left out.
    set_config(cx, handle, &view, Config::parse("[model_hidden]\ngrok = [\"alpha\"]\n").unwrap());
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("    start models shown: 1 of 2\n"), "{}", said(cx, &view));
    assert!(boxes.has("agent-page-model-shown-all"), "{:?}", names(&boxes));
    press(cx, handle, &view, "agent-page-model-shown-beta");
    assert_eq!(picked.borrow().last(), Some(&Pick::ModelHidden("grok", ids(&["alpha", "beta"]))));
    // A press on the model that is left out puts it back, and `Show all` puts all of them back.
    press(cx, handle, &view, "agent-page-model-shown-alpha");
    assert_eq!(picked.borrow().last(), Some(&Pick::ModelHidden("grok", Vec::new())));
    press(cx, handle, &view, "agent-page-model-shown-all");
    assert_eq!(picked.borrow().last(), Some(&Pick::ModelHidden("grok", Vec::new())));
    assert_eq!(picked.borrow().len(), 4, "one pick for each press");
}

#[gpui_kit::test]
fn an_agent_that_listed_no_model_has_no_chips_until_the_file_leaves_one_out(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-model-rows-none", &[]);
    crate::testkit::small_jobs::forget("pi");
    pick_open(cx, handle, &view, "pi");
    let boxes = open_agent_models(cx, handle, &view);
    assert!(boxes.has("agent-page-model-id") && !boxes.has("agent-page-model-shown-line"), "the id has its line, and there is no model to put a chip on: {:?}", names(&boxes));
    // A model that the file leaves out and the agent does not list is still told, so that the last of them can be put back.
    set_config(cx, handle, &view, Config::parse("[model_hidden]\npi = [\"gone\"]\n").unwrap());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-page-model-shown-line") && boxes.has("agent-page-model-shown-all"), "{:?}", names(&boxes));
}

/// What the field of the model id holds.
fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> String {
    cx.update_window(handle, |_, _, cx| view.read(cx).catalogue.texts.model.read(cx).text().to_string()).expect("the window is open")
}

#[gpui_kit::test]
fn a_typed_id_is_written_as_the_model_of_the_agents_table_and_the_field_is_emptied_by_it_and_by_another_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view, _boxes) = grok_with_two_models(cx, "agent-model-rows-typed");
    let (picked, _listening) = listen(cx, &view);
    // Nothing typed, nothing picked.
    press(cx, handle, &view, "agent-page-model-id-use");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_catalogue("agent-model", "grok-9 ", window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(typed(cx, handle, &view), "grok-9 ");
    press(cx, handle, &view, "agent-page-model-id-use");
    assert_eq!(*picked.borrow(), [Pick::AgentStart("grok", StartWord::Model, Some("grok-9".to_string()))], "trimmed, written to the table of the agent");
    assert_eq!(typed(cx, handle, &view), "", "what is written is no longer in the field");
    // The table says it: the dump says what a Thread starts with, and the Model row keeps the id among its entries, lit.
    set_config(cx, handle, &view, Config::parse("[agent_start.grok]\nmodel = \"grok-9\"\n").unwrap());
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("    start model id: grok-9\n"), "{seen}");
    assert!(
        seen.lines().map(str::trim).any(|line| line.starts_with("start model: grok-9 | saved in Cursio\u{2019}s settings | table model | menu | Default, Alpha, Beta, grok-9")),
        "{seen}"
    );
    // What was typed for one agent is no word for the next.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_catalogue("agent-model", "half-typed", window, cx))).expect("the window is open");
    pick(cx, handle, "codex");
    assert_eq!(typed(cx, handle, &view), "", "the field is empty on the page of another agent");
}
