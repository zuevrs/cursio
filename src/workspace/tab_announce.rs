//! A tab behind says it when its agent starts to wait for you (b3318). Rex Beta's tab item has an announcement: when a program in the tab reports itself blocked, with a message, the line stands in the
//! place of the tab's title for a turn (five seconds where the line has words, longer when its ticker needs it), only while the window is seen, and a record that was told once is not told again. Ours
//! had a note at the foot of the panes for a tab that a program opened (`pill`), and on the tab itself the dot and the ring that say an agent asks; this is the tab's own line. It is one of the two
//! things the switch `tab_words` turns on (the other is `tab_words.rs`), and it is on at first in a person's own window.

use super::*;
use crate::design::motion::ms;

/// How long the line stands where the title is.
pub(super) const LENGTH: Duration = Duration::from_secs(5);
/// How long the line takes to come in: the swap of words on a tab.
pub(super) const COMES: Duration = ms(350);
/// The same line from the same pane is told once in this time: an agent that says it again is not asking again.
const ONCE_IN: Duration = Duration::from_secs(30);

/// A line that a tab says now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Told {
    /// The tab that says it.
    pub tab: u64,
    pub line: String,
    /// Which announcement it is: what its end is told by, and what the coming in of its words is keyed on.
    pub which: u64,
}

/// What the tabs say now, and what was said lately, so that a record is told once.
#[derive(Default)]
pub(super) struct Announcing {
    shown: Vec<Told>,
    told: HashMap<PaneId, (String, Duration)>,
    count: u64,
}

impl Announcing {
    /// The pane `pane` of the tab `tab` waits and says `line`, `now` by the window's clock: the number of the announcement that begins (to hand to its timer), or none when the line is empty
    /// or the same pane said the same lately. A tab says one line at a time: a new one takes the place of the one it had.
    pub(super) fn begin(&mut self, tab: u64, pane: PaneId, line: &str, now: Duration) -> Option<u64> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        if self.told.get(&pane).is_some_and(|(was, at)| was == line && now.saturating_sub(*at) < ONCE_IN) {
            return None;
        }
        // A line told longer ago than `ONCE_IN` stops nothing, so it is not kept: what a pane that has been closed told does not stay for as long as the window does.
        self.told.retain(|_, (_, at)| now.saturating_sub(*at) < ONCE_IN);
        self.told.insert(pane, (line.to_string(), now));
        self.count += 1;
        self.shown.retain(|told| told.tab != tab);
        self.shown.push(Told { tab, line: line.to_string(), which: self.count });
        Some(self.count)
    }

    /// The announcement `which` is over. Whether it was still up (a newer one in its tab took its place, or the switch was turned off).
    pub(super) fn end(&mut self, which: u64) -> bool {
        let before = self.shown.len();
        self.shown.retain(|told| told.which != which);
        self.shown.len() != before
    }

    /// What the tab `tab` says now, when it says something.
    pub(super) fn of(&self, tab: u64) -> Option<&Told> {
        self.shown.iter().find(|told| told.tab == tab)
    }

    /// Everything that is said is let go of (the switch was turned off); what was told is remembered.
    pub(super) fn clear(&mut self) {
        self.shown.clear();
    }
}

