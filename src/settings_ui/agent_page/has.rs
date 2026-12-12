//! The group `What it has` of the fold of the page of one agent (`agent_page`).
//!
//! It is a row for each of the seven kinds that the agent HAS and Cursio reads and that has something in it (`Cell::Has`: Claude Code seven, OpenCode six, Codex five): the kind, at the right how
//! many, under it the names of what there is as the pill of that kind in Customize lists them narrowed to this agent. The kinds that it can have and has none of yet are ONE row, `Nothing yet`,
//! with the kinds named under it (a row for each said `Add one in ~/.codex/skills` five times over, and a list of what the agent does not have is no answer to `what it has`); where each one is
//! added is on its tip. Every such row is a press that opens Customize, narrowed to that agent (`SettingsEvent::OpenCustomizeFor`). A kind that the card says the agent has none of (`Cell::Not`)
//! is not drawn: there is nothing to say of a thing that is not there. A kind that Cursio does not read of it yet (`Cell::Unknown`) is said so, with no count, for a list that is not read must
//! not look like a list that is empty: where the card says why, or where the agent's own screen has the kind, it is a row of its
//! own (the reason, and the link that starts the agent there); the others are named together in one quiet line under the rows. Those take no press: Customize has nothing to open for them.

use super::*;
use crate::agent_page::{Data, Hold};
use crate::vendors::customize::Kind as Thing;
use crate::design::Lit;

/// How many names a line says before it says how many more there are. The line is one line, and its width cuts it where even these do not fit; the whole list is on the tip of the line.
const MOST_NAMES: usize = 6;

/// The names of what an agent has, as the quiet line under the kind says them: the first few, and how many more.
fn names_line(names: &[String]) -> String {
    let shown = names.iter().take(MOST_NAMES).map(String::as_str).collect::<Vec<_>>().join(", ");
    match names.len().checked_sub(MOST_NAMES) {
        Some(more) if more > 0 => tr_f!("{names} and {more} more", names = shown, more = more),
        _ => shown,
    }
}

/// The name of the words under a kind's row, for a script and a test that look for that one line.
fn says_name(kind: Thing) -> &'static str {
    match kind {
        Thing::Skills => "agent-page-has-skills-says",
        Thing::Servers => "agent-page-has-servers-says",
        Thing::Rules => "agent-page-has-rules-says",
        Thing::Commands => "agent-page-has-commands-says",
        Thing::Hooks => "agent-page-has-hooks-says",
        Thing::Subagents => "agent-page-has-subagents-says",
        Thing::Plugins => "agent-page-has-plugins-says",
    }
}

/// The same for the line of a kind that is not read: the words under its title, which are the reason or `Not read yet`.
fn unread_says_name(kind: Thing) -> &'static str {
    match kind {
        Thing::Skills => "agent-page-unread-skills-says",
        Thing::Servers => "agent-page-unread-servers-says",
        Thing::Rules => "agent-page-unread-rules-says",
        Thing::Commands => "agent-page-unread-commands-says",
        Thing::Hooks => "agent-page-unread-hooks-says",
        Thing::Subagents => "agent-page-unread-subagents-says",
        Thing::Plugins => "agent-page-unread-plugins-says",
    }
}

