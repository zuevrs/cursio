//! Whom a Thread is with, where it is an assistant's: its name over the Thread with the Project it works in, and in the words of the empty field (`Ask ada…`), so that a person who comes back to
//! the Thread sees at once who they are talking to and where. The window knows the tie (`Workspace::addressee_of`); the Thread asks at each frame and says what it is told, and nothing where it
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
}

/// What the empty field says in the Thread of an assistant, whether anything has been said in it or not: it asks for the assistant by name.
pub(super) fn ask_words(name: &str) -> String {
    tr_f!("Ask {name}\u{2026}", name = name)
}

impl ChatView {
    /// Gives the Thread the window's answer to whose Thread it is. A Thread with none is nobody's.
    pub fn set_addressee_source(&mut self, source: Source) {
        self.addressee_source = Some(source);
    }

    /// The assistant that this Thread is with, as the window says it now.
    pub(super) fn addressee(&self, cx: &App) -> Option<Addressee> {
        self.addressee_source.as_ref().and_then(|source| source(cx))
    }

    /// The line over the Thread that says whom it is with and where, in the column of the Thread: the assistant's mark and name, what it is for, and the Project it works in. The role gives way
    /// first, to its ellipsis, when the line is short. Nothing for a Thread that is no assistant's, which has no line and no room for one.
    pub(super) fn addressee_head(&self, margin: f32, cx: &App) -> Option<AnyElement> {
        let one = self.addressee(cx)?;
        let theme = self.theme;
        let part = |mark: &'static str, words: String, ink: gpui_kit::Hsla| {
            div()
                .flex_none()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(glyph(mark, crate::controls::ICON_SMALL, ink))
                .child(div().min_w_0().truncate().child(SharedString::from(words)))
        };
        // The name does not give way; the role beside it does, so that a long one ends in an ellipsis before the Project is pushed out.
        let who = div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(part(assets::BOT, one.name.clone(), theme.text).font_weight(crate::theme::medium()))
            .children(one.role.map(|role| div().min_w_0().truncate().text_color(dim(theme)).child(SharedString::from(role))));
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
            .children(one.project.map(|project| part(assets::FOLDER, project, dim(theme))));
        Some(named(in_column(line), || "chat-addressee".to_string()).into_any_element())
    }
}
