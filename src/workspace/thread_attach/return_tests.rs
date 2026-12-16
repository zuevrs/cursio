//! A Thread that went back to an agent that was in it does not go on in a project (`Refusal::WentBack`). The line that begins such a Thread says `--held`: the window holds every row of the session
//! that the agent goes back to, and the agent does not tell them again. The window reads it of the line that the pane was begun with, as it was typed (`Terminal::initial_command`), and not of the one
//! that the pane keeps for its later starts (`Terminal::chat_command`): that one has the hold taken out of it on purpose, so that no later start is given it, and it cannot say how the Thread began.
//!
//! A window of GPUI's test platform with a Thread in it, and a stand-in for the agent's adapter (`thread_attach_kit_tests`): nothing real is started. The pane of the return is made by the window's
//! own road (`return_trip::line_back`, then `replace_chat_in_pane`, as a switch back to an agent makes it), and the stand-in tells nothing of the session, as an agent that is told it is held does not.

use super::super::profile_tab::NoProgramsOnPath;
use super::super::thread_attach_kit_tests::{Asked, StandIn, Way, asked_since_last, words_of};
use super::super::thread_scratch_tests::{folder_of, home, thread_in, window_with};
use super::*;
use crate::chat;
use crate::testkit::scratch::Scratch;
use crate::testkit::steps::with;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// What was said in the Thread before it went back to the agent, and after.
const BEFORE: &str = "Idea 1: keep it in files. Idea 2: a small database. Idea 3: both, files first.";
const AFTER: &str = "Go with idea 3";

/// A window with a Thread of no project that has been talked in, a project that the window knows, and the stand-in that is the Thread's agent.
struct Scene {
    _no_path: NoProgramsOnPath,
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    _work: Scratch,
    tab: u64,
    /// The pane that the Thread is in now.
    pane: PaneId,
    /// The folder that was made for the Thread, and a project that it could go on in.
    folder: PathBuf,
    project: PathBuf,
    stand_in: StandIn,
}

fn scene(cx: &mut TestAppContext, name: &str) -> Scene {
    let no_path = NoProgramsOnPath::new();
    let (guard, handle, workspace) = window_with(cx, Some(true));
    workspace.update(cx, |ws, _| ws.found = ["codex", "npx"].iter().map(|program| program.to_string()).collect());
    let work = Scratch::new(name);
    let project = work.path().join("app");
    std::fs::create_dir_all(&project).unwrap();
    let project = crate::os_fs::canonical(&project).unwrap_or(project);
    workspace.update(cx, |ws, _| ws.projects.recents.touch(&project));
    let pane = thread_in(cx, handle, &workspace, Some(home()));
    let folder = folder_of(cx, &workspace, pane).expect("the Thread has a folder of its own");
    let stand_in = StandIn::new("Codex");
    stand_in.comes_up(cx, &workspace, pane, &Way::Follows).expect("the stand-in came up");
    stand_in.talks(cx, &workspace, pane, BEFORE, "Idea 3 would do both: files first, a database later.");
    let tab = workspace.read_with(cx, |ws, _| ws.tabs.iter().find(|tab| tab.root.leaves().contains(&pane)).map(|tab| tab.id).expect("the pane is in a tab"));
    Scene { _no_path: no_path, _guard: guard, handle, workspace, _work: work, tab, pane, folder, project, stand_in }
}

/// The pane that the tab `tab` has in front.
fn front_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, tab: u64) -> PaneId {
    workspace.read_with(cx, |ws, _| ws.tabs.iter().find(|candidate| candidate.id == tab).map(|found| found.focused).expect("the tab is there"))
}

/// The note that the pane says, and whether it is a trouble.
fn note_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<(String, bool)> {
    cx.update(|cx| workspace.read(cx).panes.get(&pane).and_then(|held| held.note.as_ref().map(|note| (note.text.clone(), note.bad))))
}

/// The line that the pane was begun with, as it was typed, and the line that it keeps for its later starts.
fn lines_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> (Option<String>, Option<String>) {
    workspace.read_with(cx, |ws, cx| {
        let terminal = ws.panes[&pane].terminal.read(cx);
        (terminal.initial_command().map(str::to_string), terminal.chat_command().map(str::to_string))
    })
}

impl Scene {
    fn standing(&self, cx: &mut TestAppContext) -> Standing {
        self.workspace.read_with(cx, |ws, cx| ws.thread_standing(self.tab, cx)).expect("the tab holds a Thread")
    }

