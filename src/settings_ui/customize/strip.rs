//! The strip over the two panes of Customize: what the page is for and how many agents are here, the search with the places and the one door of the kind, and ONE row of pills that goes
//! sideways (`pills.rs`): the tabs of the kinds each with how many things it holds, then the agents as chips that carry their names and their own counts. It stands still while the list and the
//! open thing scroll under it, so the first screen answers what the agents have, and which of them has what, before anything is pressed. A window under `NARROW` points keeps the agents in one
//! chip that opens a list, so that the strip does not take the screen from the list.

use super::facts::Look;
use super::*;

/// The first line of the strip: its height, and the room under it.
pub(super) const LEAD_H: f32 = 18.0;
/// The gap between the lines of the strip.
pub(super) const GAP: f32 = controls::SM;
/// The mark of an agent on its chip.
const CHIP_MARK: f32 = 16.0;

impl SettingsView {
    /// The strip, with what it needs to say the numbers: the list that was read (none while it is read), what narrows it, the kinds that have a tab, and whether the window is narrow.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn customize_strip(&self, list: Option<&Customize>, look: &Look, sorts: &[Sort], narrow: bool, carries: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let here: &[VendorId] = list.map(|list| list.here.as_slice()).unwrap_or_default();
        // The tabs, then (where more than one agent is here) a short line and the agents: one row that goes sideways, with the places of the two pills that are lit in it.
        let mut pills = self.customize_tabs(sorts, list, look, cx);
        let active_tab = sorts.iter().position(|&sort| sort == self.customize.sort);
        let mut active_agent = None;
        if here.len() > 1 {
            pills.push(self.customize_pills_divider());
            let first = pills.len();
            if narrow {
                pills.push(self.customize_agent_chip(here, list, look, cx));
                active_agent = Some(first);
            } else {
                pills.extend(self.customize_agent_chips(here, list, look, cx));
                active_agent = Some(first + self.customize.filter.and_then(|agent| here.iter().position(|&id| id == agent)).map_or(0, |ix| ix + 1));
            }
        }
        // While the first read is out nothing is known of the agents, and the strip says nothing of them: `No agent here` is for a read that found none.
        let count = match list {
            None => SharedString::default(),
            Some(_) if here.is_empty() => SharedString::from(tr!("No agent here")),
            Some(_) => SharedString::from(tr_n!(here.len(), "{n} agent here", "{n} agents here")),
        };
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(
                div()
                    .w_full()
                    .h(px(LEAD_H))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(controls::MD))
                    // The words stand where the title above them does, and the count where the close sign ends.
                    .px(px(controls::MD))
                    .child(div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(tr!(LEAD)))
                    .child(div().flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(count)),
            )
            .child(self.customize_top(self.customize.sort, carries, narrow, window, cx))
            .child(self.customize_pills(pills, active_tab, active_agent))
    }

    /// The search, the menu of places and the one door of the kind, in one row (the door is left out when the empty list under it carries it).
    fn customize_top(&self, sort: Sort, carries: bool, narrow: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let focus = self.customize.search.read(cx).focus.clone();
        let state = if focus.is_focused(window) { controls::FieldState::Focused } else { controls::FieldState::Rest };
        // The button that empties the search is there while it has words in it.
        let clear = (!self.customize.search.read(cx).text().is_empty()).then(|| {
            named(
                controls::small_button("customize-search-clear", assets::CLOSE, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.customize_search_clear(window, cx))),
                || "customize-search-clear".to_string(),
            )
        });
        let search = named(
            controls::field_well(&theme, state)
                .id("customize-search")
                .flex_1()
                .min_w_0()
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(glyph(assets::SEARCH, controls::ICON, theme.text_faint))
                .child(div().flex_1().min_w_0().child(self.customize.search.clone()))
                .children(clear),
            || "customize-search".to_string(),
        );
        let scope = named(
            controls::chip("customize-scope", self.customize_places_words(narrow), theme)
                .boxed(controls::CONTROL)
                .icon(assets::GLOBE)
                .chevron()
                .selected(self.customize.menu)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.customize.menu = !this.customize.menu;
                    this.customize.agent_menu = None;
                    cx.notify();
                })),
            || "customize-scope".to_string(),
        );
        let door = door_of(sort).filter(|_| !carries).map(|(label, door)| {
            named(
                widgets::button("customize-door", label, widgets::Kind::Secondary, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.customize_door_pressed(door, window, cx))),
                || "customize-door".to_string(),
            )
        });
        div().w_full().flex().items_center().gap(px(controls::SM)).child(search).child(scope).children(door)
    }

    /// What the chip of places says: the places that are ticked, by name (`Everywhere` when every one is), or how many in a window that has no room for the names.
    fn customize_places_words(&self, narrow: bool) -> SharedString {
        let ticks = self.customize.ticks;
        let in_a_project = self.front.is_some();
        let mut named: Vec<String> = Vec::new();
        if ticks.user {
            named.push(tr!("User").to_string());
        }
        if ticks.project && in_a_project {
            named.push(tr!("Project").to_string());
        }
        if ticks.library {
            named.push(tr!("Library").to_string());
        }
        if ticks.built_in {
            named.push(tr!("Built-in").to_string());
        }
        let every = ticks.user && ticks.library && ticks.built_in && (ticks.project || !in_a_project);
        match named.len() {
            0 => SharedString::from(tr!("No place")),
            _ if every => SharedString::from(tr!("Everywhere")),
            1 => SharedString::from(named.remove(0)),
            more if narrow => SharedString::from(tr_f!("{more} places", more = more)),
            _ => SharedString::from(named.join(", ")),
        }
    }

    pub(super) fn customize_project_words(&self) -> String {
        match &self.front {
            Some(front) => tr_f!("Project: {}", front.name),
            None => tr!("Project").to_string(),
        }
    }

    /// What the chip of places opens: where the things come from, each with a tick. It hangs under the chip, on top of the page.
    pub(super) fn customize_scope_menu(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let ticks = self.customize.ticks;
        let mut lines: Vec<(Scope, String, &'static str)> = vec![(Scope::User, tr!("User").to_string(), tr!("your home folder"))];
        if self.front.is_some() {
            lines.push((Scope::Project, self.customize_project_words(), tr!("this folder")));
        }
        lines.push((Scope::Library, tr!("Library").to_string(), tr!("kept by Cursio")));
        lines.push((Scope::BuiltIn, tr!("Built-in").to_string(), tr!("put there by the agent")));
        let rows = lines.into_iter().map(|(scope, label, note)| {
            let id = format!("customize-scope-{}", scope_key(scope).to_lowercase().replace(' ', "-"));
            let on = ticks.has(scope);
            let row = div()
                .id(SharedString::from(id.clone()))
                .w_full()
                .h(px(controls::MENU_ROW))
                .px(px(controls::SM))
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .cursor_pointer()
                .lit(&theme, Lit::Menu)
                .child(div().w(px(16.0)).flex_none().children(on.then(|| glyph(assets::CHECK, controls::ICON_SMALL, theme.text))))
                .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(label)))
                .child(div().flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(note))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.customize.ticks.flip(scope);
                    this.customize_open_none(cx);
                    cx.notify();
                }));
            named(row, move || id).into_any_element()
        });
        named(
            div()
                .absolute()
                .top(px(LEAD_H + GAP + controls::CONTROL + controls::XS))
                .right_0()
                .w(px(300.0))
                .p(px(controls::XS))
                .flex()
                .flex_col()
                .shaped(Form::Popup)
                .tone(&theme, Tone::Floating)
                .edge(&theme, Tone::Floating)
                .shadow(crate::design::shadow(&theme, Tone::Floating))
                .child(div().px(px(controls::SM)).h(px(24.0)).flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(tr!("Show things from")))
                .children(rows),
            || "customize-scope-menu".to_string(),
        )
    }

    /// The tabs of the kinds that an agent here has, each with how many things it holds under what is narrowed (`Look::tab_count`), as pills of the one row.
    fn customize_tabs(&self, sorts: &[Sort], list: Option<&Customize>, look: &Look, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        sorts
            .iter()
            .map(|&sort| {
                let id = format!("customize-pill-{}", sort.slug());
                let number = list.and_then(|list| look.tab_count(list, sort));
                let tab = controls::chip(SharedString::from(id.clone()), tr!(sort.title()), theme)
                    .boxed(controls::CONTROL)
                    .selected(self.customize.sort == sort)
                    .child(div().text_size(px(11.5)).text_color(theme.text_faint).child(number.map(|number| number.to_string()).unwrap_or_default()))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.customize.sort = sort;
                        this.customize_open_none(cx);
                        this.customize.menu = false;
                        this.customize.agent_menu = None;
                        cx.notify();
                    }));
                // A pill keeps its own width in the row, which goes sideways and does not squeeze them.
                div().flex_none().child(named(tab, move || id)).into_any_element()
            })
            .collect()
    }

    /// One chip: the words, and the number that follows them; it stands lit while the list is narrowed to what it names. A mark goes before the words when it has one.
    fn customize_chip(&self, id: String, mark_of: Option<&'static VendorSpec>, words: &str, number: Option<usize>, on: bool, dim: bool) -> Stateful<Div> {
        let theme = self.theme;
        div()
            .id(SharedString::from(id))
            .h(px(controls::CONTROL))
            .px(px(controls::SM))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .shaped(Form::Control)
            .cursor_pointer()
            .lit_shaped(&theme, Lit::Chip)
            .when(on, |chip| chip.selected_tone(&theme, Tone::Panel))
            .children(mark_of.map(|card| mark(card, CHIP_MARK, theme)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(if on { theme.text } else if dim { theme.text_faint } else { theme.text_dim })
                    .child(SharedString::from(words.to_string())),
            )
            .children(number.map(|number| div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(number.to_string()))))
    }

    /// The agents as chips that have their names and their own counts, `All agents` first: wide windows draw them all, after the tabs in the one row.
    fn customize_agent_chips(&self, here: &[VendorId], list: Option<&Customize>, look: &Look, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let sort = self.customize.sort;
        let all_count = list.map(|list| look.rows_for(list, sort, None).len());
        let all = named(
            self.customize_chip("customize-agent-all".to_string(), None, tr!("All agents"), all_count, self.customize.filter.is_none(), false).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.customize.filter = None;
                    this.customize_open_none(cx);
                    cx.notify();
                },
            )),
            || "customize-agent-all".to_string(),
        );
        let chips = here.iter().map(|&agent| {
            let card = agent.spec();
            let id = format!("customize-agent-{}", card.key);
            let on = self.customize.filter == Some(agent);
            let number = list.and_then(|list| look.agent_count(list, sort, agent));
            named(
                self.customize_chip(id.clone(), Some(card), card.chip_label, number, on, number.is_none_or(|number| number == 0)).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.customize.filter = Some(agent);
                    this.customize_open_none(cx);
                    cx.notify();
                })),
                move || id,
            )
            .into_any_element()
        });
        std::iter::once(all.into_any_element()).chain(chips).collect()
    }

    /// The agents of a narrow window: one chip that says which is chosen and how many things it holds, and opens the list of them (`customize_agent_menu`).
    fn customize_agent_chip(&self, here: &[VendorId], list: Option<&Customize>, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let sort = self.customize.sort;
        let (words, card, number) = match self.customize.filter.filter(|agent| here.contains(agent)) {
            Some(agent) => (agent.spec().chip_label, Some(agent.spec()), list.and_then(|list| look.agent_count(list, sort, agent))),
            None => (tr!("All agents"), None, list.map(|list| look.rows_for(list, sort, None).len())),
        };
        let open = self.customize.agent_menu.is_some();
        let chip = self
            .customize_chip("customize-agent-menu".to_string(), card, words, number, open, false)
            .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                this.customize.agent_menu = if this.customize.agent_menu.is_some() { None } else { Some(event.position()) };
                this.customize.menu = false;
                cx.notify();
            }))
            .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_faint));
        named(chip, || "customize-agent-menu".to_string()).into_any_element()
    }

    /// The list that the agents' chip opens in a narrow window: every agent with its mark, its name and its count, the one that is chosen ticked. Each row keeps the name of the chip that a wide
    /// window draws for the agent (`customize-agent-KEY`), so that a script presses the same name in either.
    pub(super) fn customize_agent_menu(&self, here: &[VendorId], list: Option<&Customize>, look: &Look, at: Point<Pixels>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let sort = self.customize.sort;
        let row = |id: String, card: Option<&'static VendorSpec>, words: &str, number: Option<usize>, on: bool, pick: Option<VendorId>, cx: &mut Context<Self>| {
            let id_for = id.clone();
            named(
                div()
                    .id(SharedString::from(id))
                    .w_full()
                    .h(px(controls::MENU_ROW))
                    .px(px(controls::SM))
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .cursor_pointer()
                    .lit(&theme, Lit::Menu)
                    .child(div().w(px(16.0)).flex_none().children(on.then(|| glyph(assets::CHECK, controls::ICON_SMALL, theme.text))))
                    .children(card.map(|card| mark(card, CHIP_MARK, theme)))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(words.to_string())))
                    .children(number.map(|number| div().flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(number.to_string()))))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.customize.filter = pick;
                        this.customize_open_none(cx);
                        this.customize.agent_menu = None;
                        cx.notify();
                    })),
                move || id_for,
            )
            .into_any_element()
        };
        let mut rows: Vec<AnyElement> = vec![row(
            "customize-agent-all".to_string(),
            None,
            tr!("All agents"),
            list.map(|list| look.rows_for(list, sort, None).len()),
            self.customize.filter.is_none(),
            None,
            cx,
        )];
        for &agent in here {
            let card = agent.spec();
            let number = list.and_then(|list| look.agent_count(list, sort, agent));
            rows.push(row(format!("customize-agent-{}", card.key), Some(card), card.display_name, number, self.customize.filter == Some(agent), Some(agent), cx));
        }
        let card = div()
            .w(px(260.0))
            .max_h(px(360.0))
            .p(px(controls::XS))
            .flex()
            .flex_col()
            .overflow_hidden()
            .shaped(Form::Popup)
            .tone(&theme, Tone::Floating)
            .edge(&theme, Tone::Floating)
            .shadow(crate::design::shadow(&theme, Tone::Floating))
            .children(rows);
        gpui_kit::deferred(
            div()
                .id("customize-agent-menu-scrim")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.customize.agent_menu = None;
                        cx.notify();
                    }),
                )
                .child(
                    gpui_kit::anchored()
                        .position(point(at.x, at.y + px(14.0)))
                        .snap_to_window_with_margin(px(controls::SM))
                        .child(controls::mount(named(card, || "customize-agent-menu-list".to_string()), "customize-agent-menu-list")),
                ),
        )
        .with_priority(crate::layers::Layer::Menu.level())
        .into_any_element()
    }
}