impl SettingsView {
    /// The rows of what it has, in the order of Customize: the kinds that Cursio reads of this agent as the rows they are, the kinds that Cursio does not read of it yet where the card says why or the
    /// agent has its own screen for them, and under them one quiet line that names the rest. Nothing for a kind that the card says the agent has none of.
    pub(super) fn more_has_rows(&self, data: &Data, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut lines: Vec<AnyElement> = Vec::new();
        let mut unread: Vec<&'static str> = Vec::new();
        // The kinds that the agent can have and has none of yet: a row for each said the same thing again and again (`Add one in ...`), so they are one row at the end of the rows that have something.
        let mut nothing: Vec<(Thing, String)> = Vec::new();
        for has in &data.has {
            match &has.hold {
                Hold::Reads { count, names, .. } if *count > 0 => lines.push(self.more_has_row(data.vendor, has.kind, *count, names, cx)),
                Hold::Reads { add_in, .. } => nothing.push((has.kind, Self::agent_page_has_to_do(data.vendor, has.kind, add_in.as_deref()))),
                Hold::HasNone(_) => {}
                Hold::NotRead => match self.more_has_not_read(data.vendor, has.kind, None, cx) {
                    Some(line) => lines.push(line),
                    None => unread.push(tr!(has.kind.title())),
                },
                Hold::NotReadBecause(why) => lines.extend(self.more_has_not_read(data.vendor, has.kind, Some(*why), cx)),
            }
        }
        if !nothing.is_empty() {
            lines.push(self.more_has_nothing_row(data.vendor, &nothing, cx));
        }
        if !unread.is_empty() {
            lines.push(self.more_note("agent-page-unread", tr_f!("Not read yet: {kinds}", kinds = unread.join(", "))));
        }
        lines
    }

    /// A kind that Cursio does not read of this agent yet, as a row of its own, which it is where the card says why (`Customize::unread`: the reason is the words under the title) or where the agent's
    /// own screen has this kind (`own_screen`: the row ends in the link that starts the agent there, `Manage with /plugin`, as the line of the agent in Customize does: the kind is where the agent
    /// keeps it, and the page that cannot count it says where to look). There is no count, and the row takes no press; it is named `agent-page-unread-KIND`. None for a kind that has neither: that is
    /// named in the quiet line with the others.
    fn more_has_not_read(&self, vendor: VendorId, kind: Thing, why: Option<&str>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let name = format!("agent-page-unread-{}", kind.slug());
        let card = vendor.spec();
        let manage = card.own_screen.manages(kind).on_screen().map(|word| self.customize_manage_as(card, word, &name, Kind::Secondary, cx));
        // With the reason in the line under the title there is nothing to add at the right: `Not read yet` beside a reason that says it is the same thing said twice.
        let (words, control) = match (manage, why) {
            (Some(button), why) => (why.map(with_a_capital).unwrap_or_else(|| tr!("Not read yet").to_string()), button),
            (None, Some(why)) => (with_a_capital(why), div().into_any_element()),
            (None, None) => return None,
        };
        let row = Row { detail_name: Some(unread_says_name(kind)), ..self.more_row(tr!(kind.title()), self.more_hint(words), control) };
        Some(self.more_line(name, row))
    }

    /// What a line with nothing in it says to do: the place where one is put, and where the card names none, the door that does have it. A plugin is installed by the agent itself.
    fn agent_page_has_to_do(vendor: VendorId, kind: Thing, add_in: Option<&str>) -> String {
        match (add_in, kind) {
            (Some(place), _) => tr_f!("Add one in {place}", place = place),
            (None, Thing::Plugins) => tr_f!("Install one with {agent}", agent = vendor.spec().display_name),
            (None, _) => tr!("Add one in Customize").to_string(),
        }
    }