    /// The Thread goes back to the agent that was in it, as a switch back to that agent does it (`finish_continue`): the line that goes back to the session is typed in a new pane that takes the place
    /// of the old one, with the rows of the Thread, and the pane is told which session it goes back to. The agent comes up in that session and tells none of its rows, and the person says something
    /// to it. The pane that the Thread is in now.
    fn goes_back(&mut self, cx: &mut TestAppContext) -> PaneId {
        let session = self.standing(cx).session.expect("the agent said its session");
        let (old, folder) = (self.pane, self.folder.clone());
        let new = with(cx, self.handle, &self.workspace, |ws, window, cx| {
            let (kept, base) = {
                let terminal = ws.panes[&old].terminal.read(cx);
                let rows: Vec<(chat::Item, String)> = terminal.chat().map(|log| log.items.iter().map(|item| (item.clone(), "Codex".to_string())).collect()).unwrap_or_default();
                (rows, terminal.chat_command().expect("the Thread was begun as a Thread").to_string())
            };
            let go = super::super::return_trip::line_back(&base, "Codex", &session).expect("a line that goes back to the session");
            let new = ws.replace_chat_in_pane(old, &go, Some(folder), "Codex".to_string(), &kept, String::new(), None, None, window, cx).expect("the pane is replaced");
            ws.panes[&new].terminal.update(cx, |terminal, _| terminal.goes_back_to(&session));
            new
        });
        let up = self.stand_in.comes_up(cx, &self.workspace, new, &Way::Silent).expect("the agent came up");
        assert_eq!(up.session, session, "in the session that it was asked to go back to");
        self.stand_in.talks(cx, &self.workspace, new, AFTER, "Decided: idea 3.");
        self.pane = new;
        new
    }
}

#[gpui_kit::test]
fn a_thread_that_went_back_to_an_agent_is_refused_in_words_and_nothing_is_begun_for_it(cx: &mut TestAppContext) {
    let mut scene = scene(cx, "return-refused");
    // As it stands before it goes back, the Thread can go on in a project.
    let before = scene.standing(cx);
    assert!(!before.held_apart, "{before:?}");
    before.judge().expect("a Thread that was begun in the ordinary way can go on in a project");

    let back = scene.goes_back(cx);
    assert_ne!(back, before.pane, "a new pane took the place of the old one");
    // The two lines of the pane: the one it was begun with says the hold, and the one it keeps for a later start has neither the hold nor the session of this one.
    let (begun_with, kept) = lines_of(cx, &scene.workspace, back);
    assert!(keeps_rows_apart(begun_with.as_deref()), "{begun_with:?}");
    assert!(kept.as_deref().is_some_and(|line| !line.contains("--held") && !line.contains("--resume")), "{kept:?}");

    let standing = scene.standing(cx);
    assert!(standing.held_apart && standing.said && standing.up && standing.projectless, "{standing:?}");
    assert_eq!(standing.judge(), Err(Refusal::WentBack));

    // `Continue in project…` of the tab's menu says so before a page of projects opens, and a pick that came by another road begins nothing.
    asked_since_last();
    let words = Refusal::WentBack.words("Codex", "");
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.begin_continue_in_project(scene.tab, window, cx))).expect("the window is open");
    assert!(scene.workspace.read_with(cx, |ws, _| ws.palette.is_none()), "no page of projects is offered for a Thread that went back");
    assert_eq!(note_of(cx, &scene.workspace, back), Some((words.clone(), true)), "the pane says so, in words");
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.continue_in_project(scene.tab, scene.project.clone(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    // A program that was begun out of sight asks the server for its pane after a grace of 250 ms (`Terminal::spawn`): it is waited for.
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(asked_since_last(), Asked::default(), "the server was asked for nothing: no program was begun for the project");
    assert_eq!(note_of(cx, &scene.workspace, back), Some((words, true)));
    assert!(scene.workspace.read_with(cx, |ws, _| ws.panes[&back].attaching.is_none()), "the pane is free for another try");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), back, "the Thread is the pane it was");
    assert_eq!(folder_of(cx, &scene.workspace, back), Some(scene.folder.clone()), "in the folder it was in");
    assert!(StandIn::marked_in(&scene.project).is_empty(), "nothing was done in the project");
}

#[gpui_kit::test]
fn a_thread_that_went_back_and_is_begun_again_by_resume_thread_is_begun_by_a_clean_line(cx: &mut TestAppContext) {
    let mut scene = scene(cx, "return-resumed");
    let back = scene.goes_back(cx);
    let session = scene.standing(cx).session.expect("the agent said its session");
    assert!(scene.standing(cx).held_apart, "it went back");
    asked_since_last();

    // `Resume thread` begins the agent again in the place of the pane, from the line that the pane keeps for later starts and the session that the Thread is in.
    with(cx, scene.handle, &scene.workspace, |ws, window, cx| ws.resume_thread_here(back, Some(session.clone()), window, cx));
    cx.run_until_parked();
    let again = front_of(cx, &scene.workspace, scene.tab);
    assert_ne!(again, back, "a new pane took the place of the one that went back");
    let launch = scene.stand_in.launch_of(cx, &scene.workspace, again);
    assert_eq!(launch.resumes.as_deref(), Some(session.as_str()), "it is asked for the session: {}", launch.line);
    assert!(!launch.line.contains("--held"), "and no later start is given the hold: {}", launch.line);

    // This agent tells every row of the session, so the Thread is an ordinary one again: it is not one that holds its rows apart, and it can go on in a project.
    scene.stand_in.comes_up(cx, &scene.workspace, again, &Way::Follows).expect("the stand-in came up");
    scene.pane = again;
    let spoke = words_of(cx, &scene.workspace, again);
    assert!(spoke.iter().any(|said| said == &format!("you: {BEFORE}")) && spoke.iter().any(|said| said == &format!("you: {AFTER}")), "{spoke:?}");
    let standing = scene.standing(cx);
    assert!(!standing.held_apart, "{standing:?}");
    standing.judge().expect("a Thread that was begun again by a line with no hold goes on as any other Thread does");
}
