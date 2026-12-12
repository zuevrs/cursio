//! The first rules file of a project (b4769): in the empty Thread of an agent whose own `/init` cannot be run from the Thread (Codex's is a command of its screen, Gemini CLI's is a
//! word that no door names: `vendors::rules_file`), where the folder has no rules file yet, the line under the field says so and has one button, `Create` and the name of the file. A press sends ONE
//! plain message, the one a person would type, and the Thread goes on as it does for any message: the agent writes the file with its own tools and under its own permissions, so the
//! window writes nothing and calls no one but the agent that the person is talking to.
//!
//! It stands in the place of the quiet line of tips, takes the line's room, goes with the same cross (the setting `show_tips`) and gives way to everything that gives way to the tips:
//! a Thread with words in the field or with something said in it, an agent that is not up, a pane without the room. It is for a Thread on this computer, whose folder can be looked in.

use super::*;
use crate::vendors::{VendorId, rules_file::RulesFile};
use crate::design::Lit;

/// The message that a press sends. It asks for the file by name and says what is in it, and it leaves the choice of what to read to the agent: in a folder with almost nothing in it
/// the agent has little to go on, so the message says to keep the file short and ask.
pub(super) fn message(file: &str) -> String {
    tr_f!(
        "Create the file {file} in this folder: a short guide for the coding agents that work on this project. Say what the project is, how to build, run and test it, and the conventions to follow. Read the files here first. If there is little here yet, keep it short and ask me what you need to know.",
        file = file
    )
}

impl ChatView {
    /// The agent and the rules file that the line offers now, none where nothing is offered: the line of tips is on, the Thread is on this computer, nothing was sent from its field
    /// (a press that was just made has sent its message before the agent has told it back, and must not be made twice), the field is empty and takes words, the agent is one of
    /// those that have a file to offer, and the folder of the Thread has no rules file (`RulesFile::is_in`).
    pub(super) fn rules_offer_now(&self, cx: &App) -> Option<(VendorId, RulesFile)> {
        if !self.tips.on || !self.local || !self.empty || self.recall.said_here() || !self.takes_words(cx) {
            return None;
        }
        let vendor = crate::vendors::by_name(&self.terminal.read(cx).chat()?.who)?;
        let file = crate::vendors::rules_file::offered(vendor)?;
        let base = self.suggestion_base(cx)?;
        // Asked of the disk on a thread of its own and waited for a blink (`stuck_disk`): the line is asked for at each frame of an empty Thread, and a folder on a mount that does not answer is not known to
        // have no rules file, so nothing is offered for now.
        let folder = base.clone();
        let has_none = crate::stuck_disk::looked("rules", &base, move || folder.is_dir().then(|| !file.is_in(&folder)))??;
        has_none.then_some((vendor, file))
    }

    /// The line as it hangs under the field now, in the place of the tips: the button, what it does in the faintest ink, and the cross at the end. None where nothing is offered or
    /// where the pane has not the room that the line of tips needs.
    pub(super) fn rules_offer_line(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !tips::fits(self.starters_room()) {
            return None;
        }
        let (vendor, file) = self.rules_offer_now(cx)?;
        let theme = self.theme;
        let dim = dim(theme);
        let who = vendor.spec().display_name;
        let create = tr_f!("Create {file}", file = file.name);
        let view = cx.entity().downgrade();
        let button = named(
            div()
                .id("chat-rules-create")
                .flex_none()
                .h(px(tips::LINE))
                .px(px(S2))
                .flex()
                .items_center()
                .gap(px(S2))
                .shaped(Form::Chip)
                .text_size(px(THREAD_META))
                .text_color(theme.text)
                .cursor_pointer()
                .lit_shaped(&theme, Lit::Menu)
                .tooltip(widgets::tip_with(
                    create.clone(),
                    tr_f!("Sends {agent} one message that asks for it \u{b7} you can stop it like any message", agent = who),
                    theme,
                ))
                .on_click(move |_: &ClickEvent, window, cx| {
                    view.update(cx, |this, cx| this.ask_for_rules(window, cx)).ok();
                })
                .child(div().flex_none().child(glyph(assets::FILE_PLUS, crate::controls::ICON_SMALL, dim)))
                .child(SharedString::from(create)),
            || "chat-rules-create".to_string(),
        );
        let says = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(THREAD_META))
            .text_color(theme.text_faint)
            .child(SharedString::from(tr_f!("There is no {file} in this folder yet", file = file.name)));
        let mut cross = super::cards::icon_button(("chat-rules-dismiss", 0), assets::CLOSE, theme, cx).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.tips_dismissed(cx)));
        cross.interactivity().tooltip(widgets::tip(tr!("Hide tips"), None, None, theme));
        let line = div()
            .w_full()
            .min_w_0()
            .h(px(tips::LINE))
            .flex()
            .items_center()
            .gap(px(S2))
            .child(button)
            .child(says)
            .child(div().flex_none().child(named(cross, || "chat-rules-dismiss".to_string())));
        Some(named(line, || "chat-rules".to_string()).into_any_element())
    }

    /// The button was pressed: the message is put in the field and sent as the person's own would be (`send`), so that it is held for an agent that is still on its way, shows as the
    /// first row of the Thread and is stopped like any message. Where the offer is gone by now (the file was made, the field was written in) nothing is sent.
    pub(super) fn ask_for_rules(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, file)) = self.rules_offer_now(cx) else {
            return;
        };
        let words = message(file.name);
        self.composer.update(cx, |input, cx| input.set_value(words, window, cx));
        self.empty = false;
        self.draft_edited = true;
        self.send(window, cx);
    }
}
