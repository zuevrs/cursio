//! What the window does with the remark key (`remarks.rs`). At the press of the key everything that is to be kept is gathered at once, before the sheet is up, so that the
//! sheet is in none of it: the window as a script's `describe` says it, the last lines of the window's log, the scene, the panes by kind, and the window's picture
//! (`remark_picture.rs`, made a PNG while the person writes). Return keeps them beside the words, off the window's thread, and the sheet gives way to a line at the foot that says
//! what came of it; Escape keeps nothing. A second press while the sheet is up or the keep is being written does nothing, and the keyboard goes back to where it was.

// Live guidance belongs to the attended panel. It never opens the trial
// remark sheet or gathers a picture for it.
pub(crate) mod guide;

use super::*;
use crate::remark_picture;
use crate::remark_ui::{RemarkEvent, RemarkView};
use crate::remarks::{self, Gathered, Moment};
use std::time::Duration;

/// How long the words of a keep that went well stay at the foot.
const SAID: Duration = Duration::from_secs(2);

/// How long the words of a keep that failed or lost a piece stay: long enough to read why.
const TROUBLE: Duration = Duration::from_secs(6);

/// What was gathered at the press of the key and waits for Return.
struct Pending {
    /// The pieces that are text, and the picture as it is made into a PNG (`gathered.picture` is empty until it is).
    gathered: Gathered,
    picture: Task<Result<Vec<u8>, String>>,
}

/// Where the sheet is in its life: written in, being kept, or only saying what came of it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Writing,
    Keeping,
    Said,
}

/// The sheet while it is open, and for the moment after it that its words stay.
pub(super) struct OpenRemark {
    view: Entity<RemarkView>,
    phase: Phase,
    pending: Option<Pending>,
    /// Where the keyboard was when the key was pressed.
    focus: Option<gpui_kit::WeakFocusHandle>,
    _events: Subscription,
    /// The keep while it is written.
    _work: Option<Task<()>>,
    /// The moment that the words stay, once the keep is done.
    _going: Option<Task<()>>,
}

impl OpenRemark {
    /// The view that is drawn.
    pub(super) fn view(&self) -> Entity<RemarkView> {
        self.view.clone()
    }
}

impl Shell {
    /// The key was pressed. A window that is no trial has no such key (`remarks::chord` binds it in none), and the answer is no here as well, so that nothing else reaches the sheet.
    pub(super) fn open_remark(&mut self, trial: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !trial || self.remark_in_the_way() {
            return;
        }
        // Where the keyboard is, before the sheet takes it.
        let focus = window.focused(cx).map(|handle| handle.downgrade());
        let pending = self.gather_remark(window, cx);
        let theme = self.local().read(cx).theme;
        let view = cx.new(|cx| RemarkView::new(theme, window, cx));
        let events = cx.subscribe_in(&view, window, Self::on_remark);
        self.remark = Some(OpenRemark { view, phase: Phase::Writing, pending: Some(pending), focus, _events: events, _work: None, _going: None });
        cx.notify();
    }

    /// Whether the sheet is up or its keep is being written: a press of the key then changes nothing.
    pub(super) fn remark_in_the_way(&self) -> bool {
        self.remark.as_ref().is_some_and(|open| open.phase != Phase::Said)
    }

    /// Whether the sheet is up and takes what is typed: what covers the window, and what the key that closes a pane closes.
    pub(super) fn remark_is_writing(&self) -> bool {
        self.remark.as_ref().is_some_and(|open| open.phase == Phase::Writing)
    }

