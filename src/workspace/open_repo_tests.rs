//! `Open repository...` in the window (b873, `open_repo.rs`): the command is this Mac's, the address is asked again with what is wrong with it
//! said where the question was, the folder is asked for with the one that is offered, a folder that is there is never taken, and the clone
//! (against a stand-in `gh` that makes a repository with `git init`: no network is reached) opens the Project when it ends, says what went wrong
//! when it did not, and leaves nothing behind when it is stopped. The clone itself is pinned in `gitops/clone_tests.rs`.

#[cfg(unix)]
use super::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use super::open_repo::{ADDRESS, Carried, FOLDER};
#[cfg(unix)]
use super::open_repo::Progress;
#[cfg(unix)]
use super::popover_kit::window;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::palette::PaletteEvent;
#[cfg(unix)]
use gpui_kit::{AnyWindowHandle, TestAppContext};
#[cfg(unix)]
use std::fs;

/// A window, the folder of the test that holds what it makes, and the stand-in `gh` that the test names for its thread.
#[cfg(unix)]
struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    base: PathBuf,
}

#[cfg(unix)]
impl Drop for Scene {
    fn drop(&mut self) {
        crate::testkit::gitops::forget_gh_in_tests();
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// What the stand-in `gh` does when it is asked to clone: `ends` is the shell that follows the lines of progress it says first, with `$4`
/// the folder it was asked to make and `$D` the folder of the stand-in (`started` is made there when it begins).
#[cfg(unix)]
fn scene(cx: &mut TestAppContext, name: &str, ends: &str) -> Scene {
    // The temp folder of a Mac is a link: the folder is told as the system tells it, as a dialog would.
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir()).join(format!("cursio-open-repo-window-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("bin")).unwrap();
    fs::create_dir_all(base.join("projects")).unwrap();
    let script = format!(
        "#!/bin/sh\n\
         D=\"$(dirname \"$0\")\"\n\
         echo \"$*\" >> \"$D/calls\"\n\
         case \"$1 $2\" in\n\
           \"auth status\") exit 0 ;;\n\
           \"repo clone\")\n\
             touch \"$D/started\"\n\
             echo \"Cloning into '$4'...\" >&2\n\
             printf 'remote: Counting objects:  50%% (1/2)\\r' >&2\n\
             printf 'Receiving objects: 100%% (2/2), done.\\n' >&2\n\
             {ends}\n\
             ;;\n\
         esac\n\
         echo \"stand-in gh: not supported: $*\" >&2\n\
         exit 2\n"
    );
    crate::testkit::stage::executable(&base.join("bin/gh"), script);
    crate::testkit::gitops::use_gh_in_tests(Some(base.join("bin/gh")));
    let roots = base.join("projects").display().to_string();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // The projects of the Mac the test runs on are not what the test is about: the one folder that holds them is the test's own.
        ws.config.project_roots = vec![roots];
        ws.projects.recents = projects::Recents::new(&[]);
        tab_of(&mut ws, &[40], "work", window, cx);
        ws.active = 0;
        ws
    });
    Scene { _guard: guard, handle, workspace, base }
}

/// The ending that makes a repository, as `gh repo clone` does.
#[cfg(unix)]
const MAKES_ONE: &str = "git init -q \"$4\" && exit 0; exit 1";

#[cfg(unix)]
impl Scene {
    fn with<R>(&self, cx: &mut TestAppContext, run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R) -> R {
        self.handle.update(cx, |_, window, cx| self.workspace.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
    }

    /// What the palette says of itself, or nothing when none is open.
    fn palette(&self, cx: &mut TestAppContext) -> String {
        cx.update(|cx| self.workspace.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx)).unwrap_or_default())
    }

    /// The question that is open is answered as Enter answers it, and what the window does is not waited for.
    fn say(&self, cx: &mut TestAppContext, what: &'static str, state: &str, text: &str) {
        let palette = cx.update(|cx| self.workspace.read(cx).palette.clone()).expect("a question is open");
        let (state, text) = (state.to_string(), text.to_string());
        self.handle.update(cx, |_, _, cx| palette.update(cx, |_, cx| cx.emit(PaletteEvent::Answer { what, state, text }))).expect("the window is open");
    }

