//! The card of what a turn did in git (`b2072`, N17, the sketch `sketch_N17_git_card`): under the turn's `2 Files Changed` card, in the one card of the Thread
//! (`thread_card::ThreadCard`, so its frame, its pitch and its quiet words are the card's): a head that says `Committed 3f9a2c1 · 4 files +133 −1` with `Copy hash`
//! and `View commit` at its right, a quiet row with the subject of each commit, and, once the branch has a pull request whose head is one of these commits, one
//! row for it (`#37 Fix the parser span`, its state in a word of its colour). A push of the window's own that is refused reads `Push rejected` in the warm word of a
//! state, under the rows, and while it runs one quiet line says so. What the card says is `chat::GitCard`, made by the window from git's own log; this file only
//! draws it and says what a press asks (`ChatEvent::GitCard`).

use super::thread_card::{self, Head, Row, Seat, ThreadCard};
use super::*;
use crate::chat::{GitCard, GitRow, PullState};

/// What a press on the card asks of the window.
#[derive(Clone, Debug)]
pub enum GitAct {
    /// The hash of the newest commit goes to the clipboard.
    CopyHash(String),
    /// The Branch view, where the commits of the branch are: in the panel, or as a popover from where the press was.
    ViewCommit(gpui_kit::Bounds<gpui_kit::Pixels>),
    /// The pull request's page.
    OpenPull(String),
}

/// How many commits the card has a row for: a turn that made more says how many more (`GitCard::turn.more` counts those that git's log had and the card did not read).
const MOST_ROWS: usize = 3;

/// `2 files`, `1 file`.
pub(super) fn files_words(files: usize) -> String {
    tr_n!(files, "{n} file", "{n} files")
}

/// The word that says how a pull request stands.
pub(super) fn pull_word(state: PullState) -> &'static str {
    match state {
        PullState::Open => tr!("open"),
        PullState::Draft => tr!("draft"),
        PullState::Merged => tr!("merged"),
        PullState::Closed => tr!("closed"),
    }
}

/// The colour of the pull request's ring: a pull request that is open or merged is the green of a thing that stands, and a draft and a closed one are the quiet
/// grey (his decision on a draft's dot). They are the tokens of dots, so they are never a word's ink (`pull_ink`).
pub(super) fn pull_ring(state: PullState, theme: Theme) -> gpui_kit::Hsla {
    match state {
        PullState::Open | PullState::Merged => theme.done,
        PullState::Draft | PullState::Closed => theme.text_faint,
    }
}

/// The ink of the word that says how a pull request stands: `ok` for one that stands, the quiet ink for a draft and a closed one; fitted to the card's ground.
fn pull_ink(state: PullState, seat: Seat, theme: Theme) -> gpui_kit::Hsla {
    match state {
        PullState::Open | PullState::Merged => legible_on(theme.ok, seat.ground(theme), theme),
        PullState::Draft | PullState::Closed => dim(theme),
    }
}

/// The title of the head: `Committed`, with the hash beside it in the count where it is one commit, and `Committed 3 commits` where there are more.
pub(super) fn title(card: &GitCard) -> String {
    match card.turn.commits.len() + card.turn.more {
        0 | 1 => tr!("Committed").to_string(),
        commits => tr_n!(commits, "Committed {n} commit", "Committed {n} commits"),
    }
}

/// A line of the card that is not a row of it: a word of a state, in the card's own column and at the pitch of its rows.
fn line(words: String, ink: gpui_kit::Hsla) -> Div {
    div().w_full().min_h(px(thread_card::ROW)).px(px(thread_card::SIDE)).flex().items_center().text_size(px(thread_card::FIGURE)).line_height(px(thread_card::LINE)).text_color(ink).child(SharedString::from(words))
}

