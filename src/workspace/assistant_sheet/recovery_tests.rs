use super::*;
use super::super::assistants_tests::{found_agents, project_folder, scene, with};
use super::super::popover_kit::{arrived, click};
use super::super::profile_tab::NoProgramsOnPath;
use crate::projects::Recents;
use gpui_kit::{AnyWindowHandle, Keystroke, TestAppContext};

// Mock ordinary listed Projects on the test platform. Keep their real disk paths for grants.
thread_local! {
    static PROJECTS: std::cell::RefCell<std::collections::BTreeSet<PathBuf>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

pub(in crate::workspace) fn listed_project(path: &std::path::Path) {
    PROJECTS.with(|projects| projects.borrow_mut().insert(path.to_owned()));
}

pub(super) fn project_path(path: &std::path::Path) -> PathBuf {
    if PROJECTS.with(|projects| projects.borrow().contains(path)) {
        return path.ancestors().last().unwrap().join("Projects").join(path.file_name().unwrap());
    }
    path.to_owned()
}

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
    assert_eq!(fields(cx).folders, [root]);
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
        ws.assistant_sheet_go(Stop::Role, window, cx);
        assert!(ws.assistant_sheet_type(&"a".repeat(121), window, cx));
    });
    cx.run_until_parked();
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    with(cx, handle, &ws, |ws, window, cx| {
        let sheet = ws.assistants.sheet.as_ref().unwrap();
        assert_eq!(sheet.refused, Some(Stop::Role));
        assert!(sheet.role.read(cx).focus.is_focused(window));
        let role = sheet.role.clone();
        role.update(cx, |field, cx| field.clear(window, cx));
        assert!(ws.assistant_sheet_type("Review", window, cx));
    });
    cx.run_until_parked();
    click(cx, handle, "assistant-sheet", "assistant-sheet-save");
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()));
    fields.role = "Review".into();
    open(cx);
    ws.read_with(cx, |ws, _| {
        let sheet = ws.assistants.sheet.as_ref().unwrap();
        assert!(sheet.more && sheet.shows_executor());
        assert_eq!(sheet.fields, fields);
    });
    press(cx, handle, "escape");
}
