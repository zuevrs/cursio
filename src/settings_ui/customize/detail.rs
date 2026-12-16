//! The thing that was pressed, beside the list: what it is and where it is kept, then each agent that is here in the group it is in (what is wrong with it, has it, could have it, is without it),
//! each with how it has it in words and the one button that goes with that (`Give`, `Take back`, a switch, a link to the agent's own screen, a way to the file that needs a look), and
//! at the foot what only the thing itself does (`Open file`, `Remove`, the doors to other pages). With nothing pressed the place holds a short guide to what the marks say. The change that
//! Give or Take back asked the library for is drawn at the top of it: next to the line that asked.

use super::facts::{self, Group, Line};
use super::rows::{fault_who, fault_words};
use super::*;

/// How wide the place of the open thing is beside the list, in a window wide enough for both.
pub(super) const DETAIL_W: f32 = 340.0;
/// The mark of an agent on its line.
const LINE_MARK: f32 = 18.0;

impl SettingsView {
    /// The card of the change that is being looked at, or of what the last one said, as the library draws it: it stands in the place of the open thing, over what it changes.
    pub(super) fn customize_change_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.library_change_card(cx).map(IntoElement::into_any_element)
    }

    /// The place of the open thing while nothing is open: the things that need a look, each a press away, and what the marks on a row say.
    pub(super) fn customize_guide(&self, rows: &[Thing<'_>], here: &[VendorId], change: Option<AnyElement>, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let line = |words: &'static str| div().text_size(px(12.5)).line_height(px(18.0)).text_color(theme.text_dim).child(words);
        // What is wrong, and in which agent: the faults of the rows that the list shows now.
        let mut wrong: Vec<AnyElement> = Vec::new();
        for row in rows {
            let lines = self.customize_lines(row, here);
            let Some(fault) = facts::fault_of(&lines, row) else { continue };
            let agents: Vec<VendorId> = lines
                .iter()
                .filter(|(agent, line)| match fault {
                    facts::Fault::Broken => facts::broken_of(row, *agent).is_some(),
                    facts::Fault::Conflict => matches!(line, Line::Conflict),
                })
                .map(|(agent, _)| *agent)
                .collect();
            let agent = agents.first().copied();
            let (sort, name) = (row.kind, row.name.clone());
            let id = format!("customize-fault-{}-{}", sort.slug(), crate::probe::slug(&row.name, || "thing".to_string()));
            let press = div()
                .id(SharedString::from(id.clone()))
                .w_full()
                .px(px(controls::MD))
                .py(px(controls::XS))
                .flex()
                .items_center()
                .gap(px(controls::MD))
                .cursor_pointer()
                .lit(&theme, Lit::Row)
                .children(agent.map(|agent| mark(agent.spec(), LINE_MARK, theme)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().min_w_0().truncate().text_size(px(12.5)).font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(row.name.clone())))
                        .child(
                            div()
                                .flex()
                                .gap(px(6.0))
                                .text_size(px(12.0))
                                .line_height(px(17.0))
                                .child(div().flex_none().text_color(theme.warn).child(fault_words(fault)))
                                .children(fault_who(&agents).map(|who| div().min_w_0().truncate().text_color(theme.text_faint).child(who))),
                        ),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.customize.open = Some((sort, name.clone()));
                    this.customize.detail_scroll.set_offset(point(px(0.0), px(0.0)));
                    this.library_let_go(cx);
                }));
            wrong.push(named(press, move || id).into_any_element());
        }
        let look = (!wrong.is_empty()).then(|| div().w_full().flex().flex_col().child(self.customize_group_label(Group::Look, wrong.len())).children(wrong));
        named(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .pb(px(controls::MD))
                .children(change.map(|card| div().w_full().px(px(controls::SM)).pt(px(controls::SM)).child(card)))
                .children(look)
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(controls::MD))
                        .p(px(controls::MD))
                        .child(div().text_size(px(controls::SETTING_TITLE)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(tr!("Press a row to see which agents have it")))
                        .child(line(tr!("The marks at the end of a row are the agents that read it.")))
                        .child(line(tr!("A thing of the library is given to an agent as a link, and taken back by removing only the link.")))
                        .child(line(tr!("What an agent made itself is only read: Cursio never changes it."))),
                ),
            || "customize-guide".to_string(),
        )
    }

    /// What a thing of this source is, in a sentence.
    fn customize_source_words(&self, row: &Thing<'_>) -> &'static str {
        match row.source {
            Source::Library => tr!("Kept in the library. An agent is given a link to it, and Take back removes only the link."),
            Source::Cursio => tr!("Cursio's own. Cursio sets it up for the agents that have it."),
            Source::Plugin => tr!("Came with a plugin that an agent installed."),
            Source::Own => tr!("A file of an agent's own. Cursio only reads it."),
        }
    }

    /// The label of a group of lines: its words and how many agents are in it.
    fn customize_group_label(&self, group: Group, count: usize) -> Div {
        let theme = self.theme;
        let words = match group {
            Group::Look => tr!("Needs a look"),
            Group::Has => tr!("Has it"),
            Group::Could => tr!("Could have it"),
            Group::Without => tr!("Without it"),
        };
        div()
            .w_full()
            .px(px(controls::MD))
            .pt(px(controls::SM))
            .pb(px(2.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(11.0))
            .line_height(px(16.0))
            .text_color(if group == Group::Look { theme.warn } else { theme.text_dim })
            .child(words)
            .child(div().text_color(theme.text_faint).child(SharedString::from(count.to_string())))
    }

    /// The words of how an agent has a thing (the line that it is in, and why its file could not be read where it could not).
    fn customize_line_words(&self, row: &Thing<'_>, agent: VendorId, line: &Line) -> String {
        let sort = row.kind;
        let who = |from: &Option<VendorId>| match from {
            Some(owner) => tr_f!("reads {agent}'s folder", agent = owner.spec().display_name),
            None => tr!("reads a shared folder").to_string(),
        };
        let words = match line {
            Line::HasNoKind => tr_f!("has no {}", tr!(sort.noun())),
            Line::NotRead => tr_f!("Cursio does not read its {}", things(sort)),
            Line::Cursios { has, note } => match sort {
                Sort::Servers => (if *has { tr!("has Cursio's tools") } else { tr!("does not have them") }).to_string(),
                _ => note.clone().unwrap_or_else(|| (if *has { tr!("set up") } else { tr!("not set up") }).to_string()),
            },
            Line::Linked => tr!("linked by Cursio").to_string(),
            Line::ReadsLibrary(from) | Line::Reads(from) => who(from),
            Line::NotGiven => tr!("not given").to_string(),
            Line::Conflict => tr_f!("has its own with that name, in its {}", tr!(sort.noun())),
            Line::Own => tr_f!("its own, in its {}", tr!(sort.noun())),
            Line::Lacks => tr!("does not have it").to_string(),
        };
        match facts::broken_of(row, agent) {
            Some(why) => tr_f!("{words}, but {why}", words = words, why = why),
            None => words,
        }
    }

    /// The line of one agent under a thing: its mark and name, how it has the thing in words, and at the end what can be done there.
    fn customize_agent_line(&self, row: &Thing<'_>, agent: VendorId, line: &Line, group: Group, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let sort = row.kind;
        let card = agent.spec();
        let words = self.customize_line_words(row, agent, line);
        let line_id = format!("customize-line-{}-{}-{}", sort.slug(), crate::probe::slug(&row.name, || "thing".to_string()), card.key);
        // Where the agent manages this kind on its own screen and this row is its own, or Cursio does not read this kind of it at all, a link starts the agent there (`own_screen`): the agent's screen does
        // what Cursio only reads, and is where the kind is when Cursio cannot say.
        let has = row.agents.contains(&agent);
        let manage = manage_word(agent, sort, &row.source, has).map(|word| self.customize_manage(card, word, &line_id, cx));
        // The agent's own flag for the server, where its file has one: the entry that can be switched (the person's file) before one that cannot (the project's).
        let flag = row.entries.iter().filter(|entry| entry.agent == Some(agent)).max_by_key(|entry| (entry.switch.state().is_some(), entry.switch != ServerSwitch::None));
        let flip = flag.filter(|_| sort == Sort::Servers).and_then(|entry| self.customize_server_switch(agent, &row.name, entry.switch, entry.file.as_deref(), &line_id, cx));
        let button = line.can().map(|state| {
            let label = if state == Has::Installed { tr!("Take back") } else { tr!("Give") };
            let id = format!("{line_id}-do");
            let name = row.name.clone();
            let mut button = widgets::button(SharedString::from(id.clone()), label, widgets::Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                // The card of the change stands at the top of the open thing, and the line that asked may be far under it: the thing is shown from its top.
                this.customize.detail_scroll.set_offset(point(px(0.0), px(0.0)));
                if let Ok(who) = Who::try_from(agent) {
                    let kind = if sort == Sort::Servers { store::Kind::Server } else { store::Kind::Skill };
                    this.library_chip(kind, &name, who, &state, cx);
                }
            }));
            // A thing that the agent reads from another agent's folder can still be given a link of its own: the tip says what that is for.
            if matches!(line, Line::ReadsLibrary(_)) {
                button.interactivity().tooltip(widgets::tip_with(tr_f!("Link it into {agent}'s own folder", agent = card.display_name), tr!("It then stays when the other folder changes").to_string(), theme));
            }
            named(button, move || id)
        });
        // The way to what needs a look: the folder of a file that could not be read, or the agent's own file that stands where the thing of the library would.
        let mend = (group == Group::Look).then(|| row.entries.iter().find(|entry| entry.agent == Some(agent)).and_then(|entry| entry.file.clone())).flatten().map(|path| {
            let (label, to) = if facts::broken_of(row, agent).is_some() {
                (tr!("Open folder"), path.parent().map(std::path::Path::to_path_buf).unwrap_or_else(|| path.clone()))
            } else {
                (tr!("Open file"), path)
            };
            self.customize_action_named(format!("{line_id}-open"), label, cx, move |_, _, cx| cx.emit(SettingsEvent::OpenPath(to.clone())))
        });
        let active = matches!(group, Group::Look | Group::Has | Group::Could);
        let words_colour = if group == Group::Look { theme.warn } else if line.has() { theme.text_dim } else { theme.text_faint };
        let name = div()
            .min_w_0()
            .truncate()
            .text_size(px(12.5))
            .font_weight(crate::theme::medium())
            .text_color(if active { theme.text } else { theme.text_faint })
            .child(card.chip_label);
        let words = div().text_size(px(12.0)).line_height(px(17.0)).text_color(words_colour).child(SharedString::from(words));
        // Under a conflict: what the library found at the agent's, in its own words.
        let found = matches!(line, Line::Conflict).then(|| self.customize_conflict_why(row, agent)).flatten().map(|why| {
            let id = format!("{line_id}-found");
            named(div().text_size(px(11.5)).line_height(px(16.0)).text_color(theme.text_faint).child(SharedString::from(why)), move || id)
        });
        let actions = div().flex_none().flex().items_center().gap(px(controls::XS)).children(mend).children(manage).children(button).children(flip);
        named(
            div()
                .w_full()
                .min_h(px(if active { 40.0 } else { 30.0 }))
                .px(px(controls::MD))
                .py(px(if active { 5.0 } else { 3.0 }))
                .flex()
                .items_center()
                .gap(px(controls::MD))
                .child(div().flex_none().child(mark(card, if active { LINE_MARK } else { 16.0 }, theme)))
                .child(div().flex_1().min_w_0().flex().flex_col().child(name).child(words).children(found))
                .child(actions),
            move || line_id,
        )
        .into_any_element()
    }

    /// The open thing: what it is and each agent under it in its group, which scroll, and what only the thing itself does (`Open file`, `Remove`, the doors to other pages), which stands under the
    /// scroll in the pane and so is in reach however many agents there are.
    pub(super) fn customize_detail(&self, row: &Thing<'_>, here: &[VendorId], narrow: bool, change: Option<AnyElement>, cx: &mut Context<Self>) -> (Div, Option<Div>) {
        let theme = self.theme;
        let sort = row.kind;
        let from_library = row.source == Source::Library;
        let cursio = row.source == Source::Cursio;
        let lines = self.customize_lines(row, here);
        let fault = facts::fault_of(&lines, row);
        // The agents of each group, in the order of the groups and, in a group, in the order that the agents stand in.
        let mut groups: Vec<(Group, Vec<(VendorId, &Line)>)> = Vec::new();
        for group in [Group::Look, Group::Has, Group::Could, Group::Without] {
            let of: Vec<(VendorId, &Line)> =
                lines.iter().filter(|(agent, line)| line.group(facts::broken_of(row, *agent).is_some()) == group).map(|(agent, line)| (*agent, line)).collect();
            if !of.is_empty() {
                groups.push((group, of));
            }
        }
        let mut body: Vec<AnyElement> = Vec::new();
        for (group, of) in &groups {
            body.push(self.customize_group_label(*group, of.len()).into_any_element());
            for (agent, line) in of {
                body.push(self.customize_agent_line(row, *agent, line, *group, cx));
            }
        }
        let file = row.entries.iter().find_map(|entry| entry.file.clone());
        let open_file = file.map(|path| self.customize_action("customize-open-file", tr!("Open file"), cx, move |_, _, cx| cx.emit(SettingsEvent::OpenPath(path.clone()))));
        let remove = (from_library && matches!(sort, Sort::Skills | Sort::Servers | Sort::Commands)).then(|| {
            let kind = match sort {
                Sort::Skills => store::Kind::Skill,
                Sort::Servers => store::Kind::Server,
                _ => store::Kind::Prompt,
            };
            self.library_remove_button(kind, &row.name, cx)
        });
        let door: Option<(&'static str, &'static str, Go)> = match (sort, cursio) {
            (Sort::Servers, true) => Some(("customize-open-tools", tr!("Open Tools"), Go::Tools)),
            (Sort::Hooks | Sort::Skills, true) => Some(("customize-set-up", tr!("Set up agents"), Go::Teach)),
            _ => None,
        };
        // The programs of this event that Codex skips until it is told to trust them, each with its command and a Trust.
        let trust = self.customize_trust_card(row, cx);
        let has_foot = open_file.is_some() || remove.is_some() || door.is_some();
        let foot = has_foot.then(|| {
            div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .child(crate::design::divider(&theme, Tone::Card))
                .child(
                    div()
                        .w_full()
                        .px(px(controls::SM))
                        .py(px(controls::SM))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(controls::XS))
                        .children(open_file)
                        .children(remove)
                        .children(door.map(|(id, label, go)| self.customize_action(id, label, cx, move |this, window, cx| this.customize_go(go, window, cx)))),
                )
        });
        let back = narrow.then(|| {
            named(
                div()
                    .id("customize-back")
                    .h(px(controls::CONTROL))
                    .px(px(controls::SM))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(controls::XS))
                    .shaped(Form::Control)
                    .cursor_pointer()
                    .lit_shaped(&theme, Lit::Chip)
                    .child(glyph(assets::CHEVRON_LEFT, controls::ICON_SMALL, theme.text_dim))
                    .child(div().text_size(px(12.5)).font_weight(crate::theme::medium()).text_color(theme.text_dim).child(tr!(sort.title())))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.customize_open_none(cx);
                        cx.notify();
                    })),
                || "customize-back".to_string(),
            )
        });
        let head = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .px(px(controls::MD))
            .pt(px(controls::MD))
            .pb(px(controls::SM))
            .child(div().text_size(px(16.0)).line_height(px(21.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(row.name.clone())))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .children(fault.map(|fault| div().text_color(theme.warn).child(fault_words(fault))))
                    .child(div().text_color(theme.text_faint).child(SharedString::from(self.customize_from(row)))),
            )
            .when(!row.about.is_empty(), |head| head.child(div().text_size(px(12.5)).line_height(px(18.0)).text_color(theme.text_dim).child(SharedString::from(row.about.clone()))))
            .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_faint).child(self.customize_source_words(row)));
        let content = named(
            div()
                .w_full()
                .flex()
                .flex_col()
                .pb(px(controls::XS))
                .children(back.map(|back| div().px(px(controls::SM)).pt(px(controls::SM)).child(back)))
                .children(change.map(|card| div().w_full().px(px(controls::SM)).pt(px(controls::SM)).child(card)))
                .child(head)
                .children(body)
                .children(trust),
            || "customize-detail".to_string(),
        );
        (content, foot)
    }

    /// A quiet button of the open thing that does something with the view, under a name that is made at run time (the buttons of the lines).
    pub(super) fn customize_action_named(
        &self,
        id: String,
        label: &'static str,
        cx: &mut Context<Self>,
        what: impl Fn(&mut SettingsView, &mut Window, &mut Context<SettingsView>) + 'static,
    ) -> AnyElement {
        let name = id.clone();
        named(
            widgets::button(SharedString::from(id), label, widgets::Kind::Quiet, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| what(this, window, cx))),
            move || name,
        )
        .into_any_element()
    }
}
