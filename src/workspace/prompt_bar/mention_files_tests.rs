//! The files that an `@` in the prompt bar can name are read on a thread of the disk's own: a folder that does not answer holds no key of the bar, and what the read finds comes when it arrives.

use super::*;
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};

/// A window with nothing in it: the bars are asked, not drawn.
struct Plain;

impl Render for Plain {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// The pane `id` in `folder`, and the bar that is opened over it.
fn bar_in(cx: &mut TestAppContext, handle: AnyWindowHandle, session: &Session, id: u32, folder: &Path) -> (Entity<Terminal>, Entity<PromptBar>) {
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| {
        let terminal = cx.new(|cx| Terminal::spawn(session, id, Some(folder.to_path_buf()), None, 100, theme.term, cx));
        let bar = cx.new(|cx| PromptBar::new(terminal.clone(), theme, None, window, cx));
        (terminal, bar)
    })
    .unwrap()
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, bar: &Entity<PromptBar>, words: &str) {
    cx.update_window(handle, |_, window, cx| bar.update(cx, |bar, cx| bar.type_text(words, window, cx))).unwrap();
}

fn completions(cx: &mut TestAppContext, bar: &Entity<PromptBar>) -> Vec<String> {
    cx.update(|cx| bar.read(cx).completions.clone())
}

/// A folder of a few files, of a name of its own: a bar keeps its words under its folder (a draft), and a bar that is made over a folder that another bar had typed in begins with what that one typed.
fn folder_with_files(name: &str) -> std::path::PathBuf {
    let folder = crate::testkit::scratch::fresh(name);
    std::fs::write(folder.join("readme.md"), "x").unwrap();
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(folder.join("src").join("view.rs"), "x").unwrap();
    folder
}

#[gpui_kit::test]
fn the_files_that_an_at_sign_names_are_read_away_from_the_window_and_come_when_the_disk_has_answered(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-mention-files");
    let stuck = folder_with_files("prompt-mention-files-stuck");
    let folder = folder_with_files("prompt-mention-files");
    let _lock = crate::probe::lock_window();
    let (handle, _root) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Plain)).expect("a window")
    });
    let session = Session::connect(false).expect("a server inside the test");
    session.close();

    // A folder that does not answer: the read of its files stands still, and the bar goes on without it (a read on the window's own thread would have found the files by now).
    let hold = crate::read_later::stood::hold();
    let (_held_terminal, held) = bar_in(cx, handle, &session, 21, &stuck);
    typed(cx, handle, &held, "@read");
    cx.run_until_parked();
    assert!(completions(cx, &held).is_empty(), "the files of a folder that does not answer are not known, and nothing waits for them");
    assert_eq!(cx.update(|cx| held.read(cx).editor.read(cx).value().to_string()), "@read", "and the words go on being typed");
    drop(hold);

    // The disk answers: the files come when the read ends, and what was typed is completed from them.
    let (_terminal, bar) = bar_in(cx, handle, &session, 22, &folder);
    typed(cx, handle, &bar, "@read");
    cx.run_until_parked();
    assert!(completions(cx, &bar).contains(&"readme.md".to_string()), "the files that the folder has, once they have come: {:?}", completions(cx, &bar));
    typed(cx, handle, &bar, "");
    cx.run_until_parked();
    assert!(completions(cx, &bar).contains(&"readme.md".to_string()), "and a key after them keeps them");
}
