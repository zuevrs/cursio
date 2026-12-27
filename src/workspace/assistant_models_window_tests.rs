//! The two model lines of the assistant sheet (`More options`) in a real window of GPUI's test platform: each opens a list of what the window knows of the models of its own part's agent (the one it
//! talks with, and the one that does its work), starts nothing to know more, and writes what is picked, the agent's own choice, or an id that was typed; a model that is saved and that no list has
//! is neither dropped nor rewritten by a change that did not touch it. No agent is started (`NoProgramsOnPath`), and the lists are what a Thread of an agent would have told (`small_jobs::seen`).

use super::assistants_tests::{changed, counts, found_agents, project_folder, scene, with};
use super::popover_kit::{arrived, click, drawn};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistants::record::{Draft, Seat};
use crate::projects::Recents;
use crate::testkit::assistants::of_project;
use gpui_kit::{AnyWindowHandle, Keystroke, TestAppContext};

// A number that no other test gives a pane.
const BASE: PaneId = 9803;

fn listing(models: &[(&str, &str)]) -> Vec<(String, String)> {
    models.iter().map(|(value, name)| (value.to_string(), name.to_string())).collect()
}

fn seat_with(agent: &str, model: &str) -> Seat {
    Seat { agent: agent.to_string(), model: Some(model.to_string()) }
}

fn press_key(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &'static str) {
    handle.update(cx, |_, window, cx| window.dispatch_keystroke(Keystroke::parse(key).expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
}

/// Words typed where the keyboard is in the sheet (what the `type` step of a script does).
fn type_in_sheet(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, text: &str) {
    let text = text.to_string();
    let heard = with(cx, handle, ws, |ws, window, cx| ws.assistant_sheet_type(&text, window, cx));
    assert!(heard, "the keyboard is in a field of the sheet");
    cx.run_until_parked();
}

/// What the sheet holds for the two models: `(talks, works)`.
fn held(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(String, String)> {
    ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().map(|sheet| (sheet.fields.model.clone(), sheet.fields.works_model.clone())))
}

/// The rows that a list drew, by the part of their names after the line's: `own`, `row-N`, `typed` (the card is `list`).
fn rows_of(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &str) -> Vec<String> {
    let prefix = format!("{line}-");
    drawn(cx, handle, &prefix).into_iter().filter_map(|name| name.strip_prefix(&prefix).map(str::to_string)).filter(|name| name != "list").collect()
}

#[gpui_kit::test]
fn each_model_line_lists_what_its_own_agent_told_and_starts_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, _store) = scene(cx, "models-lists", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    crate::small_jobs::seen("claude", listing(&[("opus", "Opus 4.5"), ("sonnet", "Sonnet 4.5")]));
    crate::small_jobs::seen("codex", listing(&[("gpt-5", "GPT-5")]));
    found_agents(cx, &ws, &["claude", "codex"]);
    let root = project_folder("models-lists");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&root))));
    let before = counts(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    arrived(cx, handle, "assistant-sheet");
    with(cx, handle, &ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().expect("the sheet is open");
        sheet.fields.agent = "claude".to_string();
        sheet.fields.works_agent = "codex".to_string();
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-more");

    // What it talks with: the models that Claude listed, and the agent's own choice before them. The list of the other line is not there.
    click(cx, handle, "assistant-sheet", "assistant-sheet-model");
    assert_eq!(rows_of(cx, handle, "assistant-sheet-model"), ["own", "row-1", "row-2"], "the agent's own choice and the two models of Claude");
    assert!(drawn(cx, handle, "assistant-sheet-works-model-").is_empty(), "and only that list is open");

    // Esc puts the list away and no more: the sheet is still there.
    press_key(cx, handle, "escape");
    assert!(drawn(cx, handle, "assistant-sheet-model-").is_empty(), "the list is gone");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_some()), "and the sheet is not");

    // What does its work: the models that Codex listed, and none of Claude's.
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-model");
    assert_eq!(rows_of(cx, handle, "assistant-sheet-works-model"), ["own", "row-1"], "the agent's own choice and the one model of Codex");
    assert_eq!(held(cx, &ws), Some((String::new(), String::new())), "nothing is written by looking");

    // An agent that no Thread ever listed has no list: only its own choice, and no program is started to fill it.
    press_key(cx, handle, "escape");
    crate::testkit::small_jobs::forget("codex");
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-model");
    assert_eq!(rows_of(cx, handle, "assistant-sheet-works-model"), ["own"], "an agent with no list offers its own choice and an id to be typed");
    assert!(!crate::testkit::models_probe::reading("claude") && !crate::testkit::models_probe::reading("codex"), "no agent was asked for a list");
    assert_eq!(counts(cx, &ws), before, "and no Thread, tab or pane was made for one");
}

