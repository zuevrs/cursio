//! What the head of the Timeline's card says of how many tabs need the person. It says the number that the bar's Board button and the line
//! over the trays say (`Alerts::of`: a tab that asks, one that failed, one that ended and was not seen), not the count of the lanes that ask:
//! the chip beside it goes to the next of exactly those (`next_attention`), so a head of "2 need you" under a bar of "5 tabs need you" sent the
//! person to a third and a fourth that it had not counted. The one drawing of the card and the dump of it (`describe`) read it from here.

use super::*;
use crate::manager::Count;

/// The head's count and how it is told.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Head {
    /// How many need the person: the tabs that the bar counts, and the lanes that ask and are in no tab of this window (an agent in another
    /// program, a pane that was closed), which the bar has no tab for and which are still on the card, asking.
    pub(super) asking: usize,
    /// Whether the chip has a tab to go to. False for lanes that ask with no tab here (`not in a pane any more`): the chip is dim then.
    pub(super) live: bool,
    /// Whether one of the lanes that are in a tab asks a question. Else what waits is a tab that failed or ended, and the chip's tooltip
    /// says that it goes to a tab, not to a question.
    pub(super) question: bool,
    /// What else the lanes say: how many are at work.
    pub(super) rest: Count,
}

impl Head {
    /// What the head says for `model`. The story (the sample that the offscreen app draws when there is nothing to show) has no tabs, so it
    /// says its own count.
    pub(super) fn of(model: &Timeline, story: bool, lane_panes: &[Option<PaneId>], bar: Alerts) -> Head {
        let rest = Count { asking: 0, ..model.counts };
        if story {
            return Head { asking: model.counts.asking, live: true, question: true, rest };
        }
        let asks_in_a_tab = |ix: usize| lane_panes.get(ix).copied().flatten().is_some();
        let strays = model.lanes.iter().enumerate().filter(|(ix, lane)| lane.state == Pill::Needs && !asks_in_a_tab(*ix)).count();
        let question = model.lanes.iter().enumerate().any(|(ix, lane)| lane.state == Pill::Needs && asks_in_a_tab(ix));
        Head { asking: bar.asking + strays, live: bar.asking > 0, question, rest }
    }

    /// What stands before the chip: what is at work, with the comma that joins it to the chip. None when there is nothing else to say.
    pub(super) fn before_chip(&self) -> Option<String> {
        (self.rest.panes() > 0).then(|| format!("{},", self.rest.words()))
    }

    /// The chip's words, none when nobody needs the person.
    pub(super) fn chip(&self) -> Option<String> {
        (self.asking > 0).then(|| asking_words(self.asking))
    }

    /// The whole head as one line, for `describe`: the chip's words after what is at work, or only what is at work.
    pub(super) fn words(&self) -> String {
        match (self.before_chip(), self.chip()) {
            (Some(before), Some(chip)) => format!("{before} {chip}"),
            (None, Some(chip)) => chip,
            (_, None) => self.rest.words(),
        }
    }

    /// The tooltip of the chip, a title and a line: it answers the question that waits, or, when what waits is a tab that failed or ended,
    /// it opens the tab.
    pub(super) fn tip(&self) -> (&'static str, &'static str) {
        if self.question {
            (board::Act::Answer.label(), "Go to the question that waits")
        } else {
            (board::Act::Resume.label(), "Go to the tab that needs you")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model with the lanes in the given states and no runs: the head reads the states and the counts of it.
    fn model_of(states: &[Pill], counts: Count) -> Timeline {
        let mut model = Timeline::sample(std::time::Instant::now());
        model.lanes.truncate(states.len());
        for (lane, state) in model.lanes.iter_mut().zip(states) {
            lane.state = *state;
        }
        model.counts = counts;
        model
    }

    #[test]
    fn the_head_counts_the_tabs_that_the_bar_counts_and_not_only_the_lanes_that_ask() {
        // Two lanes ask, in tabs; the bar also counts a tab that failed and one that ended unseen: five in all, as the bar says.
        let model = model_of(&[Pill::Needs, Pill::Needs, Pill::Failed], Count { working: 1, asking: 2, ..Count::default() });
        let panes = [Some(1), Some(2), Some(3)];
        let bar = Alerts { asking: 5, review: 2 };
        let head = Head::of(&model, false, &panes, bar);
        assert_eq!(head.asking, bar.asking, "one set for the bar and for the head");
        assert_eq!(head.chip().as_deref(), Some("5 need you"));
        assert_eq!(head.words(), "1 working, 5 need you");
        assert!(head.live && head.question);
    }

    #[test]
    fn a_head_of_failed_tabs_goes_to_a_tab_and_says_so() {
        let model = model_of(&[Pill::Failed, Pill::Failed], Count::default());
        let head = Head::of(&model, false, &[Some(1), Some(2)], Alerts { asking: 2, review: 0 });
        assert_eq!((head.asking, head.live, head.question), (2, true, false));
        assert_eq!(head.tip(), ("Open", "Go to the tab that needs you"));
        let asks = Head::of(&model_of(&[Pill::Needs], Count { asking: 1, ..Count::default() }), false, &[Some(1)], Alerts { asking: 1, review: 0 });
        assert_eq!(asks.tip(), ("Answer", "Go to the question that waits"));
    }

    #[test]
    fn a_lane_that_asks_in_no_tab_is_counted_and_is_not_a_place_to_go_to() {
        // An agent in another program asks: the bar has no tab for it, the card keeps its lane asking and the chip is dim.
        let model = model_of(&[Pill::Needs], Count { asking: 1, ..Count::default() });
        let head = Head::of(&model, false, &[None], Alerts::default());
        assert_eq!((head.asking, head.live, head.question), (1, false, false));
        assert_eq!(head.chip().as_deref(), Some("1 needs you"));
        // A tab that asks and a lane outside: both are counted, once each, and the tab is a place to go to.
        let both = model_of(&[Pill::Needs, Pill::Needs], Count { asking: 2, ..Count::default() });
        let head = Head::of(&both, false, &[Some(1), None], Alerts { asking: 1, review: 0 });
        assert_eq!((head.asking, head.live, head.question), (2, true, true));
    }

    #[test]
    fn nobody_asking_says_what_is_at_work_and_the_story_says_its_own_count() {
        let model = model_of(&[Pill::Running, Pill::Idle], Count { working: 1, ..Count::default() });
        let head = Head::of(&model, false, &[Some(1), Some(2)], Alerts::default());
        assert_eq!((head.chip(), head.words().as_str()), (None, "1 working"));
        let quiet = Head::of(&model_of(&[Pill::Idle], Count::default()), false, &[Some(1)], Alerts::default());
        assert_eq!(quiet.words(), "nothing running");
        // The story has no tabs: the bar's number is none, and the head still says what the sample's lanes say.
        let story = Head::of(&model_of(&[Pill::Needs], Count { asking: 1, ..Count::default() }), true, &[None], Alerts::default());
        assert_eq!((story.asking, story.live, story.question), (1, true, true));
    }
}
