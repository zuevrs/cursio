//! The frames `What it has` and `Sessions` of the page of one agent (`agent_page`).
//!
//! `What it has` is a line for each kind that the agent HAS (`Cell::Has` of its card: Claude Code seven, OpenCode six, Codex five): the name of the kind, the names of what there is and
//! how many, as the pill of that kind in Customize lists them narrowed to this agent. A kind that the agent has none of, or that Cursio does not read of it yet, is not drawn: a
//! list that is not read must not look like a list that is empty. A line with nothing in it says what to DO, never `None` (`Add one in ~/.codex/skills`). Every line is a press that opens
//! Customize on that kind, narrowed to that agent (`SettingsEvent::OpenCustomizeFor`).
//!
//! `Sessions` says how many sessions the project has with the agent, how long ago the newest was written to and where the agent keeps them. It only reads (`agent_page::Data`,
//! from the same files as the Sessions panel): nothing on the page takes a session away.

use super::*;
use crate::agent_page::{Data, Hold, MOST_SESSIONS};
use crate::vendors::customize::Kind as Thing;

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
    /// The frame of what it has: a line for each kind that Cursio reads of this agent. None where the agent has no kind that Cursio reads, so that no empty card is drawn.
    pub(super) fn frame_has(&self, data: &Data, cx: &mut Context<Self>) -> Option<Item> {
        let lines: Vec<AnyElement> = data
            .has
            .iter()
            .filter_map(|has| match &has.hold {
                Hold::Reads { count, names, add_in } => Some(self.agent_page_has_row(data.vendor, has.kind, *count, names, add_in.as_deref(), cx)),
                Hold::HasNone(_) | Hold::NotRead => None,
            })
            .collect();
        (!lines.is_empty()).then(|| self.agent_page_frame(tr!("What it has"), "has skills servers rules commands hooks subagents plugins add", "has", lines))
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
            .rounded(px(controls::RADIUS_CARD))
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
        Some(self.agent_page_frame(tr!("Sessions"), "sessions earlier history project resume", "sessions", lines))
    }

    /// The lines of both frames for a script and a test: for each kind that is drawn its count, and its names or what it says to do; and the sessions: how many, how long ago the newest
    /// was written to, and where they are kept.
    pub(super) fn agent_page_has_describe(&self, data: &Data) -> String {
        let mut out = String::new();
        for has in &data.has {
            if let Hold::Reads { count, names, add_in } = &has.hold {
                let says = if *count > 0 { names_line(names) } else { Self::agent_page_has_to_do(data.vendor, has.kind, add_in.as_deref()) };
                let value = if *count > 0 { count.to_string() } else { "-".to_string() };
                out.push_str(&format!("    has {}: {value} | {says}\n", has.kind.slug()));
            }
        }
        match &data.earlier.lives_in {
            Some(place) => out.push_str(&format!("    sessions: {} (newest {:?} s ago) | {place}\n", data.earlier.count, data.earlier.newest)),
            None => out.push_str("    sessions: none kept in files\n"),
        }
        out
    }
}
