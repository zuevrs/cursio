//! The row of agents under the field of an EMPTY Thread (`design28_new_tab_choice`, the owner's words of 2026-11-10: a window that opens and every new tab
//! after it went to the same Thread, and he wanted a choice at the door). One quiet row: a tile for each agent that is here, then `Terminal`; the agent the
//! Thread has is lit, and a press on another tile makes THIS empty Thread that agent in the same pane, as the row `Agent` of the model's menu does (the same
//! list, the same `ChatEvent::PickAgent`; holding ⌥ opens a tab as it always did). The first message goes to the lit tile, so a person who only types has
//! the agent that a new Thread takes (`workspace::agent_switch::agent_for_new_thread`), and a person who wants another reaches it with ONE press, in the
//! first screen.
//!
//! It is what the window's list of agents says, as data (`AgentList`, from `Workspace::start_list_for`: the order of the row is the one the catalogue gives, the
//! default first where it can be started, then the agents that are ready, and it does not follow the choice, so that a tile never moves under the pointer when it
//! is pressed), and it hangs with the starters under the field, so that the
//! block in the middle of the pane keeps its place and the corner creature keeps its 24 points clear of the row (`mascot::paint`). An agent that lacks a
//! sign-in is dim and says why in its tip; an agent that is not here is not shown (`Add an agent…` of the list is its way). In a pane under `NAMES_FROM`
//! points the tiles are marks only and the lit one keeps its name; under `ROW_FROM` the row is not drawn.

use super::agent_list::{self, AgentList, AgentRow};
use super::narrow::AROUND;
use super::*;

/// What a script knows the row by, and the beginning of the name of each tile (`chat-start-tile-codex`, `chat-start-tile-terminal`).
pub(crate) const START_ROW: &str = "chat-start-row";
pub(crate) const TILE_PREFIX: &str = "chat-start-tile-";

/// The narrowest pane in which a tile has its name beside its mark. Under it the tiles are marks only, and the lit one keeps its name, so that the row says which
/// agent the Thread has.
pub(super) const NAMES_FROM: f32 = 560.0;
/// The narrowest pane that has the row at all: under it the starters and the row over the field have the room, and the agent is chosen in the row over the field.
pub(super) const ROW_FROM: f32 = 300.0;

/// The mark of a tile, the one of the door in the row over the field.
const MARK: f32 = 16.0;
/// How far the mark stands from the edge of the tile, and how far the name stands from the mark: the numbers of the door in the row over the field, so that
/// the tiles read as the parts of that row.
const SIDE: f32 = S2;
const GAP: f32 = S1 + 2.0;
/// How dim a tile that lacks a sign-in is drawn (its tip says why): the mark and the name together.
const DIM: f32 = 0.6;

/// How the row is drawn in a pane of some width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    /// Each tile has its name beside its mark.
    Named,
    /// Marks only; the lit tile keeps its name.
    Marks,
    /// No row: the pane has no room for it.
    Gone,
}

/// The shape of the row in a pane `pane` points wide, as the last frame measured it. A pane no frame has measured yet has the whole row, as a Thread that is not
/// measured yet is `Wide` (`narrow::narrow_class`): it narrows from the second frame and a wide Thread never shows itself narrow for one.
pub(super) fn shape_of(pane: Option<f32>) -> Shape {
    match pane {
        Some(width) if width < ROW_FROM => Shape::Gone,
        Some(width) if width < NAMES_FROM => Shape::Marks,
        _ => Shape::Named,
    }
}

/// One tile of the row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tile {
    /// What a press is told (`ChatEvent::PickAgent`): the id of the agent in the catalogue, `agent_list::TERMINAL` for the shell. The probe name ends in it.
    pub id: String,
    pub name: String,
    /// The Thread has this agent now: the first message goes to it.
    pub lit: bool,
    /// The agent is here but waits for something that the person does (a sign-in) or its last check failed: the tile is dim, and its tip says why.
    pub dim: bool,
    /// What the tip says, one row for each, and where the tile has a key of its own the key at the right of the last one.
    pub says: Vec<String>,
    /// What is known of the agent besides: the default, how much of its plan is left, why its check failed (`AgentRow::note`). Empty where nothing is.
    pub note: String,
    /// The key that does the same as the tile (`Terminal` only: New Terminal's), as a hint.
    pub keys: Option<&'static str>,
    /// The shell's tile, which has the mark of a shell and no agent behind it.
    pub shell: bool,
}

