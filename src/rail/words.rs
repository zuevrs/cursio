//! What words typed on a card are. The card has a field for the person's own words, and an agent that asks the person to choose is not answered by words:
//! a digit or a yes inside them would pick (a Terminal's dialog is typed the words as keys, an ask that speaks the Thread's own protocol takes them as the
//! value of its answer), and a permission is never given by a sentence that happens to say yes. This is the one rule that says so, with no window of its own,
//! so that the card (does it offer the field) and the shell (does it send what was typed) cannot disagree about it.

use crate::menu::{Kind as MenuKind, Menu};
use crate::waiting::{Kind as Asks, Waiting};

/// What the words that are typed on a card are, for the agent it is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typed {
    /// Nothing is asked that choices answer: the words are a message to the agent.
    Message,
    /// The agent asks for words (its own answer, a question with a place to write in): the words are the answer.
    Answer,
    /// The agent asks the person to choose, or to give leave: words are no answer to it, and are not sent.
    Choose,
}

impl Typed {
    /// Whether words may be sent now.
    pub fn go(self) -> bool {
        self != Typed::Choose
    }
}

/// What typed words are to an agent that shows `menu` on its screen and has `ask` in the queue of what waits for the person, either of which may be none. The
/// menu is what the person is looking at, so it is read first: a prompt for words takes them, and a list to choose from does not. The choices that a Thread
/// told (`Offered`) are such a list, and where its question takes words as well (`OfferedOrWords`) they are the answer. Where there is no menu (a
/// permission, a plan and a sign-in of a Thread have none) the queue's own account of the ask is the rule: a permission, a plan and a
/// sign-in are for choosing (what a permission offers may not be known to the queue, and it is still not words), and a question takes words where it says
/// it does or where it offers nothing to choose from.
pub fn typed_for(menu: Option<&Menu>, ask: Option<&Waiting>) -> Typed {
    if let Some(menu) = menu {
        match menu.kind {
            MenuKind::Text | MenuKind::OfferedOrWords => return Typed::Answer,
            _ if !menu.options.is_empty() => return Typed::Choose,
            _ => {}
        }
    }
    match ask {
        None => Typed::Message,
        Some(ask) => match ask.kind {
            Asks::Permission | Asks::Plan | Asks::SignIn => Typed::Choose,
            Asks::Question if ask.free_text || ask.options.is_empty() => Typed::Answer,
            Asks::Question => Typed::Choose,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waiting::{Item, Queue, Route, Source};
    use std::time::Instant;

    fn menu(kind: MenuKind, options: &[&str]) -> Menu {
        Menu { kind, question: Some("Proceed?".into()), options: options.iter().map(|option| option.to_string()).collect(), cursor: Some(0), more: false }
    }

    /// An ask of kind `kind` as the queue holds it, with `options` and whether it takes `free_text`.
    fn ask(kind: Asks, options: &[&str], free_text: bool) -> Waiting {
        let key = (None, 3);
        let mut item = Item::new(key.clone(), Source::Status, kind, "Run cargo test", Route::Keys { pane: key.clone() });
        item.options = crate::waiting::choices(options);
        item.free_text = free_text;
        let mut queue = Queue::default();
        queue.sync(vec![item], Instant::now());
        queue.of_pane(&key).expect("the ask is held").clone()
    }

    #[test]
    fn words_are_a_message_where_nothing_is_asked() {
        assert_eq!(typed_for(None, None), Typed::Message);
        // A screen that shows a menu with nothing in it asks nothing either.
        assert_eq!(typed_for(Some(&menu(MenuKind::List, &[])), None), Typed::Message);
    }

    #[test]
    fn a_list_to_choose_from_is_not_answered_by_words_whatever_they_say() {
        for kind in [MenuKind::List, MenuKind::YesNo, MenuKind::Row, MenuKind::Boxes, MenuKind::Confirm, MenuKind::Offered] {
            let shown = menu(kind, &["Yes", "No"]);
            assert_eq!(typed_for(Some(&shown), None), Typed::Choose, "{kind:?}");
            assert!(!typed_for(Some(&shown), None).go());
            // Not even when the queue holds a question that takes words: what the person sees is the list.
            assert_eq!(typed_for(Some(&shown), Some(&ask(Asks::Question, &[], true))), Typed::Choose, "{kind:?}");
        }
    }

    #[test]
    fn a_prompt_for_words_takes_them() {
        let own = menu(MenuKind::Text, &["Back to the choices"]);
        assert_eq!(typed_for(Some(&own), None), Typed::Answer);
        assert!(typed_for(Some(&own), None).go());
        // It is read before the queue: a permission standing in the queue does not make the person's own answer a refusal.
        assert_eq!(typed_for(Some(&own), Some(&ask(Asks::Permission, &["Allow once"], false))), Typed::Answer);
    }

    #[test]
    fn the_choices_of_a_thread_that_takes_words_as_well_are_answered_by_them() {
        let both = menu(MenuKind::OfferedOrWords, &["Tabs", "Spaces"]);
        assert_eq!(typed_for(Some(&both), None), Typed::Answer);
        assert!(typed_for(Some(&both), None).go());
        // The menu is what the person sees: a permission standing in the queue does not turn the person's own answer into a refusal.
        assert_eq!(typed_for(Some(&both), Some(&ask(Asks::Permission, &["Allow once"], false))), Typed::Answer);
        // Choices alone are no place for words, and a digit or a yes in them must pick nothing.
        assert_eq!(typed_for(Some(&menu(MenuKind::Offered, &["Tabs", "Spaces"])), Some(&ask(Asks::Question, &["Tabs", "Spaces"], false))), Typed::Choose);
    }

    #[test]
    fn a_permission_a_plan_and_a_sign_in_are_never_answered_by_words() {
        for kind in [Asks::Permission, Asks::Plan, Asks::SignIn] {
            // What it offers may be known or not (a hook says only that the agent waits): it is not words in either case.
            for options in [&["Allow once", "Reject"][..], &[][..]] {
                for free_text in [false, true] {
                    assert_eq!(typed_for(None, Some(&ask(kind, options, free_text))), Typed::Choose, "{kind:?} {options:?} {free_text}");
                }
            }
        }
    }

    #[test]
    fn a_question_takes_words_where_it_says_so_or_offers_nothing_to_choose() {
        assert_eq!(typed_for(None, Some(&ask(Asks::Question, &["Tabs", "Spaces"], true))), Typed::Answer, "it has a place to write in");
        assert_eq!(typed_for(None, Some(&ask(Asks::Question, &[], false))), Typed::Answer, "it offers nothing to choose from");
        assert_eq!(typed_for(None, Some(&ask(Asks::Question, &["Tabs", "Spaces"], false))), Typed::Choose, "a digit in the words would pick one");
    }
}
