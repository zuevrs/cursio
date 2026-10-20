//! The line at the foot of the window that says what the window just did: "Task cancelled. Its worktree is still there", "Worktree
//! removed", and whatever else the window is told to say (`WorkspaceEvent::Tell`). A banner of the system says the same, but it is easy
//! to miss, it can be switched off, and it is gone a moment later; this is the answer that is in the window. It is one line over the
//! panes' edge at the foot (clear of the composer, which stands above it), in the colours of the theme, and one at a time: a new line
//! takes the place of the one that was up.
//!
//! A line goes by itself after `SETTLED`, or after `TROUBLED` when it says that something went wrong. A line with a button waits instead:
//! the person answers it with the button, puts it away with Esc or by clicking it, or has it replaced by what the next thing says.
//! What a line says and how long it stays is `Notices`, which knows no window, so that its rules are tests; the rest of this file is the
//! window's side of it: the timer, the key, the click and the drawing.

use super::pill::Timer;
use super::*;
use crate::design::{self, Surface as _, Tone};

/// How high the line is, and how far above the foot of the window it stands: over the strip that the panes leave (`INSET`) and a little
/// of the panes, below the row under a composer.
const HEIGHT: f32 = 28.0;
const FOOT: f32 = 2.0;
/// The most the line is wide: longer words are cut, with a mark where.
const WIDTH_MOST: f32 = 640.0;

/// How long a line stays that is a sentence or two and not a word (`Notices::tell_to_read`): about as long as it takes to read them.
const READ: Duration = Duration::from_secs(8);

// ---- what the line is -----------------------------------------------------------------------------------------------------

/// What the button on a line does when it is pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    /// Takes away the worktree that a task left behind when it was cancelled once it was made (`tasks.rs`).
    RemoveWorktree(PathBuf),
}

impl Action {
    /// The words on the button.
    pub fn label(&self) -> &'static str {
        match self {
            Action::RemoveWorktree(_) => "Remove worktree",
        }
    }
}

/// The line that is up.
#[derive(Clone, Debug)]
pub(super) struct Notice {
    /// Which line it is: what it fades in by, and what its timer is for. The line that replaces it is another.
    pub id: u64,
    /// What it says, on one line.
    pub text: String,
    /// It says that something went wrong.
    pub bad: bool,
    /// The button on it, when it has one.
    pub action: Option<Action>,
    /// How long it stays when nobody answers it. None for a line with a button, which waits to be answered.
    pub lasts: Option<Duration>,
}

/// The words on one line: a line break or a run of blanks is one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The one line that may be up, and the count that tells a line, and the timer that was started for it, from the ones before it.
#[derive(Default)]
pub(super) struct Notices {
    shown: Option<Notice>,
    notes: u64,
    /// Esc is heard for a line that waits (see `Workspace::notice_asking`): kept for as long as the window lives, once it was asked for.
    escape: Option<Subscription>,
}

impl Notices {
    pub fn shown(&self) -> Option<&Notice> {
        self.shown.as_ref()
    }

    /// Whether the line that is up has a button that was not pressed: it is waiting for the person.
    pub fn waits(&self) -> bool {
        self.shown.as_ref().is_some_and(|notice| notice.action.is_some())
    }

    /// Words for a moment: `SETTLED`, or `TROUBLED` when something went wrong. They take the place of the line that was up, and the
    /// timer to start is returned. Words that are only blanks say nothing, and the line that was up stays.
    pub fn say(&mut self, text: &str, bad: bool) -> Option<Timer> {
        let lasts = if bad { TROUBLED } else { SETTLED };
        let id = self.put(text, bad, None, Some(lasts))?;
        Some(Timer { serial: id, wait: lasts })
    }

    /// Words with a button. The line stays until the person answers it, so there is no timer.
    pub fn ask(&mut self, text: &str, action: Action) {
        self.put(text, false, Some(action), None);
    }

    /// What the shell was told to say (`WorkspaceEvent::Tell`): plain words for a moment. A line with a button that says just these words
    /// is the window's own answer to the very thing the shell tells of, and it said it first: it stays as it is, with its button.
    pub fn tell(&mut self, text: &str) -> Option<Timer> {
        let words = one_line(text);
        if self.shown.as_ref().is_some_and(|notice| notice.action.is_some() && notice.text == words) {
            return None;
        }
        self.say(&words, false)
    }

