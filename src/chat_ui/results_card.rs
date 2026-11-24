//! The card that opens over the row of a search, a fetch or a search of the web when the pointer rests on it (b3270; Cursor hangs the lists of its Grep, Glob, Ls, SemSearch, WebFetch and WebSearch rows on the row in the same way):
//! what the call found, as a short list, so that a person need not open the row to see it. It is a tooltip of GPUI's, as the card of a child agent is (`assign_card`): it comes after `REST` of the pointer's rest on the row, goes
//! when the pointer leaves it, and the pointer is never on it. It is for a row that is SHUT: a row that is open shows the places itself. It is made when it comes (`Build`), from the call as the Thread holds it then, so a row that
//! is drawn each frame pays nothing for it, and a call that ended while the pointer was away shows what it found and not the word it had said while it ran.
//!
//! What it says is plain data (`said`), read from what the call printed by the readers that the row itself uses (`chat_tools::hits`, `page`, `web_hits`): a call at work is `Loading`, one that ended lists the first `MOST_ROWS` places
//! and counts the rest (a tooltip has no scroll), one that found nothing says so, and one that failed or was stopped has no card (its row opens to what it printed).

use super::*;
use crate::chat_tools as tools;
use std::rc::Rc;

/// How many places the card lists: the rest are counted in its last line.
pub(super) const MOST_ROWS: usize = 12;
/// How many lines of what the call said besides its places the card holds: as many as the row that is open (`rich::search`).
const MOST_SAID: usize = 3;
/// How wide the card is at most, and the room it keeps from the edges of the window.
const WIDTH: f32 = 360.0;
const MARGIN: f32 = 8.0;

/// What a line of the card stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lead {
    /// A place in a file: the picture of the file's kind.
    File,
    /// A page of the web.
    Link,
}

/// One line of the card: what the place is called and, quietly after it, where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub lead: Lead,
    /// The name of the file, or what the page is called (its host where it has no title).
    pub name: String,
    /// The line of the file that the search found, where it said one.
    pub line: Option<usize>,
    /// The folder of the file, or the address of the page.
    pub place: Option<String>,
}

impl Row {
    /// What the line says first: `lib.rs:12`, or the name of the page.
    pub(super) fn label(&self) -> String {
        match self.line {
            Some(line) => format!("{}:{line}", self.name),
            None => self.name.clone(),
        }
    }
}

/// What the card says of a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Said {
    /// The call is at work: nothing is known of what it will find.
    Loading,
    /// The call ended and found no place: the first lines of what it said itself, none where it said nothing.
    Nothing(Vec<String>),
    /// The first places it found, and how many more there are than are listed.
    Found { rows: Vec<Row>, more: usize },
}

/// Whether a call of this kind in this state can have a card at all: a search, a fetch or a search of the web, at work or done. Which of them has something to say is `said`'s to tell, when the card comes.
pub(super) fn has_card(kind: &str, state: ToolState) -> bool {
    (matches!(kind, "search" | "fetch") || kind == tools::WEB_SEARCH) && matches!(state, ToolState::Running | ToolState::Done)
}

/// The folder of a path without its last separator, none for a file with no folder.
fn folder_of(path: &str) -> Option<String> {
    let (folder, _) = tools::split_path(path);
    let folder = folder.trim_end_matches(crate::os_paths::separators());
    (!folder.is_empty()).then(|| folder.to_string())
}

/// The line of a place that a search found.
fn file_row(hit: &tools::Hit) -> Row {
    let (_, name) = tools::split_path(&hit.path);
    Row { lead: Lead::File, name: name.to_string(), line: hit.line, place: folder_of(&hit.path) }
}

/// The line of a page: what it is called (its host where nothing says), and where it is.
fn page_row(page: &tools::Page, title: Option<&str>) -> Row {
    let name = title.filter(|title| !title.is_empty()).map_or_else(|| page.host.clone(), str::to_string);
    Row { lead: Lead::Link, name, line: None, place: Some(format!("{}{}", page.host, page.path)) }
}

