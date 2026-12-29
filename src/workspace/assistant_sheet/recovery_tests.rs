use super::*;
use super::super::assistants_tests::{found_agents, project_folder, scene, with};
use super::super::popover_kit::{arrived, click};
use super::super::profile_tab::NoProgramsOnPath;
use crate::projects::Recents;
use gpui_kit::{AnyWindowHandle, Keystroke, TestAppContext};

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &'static str) {
    handle.update(cx, |_, window, cx| window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx)).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn cancel_previews_retry_and_reopen_from_the_sidebar(cx: &mut TestAppContext) {
    let _no_programs = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "sheet-preview", &[(9876, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude", "codex"]);
    let root = project_folder("preview");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&root))));
    let fields = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().unwrap().fields.clone());
    arrived(cx, handle, "side-assistants-new");
    click(cx, handle, "side-assistants", "side-assistants-new");
    arrived(cx, handle, "assistant-sheet");
    let original = fields(cx);
    assert!(original.folders.is_empty());
    assert_eq!(original.reach, Reach::Personal);
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    press(cx, handle, "down");
    assert_eq!(fields(cx).folders, [root.clone()]);
    press(cx, handle, "escape");
    assert_eq!(fields(cx), original);
    press(cx, handle, "enter");
    press(cx, handle, "down");
    press(cx, handle, "enter");
    assert_eq!(fields(cx).folders, [root.clone()]);
    press(cx, handle, "enter");
    press(cx, handle, "up");
    press(cx, handle, "end");
    press(cx, handle, "enter");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert_eq!(fields(cx).folders, [root.clone()]);
    // A native dialog may finish after the person has changed scope and
    // selected a listed Project. Its error must not steal focus either.
    let browse = |cx: &mut TestAppContext| {
        click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
        press(cx, handle, "end");
        press(cx, handle, "enter");
        assert!(cx.did_prompt_for_paths());
    };
    browse(cx);
    click(cx, handle, "assistant-sheet", "assistant-sheet-project");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-0");
    cx.simulate_path_prompt_response(|_| Some(vec![project_folder("late")]));
    cx.run_until_parked();
    assert_eq!(fields(cx).folders, [root.clone()]);
    assert_eq!(fields(cx).reach, Reach::Project);
    browse(cx);
    cx.simulate_path_prompt_response(|_| Some(vec![root.join("missing")]));
    cx.run_until_parked();
    assert_eq!(fields(cx).folders, [root]);
    ws.read_with(cx, |ws, _| assert_eq!(ws.assistants.sheet.as_ref().unwrap().refused, Some(Stop::Projects)));
    click(cx, handle, "assistant-sheet", "assistant-sheet-personal");
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-none");
    assert_eq!(fields(cx), original);
    click(cx, handle, "assistant-sheet", "assistant-sheet-agent");
    press(cx, handle, "down");
    press(cx, handle, "escape");
    assert_eq!(fields(cx).agent, original.agent);
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    assert!(with(cx, handle, &ws, |ws, window, cx| ws.assistant_sheet_type("Echo", window, cx)));
    cx.run_until_parked();
    assert_eq!(fields(cx).name, "Echo");
    press(cx, handle, "escape");
    assert!(store.read().active().next().is_none());
    arrived(cx, handle, "side-assistants-new");
    click(cx, handle, "side-assistants", "side-assistants-new");
    arrived(cx, handle, "assistant-sheet");
    assert_eq!(fields(cx), original);
    press(cx, handle, "escape");
}