    /// What the shell was told to say that is more than a word or two (what a first run did, and where it is undone): plain words that stay
    /// for `READ` and not for `SETTLED`, which is for "Copied". It takes the place of the line that was up.
    pub fn tell_to_read(&mut self, text: &str) -> Option<Timer> {
        let id = self.put(text, false, None, Some(READ))?;
        Some(Timer { serial: id, wait: READ })
    }

    fn put(&mut self, text: &str, bad: bool, action: Option<Action>, lasts: Option<Duration>) -> Option<u64> {
        let text = one_line(text);
        if text.is_empty() {
            return None;
        }
        self.notes += 1;
        self.shown = Some(Notice { id: self.notes, text, bad, action, lasts });
        Some(self.notes)
    }

    /// A timer ran out: the line goes if the timer is the one that was started for it. A line that waits for the person does not go by
    /// a timer. True when the line went.
    pub fn expire(&mut self, serial: u64) -> bool {
        if self.shown.as_ref().is_some_and(|notice| notice.id == serial && notice.lasts.is_some()) {
            self.shown = None;
            return true;
        }
        false
    }

    /// Esc, or a click on the words: the line is put away, whatever it was. True when there was one.
    pub fn dismiss(&mut self) -> bool {
        self.shown.take().is_some()
    }

    /// The button was pressed: the line is over, and what the button does is given back. A line that has no button gives nothing and stays
    /// (the line that was up when the press came is not always the one that was pressed).
    pub fn press(&mut self) -> Option<Action> {
        if !self.waits() {
            return None;
        }
        self.shown.take()?.action
    }
}

// ---- the window's side ----------------------------------------------------------------------------------------------------

