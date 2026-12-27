//! Bound a delegated UI action to what the person actually named. This
//! never runs a command. It intersects a V3 handoff with the current
//! accessibility tree, in addition to the ordinary lease and policy.
#[derive(Debug, Clone)]
pub(super) struct Mentions {
    words: Vec<String>,
    first: usize,
}

fn tokens(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_' | '+'))
        .filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

impl Mentions {
    pub(super) fn from_request(line: &str) -> Option<Self> {
        if line.len() > 512 || line.contains(char::is_control) || line.contains(['?', '¿', '/', '\\', ':', ';']) {
            return None;
        }
        let full = tokens(line);
        // Never allow a negative, a choice, an explanation or conditional
        // instructions to become an order by dropping the surrounding words.
        if full.iter().any(|w| matches!(w.as_str(),
            "or" | "not" | "no" | "never" | "dont" | "don" | "avoid" | "skip" | "stop" | "cancel" |
            "unless" | "if" | "either" | "except" | "without" | "instead" | "before" | "how" | "whether" |
            "не" | "нет" | "ни" | "ли" | "либо" | "или" | "если" | "кроме" | "вместо" | "никогда" | "как" |
            "отмена" | "отмени" | "стоп" | "без" | "пропусти" | "нельзя" | "объясни" | "почему"
        )) { return None }
        // A later sentence is not permission for more work. In particular,
        // asking for a verbal report must not activate a confirmation control.
        let words = tokens(line.split(['.', '!']).next()?);
        let verb = words.iter().position(|w| matches!(w.as_str(),
            "select" | "choose" | "pick" | "activate" | "toggle" | "выбери" | "переключи" | "выберите" | "отметь" | "активируй"
        ))?;
        if words[..verb].iter().any(|w| !matches!(w.as_str(),
            "please" | "first" | "in" | "on" | "the" | "this" | "that" | "window" | "selected" |
            "shared" | "current" | "active" | "here" | "now" | "пожалуйста" | "сначала" | "теперь" | "в" | "на" |
            "окне" | "этом" | "текущем" | "открытом" | "выбранном" | "здесь" | "сейчас"
        )) { return None }
        let first = verb + 1;
        (first < words.len()).then_some(Self { words, first })
    }

    fn span(&self, label: &str) -> Option<(usize, usize)> {
        let terms = tokens(label);
        if terms.is_empty() || !terms.iter().any(|t| t.chars().any(char::is_alphanumeric))
            || label.chars().any(|c| !c.is_alphanumeric() && !matches!(c, ' ' | '-' | '_' | '+'))
            || terms.iter().all(|w| matches!(w.as_str(), "and" | "next" | "then" | "first" | "the" | "after" |
                "и" | "потом" | "после" | "него" | "неё" | "первым" | "затем" | "сначала")) { return None }
        let mut positions = self.words.windows(terms.len()).enumerate().filter(|(_, s)| *s == terms.as_slice());
        let (start, _) = positions.next()?;
        if start < self.first || positions.next().is_some() { return None }
        Some((start, start + terms.len()))
    }

    // Re-evaluate the list of controls after each step. A new window
    // state may contain a name which was absent on the previous frame.
    pub(super) fn first_visible<'a>(&self, labels: impl Iterator<Item = &'a str>) -> Option<String> {
        let mut earliest = None;
        for label in labels {
            let Some((start, end)) = self.span(label) else { continue };
            if let Some((at, stop, _)) = &earliest {
                if start < *stop && *at < end { return None }
                if start > *at { continue }
            }
            earliest = Some((start, end, label.to_lowercase()));
        }
        let (at, _, title) = earliest?;
        // Never skip an unknown target or treat the object of a later
        // sentence as the next selection when a control went missing.
        let gap = &self.words[self.first..at];
        if gap.iter().any(|w| !matches!(w.as_str(),
            "a" | "an" | "the" | "and" | "next" | "then" | "first" | "after" | "that" | "it" |
            "button" | "buttons" | "item" | "option" | "select" | "choose" | "pick" |
            "и" | "а" | "далее" | "затем" | "сначала" | "после" | "него" | "неё" | "нее" | "этого" |
            "потом" | "кнопку" | "кнопки" | "выбери" | "выберите" | "пункт" | "вариант"
        )) { return None }
        Some(title)
    }

    pub(super) fn exhausted(&self) -> bool {
        self.first == self.words.len()
    }

    pub(super) fn spend(&mut self, label: &str) -> bool {
        let Some((_, end)) = self.span(label) else { return false };
        self.first = end;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_named_control_on_each_current_frame_can_be_spent_in_order() {
        let mut m = Mentions::from_request("Please choose red velvet and then Marigold. Report completion.").unwrap();
        assert_eq!(m.first_visible(["marigold", "Red Velvet", "Complete"].into_iter()).as_deref(), Some("red velvet"));
        assert!(m.first_visible(["Velvet", "Red Velvet"].into_iter()).is_none());
        assert!(m.spend("red velvet"));
        assert!(!m.spend("Red Velvet"));
        assert_eq!(m.first_visible(["Report", "Marigold"].into_iter()).as_deref(), Some("marigold"));
        assert!(m.spend("Marigold"));
        assert!(m.first_visible(["Report", "Marigold", "Completion"].into_iter()).is_none());
        assert!(!m.spend("old"));
    }

    #[test]
    fn no_prefix_conditions_repetitions_or_ambiguous_names() {
        for s in ["Please do not select Gold", "select cold or warm", "Tell me how to select April",
            "выбери вкладку только если можно", "Select Bronze?", "пропусти первый и выбери дом"] {
            assert!(Mentions::from_request(s).is_none());
        }
        for s in ["Pick Art and Art", "Pick Arthur", "Choose Art-Blue", "Pick Salt then Art", "Select Shade and read Art"] {
            assert!(Mentions::from_request(s).unwrap().first_visible(["Art"].into_iter()).is_none());
        }
    }

    #[test]
    fn matches_labels_revealed_later_in_a_different_language() {
        let mut m = Mentions::from_request("Пожалуйста, отметь янтарь, малахит и опал").unwrap();
        for name in ["Янтарь","Малахит","Опал"] {
            assert_eq!(m.first_visible(["Да", name, "Очистить"].into_iter()),Some(name.to_lowercase()));
            assert!(m.spend(name));
        }
        assert!(m.first_visible(["Очистить"].into_iter()).is_none());
    }
}
