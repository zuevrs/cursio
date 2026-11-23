//! A project's own settings, read where the folder of a pane is (`build59_project_settings`, p2): a Thread that is started in the folder of a
//! project is given the tools its table says (never above the general level), and one started in another folder the general ones; a pane on
//! another computer has the general settings whatever its folder is called. A window of GPUI's test platform holds a workspace whose panes
//! are stand-ins (a closed session: nothing is spawned), and each folder is one made for the test, away from the folders of the person who
//! runs it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A Thread of a stand-in agent, as the window starts one (never a real agent).
const THREAD: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp";

/// A folder for one run of one test, as the disk tells it (the temp folder of a Mac is a link), and in it the `careful` project (with a
/// `src` folder) and `other`, a folder that no table speaks of.
struct Folders {
    base: PathBuf,
    careful: PathBuf,
    other: PathBuf,
}

impl Folders {
    fn new(name: &str) -> Folders {
        let root = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
        let base = root.join(format!("cursio-project-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (careful, other) = (base.join("careful"), base.join("other"));
        std::fs::create_dir_all(careful.join("src")).expect("a project");
        std::fs::create_dir_all(&other).expect("a folder");
        Folders { base, careful, other }
    }

    /// The file that says `general`, and for the careful project the keys in `own` (and for no other folder).
    fn config(&self, general: &str, own: &str) -> Config {
        // The folder is a key of the TOML file, where the `\` of a Windows path would start an escape: there it is told with `/`, which the system takes as well.
        let careful = if cfg!(windows) { self.careful.display().to_string().replace('\\', "/") } else { self.careful.display().to_string() };
        let text = format!("{general}\n\n[projects.\"{careful}\"]\n{own}\n");
        Config::parse(&text).unwrap_or_else(|problem| panic!("{problem}: {text}"))
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// A window with one tab in front, whose workspace has this config.
fn scene(cx: &mut TestAppContext, config: Config) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config = config;
        tab_of(&mut ws, &[60], "front", window, cx);
        ws.active = 0;
        ws
    })
}

/// Runs `run` on the workspace of the scene, in its window.
fn with<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    workspace: &Entity<Workspace>,
    run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> R {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
}

/// The window reads another config: what the file said when the window began is what it says no more. (A test makes ONE scene: a window
/// holds the lock of the registry of controls until its test ends, and a second one would wait for it for ever.)
fn reconfigure(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, config: Config) {
    with(cx, handle, workspace, |ws, _, _| ws.config = config);
}

/// What was typed into the shell of a new pane that the window made for a Thread in `folder`.
fn thread_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, folder: &Path) -> String {
    with(cx, handle, workspace, |ws, window, cx| {
        let id = ws.spawn_pane(Some(folder.to_path_buf()), Some(THREAD.to_string()), window, cx);
        ws.panes[&id].terminal.read(cx).initial_command().unwrap_or_default().to_string()
    })
}

#[gpui_kit::test]
fn a_thread_started_in_a_projects_folder_is_given_the_tools_of_the_project_and_one_elsewhere_the_general_ones(cx: &mut TestAppContext) {
    let at = Folders::new("tools");
    let (_guard, handle, workspace) = scene(cx, at.config("chat_tools = \"panes\"", "chat_tools = \"read\""));
    let in_project = thread_in(cx, handle, &workspace, &at.careful);
    assert!(in_project.contains(" --tools read "), "the project's own: {in_project}");
    assert!(!in_project.contains("--tools panes"), "{in_project}");
    let elsewhere = thread_in(cx, handle, &workspace, &at.other);
    assert!(elsewhere.contains(" --tools panes "), "the general level: {elsewhere}");
    let inside = thread_in(cx, handle, &workspace, &at.careful.join("src"));
    assert!(inside.contains(" --tools read "), "a folder inside the project is the project's: {inside}");
}

