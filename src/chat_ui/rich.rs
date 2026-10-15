//! The rows of the tools, set by what they are: a command is its words and how it ended, a read is a file and the lines of it, a change
//! is the file and the diff, a search is its places, a fetch is a page, a tool of a server is its server and its tool, and a call that
//! starts a child agent is a row that holds the calls of the child. What is not one of them is set as `tool_row` has always set it.
//! The words, the paths, the places and the tree are `chat_tools`; here they become rows.

use super::*;
use crate::chat_tools as tools;

/// How many lines of what a command printed its card shows, from the end, before the way to all of them.
const TAIL: usize = 8;
/// How many lines of a file a read shows, from its first, before the way to all of them.
const HEAD: usize = 12;
/// How many lines a card ever sets: what the agent printed is bounded where it is told (`acp::transcript`), and this is what is set of
/// it, if more was handed over.
const MOST_CARD: usize = 2000;
/// How many places of a search show as chips before the way to the rest, and how many are set when all are shown.
const PLACES: usize = 12;
const MOST_PLACES: usize = 400;
/// How many calls of a child agent are set inside its row, and how many levels of children are set inside each other.
const MOST_STEPS: usize = 40;

/// What a row is of: the call, and where it is among the items; `root` is the row of the list that is measured again when something in
/// it opens (the call itself, or the call that starts the child that it is a step of).
struct Look<'a> {
    tool: &'a Tool,
    ix: usize,
    root: usize,
    state: ToolState,
    theme: Theme,
    mono: &'a SharedString,
    view: &'a WeakEntity<ChatView>,
}

/// What a header says, besides the picture, the time and the chevron.
struct Parts {
    verb: String,
    object: AnyElement,
    chips: Vec<AnyElement>,
    /// Whether it opens, and whether it is usually open.
    usual: Option<bool>,
    /// A line under the header while it is shut.
    preview: Option<AnyElement>,
    /// A line under the header, shut or open: what a narrow pane would take the room of the title for.
    line: Option<AnyElement>,
}

/// A row for a tool of a kind that has a look of its own, or none (see `Item::Tool` in `row`). `at` is its place among the items, the row
/// of the list that holds it, and how deep in the calls of child agents it is (0 for a row of the list).
pub(super) fn row(tool: &Tool, (ix, root, depth): (usize, usize, usize), theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> Option<AnyElement> {
    let server = tools::server_of(&tool.title).is_some() || (tool.args.is_some() && tool.kind == "other");
    let known = matches!(tool.kind.as_str(), "execute" | "read" | "edit" | "write" | "delete" | "move" | "search" | "fetch" | tools::SUBAGENT) || server;
    if !known {
        return None;
    }
    let state = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().map_or(tool.state, |log| this.tree.state(&log.items, ix))).unwrap_or(tool.state);
    let look = Look { tool, ix, root, state, theme, mono, view };
    Some(match tool.kind.as_str() {
        tools::SUBAGENT => subagent(&look, depth, cx),
        "execute" => command(&look, cx),
        "read" => read(&look, cx),
        "edit" | "write" | "delete" | "move" => change(&look, cx),
        "search" => search(&look, cx),
        "fetch" => fetch(&look, cx),
        _ => by_server(&look, cx),
    })
}

// ---- the pieces ---------------------------------------------------------------------------------------------------------------

/// The picture of the row: the wheel while it is at work, the picture of its kind when it is done, a cross when it failed, a square
/// when it was stopped.
fn mark(look: &Look) -> AnyElement {
    let (theme, dim) = (look.theme, dim(look.theme));
    match look.state {
        ToolState::Running => widgets::spinner(14.0, theme.accent, ("tool-spin", look.ix)),
        ToolState::Done => glyph(kind_icon(&look.tool.kind), 14.0, dim).into_any_element(),
        ToolState::Failed => glyph(assets::CLOSE, 14.0, theme.danger).into_any_element(),
        ToolState::Stopped => glyph(assets::STOP, 12.0, dim).into_any_element(),
    }
}

/// A small word beside the title: the result of the row, in a line.
fn chip(words: impl Into<String>, color: gpui_kit::Hsla, mono: Option<&SharedString>) -> AnyElement {
    div()
        .flex_none()
        .text_size(px(META))
        .text_color(color)
        .when_some(mono.cloned(), |this, mono| this.font_family(mono))
        .child(SharedString::from(words.into()))
        .into_any_element()
}

/// A name in a pill: the server and the tool of a call of a tool of a server.
fn name_pill(words: &str, accent: bool, theme: Theme, mono: &SharedString) -> AnyElement {
    div()
        .flex_none()
        .max_w(px(220.0))
        .truncate()
        .h(px(20.0))
        .px(px(S2))
        .flex()
        .items_center()
        .rounded(px(10.0))
        .bg(if accent { theme.accent.opacity(0.14) } else { theme.chip })
        .border_1()
        .border_color(theme.card_border)
        .font_family(mono.clone())
        .text_size(px(META))
        .text_color(if accent { legible(theme.accent, theme) } else { theme.text })
        .child(SharedString::from(words.to_string()))
        .into_any_element()
}

/// A path: the folder it is in is said quietly, and the name of the file is not. The name is what stays when there is no room.
fn path_el(path: &str, theme: Theme, failed: bool) -> AnyElement {
    let (folder, name) = tools::split_path(path);
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(4.0))
        .overflow_hidden()
        .text_size(px(ROW))
        .child(div().flex_none().child(glyph(assets::FILE_CODE, 12.0, if failed { red(theme) } else { dim(theme) })))
        .child(
            div()
                .min_w_0()
                .flex()
                .overflow_hidden()
                .when(!folder.is_empty(), |this| this.child(div().min_w_0().truncate().text_color(dim(theme)).child(SharedString::from(folder.to_string()))))
                .child(div().flex_none().text_color(if failed { red(theme) } else { theme.text }).font_weight(FontWeight::MEDIUM).child(SharedString::from(name.to_string()))),
        )
        .into_any_element()
}

/// Words that stand for something that was done to a thing: code in the font of code.
fn code_el(words: &str, theme: Theme, mono: &SharedString, failed: bool) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .font_family(mono.clone())
        .text_size(px(CODE))
        .text_color(if failed { red(theme) } else { theme.text })
        .child(SharedString::from(words.to_string()))
        .into_any_element()
}

/// The first line of a shell command, in the font of code and with the colours of `highlight::Lang::Shell` fitted to the pane
/// (or in the red of a failure when the command failed).
fn shell_el(words: &str, theme: Theme, mono: &SharedString, failed: bool) -> AnyElement {
    if failed {
        return code_el(words, theme, mono, true);
    }
    let palette = highlight::palette_on(&theme, pane(theme));
    let spans = highlight::cached_spans(highlight::Lang::Shell, words);
    let runs: Vec<_> = spans
        .iter()
        .filter(|span| !palette.is_text(span.kind))
        .map(|span| (span.range.clone(), HighlightStyle { color: Some(palette.color(span.kind)), ..Default::default() }))
        .collect();
    div()
        .min_w_0()
        .truncate()
        .font_family(mono.clone())
        .text_size(px(CODE))
        .text_color(theme.text)
        .child(StyledText::new(SharedString::from(words.to_string())).with_highlights(runs))
        .into_any_element()
}

/// The first line of some words, and whether there is more of them.
fn first(words: &str) -> (String, bool) {
    let mut lines = words.lines().map(str::trim_end).skip_while(|line| line.trim().is_empty());
    let line = lines.next().unwrap_or_default().to_string();
    (line, lines.any(|more| !more.trim().is_empty()))
}

// ---- what a card feels like ---------------------------------------------------------------------------------------------------

/// How long the bar of a tool that ended well takes to go: what goes away is looked at while it does.
const RETRACT: Duration = widgets::Motion::SLOW;
/// How far from the top and the bottom of its card the bar of a tool is, how wide it is, and how far further in it draws as it goes.
const BAR_INSET: f32 = 6.0;
const BAR_WIDTH: f32 = 2.0;
const BAR_DRAWS_IN: f32 = 5.0;
/// How much of the accent lies on the card of a tool at work, and how much of the line of a card its hairline is.
const WASH: f32 = 0.04;
const HAIRLINE: f32 = 0.6;
/// A tool that took less than this is quiet once it is done: what its row says besides its words is dim until the row is pointed at.
const FAST: Duration = Duration::from_secs(1);
/// How clear that is.
const QUIET: f32 = 0.55;