#[gpui_kit::test]
fn a_model_is_picked_with_the_keys_or_typed_and_the_choice_of_the_agent_is_a_pick(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, _store) = scene(cx, "models-picks", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    crate::small_jobs::seen("claude", listing(&[("opus", "Opus 4.5"), ("sonnet", "Sonnet 4.5"), ("haiku", "Haiku 4.5")]));
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("models-picks");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&root))));
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    arrived(cx, handle, "assistant-sheet");

    // The arrows and Return: the list opens on the agent's own choice, which is lit, and two presses of the down arrow come to the second model.
    click(cx, handle, "assistant-sheet", "assistant-sheet-model");
    press_key(cx, handle, "down");
    press_key(cx, handle, "down");
    press_key(cx, handle, "enter");
    assert_eq!(held(cx, &ws), Some(("sonnet".to_string(), String::new())), "Return took the row that the arrows were on");
    assert!(drawn(cx, handle, "assistant-sheet-model-").is_empty(), "and the list went away");

    // A word narrows the list and Return takes the first row that is left.
    click(cx, handle, "assistant-sheet", "assistant-sheet-model");
    type_in_sheet(cx, handle, &ws, "haik");
    assert!(!rows_of(cx, handle, "assistant-sheet-model").contains(&"typed".to_owned()));
    press_key(cx, handle, "enter");
    assert_eq!(held(cx, &ws), Some(("haiku".to_string(), String::new())));

    // A missing model cannot be selected by typing it again after the provider withdrew it.
    click(cx, handle, "assistant-sheet", "assistant-sheet-model");
    type_in_sheet(cx, handle, &ws, "withdrawn/provider-8");
    press_key(cx, handle, "enter");
    assert_eq!(held(cx, &ws), Some(("haiku".into(), String::new())));

    // With no authoritative list a custom route can still be handed to the adapter.
    crate::testkit::small_jobs::forget("claude");
    // An id that no list has: typed, offered as the id to use, and taken as it was written. MENDED TO THE NEW FACT: the line of the model that does its work is shown once a person has said that another
    // agent or model does it; an assistant has one pair of agent and model until then.
    assert!(drawn(cx, handle, "assistant-sheet-works-model").is_empty(), "the model for the work is not on the sheet until a person asks for another");
    click(cx, handle, "assistant-sheet", "assistant-sheet-more");
    click(cx, handle, "assistant-sheet", "assistant-sheet-executor");
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-model");
    type_in_sheet(cx, handle, &ws, "my-gateway/x-1");
    assert_eq!(rows_of(cx, handle, "assistant-sheet-works-model"), ["typed"], "nothing is found, and the id is offered");
    press_key(cx, handle, "enter");
    assert_eq!(held(cx, &ws), Some(("haiku".to_string(), "my-gateway/x-1".to_string())), "both are as they were picked and typed");

    // The agent's own choice is a pick: it writes no model, and the other line is as it was.
    click(cx, handle, "assistant-sheet", "assistant-sheet-model");
    click(cx, handle, "assistant-sheet", "assistant-sheet-model-own");
    assert_eq!(held(cx, &ws), Some((String::new(), "my-gateway/x-1".to_string())), "the agent's own choice is no model at all");

    // A list that is opened and put away with Esc writes nothing.
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-model");
    press_key(cx, handle, "escape");
    assert_eq!(held(cx, &ws), Some((String::new(), "my-gateway/x-1".to_string())), "a list that is put away with Esc changes nothing");
}

#[test]
fn a_conversation_agent_needs_a_confined_mode_before_it_can_take_work() {
    use super::assistant_sheet::offers_work;
    assert!(offers_work("codex") && offers_work("claude"));
    assert!(!offers_work("pi"), "no approval step");
    assert!(!offers_work("no-such-agent"), "no card");
}

