//! The line over the field that says the branch of the folder is not the one the Thread was on (Synara's
//! `ComposerBranchMismatchBanner` says the same): somebody switched the folder to another branch while the Thread stood still, and the next message will be written there. It says so,
//! and it has the way back in its own button, `Checkout {branch}`: where the folder has no change of a file that git knows, the press switches it at once; where it has, the line asks
//! what to do with the changes first, as Cursor's tray does: `Stash` puts them aside, `Commit` makes a checkpoint commit of them on the branch the folder is on, and `Discard` throws them away
//! after a second press. What is asked of git is the window's (`workspace/git_bar/checkout.rs`), and the answer comes back through `ChatView::checkout_answer`.
//!
//! The Thread's branch is what it remembers (`Record`): the branch the folder was on when the Thread first looked, and again whenever the Thread moved on its own, that is while its
//! agent works (an agent that switches branches itself is following its own work, not drifting) and when a message of the person was sent (the line said that sending moves the Thread,
//! and it has). A Worktree has its own branch that nobody switches under it, so a Thread in one never has the line; neither has a folder that is no repository, or a Thread that
//! was never given a source to ask (`set_where_source`). The rule (`notice`), the memory (`Record::see`) and what a press leads to (`Moving::after`) are plain data, tested with no window. The memory also keeps the branches of the
//! folder on which the agent was at work, which is what the tip of the chain asks to say that the folder is on one where it has not (`Record::unworked`, b3382).

use super::branch_chip::WhereNow;
use super::*;
use gpui_kit::component::Disableable as _;

/// What the line says: the branch the Thread is on, and the one the folder is on now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Notice {
    pub from: String,
    pub to: String,
}

/// The longest a branch is in the line: a longer name is cut between whole clusters with an ellipsis (the Branch view has all of it).
const MOST: usize = 40;

/// The longest a branch is in the label of the button: the button is a small one, and the line has the whole name in its code.
const MOST_IN_BUTTON: usize = 24;

impl Notice {
    /// The sentence, with the branch that the next message moves the Thread to.
    pub(super) fn words(&self) -> String {
        tr_f!("Sending a message will move this Thread to {}", chat_options::short(&self.to, MOST))
    }

    /// The two names as code: `feature/x -> main`.
    pub(super) fn code(&self) -> String {
        format!("{} -> {}", chat_options::short(&self.from, MOST), chat_options::short(&self.to, MOST))
    }

    /// The label of the button that takes the folder back: the branch the Thread is on.
    pub(super) fn button(&self) -> String {
        tr_f!("Checkout {}", chat_options::short(&self.from, MOST_IN_BUTTON))
    }
}

/// What the person chose to be done with the changes of the folder that stand in the way of the switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckoutWay {
    /// Nothing: the first press, which switches a folder that has no change in the way and asks about one that has.
    Plain,
    /// Put the changes aside (`git stash`), then switch.
    Stash,
    /// Commit the changes to the branch the folder is on, then switch.
    Commit,
    /// Throw the changes away, then switch.
    Discard,
}

/// What the window answers to a press of `Checkout`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckoutAnswer {
    /// The folder is on the branch; the words say what was done with the changes, where there were any (none where there were none).
    Went(String),
    /// This many changed files stand in the way, and nothing was touched: the line asks what to do with them.
    InTheWay(usize),
    /// It did not go, in the panel's words.
    Failed(String),
}

/// A button of the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Checkout,
    Stash,
    Commit,
    Discard,
    Cancel,
}

/// Where a press of `Checkout` has got to: what the line shows and what the next press does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Moving {
    /// Nothing asked yet: the line has `Checkout {branch}`.
    #[default]
    Idle,
    /// The window is at it: the button waits, and is not pressed twice.
    Working,
    /// This many changed files stand in the way: the line asks `Stash`, `Commit` or `Discard`.
    Asking(usize),
    /// `Discard` was pressed once: the line asks again before it throws the changes away.
    Sure(usize),
}

impl Moving {
    /// Where a press leads, and what it asks of the window (the way, for the branch the Thread is on): the first press goes plain; the choice of what to do with the changes goes with that
    /// choice, but `Discard` is asked twice; `Cancel` leaves the line as it was. A press of a button that the line does not have now does nothing.
    pub(super) fn after(self, press: Press) -> (Moving, Option<CheckoutWay>) {
        match (self, press) {
            (Moving::Idle, Press::Checkout) => (Moving::Working, Some(CheckoutWay::Plain)),
            (Moving::Asking(_), Press::Stash) => (Moving::Working, Some(CheckoutWay::Stash)),
            (Moving::Asking(_), Press::Commit) => (Moving::Working, Some(CheckoutWay::Commit)),
            (Moving::Asking(count), Press::Discard) => (Moving::Sure(count), None),
            (Moving::Sure(_), Press::Discard) => (Moving::Working, Some(CheckoutWay::Discard)),
            (Moving::Asking(_) | Moving::Sure(_), Press::Cancel) => (Moving::Idle, None),
            (same, _) => (same, None),
        }
    }