/// The bar at the left edge of the card of a tool (Tern's `.sf-tool`): lit while the tool is at work or when it failed, going out when it
/// ended well, and not there for a tool that nobody saw at work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Stripe {
    None,
    Lit(gpui_kit::Hsla),
    Going(gpui_kit::Hsla),
}

/// What lies on the card of a tool and what is dim in its row, from how things stand: a pure reading of the tool's state for the
/// drawing below (`backdrop`, `status_bar`, `meta`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Physics {
    pub(super) stripe: Stripe,
    /// The wash of the accent over a card whose tool is at work.
    pub(super) wash: bool,
    /// The hairline frame, while the tool is at work or the card is open.
    pub(super) frame: bool,
    /// A tool that was quick and is done: its time and what it found are dim until it is pointed at.
    pub(super) quiet: bool,
}

/// How a card feels: `took` is how long the tool has been at work or was, `ended` how long ago it ended when the window saw it end, `open`
/// whether its body is shown, and `moves` whether motion is wanted (without it, a bar that is going is already gone).
pub(super) fn physics(state: ToolState, took: Option<Duration>, ended: Option<Duration>, open: bool, moves: bool, theme: Theme) -> Physics {
    let stripe = match state {
        ToolState::Running => Stripe::Lit(theme.accent),
        ToolState::Failed => Stripe::Lit(theme.danger),
        ToolState::Done if moves && ended.is_some_and(|ended| ended < RETRACT) => Stripe::Going(theme.accent),
        ToolState::Done | ToolState::Stopped => Stripe::None,
    };
    Physics {
        stripe,
        wash: state == ToolState::Running,
        frame: state == ToolState::Running || open,
        quiet: state == ToolState::Done && took.is_some_and(|took| took < FAST),
    }
}

/// The wash and the hairline frame, as the first thing in a card (the rows are drawn over them). They are drawn inside the card and
/// take no room of it, so that the rows do not move when they come.
pub(super) fn backdrop(physics: Physics, theme: Theme) -> Option<Div> {
    (physics.wash || physics.frame).then(|| {
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(px(CARD))
            .when(physics.wash, |this| this.bg(theme.accent.opacity(WASH)))
            .when(physics.frame, |this| this.border_1().border_color(theme.card_border.opacity(HAIRLINE)))
    })
}

/// The 2 px bar at the left edge of a card, inset from its top and bottom, over the rows. Where it is going out it draws in towards its
/// middle as it fades (`widgets::eased`). It is a decoration and has no name: a box that is known to a script and lies inside the box of
/// its row is an overlap to the lint of the layout, and nothing clicks it. Its colour and when it is there are `physics`, which a test reads.
pub(super) fn status_bar(ix: usize, physics: Physics) -> Option<AnyElement> {
    let (color, going) = match physics.stripe {
        Stripe::None => return None,
        Stripe::Lit(color) => (color, false),
        Stripe::Going(color) => (color, true),
    };
    let bar = div().absolute().left_0().top(px(BAR_INSET)).bottom(px(BAR_INSET)).w(px(BAR_WIDTH)).rounded(px(1.0)).bg(color);
    Some(widgets::eased(going, bar, ("tool-bar-out", ix), RETRACT, |bar: Div, time| {
        let gone = widgets::Motion::leave(time);
        bar.opacity(1.0 - gone).top(px(BAR_INSET + BAR_DRAWS_IN * gone)).bottom(px(BAR_INSET + BAR_DRAWS_IN * gone))
    }))
}

/// What a row says besides its words (what it found, how long it took). In a quiet row it is dim, and as clear as it is in any other
/// while the row (its `group`) is pointed at; in the others it is as it is.
pub(super) fn meta(items: Vec<AnyElement>, quiet: bool, group: &SharedString) -> Vec<AnyElement> {
    if !quiet || items.is_empty() {
        return items;
    }
    vec![div().flex_none().flex().items_center().gap(px(S2)).opacity(QUIET).group_hover(group.clone(), |style| style.opacity(1.0)).children(items).into_any_element()]
}

/// The chevron of what opens and shuts: right when shut, down when open. Where motion is wanted and it was just toggled (`turning`, from
/// `ChatView::turning`), it is the one picture of the chevron that turns through the quarter between the two; else it is the picture of
/// where it points, which is what the turning one ends as.
pub(super) fn chevron(open: bool, turning: Option<usize>, key: (&'static str, usize), theme: Theme) -> AnyElement {
    let arrow = |path: &'static str| glyph(path, 12.0, theme.text_faint);
    match turning.filter(|_| widgets::moves()) {
        Some(epoch) => {
            let (from, to) = if open { (0.0, 0.25) } else { (0.25, 0.0) };
            widgets::eased(true, arrow(assets::CHEVRON_RIGHT), (key.0, fade_key(key.1, epoch as u64)), widgets::FADE, move |svg, time| {
                svg.with_transformation(gpui_kit::Transformation::rotate(gpui_kit::percentage(from + (to - from) * widgets::settle(time))))
            })
        }
        None => arrow(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }).into_any_element(),
    }
}

/// The header, the card, and the way to all of it: what every row of a tool is, as `tool_row` sets them.
fn frame(look: &Look, parts: Parts, body: impl FnOnce(bool) -> Option<AnyElement>, all: Option<(bool, String)>, cx: &App) -> AnyElement {
    let (theme, ix, root) = (look.theme, look.ix, look.root);
    let dim = dim(theme);
    let key = format!("tool-{ix}");
    let open = parts.usual.is_some_and(|usual| look.view.read_with(cx, |this, _| this.is_open(&key, usual)).unwrap_or(usual));
    let (took, turning) = look.view.read_with(cx, |this, _| (this.took.get(&ix).copied(), this.turning(&key))).unwrap_or_default();
    let time = match (look.state, took) {
        (ToolState::Stopped, _) => Some("Stopped".to_string()),
        (_, Some(took)) => Some(took_words(took.how_long())),
        _ => None,
    };
    let physics = physics(look.state, took.map(|took| took.how_long()), took.and_then(|took| took.ended_ago()), open, widgets::moves(), theme);
    let group: SharedString = format!("tool-row-{ix}").into();
    let mut said = parts.chips;
    said.extend(time.map(|time| div().flex_none().text_size(px(META)).text_color(dim).child(SharedString::from(time)).into_any_element()));
    let more = parts.usual.is_some();
    let toggle = look.view.clone();
    let failed = look.state == ToolState::Failed;
    let verb_el: AnyElement = if look.state == ToolState::Running && !failed && widgets::moves() {
        div()
            .flex_none()
            .text_size(px(ROW))
            .text_color(dim)
            .child(ShimmerText::new(parts.verb).id(("tool-shimmer", ix)))
            .into_any_element()
    } else {
        div()
            .flex_none()
            .text_size(px(ROW))
            .text_color(if failed { red(theme) } else { dim })
            .child(SharedString::from(parts.verb))
            .into_any_element()
    };
    let header = div()
        .id(("tool", ix))
        .group(group.clone())
        .w_full()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .px(px(S2))
        .py(px(S1))
        .rounded(px(CARD))
        .when(more, |this| {
            this.cursor_pointer().hover(|style| style.bg(theme.pill_hover)).on_click({
                let key = key.clone();
                move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, root, cx)).ok();
                }
            })
        })
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(S2))
                .child(div().w(px(16.0)).flex_none().flex().items_center().justify_center().child(mark(look)))
                .child(verb_el)
                .child(div().flex_1().min_w_0().flex().overflow_hidden().child(parts.object))
                .children(meta(said, physics.quiet, &group))
                .when(more, |this| this.child(chevron(open, turning, ("tool-chevron", ix), theme)))
                // A row with nothing to open keeps the room of the chevron, so that the times of the rows are in one column.
                .when(!more, |this| this.child(div().w(px(12.0)).flex_none())),
        )
        .when_some(parts.preview.filter(|_| !open), |this, preview| this.child(div().pl(px(16.0 + S2)).min_w_0().child(preview)))
        .when_some(parts.line, |this, line| this.child(div().pl(px(16.0 + S2)).min_w_0().child(line)));
    let header = named(header, move || format!("chat-tool-{ix}"));
    // The card hangs out to the left by the room that the header has round its picture, so that what it opens to is in line with it.
    // The wash and the frame come first, so that the rows are over them; the bar comes last, over the rows.
    let mut card = div().relative().flex().flex_col().ml(px(-S2)).children(backdrop(physics, theme)).child(header);
    let all_open = all.as_ref().is_some_and(|(can, _)| *can) && look.view.read_with(cx, |this, _| this.is_open(&format!("all-{ix}"), false)).unwrap_or(false);
    if open && let Some(body) = body(all_open) {
        let content = div().w_full().px(px(S2)).py(px(S1)).child(body);
        // What opens comes in clear, and from a little above its place (an offset of the drawing, so nothing under it moves).
        card = card.child(super::fade_in(content, turning, "tool-body-open", true));
    }
    let (can, words) = all.unwrap_or((false, String::new()));
    let words = if all_open { "Show less".to_string() } else { words };
    card = card.children(all_control(ix, root, open && can, all_open, words, theme, look.view));
    card.children(status_bar(ix, physics)).into_any_element()
}