#[gpui_kit::test]
fn a_project_that_says_none_starts_its_threads_with_no_tools_word_and_a_level_above_the_general_one_is_not_given(cx: &mut TestAppContext) {
    let at = Folders::new("down");
    let (_guard, handle, workspace) = scene(cx, at.config("chat_tools = \"panes\"", "chat_tools = \"none\""));
    let none = thread_in(cx, handle, &workspace, &at.careful);
    assert!(!none.contains("--tools"), "a Thread with no tools is started as it is: {none}");
    let general = thread_in(cx, handle, &workspace, &at.other);
    assert!(general.contains(" --tools panes "), "{general}");

    // The project asks for more than the general level gives: it is not given, and the general level is what the Thread has.
    reconfigure(cx, handle, &workspace, at.config("chat_tools = \"read\"", "chat_tools = \"all\""));
    let capped = thread_in(cx, handle, &workspace, &at.careful);
    assert!(capped.contains(" --tools read "), "never above the general level: {capped}");
    assert!(!capped.contains("--tools all"), "{capped}");
}

#[gpui_kit::test]
fn a_pane_on_another_computer_and_a_pane_with_no_folder_have_the_general_settings(cx: &mut TestAppContext) {
    let at = Folders::new("far");
    let (_guard, handle, workspace) = scene(cx, at.config("chat_tools = \"panes\"", "chat_tools = \"none\""));
    let here = thread_in(cx, handle, &workspace, &at.careful);
    assert!(!here.contains("--tools"), "on this Mac the project's table speaks: {here}");
    let with_no_folder = with(cx, handle, &workspace, |ws, window, cx| {
        let id = ws.spawn_pane(None, Some(THREAD.to_string()), window, cx);
        ws.panes[&id].terminal.read(cx).initial_command().unwrap_or_default().to_string()
    });
    assert!(with_no_folder.contains(" --tools panes "), "no folder, no project: {with_no_folder}");
    // The same folder name on another computer is no folder of this Mac.
    with(cx, handle, &workspace, |ws, _, _| ws.machine = Some("devbox".to_string()));
    let far = thread_in(cx, handle, &workspace, &at.careful);
    assert!(far.contains(" --tools panes "), "a folder over there is not the project here: {far}");
}

#[gpui_kit::test]
fn the_settings_of_a_pane_are_those_of_the_folder_it_is_in_now(cx: &mut TestAppContext) {
    let at = Folders::new("pane");
    let (_guard, _handle, workspace) = scene(cx, at.config("chat_tools = \"all\"", "chat_tools = \"read\"\ncheckpoints = false"));
    let level = |cx: &mut TestAppContext, workspace: &Entity<Workspace>| cx.update(|cx| workspace.read(cx).settings_of_pane(60, cx));
    // The stand-in pane is in `/tmp/project`, which no table speaks of.
    let before = level(cx, &workspace);
    assert_eq!((before.chat_tools, before.checkpoints_in_chats()), (crate::config::ChatTools::All, true));
    // The shell goes into the project: what the pane says of itself is what its folder says.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&60].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.cwd = Some(at.careful.join("src")));
    });
    let inside = level(cx, &workspace);
    assert_eq!((inside.chat_tools, inside.checkpoints_in_chats()), (crate::config::ChatTools::Read, false));
    // A pane that is not there has none of it.
    let gone = cx.update(|cx| workspace.read(cx).settings_of_pane(999, cx));
    assert_eq!(gone.chat_tools, crate::config::ChatTools::All);
}

/// What a new Thread of the palette (`new_chat`) was started with, from the folder that the stand-in pane in front is in.
fn new_thread_from(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, folder: &Path) -> String {
    with(cx, handle, workspace, |ws, window, cx| {
        ws.active = 0;
        let terminal = ws.panes[&60].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.to_path_buf()));
        ws.new_chat(window, cx);
        let started = ws.tabs[ws.active].focused;
        ws.panes[&started].terminal.read(cx).initial_command().unwrap_or_default().to_string()
    })
}

