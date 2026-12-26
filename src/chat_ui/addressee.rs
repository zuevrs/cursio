//! Whom a Thread is with, where it is an assistant's: its picture and name over the Thread with what it is for and the Project it works in, the `...` of its menu, and in the words of the empty field
//! (`Message ada…`), so that a person who comes back to the Thread sees at once who they are talking to and where. The same head is the head of the page of the assistant (`assistant_space.rs`), in
//! the larger size; a press on the name here is the way back to that page. The window knows the tie (`Workspace::addressee_of`); the Thread asks at each frame and says what it is told, and nothing where it
//! is told nothing, which is every Thread that is not an assistant's.

use super::*;

/// How the Thread asks the window whose Thread it is: none for a Thread that is no assistant's.
pub type Source = std::rc::Rc<dyn Fn(&App) -> Option<Addressee>>;

/// The assistant that a Thread is with, as the window words it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Addressee {
    /// The assistant's name.
    pub name: String,
    /// What it is for, in the few words its person gave it; none where it has none. It stands beside the name, so that who it is and what it is for are in view together.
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

    /// The line over the Thread that says whom it is with and where, in the column of the Thread: the assistant's picture and name, what it is for, the Project it works in, and at the end the `...` of its menu. The
    /// role gives way first, to its ellipsis, when the line is short. A press on the picture and the name is the way back to the page of the assistant, where there is one. Nothing for a Thread that is no
    /// assistant's, which has no line and no room for one.
    pub(super) fn addressee_head(&self, margin: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let one = self.addressee(cx)?;
        let theme = self.theme;
        let project = |words: String| {
            div()
                .flex_none()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(glyph(assets::FOLDER, crate::controls::ICON_SMALL, dim(theme)))
                .child(div().min_w_0().truncate().child(SharedString::from(words)))
        };
        let picture = widgets::tile_painted(22.0, widgets::Painted { on: theme.text, ..widgets::Painted::muted(theme) }, crate::workspace::assistant_identity::face(one.avatar, &one.name), None);
        // The picture and the name are one press: they open the page of the assistant, over the conversation, where the assistant has one.
        let name = div()
            .id("chat-addressee-page")
            .flex_none()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .cursor_pointer()
            .child(picture)
            .child(div().min_w_0().truncate().font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(one.name.clone())))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.show_space(cx);
            }));
        // The name does not give way; the role beside it does, so that a long one ends in an ellipsis before the Project is pushed out.
        let who = div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(named(name, || "chat-addressee-name".to_string()))
            .children(one.role.map(|role| div().min_w_0().truncate().text_color(dim(theme)).child(SharedString::from(role))));
        let more = crate::controls::small_button("chat-addressee-more", assets::MORE, theme).on(Tone::Raised).tip_said(tr!("More"), None).on_click(cx.listener(
            |_, event: &ClickEvent, _, cx| {
                cx.stop_propagation();
                cx.emit(ChatEvent::AssistantSpace(assistant_space::Act::Menu(event.position())));
            },
        ));
        let line = div()
            .w_full()
            .h(px(32.0))
            .flex_none()
            .pl(px(margin))
            .pr(px(margin))
            .flex()
            .items_center()
            .gap(px(16.0))
            .text_size(px(13.0))
            .child(who)
            .children(one.project.map(project))
            .child(div().flex_1())
            .child(named(div().flex_none().child(more), || "chat-addressee-more".to_string()));
        Some(named(in_column(line), || "chat-addressee".to_string()).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::narrow::Class;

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