/// The lines of a card, as the code view sets them, bounded.
fn lit(lines: &[Detail], most: usize, look: &Look, lang: Option<highlight::Lang>) -> AnyElement {
    details_lit(lines, most.min(MOST_CARD), look.theme, look.mono, lang).into_any_element()
}

/// What a tool printed without the escapes of the terminal.
fn plain(lines: &[Detail]) -> Vec<Detail> {
    lines.iter().map(|line| match line {
        Detail::Output(text) => Detail::Output(tools::strip_ansi(text)),
        other => other.clone(),
    }).collect()
}

/// How many lines a tool printed and how many were left out between them, as the way to all of them says it.
fn counted(tool: &Tool, lines: &[Detail]) -> (usize, usize) {
    if tool.whole.is_empty() { chat::count_lines(lines) } else { tool.whole_lines() }
}

// ---- a command ----------------------------------------------------------------------------------------------------------------

/// A command: its words as code, how it ended (the code, in the colour of an error, when it was not 0), how long it took; it opens to
/// the end of what it printed, which is where it says how it went, and to all of it.
fn command(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let (verb, said) = tools::words(tool, look.state);
    let (line, more) = first(&said);
    let lines = lines_of(&tool.details);
    let exit = exit_of(&tool.details);
    let failed = look.state == ToolState::Failed;
    let mut chips = Vec::new();
    if let Some(code) = exit {
        chips.push(exit_chip(code, look.ix, look.theme, look.mono).into_any_element());
    }
    let object = shell_el(&if more { format!("{line} \u{2026}") } else { line }, look.theme, look.mono, failed);
    let (kept, left) = counted(tool, lines);
    let all = Some((!tool.whole.is_empty() || kept + left > TAIL, all_words(kept, left)));
    let parts = Parts { verb, object, chips, usual: (!lines.is_empty()).then_some(false), preview: None, line: None };
    let (details, whole) = (plain(lines), plain(&tool.whole));
    frame(
        look,
        parts,
        |all_open| {
            if all_open {
                let source = if whole.is_empty() { &details } else { &whole };
                return Some(lit(source, usize::MAX, look, None));
            }
            // The end of it: what a command ended with is what is looked for.
            let (printed, left) = tools::printed(&details);
            let (before, tail) = tools::tail(&printed, TAIL);
            let mut shown = Vec::new();
            if before + left > 0 {
                shown.push(Detail::Left(before + left));
            }
            shown.extend(tail.iter().cloned().map(Detail::Output));
            Some(lit(&shown, usize::MAX, look, None))
        },
        all,
        cx,
    )
}

// ---- a file read --------------------------------------------------------------------------------------------------------------

/// A read: the file, with its folder said quietly, the lines that were read; it opens to the first lines in the colours of the language.
fn read(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let (verb, said) = tools::words(tool, look.state);
    let lines = lines_of(&tool.details);
    let (printed, _) = tools::printed(lines);
    let mut chips = Vec::new();
    if let Some((from, to)) = tools::range(&printed) {
        chips.push(chip(if from == to { format!("L{from}") } else { format!("L{from}\u{2013}{to}") }, dim(look.theme), Some(look.mono)));
    }
    let (path, rest) = said.split_once(char::is_whitespace).map_or((said.as_str(), ""), |(path, rest)| (path, rest.trim()));
    let object = div()
        .min_w_0()
        .flex()
        .gap(px(S1))
        .child(path_el(path, look.theme, look.state == ToolState::Failed))
        .when(!rest.is_empty(), |this| this.child(div().flex_none().text_size(px(META)).text_color(dim(look.theme)).child(SharedString::from(rest.to_string()))))
        .into_any_element();
    let (kept, left) = counted(tool, lines);
    let all = Some((!tool.whole.is_empty() || kept + left > HEAD, all_words(kept, left)));
    let lang = read_lang(tool);
    let parts = Parts { verb, object, chips, usual: (!lines.is_empty()).then_some(false), preview: None, line: None };
    let whole = tool.whole.clone();
    frame(
        look,
        parts,
        |all_open| {
            let source: &[Detail] = if all_open && !whole.is_empty() { &whole } else { lines };
            Some(lit(source, if all_open { usize::MAX } else { HEAD }, look, lang))
        },
        all,
        cx,
    )
}

// ---- a change -----------------------------------------------------------------------------------------------------------------

/// A change of a file: the file, how many lines it added and took away; it opens to the diff (and is open, as the change is what is
/// looked for), with the lines that did not change folded.
fn change(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let (verb, said) = tools::words(tool, look.state);
    let lines = lines_of(&tool.details);
    let edits = lines.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    let path = lines.iter().find_map(|detail| match detail {
        Detail::File(path) => Some(path.clone()),
        _ => None,
    });
    let (head, rest) = said.split_once(char::is_whitespace).map_or((said.as_str(), ""), |(head, rest)| (head, rest.trim()));
    let shown_path = path.as_deref().filter(|_| head.is_empty() || !head.contains('/')).unwrap_or(head).to_string();
    let object = div()
        .min_w_0()
        .flex()
        .gap(px(S1))
        .child(path_el(&shown_path, look.theme, look.state == ToolState::Failed))
        .when(!rest.is_empty(), |this| this.child(div().flex_none().text_size(px(META)).text_color(dim(look.theme)).child(SharedString::from(rest.to_string()))))
        .into_any_element();
    let mut chips = Vec::new();
    if let Some(counts) = change_counts(lines) {
        chips.push(counts_chip(counts, look.theme, look.mono).into_any_element());
    }
    if let Some(code) = exit_of(&tool.details) {
        chips.push(exit_chip(code, look.ix, look.theme, look.mono).into_any_element());
    }
    let cut = if edits { CUT_DIFF } else { MOST_DETAIL };
    let (kept, left) = counted(tool, lines);
    let all = Some((!tool.whole.is_empty() || kept + left > cut, all_words(kept, left)));
    let parts = Parts { verb, object, chips, usual: (!lines.is_empty()).then_some(edits), preview: None, line: None };
    let whole = tool.whole.clone();
    let tool_id = tool.id.clone();
    frame(
        look,
        parts,
        |all_open| {
            let source: &[Detail] = if all_open && !whole.is_empty() { &whole } else { lines };
            if edits {
                let hunks = tools::hunks_from_details(Some(&shown_path), source);
                if !hunks.is_empty() {
                    return Some(hunk_cards(&tool_id, look.root, &hunks, if all_open { usize::MAX } else { cut }, look, cx));
                }
            }
            Some(lit(source, if all_open { usize::MAX } else { cut }, look, None))
        },
        all,
        cx,
    )
}