    /// Where the window's answer leaves the line.
    pub(super) fn answered(answer: &CheckoutAnswer) -> Moving {
        match answer {
            CheckoutAnswer::InTheWay(count) => Moving::Asking(*count),
            CheckoutAnswer::Went(_) | CheckoutAnswer::Failed(_) => Moving::Idle,
        }
    }

    /// What the line says besides the notice while it asks: how many files stand in the way of the branch, or what the second press of `Discard` throws away.
    fn question(self, branch: &str) -> Option<String> {
        match self {
            Moving::Asking(count) => Some(tr_n!(count, "{n} changed file stands in the way of {branch}:", "{n} changed files stand in the way of {branch}:", branch = chat_options::short(branch, MOST_IN_BUTTON))),
            Moving::Sure(count) => Some(tr_n!(count, "Throw away {n} changed file for good?", "Throw away {n} changed files for good?")),
            Moving::Idle | Moving::Working => None,
        }
    }
}

/// How many branches of a folder the Thread keeps as ones that its agent worked on: the last of them, so that a Thread that goes through many is a few names and not a log.
const WORKED_MOST: usize = 16;

/// What the Thread remembers of its branch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Record {
    folder: String,
    branch: Option<String>,
    sent: usize,
    /// The branches of this folder that the agent was at work on, oldest first (b3382). Of the folder alone: another folder is the start of the Thread's story again.
    worked: Vec<String>,
}

impl Record {
    /// Looks at one frame: `folder` is the folder the Thread works in, `now` where it stands, `working` whether the agent is at work and `sent` how many messages of the person have
    /// gone to the agent. The branch is taken at the first sight of a folder, followed while the agent works, and taken again when a message was sent; at any other time it is kept,
    /// which is what makes a branch that somebody switched under it show. The branch of every frame in which the agent is at work is one that it has worked on (`unworked`); a frame that knows
    /// nothing of the branch (no source yet, no repository) does not make the Thread forget where the agent worked in the same folder.
    pub(super) fn see(&mut self, folder: &str, now: Option<&WhereNow>, working: bool, sent: usize) {
        let mut worked = if self.folder == folder { std::mem::take(&mut self.worked) } else { Vec::new() };
        let Some(branch) = now.filter(|now| !now.worktree).and_then(|now| now.branch.as_deref()).map(str::trim).filter(|branch| !branch.is_empty()) else {
            *self = Record { folder: folder.to_string(), branch: None, sent, worked };
            return;
        };
        if working && !worked.iter().any(|seen| seen == branch) {
            if worked.len() == WORKED_MOST {
                worked.remove(0);
            }
            worked.push(branch.to_string());
        }
        if self.folder != folder || self.branch.is_none() || working || self.sent != sent {
            *self = Record { folder: folder.to_string(), branch: Some(branch.to_string()), sent, worked };
        } else {
            self.worked = worked;
        }
    }

    /// The branch the Thread is on.
    pub(super) fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }

    /// Whether the folder stands on a branch that the agent has not worked on: it worked on another of this folder and never on this one. A Thread whose agent has worked nowhere yet has no such
    /// branch (a new Thread is on one that it has not touched, and that says nothing), and neither has a Worktree, a folder that is no repository or a name that is blank.
    pub(super) fn unworked(&self, now: Option<&WhereNow>) -> bool {
        let Some(branch) = now.filter(|now| !now.worktree).and_then(|now| now.branch.as_deref()).map(str::trim).filter(|branch| !branch.is_empty()) else {
            return false;
        };
        !self.worked.is_empty() && !self.worked.iter().any(|seen| seen == branch)
    }
}

/// The line, where it is due: the Thread's branch is not the one the folder is on now. None for a Worktree, for a folder that is no repository and for a Thread that remembers no
/// branch yet.
pub(super) fn notice(recorded: Option<&str>, now: Option<&WhereNow>) -> Option<Notice> {
    let now = now.filter(|now| !now.worktree)?;
    let to = now.branch.as_deref().map(str::trim).filter(|branch| !branch.is_empty())?;
    let from = recorded.filter(|from| *from != to)?;
    Some(Notice { from: from.to_string(), to: to.to_string() })
}