/// The line of a place that a search of the web found: what it is called and where it is.
fn link_row(hit: &tools::WebHit) -> Row {
    let page = tools::page(&hit.url, &[]);
    let place = page.as_ref().map_or_else(|| hit.url.clone(), |page| format!("{}{}", page.host, page.path));
    let name = if hit.title.is_empty() { page.map_or_else(|| hit.url.clone(), |page| page.host) } else { hit.title.clone() };
    Row { lead: Lead::Link, name, line: None, place: Some(place) }
}

/// What the card says of `tool` as it is now, `state` being how the row says it goes. None where the card has nothing to say: a call of another kind, one that failed or was stopped, and a fetch or a search of the web whose
/// print holds no page and no place that can be read (the row opens to what it printed).
pub(super) fn said(tool: &Tool, state: ToolState) -> Option<Said> {
    if !has_card(&tool.kind, state) {
        return None;
    }
    if state == ToolState::Running {
        return Some(Said::Loading);
    }
    let (printed, left) = tools::printed(if tool.whole.is_empty() { rows::lines_of(&tool.details) } else { &tool.whole });
    let (rows, total, spoke) = match tool.kind.as_str() {
        "search" => {
            // The places are the ones the row of the search says (`rich::search_places`): the lines that begin with a file and a line, and the heads of blocks of code, are places there, and every other
            // line is read as `tools::hits` reads it, so a search that printed no such line has the card it always had.
            let (found, others) = super::rich::search_places::places_of(&printed);
            (found.iter().take(MOST_ROWS).map(file_row).collect::<Vec<_>>(), found.len() + left, others.into_iter().take(MOST_SAID).collect::<Vec<_>>())
        }
        "fetch" => {
            let (_, words) = tools::words(tool, state);
            let page = tools::page(&words, &printed).or_else(|| tools::page(&tool.title, &printed))?;
            (vec![page_row(&page, page.title.as_deref())], 1, Vec::new())
        }
        _ => {
            let found = tools::web_hits(&printed);
            if found.is_empty() {
                return None;
            }
            (found.iter().take(MOST_ROWS).map(link_row).collect(), found.len(), Vec::new())
        }
    };
    if rows.is_empty() {
        return Some(Said::Nothing(spoke));
    }
    let more = total.saturating_sub(rows.len());
    Some(Said::Found { rows, more })
}

/// The card of the row `ix` of the Thread, to hang on the header of a row that is shut, when the call can have one. What it says is read when it comes up.
pub(super) fn of(tool: &Tool, ix: usize, state: ToolState, view: &WeakEntity<ChatView>, theme: Theme) -> Option<assign_card::Build> {
    if !has_card(&tool.kind, state) {
        return None;
    }
    let door = view.clone();
    let build: assign_card::Build = Rc::new(move |_: &mut Window, cx: &mut App| -> gpui_kit::AnyView {
        let now = door
            .read_with(cx, |this, cx| {
                this.terminal.read(cx).chat().and_then(|log| match log.items.get(ix) {
                    Some(Item::Tool(tool)) => said(tool, this.tree.state(&log.items, ix)),
                    _ => None,
                })
            })
            .ok()
            .flatten();
        cx.new(|_| Card { said: now, theme }).into()
    });
    Some(build)
}

/// The card itself, as GPUI holds it while it is up.
struct Card {
    said: Option<Said>,
    theme: Theme,
}

/// A line of the card that is a word and no place: what it is waiting for, or what it found.
fn word(words: String, name: String, theme: Theme) -> AnyElement {
    named(div().w_full().min_w_0().min_h(px(rich::TOOL_LINE)).flex().items_center().truncate().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(words)), move || name.clone()).into_any_element()
}

