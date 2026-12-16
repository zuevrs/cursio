//! What the bar under the field has at rest, and where the rest of it is (`build16_form_calm`): the rule as plain data, so that every agent
//! of `chat_options::fixtures` is tested without a window. The words of the rule are in the doc comment of `slots`; this is how it is
//! applied.
//!
//! The first menu of the model chip (`model_menu`) is the one place that has everything the agent is set to: the window, the effort and the
//! model above its hairline, and below a second hairline the mode, every other option, how full the context is, how much of the plan is
//! left, the door to the agent's own settings sheet and the buttons that plugins put here. The bar is only a mirror of what differs, and of
//! what is in danger: it has an option when it is not at its usual and the words of the plan when it is nearly gone. The mode is no chip of the bar: it is the first row below the
//! second hairline, and the chip of the model wears a quiet mark while the mode is not the one the agent begins in (`access::mark_of`). One fact is the exception: how full the context is should be
//! seen at once, so the ring of the context is there wherever the agent says how big its window is, grey to `RING_FROM` per cent and a warning colour from there (`ring_tone`); where the Thread works is its head's
//! (`branch_chip`). The ring has no row (the card of the context opens from the ring itself, the owner's A870).
//!
//! A bar that has no chip of the model (an agent that says nothing of itself) has no menu to hold the rest, and nothing is taken out of it:
//! it is as it was before this rule, so that nothing is ever left with no way to it.

use super::*;
use slots::Slot;

/// From how full the context is, in per cent, that the ring says so with the colour of a warning. Under it a person has nothing to do about the
/// context and the ring is a quiet grey circle that reads as "plenty"; from it the compaction is worth a thought. The ring is in the bar at every
/// figure where the agent says how big its window is (it used to be there only from here), and it draws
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
    /// How freely the agent acts, as the table of levels makes it from what the agent told (`access::plan_of`): the words of the mode's row in the menu of the model, and the menu that the row
    /// opens. None where the agent has no mode.
    pub access: Option<&'a access::Plan>,
}

/// A row below the second hairline of the first menu: what the bar had, and what it may have again. How full the context is, and what it cost, is
/// not one: the ring says it and its card opens from the ring, so a second door to the same card stood in the menu (the owner's A870).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Lower {
    /// How freely the agent acts.
    Mode,
    /// Any other option of the agent, by its place among the agent's others (Fast mode is not here: it is `Fast`).
    Other(usize),
    /// How much of the plan is left.
    Left,
    /// The door to the agent's own settings sheet.
    Door,
    /// A button of a plugin, by its place among the plugins'.
    Plugin(usize),
    /// Fast mode, where the agent has it: a switch that stands in the one fixed row above the levels, with the access and the door to the settings (`model_menu::foot_row`).
    Fast,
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
    // Fast mode, how freely the agent acts and the door to its settings stand in ONE fixed row above the levels, in that order (`model_menu::foot_row`): the plan says them first, and the rows
    // that the window makes of them (`calm_rows::rows`) put them after the other rows, where they stay while a list above them scrolls.
    if hosted && footer.model.as_ref().is_some_and(|model| model.fast.is_some()) {
        lower.push(Lower::Fast);
    }
    // How freely the agent acts is a button of that row for an agent that has a mode (`access`): the chip of the model is the one chip of what the agent is set to, and says
    // the mode by a mark only while it is not the one the agent begins in (`access::mark_of`). A named agent always has that chip (`chat_options::footer`), so the mode is never left with no way to it.
    if hosted && access::is_in(footer) {
        lower.push(Lower::Mode);
    }
    for (place, other) in footer.others.iter().enumerate() {
        // Fast mode, off or on, is a button of that row, and a chip of the bar only while it is on, as any option is.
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
    // The ring is there where the agent says something that it can read: what the context holds, counted, against the window it named, or what the session cost. A window that was named and never
    // counted is an empty ring, and it is not drawn (`Usage::ring_words`). It is the one door to the card of the context: the menu of the model has no row for it. What an agent says of its cost
    // and no more is the words of the same button (`cursor::usage_ring`), so the cost has its place too and no agent loses it with the row.
    if facts.usage.is_some_and(|usage| usage.ring_words().is_some()) {
        bar.push(Slot::Ring);
    }
    if hosted {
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
            // The words that the mode had on its chip: the level's where the table has one, else the agent's own.
            let words = facts.access.map_or_else(|| mode.chip.clone(), |plan| plan.words.clone());
            made("mode", Some("chat-opt-mode"), &mode.name, &words)
        }
        Lower::Fast => {
            let fast = footer.model.as_ref()?.fast.as_ref()?;
            let value = match &fast.kind {
                chat_options::OtherKind::Switch { on, .. } => if *on { tr!("On") } else { tr!("Off") }.to_string(),
                chat_options::OtherKind::Values => String::new(),
            };
            // The switch is known by the name that its row had in the list of models, so that a script that pressed it there finds it where it is now.
            made(&crate::probe::slug(&fast.id, || "fast".to_string()), Some(&format!("chat-setting-{}-switch", fast.id)), &fast.name, &value)
        }
        Lower::Other(place) => {
            let other = footer.others.get(place)?;
            let value = match &other.kind {
                chat_options::OtherKind::Switch { on, .. } => if *on { tr!("On") } else { tr!("Off") }.to_string(),
                chat_options::OtherKind::Values => other.rows.iter().find(|row| row.current).map(|row| row.title.clone()).unwrap_or_default(),
            };
            made(&crate::probe::slug(&other.id, || format!("option-{place}")), None, &other.name, &value)
        }
        Lower::Left => made("left", Some("chat-plan-left"), tr!("Plan"), &facts.left?.words),
        Lower::Door => made("omp-settings", Some("chat-omp-settings"), facts.door?, ""),
        Lower::Plugin(place) => {
            let action = facts.plugins.get(place)?;
            made(action.probe.trim_start_matches("composer-"), Some(&action.probe), &action.title, &action.plugin_name)
        }
    }
}
