//! The feed over the field of a manager's chat: a card of the roster's own kind (`family_bar`) with a head that says how the panes that the
//! manager started stand (`2 working, 1 needs you`) and a line for each of the last things they did, newest first (started, finished in 4m,
//! waiting for you, failed, ended), each with its way to the pane (Open). What the lines are, and what each pane is called, is the window's to
//! say (`family::FeedSource`): the chat knows no panes. It draws what it is told and tells the window what the person pressed
//! (`ChatEvent::FamilyOpen`, the same as the roster's Open).

use super::family_bar::word_button;
use super::*;
use crate::family::{self, FeedSource};
use crate::manager::{Feed, Line, times_words};
use crate::probe::forget_exact;
use crate::wire::FeedKind;

/// How tall a line is, whether it has its Open or not (the button is 22 pt: a line without it stood shorter and the list was uneven).
const LINE: f32 = 22.0;
/// How wide the cell of Open is (the button measured 42 pt at 11 pt type).
const OPEN_WIDTH: f32 = 42.0;
/// How tall the list is at most before it scrolls: six lines of it fit, a gap between them and the padding above and under.
const MOST_HEIGHT: f32 = 6.0 * LINE + 5.0 * S1 + 2.0 * S2;

/// What the chat keeps of the strip between frames.
#[derive(Default)]
pub(super) struct Strip {
    /// What the window tells of the panes that the manager started and what they did.
    source: Option<FeedSource>,
    /// Whether the person shut the list under the head. It stands open until then.
    shut: bool,
    /// How many lines were drawn the last time, to forget the names of the lines that went.
    drawn: usize,
}

impl ChatView {
    /// What the strip lists is given by the window, which knows the panes and whether this one is a manager.
    pub fn set_feed_source(&mut self, source: FeedSource) {
        self.feed.source = Some(source);
    }

    fn toggle_feed(&mut self, cx: &mut Context<Self>) {
        self.feed.shut = !self.feed.shut;
        cx.notify();
    }

    /// What the strip says, in words, for the `chat` step of a script: how the panes stand (the head), whether the list stands open, and a
    /// row for each line it lists. Nothing when the strip is not drawn.
    pub fn feed_describe(&self, cx: &gpui_kit::App) -> Vec<String> {
        let feed = self.feed.source.as_ref().map(|source| source(cx)).unwrap_or_default();
        // A question that the chat asks is the one card over the field: the strip gives way to it (see `calm` where the field is built).
        if !feed.is_empty() && self.terminal.read(cx).chat().is_some_and(|log| log.asked().is_some()) {
            return vec!["chat feed: put away while the chat asks".to_string()];
        }
        let mut out = feed.describe("chat feed", feed.lines.len());
        if !out.is_empty() {
            out.insert(1, format!("chat feed list: {}", if !self.feed.shut && !feed.lines.is_empty() { "open" } else { "shut" }));
        }
        out
    }

    /// The strip over the field: how the panes that this chat's agent started stand and what they did lately. Nothing when the agent is no
    /// manager, or when its panes have done nothing yet.
    pub(super) fn feed_bar(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let feed = self.feed.source.as_ref().map(|source| source(cx)).unwrap_or_default();
        let open = !self.feed.shut && !feed.lines.is_empty();
        let drawn = if open { feed.lines.len() } else { 0 };
        for gone in drawn..self.feed.drawn {
            names(gone).iter().for_each(|name| forget_exact(name));
        }
        self.feed.drawn = drawn;
        if feed.is_empty() {
            forget_named("chat-feed-");
            return None;
        }
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let rows = open.then(|| {
            let list = div()
                .id("chat-feed-list")
                .w_full()
                .max_h(px(MOST_HEIGHT))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(S1))
                .px(px(S3))
                .py(px(S2))
                .children(feed.lines.iter().enumerate().map(|(ix, line)| line_row(ix, line, theme, &view)));
            named(list, || "chat-feed-list".to_string())
        });
        let head = head_of(&feed, open, theme, &view);
        // A card of the roster's tone and radius: the head and the list are of one tone, so a line of one point stands between them.
        Some(
            named(div(), || "chat-feed-card".to_string())
                .w_full()
                .min_w_0()
                .mb(px(S1))
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(px(design::R_PANEL))
                .bg(field_ground(theme))
                .child(head)
                .children(rows.is_some().then(|| dock_divider(theme)))
                .children(rows)
                .into_any_element(),
        )
    }
}