/// One place, as a line of the card: the picture, the name, and where it is in the quiet ink.
fn line(at: usize, row: &Row, theme: Theme) -> AnyElement {
    let icon = match row.lead {
        Lead::File => crate::files_list::icon_of(&row.name, false, false),
        Lead::Link => assets::GLOBE,
    };
    named(
        div()
            .w_full()
            .min_w_0()
            .min_h(px(rich::TOOL_LINE))
            .flex()
            .items_center()
            .gap(px(S2))
            .child(div().flex_none().child(glyph(icon, crate::controls::ICON_SMALL, dim(theme))))
            .child(div().flex_none().max_w_full().truncate().text_size(px(THREAD_META)).text_color(theme.text).child(SharedString::from(row.label())))
            .children(row.place.clone().map(|place| div().flex_1().min_w_0().truncate().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(place)))),
        move || format!("results-card-row-{at}"),
    )
    .into_any_element()
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let wide = WIDTH.min(f32::from(crate::scale::viewport(window).width) - 2.0 * (widgets::TIP_GAP + MARGIN)).max(160.0);
        let inside: Vec<AnyElement> = match &self.said {
            Some(Said::Loading) => vec![word(tr!("Loading\u{2026}").to_string(), "results-card-loading".to_string(), theme)],
            Some(Said::Nothing(spoke)) if spoke.is_empty() => vec![word(rich::results_words(0), "results-card-nothing".to_string(), theme)],
            Some(Said::Nothing(spoke)) => spoke.iter().enumerate().map(|(at, line)| word(line.clone(), format!("results-card-said-{at}"), theme)).collect(),
            Some(Said::Found { rows, more }) => rows
                .iter()
                .enumerate()
                .map(|(at, row)| line(at, row, theme))
                .chain((*more > 0).then(|| word(rich::more_places_words(*more), "results-card-more".to_string(), theme)))
                .collect(),
            // A call that has nothing to say when the card comes (it failed in the meantime) leaves the room empty: GPUI has been asked for a card and the card has no box.
            None => Vec::new(),
        };
        if inside.is_empty() {
            return div().into_any_element();
        }
        // GPUI puts what it is given a point from the pointer and flips it at the window's edge: the gap is part of what it is given, as a control's tip has it.
        div().p(px(widgets::TIP_GAP)).child(named(assign_card::frame(&theme, wide).children(inside), || "results-card".to_string())).into_any_element()
    }
}

#[cfg(test)]
mod places_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn call(kind: &str, title: &str, lines: &[&str]) -> Tool {
        Tool {
            id: "c1".into(),
            title: title.into(),
            kind: kind.into(),
            state: ToolState::Done,
            details: lines.iter().map(|line| Detail::Output((*line).to_string())).collect(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        }
    }

    fn found(said: Option<Said>) -> (Vec<Row>, usize) {
        match said {
            Some(Said::Found { rows, more }) => (rows, more),
            other => panic!("the card lists places: {other:?}"),
        }
    }

    #[test]
    fn a_search_that_ended_lists_the_files_it_found_with_their_lines_and_folders() {
        let tool = call("search", "grep TODO", &["src/chat_ui/rich.rs:1266:fn search", "src/lib.rs:12:// TODO", "README.md"]);
        let (rows, more) = found(said(&tool, ToolState::Done));
        assert_eq!(more, 0);
        assert_eq!(rows.iter().map(Row::label).collect::<Vec<_>>(), ["rich.rs:1266", "lib.rs:12", "README.md"]);
        assert_eq!(rows[0].place.as_deref(), Some("src/chat_ui"), "the folder is said apart from the name");
        assert_eq!(rows[2].place, None, "a file of the top folder has no folder to say");
        assert!(rows.iter().all(|row| row.lead == Lead::File));
    }

