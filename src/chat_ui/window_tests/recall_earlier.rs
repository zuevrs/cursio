//! The arrow up in a NEW Thread of Claude Code or Codex brings back what was typed in the project's earlier sessions, below what the Thread sent itself: the agent's own screen
//! does, and a Thread that was just opened said nothing yet. The words are read from the agent's own files, off the window's thread, in a folder of this run's; no folder of the
//! person's own is read, and a Thread that is not on this computer reads none of this computer's.

use super::*;
use crate::chat_ui::recall_earlier::with_test_homes;
use crate::sessions::Homes;
use crate::testkit::scratch::Scratch;

/// A Claude Code session of the project in `folder`, with these prompts, in a home that is this run's.
fn claude_session(homes: &Homes, folder: &Path, prompts: &[&str]) {
    let dir = homes.claude.join("projects").join(crate::vendors::claude::project_folder(folder));
    std::fs::create_dir_all(&dir).unwrap();
    let lines: String = prompts
        .iter()
        .enumerate()
        .map(|(number, text)| {
            let at = format!("2026-12-01T10:0{number}:00.000Z");
            format!("{}\n", serde_json::json!({"type": "user", "cwd": folder, "timestamp": at, "message": {"role": "user", "content": text}}))
        })
        .collect();
    let file = dir.join("earlier.jsonl");
    std::fs::write(&file, lines).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7_200);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(old).unwrap();
}

fn homes_in(base: &Path) -> Homes {
    Homes { claude: base.join("claude"), codex: base.join("codex"), omp: base.join("omp"), pi: base.join("pi") }
}

/// A window of a Thread of `who` that works in a project folder of this run's own: the agent that said it is here, and the folder that the pane is in.
fn thread_window(who: &str, name: &str, cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>) {
    let events = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    let (guard, handle, terminal, _view) = chat_window(cx, true, events);
    let folder = crate::os_fs::canonical(a_project(name)).unwrap();
    terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
    (guard, handle, terminal)
}

/// The folder that the Thread of `terminal` works in, as the window finds it.
fn folder_of(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> PathBuf {
    terminal.read_with(cx, |terminal, _| terminal.cwd.clone().or_else(|| terminal.chat().and_then(chat::ChatLog::folder)).expect("a folder"))
}

/// A new Thread over `terminal`, made while the agents' folders are `homes`, and the work that it set going done.
fn new_thread(handle: AnyWindowHandle, terminal: &Entity<Terminal>, homes: Homes, local: bool, cx: &mut TestAppContext) -> Entity<ChatView> {
    let theme = Theme::new(Appearance::Dark);
    // Keep the mock profile selected until the asynchronous delivery checks it.
    with_test_homes(homes, || {
        let view = cx.update_window(handle, |_, window, cx| cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), local, window, cx))).unwrap();
        cx.run_until_parked();
        view
    })
}

#[gpui_kit::test]
fn a_late_history_read_cannot_seed_a_different_profiles_field(cx: &mut TestAppContext) {
    let scratch = Scratch::new("recall-earlier-change");
    let base = crate::os_fs::canonical(scratch.create()).unwrap();
    let homes = homes_in(&base);
    let (_guard, handle, terminal) = thread_window("Claude", "recall-earlier-change", cx);
    claude_session(&homes, &folder_of(&terminal, cx), &["first profile only"]);
    let theme = Theme::new(Appearance::Dark);
    let view = with_test_homes(homes, || {
        cx.update_window(handle, |_, window, cx| cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx))).unwrap()
    });
    with_test_homes(homes_in(&base.join("other")), || cx.run_until_parked());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.recall_step(true, window, cx);
            assert!(view.draft(cx).is_empty());
        });
    }).unwrap();
}

#[gpui_kit::test]
fn the_arrow_up_of_a_new_claude_thread_brings_back_the_projects_earlier_words_below_its_own(cx: &mut TestAppContext) {
    let scratch = Scratch::new("recall-earlier-window");
    let homes = homes_in(&crate::os_fs::canonical(scratch.create()).unwrap());
    let (_guard, handle, terminal) = thread_window("Claude", "recall-earlier", cx);
    claude_session(&homes, &folder_of(&terminal, cx), &["fix the build", "add a retry flag"]);
    let view = new_thread(handle, &terminal, homes, true, cx);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            assert_eq!(view.draft(cx), "", "nothing is put in the field by itself");
            assert!(view.recall_step(true, window, cx), "the arrow up is the history's in an empty field, with nothing sent yet");
            assert_eq!(view.draft(cx), "add a retry flag", "the newest of the earlier words comes first");
            assert!(view.recall_step(true, window, cx));
            assert_eq!(view.draft(cx), "fix the build");
            assert!(view.recall_step(true, window, cx), "at the oldest the arrow stays");
            assert_eq!(view.draft(cx), "fix the build");
            assert!(view.recall_step(false, window, cx) && view.recall_step(false, window, cx), "and the arrow down comes back to an empty field");
            assert_eq!(view.draft(cx), "");
            // What the Thread sends itself is the newest, and the earlier words are below it.
            view.composer.update(cx, |input, cx| input.set_value("write the docs", window, cx));
            view.send(window, cx);
            assert!(view.recall_step(true, window, cx));
            assert_eq!(view.draft(cx), "write the docs");
            assert!(view.recall_step(true, window, cx));
            assert_eq!(view.draft(cx), "add a retry flag");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_is_not_on_this_computer_and_a_folder_with_no_session_bring_back_nothing(cx: &mut TestAppContext) {
    let scratch = Scratch::new("recall-earlier-apart");
    let homes = homes_in(&crate::os_fs::canonical(scratch.create()).unwrap());
    let (_guard, handle, terminal) = thread_window("Claude", "recall-earlier-apart", cx);
    claude_session(&homes, &folder_of(&terminal, cx), &["words of this computer"]);
    let remote = new_thread(handle, &terminal, homes.clone(), false, cx);
    let none = new_thread(handle, &terminal, homes_in(&scratch.path().join("no-such-home")), true, cx);
    cx.update_window(handle, |_, window, cx| {
        remote.update(cx, |view, cx| assert!(!view.recall_step(true, window, cx), "the files of this computer are not the words of a Thread on another"));
        none.update(cx, |view, cx| assert!(!view.recall_step(true, window, cx), "no session, no words: the arrow is the editor's"));
    })
    .unwrap();
}