#[gpui_kit::test]
fn a_new_thread_starts_with_the_agent_the_project_names_in_its_folder_and_with_the_general_one_elsewhere(cx: &mut TestAppContext) {
    let at = Folders::new("agent");
    // Two agents of the person's own, both only found (a program that is on every machine); the general default is the first, the project's the second.
    let program = crate::testkit::PROGRAM_HERE;
    let general = format!("default_chat_agent = \"Mine\"\n\n[[acp_agent]]\nname = \"Mine\"\ncommand = \"{program}\"\n\n[[acp_agent]]\nname = \"Other\"\ncommand = \"{program}\"\n");
    let (_guard, handle, workspace) = scene(cx, at.config(&general, "default_chat_agent = \"Other\""));
    // Mended to the rule of `design28_new_tab_choice`: the agent a Thread starts with is remembered where it starts, and what was used wins over what the settings name (the
    // project's last agent, then the one used last anywhere, and only then `default_chat_agent`). So each step that asks what the SETTINGS name begins with nothing used.
    let nothing_used = |cx: &mut TestAppContext| with(cx, handle, &workspace, |ws, _, _| ws.projects.agents = Default::default());
    nothing_used(cx);
    let in_project = new_thread_from(cx, handle, &workspace, &at.careful.join("src"));
    assert!(in_project.contains("--name \"Other\""), "the project's agent: {in_project}");
    // The new fact: a folder that has no memory of its own takes the agent that was used last anywhere, here the project's.
    let remembered = new_thread_from(cx, handle, &workspace, &at.other);
    assert!(remembered.contains("--name \"Other\""), "the agent used last anywhere: {remembered}");
    nothing_used(cx);
    let elsewhere = new_thread_from(cx, handle, &workspace, &at.other);
    assert!(elsewhere.contains("--name \"Mine\""), "the general one: {elsewhere}");
    // A project that names an agent that is not here is as one that names none, as the general setting is when it names a missing agent:
    // the first agent that is ready (here the first of the two found).
    let missing = at.config(&general.replace("\"Mine\"\n\n[[", "\"Other\"\n\n[["), "default_chat_agent = \"Nobody\"");
    reconfigure(cx, handle, &workspace, missing);
    nothing_used(cx);
    let fallback = new_thread_from(cx, handle, &workspace, &at.careful);
    assert!(fallback.contains("--name \"Mine\""), "an agent that is not here is no default: {fallback}");
}

// ---- the notifications ---------------------------------------------------------------------------------------------

/// What the window said to the system while a test ran: the pane, and what it was about.
type Told = Rc<RefCell<Vec<(PaneId, Kind)>>>;

/// The window is away while this is held (what a pane says is then for the system, as it is when the person is in another program).
struct Away;

impl Away {
    fn new() -> Away {
        notify::pretend_active(Some(false));
        Away
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        notify::pretend_active(None);
    }
}

/// A window with a tab in front, and behind it a pane in the careful project (61) and one in the other folder (62), with what they say to
/// the system listened to.
fn away_scene(cx: &mut TestAppContext, config: Config, at: &Folders) -> (Scene, Told, Away) {
    let away = Away::new();
    let (guard, handle, workspace) = scene(cx, config);
    with(cx, handle, &workspace, |ws, window, cx| {
        tab_of(ws, &[61], "careful", window, cx);
        tab_of(ws, &[62], "other", window, cx);
        ws.active = 0;
    });
    cx.update(|cx| {
        for (id, folder) in [(61, at.careful.clone()), (62, at.other.clone())] {
            let terminal = workspace.read(cx).panes[&id].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
        }
    });
    let told: Told = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Notify(note) = event {
                log.borrow_mut().push((note.pane, note.kind));
            }
        })
        .detach();
    });
    ((guard, handle, workspace), told, away)
}

/// What the panes said to the system since the last look, which is forgotten.
fn heard(told: &Told) -> Vec<(PaneId, Kind)> {
    std::mem::take(&mut *told.borrow_mut())
}