#[gpui_kit::test]
fn an_unavailable_specialist_stays_on_its_owner_but_is_never_chosen_for_a_new_one(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "models-held", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["pi", "codex"]);
    let root = project_folder("models-held");
    let draft = Draft { talks: seat_with("pi", "talk"), works: Some(seat_with("pi", "work")), ..of_project("Kit", &root.to_string_lossy()) };
    let id = store.create(draft).expect("made");
    changed(cx, &ws);
    let before = counts(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
    arrived(cx, handle, "assistant-sheet");
    assert!(drawn(cx, handle, "assistant-sheet-works-pi").is_empty());
    assert!(drawn(cx, handle, "assistant-sheet-works-same").is_empty(), "the conversation agent is no exception");
    assert!(drawn(cx, handle, "assistant-sheet-works-model").is_empty());
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()));
    assert_eq!(store.read().get(&id).unwrap().works, Some(seat_with("pi", "work")));

    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet_like(id.clone(), window, cx));
    arrived(cx, handle, "assistant-sheet");
    type_in_sheet(cx, handle, &ws, "Ada");
    // Copies never inherit the example's Project. Choose one so that only the specialist can stop this save.
    with(cx, handle, &ws, |ws, window, cx| {
        ws.assistants.sheet.as_mut().unwrap().fields.folders = vec![project_folder("models-copy")];
        ws.save_assistant_sheet(window, cx);
    });
    assert_eq!(store.read().active().count(), 1, "the copy still needs a compatible specialist");
    press_key(cx, handle, "right");
    assert_eq!(ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().unwrap().fields.works_agent.clone()), "codex");
    press_key(cx, handle, "left");
    assert_eq!(ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().unwrap().fields.works_agent.clone()), "codex", "the arrows cannot bring back pi");
    assert_eq!(held(cx, &ws), Some(("talk".into(), String::new())));
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    assert_eq!(counts(cx, &ws), before);
}

#[gpui_kit::test]
fn choosing_another_agent_never_gives_it_the_previous_agents_model(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "models-switch", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude", "codex"]);
    let root = project_folder("models-switch");
    let draft = Draft { talks: seat_with("claude", "opus"), works: Some(seat_with("codex", "custom/gpt")), ..of_project("Kit", &root.to_string_lossy()) };
    let id = store.create(draft).expect("made");
    changed(cx, &ws);
    let before = counts(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
    arrived(cx, handle, "assistant-sheet");
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-same");
    assert_eq!(held(cx, &ws), Some(("opus".into(), String::new())), "Claude cannot inherit the Codex model");
    click(cx, handle, "assistant-sheet", "assistant-sheet-agent");
    click(cx, handle, "assistant-sheet", "assistant-sheet-agent-codex");
    assert_eq!(held(cx, &ws), Some((String::new(), "custom/gpt".into())), "same follows the conversation agent, each part with its own choice");
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-claude");
    assert_eq!(held(cx, &ws), Some((String::new(), String::new())), "choosing Claude to work does not choose its conversation model");
    press_key(cx, handle, "left");
    press_key(cx, handle, "left");
    assert_eq!(held(cx, &ws), Some((String::new(), "custom/gpt".into())), "back to the same agent with the keys");
    with(cx, handle, &ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    let kept = store.read();
    let one = kept.get(&id).expect("kept");
    assert_eq!(one.talks, Seat { agent: "codex".into(), model: None });
    assert_eq!(one.works, Some(seat_with("codex", "custom/gpt")));
    assert_eq!(counts(cx, &ws), before, "the sheet did not open a Thread");
}

#[gpui_kit::test]
fn a_saved_model_that_no_list_has_stays_as_it_was_written_until_the_person_picks_another(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "models-kept", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    crate::small_jobs::seen("claude", listing(&[("opus", "Opus 4.5"), ("sonnet", "Sonnet 4.5")]));
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("models-kept");
    let draft = Draft { talks: seat_with("claude", "retired-model"), works: Some(seat_with("claude", "my-gateway/x-1")), ..of_project("Kit", &root.to_string_lossy()) };
    let id = store.create(draft).expect("made");
    changed(cx, &ws);

    // A change that touches neither model leaves both as they were written, though no list has them.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
    arrived(cx, handle, "assistant-sheet");
    assert_eq!(held(cx, &ws), Some(("retired-model".to_string(), "my-gateway/x-1".to_string())), "the sheet holds what was saved");
    with(cx, handle, &ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()), "the change is saved");
    let kept = store.read();
    let one = kept.get(&id).expect("kept");
    assert_eq!(one.talks, seat_with("claude", "retired-model"), "the model it talks with is as it was written");
    assert_eq!(one.works, Some(seat_with("claude", "my-gateway/x-1")), "and so is the model that does its work");

    // The saved model is in the list, lit and said not to be in the list, among the models that are; a pick of another replaces it, and only it.
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
    arrived(cx, handle, "assistant-sheet");
    click(cx, handle, "assistant-sheet", "assistant-sheet-model");
    assert_eq!(rows_of(cx, handle, "assistant-sheet-model"), ["own", "row-1", "row-2", "row-3"], "its own choice, the saved model that no list has, and the two that Claude listed");
    click(cx, handle, "assistant-sheet", "assistant-sheet-model-row-3");
    assert_eq!(held(cx, &ws), Some(("sonnet".to_string(), "my-gateway/x-1".to_string())), "the pick replaced the model it talks with, and the other one is as it was");
    with(cx, handle, &ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    let kept = store.read();
    let one = kept.get(&id).expect("kept");
    assert_eq!(one.talks, seat_with("claude", "sonnet"));
    assert_eq!(one.works, Some(seat_with("claude", "my-gateway/x-1")), "the model that was not touched is still the one that was written");
}

#[gpui_kit::test]
fn retrying_a_folder_keeps_the_personal_draft_and_keyboard(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "folder-retry", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let first = project_folder("folder-first");
    let next = project_folder("folder-next");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&first))));
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    arrived(cx, handle, "assistant-sheet");
    type_in_sheet(cx, handle, &ws, "Mira");
    with(cx, handle, &ws, |ws, _, _| {
        let fields = &mut ws.assistants.sheet.as_mut().unwrap().fields;
        assert!(fields.folders.is_empty());
        fields.model = "custom/talk".into();
        fields.works_model = "custom/work".into();
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-0");
    let draft = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().unwrap().fields.clone());
    let before = draft(cx);
    assert_eq!(before.name, "Mira");
    assert_eq!(before.folders, [first.clone()]);
    for (step, answer) in [None, Some(first.join("missing")), None, Some(next.clone())].into_iter().enumerate() {
        press_key(cx, handle, "enter");
        press_key(cx, handle, "end");
        press_key(cx, handle, "enter");
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(move |_| answer.clone().map(|path| vec![path]));
        cx.run_until_parked();
        assert!(drawn(cx, handle, "assistant-sheet-folder-").is_empty());
        if step < 3 {
            assert_eq!(draft(cx), before);
        }
    }
    let mut expected = before;
    expected.folders = vec![next];
    assert_eq!(draft(cx), expected);
    assert!(store.read().all().is_empty());
}

