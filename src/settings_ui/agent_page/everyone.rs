//! The page for every agent, under the list of the agents (`list`): what holds for all of them is here and shown ONCE, in one card: the agent a new Thread starts with, the note that agents are told,
//! whether they name their tabs, whether they may control Cursio and, under that master, whether they may start helpers, and the person's own instructions under the card. What is rarely changed
//! is behind the fold at the end of the page, More (`catalogue_page::more`); the page of one agent holds nothing of this.

use super::*;

/// What the group of the rows that hold for every agent is called.
pub(in crate::settings_ui) const EVERYONE: &str = tr_const!("Every agent");

/// The row of the agent that a new Thread starts with: its title and what a search finds it by.
pub(in crate::settings_ui) const DEFAULT_AGENT: &str = tr_const!("Default agent");
pub(in crate::settings_ui) const DEFAULT_AGENT_WORDS: &str = "default agent new thread start first ready project";

/// What the row says under its title: what the choice is for and what stands where none is made.
pub(in crate::settings_ui) const DEFAULT_AGENT_ABOUT: &str = tr_const!("Used when no agent was used before; a new Thread otherwise takes the one used last");

/// The choice that names no agent.
const FIRST_READY: &str = tr_const!("First ready");

/// What the page of one agent is made of, as a search is given it while the page for every agent stands: the label and the words of each frame, in the order the page draws them. The
/// frames of More come after the two that are always drawn.
pub(in crate::settings_ui) const AGENT_FRAMES: [(&str, &str); 8] = [FRAME_SIGN_IN, FRAME_STARTS, FRAME_CURSIO, FRAME_TOOLS, FRAME_HAS, FRAME_ALLOWED, FRAME_FILES, FRAME_PROGRAM];

/// The frames that stand behind the fold of the page of an agent: a search that goes to one of them opens the fold.
pub(in crate::settings_ui) const AGENT_FRAMES_IN_MORE: [(&str, &str); 5] = [FRAME_TOOLS, FRAME_HAS, FRAME_ALLOWED, FRAME_FILES, FRAME_PROGRAM];

/// The colour of the mark that stands for a Thread of any agent. The tile of the Tools page and the first mark of the row have it from here, so that the two marks are one.
pub(in crate::settings_ui) fn threads_tint() -> u32 {
    crate::mark::auto_rgb("Threads")
}

impl SettingsView {
    /// What the body holds while this page stands, under the list of the agents: the group of what holds for every agent (the choice of the agent that starts a Thread first, then `card`, the rows of what
    /// they are told and may do from `teach_rows`) and the person's own words under it. The rest of the page is the fold More (`agent_page_items`).
    pub(super) fn everyone_items(&self, window: &Window, card: Vec<Item>, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![Item::Heading(tr!(EVERYONE))];
        items.push(self.default_agent_row(cx));
        items.extend(card);
        // What the person tells every agent besides, in their own words (b2751): one text, after what Cursio itself tells them.
        items.push(Item::Block {
            label: tr!(crate::settings_ui::instructions_row::CUSTOM_INSTRUCTIONS),
            #[cfg(test)]
            words: crate::settings_ui::instructions_row::CUSTOM_INSTRUCTIONS_WORDS,
            body: self.custom_instructions_block(window, cx).into_any_element(),
        });
        items
    }

    /// The line that says the agents on another computer are set up there, with the button that goes to Computers. It holds for every agent, so it is drawn once, on this page (it stood at the foot
    /// of the page of each agent, the same words thirteen times).
    pub(in crate::settings_ui) fn agent_page_computers_line(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .flex_none()
            .px(px(controls::MD))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(controls::MD))
            .child(named(
                div().flex_1().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(tr!(rows::COMPUTERS_SAY)),
                || "agents-other-computers".to_string(),
            ))
            .child(named(
                widgets::button("agents-open-computers", tr!("Computers"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.go(Page::Computers, window, cx))),
                || "agents-open-computers".to_string(),
            ))
            .into_any_element()
    }

    /// The row of the agent that a new Thread starts with: a choice among the agents that are here and can be a Thread, and `First ready` where none is named. Where `This project`
    /// is chosen it is the project's own choice, with the dot and the link back to the general one (`differing`); the choice `First ready` takes the project's own away.
    pub(in crate::settings_ui) fn default_agent_row(&self, cx: &mut Context<Self>) -> Item {
        let view = self.shown();
        let named_agent = view.default_chat_agent.as_deref();
        let here: Vec<&Entry> = self.catalogue_entries().iter().filter(|entry| entry.kind == catalogue::Kind::Acp && self.catalogue_state(&entry.id) != State::NotFound).collect();
        let mut labels: Vec<SharedString> = vec![SharedString::from(tr!(FIRST_READY))];
        labels.extend(here.iter().map(|entry| SharedString::from(entry.name.clone())));
        let mut names: Vec<String> = vec![String::new()];
        names.extend(here.iter().map(|entry| entry.name.clone()));
        let lit = here.iter().position(|entry| catalogue::is_default(entry, named_agent)).map_or(0, |at| at + 1);
        let this = cx.entity();
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if at == lit {
                return;
            }
            if let Some(name) = names.get(at).cloned() {
                this.update(cx, |this, cx| this.pick(Pick::DefaultChatAgent(name), cx));
            }
        };
        let select = controls::select("agents-default", labels, Some(lit), self.theme, on_pick).within(self.scroll.bounds()).stop(self.stop("agents-default", cx));
        let row = self.row(tr!(DEFAULT_AGENT), tr!(DEFAULT_AGENT_ABOUT), DEFAULT_AGENT_WORDS, div().flex_none().child(select));
        self.differing(&view, crate::config::project::Key::DefaultChatAgent, row, cx)
    }

    /// What the page for every agent says for a script and a test: that it stands, and what its card holds.
    pub(super) fn everyone_describe(&self) -> String {
        let view = self.shown();
        format!("    picked: everyone | default agent: {}\n", view.default_chat_agent.as_deref().filter(|name| !name.is_empty()).unwrap_or(FIRST_READY))
    }
}
