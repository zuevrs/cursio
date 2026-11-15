//! What the bar under the field has at rest, and where the rest of it is (`build16_form_calm`): the rule as plain data, so that every agent
//! of `chat_options::fixtures` is tested without a window. The words of the rule are in the doc comment of `slots`; this is how it is
//! applied.
//!
//! The first menu of the model chip (`model_menu`) is the one place that has everything the agent is set to: the window, the effort and the
//! model above its hairline, and below a second hairline the mode, every other option, how full the context is, how much of the plan is
//! left, the door to the agent's own settings sheet and the buttons that plugins put here. The bar is only a mirror of what differs, and of
//! what is in danger: it has an option when it is not at its usual and the words of the plan when it is nearly gone. Three facts are the
//! exception, since `design50a_composer_row_where_access_context` (the owner's words that where the work is done, how freely the agent acts
//! and how full the context is should be seen at once): the access chip is there for every agent that has a mode (`access`), the ring of the
//! context is there wherever the agent says how big its window is, grey to `RING_FROM` per cent and a warning colour from there (`ring_tone`),
//! and the chain of where the Thread works stands after the `+` (`branch_chip`, which the bar plans after everything else: `slots`). The rows
//! of the menu below its second hairline stay for all three, with the names they had.
//!
//! A bar that has no chip of the model (an agent that says nothing of itself) has no menu to hold the rest, and nothing is taken out of it:
//! it is as it was before this rule, so that nothing is ever left with no way to it.

use super::*;
use slots::Slot;

/// From how full the context is, in per cent, that the ring says so with the colour of a warning. Under it a person has nothing to do about the
/// context and the ring is a quiet grey circle that reads as "plenty"; from it the compaction is worth a thought. The ring is in the bar at every
/// figure where the agent says how big its window is (it was only from here until `design50a_composer_row_where_access_context`), and it draws
/// no number: the tip says how much of how much, and the context's own row in the menu of the model says it too.
pub(super) const RING_FROM: u64 = 75;
/// From how full the context is, in per cent, that the ring is red: the agent has to sum it up now, or let go of some of it.
pub(super) const RING_DANGER: u64 = 90;

/// How the ring of the context is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RingTone {
    /// The quiet grey of every other control of the bar.
    Calm,
    /// The warning colour: the context is filling up.
    Warn,
    /// The red: it is nearly full.
    Danger,
}

/// The colour of the ring for how full the context is, in whole per cent.
pub(super) fn ring_tone(percent: u64) -> RingTone {
    if percent >= RING_DANGER {
        RingTone::Danger
    } else if percent >= RING_FROM {
        RingTone::Warn
    } else {
        RingTone::Calm
    }
}

/// What the rule is given besides the settings that the agent told.
pub(super) struct Facts<'a> {
    pub footer: &'a chat_options::Footer,
    /// What the agent says of its context: none where it has said nothing.
    pub usage: Option<&'a chat::Usage>,
    /// What the agent has told of its plan, for an agent that is on this computer.
    pub left: Option<&'a LeftChip>,
    /// The words of the door to the agent's own settings sheet, for the agent that has one in the bar's place (omp).
    pub door: Option<&'static str>,
    /// The buttons that plugins put in the footer.
    pub plugins: &'a [ComposerAction],
}

/// A row below the second hairline of the first menu: what the bar had, and what it may have again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Lower {
    /// How freely the agent acts.
    Mode,
    /// Any other option of the agent, by its place among the agent's others (Fast mode is not here: it is a row of the model's list).
    Other(usize),
    /// How full the context is, and what it cost.
    Usage,
    /// How much of the plan is left.
    Left,
    /// The door to the agent's own settings sheet.
    Door,
    /// A button of a plugin, by its place among the plugins'.
    Plugin(usize),
}

/// What the rule says: the controls that depend on the agent and that stand in the bar, in the order of the bar (the `+`, the voice and the
/// send are always there and are not in it), and the rows of the first menu below its second hairline.
#[derive(Debug, PartialEq)]
pub(super) struct Calm {
    pub bar: Vec<Slot>,
    pub lower: Vec<Lower>,
}

impl Calm {
    /// Whether the bar has this control.
    pub(super) fn has(&self, slot: Slot) -> bool {
        self.bar.contains(&slot)
    }
}