#[gpui_kit::test]
fn attaching_twice_keeps_the_first_grant_and_both_models_on_the_right_assistant(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "personal-attach", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude", "codex"]);
    let first = project_folder("attach-first");
    let other = project_folder("attach-other");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[first.clone(), other.clone()])));
    let id = store.create(Draft {
        talks: seat_with("claude", "custom/talk"),
        works: Some(seat_with("codex", "custom/work")),
        allowed: of_project("Mira", &first.to_string_lossy()).allowed,
        ..crate::testkit::assistants::personal("Mira")
    }).unwrap();
    let second = store.create(crate::testkit::assistants::personal("Rae")).unwrap();
    changed(cx, &ws);
    let unchanged = store.read().get(&second).cloned();
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
    arrived(cx, handle, "assistant-sheet");
    for _ in 0..2 {
        click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
        // The last row may be outside the viewport once more Projects are listed.
        press_key(cx, handle, "end");
        click(cx, handle, "assistant-sheet", "assistant-sheet-folder-other");
        assert!(cx.did_prompt_for_paths());
        let answer = other.clone();
        cx.simulate_path_prompt_response(move |_| Some(vec![answer.clone()]));
        cx.run_until_parked();
        assert_eq!(ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().unwrap().fields.folders.clone()), [first.clone(), other.clone()]);
    }
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-none");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().unwrap().fields.folders.is_empty()));
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
    arrived(cx, handle, "assistant-sheet");
    assert_eq!(ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().unwrap().fields.folders.clone()), [first.clone()]);
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    press_key(cx, handle, "end");
    press_key(cx, handle, "enter");
    assert!(cx.did_prompt_for_paths());
    let answer = other.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![answer.clone()]));
    cx.run_until_parked();
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()));
    let kept = store.read();
    let one = kept.get(&id).unwrap();
    assert_eq!(one.talks, seat_with("claude", "custom/talk"));
    assert_eq!(one.works, Some(seat_with("codex", "custom/work")));
    assert_eq!(one.allowed.len(), 2);
    for folder in [first, other] {
        assert!(one.allowed.iter().any(|grant| std::path::Path::new(&grant.root) == folder));
    }
    assert_eq!(kept.get(&second), unchanged.as_ref());
}