fn hunk_cards(
    tool_id: &str,
    root: usize,
    hunks: &[tools::ToolHunk],
    most: usize,
    look: &Look,
    cx: &App,
) -> AnyElement {
    let theme = look.theme;
    let dim = dim(theme);
    let mono = look.mono.clone();
    let id_prefix = if tool_id.is_empty() { look.ix.to_string() } else { tool_id.to_string() };
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(S2))
        .children(hunks.iter().map(|hunk| {
            let h = hunk.index;
            let state = look.view.read_with(cx, |this, _| this.hunk_state(&id_prefix, h)).unwrap_or_default();
            let (accept_view, reject_view) = (look.view.clone(), look.view.clone());
            let (accept_id, reject_id) = (id_prefix.clone(), id_prefix.clone());
            let (accept_probe, reject_probe) = (id_prefix.clone(), id_prefix.clone());
            let head_label = match (&hunk.path, hunk.skipped_before) {
                (Some(path), Some(skip)) => format!("{path} \u{b7} +{skip} lines"),
                (Some(path), None) => format!("{path} \u{b7} Hunk {}", h + 1),
                (None, Some(skip)) => format!("Hunk {} \u{b7} +{skip} lines", h + 1),
                (None, None) => format!("Hunk {}", h + 1),
            };
            let status_badge = match state {
                tools::HunkState::Pending => None,
                tools::HunkState::Accepted => Some((
                    "Accepted",
                    legible_on(theme.ok, over(theme.ok.opacity(0.14), theme.chip), theme),
                    theme.ok.opacity(0.14),
                )),
                tools::HunkState::Rejected => Some((
                    "Reverted",
                    legible_on(theme.warn, over(theme.warn.opacity(0.14), theme.chip), theme),
                    theme.warn.opacity(0.14),
                )),
            };
            let accept_active = state == tools::HunkState::Accepted;
            let reject_active = state == tools::HunkState::Rejected;
            let accept_btn = named(
                Button::new(SharedString::from(format!("hunk-accept-{id_prefix}-{h}")))
                    .label(if accept_active { "Accepted" } else { "Accept" })
                    .outline()
                    .compact()
                    .with_size(Size::XSmall)
                    .h(px(20.0))
                    .px(px(S2))
                    .rounded(px(S1))
                    .text_size(px(11.0))
                    .text_color(if accept_active { green(theme) } else { theme.text })
                    .tab_stop(false)
                    .tooltip("Keep this hunk")
                    .on_click(move |_: &ClickEvent, _, cx| {
                        accept_view.update(cx, |this, cx| this.accept_hunk(accept_id.clone(), h, root, cx)).ok();
                    }),
                move || format!("chat-hunk-accept-{accept_probe}-{h}"),
            );
            let reject_btn = named(
                Button::new(SharedString::from(format!("hunk-reject-{id_prefix}-{h}")))
                    .label(if reject_active { "Reverted" } else { "Reject" })
                    .outline()
                    .compact()
                    .with_size(Size::XSmall)
                    .h(px(20.0))
                    .px(px(S2))
                    .rounded(px(S1))
                    .text_size(px(11.0))
                    .text_color(if reject_active { red(theme) } else { dim })
                    .tab_stop(false)
                    .tooltip("Revert this hunk on disk")
                    .on_click(move |_: &ClickEvent, _, cx| {
                        reject_view.update(cx, |this, cx| this.reject_hunk(reject_id.clone(), h, root, cx)).ok();
                    }),
                move || format!("chat-hunk-reject-{reject_probe}-{h}"),
            );
            let bar = div()
                .w_full()
                .h(px(28.0))
                .px(px(S3))
                .flex()
                .items_center()
                .gap(px(S2))
                .border_b_1()
                .border_color(theme.card_border)
                .bg(mix(theme.chip, theme.text, 0.03))
                .text_size(px(META))
                .text_color(dim)
                .child(glyph(assets::FILE_CODE, 12.0, dim))
                .child(div().flex_1().min_w_0().truncate().font_family(mono.clone()).child(SharedString::from(head_label)))
                .child(counts_chip((hunk.added, hunk.removed), theme, &mono))
                .when_some(status_badge, |this, (words, fg, bg)| {
                    this.child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .bg(bg)
                            .text_size(px(10.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(fg)
                            .child(words),
                    )
                })
                .child(accept_btn)
                .child(reject_btn);
            let body = details_lit(&hunk.lines, most.min(MOST_CARD), theme, &mono, None)
                .rounded(px(0.0))
                .border_0();
            div()
                .w_full()
                .flex()
                .flex_col()
                .rounded(px(CARD))
                .overflow_hidden()
                .bg(theme.chip)
                .border_1()
                .border_color(theme.card_border)
                .when(reject_active, |this| this.opacity(0.68))
                .child(bar)
                .child(body)
        }))
        .into_any_element()
}

// ---- a search -----------------------------------------------------------------------------------------------------------------

/// A search: what was searched for, as code, and how many places it found; it opens to the places, as chips of `path:line`.
fn search(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let (verb, said) = tools::words(tool, look.state);
    let lines = lines_of(&tool.details);
    let (printed, left) = tools::printed(if tool.whole.is_empty() { lines } else { &tool.whole });
    let (found, others) = tools::hits(&printed);
    let finished = look.state != ToolState::Running;
    let mut chips = Vec::new();
    if finished && look.state != ToolState::Failed {
        let total = found.len() + left;
        chips.push(chip(
            match total {
                0 => "No results".to_string(),
                1 => "1 result".to_string(),
                n => format!("{n} results"),
            },
            dim(look.theme),
            None,
        ));
    }
    let object = code_el(&said, look.theme, look.mono, look.state == ToolState::Failed);
    let can_all = found.len() > PLACES || left > 0;
    let all = Some((can_all, if left > 0 { format!("Show {} of {}", found.len().min(MOST_PLACES), found.len() + left) } else { format!("Show all {}", found.len()) }));
    let parts = Parts { verb, object, chips, usual: (!lines.is_empty()).then_some(false), preview: None, line: None };
    let (theme, mono) = (look.theme, look.mono.clone());
    frame(
        look,
        parts,
        |all_open| {
            let most = if all_open { MOST_PLACES } else { PLACES };
            let places = div()
                .w_full()
                .flex()
                .flex_wrap()
                .gap(px(S1))
                .children(found.iter().take(most).map(|hit| place_chip(hit, theme, &mono)));
            let words = others.iter().take(3).map(|line| div().w_full().min_w_0().truncate().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(line.clone())));
            let hidden = found.len().saturating_sub(most);
            Some(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(S1))
                    .child(places)
                    .children(words)
                    .when(hidden > 0, |this| this.child(div().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(format!("\u{2026} {hidden} more places")))))
                    .into_any_element(),
            )
        },
        all,
        cx,
    )
}

/// A place that a search found, as the rows of the list of files say theirs: the folder quietly, the name, and the line.
fn place_chip(hit: &tools::Hit, theme: Theme, mono: &SharedString) -> Div {
    let (folder, name) = tools::split_path(&hit.path);
    div()
        .flex_none()
        .max_w(px(420.0))
        .h(px(22.0))
        .px(px(S2))
        .flex()
        .items_center()
        .overflow_hidden()
        .rounded(px(S1 + 1.0))
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .font_family(mono.clone())
        .text_size(px(META))
        .when(!folder.is_empty(), |this| this.child(div().min_w_0().truncate().text_color(dim(theme)).child(SharedString::from(folder.to_string()))))
        .child(div().flex_none().text_color(theme.text).child(SharedString::from(name.to_string())))
        .when_some(hit.line, |this, line| this.child(div().flex_none().text_color(legible(theme.accent, theme)).child(SharedString::from(format!(":{line}")))))
}

// ---- a page -------------------------------------------------------------------------------------------------------------------

