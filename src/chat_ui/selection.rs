//! The bar that comes up over a selection of the conversation: which rows give one, what it offers, and which words it works on.
//!
//! What decides is a plain function with a test; what is drawn is `ChatView::selection_menu` (`cursor.rs`), which only asks it.

use crate::chat::Item;

/// One thing the bar over a selection does, in the order of its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BarAction {
    /// Put the words, quoted, in the field, and the keyboard there.
    Quote,
    /// Put the words on the clipboard.
    Copy,
}

impl BarAction {
    /// What a script clicks it by (`ctl NAME`).
    pub(super) fn name(self) -> &'static str {
        match self {
            BarAction::Quote => "chat-selection-quote",
            BarAction::Copy => "chat-selection-copy",
        }
    }

    /// What the button says.
    pub(super) fn label(self) -> &'static str {
        match self {
            BarAction::Quote => "Quote",
            BarAction::Copy => "Copy",
        }
    }
}

/// What the bar offers over a selection that was let go in the row of this item: nothing, where it gives no bar.
pub(super) fn bar_actions(item: &Item) -> Vec<BarAction> {
    match item {
        Item::Said(_) => vec![BarAction::Quote, BarAction::Copy],
        _ => Vec::new(),
    }
}

/// Whether a selection let go in the row of this item gets a bar.
pub(super) fn bar_for(item: &Item) -> bool {
    !bar_actions(item).is_empty()
}

/// The words a bar works on: what was selected. None where no word is left of it.
pub(super) fn words(selected: &str) -> Option<String> {
    Some(selected.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{How, Step, Tool, ToolState};

    fn user(text: &str, queued: bool) -> Item {
        Item::User { text: text.into(), queued, files: Vec::new() }
    }

    fn tool() -> Item {
        Item::Tool(Tool { id: "1".into(), title: "Run it".into(), kind: "execute".into(), state: ToolState::Done, details: vec![], whole: vec![], parent: None, agent: None, args: None })
    }

    #[test]
    fn what_the_agent_said_gives_a_bar_that_quotes_and_copies() {
        let said = Item::Said("The answer is forty-two.".into());
        assert!(bar_for(&said));
        assert_eq!(bar_actions(&said), [BarAction::Quote, BarAction::Copy]);
    }

    #[test]
    fn his_words_give_the_same_bar() {
        let his = user("fix the build", false);
        assert!(bar_for(&his), "a selection in his own message is quoted as one in an answer is");
        assert_eq!(bar_actions(&his), [BarAction::Quote, BarAction::Copy]);
    }

    #[test]
    fn his_words_that_wait_in_the_queue_give_none() {
        assert!(!bar_for(&user("and the tests", true)));
        assert!(bar_actions(&user("and the tests", true)).is_empty());
    }

    #[test]
    fn a_tool_a_thought_a_plan_a_footer_and_a_note_give_none() {
        let others = [
            tool(),
            Item::Thought("hm".into()),
            Item::Plan(Vec::<Step>::new()),
            Item::Footer { how: How::Fine, words: "done".into(), secs: 1 },
            Item::Note { text: "New".into(), bad: false },
        ];
        for item in others {
            assert!(!bar_for(&item), "{item:?} gives no bar");
            assert!(bar_actions(&item).is_empty(), "{item:?} offers nothing");
        }
    }

    #[test]
    fn the_buttons_keep_the_names_that_scripts_click_them_by() {
        assert_eq!(BarAction::Quote.name(), "chat-selection-quote");
        assert_eq!(BarAction::Copy.name(), "chat-selection-copy");
        assert_eq!((BarAction::Quote.label(), BarAction::Copy.label()), ("Quote", "Copy"));
    }

    #[test]
    fn a_selection_must_hold_words_after_trim() {
        assert_eq!(words(""), None);
        assert_eq!(words("  \n\t "), None, "blanks are no words");
        assert_eq!(words("\u{2003}\u{2003}"), None, "nor is the room at the end of his box");
        assert_eq!(words("forty-two").as_deref(), Some("forty-two"));
    }

    #[test]
    fn the_blanks_round_the_words_are_not_quoted_with_them() {
        assert_eq!(words("\n forty-two \u{2003}\u{2003}").as_deref(), Some("forty-two"));
    }

    /// The bar is read in its source, as the words of a state are (`controls.rs`): what a window shows of a line round it is a picture, and a
    /// picture is only looked at; the law that it has none is kept here.
    #[test]
    fn the_bar_is_the_tone_and_the_shadow_of_what_floats_and_has_no_line_round_it() {
        let source = include_str!("cursor.rs");
        let from = source.find("pub(super) fn selection_menu").expect("the bar is drawn in cursor.rs");
        let drawn = &source[from..];
        let drawn = &drawn[..drawn.find("\n// ----").unwrap_or(drawn.len())];
        assert!(!drawn.contains(".border") && !drawn.contains("card_border"), "a bar has a tone and a shadow and no line");
        assert!(drawn.contains("Tone::Floating"), "it is what floats: the tone and the shadow that the menus have");
        assert!(!drawn.contains("chat-selection-ask") && !drawn.contains("Explain this"), "the agent is not asked on the user's behalf");
    }
}