#[gpui_kit::test]
fn the_saved_worker_retries_the_same_card_after_a_list_change(cx: &mut TestAppContext) {
    use crate::chat_ui::DelegateAct;
    use crate::assistant_tasks::record::Access;
    use crate::wire::AgentState;
    use super::assistants_tests::claude_thread;
    use super::delegate::{Proposal, Proposed};

    let _no_path = NoProgramsOnPath::new();
    let (opened, _original) = scene(cx, "model-retry", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let root = project_folder("model-retry");
    found_agents(cx, &ws, &["claude", "codex"]);
    with(cx, handle, &ws, |ws, _, _| ws.delegate_on_records_for_test());
    claude_thread(cx, &ws, BASE, &root, "review-session", AgentState::Working);
    with(cx, handle, &ws, |ws, _, cx| ws.assistant_thread_for_test(BASE, "Review", &root, None, cx));
    changed(cx, &ws);
    let store = ws.read_with(cx, |ws, _| ws.assistants.store.clone());
    let id = store.read().active().next().unwrap().id.clone();
    let work = "west/review";
    crate::small_jobs::seen("claude", listing(&[("east/chat", "Chat")]));
    crate::small_jobs::seen("codex", listing(&[(work, "Review")]));
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
    arrived(cx, handle, "assistant-sheet");
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-same");
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-codex");
    for line in ["assistant-sheet-model", "assistant-sheet-works-model"] {
        click(cx, handle, "assistant-sheet", line);
        press_key(cx, handle, "down");
        press_key(cx, handle, "enter");
    }
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let stored = store.read();
    let bot = stored.get(&id).unwrap();
    assert_eq!(bot.talks, seat_with("claude", "east/chat"));
    assert_eq!(bot.works, Some(seat_with("codex", work)));
    let ask = Proposal {
        title: "Inspect exports".into(), statement: "Identify the public entry points.".into(),
        passages: vec![], files: vec![], access: Access::Read, folder: Some(root), press: None, spoken: false,
    };
    let asked = with(cx, handle, &ws, |ws, window, cx| ws.delegate_propose(BASE, ask, window, cx)).unwrap();
    let Proposed::Asked { op } = asked else { panic!("expected confirmation") };
    crate::testkit::steps::settle(cx, handle);
    let approve = |cx: &mut TestAppContext| {
        with(cx, handle, &ws, |ws, window, cx| {
            let cards = ws.delegation_of(BASE, cx);
            let one = cards.offers.iter().find(|one| one.op == op).expect("pending offer");
            let act = DelegateAct::Approve { key: one.key.clone(), op: op.clone(), digest: one.digest.clone() };
            ws.delegate_event(BASE, act, window, cx);
        });
        crate::testkit::steps::settle(cx, handle);
        crate::testkit::steps::settle(cx, handle);
    };
    let task = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.delegate_tasks_for_test());
    let saved = task(cx).pop().expect("a durable operation");
    // First send may race the write of the native child. The conversation
    // and another project must stay out of reach, even with a valid card.
    ws.read_with(cx, |ws, _| {
        use super::assistant_toolbox::worker;
        let book = ws.delegate.stores.tasks.read();
        let people = store.read();
        let here = std::path::Path::new(&saved.folder);
        assert!(worker::location(&saved, here));
        assert!(!worker::location(&saved, &here.join("elsewhere")));
        assert!(!worker::exclusive(&saved, &saved.caller.thread, &people, &book));
        assert!(worker::exclusive(&saved, "new-session", &people, &book));
    });
    let recheck = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.recheck_executor(&saved.owner, &saved.executor));
    assert!(recheck(cx).is_ok());
    // Both models are available. An edit during the worker's wait still
    // invalidates its queued selection, even with the same provider.
    crate::small_jobs::seen("codex", listing(&[(work, "Review"), ("west/plan", "Plan")]));
    let change = |seat| {
        let revision = store.read().get(&id).unwrap().revision;
        store.edit(&id, revision, crate::assistants::lifecycle::Edit {
            role: None, talks: None, works: Some(Some(seat)),
        }).unwrap();
    };
    change(seat_with("codex", "west/plan"));
    assert!(recheck(cx).is_err());
    change(seat_with("codex", work));
    assert!(recheck(cx).is_ok());
    with(cx, handle, &ws, |ws, _, _| {
        ws.delegate.health = Some(crate::testkit::assistants::health("codex", crate::agents_health::Found::default()));
    });
    assert!(recheck(cx).is_err());
    approve(cx);
    assert_eq!(task(cx)[0].phase, crate::assistant_tasks::phase::Phase::Proposed);
    with(cx, handle, &ws, |ws, _, _| {
        // The second window has the files and the test doors, but none of
        // the transient preview edits or cached cards of the first window.
        let stores = ws.delegate.stores.clone();
        let mut reopened = super::delegate::Delegate::new(stores.people.clone());
        reopened.stores = stores;
        reopened.doors = ws.delegate.doors.clone();
        reopened.health = Some(crate::testkit::assistants::health("codex", crate::testkit::assistants::signed_in()));
        ws.delegate = reopened;
    });
    crate::small_jobs::seen("codex", listing(&[("east/review", "Review")]));
    crate::small_jobs::seen("claude", listing(&[(work, "Review")]));
    approve(cx);
    assert!(recheck(cx).is_err());
    approve(cx);
    assert_eq!(task(cx)[0].phase, crate::assistant_tasks::phase::Phase::Proposed);
    let grants = ws.read_with(cx, |ws, _| ws.delegate_grants_for_test());
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].state, crate::assistant_grants::record::State::Offered);
    crate::small_jobs::seen("codex", listing(&[(work, "Review")]));
    approve(cx);
    assert!(recheck(cx).is_ok());
    let tasks = task(cx);
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].id.as_str(), op.as_str());
    ws.read_with(cx, |ws, _| {
        use super::assistant_toolbox::worker;
        let book = ws.delegate.stores.tasks.read();
        let people = store.read();
        let running = book.get(&saved.id).unwrap();
        let native = &running.child.as_ref().unwrap().native;
        assert!(worker::exclusive(running, native, &people, &book));
        assert!(!worker::exclusive(running, &format!("{native}-other"), &people, &book));
        assert_eq!(people.get(&id).unwrap().talks, bot.talks);
    });
    assert!(tasks[0].child.is_some());
    assert_eq!(tasks[0].executor.agent, "codex");
    assert_eq!(tasks[0].executor.model.as_deref(), Some(work));
    assert_eq!(store.read().get(&id).unwrap().works, bot.works);
}