/// A fetch: the host of the page, and the path quietly; how the server answered and how much came; it opens to what the page is called,
/// its first lines, and a way to open it (in the browser, as every link of the program is).
fn fetch(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let (verb, said) = tools::words(tool, look.state);
    let lines = lines_of(&tool.details);
    let (printed, _) = tools::printed(if tool.whole.is_empty() { lines } else { &tool.whole });
    let page = tools::page(&said, &printed).or_else(|| tools::page(&tool.title, &printed));
    let theme = look.theme;
    let object = match &page {
        Some(page) => div()
            .min_w_0()
            .flex()
            .overflow_hidden()
            .text_size(px(ROW))
            .child(div().flex_none().max_w(px(260.0)).truncate().text_color(theme.text).font_weight(FontWeight::MEDIUM).child(SharedString::from(page.host.clone())))
            .child(div().min_w_0().truncate().text_color(dim(theme)).child(SharedString::from(page.path.clone())))
            .into_any_element(),
        None => code_el(&said, theme, look.mono, look.state == ToolState::Failed),
    };
    let mut chips = Vec::new();
    if let Some(status) = page.as_ref().and_then(|page| page.status) {
        chips.push(chip(status.to_string(), if status >= 400 { red(theme) } else { dim(theme) }, Some(look.mono)));
    }
    let bytes: usize = printed.iter().map(|line| line.len() + 1).sum();
    if bytes > 0 && look.state == ToolState::Done {
        chips.push(chip(tools::size_words(bytes), dim(theme), None));
    }
    let (kept, left) = counted(tool, lines);
    let all = Some((!tool.whole.is_empty() || kept + left > HEAD, all_words(kept, left)));
    let parts = Parts { verb, object, chips, usual: (!lines.is_empty() || page.is_some()).then_some(false), preview: None, line: None };
    let (whole, ix) = (tool.whole.clone(), look.ix);
    frame(
        look,
        parts,
        |all_open| {
            let source: Vec<Detail> = plain(if all_open && !whole.is_empty() { &whole } else { lines });
            let url = page.as_ref().map(|page| page.url.clone());
            let heading = page.as_ref().and_then(|page| page.title.clone());
            let link = url.map(|url| {
                let words = format!("Open {}", url.trim_start_matches("https://").trim_start_matches("http://"));
                let control = div()
                    .id(("tool-link", ix))
                    .flex_none()
                    .max_w_full()
                    .truncate()
                    .px(px(S2))
                    .py(px(S1))
                    .rounded(px(S1))
                    .cursor_pointer()
                    .text_size(px(META))
                    .text_color(legible(theme.accent, theme))
                    .hover(|style| style.bg(theme.pill_hover))
                    .child(SharedString::from(words))
                    .on_click(move |_: &ClickEvent, _, cx| crate::links::open(&url, cx));
                named(control, move || format!("chat-tool-link-{ix}"))
            });
            Some(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(S1))
                    .when_some(heading, |this, heading| this.child(div().px(px(S2)).text_size(px(ROW)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(heading))))
                    .child(lit(&source, if all_open { usize::MAX } else { HEAD }, look, None))
                    .children(link)
                    .into_any_element(),
            )
        },
        all,
        cx,
    )
}

// ---- a tool of a server -------------------------------------------------------------------------------------------------------

/// A call of a tool of a server: the server and the tool as two names, and what it was given in a few words; it opens to what came of it.
fn by_server(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let theme = look.theme;
    let lines = lines_of(&tool.details);
    let (verb, object) = match tools::server_of(&tool.title) {
        Some((server, name)) => (
            if look.state == ToolState::Running { "Calling" } else { "Called" }.to_string(),
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(S1))
                .child(name_pill(&server, true, theme, look.mono))
                .child(name_pill(&name, false, theme, look.mono))
                .when_some(tool.args.clone(), |this, args| this.child(div().min_w_0().truncate().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(args))))
                .into_any_element(),
        ),
        None => (
            if look.state == ToolState::Running { "Calling" } else { "Called" }.to_string(),
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(S1))
                .child(div().flex_none().text_size(px(ROW)).text_color(theme.text).child(SharedString::from(tool.title.clone())))
                .when_some(tool.args.clone(), |this, args| this.child(div().min_w_0().truncate().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(args))))
                .into_any_element(),
        ),
    };
    let mut chips = Vec::new();
    if let Some(code) = exit_of(&tool.details) {
        chips.push(exit_chip(code, look.ix, theme, look.mono).into_any_element());
    }
    let (kept, left) = counted(tool, lines);
    let all = Some((!tool.whole.is_empty() || kept + left > MOST_DETAIL, all_words(kept, left)));
    let parts = Parts { verb, object, chips, usual: (!lines.is_empty()).then_some(false), line: None, preview: None };
    let whole = tool.whole.clone();
    frame(
        look,
        parts,
        |all_open| {
            let source: Vec<Detail> = plain(if all_open && !whole.is_empty() { &whole } else { lines });
            Some(lit(&source, if all_open { usize::MAX } else { MOST_DETAIL }, look, None))
        },
        all,
        cx,
    )
}

// ---- a child agent --------------------------------------------------------------------------------------------------------------

/// A call that starts a child agent: what the child was sent to do, what kind of agent it is, how it is, how many calls it made, and
/// for how long; it opens to the calls of the child, in a little, each as a row of its own (and the children of the child inside it).
/// Children that run side by side are rows that stand one under the other.
fn subagent(look: &Look, depth: usize, cx: &App) -> AnyElement {
    let (tool, ix, theme) = (look.tool, look.ix, look.theme);
    let dim = dim(theme);
    let sub_id = tool.id.rsplit_once(':').map(|(_, sub)| sub).unwrap_or(tool.id.as_str()).to_string();
    let (family, steps, locally_cancelled) = look
        .view
        .read_with(cx, |this, cx| {
            let cancelled = this.cancelled_subagents.contains(&sub_id);
            let Some(log) = this.terminal.read(cx).chat() else {
                return (tools::Family::default(), Vec::new(), cancelled);
            };
            (this.tree.family(&log.items, ix), this.tree.steps(ix).iter().take(MOST_STEPS).copied().collect::<Vec<_>>(), cancelled)
        })
        .unwrap_or_default();
    let eff_state = if locally_cancelled && look.state == ToolState::Running { ToolState::Stopped } else { look.state };
    let failed = eff_state == ToolState::Failed;
    let mut chips: Vec<AnyElement> = Vec::new();
    if let Some(agent) = tool.agent.as_deref().filter(|agent| !agent.is_empty()) {
        chips.push(name_pill(agent, true, theme, look.mono));
    }
    let aborted = locally_cancelled
        || (eff_state == ToolState::Stopped
            && tool.args.as_deref().is_some_and(|args| args == "aborted" || args.starts_with("aborted \u{b7} ")));
    chips.push(match eff_state {
        ToolState::Running => chip("running", legible(theme.accent, theme), None),
        ToolState::Done => chip(if tool.parent.is_some() && tool.args.is_some() { "completed" } else { "done" }, dim, None),
        ToolState::Failed => chip("failed", red(theme), None),
        ToolState::Stopped => chip(if aborted { "aborted" } else { "stopped" }, dim, None),
    });
    if family.calls > 0 {
        let words = tools::calls_words(family.calls);
        chips.push(chip(if family.running > 0 { format!("{words}, {} at work", family.running) } else { words }, dim, None));
    }
    if let Some(args) = tool.args.as_deref().filter(|args| !args.is_empty()) {
        for part in args.split(" \u{b7} ").filter(|part| !part.is_empty() && *part != "aborted") {
            chips.push(chip(part, dim, Some(look.mono)));
        }
    }
    if eff_state == ToolState::Running && (tool.parent.is_some() || tool.id.contains(':')) {
        let stop_id = sub_id.clone();
        let stop_probe = sub_id;
        let stop_agent = tool.agent.clone().unwrap_or_else(|| "subagent".to_string());
        let stop_view = look.view.clone();
        chips.push(
            named(
                div()
                    .id(("chat-subagent-tree-stop", ix))
                    .px(px(S1))
                    .py(px(1.0))
                    .rounded(px(3.0))
                    .cursor_pointer()
                    .text_size(px(META))
                    .text_color(dim)
                    .hover(|s| s.bg(theme.pill_hover).text_color(theme.text))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        stop_view.update(cx, |this, cx| this.cancel_subagent(stop_id.clone(), stop_agent.clone(), cx)).ok();
                    })
                    .child("Stop"),
                move || format!("chat-subagent-tree-stop-{stop_probe}"),
            )
            .into_any_element(),
        );
    }
    let object = div()
        .min_w_0()
        .truncate()
        .text_size(px(ROW))
        .text_color(if failed { red(theme) } else { theme.text })
        .child(SharedString::from(tool.title.clone()))
        .into_any_element();
    // What kind of agent, how it is and how much it did are a line of their own, so that the words of what it was sent to do keep the room
    // of the header in a narrow pane.
    let line = div().flex().flex_wrap().items_center().gap(px(S2)).children(chips).into_any_element();
    let parts = Parts { verb: if look.state == ToolState::Running { "Delegating" } else { "Delegated" }.to_string(), object, chips: Vec::new(), usual: Some(false), preview: None, line: Some(line) };
    let (view, mono, root) = (look.view.clone(), look.mono.clone(), look.root);
    let lines = lines_of(&tool.details).to_vec();
    frame(
        look,
        parts,
        |_| {
            // The calls of the child, as they came, each as its row, in a little under the call.
            let rows: Vec<AnyElement> = steps
                .iter()
                .filter_map(|at| {
                    let child = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| match log.items.get(*at) {
                        Some(Item::Tool(child)) => Some(child.clone()),
                        _ => None,
                    })).ok().flatten()?;
                    Some(match depth < tools::DEPTH {
                        true => row(&child, (*at, root, depth + 1), theme, &mono, &view, cx).unwrap_or_else(|| super::tool_row(&child, *at, root, theme, &mono, &view, cx)),
                        false => super::tool_row(&child, *at, root, theme, &mono, &view, cx),
                    })
                })
                .collect();
            let more = family.calls.saturating_sub(rows.len());
            let waiting = rows.is_empty() && look.state == ToolState::Running;
            Some(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(S1))
                    .ml(px(S3))
                    .pl(px(S2))
                    .border_l_1()
                    .border_color(theme.card_border)
                    .when(waiting, |this| this.child(div().px(px(S2)).text_size(px(META)).text_color(dim).child("Working\u{2026}")))
                    .children(rows)
                    .when(more > 0, |this| this.child(div().px(px(S2)).text_size(px(META)).text_color(dim).child(SharedString::from(format!("\u{2026} and {more} more calls")))))
                    .children((!lines.is_empty()).then(|| div().w_full().child(details_lit(&plain(&lines), MOST_DETAIL, theme, &mono, None)).into_any_element()))
                    .into_any_element(),
            )
        },
        None,
        cx,
    )
}

