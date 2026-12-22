//! Changing a plugin with an agent, in the window (`workspace/plugin_change.rs`): the copy is made away from the window's thread, a new Thread opens with the draft for it on its line and nothing sent, the
//! original is as it was, and a plugin that is not there, a computer that is not this one and a second press change nothing. The Thread is the real one of a new Thread with a stand-in where the agent would be
//! (`NoProgramsOnPath`): no agent is started, and the plugins' folders are a scratch folder's, never the person's.

use super::profile_tab::NoProgramsOnPath;
use super::thread_scratch_tests::window_with;
use super::*;
use crate::plugin_customize::Places;
use crate::plugin_proto::{LUAU_SINCE, PluginSummary};
use crate::testkit::scratch::Scratch;
use gpui_kit::{Entity, TestAppContext};

/// The folders of a computer that has one plugin, `demo`, that is Luau code with no scene.
struct Folders {
    _root: Scratch,
    places: Places,
    original: PathBuf,
}

fn folders(name: &str) -> Folders {
    let root = Scratch::new(name);
    root.create();
    let places = Places { plugins_dir: root.join("plugins"), data_dir: root.join("data"), config_file: None, included: None };
    let original = places.plugins_dir.join("demo");
    std::fs::create_dir_all(&original).expect("the folder of the plugin");
    let manifest = format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\ndescription = \"A demo\"\nkind = \"luau\"\ncapabilities = [\"places\"]\n\n[engines]\ncursio = \"{LUAU_SINCE}\"\n");
    std::fs::write(original.join("plugin.toml"), manifest).expect("the manifest");
    std::fs::write(original.join("init.luau"), "print(\"loaded\")\n").expect("the code");
    Folders { _root: root, places, original }
}

impl Folders {
    /// What the original holds, as the person left it.
    fn original_files(&self) -> (String, String) {
        (std::fs::read_to_string(self.original.join("plugin.toml")).expect("the manifest"), std::fs::read_to_string(self.original.join("init.luau")).expect("the code"))
    }

    fn folders_in_plugins(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.places.plugins_dir).expect("the plugins' folder").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }
}

fn the_plugin_is_listed(cx: &mut TestAppContext, workspace: &Entity<Workspace>, at: &Folders) {
    let summary = PluginSummary { id: "demo".to_string(), name: "Demo".to_string(), dir: at.original.display().to_string(), ..PluginSummary::default() };
    workspace.update(cx, |ws, cx| ws.set_plugins(vec![summary], cx));
}

fn tabs_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    workspace.read_with(cx, |ws, _| ws.tabs.len())
}

/// The words on the line of the Thread that is in front, where there is a Thread.
fn draft_in_front(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let pane = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&pane).and_then(|held| held.chat.clone()).map(|chat| chat.read(cx).draft(cx))
    })
}

fn messages_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    workspace.read_with(cx, |ws, _| ws.plugin_state.toasts.shown().len())
}

#[gpui_kit::test]
fn a_change_makes_the_copy_and_leaves_the_draft_for_it_unsent_on_the_line_of_a_new_thread(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(false));
    let at = folders("window-change");
    the_plugin_is_listed(cx, &workspace, &at);
    let (tabs, before) = (tabs_of(cx, &workspace), at.original_files());

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.change_plugin_in(at.places.clone(), "demo", window, cx))).expect("the window is open");
    cx.run_until_parked();

    assert_eq!(at.folders_in_plugins(), ["demo", "demo-copy"], "the copy stands beside the original");
    assert_eq!(at.original_files(), before, "the original is as it was");
    assert_eq!(tabs_of(cx, &workspace), tabs + 1, "a new Thread opened");
    let draft = draft_in_front(cx, &workspace).expect("the Thread in front has its field");
    let copy = at.places.plugins_dir.join("demo-copy").display().to_string();
    assert!(draft.contains(&copy), "the draft names the copy: {draft}");
    // The copy's folder is the original's name and more (`demo-copy`): what is looked for is the original's path where the copy's is not.
    assert!(!draft.replace(&copy, "").contains(&at.original.display().to_string()), "and not the original: {draft}");
    assert!(draft.ends_with(' '), "it stops where the person's own words begin, and nothing was sent: {draft:?}");
    assert_eq!(messages_of(cx, &workspace), 1, "the window says it is ready");
}

#[gpui_kit::test]
fn where_no_agent_can_be_started_the_draft_waits_unsent_in_a_thread_that_opens_for_it(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(false));
    // The programs that the window found are taken away: no agent can be started from here.
    workspace.update(cx, |ws, _| ws.found.clear());
    let at = folders("window-no-agent");
    the_plugin_is_listed(cx, &workspace, &at);
    let (tabs, before) = (tabs_of(cx, &workspace), at.original_files());

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.change_plugin_in(at.places.clone(), "demo", window, cx))).expect("the window is open");
    cx.run_until_parked();

    assert_eq!(at.folders_in_plugins(), ["demo", "demo-copy"], "the copy is made whether or not an agent is here");
    assert_eq!(at.original_files(), before, "the original is as it was");
    assert_eq!(tabs_of(cx, &workspace), tabs + 1, "a Thread opened, with no agent in it, and not a word went to another Thread");
    let draft = draft_in_front(cx, &workspace).expect("that Thread has its field");
    let copy = at.places.plugins_dir.join("demo-copy").display().to_string();
    assert!(draft.contains(&copy), "the draft waits there, unsent: {draft}");
    assert!(draft.ends_with(' '), "it stops where the person's own words begin: {draft:?}");
}

