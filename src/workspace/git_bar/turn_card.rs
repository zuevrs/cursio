//! The card of what a turn did in git (`b2072`, N17; the data is `chat::GitCard`, the drawing `chat_ui/git_turn_card.rs`), from the window's side. It is a child of
//! the line over the field (`git_bar.rs`), whose follow sees a turn begin and end, and whose push it hears of.
//!
//! Nothing here reads the words of an agent's commands or its tool rows: what HEAD of the folder stood at when a turn began is read (away from the window) a
//! moment after the follow of the line over the field saw the turn begin, and when it ends the commits that HEAD's log says were made since are read
//! (`gitops::turn::made_since`). So a commit counts whoever made it (the agent, a hook, the person from the panel while the turn went on), and a pull, a
//! checkout or a reset counts for none. A turn that made no commit has no card; a Thread on another computer has none (its git is not this one's).
//!
//! The card goes under the end of its turn (`ChatLog::put_under_turn`) and is kept up to date from what the window already knows: the pull request of the
//! branch as `ship`'s poll read it (a card shows it while the pull request's head is one of its commits), a push of the line's own that runs, and one that
//! was refused. Nothing is asked of GitHub here.

use super::*;
use crate::chat::{GitCard, GitRow, Item, Pull, PullState};
use crate::chat::CiLine;
use crate::chat_ui::GitAct;
use crate::gitops::{self, turn};
use std::collections::HashMap;

/// A turn that was seen to begin in the Thread of a pane in front: the folder, the commit that HEAD stood at (read a moment after), the place of its footer once
/// it ended, and the read that is under way.
struct Began {
    root: PathBuf,
    base: Option<String>,
    ended: Option<usize>,
    work: Option<Task<()>>,
}

/// What the window keeps for the cards of its Threads.
#[derive(Default)]
pub(super) struct Cards {
    turns: HashMap<PaneId, Began>,
    /// What the cards of a Thread were last made to say of its folder's pull request and of a push of the line's own: a card is changed only when this changes (and the
    /// first time the Thread is in front, whatever it is).
    seen: HashMap<PaneId, (Option<gitops::Pr>, bool, bool)>,
}

/// The pull request as a card says it.
pub(super) fn pull_of(pr: &gitops::Pr) -> Pull {
    let state = match (pr.state, pr.draft) {
        (gitops::PrState::Open, true) => PullState::Draft,
        (gitops::PrState::Open, false) => PullState::Open,
        (gitops::PrState::Merged, _) => PullState::Merged,
        (gitops::PrState::Closed, _) => PullState::Closed,
    };
    Pull { number: pr.number, title: pr.title.clone(), state, url: pr.url.clone() }
}

/// Whether the pull request is the one that this card's commits went into: it is from the card's branch, and its head is one of the card's commits (where
/// GitHub did not say its head, the branch alone says it).
pub(super) fn pull_fits(pr: &gitops::Pr, card: &GitCard) -> bool {
    card.branch.as_deref() == Some(pr.head.as_str()) && (pr.head_sha.is_empty() || card.has(&pr.head_sha))
}

