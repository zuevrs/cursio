/// Each field follows an example until the person edits it, including deleting it.
#[derive(Default)]
pub struct Draft {
    pub selected: Option<usize>,
    role_written: bool,
    rules_written: bool,
}

impl Draft {
    pub fn edit_role(&mut self, current: &str, next: &str) {
        self.role_written |= current != next;
    }

    pub fn edit_rules(&mut self, current: &str, next: &str) {
        self.rules_written |= current != next;
    }

    pub fn choose(&mut self, index: Option<usize>, role: &mut String, rules: &mut String) {
        let (next_role, next_rules) = index.map_or(("", ""), words);
        if !self.role_written && (role.is_empty() || self.selected.is_some()) {
            *role = next_role.to_owned();
        } else if !role.is_empty() {
            self.role_written = true;
        }
        if !self.rules_written && (rules.is_empty() || self.selected.is_some()) {
            *rules = next_rules.to_owned();
        } else if !rules.is_empty() {
            self.rules_written = true;
        }
        self.selected = index;
    }
}

fn words(index: usize) -> (&'static str, &'static str) {
    if let Some(t) = index.checked_sub(4).and_then(|i| crate::assistant_skills::catalog::TEMPLATES.get(i)) {
        return (t.role, t.instructions);
    }
    match index {
        0 => ("Review changes for bugs and missing tests", "Give a file and line for each issue. Explain how to reproduce it."),
        1 => ("Plan a change in small steps", "Ask about missing requirements. Include a way to check each step."),
        _ => ("Write a guide for new contributors", "Use examples from the Project. Flag commands you could not verify."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_switch_keeps_written_rules_and_replaces_only_the_suggested_role() {
        let mut draft = Draft::default();
        let (mut role, mut rules) = (String::new(), String::from("Keep this"));
        for (i, t) in crate::assistant_skills::catalog::TEMPLATES.iter().enumerate() {
            draft.choose(Some(4 + i), &mut role, &mut rules);
            assert_eq!(role, t.role);
            assert_eq!(rules, "Keep this");
        }
    }

    #[test]
    fn clearing_a_message_or_copy_before_the_first_example_is_an_edit() {
        let mut draft = Draft::default();
        let (mut role, mut rules) = (String::new(), String::new());
        draft.edit_role("from selection", "");
        draft.choose(Some(0), &mut role, &mut rules);
        assert!(role.is_empty());
        assert!(!rules.is_empty());
        draft.choose(None, &mut role, &mut rules);
        draft.choose(Some(1), &mut role, &mut rules);
        assert!(role.is_empty());
        assert!(!rules.is_empty());
    }

    #[test]
    fn switching_and_clearing_keep_each_edit_independently() {
        let mut draft = Draft::default();
        let (mut role, mut rules) = (String::new(), String::new());
        draft.choose(Some(0), &mut role, &mut rules);
        let first = rules.clone();
        draft.edit_role(&role, "mine");
        role = "mine".into();
        draft.choose(Some(1), &mut role, &mut rules);
        assert_ne!(rules, first);
        draft.choose(None, &mut role, &mut rules);
        assert_eq!(role, "mine");
        assert!(rules.is_empty());
    }

    #[test]
    fn a_deletion_and_a_prefilled_role_survive_a_switch() {
        let mut draft = Draft::default();
        let (mut role, mut rules) = ("picked".into(), String::new());
        draft.choose(Some(1), &mut role, &mut rules);
        draft.edit_rules(&rules, "");
        rules.clear();
        draft.choose(Some(2), &mut role, &mut rules);
        assert_eq!(role, "picked");
        assert!(rules.is_empty());
    }
}