#[gpui_kit::test]
fn a_bell_and_a_waiting_agent_reach_the_system_as_the_notifications_of_the_panes_folder_say(cx: &mut TestAppContext) {
    let at = Folders::new("notify");
    // The general switches are on, and the project turns its bell off.
    let ((_guard, handle, workspace), told, _away) = away_scene(cx, at.config("", "notifications.bell = false"), &at);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.attend(61, Kind::Bell, None, None, window, cx);
        ws.attend(62, Kind::Bell, None, None, window, cx);
        ws.attend(61, Kind::Message, None, Some("done".to_string()), window, cx);
    });
    assert_eq!(heard(&told), [(62, Kind::Bell), (61, Kind::Message)], "the project's bell is off and its messages are not");

    // The project is quiet: an agent that waits in it is not told to the system, one that waits elsewhere is.
    reconfigure(cx, handle, &workspace, at.config("", "notifications.enabled = false"));
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.attend(61, Kind::Waiting, None, Some("asks".to_string()), window, cx);
        ws.attend(62, Kind::Waiting, None, Some("asks".to_string()), window, cx);
    });
    assert_eq!(heard(&told), [(62, Kind::Waiting)]);

    // The general switch is off, and one project turns it on for itself.
    reconfigure(cx, handle, &workspace, at.config("[notifications]\nenabled = false", "notifications.enabled = true"));
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.attend(61, Kind::Waiting, None, Some("asks".to_string()), window, cx);
        ws.attend(62, Kind::Waiting, None, Some("asks".to_string()), window, cx);
    });
    assert_eq!(heard(&told), [(61, Kind::Waiting)]);
}

#[gpui_kit::test]
fn a_command_that_ends_is_told_when_it_ran_as_long_as_the_project_of_its_folder_asks_and_the_terminal_lets_it_through(cx: &mut TestAppContext) {
    let at = Folders::new("finished");
    let took = |seconds| Duration::from_secs(seconds);
    // The general number is a minute, and the project wants to hear of what runs ten seconds.
    let ((_guard, handle, workspace), told, _away) = away_scene(cx, at.config("[notifications]\nfinished_after = 60", "notifications.finished_after = 10"), &at);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.finished(61, "make", took(20), window, cx);
        ws.finished(62, "make", took(20), window, cx);
        ws.finished(62, "make", took(70), window, cx);
    });
    assert_eq!(heard(&told), [(61, Kind::Finished), (62, Kind::Finished)], "20 s is long for the project and short for the rest");
    // The terminal of each pane lets through what ran as long as the shortest of the numbers, so that the project's is heard.
    let gate = |cx: &mut TestAppContext, id: PaneId| cx.update(|cx| workspace.read(cx).panes[&id].terminal.read(cx).told_after);
    assert_eq!((gate(cx, 61), gate(cx, 62)), (Some(took(10)), Some(took(10))));
    // The number is changed in the settings: the gate follows what any folder asks for.
    let wider = at.config("[notifications]\nfinished_after = 60", "notifications.finished_after = 30");
    with(cx, handle, &workspace, |ws, _, cx| ws.apply_config(&wider, cx));
    assert_eq!(gate(cx, 62), Some(took(30)));

    // The project turns it off for itself.
    reconfigure(cx, handle, &workspace, at.config("[notifications]\nfinished_after = 10", "notifications.finished_after = 0"));
    with(cx, handle, &workspace, |ws, window, cx| {
        // MENDED TO THE NEW FACT of b2989: pane 62 still carries the finish of 70 s above, which nobody looked at, and the next finish of a pane in that state makes no banner. The
        // person looks at the pane here, as a click on its row does, so that this step asks what it asked before: that the project's switch is its own and the rest is still told.
        ws.reveal(62, window, cx);
        ws.finished(61, "make", took(60), window, cx);
        ws.finished(62, "make", took(60), window, cx);
    });
    assert_eq!(heard(&told), [(62, Kind::Finished)]);
}