// ---- the plan over the field ----------------------------------------------------------------------------------------------------

/// The plan, pinned over the field: how far it has come and which step is at work, in a line, with a thin line of how far; it opens to
/// the steps (done, at work, still to take). The row of the plan in the conversation is where it was; this is where it is looked at.
pub(super) fn plan_strip(strip: &tools::Strip, steps: &[Step], open: bool, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let dim = dim(theme);
    let percent = (strip.done * 100 / strip.of.max(1)) as u32;
    let item = strip.item;
    let toggle = view.clone();
    let reveal = view.clone();
    let head = div()
        .id("plan-toggle")
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S1 + 2.0))
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
        .tooltip(widgets::tip("Plan", Some("Show or hide the steps"), Some("\u{2325}\u{2318}P".to_string()), theme))
        .on_click(move |_: &ClickEvent, _, cx| {
            toggle.update(cx, |this, cx| this.toggle_strip(cx)).ok();
        })
        .child(widgets::ring(percent, 14.0, theme.accent))
        .child(div().flex_none().text_size(px(META)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(strip.words())))
        .when_some(strip.doing.clone().filter(|_| !strip.finished), |this, doing| {
            this.child(div().min_w_0().truncate().text_size(px(META)).text_color(dim).child(SharedString::from(format!("\u{b7} {doing}"))))
        })
        .child(div().flex_1())
        .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_UP }, 12.0, theme.text_faint));
    let head = named(head, || "plan-toggle".to_string());
    let line = div()
        .w_full()
        .h(px(2.0))
        .bg(theme.card_border)
        .child(div().h_full().w(relative(strip.done as f32 / strip.of.max(1) as f32)).bg(if strip.finished { theme.ok } else { theme.accent }));
    let list = div()
        .id("plan-steps")
        .w_full()
        .max_h(px(220.0))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(S1))
        .px(px(S3))
        .py(px(S2))
        .children(steps.iter().map(|step| {
            let (mark, color): (AnyElement, _) = match step.status {
                StepStatus::Done => (glyph(assets::CHECK, 12.0, theme.ok).into_any_element(), dim),
                StepStatus::Doing if widgets::moves() => (widgets::spinner(10.0, theme.accent, "plan-doing"), theme.text),
                StepStatus::Doing => (widgets::dot(theme.accent, 7.0).into_any_element(), theme.text),
                StepStatus::Pending => (div().size(px(7.0)).rounded_full().border_1().border_color(theme.text_faint).into_any_element(), dim),
            };
            div()
                .flex()
                .items_start()
                .gap(px(S2))
                .text_size(px(ROW))
                .text_color(color)
                .when(step.status == StepStatus::Doing, |this| this.font_weight(FontWeight::MEDIUM))
                .child(div().w(px(16.0)).h(px(20.0)).flex_none().flex().items_center().justify_center().child(mark))
                .child(div().flex_1().min_w_0().child(SharedString::from(step.what.clone())))
        }));
    let to_plan = div()
        .id("plan-reveal")
        .px(px(S3))
        .pb(px(S2))
        .cursor_pointer()
        .text_size(px(META))
        .text_color(legible(theme.accent, theme))
        .child("Go to the plan in the conversation")
        .on_click(move |_: &ClickEvent, _, cx| {
            reveal.update(cx, |this, cx| this.reveal(item, cx)).ok();
        });
    let card = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded_t(px(ROUND))
        .bg(field_ground(theme))
        .border_x_1()
        .border_t_1()
        .border_color(theme.card_border)
        .child(head)
        .child(line)
        .when(open, |this| this.child(list).child(to_plan));
    named(card, || "plan-strip".to_string()).into_any_element()
}

