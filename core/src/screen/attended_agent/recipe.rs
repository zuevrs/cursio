//! A recipe of what was done in a window, to be done again in another build of the same program.
//!
//! Each act that the person approved and the window carried out is kept as a step that says WHAT it was done to (the role and the name of the element, and which of
//! the elements that are alike it was) and what was done. A step never says where an element is and never holds the id of one: an id holds for the frame that gave it, and
//! a place breaks with the next build. An element that has no name cannot be found again by what it is, so it is left out and counted. The recipe is only made: it
//! does nothing to a window. Running it is the agent's, step by step, in the window of the new build, after the person has shared that window and said yes to work it
//! (nothing that was lent for the old build carries over) and the agent has looked at its tree (a frame of the old build is refused); a step that cannot be taken back
//! is asked of the person each time, as it was. A recipe lives as long as the share it was made in: the agent asks for it before the window is given back.

use super::request::{Action, Kind, MOST_VALUE};
use super::scoped::Node;
use serde_json::{Map, Value, json};

/// How many steps are kept of a Thread. When there are more, the oldest are let go and counted.
pub(super) const MOST_STEPS: usize = 64;

/// What was done to one element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Step {
    pub role: String,
    pub name: String,
    /// Which of the elements that were alike it was, from 0, where there was more than one.
    pub index: Option<usize>,
    pub kind: Kind,
    pub expected_checked: Option<bool>,
    pub value: Option<String>,
}

/// The steps that were done in a Thread, in the order that they were done.
#[derive(Debug, Default)]
pub(super) struct Journal {
    steps: Vec<Step>,
    /// Missing or unsafe steps poison the whole sequence.
    unnamed: u32,
    /// Steps that were let go of because there were too many.
    let_go: u32,
}

impl Journal {
    /// The platform may have applied the action before reporting a failure.
    pub(super) fn gap(&mut self) {
        self.unnamed = self.unnamed.saturating_add(1);
    }

    /// Keeps a step that was done to `node` (`alike` is which of its likes it was, where it had some).
    pub(super) fn note(&mut self, node: &Node, alike: Option<usize>, action: &Action) {
        if node.name.trim().is_empty() || node.role.trim().is_empty() || node.protected
            || action.value.as_ref().is_some_and(|text| text.chars().count() > MOST_VALUE)
        {
            self.gap();
            return;
        }
        if self.steps.len() >= MOST_STEPS {
            self.steps.remove(0);
            self.let_go = self.let_go.saturating_add(1);
        }
        let value = action.value.clone();
        self.steps.push(Step { role: node.role.clone(), name: node.name.clone(), index: alike, kind: action.kind, expected_checked: action.expected_checked, value });
    }

    pub(super) fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// A suffix can depend on a discarded step, including an approval.
    pub(super) fn complete(&self) -> bool {
        self.unnamed == 0 && self.let_go == 0 && !self.steps.is_empty()
    }

    /// The recipe, as the agent is given it: each step has a selector that can be said as it stands (`role`, `name`, and `index` where it is needed) and the action.
    pub(super) fn recipe(&self) -> Value {
        let steps: Vec<Value> = self
            .steps
            .iter()
            .enumerate()
            .map(|(at, step)| {
                let mut selector = Map::new();
                selector.insert("role".into(), step.role.clone().into());
                selector.insert("name".into(), step.name.clone().into());
                if let Some(index) = step.index {
                    selector.insert("index".into(), index.into());
                }
                let mut action = Map::new();
                action.insert("kind".into(), step.kind.word().into());
                if let Some(on) = step.expected_checked { action.insert("expected_checked".into(), on.into()); }
                if let Some(value) = &step.value {
                    action.insert("value".into(), value.clone().into());
                }
                json!({ "n": at + 1, "selector": selector, "action": action })
            })
            .collect();
        json!({
            "version": 1,
            "steps": steps,
            "unnamed": self.unnamed,
            "let_go": self.let_go,
            "needs": [
                "the person's yes to look at the window of the new build, and a new yes to work it: nothing lent for the old build carries over",
                "a preview of that window first: a frame of the old build is refused",
                "the person's approval of each step that cannot be taken back, as before",
            ],
        })
    }
}
