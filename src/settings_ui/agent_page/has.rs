//! The frames `What it has` and `Sessions` of the page of one agent (`agent_page`).
//!
//! `What it has` is a line for each of the seven kinds, as the agent's card stands for it. A kind that the agent HAS (`Cell::Has`: Claude Code seven, OpenCode six, Codex five) says the names of
//! what there is and how many, as the pill of that kind in Customize lists them narrowed to this agent; a line with nothing in it says what to DO, never `None` (`Add one in ~/.codex/skills`),
//! and every such line is a press that opens Customize on that kind, narrowed to that agent (`SettingsEvent::OpenCustomizeFor`). A kind that the card says the agent has none of (`Cell::Not`) says
//! `None` and the card's reason, and a kind that Cursio does not read of it yet (`Cell::Unknown`) says so, with no count: a list that is not read must not look like a list that is empty, and a kind
//! that is left out must not look like one that was forgotten (the first screen says the same of skills, `welcome::plan::Less`). Those two take no press: Customize has nothing to open for them.
//!
//! `Sessions` says how many sessions the project has with the agent, how long ago the newest was written to and where the agent keeps them. It only reads (`agent_page::Data`,
//! from the same files as the Sessions panel): nothing on the page takes a session away.

use super::*;
use crate::agent_page::{Data, Hold, MOST_SESSIONS};
use crate::vendors::customize::Kind as Thing;
use crate::design::{Form, Shaped};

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

impl SettingsView {
    /// The frame of what it has: a line for each of the seven kinds, in the order of Customize: the kinds that Cursio reads of this agent as the rows they are, the kinds that its card says it
    /// has none of as `None` with the reason, and the kinds that Cursio does not read of it yet as that. None only where there are no kinds at all, so that no empty card is drawn.
    pub(super) fn frame_has(&self, data: &Data, cx: &mut Context<Self>) -> Option<Item> {
        let lines: Vec<AnyElement> = data
            .has
            .iter()
            .map(|has| match &has.hold {
                Hold::Reads { count, names, add_in } => self.agent_page_has_row(data.vendor, has.kind, *count, names, add_in.as_deref(), cx),
                Hold::HasNone(why) => self.agent_page_has_none(has.kind, why),
                Hold::NotRead => self.agent_page_has_not_read(data.vendor, has.kind, None, cx),
                Hold::NotReadBecause(why) => self.agent_page_has_not_read(data.vendor, has.kind, Some(*why), cx),
            })
            .collect();
        (!lines.is_empty()).then(|| self.agent_page_frame_bare(tr!(FRAME_HAS.0), FRAME_HAS.1, "has", lines))
    }

    /// A kind that the card says the agent has none of: the word `None` at the right and the card's own reason under it, with a capital as the other lines of the page that say a card's reason
    /// (`Left alone`). It takes no press: there is nothing in Customize to open for a kind that is not there. It is named `agent-page-none-KIND`, so that no script that presses
    /// `agent-page-has-KIND` finds a line that does not press.
    fn agent_page_has_none(&self, kind: Thing, why: &str) -> AnyElement {
        let name = format!("agent-page-none-{}", kind.slug());
        self.agent_page_line(name, kind.title(), Some(tr!("None").to_string()), Some((with_a_capital(why), self.theme.text_dim)))
    }