/// What a quiet word of a row of the list of agents means, said as the first row of the tile's tip: the one thing that the person could do about the dim tile.
fn reason_of(word: &str) -> Option<&'static str> {
    match word {
        "Sign in" => Some("Needs a sign-in before it can answer"),
        "Failed" => Some("The last check of it failed"),
        "Not installed" => Some("It is not installed any more"),
        _ => None,
    }
}

/// A sentence that begins with a capital: `TERMINAL_NOTE` is the second line of a row of the list, in lower case.
fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

impl Tile {
    fn of_agent(row: &AgentRow) -> Tile {
        let says = reason_of(&row.word).map(str::to_string).into_iter().chain(row.tip_lines()).collect();
        Tile { id: row.id.clone(), name: row.name.clone(), lit: row.in_use, dim: !row.word.is_empty(), says, note: row.note.clone(), keys: None, shell: false }
    }

    fn of_shell() -> Tile {
        Tile {
            id: agent_list::TERMINAL.to_string(),
            name: "Terminal".to_string(),
            lit: false,
            dim: false,
            says: vec![sentence(agent_list::TERMINAL_NOTE)],
            note: String::new(),
            keys: agent_list::terminal_keys(),
            shell: true,
        }
    }

    /// The rows of the tile's tip: the name leads them where the tile has no room for it (`shows_name` is false), then what is known of the agent. Empty where
    /// a tile that shows its name has nothing to say.
    pub(super) fn tip_rows(&self, shows_name: bool) -> Vec<(String, Option<String>)> {
        let lines: Vec<String> = (!shows_name).then(|| self.name.clone()).into_iter().chain(self.says.iter().cloned()).collect();
        let last = lines.len().saturating_sub(1);
        lines.into_iter().enumerate().map(|(at, line)| (line, if at == last { self.keys.map(str::to_string) } else { None })).collect()
    }
}

/// The tiles of the row for `list`: the agents that are here, in the order the list has them, then `Terminal` where the Thread can become a shell. None where no
/// agent is here: with nothing to choose from the row is not drawn, and the row over the field and the list say what there is to do.
pub(super) fn tiles(list: &AgentList) -> Vec<Tile> {
    // An agent in use that no card of the catalogue is stands first in the list with no id (a program of the person's own): there is nothing to switch back to.
    let agents: Vec<Tile> = list.rows.iter().filter(|row| !row.id.is_empty()).map(Tile::of_agent).collect();
    if agents.is_empty() {
        return Vec::new();
    }
    agents.into_iter().chain(list.terminal.then(Tile::of_shell)).collect()
}