    fn address(&self, cx: &mut TestAppContext, text: &str) {
        self.say(cx, ADDRESS, "", text);
    }

    fn folder(&self, cx: &mut TestAppContext, address: &str, text: &str) {
        let state = serde_json::to_string(&Carried { address: address.to_string() }).unwrap();
        self.say(cx, FOLDER, &state, text);
    }

    /// The line at the foot of the window: its words, whether it says something went wrong, and its button.
    fn line(&self, cx: &mut TestAppContext) -> String {
        cx.update(|cx| self.workspace.read(cx).notice_report())
    }

    fn tabs(&self, cx: &mut TestAppContext) -> usize {
        cx.update(|cx| self.workspace.read(cx).tabs.len())
    }

    fn running(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.workspace.read(cx).open_repo.is_running())
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.base.join("bin/calls")).unwrap_or_default().lines().map(str::to_string).collect()
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_palette_offers_open_repository_on_this_mac_and_quiet_with_its_reason_in_the_window_of_a_computer(cx: &mut TestAppContext) {
    let scene = scene(cx, "offered", MAKES_ONE);
    let row_of = |entries: &[crate::palette::Entry]| {
        entries.iter().find(|entry| entry.choice == crate::palette::Choice::Command(Command::OpenRepository)).cloned()
    };
    let here = cx.update_window(scene.handle, |_, _, cx| scene.workspace.read(cx).palette_entries(cx)).expect("the window is open");
    assert_eq!(row_of(&here).map(|row| row.title).as_deref(), Some("Open repository\u{2026}"), "in the words of the other commands");
    cx.update(|cx| scene.workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string())));
    let there = cx.update_window(scene.handle, |_, _, cx| scene.workspace.read(cx).palette_entries(cx)).expect("the window is open");
    // MENDED to the new fact: the folder it makes is this Mac's, and the row that was left out stays, quiet, with its reason.
    let row = row_of(&there).expect("the row stays in the window of a computer");
    assert_eq!((row.show, row.detail.as_deref()), (crate::palette::Show::Off, Some(crate::reasons::Reason::ThisMacOnly.at(crate::reasons::Spot::Row))));
    // And the command itself does nothing in such a window.
    scene.with(cx, |ws, window, cx| ws.open_repository(window, cx));
    assert_eq!(scene.palette(cx), "", "no question is asked");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_command_asks_which_repository_and_an_address_that_is_wrong_is_asked_again_with_what_was_typed(cx: &mut TestAppContext) {
    let scene = scene(cx, "address", MAKES_ONE);
    scene.with(cx, |ws, window, cx| ws.run_command(Command::OpenRepository, window, cx));
    let asked = scene.palette(cx);
    assert!(asked.starts_with("palette: question, query \"\""), "{asked}");
    assert!(asked.contains("Which git repository?"), "{asked}");
    for (typed, why) in [
        ("--upload-pack=touch /tmp/x", "does not begin with a dash"),
        ("https://github.com/owner", "no repository in it"),
        ("owner/repo name", "no spaces"),
        ("", "Type an address"),
    ] {
        scene.address(cx, typed);
        let again = scene.palette(cx);
        assert!(again.starts_with(&format!("palette: question, query {:?}", typed.trim())), "{typed:?}: {again}");
        assert!(again.contains(why) && again.contains("Type it again"), "{typed:?}: {again}");
    }
    assert!(!scene.running(cx) && scene.calls().is_empty() && scene.tabs(cx) == 1, "nothing was run and nothing was opened");
    assert_eq!(fs::read_dir(scene.base.join("projects")).unwrap().count(), 0);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_good_address_asks_for_the_folder_offered_under_where_projects_are_kept_and_a_folder_that_is_there_is_never_taken(cx: &mut TestAppContext) {
    let scene = scene(cx, "folder", MAKES_ONE);
    scene.with(cx, |ws, window, cx| ws.open_repository(window, cx));
    scene.address(cx, "  https://github.com/owner/repo/tree/main  ");
    let offered = scene.base.join("projects/repo");
    let asked = scene.palette(cx);
    assert!(asked.starts_with(&format!("palette: question, query {:?}", offered.display().to_string())), "{asked}");
    assert!(asked.contains("A folder that is not there yet is made for it"), "{asked}");
    // A folder that is not a whole one, and one that walks, are asked again.
    for (typed, why) in [("rel/x", "whole path"), ("/a/../b", "not walked to")] {
        scene.folder(cx, "https://github.com/owner/repo", typed);
        let again = scene.palette(cx);
        assert!(again.contains(why) && again.starts_with(&format!("palette: question, query {typed:?}")), "{typed:?}: {again}");
    }
    // A folder that is there is never written over, an empty one is not taken either, and the reason is said where the question was.
    fs::create_dir_all(&offered).unwrap();
    fs::write(offered.join("mine.txt"), "mine").unwrap();
    scene.folder(cx, "https://github.com/owner/repo", &offered.display().to_string());
    let again = scene.palette(cx);
    assert!(again.contains("is there already") && again.contains("never written over"), "{again}");
    fs::remove_file(offered.join("mine.txt")).unwrap();
    scene.folder(cx, "https://github.com/owner/repo", &offered.display().to_string());
    assert!(scene.palette(cx).contains("is there already"), "an empty folder is not taken either");
    assert!(offered.is_dir(), "and it stays");
    cx.run_until_parked();
    assert!(!scene.running(cx) && scene.calls().is_empty(), "nothing was started");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_clone_that_ends_opens_the_project_in_a_new_tab_and_says_where_it_went(cx: &mut TestAppContext) {
    let scene = scene(cx, "done", MAKES_ONE);
    scene.with(cx, |ws, window, cx| ws.open_repository(window, cx));
    scene.address(cx, "owner/repo");
    // The folder that was offered, as it is when the person only presses Enter.
    scene.folder(cx, "owner/repo", "");
    let dest = scene.base.join("projects/repo");
    // At once the line says what is going on, with the button that stops it, and the clone has not run yet.
    assert!(scene.running(cx));
    assert_eq!(scene.line(cx), "window notice: \"Cloning owner/repo\u{2026}\", button \"Stop\"\n");
    cx.run_until_parked();
    assert!(!scene.running(cx), "the clone ended");
    assert!(dest.join(".git").exists(), "the repository is there");
    assert_eq!(scene.calls(), ["auth status".to_string(), format!("repo clone owner/repo {} -- --progress", dest.display())], "gh is asked whether it is signed in, and then to clone");
    assert_eq!(scene.tabs(cx), 2, "a new tab opens, and the one that was there stays");
    cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        let pane = &ws.panes[&ws.tabs[ws.active].focused];
        assert_eq!(pane.terminal.read(cx).cwd.as_deref(), Some(dest.as_path()), "the tab is in the folder");
        assert_eq!(ws.projects.recents.list(), std::slice::from_ref(&dest), "and the folder is a project that is remembered");
    });
    let line = scene.line(cx);
    assert!(line.starts_with("window notice: \"Cloned owner/repo into ") && line.contains("projects/repo") && !line.contains("button"), "{line}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_line_of_a_clone_changes_its_words_as_git_says_its_steps_and_a_line_that_took_its_place_is_left_alone(cx: &mut TestAppContext) {
    let scene = scene(cx, "steps", MAKES_ONE);
    scene.with(cx, |ws, window, cx| ws.open_repository(window, cx));
    scene.address(cx, "owner/repo");
    scene.folder(cx, "owner/repo", "");
    let cancel = cx.update(|cx| scene.workspace.read(cx).open_repo.cancel()).expect("a clone is going on");
    let id_of = |cx: &mut TestAppContext| cx.update(|cx| scene.workspace.read(cx).notices.shown().map(|line| line.id));
    let first = id_of(cx).expect("a line is up");
    scene.with(cx, |ws, window, cx| ws.clone_went(&cancel, "owner/repo", Progress::Said("downloading 42%".to_string()), window, cx));
    assert_eq!(scene.line(cx), "window notice: \"Cloning owner/repo\u{2026} downloading 42%\", button \"Stop\"\n");
    assert_eq!(id_of(cx), Some(first), "it is the same line, so it does not come in again at each step");
    // Other words take the line's place: the steps that come after do not bring the clone's line back.
    scene.with(cx, |ws, _, cx| ws.notice("Copied", false, cx));
    scene.with(cx, |ws, window, cx| ws.clone_went(&cancel, "owner/repo", Progress::Said("unpacking 3%".to_string()), window, cx));
    assert_eq!(scene.line(cx), "window notice: \"Copied\"\n");
    // Asked for again while it goes on, the command puts the clone's line up again, as it last was, and asks nothing.
    scene.with(cx, |ws, window, cx| ws.open_repository(window, cx));
    assert_eq!(scene.line(cx), "window notice: \"Cloning owner/repo\u{2026} unpacking 3%\", button \"Stop\"\n");
    assert_eq!(scene.palette(cx), "", "one clone at a time: no question is asked");
    cx.run_until_parked();
    assert!(!scene.running(cx));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_clone_that_is_stopped_leaves_no_folder_and_says_nothing_was_kept(cx: &mut TestAppContext) {
    // It makes the folder and puts something in it, and then goes on for a long time.
    let scene = scene(cx, "stopped", "mkdir -p \"$4\" && echo half > \"$4/half\"; sleep 30");
    scene.with(cx, |ws, window, cx| ws.open_repository(window, cx));
    scene.address(cx, "owner/repo");
    let dest = scene.base.join("projects/deeper/repo");
    scene.folder(cx, "owner/repo", &dest.display().to_string());
    // The button of the line does what Stop does, from another thread, once the program has begun.
    let cancel = cx.update(|cx| scene.workspace.read(cx).open_repo.cancel()).expect("a clone is going on");
    let started = scene.base.join("bin/started");
    let helper = std::thread::spawn(move || {
        // The deadline only ends a hang: the press waits for the state, which is that the program has begun.
        let until = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(20));
        while !started.exists() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        cancel.stop();
    });
    // The program waits for thirty seconds: a clone that ended with the line below was ended by the press, and not waited for.
    cx.run_until_parked();
    helper.join().unwrap();
    assert!(!scene.running(cx));
    assert_eq!(scene.line(cx), "window notice: \"Stopped cloning owner/repo. Nothing of it was kept.\"\n");
    assert!(!dest.exists() && !scene.base.join("projects/deeper").exists(), "what the clone made is gone");
    assert_eq!(scene.tabs(cx), 1, "no tab was opened");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_clone_that_fails_says_why_in_plain_words_and_leaves_nothing(cx: &mut TestAppContext) {
    let scene = scene(cx, "fails", "echo \"GraphQL: Could not resolve to a Repository with the name 'owner/repo'. (repository)\" >&2; exit 1");
    scene.with(cx, |ws, window, cx| ws.open_repository(window, cx));
    scene.address(cx, "owner/repo");
    scene.folder(cx, "owner/repo", "");
    cx.run_until_parked();
    assert!(!scene.running(cx));
    let line = scene.line(cx);
    assert!(line.starts_with("window notice: \"owner/repo did not open: there is no repository owner/repo") && line.ends_with("[trouble]\n"), "{line}");
    assert!(!scene.base.join("projects/repo").exists() && scene.tabs(cx) == 1);
    // A private repository that needs a login says so, and offers nothing that this window cannot do.
    crate::testkit::gitops::forget_gh_in_tests();
    let signed_out = scene.base.join("bin/gh");
    crate::testkit::stage::executable(
        &signed_out,
        "#!/bin/sh\ncase \"$1 $2\" in\n  \"auth status\") exit 0 ;;\nesac\necho 'To get started with GitHub CLI, please run:  gh auth login' >&2\nexit 4\n",
    );
    crate::testkit::gitops::use_gh_in_tests(Some(signed_out));
    scene.with(cx, |ws, window, cx| ws.open_repository(window, cx));
    scene.address(cx, "owner/repo");
    scene.folder(cx, "owner/repo", "");
    cx.run_until_parked();
    let line = scene.line(cx);
    assert!(line.contains("owner/repo did not open: owner/repo needs a login") && line.contains("gh auth login") && !line.contains("button"), "{line}");
    assert!(!scene.base.join("projects/repo").exists());
}