#[gpui_kit::test]
fn refreshing_a_worker_menu_cannot_redirect_return_or_clear_a_saved_choice(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "model-refresh", &[(BASE, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude", "codex"]);
    let root = project_folder("model-refresh");
    let talks = seat_with("claude", "north/chat");
    let works = seat_with("codex", "west/fast");
    let draft = Draft { talks: talks.clone(), works: Some(works.clone()), ..of_project("Review", &root.to_string_lossy()) };
    let id = store.create(draft).unwrap();
    changed(cx, &ws);
    let open = |cx: &mut TestAppContext| {
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
        arrived(cx, handle, "assistant-sheet");
        click(cx, handle, "assistant-sheet", "assistant-sheet-works-model");
    };
    crate::small_jobs::seen("codex", listing(&[("west/fast", "Fast"), ("east/fast", "Fast")]));
    open(cx);
    crate::small_jobs::seen("codex", listing(&[("east/fast", "Fast")]));
    press_key(cx, handle, "enter");
    assert_eq!(held(cx, &ws), Some(("north/chat".into(), "west/fast".into())));
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-model");
    // Opening again with no live match must not select the agent default.
    press_key(cx, handle, "enter");
    assert_eq!(held(cx, &ws), Some(("north/chat".into(), "west/fast".into())));
    click(cx, handle, "assistant-sheet", "assistant-sheet-works-model");
    type_in_sheet(cx, handle, &ws, "east/fast");
    crate::small_jobs::seen("codex", listing(&[("west/fast", "Fast"), ("east/fast", "Fast")]));
    press_key(cx, handle, "enter");
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    let saved = store.read();
    let one = saved.get(&id).unwrap();
    assert_eq!(one.talks, talks);
    assert_eq!(one.works, Some(seat_with("codex", "east/fast")));
    open(cx);
    press_key(cx, handle, "enter");
    assert_eq!(held(cx, &ws), Some(("north/chat".into(), "east/fast".into())));
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
}
