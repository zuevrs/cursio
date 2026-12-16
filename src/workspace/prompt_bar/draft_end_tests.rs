//! The words that the pause in the typing has not written when the app ends. The pause waits for a quiet moment before it asks the thread of the drafts to write, and a command that was half written
//! when the app was quit would else be gone with it; the end of the app waits for the thread of the drafts as well. A bar whose words are written already asks nothing, and a bar that nothing was
//! typed in leaves what its folder kept as it was.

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

/// The bar over the pane `id` in `folder`, in a window of its own, with what it needs kept alive.
struct Open {
    _guard: crate::probe::WindowGuard,
    _session: Session,
    handle: AnyWindowHandle,
    bar: Entity<PromptBar>,
}

fn open(cx: &mut TestAppContext, id: u32, folder: &str) -> Open {
    let guard = crate::probe::lock_window();
    let (handle, _root) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Plain)).expect("a window")
    });
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let theme = Theme::new(Appearance::Dark);
    let bar = cx
        .update_window(handle, |_, window, cx| {
            let terminal = cx.new(|cx| Terminal::spawn(&session, id, Some(PathBuf::from(folder)), None, 100, theme.term, cx));
            cx.new(|cx| PromptBar::new(terminal, theme, None, window, cx))
        })
        .unwrap();
    Open { _guard: guard, _session: session, handle, bar }
}

/// The words are typed as a keystroke leaves them: the pause in the typing is running, and nothing is written until it is over.
fn type_into(cx: &mut TestAppContext, o: &Open, words: &str) {
    cx.update_window(o.handle, |_, window, cx| o.bar.update(cx, |bar, cx| bar.typed_apart(words, window, cx))).unwrap();
}

/// A long while of quiet: every pause in the typing is over, and what it asked of the thread of the drafts is on the disk.
fn quiet(cx: &mut TestAppContext) {
    cx.executor().advance_clock(std::time::Duration::from_secs(5));
    cx.run_until_parked();
}

fn field(cx: &mut TestAppContext, o: &Open) -> String {
    cx.update(|cx| o.bar.read(cx).editor.read(cx).value().to_string())
}

fn under(drafts: &Path, key: &str) -> Option<String> {
    scrollsave::read_draft_in(drafts, &[key.to_string()])
}

#[gpui_kit::test]
fn the_words_that_the_pause_has_not_written_are_written_when_the_app_ends(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-end-app");
    let o = open(cx, 12, "/w-prompt-end-app");
    type_into(cx, &o, "git rebase --interactiv");
    assert_eq!(under(drafts.path(), "prompt-pane:12"), None, "the pause is not over: nothing is written while it runs");
    cx.quit();
    assert_eq!(under(drafts.path(), "prompt-pane:12").as_deref(), Some("git rebase --interactiv"), "the app ended with the words half written: they are on the disk for the next start");
    assert_eq!(under(drafts.path(), "prompt-cwd:/w-prompt-end-app").as_deref(), Some("git rebase --interactiv"), "and kept for the folder as well");
}

#[gpui_kit::test]
fn the_words_that_a_pause_wrote_are_left_as_they_are_by_the_end_of_the_app(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-end-written");
    let o = open(cx, 13, "/w-prompt-end-written");
    type_into(cx, &o, "cargo test");
    quiet(cx);
    assert_eq!(under(drafts.path(), "prompt-pane:13").as_deref(), Some("cargo test"), "the pause wrote the words");
    // What stands on the disk now is not for a bar with no pause waiting to write over.
    scrollsave::write_draft_in(drafts.path(), &["prompt-pane:13".to_string()], "words that came after").unwrap();
    cx.quit();
    assert_eq!(under(drafts.path(), "prompt-pane:13").as_deref(), Some("words that came after"), "a bar with no pause waiting writes nothing as the app ends");
}

#[gpui_kit::test]
fn a_bar_that_nothing_was_typed_in_leaves_what_its_folder_kept_when_the_app_ends(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-end-untouched");
    scrollsave::write_draft_in(drafts.path(), &["prompt-cwd:/w-prompt-end-untouched".to_string()], "words from the last start").unwrap();
    let o = open(cx, 14, "/w-prompt-end-untouched");
    assert_eq!(field(cx, &o), "words from the last start", "the bar has the words of its folder");
    cx.quit();
    assert_eq!(under(drafts.path(), "prompt-cwd:/w-prompt-end-untouched").as_deref(), Some("words from the last start"), "and they are still kept");
}

#[gpui_kit::test]
fn the_words_of_a_line_that_was_sent_are_not_written_by_the_end_of_the_app(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-end-sent");
    let o = open(cx, 15, "/w-prompt-end-sent");
    type_into(cx, &o, "echo sent");
    cx.update_window(o.handle, |_, window, cx| o.bar.update(cx, |bar, cx| bar.submit(window, cx))).unwrap();
    assert_eq!(field(cx, &o), "", "the line went and the bar is empty");
    cx.quit();
    assert_eq!(under(drafts.path(), "prompt-pane:15"), None, "no draft of a line that was sent comes back at the next start");
    assert_eq!(under(drafts.path(), "prompt-cwd:/w-prompt-end-sent"), None);
}
