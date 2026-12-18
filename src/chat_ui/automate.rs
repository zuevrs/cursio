//! `Make an automation…` in the menu of a message: the person's own words are the first draft of a new Automation in the settings (`schedule_make::sketch`), and nothing is made until the form there is saved.
//!
//! Only a message that the person typed has the line. What an agent said, and the prompt that another agent sent (`control::untagged`), are words that someone else wrote, and an Automation is a standing
//! order that starts an agent by itself, so words of that kind are never the start of one.

use super::*;

/// The words that the menu of `item` offers to make an Automation from: the person's own message, when it has words. A message that waits for its turn is still theirs; the prompt of another agent is not.
pub(super) fn automation_words(item: &Item) -> Option<String> {
    match item {
        Item::User { text, .. } if !text.trim().is_empty() && crate::control::untagged(text).is_none() => Some(text.clone()),
        _ => None,
    }
}

impl ChatView {
    /// The line was pressed on the message at `ix`: the window is told its words, and opens the form of a new Automation drafted from them. Nothing is written and nothing starts.
    pub(super) fn automate_message(&mut self, ix: usize, cx: &mut Context<Self>) {
        let words = self.terminal.read(cx).chat().and_then(|log| log.items.get(ix)).and_then(automation_words);
        if let Some(words) = words {
            cx.emit(ChatEvent::Automate(words));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Item {
        Item::Said(text.to_string())
    }

    fn typed(text: &str) -> Item {
        Item::User { text: text.to_string(), queued: false, files: Vec::new() }
    }

    #[test]
    fn only_a_message_the_person_typed_can_be_made_an_automation_and_its_words_go_whole() {
        assert_eq!(automation_words(&typed("Run the tests every night and tell me what failed")), Some("Run the tests every night and tell me what failed".to_string()));
        let waiting = Item::User { text: "Tidy the notes daily".to_string(), queued: true, files: Vec::new() };
        assert_eq!(automation_words(&waiting).as_deref(), Some("Tidy the notes daily"), "a message that waits for its turn is still the person's own");
        for nobody in [typed(""), typed("  \n "), said("Every day at 9 I will clean up"), Item::Said(String::new())] {
            assert_eq!(automation_words(&nobody), None, "{nobody:?}");
        }
    }

    #[test]
    fn the_prompt_that_another_agent_sent_is_never_the_start_of_an_automation() {
        let sent = crate::control::tagged("Delete the old branches every night", Some(7), Some("builder"));
        assert!(crate::control::untagged(&sent).is_some(), "the mark is read back, so the test says what it means");
        assert_eq!(automation_words(&typed(&sent)), None);
    }
}
