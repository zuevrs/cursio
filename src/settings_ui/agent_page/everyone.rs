//! The page for every agent: the first mark of the row on Settings, Agents (`agent_page`), and the page that opens with it. What holds for all the agents is here and shown ONCE, in one card
//! under a head of its own: the agent a new Thread starts with, the note that agents are told, whether they may control Cursio, start agents or bring a tab forward, where a helper opens and
//! when its tab closes, and the person's own instructions under the card. The page of one agent holds nothing of this: it has its own rows only, and the rest of what is rarely changed behind
//! its fold, More. The fold at the end of this page is the one of the settings that no agent owns (`catalogue_page::more`).
//!
//! A search for a setting of one agent is given the names of that agent's frames while this page stands (`AGENT_FRAMES`, one line each that draws nothing): the hit takes the person to the agent that
//! was shown last, or the first (`agent_page_for_row`), and a search for a setting that holds for every agent takes them back here.

use super::*;

/// What the first mark of the row over the page and the head of its page are called.
pub(in crate::settings_ui) const EVERYONE: &str = tr_const!("For every agent");

/// How wide the words of this head are asked to be before the door to Customize goes under them: its sentence is longer than the line of an agent's head, so it asks for more than `WORDS_ASKED`.
const EVERYONE_WORDS_ASKED: f32 = 260.0;

/// What the head says under that name.
const EVERYONE_SAYS: &str = tr_const!("What holds for all of them. What holds for one is on its page, in the row above.");

/// The row of the agent that a new Thread starts with: its title and what a search finds it by.
pub(in crate::settings_ui) const DEFAULT_AGENT: &str = tr_const!("Default agent");
pub(in crate::settings_ui) const DEFAULT_AGENT_WORDS: &str = "default agent new thread start first ready project";

/// What the row says under its title: what the choice is for and what stands where none is made.
pub(in crate::settings_ui) const DEFAULT_AGENT_ABOUT: &str = tr_const!("The agent a new Thread starts with. Without one, the first that is ready starts.");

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
    /// The mark of the first entry: the one that stands for a Thread of any agent on the Tools page.
    fn everyone_tile(&self, size: f32) -> Div {
        widgets::brand_tile(size, threads_tint(), widgets::Face::Glyph(assets::BOT), None, self.theme)
    }

    /// The first mark of the row over the page.
    pub(super) fn agent_page_mark_everyone(&self, picked: bool, cx: &mut Context<Self>) -> AnyElement {
        let tile = self.everyone_tile(TAB_MARK);
        self.agent_page_strip_mark(
            "agent-page-row-everyone".to_string(),
            SharedString::from(tr!(EVERYONE)),
            tile,
            picked,
            |this, window, cx| this.agent_page_pick_everyone(window, cx),
            cx,
        )
    }

    /// The head of this page: its mark, what it is called and one sentence under it, in the place and the size of an agent's head. Pinned over the body, and the
    /// first thing of a narrow body where `padded` is not asked for.
    pub(super) fn agent_page_head_everyone(&self, padded: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let words = div()
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(px(EVERYONE_WORDS_ASKED))
            .min_w_0()
            .flex()
            .flex_col()
            .child(named(
                div().max_w_full().min_w_0().text_size(px(13.5)).line_height(px(17.0)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(tr!(EVERYONE)),
                || "agent-page-name".to_string(),
            ))
            .child(named(
                div().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(tr!(EVERYONE_SAYS)),
                || "agent-page-word".to_string(),
            ));
        // The words and the door to Customize are one flow that wraps, as the head of an agent's is: where the column has not the room for both side by side the door goes under the words.
        let flow = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(controls::MD))
            .gap_y(px(controls::SM))
            .child(words)
            .child(div().flex_none().child(self.agent_page_customize(cx)));
        named(
            div()
                .w_full()
                .min_h(px(HEAD_HEIGHT))
                .py(px(controls::XS))
                .flex_none()
                .when(padded, |head| head.px(px(controls::XL)))
                .flex()
                .items_center()
                .child(named(
                    div()
                        .w_full()
                        .max_w(px(COLUMN_MOST))
                        .flex()
                        .items_center()
                        .gap(px(controls::MD))
                        .child(self.everyone_tile(HEAD_MARK))
                        .child(flow),
                    || "agent-page-column".to_string(),
                )),
            || "agent-page-head".to_string(),
        )
        .into_any_element()
    }

    /// What the body holds while this page stands: the card of what holds for every agent (the choice of the agent that starts a Thread, then `card`, the rows of what they are told and may do
    /// from `teach_rows`), the person's own words under it, the two cards that belong to the page and to no one agent. The fold More comes after these (`agent_page_items`).
    pub(super) fn everyone_items(&self, window: &Window, card: Vec<Item>, cx: &mut Context<Self>) -> Vec<Item> {
        // What a search for a setting of one agent is given while this page stands: a name that draws nothing for each frame of the agent's page.
        let mut items: Vec<Item> = AGENT_FRAMES.into_iter().map(|(label, words)| Item::Within { title: tr!(label), detail: String::new(), words }).collect();
        // The card: the choice of the agent that starts a Thread first, then what every agent is told and may do (`teach_page`).
        items.push(self.default_agent_row(cx));
        items.extend(card);
        // What the person tells every agent besides, in their own words (b2751): one text, after what Cursio itself tells them.
        items.push(Item::Block {
            label: tr!(crate::settings_ui::instructions_row::CUSTOM_INSTRUCTIONS),
            words: crate::settings_ui::instructions_row::CUSTOM_INSTRUCTIONS_WORDS,
            body: self.custom_instructions_block(window, cx).into_any_element(),
        });
        items.push(Item::Card { label: profiles_card::PROFILES, words: profiles_card::PROFILES_WORDS, body: self.profiles_card(window, cx).into_any_element() });
        items.push(Item::Card { label: find::FIND_AGENT, words: find::FIND_AGENT_WORDS, body: self.find_card(window, cx).into_any_element() });
        // Where the config names another computer, the agents on it are set up there: said once for all of them, under the cards.
        if !self.config.machines.is_empty() {
            items.push(Item::Block { label: "", words: "", body: self.agent_page_computers_line(cx) });
        }
        items
    }

    /// The line that says the agents on another computer are set up there, with the button that goes to Computers. It holds for every agent, so it is drawn once, on this page (it stood at the foot
    /// of the page of each agent, the same words thirteen times).
    fn agent_page_computers_line(&self, cx: &mut Context<Self>) -> AnyElement {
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
