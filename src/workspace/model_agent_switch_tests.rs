//! A press on a row of another agent's tab in the first menu (`design50b_model_menu_agent_tabs`, the owner's A833) is the list of agents' own switch: the Thread goes on in
//! its own pane with the old messages above the quiet note `Continued with Codex`. The model goes along only where the card names a flag that starts the agent with one and
//! the window saw the agent list that very value, and the line the agent starts with says so. Nothing is started: the catalogue is the test's own and the Thread is told
//! what a session would tell it.

use super::agent_switch::model_goes_along;
use super::limit_continue_window_tests::{Scene, THREE, at_its_limit, controls, no_accounts, settle, thread_now};
use crate::chat::{Choose, Event, Item, Setting};
use crate::chat_ui::ChatEvent;
use gpui_kit::TestAppContext;

/// The Thread in the focused pane of the first tab: a switch makes a new pane, so the one that was there at the start is not always the one that is.
fn thread_of_the_tab(scene: &Scene, cx: &gpui_kit::App) -> gpui_kit::Entity<crate::chat_ui::ChatView> {
    let ws = scene.ws.read(cx);
    ws.panes[&ws.tabs[0].focused].chat.clone().expect("the pane shows a Thread")
}

/// The Thread of the pane asks the window what its first menu's tab asks.
fn ask(cx: &mut TestAppContext, scene: &Scene, event: ChatEvent) {
    let chat = cx.update(|cx| thread_of_the_tab(scene, cx));
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(event)));
    settle(cx, scene.handle);
    settle(cx, scene.handle);
}

/// The catalogue's own entry of the agent called `name`.
fn entry_of(cx: &mut TestAppContext, scene: &Scene, name: &str) -> crate::catalogue::Entry {
    cx.update(|cx| {
        let merged = crate::catalogue::merged(&scene.ws.read(cx).config);
        merged.entries.iter().find(|entry| entry.name == name).cloned().unwrap_or_else(|| panic!("{name} is in the catalogue"))
    })
}

fn key_of(name: &str) -> &'static str {
    crate::vendors::by_name(name).unwrap_or_else(|| panic!("{name} is a card")).spec().key
}

#[gpui_kit::test]
fn a_model_of_another_agents_tab_goes_on_in_the_same_pane_with_the_old_messages_above_the_note(cx: &mut TestAppContext) {
    let _store = no_accounts("model-tabs-same-pane");
    let scene = at_its_limit(cx, "model-tabs-same-pane", "Claude Code", &THREE, false, true);
    crate::small_jobs::seen(key_of("Codex"), vec![("gpt-6.1".to_string(), "GPT-6.1".to_string()), ("gpt-6.1-mini".to_string(), "GPT-6.1 Mini".to_string())]);
    let codex = entry_of(cx, &scene, "Codex").id;
    ask(cx, &scene, ChatEvent::PickAgentModel { id: codex, model: Some("gpt-6.1-mini".into()), alt: false });
    let (_, rows) = thread_now(cx, &scene);
    let first = rows.iter().position(|item| matches!(item, Item::User { text, .. } if text == "Now the tests"));
    let note = rows.iter().position(|item| matches!(item, Item::Note { text, bad: false } if text.starts_with("Continued with Codex")));
    assert!(first.is_some(), "the old messages are not lost: {rows:?}");
    assert!(note.is_some(), "the quiet note says where the Thread went on: {rows:?}");
    assert!(first < note, "the old messages are above the note: {rows:?}");
    assert_eq!(cx.update(|cx| scene.ws.read(cx).panes.len()), 1, "in the pane it was in: no pane and no tab is added");
}