/// Collapsible Phases & Todos drawer (`chat-todos-drawer`) for `ChatLog.todos`, docked under the card that sticks to the top of the
/// conversation. `open` is whether its body is drawn; `motion` is the move that is going on, if there is one: which one it is and whether
/// the drawer is opening (a drawer that is shutting keeps its body for as long as the move takes).
pub(super) fn todos_drawer(
    phases: &[crate::acp::plan::Phase],
    open: bool,
    motion: Option<(u32, bool)>,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
) -> AnyElement {
    use crate::acp::plan::{TodoStatus, current, tally};

    let dim = dim(theme);
    let counts = tally(phases);
    let finished = counts.total > 0 && counts.done == counts.total;
    let percent = (counts.done * 100).checked_div(counts.total).unwrap_or(0).min(100) as u32;
    let ring_color = if counts.blocked > 0 {
        theme.warn
    } else if finished {
        theme.ok
    } else {
        theme.accent
    };
    let toggle = view.clone();
    // The chevron says where the drawer is going, not where it has been while it gets there.
    let opening = motion.map_or(open, |(_, opening)| opening);
    let blocked_badge = (counts.blocked > 0).then(|| {
        let warn_fg = legible(theme.warn, theme);
        div()
            .flex_none()
            .px(px(S1 + 2.0))
            .py(px(1.0))
            .rounded(px(4.0))
            .bg(mix(field_ground(theme), theme.danger, 0.14))
            .border_1()
            .border_color(theme.warn.opacity(0.5))
            .text_size(px(META))
            .font_weight(FontWeight::MEDIUM)
            .text_color(warn_fg)
            .child(SharedString::from(format!("[!] {} blocked", counts.blocked)))
    });
    let active_task = current(phases).map(|todo| todo.content.clone());
    let head = div()
        .id("chat-todos-toggle")
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S1 + 2.0))
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
        .tooltip(widgets::tip("Phases & Todos", Some("Show or hide phase tasks"), None, theme))
        .on_click(move |_: &ClickEvent, _, cx| {
            toggle.update(cx, |this, cx| this.toggle_todos(cx)).ok();
        })
        .child(widgets::ring(percent, 14.0, ring_color))
        .child(
            div()
                .flex_none()
                .text_size(px(META))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(SharedString::from(format!("{} of {} To-dos Completed", counts.done, counts.total))),
        )
        .children(blocked_badge)
        .when_some(active_task, |this, doing| {
            this.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(META))
                    .text_color(dim)
                    .child(SharedString::from(format!("\u{b7} {doing}"))),
            )
        })
        .child(div().flex_1())
        .child(glyph(if opening { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, 12.0, theme.text_faint));
    let head = named(head, || "chat-todos-toggle".to_string());
    let line = div()
        .w_full()
        .h(px(2.0))
        .bg(theme.card_border)
        .child(div().h_full().w(relative(counts.done as f32 / counts.total.max(1) as f32)).bg(ring_color));

    let body = open.then(|| {
        let mono_font = mono.clone();
        div()
            .id("chat-todos-body")
            .w_full()
            .max_h(px(220.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(S2))
            .px(px(S3))
            .py(px(S2))
            .children(phases.iter().enumerate().map(|(p_ix, phase)| {
                let p_done = phase
                    .tasks
                    .iter()
                    .filter(|t| matches!(t.status, TodoStatus::Completed | TodoStatus::Abandoned))
                    .count();
                let p_total = phase.tasks.len();
                let mono_phase = mono_font.clone();
                let mono_tasks = mono_font.clone();
                let phase_head = named(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(S2))
                        .text_size(px(META))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(div().min_w_0().truncate().child(SharedString::from(format!("{} {p_done}/{p_total}", phase.name))))
                        .child(
                            div()
                                .flex_none()
                                .font_family(mono_phase)
                                .text_color(dim)
                                .child(SharedString::from(format!("{p_done}/{p_total}"))),
                        ),
                    move || format!("chat-todo-phase-{p_ix}"),
                );
                let tasks = phase.tasks.iter().enumerate().map(move |(t_ix, task)| {
                    let (glyph_str, glyph_color, text_color) = match task.status {
                        TodoStatus::Completed => ("[x]", legible(theme.ok, theme), dim),
                        TodoStatus::InProgress => ("[>]", legible(theme.accent, theme), theme.text),
                        TodoStatus::Blocked => ("[!]", legible(theme.warn, theme), theme.text),
                        TodoStatus::Abandoned => ("[-]", theme.text_faint, theme.text_faint),
                        TodoStatus::Pending => ("[ ]", dim, dim),
                    };
                    let is_blocked = task.status == TodoStatus::Blocked || task.blocker.is_some();
                    let blocker_badge = is_blocked.then(|| {
                        let warn_fg = legible(theme.warn, theme);
                        let label = match task.blocker.as_deref().filter(|s| !s.trim().is_empty()) {
                            Some(b) => format!("blocked: {b}"),
                            None => "blocked".to_string(),
                        };
                        div()
                            .flex_none()
                            .px(px(S1 + 2.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .bg(mix(field_ground(theme), theme.danger, 0.16))
                            .border_1()
                            .border_color(theme.warn.opacity(0.55))
                            .text_size(px(META))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(warn_fg)
                            .child(SharedString::from(label))
                    });
                    let notes = task.notes.iter().map(|note| {
                        div()
                            .pl(px(26.0))
                            .text_size(px(META))
                            .text_color(dim)
                            .child(SharedString::from(format!("note: {note}")))
                    });
                    let detail = task.details.as_ref().filter(|d| !d.trim().is_empty()).map(|d| {
                        div()
                            .pl(px(26.0))
                            .text_size(px(META))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(d.clone()))
                    });
                    let row = div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(px(S2))
                                .text_size(px(ROW))
                                .text_color(text_color)
                                .when(matches!(task.status, TodoStatus::InProgress | TodoStatus::Blocked), |s| s.font_weight(FontWeight::MEDIUM))
                                .child(
                                    div()
                                        .flex_none()
                                        .font_family(mono_tasks.clone())
                                        .text_size(px(META))
                                        .text_color(glyph_color)
                                        .child(glyph_str),
                                )
                                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(task.content.clone())))
                                .children(blocker_badge),
                        )
                        .children(notes)
                        .children(detail);
                    named(row, move || format!("chat-todo-task-{p_ix}-{t_ix}"))
                });
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(S1))
                    .child(phase_head)
                    .children(tasks)
            }))
    });

    // The body grows from the head and fades in as it does, and goes back the same way: its height is what it is let have so far.
    let body = body.map(|body| match motion {
        Some((epoch, opening)) => widgets::eased(widgets::moves(), body, ("chat-todos-move", epoch as usize), widgets::FADE, move |body, time| {
            let way = if opening { widgets::settle(time) } else { 1.0 - widgets::settle(time) };
            body.max_h(px(220.0 * way)).opacity(way)
        }),
        None => body.into_any_element(),
    });
    let card = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(ROUND))
        .bg(field_ground(theme))
        .border_1()
        .border_color(if counts.blocked > 0 { theme.warn.opacity(0.45) } else { theme.card_border })
        .child(head)
        .child(line)
        .children(body);
    named(card, || "chat-todos-drawer".to_string()).into_any_element()
}