#[gpui_kit::test]
fn a_change_of_the_example_that_comes_with_the_app_copies_it_beside_the_persons_own_and_the_draft_names_the_copy_alone(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(false));
    let mut at = folders("window-example");
    // The app's own folder of plugins holds the example as the bundle holds it; the person's own folder keeps its `demo`.
    let app = at._root.join("app-plugins");
    let example = app.join("open-scenes");
    crate::testkit::plugin_folders::bundled(&crate::testkit::plugin_folders::plugins().join("open-scenes"), &example);
    at.places.included = Some(app);
    let summary = PluginSummary { id: "open-scenes".to_string(), name: "Open Scenes".to_string(), dir: example.display().to_string(), included: true, ..PluginSummary::default() };
    workspace.update(cx, |ws, cx| ws.set_plugins(vec![summary], cx));
    let (tabs, before) = (tabs_of(cx, &workspace), std::fs::read(example.join("plugin.toml")).expect("the manifest of the example"));

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.change_plugin_in(at.places.clone(), "open-scenes", window, cx))).expect("the window is open");
    cx.run_until_parked();

    assert_eq!(at.folders_in_plugins(), ["demo", "open-scenes-copy"], "the copy stands in the person's folder, beside what is theirs");
    assert_eq!(std::fs::read(example.join("plugin.toml")).expect("the manifest of the example"), before, "the example is as it was");
    assert_eq!(tabs_of(cx, &workspace), tabs + 1, "a new Thread opened");
    let draft = draft_in_front(cx, &workspace).expect("the Thread in front has its field");
    let copy = at.places.plugins_dir.join("open-scenes-copy").display().to_string();
    assert!(draft.contains(&copy), "the draft names the copy: {draft}");
    assert!(!draft.contains(&example.display().to_string()), "and not the example, which is the app's and not the person's to change: {draft}");
    assert!(draft.ends_with(' '), "it stops where the person's own words begin, and nothing was sent: {draft:?}");
    assert_eq!(messages_of(cx, &workspace), 1, "the window says it is ready");
}

#[gpui_kit::test]
fn a_second_press_while_the_copy_is_being_made_changes_nothing_and_a_later_one_makes_another(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(false));
    let at = folders("window-twice");
    the_plugin_is_listed(cx, &workspace, &at);
    let tabs = tabs_of(cx, &workspace);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.change_plugin_in(at.places.clone(), "demo", window, cx);
            ws.change_plugin_in(at.places.clone(), "demo", window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    assert_eq!(at.folders_in_plugins(), ["demo", "demo-copy"], "one press, one copy");
    assert_eq!(tabs_of(cx, &workspace), tabs + 1);

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.change_plugin_in(at.places.clone(), "demo", window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(at.folders_in_plugins(), ["demo", "demo-copy", "demo-copy-2"], "a press that comes after is another copy");
}

#[gpui_kit::test]
fn a_plugin_that_is_not_there_and_a_computer_that_is_not_this_one_make_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(false));
    let at = folders("window-nothing");
    the_plugin_is_listed(cx, &workspace, &at);
    let tabs = tabs_of(cx, &workspace);

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.change_plugin_in(at.places.clone(), "ghost", window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!((at.folders_in_plugins(), tabs_of(cx, &workspace)), (vec!["demo".to_string()], tabs), "no plugin of that name, no copy and no Thread");
    assert_eq!(messages_of(cx, &workspace), 1, "the window says that it is not there");

    workspace.update(cx, |ws, _| ws.machine = Some("studio".to_string()));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.change_plugin_in(at.places.clone(), "demo", window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!((at.folders_in_plugins(), tabs_of(cx, &workspace)), (vec!["demo".to_string()], tabs), "a window of another computer makes no copy of a plugin of this one");
    assert_eq!(messages_of(cx, &workspace), 2, "and says so, as it did for the plugin that is not there");
}

#[gpui_kit::test]
fn a_new_look_is_made_from_the_template_and_its_draft_waits_in_a_new_thread(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(false));
    let at = folders("window-look");
    let tabs = tabs_of(cx, &workspace);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.make_look_in(at.places.clone(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(at.folders_in_plugins(), ["demo", "my-look"]);
    assert!(at.places.plugins_dir.join("my-look").join("init.luau").is_file(), "the template is there");
    assert_eq!(tabs_of(cx, &workspace), tabs + 1);
    let draft = draft_in_front(cx, &workspace).expect("the Thread in front has its field");
    assert!(draft.contains(&at.places.plugins_dir.join("my-look").display().to_string()) && draft.ends_with(' '), "{draft:?}");
}

#[gpui_kit::test]
fn the_ordinary_new_plugin_still_puts_its_own_line_on_a_new_thread(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (_guard, handle, workspace) = window_with(cx, Some(false));
    let tabs = tabs_of(cx, &workspace);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.plugin_do(crate::settings_ui::plugins_page::PluginDo::New, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(tabs_of(cx, &workspace), tabs + 1);
    let draft = draft_in_front(cx, &workspace).expect("the Thread in front has its field");
    assert!(draft.starts_with(super::plugins::PLUGIN_ASK.trim_end()), "the line for a new plugin is as it was: {draft:?}");
    assert!(!draft.contains("cursio plugin"), "and is none of the lines for a change: {draft:?}");
}