#[gpui_kit::test]
fn the_model_goes_along_only_where_the_agent_listed_that_very_value(cx: &mut TestAppContext) {
    let _store = no_accounts("model-tabs-carry");
    let scene = at_its_limit(cx, "model-tabs-carry", "Claude Code", &THREE, false, true);
    let (codex, gemini) = (entry_of(cx, &scene, "Codex"), entry_of(cx, &scene, "Gemini CLI"));
    crate::small_jobs::seen(key_of("Codex"), vec![("gpt-6.1".to_string(), "GPT-6.1".to_string()), ("gpt-6.1-mini".to_string(), "GPT-6.1 Mini".to_string())]);
    assert!(model_goes_along(&codex, "gpt-6.1-mini"), "a value that Codex listed goes along");
    assert!(!model_goes_along(&codex, "gpt-9"), "a value it did not list never goes on a line: a stale one would end the new Thread at its start");
    assert!(!model_goes_along(&codex, "GPT-6.1 Mini"), "the value, not the name, is what the agent is asked for");
    assert!(!model_goes_along(&gemini, "gemini-x"), "an agent whose models the window never saw starts at its own default");
    let line = codex.start_line_with_model("gpt-6.1-mini");
    assert!(line.contains(" --model gpt-6.1-mini -- "), "the line asks for the model before the agent's own command: {line}");
    assert!(line.starts_with("\"$CURSIO_BIN\" acp --name \"Codex\""), "and it is the line that the palette starts the agent with: {line}");
    assert_eq!(codex.start_line(), line.replace(" --model gpt-6.1-mini", ""), "nothing else of the line changes");
}

#[gpui_kit::test]
fn the_model_of_opencodes_tab_goes_along_whichever_line_its_program_is_of(cx: &mut TestAppContext) {
    use crate::testkit::vendors::opencode::forced;
    use crate::vendors::opencode::Line;
    let _store = no_accounts("model-tabs-opencode-lines");
    // The scene's catalogue is the agents it is given and nothing else (`THREE` has no OpenCode in it).
    let agents = [("Claude Code", crate::testkit::PROGRAM_HERE), ("OpenCode", crate::testkit::PROGRAM_HERE)];
    let scene = at_its_limit(cx, "model-tabs-opencode-lines", "Claude Code", &agents, false, true);
    let opencode = entry_of(cx, &scene, "OpenCode");
    let custom = "llm-platform/tensorzero::function_name::frontier";
    crate::small_jobs::seen(key_of("OpenCode"), vec![(custom.to_string(), "llm-platform/Frontier".to_string()), ("anthropic/claude-sonnet-4-5".to_string(), "Claude Sonnet 4.5".to_string())]);
    // The line is a Thread's, which asks for the model by `cursio acp --model`: that OpenCode 2's own screen has no `--model` is no business of it.
    for line in [Line::One, Line::Two] {
        let _line = forced(line);
        assert!(model_goes_along(&opencode, custom), "{line:?}: a model that OpenCode listed goes along to its Thread");
        assert!(model_goes_along(&opencode, "anthropic/claude-sonnet-4-5"), "{line:?}");
        assert!(!model_goes_along(&opencode, "llm-platform/not-listed"), "{line:?}: one that it did not list never goes on a line");
    }
    let line = opencode.start_line_with_model(custom);
    assert!(line.contains(&format!(" --model {custom} -- ")), "the Thread's line asks for the id whole: {line}");
}

#[gpui_kit::test]
fn a_model_with_a_space_or_a_quote_is_one_word_on_the_line(cx: &mut TestAppContext) {
    let _store = no_accounts("model-tabs-quote");
    let scene = at_its_limit(cx, "model-tabs-quote", "Claude Code", &THREE, false, true);
    let codex = entry_of(cx, &scene, "Codex");
    let line = codex.start_line_with_model("it's a model; rm -rf x");
    let at = line.find(" --model ").expect("the flag is on the line");
    let rest = &line[at + " --model ".len()..];
    let (word, tail) = rest.split_at(rest.find(" -- ").expect("the agent's own command follows"));
    assert!(word.starts_with('\'') || word.starts_with('"'), "a model with spaces and a quote is quoted as one word: {word}");
    assert!(tail.starts_with(" -- "), "{tail}");
}

/// What the Thread in the only pane wishes of its first menu.
fn wish_of(cx: &mut TestAppContext, scene: &Scene) -> crate::chat_ui::agent_tabs::Wish {
    cx.update(|cx| thread_of_the_tab(scene, cx).read(cx).model_menu_wish())
}