/// Collapsible Subagents Roster bar/popover above the composer (`chat-subagents-pill` / `chat-subagents-roster`) for `ChatLog.subagents`.
pub(super) fn subagents_roster(
    agents: &[crate::acp::plan::Subagent],
    open: bool,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
) -> AnyElement {
    use crate::acp::plan::AgentStatus;

    let dim = dim(theme);
    let accent = legible(theme.accent, theme);
    let running_count = agents.iter().filter(|a| !a.status.is_over()).count();
    let total = agents.len();
    let toggle = view.clone();
    let first_running = agents.iter().find(|a| !a.status.is_over());
    let lead_mark: AnyElement = if running_count > 0 {
        widgets::spinner(12.0, theme.accent, "chat-subagents-roster-spin")
    } else {
        widgets::dot(theme.ok, 6.0).into_any_element()
    };
    let head = div()
        .id("chat-subagents-pill")
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S1 + 2.0))
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
        .tooltip(widgets::tip("Subagents", Some("Show or hide running and completed subagents"), None, theme))
        .on_click(move |_: &ClickEvent, _, cx| {
            toggle.update(cx, |this, cx| this.toggle_subagents(cx)).ok();
        })
        .child(lead_mark)
        .child(
            div()
                .flex_none()
                .text_size(px(META))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(SharedString::from(format!("Subagents {running_count}/{total} running"))),
        )
        .when_some(first_running, |this, sub| {
            this.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(META))
                    .text_color(dim)
                    .child(SharedString::from(format!("\u{b7} {}#{}: {}", sub.agent, sub.id, sub.description))),
            )
        })
        .child(div().flex_1())
        .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_UP }, 12.0, theme.text_faint));
    let head = named(head, || "chat-subagents-pill".to_string());

    let roster_body = open.then(|| {
        let mono_font = mono.clone();
        let view = view.clone();
        let list = div()
            .id("chat-subagents-roster")
            .w_full()
            .max_h(px(190.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(S1))
            .px(px(S3))
            .py(px(S2))
            .border_t_1()
            .border_color(theme.card_border)
            .children(agents.iter().enumerate().map(|(ix, sub)| {
                let is_running = !sub.status.is_over();
                let status_dot: AnyElement = match sub.status {
                    AgentStatus::Pending | AgentStatus::Running => widgets::dot(theme.accent, 6.0).into_any_element(),
                    AgentStatus::Completed => glyph(assets::CHECK, 11.0, theme.ok).into_any_element(),
                    AgentStatus::Failed => widgets::dot(theme.danger, 6.0).into_any_element(),
                    AgentStatus::Aborted => widgets::dot(theme.text_faint, 6.0).into_any_element(),
                };
                let id_for_row = sub.id.clone();
                let handle = format!("{}#{}", sub.agent, sub.id);
                let (tools_count, tokens_count, current_tool) = match &sub.glance {
                    Some(g) => (g.tool_count, g.tokens, g.tool.clone()),
                    None => (0, 0, None),
                };
                let summary_text = if !sub.description.is_empty() {
                    sub.description.clone()
                } else if !sub.task.is_empty() {
                    sub.task.clone()
                } else {
                    sub.assignment.clone()
                };
                let metrics = format!("{tools_count} tools \u{b7} {tokens_count} tokens");
                let now_badge = current_tool.as_ref().filter(|s| !s.trim().is_empty()).map(|now| {
                    div()
                        .flex_none()
                        .px(px(S1 + 1.0))
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .bg(mix(field_ground(theme), theme.accent, 0.12))
                        .font_family(mono_font.clone())
                        .text_size(px(META))
                        .text_color(accent)
                        .child(SharedString::from(format!("at {now}")))
                });
                let actions = is_running.then(|| {
                    let v_steer = view.clone();
                    let v_cancel = view.clone();
                    let id_steer = sub.id.clone();
                    let id_steer_probe = sub.id.clone();
                    let agent_steer = sub.agent.clone();
                    let id_cancel = sub.id.clone();
                    let id_cancel_probe = sub.id.clone();
                    let agent_cancel = sub.agent.clone();
                    let steer_btn = named(
                        div()
                            .id(("chat-subagent-steer", ix))
                            .flex_none()
                            .px(px(S1 + 2.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(theme.card_border)
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.pill_hover).border_color(theme.accent.opacity(0.6)))
                            .text_size(px(META))
                            .text_color(accent)
                            .child("Steer")
                            .on_click(move |_: &ClickEvent, window, cx| {
                                v_steer
                                    .update(cx, |this, cx| this.steer_subagent(id_steer.clone(), agent_steer.clone(), window, cx))
                                    .ok();
                            }),
                        move || format!("chat-subagent-steer-{id_steer_probe}"),
                    );
                    let cancel_btn = named(
                        div()
                            .id(("chat-subagent-cancel", ix))
                            .flex_none()
                            .px(px(S1 + 2.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(theme.card_border)
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.pill_hover).border_color(theme.danger.opacity(0.6)))
                            .text_size(px(META))
                            .text_color(legible(theme.danger, theme))
                            .child("Cancel")
                            .on_click(move |_: &ClickEvent, _, cx| {
                                v_cancel
                                    .update(cx, |this, cx| this.cancel_subagent(id_cancel.clone(), agent_cancel.clone(), cx))
                                    .ok();
                            }),
                        move || format!("chat-subagent-cancel-{id_cancel_probe}"),
                    );
                    div().flex_none().flex().items_center().gap(px(S1)).child(steer_btn).child(cancel_btn)
                });
                let row = div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .text_size(px(META))
                    .child(div().w(px(14.0)).flex_none().flex().items_center().justify_center().child(status_dot))
                    .child(
                        div()
                            .flex_none()
                            .font_family(mono_font.clone())
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if is_running { theme.text } else { dim })
                            .child(SharedString::from(handle)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(if is_running { theme.text } else { dim })
                            .child(SharedString::from(summary_text)),
                    )
                    .child(div().flex_none().font_family(mono_font.clone()).text_color(dim).child(SharedString::from(metrics)))
                    .children(now_badge)
                    .children(actions);
                named(row, move || format!("chat-subagent-row-{id_for_row}"))
            }));
        named(list, || "chat-subagents-roster".to_string())
    });

    div()
        .w_full()
        .min_w_0()
        .mb(px(S1))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(ROUND))
        .bg(field_ground(theme))
        .border_1()
        .border_color(theme.card_border)
        .child(head)
        .children(roster_body)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    fn dark() -> Theme {
        Theme::new(Appearance::Dark)
    }

    #[test]
    fn the_bar_is_lit_while_a_tool_is_at_work_and_when_it_failed_and_goes_out_when_it_ended_well() {
        let theme = dark();
        let at_work = physics(ToolState::Running, Some(MS(40)), None, false, true, theme);
        assert_eq!(at_work.stripe, Stripe::Lit(theme.accent));
        let failed = physics(ToolState::Failed, Some(MS(900)), Some(MS(10_000)), false, true, theme);
        assert_eq!(failed.stripe, Stripe::Lit(theme.danger), "a failure keeps its red bar for good");
        // It ended well a moment ago: the bar is going. Long ago, or never seen at work: there is none.
        assert_eq!(physics(ToolState::Done, Some(MS(3_000)), Some(MS(100)), false, true, theme).stripe, Stripe::Going(theme.accent));
        assert_eq!(physics(ToolState::Done, Some(MS(3_000)), Some(RETRACT), false, true, theme).stripe, Stripe::None);
        assert_eq!(physics(ToolState::Done, Some(MS(3_000)), Some(MS(60_000)), false, true, theme).stripe, Stripe::None);
        assert_eq!(physics(ToolState::Done, None, None, false, true, theme).stripe, Stripe::None);
        // Where motion is not wanted a bar that is going is already gone, and a tool that was stopped has none.
        assert_eq!(physics(ToolState::Done, Some(MS(3_000)), Some(MS(100)), false, false, theme).stripe, Stripe::None);
        assert_eq!(physics(ToolState::Stopped, Some(MS(3_000)), Some(MS(100)), false, true, theme).stripe, Stripe::None);
    }

    #[test]
    fn a_card_is_washed_while_its_tool_is_at_work_and_framed_while_it_is_at_work_or_open() {
        let theme = dark();
        let at_work = physics(ToolState::Running, None, None, false, true, theme);
        assert!(at_work.wash && at_work.frame);
        let open = physics(ToolState::Done, Some(MS(3_000)), Some(MS(60_000)), true, true, theme);
        assert!(!open.wash && open.frame, "an open card has its hairline and no wash");
        let shut = physics(ToolState::Done, Some(MS(3_000)), Some(MS(60_000)), false, true, theme);
        assert!(!shut.wash && !shut.frame, "a shut card that is done is plain");
        let failed = physics(ToolState::Failed, Some(MS(3_000)), Some(MS(60_000)), false, true, theme);
        assert!(!failed.wash && !failed.frame);
        assert!(backdrop(shut, theme).is_none() && backdrop(at_work, theme).is_some() && backdrop(open, theme).is_some());
    }

    #[test]
    fn a_row_that_was_done_in_under_a_second_is_quiet_and_no_other_is() {
        let theme = dark();
        let quiet = |state, took| physics(state, took, Some(MS(60_000)), false, true, theme).quiet;
        assert!(quiet(ToolState::Done, Some(MS(0))));
        assert!(quiet(ToolState::Done, Some(MS(999))));
        assert!(!quiet(ToolState::Done, Some(FAST)), "a second is not quick");
        assert!(!quiet(ToolState::Done, Some(MS(4_200))));
        assert!(!quiet(ToolState::Done, None), "a tool nobody saw at work has nothing to be quiet about");
        assert!(!quiet(ToolState::Running, Some(MS(10))), "a tool at work is not done");
        assert!(!quiet(ToolState::Failed, Some(MS(10))), "a failure is not quiet");
        assert!(!quiet(ToolState::Stopped, Some(MS(10))));
    }

    #[test]
    fn what_a_quick_row_says_is_wrapped_to_be_dim_and_the_others_are_left_as_they_are() {
        let group: SharedString = "tool-row-1".into();
        let item = || div().child("<1 s").into_any_element();
        assert_eq!(meta(vec![item(), item()], false, &group).len(), 2, "a row that is not quiet keeps its items as they are");
        assert_eq!(meta(vec![item(), item()], true, &group).len(), 1, "a quiet row has them in one dim wrapper");
        assert!(meta(Vec::new(), true, &group).is_empty(), "a quiet row with nothing to say adds nothing (not even a gap)");
    }
}
