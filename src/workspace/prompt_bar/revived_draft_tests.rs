//! The words kept for the prompt bar of a pane that a restart made again from an old one (`Terminal::revive`). The restart gives the numbers out from the start, so the number
//! that a pane had before is the number that another pane is given; a bar that wrote its words under that number as well put them in the field of the bar that has it now.
//! The bar keeps its words under the number it has and its folder, and looks under the old number once, when it has none of its own.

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

/// The pane `id` in `folder` as a restart makes it: made again from the pane `old` of the window before (`None`: a pane that is new).
fn pane(cx: &mut TestAppContext, handle: AnyWindowHandle, session: &Session, id: u32, old: Option<u32>, folder: &str) -> Entity<Terminal> {
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, _, cx| {
        cx.new(|cx| {
            let mut terminal = Terminal::spawn(session, id, Some(PathBuf::from(folder)), None, 100, theme.term, cx);
            terminal.revive = old;
            terminal
        })
    })
    .unwrap()
}

/// The bar that a pane is given when the person opens it (a bar that is closed and opened again is a new one over the same pane).
fn bar_over(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>) -> Entity<PromptBar> {
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| cx.new(|cx| PromptBar::new(terminal.clone(), theme, None, window, cx))).unwrap()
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
fn two_bars_whose_numbers_a_restart_swapped_keep_each_its_own_words_and_the_old_number_is_read_once_and_let_go_of(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-revived");
    let _lock = crate::probe::lock_window();
    let (handle, _root) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Plain)).expect("a window")
    });
    let session = Session::connect(false).expect("a server inside the test");
    session.close();

    // The window before the restart had the panes 5 and 7; the restart made them again as 7 and 5.
    let (x, y) = (pane(cx, handle, &session, 7, Some(5), "/w-prompt-x"), pane(cx, handle, &session, 5, Some(7), "/w-prompt-y"));
    let (bar_x, bar_y) = (bar_over(cx, handle, &x), bar_over(cx, handle, &y));
    typed(cx, handle, &bar_x, "alpha");
    typed(cx, handle, &bar_y, "beta");
    assert_eq!(under(drafts.path(), "prompt-pane:7").as_deref(), Some("alpha"), "a bar keeps its words under the number it has");
    assert_eq!(under(drafts.path(), "prompt-pane:5").as_deref(), Some("beta"), "and the other bar under its own: neither writes under the number it had");
    let (bar_x, bar_y) = (bar_over(cx, handle, &x), bar_over(cx, handle, &y));
    assert_eq!(field(cx, &bar_x), "alpha", "the bar that is opened again reads its own words");
    assert_eq!(field(cx, &bar_y), "beta", "and so does the other");

    // What the window before left under the number of a pane that was made again as the pane 9 comes over once, to the number it has, and is let go of.
    scrollsave::write_draft_in(drafts.path(), &["prompt-pane:31".to_string()], "words from before the restart").unwrap();
    let z = pane(cx, handle, &session, 9, Some(31), "/w-prompt-z");
    let bar_z = bar_over(cx, handle, &z);
    assert_eq!(field(cx, &bar_z), "words from before the restart", "the bar of the pane that was made again has its words back");
    assert_eq!(under(drafts.path(), "prompt-pane:9").as_deref(), Some("words from before the restart"), "they are kept under the number it has");
    assert_eq!(under(drafts.path(), "prompt-pane:31"), None, "the old number is let go of: the next pane is given it");
    let fresh = pane(cx, handle, &session, 31, None, "/w-prompt-fresh");
    let bar_fresh = bar_over(cx, handle, &fresh);
    assert_eq!(field(cx, &bar_fresh), "", "a new pane does not start with the words of another");
}