#[gpui_kit::test]
fn a_row_that_carried_a_model_leaves_nothing_to_choose_and_the_menu_does_not_open_by_itself(cx: &mut TestAppContext) {
    let _store = no_accounts("model-tabs-wish-carried");
    let scene = at_its_limit(cx, "model-tabs-wish-carried", "Claude Code", &THREE, false, true);
    crate::small_jobs::seen(key_of("Codex"), vec![("gpt-6.1".to_string(), "GPT-6.1".to_string()), ("gpt-6.1-mini".to_string(), "GPT-6.1 Mini".to_string())]);
    let codex = entry_of(cx, &scene, "Codex").id;
    // A model that the card can start the agent with and the window saw listed goes on the line: nothing is left to choose.
    ask(cx, &scene, ChatEvent::PickAgentModel { id: codex, model: Some("gpt-6.1-mini".into()), alt: false });
    assert_eq!(wish_of(cx, &scene), crate::chat_ui::agent_tabs::Wish::Idle, "a carried model leaves nothing to choose: the menu does not open by itself");
}

#[gpui_kit::test]
fn the_row_that_goes_on_with_an_agent_that_listed_none_asks_for_the_new_threads_first_menu(cx: &mut TestAppContext) {
    let _store = no_accounts("model-tabs-wish-none");
    let scene = at_its_limit(cx, "model-tabs-wish-none", "Claude Code", &THREE, false, true);
    let codex = entry_of(cx, &scene, "Codex").id;
    // The agent starts at its own default: the model is for the person to choose, in the new Thread's first menu, which opens by itself once its chip is drawn.
    ask(cx, &scene, ChatEvent::PickAgentModel { id: codex, model: None, alt: false });
    assert!(
        matches!(wish_of(cx, &scene), crate::chat_ui::agent_tabs::Wish::Asked(_)),
        "a row with no model asks for the first menu of the new Thread: {:?}",
        wish_of(cx, &scene)
    );
}

/// What an agent that is up says of itself in these tests: hello, ready, and the model it starts with and the one other that it has (the order of `fork_carry_window_tests::comes_up`).
fn up_with_two_models(cwd: &str, session: &str) -> [Event; 3] {
    let choose = |value: &str, name: &str| Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() };
    let model = Setting { id: "model".into(), name: "Model".into(), category: "model".into(), current: "auto".into(), choices: vec![choose("auto", "Auto"), choose("pro", "Pro")], note: String::new() };
    [Event::Reset, Event::Settings { items: vec![model] }, Event::Hello { who: "Codex".into(), cwd: cwd.into(), ready: true, session: Some(session.into()) }]
}

#[gpui_kit::test]
fn the_first_menu_that_the_switch_wished_is_open_once_the_new_agent_is_up_and_its_chip_is_drawn(cx: &mut TestAppContext) {
    let _store = no_accounts("model-tabs-wish-opens");
    let scene = at_its_limit(cx, "model-tabs-wish-opens", "Claude Code", &THREE, false, true);
    let codex = entry_of(cx, &scene, "Codex").id;
    ask(cx, &scene, ChatEvent::PickAgentModel { id: codex, model: None, alt: false });
    assert!(matches!(wish_of(cx, &scene), crate::chat_ui::agent_tabs::Wish::Asked(_)), "the switch asked for the first menu: {:?}", wish_of(cx, &scene));
    let (pane, _) = thread_now(cx, &scene);
    let cwd = scene._home.project().to_string_lossy().into_owned();
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&up_with_two_models(&cwd, "model-tabs-wish-opens-codex"), cx));
    });
    let before = wish_of(cx, &scene);
    let seen = controls(cx, &scene);
    let after = wish_of(cx, &scene);
    let draft = cx.update(|cx| thread_of_the_tab(&scene, cx).read(cx).has_draft(cx));
    assert!(seen.contains("chat-setting-model:"), "the new agent said what it has, so the chip of its model is drawn:\n{seen}");
    assert!(
        seen.contains("chat-model-menu:"),
        "no model went along, so the first menu of the new Thread opens by itself at the chip's first draw (the wish was {before:?} before the draw and is {after:?} after it; a draft: {draft}):\n{seen}"
    );
}