    #[test]
    fn a_list_longer_than_the_card_holds_is_cut_and_the_rest_is_counted() {
        let many: Vec<String> = (0..MOST_ROWS + 5).map(|n| format!("src/file{n}.rs:{}", n + 1)).collect();
        let lines: Vec<&str> = many.iter().map(String::as_str).collect();
        let (rows, more) = found(said(&call("search", "rg file", &lines), ToolState::Done));
        assert_eq!((rows.len(), more), (MOST_ROWS, 5));
        // What the agent's print left out (`Detail::Left`) is counted too: the card says how many places there are, not how many lines were kept.
        let mut cut = call("search", "rg file", &["src/a.rs:1", "src/b.rs:2"]);
        cut.details.push(Detail::Left(40));
        let (rows, more) = found(said(&cut, ToolState::Done));
        assert_eq!((rows.len(), more), (2, 40));
    }

    #[test]
    fn a_call_at_work_is_loading_and_one_that_failed_or_was_stopped_has_no_card() {
        let tool = call("search", "grep TODO", &[]);
        assert_eq!(said(&tool, ToolState::Running), Some(Said::Loading));
        assert_eq!(said(&tool, ToolState::Failed), None);
        assert_eq!(said(&tool, ToolState::Stopped), None);
        let page = call("fetch", "https://example.com/docs", &[]);
        assert_eq!(said(&page, ToolState::Running), Some(Said::Loading));
        assert!(has_card("search", ToolState::Running) && !has_card("search", ToolState::Failed));
    }

    #[test]
    fn a_search_that_found_nothing_says_what_it_said_itself() {
        let silent = call("search", "grep nothing", &[]);
        assert_eq!(said(&silent, ToolState::Done), Some(Said::Nothing(Vec::new())));
        let told = call("search", "grep nothing", &["No matches found"]);
        assert_eq!(said(&told, ToolState::Done), Some(Said::Nothing(vec!["No matches found".to_string()])));
        // A listing or a search of meanings prints lines that are no places: the card holds the first three, as the open row does.
        let words = call("search", "semantic: layout", &["the list is measured by its rows", "a row is made once", "the scroller keeps the end", "a fourth line"]);
        assert_eq!(said(&words, ToolState::Done), Some(Said::Nothing(vec!["the list is measured by its rows".to_string(), "a row is made once".to_string(), "the scroller keeps the end".to_string()])));
    }

    #[test]
    fn a_fetch_is_one_line_for_its_page_and_a_search_of_the_web_lists_its_links() {
        let fetch = call("fetch", "https://docs.rs/serde/latest/serde/", &["# Serde", "HTTP/1.1 200 OK"]);
        let (rows, more) = found(said(&fetch, ToolState::Done));
        assert_eq!((rows.len(), more), (1, 0));
        assert_eq!(rows[0].name, "Serde", "the page is called what it says it is");
        assert_eq!(rows[0].place.as_deref(), Some("docs.rs/serde/latest/serde/"));
        assert_eq!(rows[0].lead, Lead::Link);
        let web = call(tools::WEB_SEARCH, "rust gpui", &["- [GPUI](https://www.gpui.rs/)", "- https://zed.dev/blog"]);
        let (rows, _) = found(said(&web, ToolState::Done));
        assert_eq!(rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["GPUI", "zed.dev"], "a place with no title is called by its host");
        assert!(rows.iter().all(|row| row.lead == Lead::Link));
    }

    #[test]
    fn a_fetch_and_a_search_of_the_web_that_printed_no_place_have_no_card_and_other_calls_have_none() {
        assert_eq!(said(&call("fetch", "the docs", &["words only"]), ToolState::Done), None, "no address in the title: no page");
        assert_eq!(said(&call(tools::WEB_SEARCH, "rust gpui", &["The tool says words only"]), ToolState::Done), None);
        for kind in ["read", "edit", "execute", "think", "other"] {
            assert_eq!(said(&call(kind, "x", &["a.rs:1"]), ToolState::Done), None, "{kind}");
            assert!(!has_card(kind, ToolState::Done), "{kind}");
        }
    }
}