#[gpui_kit::test]
fn an_edit_keeps_advanced_fields_on_a_refusal_and_opens_them_on_the_next_edit(cx: &mut TestAppContext) {
    let _no_programs = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "sheet-reopen", &[(9877, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude", "codex"]);
    let root = project_folder("preferences");
    let mut fields = Fields::empty(Reach::Personal, Some(root));
    fields.name = "Reed".into();
    fields.agent = "claude".into();
    fields.model = "custom/a".into();
    fields.conversation_rules = "one".into();
    fields.works_agent = "codex".into();
    fields.works_model = "custom/b".into();
    let id = logic::save(&store, &Which::New, &fields, "").unwrap();
    let open = |cx: &mut TestAppContext| {
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
        arrived(cx, handle, "assistant-sheet");
    };
    open(cx);
    with(cx, handle, &ws, |ws, window, cx| {
        let sheet = ws.assistants.sheet.as_ref().unwrap();
        assert!(sheet.more && sheet.shows_executor());
        assert_eq!(sheet.fields, fields);
        // A tab switch flushes the edit and keeps an invalid profile open for correction.
        ws.assistant_sheet_typed(Typed::Name, "a".repeat(121), window, cx);
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-access");
    with(cx, handle, &ws, |ws, window, cx| {
        let sheet = ws.assistants.sheet.as_ref().unwrap();
        assert_eq!(sheet.refused, Some(Stop::Name));
        assert!(sheet.name.read(cx).focus.is_focused(window));
        assert_eq!(Fields::of(store.read().get(&id).unwrap()), fields);
        ws.assistant_sheet_typed(Typed::Name, "Reed II".into(), window, cx);
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-access");
    fields.name = "Reed II".into();
    assert_eq!(Fields::of(store.read().get(&id).unwrap()), fields);
    click(cx, handle, "assistant-sheet", "assistant-sheet-general");
    with(cx, handle, &ws, |ws, window, cx| {
        ws.assistant_sheet_typed(Typed::Rules, "Review".into(), window, cx);
    });
    press(cx, handle, "escape");
    fields.conversation_rules = "Review".into();
    assert_eq!(Fields::of(store.read().get(&id).unwrap()), fields);
    open(cx);
    ws.read_with(cx, |ws, _| {
        let sheet = ws.assistants.sheet.as_ref().unwrap();
        assert!(sheet.more && sheet.shows_executor());
        assert_eq!(sheet.fields, fields);
    });
    press(cx, handle, "escape");
}

#[gpui_kit::test]
fn replacing_a_missing_agent_focuses_the_list_and_preserves_the_role(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "sheet-replace", &[(9878, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude", "codex"]);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.open_assistant_sheet(None, window, cx);
        let sheet = ws.assistants.sheet.as_mut().unwrap();
        sheet.choose_agent("removed-card");
        sheet.fields.model = "former/model".into();
        ws.assistant_sheet_go(Stop::Role, window, cx);
        assert!(ws.assistant_sheet_type("Review", window, cx));
    });
    cx.run_until_parked();
    arrived(cx, handle, "assistant-sheet-repair");
    click(cx, handle, "assistant-sheet", "assistant-sheet-repair");
    with(cx, handle, &ws, |ws, window, _| {
        let sheet = ws.assistants.sheet.as_ref().unwrap();
        assert_eq!(sheet.open, Some(Stop::Agent));
        assert!(sheet.focus.is_focused(window));
    });
    press(cx, handle, "down");
    press(cx, handle, "escape");
    ws.read_with(cx, |ws, _| {
        let sheet = ws.assistants.sheet.as_ref().unwrap();
        assert_eq!(sheet.fields.agent, "removed-card");
        assert_eq!(sheet.fields.model, "former/model");
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-repair");
    click(cx, handle, "assistant-sheet", "assistant-sheet-agent-codex");
    ws.read_with(cx, |ws, _| {
        let sheet = ws.assistants.sheet.as_ref().unwrap();
        assert_eq!(sheet.fields.agent, "codex");
        assert!(sheet.fields.model.is_empty());
        assert_eq!(sheet.fields.role, "Review");
    });
    press(cx, handle, "escape");
    assert!(store.read().active().next().is_none());
}

#[gpui_kit::test]
fn create_with_several_projects_retries_a_bad_picker_and_discards_the_set_on_cancel(cx: &mut TestAppContext) {
    let _no_programs = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "sheet-set", &[(3875, "draft")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["codex"]);
    let first = project_folder("amber");
    let second = project_folder("indigo");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&first))));
    arrived(cx, handle, "side-assistants-new");
    click(cx, handle, "side-assistants", "side-assistants-new");
    arrived(cx, handle, "assistant-sheet");
    let folders = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.assistants.sheet.as_ref().unwrap().fields.folders.clone());
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-multiple");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-0");
    let answer = |cx: &mut TestAppContext, paths: Vec<PathBuf>| {
        press(cx, handle, "end");
        press(cx, handle, "enter");
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(move |_| Some(paths.clone()));
        cx.run_until_parked();
    };
    // Multiple folders are valid now. A missing entry must still reject the whole set.
    answer(cx, vec![second.clone(), second.join("not-present")]);
    assert_eq!(folders(cx), [first.clone()]);
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    answer(cx, vec![first.clone(), second.clone()]);
    assert_eq!(folders(cx), [first.clone(), second.clone()]);
    click(cx, handle, "assistant-sheet", "assistant-sheet-project");
    assert_eq!(folders(cx), [first.clone()]);
    click(cx, handle, "assistant-sheet", "assistant-sheet-project-pick");
    click(cx, handle, "assistant-sheet", "assistant-sheet-folder-1");
    assert_eq!(folders(cx), [second.clone()]);
    click(cx, handle, "assistant-sheet", "assistant-sheet-personal");
    assert_eq!(folders(cx), [first, second]);
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    assert!(store.read().active().next().is_none());
}

#[gpui_kit::test]
fn a_kept_card_is_not_a_new_executor_and_cancel_drops_both_seats(cx: &mut TestAppContext) {
    let _no_programs = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "unavailable-work", &[(9741, "draft")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude", "codex"]);
    let alternate = project_folder("specialist");
    let mut fields = Fields::empty(Reach::Personal, Some(alternate));
    fields.name = "Beryl".into();
    fields.agent = "claude".into();
    fields.model = "talk/custom".into();
    fields.works_agent = "codex".into();
    fields.works_model = "work/custom".into();
    let id = logic::save(&store, &Which::New, &fields, "").unwrap();
    let open = |cx: &mut TestAppContext| {
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(Some(id.clone()), window, cx));
        arrived(cx, handle, "assistant-sheet");
    };
    open(cx);
    with(cx, handle, &ws, |ws, _, _| {
        let sheet = ws.assistants.sheet.as_mut().unwrap();
        sheet.choose_agent("codex");
        assert!(sheet.fields.model.is_empty());
        assert_eq!(sheet.fields.works_model, fields.works_model);
        sheet.set_executor(false);
        sheet.choose_agent("claude");
        sheet.set_executor(true);
        assert_eq!(sheet.fields, fields);
        sheet.fields.folders.clear();
        sheet.set_executor(false);
        sheet.choose_agent("codex");
    });
    click(cx, handle, "assistant-sheet", "assistant-sheet-cancel");
    open(cx);
    with(cx, handle, &ws, |ws, window, cx| {
        let retained = ws.assistant_agents_offered(&["missing-provider"]);
        let sheet = ws.assistants.sheet.as_mut().unwrap();
        assert_eq!(sheet.fields, fields);
        sheet.agents = retained;
        sheet.choose_agent("missing-provider");
        ws.save_assistant_sheet(window, cx);
        let sheet = ws.assistants.sheet.as_mut().unwrap();
        assert_eq!(sheet.refused, Some(Stop::Agent));
        sheet.choose_agent(&fields.agent);
        sheet.fields.works_agent = "missing-provider".into();
        ws.save_assistant_sheet(window, cx);
        assert_eq!(ws.assistants.sheet.as_ref().unwrap().refused, Some(Stop::WorksAgent));
    });
    press(cx, handle, "escape");
    assert_eq!(Fields::of(store.read().get(&id).unwrap()), fields);
}
