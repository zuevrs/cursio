//! The bar over the pane of a Computer is that Computer's. Every server numbers its panes from 1, so pane 7 of a Computer and pane 7 of this Mac are two panes, and a folder of a Computer
//! is on that Computer's disk, so `/w/app` there and `/w/app` here are two folders that are called the same. The bar keeps its words under the Computer's name where it is on one, and
//! an `@` in it names no file of this Mac's folder of that name.

use super::*;
use crate::scrollsave;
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

/// A session of this Mac (`None`) or of the Computer called `computer`, that is not up.
fn session_of(computer: Option<&str>) -> Session {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    if let Some(computer) = computer {
        session.set_machine_for_test(computer);
    }
    session
}

fn window(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Plain>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Plain)).expect("a window")
    })
}

/// The pane `id` in `folder` on the Computer of `session`, and the bar that is opened over it.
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

fn field(cx: &mut TestAppContext, bar: &Entity<PromptBar>) -> String {
    cx.update(|cx| bar.read(cx).editor.read(cx).value().to_string())
}

fn under(drafts: &Path, key: &str) -> Option<String> {
    scrollsave::read_draft_in(drafts, &[key.to_string()])
}

#[gpui_kit::test]
fn the_bar_of_a_pane_of_a_computer_keeps_its_words_under_the_computer_and_leaves_the_bar_of_this_macs_pane_with_its_number_alone(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-computer-number");
    let _lock = crate::probe::lock_window();
    let (handle, _root) = window(cx);
    let (mac, devbox) = (session_of(None), session_of(Some("devbox")));

    let (_here, bar_here) = bar_in(cx, handle, &mac, 7, Path::new("/w-prompt-number-here"));
    typed(cx, handle, &bar_here, "words of this Mac");

    // Pane 7 of devbox is another pane: it does not start with those words, and what it keeps is kept for devbox.
    let (_there, bar_there) = bar_in(cx, handle, &devbox, 7, Path::new("/w-prompt-number-there"));
    assert_eq!(field(cx, &bar_there), "", "the bar of pane 7 of a Computer is not the bar of pane 7 of this Mac");
    typed(cx, handle, &bar_there, "words of devbox");
    assert_eq!(under(drafts.path(), "prompt-pane:devbox:7").as_deref(), Some("words of devbox"), "kept under the Computer's pane");
    assert_eq!(under(drafts.path(), "prompt-pane:7").as_deref(), Some("words of this Mac"), "and the words of this Mac's pane 7 stay as they were");

    // Each bar, opened again, reads its own.
    let (_here, again_here) = bar_in(cx, handle, &mac, 7, Path::new("/w-prompt-number-here"));
    let (_there, again_there) = bar_in(cx, handle, &devbox, 7, Path::new("/w-prompt-number-there"));
    assert_eq!(field(cx, &again_here), "words of this Mac");
    assert_eq!(field(cx, &again_there), "words of devbox");
}

#[gpui_kit::test]
fn a_folder_of_a_computer_is_not_the_folder_of_this_mac_that_has_the_same_name(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-computer-folder");
    let _lock = crate::probe::lock_window();
    let (handle, _root) = window(cx);
    let (mac, devbox, attic) = (session_of(None), session_of(Some("devbox")), session_of(Some("attic")));
    let folder = Path::new("/w-prompt-same-name");

    // A bar of this Mac has typed in the folder; a bar of another pane of this Mac in that folder begins with it, as a bar always did.
    let (_first, bar_first) = bar_in(cx, handle, &mac, 3, folder);
    typed(cx, handle, &bar_first, "words typed here");
    let (_second, bar_second) = bar_in(cx, handle, &mac, 4, folder);
    assert_eq!(field(cx, &bar_second), "words typed here", "a pane of this Mac in the folder begins with the words of the folder");

    // The same folder name on a Computer is another folder: its bar does not begin with them, and what it types in its folder is its own.
    let (_there, bar_there) = bar_in(cx, handle, &devbox, 9, folder);
    assert_eq!(field(cx, &bar_there), "", "a pane of devbox in a folder called the same does not begin with the words of this Mac's folder");
    typed(cx, handle, &bar_there, "words typed on devbox");
    assert_eq!(under(drafts.path(), "prompt-cwd:devbox:/w-prompt-same-name").as_deref(), Some("words typed on devbox"), "kept under devbox's folder");
    assert_eq!(under(drafts.path(), "prompt-cwd:/w-prompt-same-name").as_deref(), Some("words typed here"), "and the folder of this Mac keeps its own");

    // Another Computer's folder of that name is a third one; and this Mac's other panes in the folder are still given this Mac's words.
    let (_elsewhere, bar_elsewhere) = bar_in(cx, handle, &attic, 9, folder);
    assert_eq!(field(cx, &bar_elsewhere), "", "nor does a pane of another Computer");
    let (_third, bar_third) = bar_in(cx, handle, &mac, 5, folder);
    assert_eq!(field(cx, &bar_third), "words typed here", "and a Computer's words do not come to this Mac's folder");
}

#[gpui_kit::test]
fn an_at_sign_in_the_bar_of_a_pane_of_a_computer_names_no_file_of_this_macs_folder_of_that_name(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-computer-files");
    let folder = crate::testkit::scratch::fresh("prompt-computer-files");
    std::fs::write(folder.join("readme.md"), "x").unwrap();
    let _lock = crate::probe::lock_window();
    let (handle, _root) = window(cx);
    let (mac, devbox) = (session_of(None), session_of(Some("devbox")));

    // The folder is there on this Mac, and the pane of the Computer says it is in a folder of that name: its files are on the Computer's disk, which this window does not read.
    let (_there, bar_there) = bar_in(cx, handle, &devbox, 12, &folder);
    typed(cx, handle, &bar_there, "@read");
    cx.run_until_parked();
    assert!(cx.update(|cx| bar_there.read(cx).completions.is_empty()), "no file of this Mac is offered to a pane of a Computer");

    // A pane of this Mac in the same folder still has them.
    let (_here, bar_here) = bar_in(cx, handle, &mac, 13, &folder);
    typed(cx, handle, &bar_here, "@read");
    cx.run_until_parked();
    assert!(cx.update(|cx| bar_here.read(cx).completions.contains(&"readme.md".to_string())), "the files of the folder, for a pane of this Mac");
}