    /// Everything that is kept, as the window is at this moment.
    fn gather_remark(&self, window: &mut Window, cx: &mut Context<Self>) -> Pending {
        let (scene, panes) = match self.workspace() {
            Some(workspace) => {
                let workspace = workspace.read(cx);
                let keyboard = format!(
                    "keyboard: {}\ncontexts: {}\n",
                    crate::controls::stop_here(window).unwrap_or_else(|| "none".to_string()),
                    window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" ")
                );
                (Ok(workspace.remark_scene()), Ok(workspace.remark_panes() + &keyboard))
            }
            None => {
                let why = "no window is open on this computer".to_string();
                (Err(why.clone()), Err(why))
            }
        };
        let gathered = Gathered {
            describe: Ok(self.describe(cx)),
            log_tail: remarks::log_tail(&crate::window_log::path(), remarks::keeping::LOG_LINES),
            scene,
            panes,
            picture: Err("the picture was not made".to_string()),
        };
        let picture = remark_picture::take(window, cx);
        Pending { gathered, picture }
    }

    fn on_remark(&mut self, _: &Entity<RemarkView>, event: &RemarkEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            RemarkEvent::Leave => self.close_remark(window, cx),
            RemarkEvent::Write(words) => self.keep_remark(words.clone(), window, cx),
        }
    }

    /// The sheet is put away and nothing is kept.
    pub(super) fn close_remark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.remark.take() else { return };
        self.remark_focus_back(open.focus, window, cx);
        cx.notify();
    }

    /// The keyboard goes back to the place that had it when the key was pressed (the field of a Thread, a Terminal, the palette's), or to the pane in front where that is gone.
    fn remark_focus_back(&mut self, focus: Option<gpui_kit::WeakFocusHandle>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(handle) = focus.and_then(|weak| weak.upgrade()) {
            window.focus(&handle, cx);
        } else if let Some(workspace) = self.workspace() {
            workspace.update(cx, |workspace, cx| workspace.focus(window, cx));
        }
    }

    /// Return: the keyboard goes back at once, and the pieces and the words are written off the window's thread. What came of it is said at the foot.
    fn keep_remark(&mut self, words: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.remark.as_mut() else { return };
        let Some(pending) = open.pending.take() else { return };
        open.phase = Phase::Keeping;
        let focus = open.focus.take();
        open._work = Some(cx.spawn_in(window, async move |this, cx| {
            let Pending { mut gathered, picture } = pending;
            gathered.picture = picture.await;
            let kept = cx
                .background_executor()
                .spawn(async move { remarks::keep(&remarks::root(), &words, gathered, &Moment::now(), crate::BUILD, env!("CARGO_PKG_VERSION")) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| this.remark_kept(kept, window, cx));
        }));
        self.remark_focus_back(focus, window, cx);
    }

    /// The keep is over: its words are put at the foot, and go after a moment (longer where something is wrong).
    pub(super) fn remark_kept(&mut self, kept: Result<remarks::Kept, String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.remark.as_mut() else { return };
        open.phase = Phase::Said;
        // The report is the line of a script, and ends with a line end as the other lines of `describe` do.
        let (words, report, trouble) = match kept {
            Ok(kept) => {
                let (number, lost) = (remarks::name_of(kept.number), kept.lost().join(", "));
                if lost.is_empty() {
                    (tr_f!("Kept as {}", number), format!("kept {number}\n"), false)
                } else {
                    (tr_f!("Kept as {}, without {}", number, lost), format!("kept {number} without {lost}\n"), true)
                }
            }
            Err(why) => (tr_f!("Not kept: {}", why), format!("not kept: {why}\n"), true),
        };
        open.view.update(cx, |view, cx| view.say(words, report, trouble, cx));
        let wait = if trouble { TROUBLE } else { SAID };
        open._going = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| {
                this.remark = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Types into the sheet, as the input method would; false when no sheet is up. For a script and the tests.
    pub(crate) fn type_into_remark(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(view) = self.remark.as_ref().filter(|open| open.phase == Phase::Writing).map(|open| open.view.clone()) else { return false };
        view.update(cx, |view, cx| view.type_text(text, window, cx));
        true
    }

    /// What the sheet is doing now, for a test and a script: `remark: writing "WORDS"`, `remark: keeping`, `remark: kept 007` (and `without` the pieces that the keep is not whole without, or
    /// `not kept: WHY`), or nothing where there is none. These are the words of a report and not those of the window, which a test does not pin.
    pub(crate) fn describe_remark(&self, cx: &App) -> String {
        let Some(open) = &self.remark else { return String::new() };
        let view = open.view.read(cx);
        let line = match (view.is_writing(), view.said()) {
            (true, _) => format!("writing {:?}\n", view.text(cx)),
            (false, Some(said)) => said.to_string(),
            (false, None) => "keeping\n".to_string(),
        };
        ["remark: ", line.as_str()].concat()
    }
}