/// The card of what a turn did, as the row `ix` of the Thread.
fn turn_row(ix: usize, card: &GitCard, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let seat = Seat::Thread;
    let dim = dim(theme);
    let total = card.turn.commits.len() + card.turn.more;
    let newest = card.newest();
    let oid = newest.map(|made| made.oid.clone()).unwrap_or_default();
    let stop_of = |name: &str| view.read_with(cx, |this, cx| this.stop_handle(name, cx)).unwrap_or_else(|_| cx.focus_handle());

    // The head: the hash (of the one commit) and what the commits changed beside the title, and the two quiet words at the right, the main one last.
    let hash = newest.filter(|_| total <= 1).map(|made| made.short.clone());
    let count = div()
        .flex()
        .items_center()
        .gap(px(thread_card::GAP))
        .children(hash.map(|short| div().flex_none().font_family(mono.clone()).text_size(px(thread_card::FIGURE)).text_color(dim).child(SharedString::from(short))))
        .child(div().flex_none().text_size(px(thread_card::FIGURE)).text_color(dim).child(SharedString::from(files_words(card.turn.files))))
        .child(thread_card::figures((card.turn.added, card.turn.removed), seat, theme, mono));
    let (copy_view, show_view) = (view.clone(), view.clone());
    let copy = named(
        thread_card::action(("git-copy", ix), format!("chat-turn-git-copy-{ix}"), tr!("Copy hash"), dim).on_click(move |_: &ClickEvent, _, cx| {
            let oid = oid.clone();
            copy_view.update(cx, |_, cx| cx.emit(ChatEvent::GitCard(GitAct::CopyHash(oid)))).ok();
        }),
        move || format!("chat-turn-git-copy-{ix}"),
    )
    .into_any_element();
    let show = named(
        thread_card::action(("git-view", ix), format!("chat-turn-git-view-{ix}"), if total > 1 { tr!("View commits") } else { tr!("View commit") }, theme.text).on_click(move |event: &ClickEvent, _, cx| {
            let from = gpui_kit::Bounds::new(event.position(), gpui_kit::size(px(0.0), px(0.0)));
            show_view.update(cx, |_, cx| cx.emit(ChatEvent::GitCard(GitAct::ViewCommit(from)))).ok();
        }),
        move || format!("chat-turn-git-view-{ix}"),
    )
    .into_any_element();
    let head = Head::new(("git", ix), title(card))
        .sign(glyph(assets::CHECK, crate::controls::ICON_SMALL, legible_on(theme.ok, seat.ground(theme), theme)))
        .count(named(count, move || format!("chat-turn-git-counts-{ix}")))
        .actions([copy, show])
        .mark(format!("chat-turn-git-head-{ix}"));

    // The rows: the subject of each commit, quiet (with the hash at the right where there are several), what is left unlisted in words, and the pull request.
    let commits = card.turn.commits.iter().take(MOST_ROWS).enumerate().map(|(at, made)| {
        let row = Row::new(("git-commit", ix * 100 + at)).name(made.subject.clone()).quiet().mark(format!("chat-turn-git-commit-{ix}-{at}"));
        if total > 1 { row.figures(div().flex_none().font_family(mono.clone()).text_size(px(thread_card::FIGURE)).text_color(dim).child(SharedString::from(made.short.clone()))) } else { row }
    });
    let unlisted = total.saturating_sub(MOST_ROWS.min(card.turn.commits.len()));
    let rest = (unlisted > 0).then(|| Row::new(("git-more", ix)).name(tr_n!(unlisted, "{n} more commit", "{n} more commits")).quiet().mark(format!("chat-turn-git-more-{ix}")));
    let pull = card.pull.as_ref().map(|pull| {
        let (url, press_view, name) = (pull.url.clone(), view.clone(), format!("chat-turn-git-pr-{ix}"));
        Row::new(("git-pr", ix))
            .sign(widgets::ring(100, 14.0, pull_ring(pull.state, theme)))
            .name(format!("#{} {}", pull.number, pull.title))
            .figures(div().flex_none().text_size(px(thread_card::FIGURE)).line_height(px(thread_card::LINE)).text_color(pull_ink(pull.state, seat, theme)).child(pull_word(pull.state)))
            .press(move |_: &ClickEvent, _, cx| {
                let url = url.clone();
                press_view.update(cx, |_, cx| cx.emit(ChatEvent::GitCard(GitAct::OpenPull(url)))).ok();
            })
            .stop(stop_of(&name), name.clone())
            .mark(name)
    });

    // What a push of the window's own said or is doing: a refused one in the warm word of a state, a running one in the quiet ink.
    let mut lines: Vec<AnyElement> = Vec::new();
    if card.pushing {
        lines.push(named(line(tr!("Pushing\u{2026}").to_string(), dim), move || format!("chat-turn-git-pushing-{ix}")).into_any_element());
    }
    if let Some(why) = &card.rejected {
        lines.push(named(line(tr_f!("Push rejected: {why}", why = why), legible_on(theme.warn, seat.ground(theme), theme)), move || format!("chat-turn-git-rejected-{ix}")).into_any_element());
    }

    ThreadCard::new(seat, theme).named(format!("chat-turn-git-card-{ix}")).head(head).rows(commits.chain(rest).chain(pull)).parts(lines).element()
}

/// A line of git, as the row `ix` of the Thread.
pub(super) fn draw(ix: usize, row: &GitRow, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let GitRow::Turn(card) = row;
    turn_row(ix, card, theme, mono, view, cx)
}


#[cfg(test)]
mod tests;