impl ChatView {
    /// The row under the field of an empty Thread, none where it is not drawn: no source, a list with no agent in it, or a pane that is too narrow
    /// (`shape_of`). Its probe names are `chat-start-row` and `chat-start-tile-ID`.
    pub(super) fn start_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let shape = shape_of(self.thread_width().map(|width| width + AROUND));
        if shape == Shape::Gone {
            return None;
        }
        let tiles = tiles(&self.start_tiles(cx)?);
        if tiles.is_empty() {
            return None;
        }
        let menu_open = self.pane_menu_open(cx);
        let tiles: Vec<AnyElement> = tiles.iter().enumerate().map(|(ix, tile)| self.tile_element(ix, tile, shape, menu_open, cx)).collect();
        Some(
            named(
                div().w_full().flex().flex_wrap().items_center().gap(px(S1)).children(tiles),
                || START_ROW.to_string(),
            )
            .into_any_element(),
        )
    }

    /// What a script reads of the row (the line `start row:` of the Thread's report): how it is cut for the pane (`names`, `marks` or `gone`) and then the tiles in
    /// order, each by the end of its probe name, the lit one and a dim one said. None where no row is offered: no source, no agent, a Thread that has said something.
    pub fn start_describe(&self, cx: &App) -> Option<String> {
        let tiles = tiles(&self.start_tiles(cx)?);
        if tiles.is_empty() {
            return None;
        }
        let shape = match shape_of(self.thread_width().map(|width| width + AROUND)) {
            Shape::Named => "names",
            Shape::Marks => "marks",
            Shape::Gone => "gone",
        };
        let words: Vec<String> = tiles.iter().map(|tile| format!("{}{}{}", tile.id, if tile.lit { " lit" } else { "" }, if tile.dim { " dim" } else { "" })).collect();
        Some(format!("{shape} | {}", words.join(" | ")))
    }

    /// One tile: its mark and, in a pane with room or for the lit one, its name. The lit one has the fill of a chosen choice; the others have none at rest and the
    /// pointer's wash. A press asks the window for the choice of the row `Agent` (`ChatEvent::PickAgent`, ⌥ for a new tab); the lit one is the choice that is
    /// made already, so a press on it does nothing and its pointer says so. Each is a stop of the Tab key, as the door in the row over the field is.
    fn tile_element(&self, ix: usize, tile: &Tile, shape: Shape, menu_open: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let probe = format!("{TILE_PREFIX}{}", tile.id);
        let shows_name = shape == Shape::Named || tile.lit;
        let ink = if tile.lit { theme.text } else { dim(theme) };
        let mark = if tile.shell {
            let shell = crate::mark::head_tile(None, None);
            widgets::disc(MARK, shell.tint, shell.face, None, theme)
        } else {
            widgets::disc(MARK, crate::mark::auto_rgb(&tile.name), agent_list::face_of(&tile.name), None, theme)
        };
        let (me, id, handle) = (cx.entity().downgrade(), tile.id.clone(), self.stop_handle(&probe, cx));
        let (lit_fill, wash, press) = (design::selected(&theme, Tone::Panel), design::wash(&theme), design::press(&theme));
        let rows: Vec<widgets::TipRow> = tile.tip_rows(shows_name).into_iter().map(|(line, key)| (SharedString::from(line), key.map(SharedString::from))).collect();
        let note = (!tile.note.is_empty()).then(|| SharedString::from(tile.note.clone()));
        let element = div()
            .id(("chat-start-tile", ix))
            .h(px(crate::controls::HIT))
            .flex_none()
            // A name that is longer than the line is cut with an ellipsis, as the door's is: a tile is never wider than the pane.
            .max_w_full()
            .px(px(SIDE))
            .flex()
            .items_center()
            .gap(px(GAP))
            .rounded(px(design::R_CONTROL))
            .text_size(px(ROW))
            .text_color(ink)
            .when(tile.dim, |this| this.opacity(DIM))
            .when(tile.lit, |this| this.bg(lit_fill).cursor_default())
            .when(!tile.lit, |this| this.cursor_pointer().hover(move |style| style.bg(wash)).active(move |style| style.bg(press)))
            .child(mark)
            .when(shows_name, |this| this.child(div().min_w_0().truncate().child(SharedString::from(tile.name.clone()))))
            // The lit tile is the choice that is made: a press, or Return on it with the keyboard on it, is no choice of anything.
            .when(!tile.lit, |this| {
                this.on_click(move |event, _, cx| {
                    me.update(cx, |_, cx| cx.emit(ChatEvent::PickAgent { id: id.clone(), alt: event.modifiers().alt })).ok();
                })
            });
        // A tip that was on its way when a menu of the pane opened is not taken back by GPUI, so the tip is not on the tile in the frames while one is open.
        let element = crate::controls::key_stop(element, &handle, probe.clone(), &theme)
            .when(!menu_open && !rows.is_empty(), |this| this.tooltip(widgets::tip_rows_of(rows, note, theme)));
        named(element, move || probe.clone()).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, name: &str, word: &str, in_use: bool) -> AgentRow {
        AgentRow { id: id.into(), name: name.into(), word: word.into(), command: format!("{id} --acp"), note: String::new(), lacks: String::new(), in_use, open: 0 }
    }

    fn list(rows: Vec<AgentRow>, terminal: bool) -> AgentList {
        let current = rows.iter().find(|row| row.in_use).map(|row| row.name.clone()).unwrap_or_default();
        AgentList { rows, current, terminal, ..AgentList::default() }
    }

    #[test]
    fn the_row_has_a_shape_for_each_width_of_the_pane() {
        // 1024, 560 and 410 are the widths of the pictures; 559.9 and 299.9 are the last points of the narrower shape.
        for (pane, shape) in [
            (None, Shape::Named),
            (Some(1024.0), Shape::Named),
            (Some(560.0), Shape::Named),
            (Some(559.9), Shape::Marks),
            (Some(410.0), Shape::Marks),
            (Some(300.0), Shape::Marks),
            (Some(299.9), Shape::Gone),
            (Some(140.0), Shape::Gone),
        ] {
            assert_eq!(shape_of(pane), shape, "a pane of {pane:?} points");
        }
    }

    #[test]
    fn the_tiles_are_the_agents_that_are_here_and_then_the_terminal() {
        let list = list(vec![row("claude-code", "Claude Code", "", false), row("codex", "Codex", "", true), row("opencode", "OpenCode", "Sign in", false)], true);
        let tiles = tiles(&list);
        let words: Vec<(&str, bool, bool, bool)> = tiles.iter().map(|tile| (tile.id.as_str(), tile.lit, tile.dim, tile.shell)).collect();
        assert_eq!(
            words,
            [("claude-code", false, false, false), ("codex", true, false, false), ("opencode", false, true, false), ("terminal", false, false, true)],
            "the lit one is the Thread's agent, the one that waits for a sign-in is dim and never left out, and the shell is the last"
        );
    }

    #[test]
    fn a_list_with_no_agent_in_it_has_no_row_and_one_that_cannot_be_a_shell_has_no_terminal() {
        assert!(tiles(&list(Vec::new(), true)).is_empty(), "the Terminal alone is no choice: the row over the field and the list say what there is to do");
        let tiles = tiles(&list(vec![row("codex", "Codex", "", true)], false));
        assert_eq!(tiles.len(), 1, "a Thread that has said something is no screen to choose in, and its list has no Terminal");
        assert!(tiles.iter().all(|tile| !tile.shell));
    }

    #[test]
    fn an_agent_that_is_in_use_and_in_no_card_of_the_catalogue_is_not_a_tile() {
        // The list puts such an agent first with no id, because it is a program of the person's own: there is nothing to switch back to by an id.
        let mut own = row("", "my-agent", "", true);
        own.command.clear();
        let tiles = tiles(&list(vec![own, row("codex", "Codex", "", false)], true));
        assert_eq!(tiles.iter().map(|tile| tile.id.as_str()).collect::<Vec<_>>(), ["codex", "terminal"]);
        assert!(tiles.iter().all(|tile| !tile.lit), "no tile is lit then: the Thread's agent is not one of them");
    }

    #[test]
    fn the_tip_of_a_tile_says_why_it_is_dim_and_leads_with_the_name_only_where_the_tile_has_none() {
        let mut dim = row("opencode", "OpenCode", "Sign in", false);
        dim.note = "The default".into();
        let tile = Tile::of_agent(&dim);
        let named: Vec<String> = tile.tip_rows(true).into_iter().map(|(line, _)| line).collect();
        assert_eq!(named, ["Needs a sign-in before it can answer", "opencode --acp"], "the reason leads, then the command that starts it");
        let marks: Vec<String> = tile.tip_rows(false).into_iter().map(|(line, _)| line).collect();
        assert_eq!(marks, ["OpenCode", "Needs a sign-in before it can answer", "opencode --acp"], "a tile of a mark alone is named by its tip");
        assert_eq!(tile.note, "The default");
        assert!(!Tile::of_agent(&row("codex", "Codex", "", false)).dim);
    }

    #[test]
    fn a_tile_that_says_nothing_has_no_tip() {
        let mut quiet = row("codex", "Codex", "", false);
        quiet.command.clear();
        assert!(Tile::of_agent(&quiet).tip_rows(true).is_empty(), "a tile that has its name and nothing known of the agent has no tip");
        assert_eq!(Tile::of_agent(&quiet).tip_rows(false).len(), 1, "a mark alone still says its name");
    }

    #[test]
    fn the_terminal_tile_says_what_it_is_and_its_own_key_is_at_the_right_of_the_last_row() {
        let shell = Tile::of_shell();
        assert_eq!((shell.id.as_str(), shell.name.as_str(), shell.lit, shell.dim), ("terminal", "Terminal", false, false));
        let rows = shell.tip_rows(true);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, "A plain shell, no agent");
        assert_eq!(rows[0].1.as_deref(), agent_list::terminal_keys(), "the key that does the same, as a hint");
        let rows = shell.tip_rows(false);
        assert_eq!((rows[0].0.as_str(), rows[0].1.as_deref()), ("Terminal", None));
        assert_eq!(rows[1].1.as_deref(), agent_list::terminal_keys());
    }

    #[test]
    fn what_a_sentence_begins_with_is_a_capital() {
        assert_eq!(sentence("a plain shell, no agent"), "A plain shell, no agent");
        assert_eq!(sentence(""), "");
        assert_eq!(sentence("\u{e9}cole"), "\u{c9}cole");
    }
}
