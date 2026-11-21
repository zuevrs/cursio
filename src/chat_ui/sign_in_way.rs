//! Where a sign-in goes when the page that the agent opens ends in a code. A Thread has no place for that code (the owner's words of 2026-11-21: «если бы я через туи был - норм. но в треде то где
//! я вставлю»), so an agent whose card says `SignInRoute::AtTerminal` signs in at the terminal of the pane by its own line, where the code goes in, and the card of its sign-in says so
//! (`firstrun::thread_sign_in_words`, under `Sign in`). While any other agent signs itself in, in the browser, the Thread says so over the field and offers the terminal for a page that asks for a code
//! (`signing_parts`, `Input::SignInAtTerminal`). The route is the card's (`VendorSpec::sign_in_route`); the engine's side is `acp/engine/session.rs`.

use super::*;

impl ChatView {
    /// The line under `Sign in` for the agent of this Thread (`firstrun::thread_sign_in_words`), from its card: the one that its start line or its name finds. None where the Thread has no agent that is known by
    /// a card, and where the card sends `Sign in` by the agent.
    pub(super) fn sign_in_card_line(&self, cx: &App) -> Option<String> {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let program: Vec<String> = terminal.chat_command().and_then(crate::agents::acp_command_of).map(|own| own.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
        crate::firstrun::thread_sign_in_words(crate::vendors::acp_vendor(&program, &log.who, false)?)
    }

    /// What the pill on the field's top edge holds while the agent signs itself in, in the browser (`Event::SignInByAgent`): a spinner and the words of it, and, where the card has a line
    /// of its own to sign in by at the terminal of this pane (`escape`), the quiet question that the page may be asking and the button that answers it. A page that asks for a code has
    /// no place in a Thread for it, and the terminal has (`Input::SignInAtTerminal`: the engine gives up the attempt and runs the card's line there).
    pub(super) fn signing_parts(&self, who: &str, escape: bool, cx: &Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let who = if who.is_empty() { tr!("the agent") } else { who };
        // The words are cut where the pane is narrow (the pill shrinks, `edge`), and the button that answers is not: it is what the pill is for.
        let mut parts = vec![
            widgets::spinner(12.0, theme.working(), "chat-signing-in-spin"),
            named(div().min_w_0().truncate().child(SharedString::from(tr_f!("Signing in to {who}\u{2026}", who = who))), || "chat-signing-in".to_string()).into_any_element(),
        ];
        if escape {
            let view = cx.weak_entity();
            parts.push(named(div().min_w_0().truncate().child(tr!("The browser asks for a code?")), || "chat-signing-in-code".to_string()).into_any_element());
            // The size of the pill that it stands in, and of the words in it (`edge`).
            let button = widgets::button("chat-sign-in-at-terminal", tr!("Sign in at the terminal"), widgets::Kind::Quiet, theme)
                .flex_none()
                .h(px(CHIP))
                .px(px(S2))
                .text_size(px(META))
                .on_click(move |_: &ClickEvent, _, cx| {
                    view.update(cx, |this, cx| {
                        this.tell(&chat::Input::SignInAtTerminal, cx);
                        cx.notify();
                    })
                    .ok();
                });
            parts.push(named(button, || "chat-sign-in-at-terminal".to_string()).into_any_element());
        }
        parts
    }
}
