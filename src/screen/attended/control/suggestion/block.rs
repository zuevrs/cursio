//! Bind numbers once. Accessibility references are local to a frame, so
//! dispatch always uses the next observation's own handle and review.
use super::{Target, WindowChoice, spoken_text};
use std::collections::VecDeque;

pub(super) struct Proposal {
    target: Target,
    choice: WindowChoice,
}

impl Proposal {
    pub(super) fn resolve(self, buttons: &[(&str, Target)], field: Option<&(String, Target)>) -> Option<WindowChoice> {
        use WindowChoice::*;
        let number = || buttons.iter().position(|(_, target)| target == &self.target).map(|i| i + 1);
        match self.choice {
            Press(_) => Some(Press(number()?)),
            Scroll { delta, .. } => Some(Scroll { target: number()?, delta }),
            choice @ (TypeText(_) | PressKey { .. }) => (field?.1 == self.target).then_some(choice),
            choice @ Wait { .. } => Some(choice),
            _ => None,
        }
    }
}

pub(super) fn scrollable(target: &Target) -> bool {
    matches!(target.role.as_str(), "AXScrollArea" | "Pane" | "List" | "Document" | "DataGrid" | "Tree")
}

pub(super) fn bind(
    steps: Vec<WindowChoice>, words: &str, used: &[Option<String>],
    buttons: &[(&str, Target)], field: Option<&(String, Target)>,
) -> Option<VecDeque<Proposal>> {
    if !(1..=WindowChoice::MAX_BLOCK).contains(&steps.len()) || used.len() + steps.len() > WindowChoice::MAX_TURN { return None }
    let mut pressed: std::collections::HashSet<_> = used.iter().flatten().map(|s| s.to_lowercase()).collect();
    let mut receiver = field;
    let mut queue = VecDeque::new();
    for step in steps {
        let target = match &step {
            WindowChoice::Press(n) => {
                let (_, target) = buttons.get(n.checked_sub(1)?)?;
                if !super::button(&target.role) || !pressed.insert(target.name.to_lowercase()) { return None }
                target.clone()
            }
            WindowChoice::TypeText(text) if spoken_text(words, text) => receiver.take()?.1.clone(),
            WindowChoice::Scroll { target, delta: -1 | 1 } => {
                let (_, area) = buttons.get(target.checked_sub(1)?)?;
                if !scrollable(area) { return None }
                area.clone()
            }
            WindowChoice::PressKey { chord } => {
                crate::screen::attended_guard::reviewed_chord(chord)?;
                field?.1.clone()
            }
            WindowChoice::Wait { ms: 50..=3000 } => Target::default(),
            _ => return None,
        };
        queue.push_back(Proposal { target, choice: step });
    }
    Some(queue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use WindowChoice::{Block, Press, TypeText};

    #[test]
    fn a_changed_number_is_safe_but_a_substituted_control_ends_the_block() {
        let button = |name: &str| Target { role: "Button".into(), name: name.into(), ..Target::default() };
        let initial = [("u", button("Blå")), ("v", button("Ochre"))];
        let sequence = || bind(vec![Press(1), Press(2)], "", &[], &initial, None).unwrap().pop_back().unwrap();
        let fresh = [("new", button("Ochre")), ("v", button("Another"))];
        assert_eq!(sequence().resolve(&fresh, None), Some(Press(1)));
        assert!(sequence().resolve(&fresh[1..], None).is_none());
        let mut changed = fresh.clone();
        changed[0].1.role = "AXButton".into();
        assert!(sequence().resolve(&changed, None).is_none());
        assert!(bind(vec![Press(2), Press(1)], "", &[Some("blå".into())], &initial, None).is_none());
        assert!(bind(vec![Press(1), Press(2)], "", &[None, None, None, None, None, None, None], &initial, None).is_none());
        assert!(bind(vec![Press(2), Block(vec![Press(1)])], "", &[], &initial, None).is_none());
    }

    #[test]
    fn entry_needs_the_original_receiver_and_the_current_frames_selector() {
        let field = ("k".into(), Target { name: "Caption".into(), role: "Edit".into(), ..Target::default() });
        let controls = [("b", Target { name: "Stamp".into(), role: "Button".into(), ..Target::default() })];
        let entry = || TypeText("朱".into());
        let queue = |receiver| bind(vec![Press(1), entry()], "「朱」", &[], &controls, receiver);
        assert!(queue(None).is_none());
        let step = || queue(Some(&field)).unwrap().pop_back().unwrap();
        let mut fresh = ("next".into(), field.1.clone());
        assert_eq!(step().resolve(&controls, Some(&fresh)), Some(entry()));
        fresh.1.name = "Comment".into();
        assert!(step().resolve(&controls, Some(&fresh)).is_none());
        assert!(step().resolve(&controls, None).is_none());
        assert!(bind(vec![entry(), entry()], "朱", &[], &controls, Some(&field)).is_none());
        assert!(bind(vec![entry()], "蓝", &[], &controls, Some(&field)).is_none());
    }
}