impl Workspace {
    /// A turn began in the Thread of this pane (the follow of the line saw it): where HEAD of its folder stands is read, away from the window, as the commit that
    /// the turn began at. Only where the folder is on this computer.
    pub(super) fn git_card_began(&mut self, id: PaneId, root: PathBuf, place: &Place, cx: &mut Context<Self>) {
        if !matches!(place, Place::Here) {
            return;
        }
        let asked = root.clone();
        let work = cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let head = cx.background_executor().spawn(async move { gitops::head_oid(&at).ok() }).await;
            let _ = this.update(cx, |this, cx| this.git_card_based(id, asked, head, cx));
        });
        self.files.card.ship.bars.cards.turns.insert(id, Began { root, base: None, ended: None, work: Some(work) });
    }

    /// HEAD at the start of the turn was read. A folder with no commit yet, or no repository, has none: the turn has no card.
    fn git_card_based(&mut self, id: PaneId, root: PathBuf, head: Option<String>, cx: &mut Context<Self>) {
        let cards = &mut self.files.card.ship.bars.cards;
        let Some(began) = cards.turns.get_mut(&id).filter(|began| began.root == root) else { return };
        began.work = None;
        began.base = head;
        if began.base.is_none() {
            cards.turns.remove(&id);
        } else if began.ended.is_some() {
            self.git_card_read(id, cx);
        }
    }

    /// The turn of this pane ended (the follow of the line saw it): where its start is known, what it made is read.
    pub(super) fn git_card_ended(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let footer = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat().and_then(|log| log.items.iter().rposition(|item| matches!(item, Item::Footer { .. }))));
        let cards = &mut self.files.card.ship.bars.cards;
        let Some(began) = cards.turns.get_mut(&id) else { return };
        let Some(footer) = footer else {
            cards.turns.remove(&id);
            return;
        };
        began.ended = Some(footer);
        if began.base.is_some() && began.work.is_none() {
            self.git_card_read(id, cx);
        }
    }

    /// What the turn made is read, away from the window.
    fn git_card_read(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(began) = self.files.card.ship.bars.cards.turns.get_mut(&id) else { return };
        let (Some(base), Some(footer)) = (began.base.clone(), began.ended) else { return };
        let root = began.root.clone();
        let asked = root.clone();
        began.work = Some(cx.spawn(async move |this, cx| {
            let made = cx.background_executor().spawn(async move { turn::made_since(&asked, &base) }).await;
            let _ = this.update(cx, |this, cx| this.git_card_made(id, root, footer, made, cx));
        }));
    }

    /// What the turn made came back: the card is put under the turn's end, and the pull request that the window knows is brought to it at the next frame.
    fn git_card_made(&mut self, id: PaneId, root: PathBuf, footer: usize, made: Result<Option<turn::Turn>, gitops::Error>, cx: &mut Context<Self>) {
        self.files.card.ship.bars.cards.turns.remove(&id);
        let Ok(Some(turn)) = made else { return };
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else { return };
        let card = GitCard { root: root.display().to_string(), branch: turn.branch.clone(), turn, pull: None, pushing: false, rejected: None };
        if terminal.update(cx, |terminal, cx| terminal.chat_put_under_turn(footer, GitRow::Turn(card), cx)) {
            self.files.card.ship.bars.cards.seen.remove(&id);
            cx.notify();
        }
    }

    /// Called with every frame after the follow of the line has looked at the Threads in front: the cards of each Thread say of its folder's pull request and of a push of
    /// the line's own what the window knows now, and the line of how the checks of that pull request ended is put when they are done (`git_card_ci`). A card is changed only
    /// when what is known is not what it was last given.
    pub(super) fn git_card_follow(&mut self, front: &[(PaneId, PathBuf)], cx: &mut Context<Self>) {
        let lines = self.config.thread_ci_lines();
        let ship = &self.files.card.ship;
        let mut todo: Vec<(PaneId, PathBuf, Option<gitops::Pr>, bool)> = Vec::new();
        for (id, root) in front {
            let pr = ship.folders.get(root).and_then(|folder| folder.pr.as_ref()).and_then(|pr| pr.as_ref().ok()).and_then(|pr| pr.as_ref());
            let pushing = ship.bars.acting.as_ref().is_some_and(|acting| acting.push && acting.root == *root);
            // Compared where it stands: what is asked of every frame copies nothing.
            let told = ship.bars.cards.seen.get(id).is_some_and(|(seen, was, shown)| seen.as_ref() == pr && *was == pushing && *shown == lines);
            if !told {
                todo.push((*id, root.clone(), pr.cloned(), pushing));
            }
        }
        for (id, root, pr, pushing) in todo {
            let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else { continue };
            let at = root.display().to_string();
            // This runs inside the draw of the window (`Workspace::render`). A Thread that is told of a change while its window is on the update stack does not hear it (GPUI
            // skips an observer that needs the window), so its list would keep the old rows until something else woke the Thread: what is changed is changed after the frame.
            let (edited, edit_at, edit_pr) = (terminal.clone(), at.clone(), pr.clone());
            cx.defer(move |cx| {
                edited.update(cx, |terminal, cx| {
                    terminal.chat_git_edit(
                        |card, newest| {
                            if card.root != edit_at {
                                return false;
                            }
                            let pull = edit_pr.as_ref().filter(|pr| pull_fits(pr, card)).map(pull_of);
                            let mut changed = card.pull != pull;
                            card.pull = pull;
                            // A push that runs, and one that was refused, are of the newest card of the folder only: an older one is a turn that is over.
                            let running = newest && pushing;
                            changed |= card.pushing != running;
                            card.pushing = running;
                            if running && card.rejected.is_some() {
                                card.rejected = None;
                                changed = true;
                            }
                            changed
                        },
                        cx,
                    );
                });
            });
            // A line that waits for the Thread to be quiet is asked again at the next frame.
            let waits = self.git_card_ci(&terminal, &at, pr.as_ref(), lines, cx);
            let ship = &mut self.files.card.ship;
            if waits {
                ship.bars.cards.seen.remove(&id);
            } else {
                ship.bars.cards.seen.insert(id, (pr, pushing, lines));
            }
        }
    }

    /// A push of the line's own was refused: if the newest card of this folder is of the commit that HEAD is at, the card says so in the first line of why
    /// (and the red note that said it is not put: it would say it twice). True where the card took it.
    pub(super) fn git_card_rejected(&mut self, id: PaneId, root: &Path, why: &str, cx: &mut Context<Self>) -> bool {
        let Some(Ok(status)) = self.files.card.ship.bars.folders.get(root).and_then(|looked| looked.status.as_ref()) else { return false };
        let Some(head) = status.branch.oid.clone() else { return false };
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else { return false };
        let at = root.display().to_string();
        let first = crate::graphemes::head(why.lines().next().unwrap_or(why).trim(), 200).to_string();
        let mut took = false;
        terminal.update(cx, |terminal, cx| {
            terminal.chat_git_edit(
                |card, newest| {
                    if !newest || card.root != at || card.newest().is_none_or(|made| made.oid != head) {
                        return false;
                    }
                    took = true;
                    let changed = card.rejected.as_deref() != Some(first.as_str());
                    card.rejected = Some(first.clone());
                    changed
                },
                cx,
            );
        });
        took
    }

    /// A press on the card of what a turn did in git (`ChatEvent::GitCard`): the doors that already existed. The hash goes to the clipboard, the Branch view opens
    /// from where the press was, the pull request's page opens in the browser, and `Fix` puts what failed on this Thread's line.
    pub(in crate::workspace) fn git_card_pressed(&mut self, id: PaneId, act: GitAct, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            GitAct::CopyHash(oid) => self.ship_copy(oid, cx),
            GitAct::ViewCommit(from) => self.branch_open(id, from, window, cx),
            GitAct::OpenPull(url) => self.ship_open_url(&url, cx),
            GitAct::FixCi => self.git_card_fix_ci(id, window, cx),
        }
    }

    /// Whether the turn of this pane has been given the commit that HEAD stood at when it began (a test waits for it before it commits). Only the tests of the card
    /// that need a Unix (a stand-in `gh` that is a script) ask it, so Windows would count it unused.
    #[cfg(all(test, unix))]
    pub(in crate::workspace) fn git_card_has_base(&self, id: PaneId) -> bool {
        self.files.card.ship.bars.cards.turns.get(&id).is_some_and(|began| began.base.is_some())
    }

    /// The line of how the checks of this folder's pull request ended, for the Thread of `terminal`: made when they are done and the pull request is one of this Thread's
    /// (`ci_of`), put where what is new goes once the Thread is quiet, and hidden or shown again with the setting. True where a line is wanted and the Thread is at work, so
    /// that the follow asks again at the next frame.
    fn git_card_ci(&mut self, terminal: &Entity<Terminal>, root: &str, pr: Option<&gitops::Pr>, lines: bool, cx: &mut Context<Self>) -> bool {
        // After the frame, as the edit of the cards (`git_card_follow`): this is asked inside the draw of the window, where a Thread is not woken.
        let hides = terminal.clone();
        cx.defer(move |cx| {
            hides.update(cx, |terminal, cx| terminal.chat_hide_ci(!lines, cx));
        });
        let Some(pr) = pr.filter(|_| lines) else { return false };
        let wanted = terminal.read(cx).chat().and_then(|log| {
            let cards: Vec<&GitCard> = log.git_cards().filter(|card| card.root == root).collect();
            ci_of(pr, root, &cards).map(|line| (line, log.working.is_some()))
        });
        let Some((line, busy)) = wanted else { return false };
        if busy {
            return true;
        }
        let puts = terminal.clone();
        cx.defer(move |cx| {
            puts.update(cx, |terminal, cx| terminal.chat_put_ci(line, cx));
        });
        false
    }

    /// `Fix` on the line of failed checks: what failed is read away from the window (`ship::ci_told`, as the Board's `Fix CI` reads it) and put on the line of this Thread's agent,
    /// for the person to look over and send; nothing is sent. What cannot be read is said in the foot line of the pane.
    fn git_card_fix_ci(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let place = match ship::place_of(&self.config, self.machine.as_deref()) {
            Ok(place) => place,
            Err(why) => {
                self.say_for(id, why, true, TROUBLED, cx);
                return;
            }
        };
        let Some(root) = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat().and_then(|log| log.git_cards().last().map(|card| PathBuf::from(&card.root)))) else { return };
        cx.spawn_in(window, async move |this, cx| {
            let told = cx.background_executor().spawn(async move { ship::ci_told(&place, &root) }).await;
            let _ = this.update_in(cx, |this, window, cx| match told {
                Ok(gitops::Told::Prompt { text, .. }) => {
                    this.ask_agent_with(id, text, window, cx);
                }
                Ok(gitops::Told::Nothing(why)) => this.say_for(id, why, false, SETTLED, cx),
                Err(error) => this.say_for(id, tr_f!("The pull request could not be read: {error}", error = error), true, TROUBLED, cx),
            });
        })
        .detach();
    }
}

/// What the checks of the pull request came to, as the line of a Thread says it, where the checks are done (all passed, or some failed or were cancelled), the pull request
/// is open, and its head is a commit of one of this Thread's cards in this folder: only a push that a card's commit went with is this Thread's agent's (where GitHub does not
/// say the head, nobody's line is made). Checks that were left out are no checks; a pull request none of whose checks ran has no line.
pub(super) fn ci_of(pr: &gitops::Pr, root: &str, cards: &[&GitCard]) -> Option<CiLine> {
    let failed = match pr.checks.summary {
        gitops::Summary::Passing => 0,
        gitops::Summary::Failing(failed) => failed,
        gitops::Summary::Pending(_) | gitops::Summary::None | gitops::Summary::Unknown => return None,
    };
    let total = pr.checks.items.iter().filter(|check| check.state != gitops::CheckState::Skipped).count();
    if pr.state != gitops::PrState::Open || pr.head_sha.is_empty() || total == 0 || !cards.iter().any(|card| pull_fits(pr, card)) {
        return None;
    }
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64);
    Some(CiLine { root: root.to_string(), number: pr.number, sha: crate::graphemes::head(&pr.head_sha, 7).to_string(), total, failed, at, hidden: false })
}