impl Workspace {
    /// What the shell was told to say (`WorkspaceEvent::Tell`), said in the window as well as in the banner.
    pub fn tell(&mut self, text: String, cx: &mut Context<Self>) {
        if let Some(timer) = self.notices.tell(&text) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// What the shell was told to say that takes a moment to read: the same line, for `READ`.
    pub fn tell_to_read(&mut self, text: String, cx: &mut Context<Self>) {
        if let Some(timer) = self.notices.tell_to_read(&text) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// Words from the window's own code, for a moment (longer when something went wrong).
    pub(super) fn notice(&mut self, text: impl AsRef<str>, bad: bool, cx: &mut Context<Self>) {
        if let Some(timer) = self.notices.say(text.as_ref(), bad) {
            self.notice_timer(timer, cx);
        }
        cx.notify();
    }

    /// Words with a button, which stay until the person answers them: with the button, with Esc, or by clicking them.
    pub(super) fn notice_asking(&mut self, text: impl AsRef<str>, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        self.notices.ask(text.as_ref(), action);
        self.listen_for_escape(window, cx);
        cx.notify();
    }

    fn notice_timer(&mut self, timer: Timer, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(timer.wait).await;
            let _ = this.update(cx, |this, cx| {
                if this.notices.expire(timer.serial) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Esc puts away a line that waits, wherever the keyboard is (a pane takes every key, and so the window's own key handlers would
    /// never see it), and it is not typed into what has the keyboard. Asked for once, when the first such line comes; the window that
    /// is asked is this one (the rail's card and the settings are windows of their own, and their Esc is theirs).
    fn listen_for_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.notices.escape.is_some() {
            return;
        }
        let mine = window.window_handle();
        let this = cx.entity().downgrade();
        self.notices.escape = Some(cx.intercept_keystrokes(move |event, window, cx| {
            let keystroke = &event.keystroke;
            if keystroke.key != "escape" || keystroke.modifiers.modified() || window.window_handle() != mine {
                return;
            }
            if this.update(cx, |this, cx| this.notice_escaped(cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        }));
    }

    /// Esc came: the line that waits is put away. What is open over the window has the first Esc (the palette, a form, a menu: each is
    /// put away by its own), and a line that does not wait is not Esc's. True when the line went, which is when the key is used up.
    fn notice_escaped(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.notices.waits() || self.over_the_window() {
            return false;
        }
        self.notices.dismiss();
        cx.notify();
        true
    }

    /// Whether something that Esc puts away is open over the panes.
    fn over_the_window(&self) -> bool {
        self.palette.is_some()
            || self.task.is_some()
            || self.pick.is_some()
            || self.mark_menu.is_some()
            || self.files_menu.is_some()
            || self.pane_menu.is_some()
            || self.sidebar.menu.is_some()
            || self.overview.is_some()
            || self.schedules_open.is_some()
            || self.renaming.is_some()
    }

    /// The button was pressed: what it does is done, and the line is over (what it says next, if it says anything, is the line of what
    /// was done).
    fn notice_press(&mut self, cx: &mut Context<Self>) {
        match self.notices.press() {
            Some(Action::RemoveWorktree(path)) => self.remove_kept_worktree(path, cx),
            None => {}
        }
        cx.notify();
    }

    /// A click on the words puts the line away.
    fn notice_away(&mut self, cx: &mut Context<Self>) {
        if self.notices.dismiss() {
            cx.notify();
        }
    }

    /// The line, over the panes, or nothing. `area` is where the panes are.
    pub(super) fn render_notice(&mut self, area: Rect, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(notice) = self.notices.shown() else {
            probe::forget_named("window-notice");
            return None;
        };
        if notice.action.is_none() {
            probe::forget_exact("window-notice-action");
        }
        Some(line(
            notice,
            area,
            self.theme,
            cx.listener(|this, _: &ClickEvent, _, cx| this.notice_press(cx)),
            cx.listener(|this, _: &ClickEvent, _, cx| this.notice_away(cx)),
        ))
    }

    /// What a script reads of the line: what it says, its button, and whether it says that something went wrong.
    pub(super) fn notice_report(&self) -> String {
        let Some(notice) = self.notices.shown() else {
            return String::new();
        };
        format!(
            "window notice: \"{}\"{}{}\n",
            notice.text,
            notice.action.as_ref().map(|action| format!(", button \"{}\"", action.label())).unwrap_or_default(),
            if notice.bad { " [trouble]" } else { "" },
        )
    }
}

/// The line as it is drawn: a floating pill of 28 points with the words, and the button when there is one, at the foot of the middle of
/// `area`. It takes the pointer where it is (what is under it is not clicked through it) and no keyboard: nothing in it can be focused.
/// The words are not selectable. It comes in over `widgets::FADE`, and a line that goes by itself fades out over `Motion::SLOW` before it
/// does, where motion is wanted; where it is not, the line is there and then it is not.
fn line(
    notice: &Notice,
    area: Rect,
    theme: Theme,
    press: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    away: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> gpui_kit::AnyElement {
    let words = SharedString::from(notice.text.clone());
    // A click on the button is not also a click on the words, which put the line away. The button stands in a well of its own, so that it
    // is not read as the last words of the sentence.
    let button = notice.action.as_ref().map(|action| {
        let chip = controls::chip("window-notice-action", action.label(), theme).on(Tone::Sunken).bright(true).on_click(move |event, window, cx| {
            cx.stop_propagation();
            press(event, window, cx);
        });
        div().flex_none().rounded_full().tone(&theme, Tone::Sunken).child(probe::named(chip, || "window-notice-action".to_string()))
    });
    let body = div()
        .id("window-notice")
        .h(px(HEIGHT))
        .max_w(px(WIDTH_MOST.min((area.w - 2.0 * design::MD).max(0.0))))
        .pl(px(design::MD))
        .pr(px(if button.is_some() { 2.0 } else { design::MD }))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .rounded_full()
        .tone(&theme, Tone::Floating)
        .text_size(px(12.0))
        .text_color(theme.text)
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(away)
        .when(notice.bad, |body| body.child(glyph(assets::ALERT, controls::ICON, theme.danger)))
        .child(div().min_w_0().truncate().child(words))
        .children(button);
    let body = probe::named(body, || "window-notice".to_string());
    let (id, lasts) = (notice.id, notice.lasts);
    let body = match lasts {
        Some(lasts) if widgets::moves() => body
            .with_animation(("window-notice-in", id), Animation::new(lasts), move |body, delta| {
                body.opacity(widgets::Motion::clear(delta, lasts, widgets::FADE, widgets::Motion::SLOW))
            })
            .into_any_element(),
        _ => widgets::eased(widgets::moves(), body, ("window-notice-in", id), widgets::FADE, |body, done| body.opacity(widgets::settle(done)))
            .into_any_element(),
    };
    div().absolute().left(px(area.x)).w(px(area.w)).bottom(px(FOOT)).flex().justify_center().child(body).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remove(path: &str) -> Action {
        Action::RemoveWorktree(PathBuf::from(path))
    }

    fn words_of(notices: &Notices) -> String {
        notices.shown().map(|notice| notice.text.clone()).unwrap_or_default()
    }

    #[test]
    fn a_line_shows_its_words_until_its_time_is_up_and_then_it_is_gone() {
        let mut notices = Notices::default();
        assert!(notices.shown().is_none());
        let timer = notices.say("Archived", false).expect("a timer for the line");
        assert_eq!(words_of(&notices), "Archived");
        assert_eq!(timer.wait, SETTLED);
        assert!(notices.shown().is_some_and(|notice| !notice.bad && notice.action.is_none() && notice.lasts == Some(SETTLED)));
        assert!(notices.expire(timer.serial));
        assert!(notices.shown().is_none());
        assert!(!notices.expire(timer.serial), "there is nothing left for the timer to take");
    }

    #[test]
    fn a_line_of_two_sentences_stays_long_enough_to_be_read_and_the_next_line_takes_its_place() {
        let mut notices = Notices::default();
        let said = notices
            .tell_to_read("Cursio is set up for Claude Code and Codex. You can undo it in Settings, Agents.")
            .expect("a timer");
        assert_eq!(said.wait, READ);
        assert!(READ > SETTLED, "more than the time of a word");
        assert!(notices.shown().is_some_and(|notice| !notice.bad && notice.action.is_none() && notice.lasts == Some(READ)));
        // Blanks say nothing, and what is up stays.
        assert!(notices.tell_to_read("   ").is_none());
        assert_eq!(words_of(&notices), "Cursio is set up for Claude Code and Codex. You can undo it in Settings, Agents.");
        let next = notices.say("Archived", false).expect("a timer");
        assert_eq!(words_of(&notices), "Archived");
        assert!(!notices.expire(said.serial), "the timer of the old line takes nothing of the new one");
        assert!(notices.expire(next.serial));
    }

    #[test]
    fn a_line_that_says_something_went_wrong_stays_longer() {
        let mut notices = Notices::default();
        let plain = notices.say("Worktree removed", false).expect("a timer");
        let bad = notices.say("Worktree kept: notes.txt is not committed", true).expect("a timer");
        assert_eq!((plain.wait, bad.wait), (SETTLED, TROUBLED));
        assert!(bad.wait > plain.wait);
        assert!(notices.shown().is_some_and(|notice| notice.bad && notice.lasts == Some(TROUBLED)));
    }

    #[test]
    fn a_new_line_takes_the_place_of_the_one_that_was_up_and_the_timer_of_the_old_one_takes_nothing() {
        let mut notices = Notices::default();
        let first = notices.say("one", false).expect("a timer");
        let first_id = notices.shown().map(|notice| notice.id);
        let second = notices.say("two", true).expect("a timer");
        assert_eq!(words_of(&notices), "two");
        assert_ne!(notices.shown().map(|notice| notice.id), first_id, "it is another line: it comes in again");
        assert!(!notices.expire(first.serial), "the first line's timer finds another line");
        assert_eq!(words_of(&notices), "two");
        assert!(notices.expire(second.serial));
        // Words that are only blanks are no line, and the one that is up stays.
        notices.say("three", false);
        assert!(notices.say(" \n\t ", false).is_none());
        assert_eq!(words_of(&notices), "three");
    }

    #[test]
    fn the_words_are_one_line() {
        let mut notices = Notices::default();
        notices.say("Stopped.\n  The setup said   \"no\"\t", false);
        assert_eq!(words_of(&notices), "Stopped. The setup said \"no\"");
    }

    #[test]
    fn a_line_with_a_button_waits_for_the_person_and_keeps_its_button_while_it_shows() {
        let mut notices = Notices::default();
        let earlier = notices.say("Archived", false).expect("a timer");
        notices.ask("Task cancelled. Its worktree is still there", remove("/p/w"));
        assert!(notices.waits());
        assert_eq!(notices.shown().and_then(|notice| notice.action.clone()), Some(remove("/p/w")));
        assert_eq!(notices.shown().and_then(|notice| notice.lasts), None, "it has no time: it waits");
        assert!(!notices.expire(earlier.serial), "the timer of the line before does not take it");
        assert!(!notices.expire(notices.shown().map_or(0, |notice| notice.id)), "nor does its own id: a timer is never started for it");
        assert!(notices.waits());
        // What the shell tells of the same thing, in the same words, is the line itself: the button stays and no timer starts.
        assert!(notices.tell("Task cancelled. Its worktree is still there").is_none());
        assert_eq!(notices.shown().and_then(|notice| notice.action.clone()), Some(remove("/p/w")));
        assert!(notices.tell("Task cancelled.  Its worktree\nis still there").is_none(), "the same words are the same, whatever the blanks");
    }

    #[test]
    fn other_words_take_the_place_of_a_line_that_waits_and_its_button_goes_with_it() {
        let mut notices = Notices::default();
        notices.ask("Task cancelled. Its worktree is still there", remove("/p/w"));
        let timer = notices.tell("alpha was archived.").expect("a timer");
        assert_eq!(words_of(&notices), "alpha was archived.");
        assert!(!notices.waits());
        assert!(notices.press().is_none(), "the button is gone");
        assert!(notices.expire(timer.serial));
    }

    #[test]
    fn pressing_the_button_gives_its_action_once_and_ends_the_line() {
        let mut notices = Notices::default();
        notices.ask("Task cancelled. Its worktree is still there", remove("/p/w"));
        assert_eq!(notices.press(), Some(remove("/p/w")));
        assert!(notices.shown().is_none());
        assert_eq!(notices.press(), None, "a second press finds nothing");
        // A line that has no button is not ended by a press that was meant for another line.
        notices.say("Worktree removed", false);
        assert_eq!(notices.press(), None);
        assert_eq!(words_of(&notices), "Worktree removed");
    }

    #[test]
    fn esc_or_a_click_puts_away_any_line_and_says_whether_there_was_one() {
        let mut notices = Notices::default();
        assert!(!notices.dismiss(), "no line, nothing put away");
        notices.ask("Task cancelled. Its worktree is still there", remove("/p/w"));
        assert!(notices.dismiss());
        assert!(notices.shown().is_none() && !notices.waits());
        notices.say("Worktree removed", false);
        assert!(notices.dismiss());
        assert!(!notices.dismiss());
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod window_tests {
    use super::*;
    use crate::workspace::popover_kit as kit;
    use gpui_kit::{AnyWindowHandle, Entity, FocusHandle, Render, TestAppContext};
    use std::cell::Cell;

    /// A window with the line over a field that has the keyboard, as the workspace has it over a pane. Where the panes are, and how often
    /// the button was pressed and the words were clicked, are the test's.
    struct Stage {
        notices: Notices,
        area: Rect,
        keys: FocusHandle,
        pressed: Rc<Cell<u32>>,
        away: Rc<Cell<u32>>,
    }

    impl Render for Stage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (pressed, away) = (self.pressed.clone(), self.away.clone());
            div()
                .size_full()
                .relative()
                .child(div().id("keys").track_focus(&self.keys).size_full())
                .children(self.notices.shown().map(|notice| {
                    line(
                        notice,
                        self.area,
                        kit::theme(),
                        move |_, _, _| pressed.set(pressed.get() + 1),
                        move |_, _, _| away.set(away.get() + 1),
                    )
                }))
        }
    }

    type Staged = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Stage>, Rc<Cell<u32>>, Rc<Cell<u32>>);

    fn stage(cx: &mut TestAppContext, asking: bool, bad: bool) -> Staged {
        let (pressed, away) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let (heard_pressed, heard_away) = (pressed.clone(), away.clone());
        let (guard, handle, view) = kit::window(cx, move |window, cx| {
            let mut notices = Notices::default();
            if asking {
                notices.ask("Task cancelled. Its worktree is still there", Action::RemoveWorktree(PathBuf::from("/p/w")));
            } else {
                notices.say("Worktree removed", bad);
            }
            let keys = cx.focus_handle();
            window.focus(&keys, cx);
            Stage { notices, area: Rect::new(100.0, 44.0, 600.0, 400.0), keys, pressed: heard_pressed, away: heard_away }
        });
        (guard, handle, view, pressed, away)
    }

    fn spot(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> Option<[f32; 4]> {
        kit::spots(cx, handle, "window-notice").get(name).copied()
    }

    #[gpui_kit::test]
    fn the_line_is_28_points_high_at_the_foot_of_the_window_in_the_middle_of_the_panes_with_its_button_inside_it(cx: &mut TestAppContext) {
        let (_guard, handle, _view, _, _) = stage(cx, true, false);
        let body = spot(cx, handle, "window-notice").expect("the line is drawn");
        let button = spot(cx, handle, "window-notice-action").expect("the button is drawn");
        assert!((body[3] - HEIGHT).abs() <= 1.0, "28 points high: {body:?}");
        assert!((body[0] + body[2] / 2.0 - (100.0 + 600.0 / 2.0)).abs() <= 1.5, "in the middle of the panes: {body:?}");
        let window = cx.update_window(handle, |_, window, _| f32::from(window.viewport_size().height)).expect("the window is open");
        assert!((window - (body[1] + body[3]) - FOOT).abs() <= 1.5, "{FOOT} points above the foot of the window, over the edge of the panes: {body:?} in {window}");
        assert!(window - body[1] - body[3] < INSET, "so the line stands over the strip the panes leave at the foot");
        assert!(
            button[0] >= body[0] && button[0] + button[2] <= body[0] + body[2] && button[1] >= body[1] && button[1] + button[3] <= body[1] + body[3],
            "the button is in the line: {body:?} {button:?}"
        );
        assert!(button[0] > body[0] + body[2] / 2.0, "and at its end, after the words: {body:?} {button:?}");
    }

    #[gpui_kit::test]
    fn a_line_without_a_button_draws_none_and_one_that_went_wrong_is_one_row_as_well(cx: &mut TestAppContext) {
        let (_guard, handle, view, _, _) = stage(cx, false, false);
        assert!(spot(cx, handle, "window-notice").is_some());
        assert!(spot(cx, handle, "window-notice-action").is_none(), "no action, no button");
        let plain = spot(cx, handle, "window-notice").expect("the line");
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |stage, cx| {
                stage.notices.say("Worktree kept: notes.txt is not committed", true);
                cx.notify();
            })
        })
        .expect("the window is open");
        let bad = spot(cx, handle, "window-notice").expect("the line");
        assert!((plain[3] - bad[3]).abs() <= 0.5, "one row, whatever it says: {plain:?} {bad:?}");
        assert!(spot(cx, handle, "window-notice-action").is_none(), "a line that says what went wrong has no button of its own");
        // One that waits takes the place of it, and has its button.
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |stage, cx| {
                stage.notices.ask("Task cancelled. Its worktree is still there", Action::RemoveWorktree(PathBuf::from("/p/w")));
                cx.notify();
            })
        })
        .expect("the window is open");
        assert!(spot(cx, handle, "window-notice-action").is_some(), "a line that waits has its button");
    }

    #[gpui_kit::test]
    fn the_button_is_pressed_once_for_a_click_the_words_put_the_line_away_and_the_keyboard_stays_where_it_was(cx: &mut TestAppContext) {
        let (_guard, handle, view, pressed, away) = stage(cx, true, false);
        let focused = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.read(cx).keys.is_focused(window)).expect("the window is open");
        assert!(focused(cx), "the field has the keyboard to begin with");
        kit::click(cx, handle, "window-notice", "window-notice-action");
        assert_eq!((pressed.get(), away.get()), (1, 0), "the button is not also a click on the words");
        assert!(focused(cx), "a click on the button does not take the keyboard");
        let body = spot(cx, handle, "window-notice").expect("the line");
        kit::click_at(cx, handle, body[0] + 20.0, body[1] + body[3] / 2.0);
        assert_eq!((pressed.get(), away.get()), (1, 1), "a click on the words is a click on the words");
        assert!(focused(cx), "and does not take the keyboard either");
    }
}
