//! Where a comment goes that is said while the Browser has the keyboard.
//!
//! A person points at the page (Select an element, Inspect or Area) and says what they want of what they pointed at. The Browser's pane has the keyboard once the page is clicked, and it has no field to
//! type in, so the words are for the Thread whose draft holds the pick (`Workspace::browser_note_for`, asked when the talk begins by `dictation_begins`): they are written there beside the chip or the
//! part of the page that the pick is, or kept over its field when the keyboard has gone elsewhere by the time they come (`workspace/dictation_target.rs`), and nothing sends them.
//!
//! Inspect and Area hand their pick to the Thread by the window's own task a moment after the click (the part of the picture is cut out first), and give the Thread the keyboard when it comes. A talk that
//! begins in that moment, or while one of the pickers waits for its click, is for the Thread that the pick goes to, but the pick has not come to its draft yet: a guess is never written into a draft, so
//! those words are kept over the field of that Thread, to be put in beside the pick or let go of.

use super::*;
use gpui_kit::EntityId;

/// How long after the person asks the page for an element or a part of it (a click of Inspect, the end of a drag of Area) a talk that begins in the Browser is for the Thread that the pick is on its way
/// to. The cut of the picture and the browser's answer take a fraction of it; a pick that has not come by then is not coming.
const ON_ITS_WAY_FOR: Duration = Duration::from_secs(6);

/// What the Browser remembers of what it handed to a Thread, for the words that are said about it.
#[derive(Default)]
pub(super) struct Handing {
    /// When the person last asked the page for an element or a part of it, and it has not come to a Thread since.
    asked_at: Option<Instant>,
    /// The Thread that the Browser last handed something of the page to (an element, a part of the page, the console errors): its pane and the Thread that the pane showed.
    last: Option<(PaneId, EntityId)>,
}

impl Handing {
    /// An element or a part of the page was asked for: it is on its way to a Thread.
    pub(super) fn ask(&mut self) {
        self.asked_at = Some(Instant::now());
    }

    /// The Thread of `pane`, which is `chat`, took what the page gave: nothing is on its way any more.
    pub(super) fn handed(&mut self, pane: PaneId, chat: EntityId) {
        self.last = Some((pane, chat));
        self.asked_at = None;
    }

    /// Whether what was asked of the page has not come to a Thread yet, and is still waited for.
    fn on_its_way(&self) -> bool {
        self.asked_at.is_some_and(|at| at.elapsed() < ON_ITS_WAY_FOR)
    }
}

/// What a talk that begins with the keyboard in the Browser's pane is for.
pub(in crate::workspace) enum Note {
    /// The draft of this Thread, which the pane shows, holds what the page gave it: the words are a comment on that and are written beside it.
    Beside(PaneId, Entity<ChatView>),
    /// A pick is on its way to this Thread, or one of the pickers waits for its click, and nothing of it is in the draft yet: the words are kept for the Thread, not written into it.
    Coming(PaneId, Entity<ChatView>),
}

impl Workspace {
    /// The agents that a pick of the page is handed to, in the order they are tried: the Threads of the tab from the pane that has the keyboard, then the Terminals, then the agents of the other
    /// tabs. The first of them takes it.
    pub(super) fn browser_deliver_targets(&self, cx: &gpui_kit::App) -> Vec<(PaneId, String)> {
        let (leaves, focused) = self.tabs.get(self.active).map(|tab| (self.float.panes(tab), tab.focused)).unwrap_or_else(|| (Vec::new(), 1));
        let agents: Vec<(PaneId, String, bool)> = self
            .agents(cx)
            .into_iter()
            .map(|a| {
                let is_chat = self.panes.get(&a.key.1).is_some_and(|p| p.shows_chat());
                (a.key.1, a.name, is_chat)
            })
            .collect();
        browser_target_agents(focused, &leaves, &agents)
    }

    /// What a talk that begins with the keyboard in the Browser's pane is for (`Workspace::dictation_begins`). The Thread of the tab whose draft holds a chip of the page's comes first: the one that was handed
    /// the last thing, the one that the last Select an element went to, then the others from the pane that has the keyboard (a page that moved on lets go of the pick but leaves the chips in their drafts).
    /// What the page handed over as words (a part of it, its console errors) leaves no chip: the Thread that took it is where the comment goes while its draft has something in it. Where no draft holds
    /// anything, a pick that is about to come is the Thread's it goes to. None where the words have no place: no Thread, or no pointing at the page.
    pub(in crate::workspace) fn browser_note_for(&self, cx: &gpui_kit::App) -> Option<Note> {
        let tab = self.tabs.get(self.active)?;
        let leaves = self.float.panes(tab);
        let at = leaves.iter().position(|id| *id == tab.focused).unwrap_or(0);
        let thread = |id: PaneId| -> Option<(PaneId, Entity<ChatView>)> {
            if !leaves.contains(&id) {
                return None;
            }
            let held = self.panes.get(&id).filter(|held| held.shows_chat())?;
            Some((id, held.chat.clone()?))
        };
        let handed = self.browser.handing.last.and_then(|(id, chat)| thread(id).filter(|(_, held)| held.entity_id() == chat));
        let order = handed
            .iter()
            .map(|(id, _)| *id)
            .chain(self.browser.annotate.target())
            .chain((0..leaves.len()).map(|step| leaves[(at + step) % leaves.len()]));
        let by_chip = order.filter_map(thread).find(|(_, chat)| chat.read(cx).holds_browser_pick());
        let beside = by_chip.or_else(|| handed.filter(|(_, chat)| chat.read(cx).has_draft(cx)));
        if let Some((id, chat)) = beside {
            return Some(Note::Beside(id, chat));
        }
        if !self.browser_pointing() {
            return None;
        }
        let (id, chat) = self.browser_pick_goes_to(cx)?;
        Some(Note::Coming(id, chat))
    }

    /// Whether the person is pointing at the page just now: one of the three pickers waits for its click, or the click was made and what it picked is on its way to a Thread.
    fn browser_pointing(&self) -> bool {
        let browser = &self.browser;
        browser.annotate.is_on() || browser.annotate.asked > 0 || browser.inspect_mode || browser.pick.is_on() || browser.handing.on_its_way()
    }

    /// The Thread that a pick made now goes to, as the delivery chooses it: for Select an element the one the last pick went to while it stands in this tab, else the front one; for Inspect and Area the first
    /// Thread of the order of `browser_deliver_targets`. None where the tab has no Thread: the pick is copied.
    fn browser_pick_goes_to(&self, cx: &gpui_kit::App) -> Option<(PaneId, Entity<ChatView>)> {
        if self.browser.annotate.is_on() || self.browser.annotate.asked > 0 {
            return self.annotate_peek();
        }
        let (id, _) = self.browser_deliver_targets(cx).into_iter().next()?;
        let held = self.panes.get(&id).filter(|held| held.shows_chat())?;
        Some((id, held.chat.clone()?))
    }
}
