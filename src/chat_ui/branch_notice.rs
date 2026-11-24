//! The line over the field that says the branch of the folder is not the one the Thread was on (Synara's
//! `ComposerBranchMismatchBanner` says the same): somebody switched the folder to another branch while the Thread stood still, and the next message will be written there. It is TOLD and never
//! acted on: no button of it switches a branch, and nothing in the Thread changes by it.
//!
//! The Thread's branch is what it remembers (`Record`): the branch the folder was on when the Thread first looked, and again whenever the Thread moved on its own, that is while its
//! agent works (an agent that switches branches itself is following its own work, not drifting) and when a message of the person was sent (the line said that sending moves the Thread,
//! and it has). A Worktree has its own branch that nobody switches under it, so a Thread in one never has the line; neither has a folder that is no repository, or a Thread that
//! was never given a source to ask (`set_where_source`). The rule (`notice`) and the memory (`Record::see`) are plain data, tested with no window. The memory also keeps the branches of the
//! folder on which the agent was at work, which is what the tip of the chain asks to say that the folder is on one where it has not (`Record::unworked`, b3382).

use super::branch_chip::WhereNow;
use super::*;

/// What the line says: the branch the Thread is on, and the one the folder is on now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Notice {
    pub from: String,
    pub to: String,
}

/// The longest a branch is in the line: a longer name is cut between whole clusters with an ellipsis (the Branch view has all of it).
const MOST: usize = 40;

impl Notice {
    /// The sentence, with the branch that the next message moves the Thread to.
    pub(super) fn words(&self) -> String {
        tr_f!("Sending a message will move this Thread to {}", chat_options::short(&self.to, MOST))
    }

    /// The two names as code: `feature/x -> main`.
    pub(super) fn code(&self) -> String {
        format!("{} -> {}", chat_options::short(&self.from, MOST), chat_options::short(&self.to, MOST))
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

impl ChatView {
    /// The line over the field, for this frame: one dim line, a warning mark, the sentence and the two names as code. It looks at the Thread first (`Record::see`), so a branch that the
    /// agent switched itself, or that a message moved, is not a difference. Nothing is drawn while a card of a question stands over the field, or where the Thread is over.
    pub(super) fn notice_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-where-notice");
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
        let notice = notice(self.memory.branch.branch(), now.as_ref())?;
        let theme = self.theme;
        let code = div()
            .flex_none()
            .max_w(px(260.0))
            .truncate()
            .font_family(self.mono.clone())
            .text_size(px(META - 0.5))
            .text_color(theme.text_faint)
            .child(SharedString::from(notice.code()));
        let line = div()
            .w_full()
            .min_w_0()
            .pb(px(S2))
            .px(px(S2))
            .flex()
            .items_center()
            .gap(px(S2))
            .child(div().flex_none().child(glyph(assets::ALERT, crate::controls::ICON_SMALL, theme.warn)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(notice.words())))
            .child(named(code, || "chat-where-notice-code".to_string()));
        Some(named(line, || "chat-where-notice".to_string()).into_any_element())
    }
}