/// The names of the controls of one line, which a script clicks: the lines are counted from the newest, which is the first.
fn names(ix: usize) -> [String; 2] {
    ["row", "open"].map(|what| format!("chat-feed-{what}-{ix}"))
}

/// The head: a crown, how the panes stand, and the chevron that opens or shuts the list.
fn head_of(feed: &Feed, open: bool, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let toggle = view.clone();
    let dim = dim(theme);
    let (ink, lead) = if feed.count.asking > 0 {
        (legible(theme.waiting, theme), theme.waiting)
    } else if feed.count.failed > 0 {
        (legible(theme.danger, theme), theme.danger)
    } else {
        (theme.text, dim)
    };
    let listed = !feed.lines.is_empty();
    let head = div()
        .id("chat-feed-pill")
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S1 + 2.0))
        .when(listed, |this| {
            this.cursor_pointer().hover(|style| style.bg(theme.pill_hover)).on_click(move |_: &ClickEvent, _, cx| {
                toggle.update(cx, |this, cx| this.toggle_feed(cx)).ok();
            })
        })
        .child(glyph(assets::CROWN, 12.0, lead))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(META))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink)
                .child(SharedString::from(format!("Feed \u{b7} {}", feed.count.words()))),
        )
        .child(div().flex_1())
        .when(listed, |this| this.child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_UP }, 12.0, theme.text_faint)));
    named(head, || "chat-feed-pill".to_string()).into_any_element()
}

/// The line of one thing that a pane did: a dot in the colour of what it became, its name, what happened, how many times when it did it
/// again and again, how long ago, and Open (a line of a pane that is gone has none). What the pane asked or why it failed is what the line
/// says when it is rested on.
fn line_row(ix: usize, line: &Line, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let pane = line.pane;
    let dim = dim(theme);
    let tone = crate::rail_ui::tone(family::feed_look(line.kind), &theme);
    // What a pane that is gone once asked or failed is history: nothing in the colour of what wants the person.
    let words_ink = match line.kind {
        FeedKind::Waiting if line.there => legible(theme.waiting, theme),
        FeedKind::Failed if line.there => legible(theme.danger, theme),
        _ => dim,
    };
    let go = view.clone();
    let open = line.there.then(|| {
        word_button("chat-feed-open", ix as u32, "Open", legible(theme.accent, theme), theme.accent.opacity(0.6), theme, move |_, cx| {
            go.update(cx, |_, cx| cx.emit(ChatEvent::FamilyOpen(pane))).ok();
        })
    });
    let row = div()
        .id(("chat-feed-row", ix))
        .w_full()
        .h(px(LINE))
        .flex()
        .items_center()
        .gap(px(S2))
        .text_size(px(META))
        .when_some(line.said.clone(), |row, said| row.tooltip(widgets::tip_with(line.words.clone(), said, theme)))
        .child(div().w(px(14.0)).flex_none().flex().items_center().justify_center().child(widgets::dot(tone, 6.0)))
        .child(
            div()
                .flex_none()
                .max_w(px(200.0))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if line.there { theme.text } else { dim })
                .child(SharedString::from(line.name.clone())),
        )
        .child(div().flex_1().min_w_0().truncate().text_color(words_ink).child(SharedString::from(line.words.clone())))
        // A run that was folded says how many it was (`\u{d7}25`), the how-long-ago after it is the newest of them.
        .children(times_words(line.times).map(|times| div().flex_none().text_color(dim).child(SharedString::from(times))))
        .child(div().flex_none().text_color(dim).child(SharedString::from(line.ago.clone())))
        // A cell as wide as Open, empty for a pane that is gone: the how-long-ago of every line then ends at the same place.
        .child(div().flex_none().w(px(OPEN_WIDTH)).flex().justify_end().children(open));
    named(row, move || names(ix)[0].clone()).into_any_element()
}
