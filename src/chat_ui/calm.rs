//! What the bar under the field has at rest, and where the rest of it is (`build16_form_calm`): the rule as plain data, so that every agent
//! of `chat_options::fixtures` is tested without a window. The words of the rule are in the doc comment of `slots`; this is how it is
//! applied.
//!
//! The first menu of the model chip (`model_menu`) is the one place that has everything the agent is set to: the window, the effort and the
//! model above its hairline, and below a second hairline the mode, every other option, how full the context is, how much of the plan is
//! left, the door to the agent's own settings sheet and the buttons that plugins put here. The bar is only a mirror of what differs, and of
//! what is in danger: it has the mode when it is not the usual, an option when it is not at its usual, the words of the plan when it is
//! nearly gone, and the ring from `RING_FROM` per cent full.
//!
//! A bar that has no chip of the model (an agent that says nothing of itself) has no menu to hold the rest, and nothing is taken out of it:
//! it is as it was before this rule, so that nothing is ever left with no way to it.

use super::*;
use slots::Slot;

/// From how full the context is, in per cent, that the bar has the ring. The ring has had this number since it was made: it is the
/// figure at which it begins to say the percentage in words beside it, and the figure under which it was only a quiet circle that a person
/// reads as "plenty". Below it a person has nothing to do about the context, so the bar says nothing; above it the compaction is worth a
/// thought and the ring is in the place where the eye ends (the next step of its colour is at 80, the red at 95). The context's own row
/// in the menu of the model says how full it is at any figure.
pub(super) const RING_FROM: u64 = 75;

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
    if let Some(mode) = &footer.mode {
        if !hosted || !mode.usual {
            bar.push(Slot::Mode);
        }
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
    let full = facts.usage.and_then(chat::Usage::percent).is_some_and(|percent| percent >= RING_FROM);
    if said && (full || !hosted) {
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