    /// One row of what it has: the kind, and at the right how many; under it the names of what there is. A press on it opens Customize on the kind, narrowed to this agent, where the same rows are;
    /// the tip says the whole list where the row cuts it.
    fn more_has_row(&self, vendor: VendorId, kind: Thing, count: usize, names: &[String], cx: &mut Context<Self>) -> AnyElement {
        let name = format!("agent-page-has-{}", kind.slug());
        let value = self.more_value(format!("{name}-value"), count.to_string());
        let control = div().flex().items_center().gap(px(controls::SM)).child(value).child(glyph(assets::CHEVRON_RIGHT, controls::ICON, self.theme.text_dim));
        let open: Flip = Rc::new(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenCustomizeFor(kind, vendor))));
        let row = Row { flip: Some(open), detail_name: Some(says_name(kind)), ..self.more_row(tr!(kind.title()), self.more_hint(names_line(names)), control) };
        // The tip says what the kind is, where it lives and who made it, over the whole list of names.
        let tip = match crate::settings_ui::customize::kind_line(kind) {
            Some(line) => format!("{line}\n{}", names.join(", ")),
            None => names.join(", "),
        };
        self.more_has_door(name, row, Some(tip))
    }

    /// The kinds that the agent can have and has none of yet, as one row: `Nothing yet`, the kinds under it, and the arrow at the right that opens Customize on the first of them (the sheet has the
    /// others beside it). Where each one is added is on the tip, as the rows of the kinds that have something said it under their names before.
    fn more_has_nothing_row(&self, vendor: VendorId, nothing: &[(Thing, String)], cx: &mut Context<Self>) -> AnyElement {
        let first = nothing[0].0;
        let kinds = nothing.iter().map(|(kind, _)| tr!(kind.title())).collect::<Vec<_>>().join(", ");
        let tip = nothing.iter().map(|(kind, to_do)| format!("{}: {to_do}", tr!(kind.title()))).collect::<Vec<_>>().join("\n");
        let control = glyph(assets::CHEVRON_RIGHT, controls::ICON, self.theme.text_dim);
        let open: Flip = Rc::new(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenCustomizeFor(first, vendor))));
        let row = Row { flip: Some(open), detail_name: Some("agent-page-has-nothing-says"), ..self.more_row(tr!("Nothing yet"), self.more_hint(kinds), control) };
        self.more_has_door("agent-page-has-nothing".to_string(), row, Some(tip))
    }

    /// A row of what it has that is a press to Customize: the whole row is the press, and it is lit as one thing (`Lit::Row`), its arrow or count at the end under the fill too.
    fn more_has_door(&self, name: String, row: Row, tip: Option<String>) -> AnyElement {
        let theme = self.theme;
        let id = SharedString::from(name.clone());
        let room = Lit::Row.room();
        div()
            .w_full()
            .flex_none()
            .px(px(room))
            .child(named(
                div()
                    .id(id)
                    .w_full()
                    .lit(&theme, Lit::Row)
                    .when_some(tip, |line, tip| line.tooltip(widgets::tip_of(tip, Some(tr!("Opens in Customize")), theme)))
                    .child(self.row_line(Row { room, ..row }, false)),
                move || name,
            ))
            .into_any_element()
    }

    /// The lines of both frames for a script and a test: for each kind that Cursio reads its count, and its names or what it says to do (`has KIND`); for a kind that the card says the agent has
    /// none of, the kind and the card's reason (`none: KIND`); for a kind that is not read yet, the kind (`not read: KIND`); and the sessions: how many, how long ago the newest was written
    /// to, and where they are kept. The three begin differently, so that a test that counts the lines of what it has counts what it reads.
    pub(super) fn agent_page_has_describe(&self, data: &Data) -> String {
        let mut out = String::new();
        for has in &data.has {
            match &has.hold {
                Hold::Reads { count, names, add_in } => {
                    let says = if *count > 0 { names_line(names) } else { Self::agent_page_has_to_do(data.vendor, has.kind, add_in.as_deref()) };
                    let value = if *count > 0 { count.to_string() } else { "-".to_string() };
                    out.push_str(&format!("    has {}: {value} | {says}\n", has.kind.slug()));
                }
                Hold::HasNone(why) => out.push_str(&format!("    none: {} | {}\n", has.kind.slug(), with_a_capital(why))),
                Hold::NotRead => out.push_str(&format!("    not read: {}\n", has.kind.slug())),
                Hold::NotReadBecause(why) => out.push_str(&format!("    not read: {} | {}\n", has.kind.slug(), with_a_capital(why))),
            }
        }
        match &data.earlier.lives_in {
            Some(place) => out.push_str(&format!("    sessions: {} (newest {:?} s ago) | {place}\n", data.earlier.count, data.earlier.newest)),
            None => out.push_str("    sessions: none kept in files\n"),
        }
        out
    }
}