/// The names of the probes of the line's buttons, forgotten at the start of each frame so that a button the line has no more is gone for a script too.
const BUTTONS: [&str; 5] = ["chat-where-checkout", "chat-where-stash", "chat-where-commit", "chat-where-discard", "chat-where-cancel"];

impl ChatView {
    /// The line over the field, for this frame: one dim line, a warning mark, the sentence, the two names as code and the button that takes the folder back (`Checkout {branch}`); while the
    /// line asks what to do with the changes that stand in the way, the question and its buttons instead. It looks at the Thread first (`Record::see`), so a branch that the
    /// agent switched itself, or that a message moved, is not a difference. Nothing is drawn while a card of a question stands over the field, or where the Thread is over.
    pub(super) fn notice_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-where-notice");
        BUTTONS.iter().for_each(|name| forget_named(name));
        let (open, working, sent) = {
            let terminal = self.terminal.read(cx);
            match terminal.chat() {
                Some(log) => (!log.over, log.working.is_some(), log.items.iter().filter(|item| matches!(item, Item::User { queued: false, .. })).count()),
                None => (false, false, 0),
            }
        };
        let folder = self.where_path(cx);
        let now = self.where_now(cx);
        self.memory.branch.see(&folder, now.as_ref(), working, sent);
        if asking || !open {
            return None;
        }
        let Some(notice) = notice(self.memory.branch.branch(), now.as_ref()) else {
            // The folder is on the Thread's branch (or the Thread is no longer in one that drifts): what was asked is over.
            self.memory.checkout = Moving::Idle;
            return None;
        };
        let theme = self.theme;
        let moving = self.memory.checkout;
        let line = div().w_full().min_w_0().pb(px(S2)).px(px(S2)).flex().items_center().gap(px(S2));
        let mark = div().flex_none().child(glyph(assets::ALERT, crate::controls::ICON_SMALL, theme.warn));
        let text = |words: String| div().min_w_0().truncate().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(words));
        let line = match moving.question(&notice.from) {
            // The question and its buttons: they go under the question where the pane is narrow.
            Some(question) => {
                let buttons = match moving {
                    Moving::Sure(_) => vec![self.checkout_button("chat-where-discard", tr!("Discard"), Press::Discard, false, cx), self.checkout_button("chat-where-cancel", tr!("Cancel"), Press::Cancel, false, cx)],
                    _ => vec![
                        self.checkout_button("chat-where-stash", tr!("Stash"), Press::Stash, false, cx),
                        self.checkout_button("chat-where-commit", tr!("Commit"), Press::Commit, false, cx),
                        self.checkout_button("chat-where-discard", tr!("Discard"), Press::Discard, false, cx),
                        self.checkout_button("chat-where-cancel", tr!("Cancel"), Press::Cancel, false, cx),
                    ],
                };
                line.flex_wrap().gap_y(px(S1)).child(mark).child(text(question).flex_none()).children(buttons)
            }
            None => {
                let code = div()
                    .flex_shrink_1()
                    .min_w_0()
                    .max_w(px(260.0))
                    .truncate()
                    .font_family(self.mono.clone())
                    .text_size(px(META - 0.5))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(notice.code()));
                let working = moving == Moving::Working;
                let label = if working { tr!("Switching\u{2026}").to_string() } else { notice.button() };
                let button = self.checkout_button("chat-where-checkout", label, Press::Checkout, working, cx);
                line.child(mark).child(text(notice.words()).flex_1()).child(named(code, || "chat-where-notice-code".to_string())).child(button)
            }
        };
        Some(named(line, || "chat-where-notice".to_string()).into_any_element())
    }

    /// One button of the line: the small raised one of the error lines, named for a script. A button that waits (`Switching…`) is not pressed.
    fn checkout_button(&self, name: &'static str, label: impl Into<SharedString>, press: Press, waiting: bool, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        let button = cards::error_button(Button::new(name).label(label), self.theme, cx)
            .flex_none()
            .key_context(crate::controls::stop_context(name))
            .disabled(waiting)
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.checkout_press(press, cx)).ok();
            });
        named(button, move || name.to_string()).into_any_element()
    }

    /// A press on one of the buttons of the line: what it leads to, and, where it is a way to take the folder to the Thread's branch, the window is asked.
    fn checkout_press(&mut self, press: Press, cx: &mut Context<Self>) {
        let (next, way) = self.memory.checkout.after(press);
        self.memory.checkout = next;
        if let (Some(way), Some(branch)) = (way, self.memory.branch.branch().map(str::to_string)) {
            cx.emit(ChatEvent::Checkout { branch, way });
        }
        cx.notify();
    }

    /// What the window answers to a press of `Checkout`: the line goes on to what the answer says, and the Thread says what was done with the changes, or what went wrong.
    pub fn checkout_answer(&mut self, answer: CheckoutAnswer, cx: &mut Context<Self>) {
        self.memory.checkout = Moving::answered(&answer);
        match answer {
            CheckoutAnswer::Went(words) if !words.is_empty() => self.put_note(&words, false, cx),
            CheckoutAnswer::Failed(words) => self.put_note(&words, true, cx),
            CheckoutAnswer::Went(_) | CheckoutAnswer::InTheWay(_) => {}
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_press_goes_plain_and_waits_for_the_answer() {
        assert_eq!(Moving::Idle.after(Press::Checkout), (Moving::Working, Some(CheckoutWay::Plain)));
        assert_eq!(Moving::Working.after(Press::Checkout), (Moving::Working, None), "never twice at once");
    }

    #[test]
    fn changes_in_the_way_are_asked_about_and_the_choice_goes_with_its_way() {
        let asked = Moving::answered(&CheckoutAnswer::InTheWay(3));
        assert_eq!(asked, Moving::Asking(3));
        assert_eq!(asked.after(Press::Stash), (Moving::Working, Some(CheckoutWay::Stash)));
        assert_eq!(asked.after(Press::Commit), (Moving::Working, Some(CheckoutWay::Commit)));
        assert_eq!(asked.after(Press::Cancel), (Moving::Idle, None), "cancel asks nothing of the window");
    }

    #[test]
    fn discard_is_asked_twice_and_cancel_goes_back_from_the_second_question_too() {
        let (sure, asks) = Moving::Asking(2).after(Press::Discard);
        assert_eq!((sure, asks), (Moving::Sure(2), None), "the first press throws nothing away");
        assert_eq!(sure.after(Press::Discard), (Moving::Working, Some(CheckoutWay::Discard)));
        assert_eq!(sure.after(Press::Cancel), (Moving::Idle, None));
    }

    #[test]
    fn a_press_of_a_button_the_line_does_not_have_now_does_nothing() {
        assert_eq!(Moving::Idle.after(Press::Stash), (Moving::Idle, None));
        assert_eq!(Moving::Idle.after(Press::Discard), (Moving::Idle, None));
        assert_eq!(Moving::Working.after(Press::Cancel), (Moving::Working, None));
        assert_eq!(Moving::Sure(1).after(Press::Stash), (Moving::Sure(1), None), "the second question has two buttons");
    }

    #[test]
    fn an_answer_that_is_no_question_gives_the_button_back() {
        assert_eq!(Moving::answered(&CheckoutAnswer::Went(String::new())), Moving::Idle);
        assert_eq!(Moving::answered(&CheckoutAnswer::Failed("no".into())), Moving::Idle);
    }

    #[test]
    fn the_button_names_the_branch_the_thread_is_on_and_a_long_name_is_cut() {
        let notice = Notice { from: "feature/x".into(), to: "main".into() };
        assert!(notice.button().contains("feature/x"), "the button names the branch of the Thread: {}", notice.button());
        let long = Notice { from: "feature/a-very-long-name-for-a-branch-that-goes-on".into(), to: "main".into() };
        let words_before_the_name = notice.button().chars().count() - "feature/x".chars().count();
        assert!(long.button().chars().count() <= words_before_the_name + MOST_IN_BUTTON, "{}", long.button());
        assert!(long.button().ends_with('\u{2026}'), "{}", long.button());
    }

    #[test]
    fn what_the_line_asks_says_how_many_files_and_which_branch() {
        let one = Moving::Asking(1).question("main").expect("a question");
        let four = Moving::Asking(4).question("main").expect("a question");
        assert!(one.contains('1') && one.contains("main"), "{one}");
        assert!(four.contains('4') && four.contains("main"), "{four}");
        assert_ne!(one.replace('1', "4"), four, "one file and four files are not said with the same words");
        let sure = Moving::Sure(2).question("main").expect("a question");
        assert!(sure.contains('2'), "the second question says how many are thrown away: {sure}");
        assert!(Moving::Idle.question("main").is_none() && Moving::Working.question("main").is_none());
    }
}