impl Workspace {
    /// An agent in pane `id` asked, or ended its turn (`mark_for_a_look` is told so): if the switch is on, the window is the one the person is in and the pane's tab is not the one in front, that tab says
    /// the line that the agent waits with, in the place of its title, for `LENGTH`.
    pub(super) fn announce_on_tab(&mut self, id: PaneId, kind: notify::Kind, window: &Window, cx: &mut Context<Self>) {
        if !self.config.tab_words() || !matches!(kind, notify::Kind::Waiting) || !notify::window_active(window) {
            return;
        }
        // Only an agent: one that says how it is has a status, one that does not is known by its program (the same two ways `bounce_tab` knows one).
        let is_agent = self.panes.get(&id).is_some_and(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.status.is_some() || terminal.process.as_deref().is_some_and(|process| self.is_agent(process))
        });
        if !is_agent {
            return;
        }
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, id)) else {
            return;
        };
        if ix == self.active {
            return;
        }
        let line = self.pane_says(id, Some(AgentState::Waiting), cx, |view| view.line());
        let tab = self.tabs[ix].id;
        let Some(which) = self.announcing.begin(tab, id, &line, widgets::clock_elapsed()) else {
            return;
        };
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LENGTH).await;
            let _ = this.update(cx, |this, cx| {
                if this.announcing.end(which) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// What the chip of the tab `tab` says in place of its title now, when the switch is on and the tab says something.
    pub(super) fn tab_announcement(&self, tab: u64) -> Option<Told> {
        self.config.tab_words().then(|| self.announcing.of(tab).cloned()).flatten()
    }
}

/// The title of a tab while it says `told`: the line, in the colour of waiting and a little heavier than a name, where the name stands; it comes in over `COMES` where motion is wanted. The pieces have
/// the names `tabs-said-name-IX`, as the name's have `tabs-title-name-IX`.
pub(super) fn title_of(told: &Told, ix: usize, theme: Theme) -> gpui_kit::AnyElement {
    let ink = (SharedString::from(told.line.clone()), mark::Status::Needs.word_colour(theme), gpui_kit::FontWeight::SEMIBOLD);
    let line = super::tab_title::title(13.0, 6.0, ink, None, ("tabs-said", ix)).flex_shrink(1.0);
    if widgets::moves() {
        line.with_animation(("tab-says", told.which), Animation::new(COMES), |line, done| line.opacity(widgets::settle(done))).into_any_element()
    } else {
        line.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    #[test]
    fn a_tab_says_the_line_its_agent_waits_with_and_the_end_of_it_takes_it_away() {
        let mut said = Announcing::default();
        let which = said.begin(4, 21, "Needs you: Allow Bash(git push)?", at(10)).expect("a line that has words begins");
        assert_eq!(said.of(4).map(|told| told.line.as_str()), Some("Needs you: Allow Bash(git push)?"));
        assert!(said.of(5).is_none(), "another tab says nothing");
        assert!(said.end(which), "it was up");
        assert!(said.of(4).is_none() && !said.end(which), "and it is gone, once");
    }

    #[test]
    fn an_empty_line_says_nothing_and_the_same_record_is_told_once_in_half_a_minute() {
        let mut said = Announcing::default();
        assert!(said.begin(4, 21, "  \n ", at(0)).is_none(), "no words, no line");
        let first = said.begin(4, 21, "Needs you: Which branch?", at(0)).expect("begins");
        assert!(said.begin(4, 21, "Needs you: Which branch?", at(10)).is_none(), "the agent says it again: it is not asking again");
        assert_eq!(said.of(4).map(|told| told.which), Some(first), "the line that is up is not started over");
        assert!(said.begin(4, 21, "Needs you: Which branch?", at(31)).is_some(), "a record that comes after the time is told again");
        assert!(said.begin(4, 22, "Needs you: Which branch?", at(32)).is_some(), "another pane that says the same line is another record");
    }

    #[test]
    fn a_new_line_takes_the_place_of_the_one_a_tab_had_and_the_end_of_the_old_one_leaves_the_new_one() {
        let mut said = Announcing::default();
        let old = said.begin(4, 21, "Needs you: first", at(0)).expect("begins");
        let new = said.begin(4, 21, "Needs you: second", at(2)).expect("a different line is another record");
        assert_ne!(old, new);
        assert_eq!(said.of(4).map(|told| told.line.as_str()), Some("Needs you: second"), "one line at a time");
        assert!(!said.end(old), "the timer of the first finds it gone");
        assert!(said.of(4).is_some(), "and the second is up until its own end");
        said.clear();
        assert!(said.of(4).is_none(), "the switch turned off lets go of every line");
    }

    #[test]
    fn what_panes_told_long_ago_is_not_kept_and_what_was_told_just_now_still_stops_a_repeat() {
        let mut said = Announcing::default();
        for pane in 1..=40u32 {
            said.begin(u64::from(pane), pane, "Needs you: Which branch?", at(u64::from(pane) * 60)).expect("each pane comes a minute after the one before");
        }
        assert_eq!(said.told.len(), 1, "the panes that told a minute ago and before are not remembered one by one: a closed pane leaves nothing here");
        assert!(said.begin(40, 40, "Needs you: Which branch?", at(40 * 60 + 5)).is_none(), "the one that was told just now still stops its own repeat");
        assert!(said.begin(41, 41, "Needs you: Which branch?", at(40 * 60 + 6)).is_some(), "and another pane that says the same line is another record");
        assert_eq!(said.told.len(), 2, "both are fresh, so both are kept");
    }
}
