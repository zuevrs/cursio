//! The pane owns the bot header. The Thread uses the same identity for its composer and proposals.

use super::*;

/// How the Thread asks the window whose Thread it is: none for a Thread that is no assistant's.
pub type Source = std::rc::Rc<dyn Fn(&App) -> Option<Addressee>>;

/// The assistant that a Thread is with, as the window words it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Addressee {
    /// The assistant's name.
    pub name: String,
    /// What it is for, in the few words its person gave it; none where it has none.
    pub role: Option<String>,
    /// The Project the Thread works in, by the name the window gives it; none where the Thread has no folder.
    pub project: Option<String>,
    /// The picture that stands for the assistant, the same one that its row at the side and its page have (`assistant_space::avatar_of`).
    pub avatar: &'static str,
}

/// What the empty field says in the Thread of an assistant, whether anything has been said in it or not: it is a message to the assistant, by name.
pub(super) fn ask_words(name: &str) -> String {
    tr_f!("Message {name}\u{2026}", name = name)
}

/// What the empty field says in the Thread of an assistant whose agent ended, where a message is the way back (`resume_by_message`): the words that every Thread says there, with the assistant's name
/// where the room has the place for it, so that the field is a message to her still. Where the room has not, the short words that every Thread says are all that fit.
pub(super) fn resume_words(name: &str, again: bool, class: narrow::Class) -> String {
    match (again, class) {
        (false, narrow::Class::Wide) => tr_f!("Message {name} to resume this Thread", name = name),
        (false, narrow::Class::Medium) => tr_f!("Message {name} to resume", name = name),
        (true, narrow::Class::Wide | narrow::Class::Medium) => tr_f!("Message {name} to try again", name = name),
        (again, class) => super::resume_by_message::resume_words(again, class),
    }
}

impl ChatView {
    /// Only a live send from this field can start a proposal. Keep neither the prompt nor any attachments.
    pub(super) fn assistant_prompt(&self, input: &chat::Input, cx: &mut Context<Self>) {
        let chat::Input::Say { text, files } = input else { return };
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let Some(session) = log.session.as_ref().filter(|_| files.is_empty()) else { return };
        // Use the same removal of standing notes and restart preludes as ChatLog::apply on Event::User.
        let words = crate::chat_restart::displayed_user_text(text);
        if log.working.is_some() || self.addressee(cx).is_none() || words.trim().is_empty()
            || words.trim_start().starts_with(['/', '!', '$', '`']) || words.contains("```") || crate::typeahead::looks_secret(words)
        {
            return;
        }
        let at = log.early_row().unwrap_or(log.items.len());
        let replays = log.replays;
        let session = session.clone();
        cx.emit(ChatEvent::AssistantPrompt { at, replays, session, fingerprint: crate::chat_restart::fork_at::fingerprint(words) });
    }

    /// Gives the Thread the window's answer to whose Thread it is. A Thread with none is nobody's.
    pub fn set_addressee_source(&mut self, source: Source) {
        self.addressee_source = Some(source);
    }

    /// The assistant that this Thread is with, as the window says it now.
    pub(super) fn addressee(&self, cx: &App) -> Option<Addressee> {
        self.addressee_source.as_ref().and_then(|source| source(cx))
    }

    /// The pane already shows the bot. Leave the entire conversation column to the Thread.
    pub(super) fn addressee_head(&self, _margin: f32, _cx: &mut Context<Self>) -> Option<AnyElement> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::narrow::Class;

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_composer_keeps_its_addressee_without_a_second_header(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, _handle, _terminal, view) = crate::chat_ui::window_tests::chat_window(cx, true, Vec::new());
        cx.update(|cx| view.update(cx, |chat, cx| {
            let bot = Addressee { name: "Ada".into(), role: None, project: None, avatar: "" };
            chat.set_addressee_source(std::rc::Rc::new(move |_| Some(bot.clone())));
            assert!(chat.addressee_head(0.0, cx).is_none());
            assert!(ask_words(&chat.addressee(cx).unwrap().name).contains("Ada"));
        }));
    }

    #[test]
    fn the_field_of_an_ended_thread_of_an_assistant_still_names_her_where_the_room_allows_and_never_says_chat() {
        for again in [false, true] {
            let said: Vec<String> = [Class::Wide, Class::Medium, Class::Small, Class::Tiny].into_iter().map(|class| resume_words("Ada", again, class)).collect();
            assert!(said[0].contains("Ada") && said[1].contains("Ada"), "{said:?}");
            assert!(said[0].len() >= said[1].len() && said[1].len() > said[2].len(), "the words get shorter as the room does: {said:?}");
            assert_eq!(said[2], crate::chat_ui::resume_by_message::resume_words(again, Class::Small), "where there is no room for her name the words are those of every Thread");
            assert!(said.iter().all(|words| !words.is_empty() && !words.to_lowercase().contains("chat")), "{said:?}");
        }
    }
}