/// The rule: what stands in the bar at rest and what is below the hairline of the first menu.
pub(super) fn plan(facts: &Facts) -> Calm {
    let footer = facts.footer;
    // The menu that holds the rest is the one of the model's chip, which an agent that is named always has.
    let hosted = footer.model.is_some();
    let mut bar = Vec::new();
    let mut lower = Vec::new();
    if hosted {
        bar.push(Slot::Model);
    }
    // How much of the plan is left: words in the menu, and in the bar only where it is nearly gone and the person must see it.
    if facts.left.is_some_and(|left| left.danger || !hosted) {
        bar.push(Slot::Left);
    }
    if access::is_in(footer) {
        // How freely the agent acts is always in the bar for an agent that has a mode (`access`); its row in the menu of the model stays besides.
        bar.push(Slot::Mode);
        if hosted {
            lower.push(Lower::Mode);
        }
    }
    for (place, other) in footer.others.iter().enumerate() {
        // Fast mode, off or on, is a row of the model's list, and a chip of the bar only while it is on, as any option is.
        let own_row = footer.in_model_menu(other);
        if other.chip.is_some() {
            bar.push(Slot::Other(place));
        } else if !hosted && !own_row {
            bar.push(Slot::Menu(place));
        }
        if hosted && !own_row {
            lower.push(Lower::Other(place));
        }
    }
    if !hosted {
        bar.extend((0..facts.plugins.len()).map(Slot::Plugin));
    }
    let said = facts.usage.is_some_and(|usage| usage.words().is_some());
    // The ring is always there where the agent says how big its window is; what an agent says of its cost and no more is words in the bar that has no menu to hold them.
    let known = facts.usage.and_then(chat::Usage::percent).is_some();
    if known || (said && !hosted) {
        bar.push(Slot::Ring);
    }
    if hosted {
        if said {
            lower.push(Lower::Usage);
        }
        if facts.left.is_some() {
            lower.push(Lower::Left);
        }
        if facts.door.is_some() {
            lower.push(Lower::Door);
        }
        lower.extend((0..facts.plugins.len()).map(Lower::Plugin));
    }
    bar.sort();
    Calm { bar, lower }
}

/// What a row below the hairline says, and the names that a script knows it by: `chat-model-row-{key}`, and the name of the control that
/// stood in the bar (`also`), so that a script that looked for the control finds it where it is now, once the menu is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RowWords {
    pub key: String,
    pub also: Option<String>,
    pub label: String,
    pub value: String,
}

/// The words of a row of the lower part, in the agent's own words where it has said them. None for a row that the facts do not have (a
/// place that is not there).
pub(super) fn row_words(lower: Lower, facts: &Facts) -> Option<RowWords> {
    let footer = facts.footer;
    let made = |key: &str, also: Option<&str>, label: &str, value: &str| {
        Some(RowWords { key: key.to_string(), also: also.map(str::to_string), label: label.to_string(), value: value.to_string() })
    };
    match lower {
        Lower::Mode => {
            let mode = footer.mode.as_ref()?;
            made("mode", Some("chat-opt-mode"), &mode.name, &mode.chip)
        }
        Lower::Other(place) => {
            let other = footer.others.get(place)?;
            let value = match &other.kind {
                chat_options::OtherKind::Switch { on, .. } => if *on { "On" } else { "Off" }.to_string(),
                chat_options::OtherKind::Values => other.rows.iter().find(|row| row.current).map(|row| row.title.clone()).unwrap_or_default(),
            };
            made(&crate::probe::slug(&other.id, || format!("option-{place}")), None, &other.name, &value)
        }
        Lower::Usage => {
            let usage = facts.usage?;
            // The window and how much of it is used, where the agent says how big it is; only what it cost, where it says nothing else.
            match usage.context_words() {
                Some(words) => made("usage", Some("chat-usage"), "Context used", &words),
                None => made("usage", Some("chat-usage"), "Cost so far", &usage.words()?),
            }
        }
        Lower::Left => made("left", Some("chat-plan-left"), "Plan", &facts.left?.words),
        Lower::Door => made("omp-settings", Some("chat-omp-settings"), facts.door?, ""),
        Lower::Plugin(place) => {
            let action = facts.plugins.get(place)?;
            made(action.probe.trim_start_matches("composer-"), Some(&action.probe), &action.title, &action.plugin_name)
        }
    }
}