    /// A kind that Cursio does not read of this agent yet: the words say so and there is no count, for a list that is not read and a list that is empty must not look the same. Where the card says
    /// why (`Customize::unread`), the reason stands under it as under `None`. The line itself takes no press; it is named `agent-page-unread-KIND`. Where the agent's own screen has this kind
    /// (`own_screen`), the line ends in the link that starts the agent there (`Manage with /plugin`), as the line of the agent in Customize does: the kind is where the agent keeps it, and the page
    /// that cannot count it says where to look. Beside the link the words have only the line under the title, as the line of the agent's own rules (`Allowed`) has them, so that two lines of one
    /// page that end in a button are drawn alike and the column of values at the right is not broken by a button.
    fn agent_page_has_not_read(&self, vendor: VendorId, kind: Thing, why: Option<&str>, cx: &mut Context<Self>) -> AnyElement {
        let name = format!("agent-page-unread-{}", kind.slug());
        let card = vendor.spec();
        let manage = card.own_screen.manages(kind).on_screen().map(|word| self.customize_manage(card, word, &name, cx));
        let not_read = tr!("Not read yet").to_string();
        let (value, says) = match (manage.is_some(), why) {
            (false, why) => (Some(not_read), why.map(with_a_capital)),
            (true, Some(why)) => (None, Some(with_a_capital(why))),
            (true, None) => (None, Some(not_read)),
        };
        let line = self
            .agent_page_line_div(&name, kind.title(), value, says.map(|words| (words, self.theme.text_dim)))
            .children(manage.map(|button| div().flex_none().child(button)));
        named(line, move || name).into_any_element()
    }

    /// What a line with nothing in it says to do: the place where one is put, and where the card names none, the door that does have it. A plugin is installed by the agent itself.
    fn agent_page_has_to_do(vendor: VendorId, kind: Thing, add_in: Option<&str>) -> String {
        match (add_in, kind) {
            (Some(place), _) => tr_f!("Add one in {place}", place = place),
            (None, Thing::Plugins) => tr_f!("Install one with {agent}", agent = vendor.spec().display_name),
            (None, _) => tr!("Add one in Customize").to_string(),
        }
    }

    /// One line of what it has: the kind, and at the right how many; under it the names of what there is, or where there is none what to do. A press on it opens Customize on the kind,
    /// narrowed to this agent, where the same rows are; the tip says the whole list where the line cuts it.
    fn agent_page_has_row(&self, vendor: VendorId, kind: Thing, count: usize, names: &[String], add_in: Option<&str>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let name = format!("agent-page-has-{}", kind.slug());
        let (value, says, tip) = if count > 0 {
            (Some(count.to_string()), names_line(names), Some(names.join(", ")))
        } else {
            (None, Self::agent_page_has_to_do(vendor, kind, add_in), None)
        };
        let row = self
            .agent_page_line_div(&name, kind.title(), value, Some((says, theme.text_dim)))
            .id(SharedString::from(name.clone()))
            .shaped(Form::Control)
            .cursor_pointer()
            .hover_tone(&theme, Tone::Card)
            .pressed_tone(&theme, Tone::Card)
            .when_some(tip, |row, tip| row.tooltip(widgets::tip_of(tip, Some(tr!("Opens in Customize")), theme)))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenCustomizeFor(kind, vendor))));
        named(row, move || name).into_any_element()
    }

    /// The frame of the sessions: how many the project has with this agent, how long ago the newest was written to, and where the agent keeps them. None for an agent whose sessions
    /// Cursio can only ask it for: it keeps none in files that are read, and a count here would be a guess.
    pub(super) fn frame_sessions(&self, data: &Data) -> Option<Item> {
        let earlier = &data.earlier;
        let place = earlier.lives_in.as_deref()?;
        let theme = self.theme;
        let value = (earlier.count > 0).then(|| if earlier.count >= MOST_SESSIONS { format!("{MOST_SESSIONS}+") } else { earlier.count.to_string() });
        let says = match earlier.newest {
            Some(secs) if earlier.count > 0 => (tr_f!("The newest was {when}", when = crate::elapsed::ago(secs)), theme.text_dim),
            _ => (tr!("None yet").to_string(), theme.text_faint),
        };
        let lines = vec![
            self.agent_page_line("agent-page-sessions".to_string(), tr!("In this project"), value, Some(says)),
            self.agent_page_line("agent-page-sessions-in".to_string(), tr!("Kept in"), None, Some((place.to_string(), theme.text_dim))),
        ];
        Some(self.agent_page_frame_bare(tr!(FRAME_SESSIONS.0), FRAME_SESSIONS.1, "sessions", lines))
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
