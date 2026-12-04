//! The findings of a Thread's reviews, as they stand in the review over the panes. A finding is a card between the lines of the file it names, under the line it is about, whatever kind of line
//! that is (put in, taken out or the same); one about a file that only moved, or about a line that no line of the change is near, stands at the head of the file's card. What a finding is, and how one is
//! read out of a reviewer's answer, is `chat_ui::reviewer`; here are which Threads' findings stand in the list, on which card each stands, when a card has to be measured again, and the card itself
//! with its three buttons.
//!
//! Nothing here asks a reviewer for anything: the findings are what the reviews that the person asked for already said.

use super::pile::{Of, Pile};
use super::*;
use crate::chat_ui::reviewer::{Rate, Stand, Standing, code_spans, file_of, stand_on};
use crate::design::Surface as _;
use gpui_kit::{App, HighlightStyle, StyledText};

/// A finding that stands in the list: the card of the file it names, which one it is in the order of the list (the number its buttons are named by), the Thread that holds the review it
/// was read from, and the finding with what was done to it.
#[derive(Clone)]
pub(in crate::workspace) struct Placed {
    pub(in crate::workspace) card: usize,
    pub(in crate::workspace) n: usize,
    pub(in crate::workspace) chat: Entity<ChatView>,
    pub(in crate::workspace) standing: Standing,
}

/// Where the findings of one card stand once its change is known.
pub(in crate::workspace) struct Stands {
    /// At the head of the card: under its title, over the first piece.
    pub(in crate::workspace) head: Vec<Placed>,
    /// Under a line of the change: the piece, the line of it, and the finding. In the order of the lines.
    pub(in crate::workspace) lines: Vec<(usize, usize, Placed)>,
}

/// Where each of the lines that findings name stands in `shown`: on a line of it, or at the head when the change is not known (a card that says only words, one that was viewed and stands
/// as one line, a submodule).
pub(in crate::workspace) fn stands_of(lines: &[usize], shown: Option<&diff::Diff>) -> Vec<Stand> {
    lines.iter().map(|line| shown.map_or(Stand::Head, |diff| stand_on(diff, *line))).collect()
}

/// The findings of a card, sorted into those at its head and those under a line.
pub(in crate::workspace) fn stands(placed: Vec<Placed>, shown: Option<&diff::Diff>) -> Stands {
    let lines: Vec<usize> = placed.iter().map(|one| one.standing.finding.line).collect();
    let mut out = Stands { head: Vec::new(), lines: Vec::new() };
    for (one, stand) in placed.into_iter().zip(stands_of(&lines, shown)) {
        match stand {
            Stand::On { hunk, line } => out.lines.push((hunk, line, one)),
            Stand::Head => out.head.push(one),
        }
    }
    out.lines.sort_by_key(|(hunk, line, one)| (*hunk, *line, one.n));
    out
}

/// What a card has of the findings, as one number: a card whose number changed is measured again, for a card that gained or lost a finding is taller or shorter than it was.
fn sign_of(placed: &[Placed], card: usize) -> u64 {
    placed.iter().filter(|one| one.card == card).fold(0u64, |sign, one| {
        let rate: u64 = match one.standing.rate {
            None => 0,
            Some(Rate::Up) => 1,
            Some(Rate::Down) => 2,
        };
        sign.wrapping_mul(1_099_511_628_211).wrapping_add(one.standing.finding.key() ^ (u64::from(one.standing.sent) << 1) ^ (rate << 2) ^ 1)
    })
}

impl Workspace {
    /// Makes the list of the findings that stand in `pile` again, once for each frame: the findings of the reviews of every Thread of the window that works in the folder of the review, each on the
    /// card of the file that it names, in the order of the cards and of the lines. It costs nothing where no review was asked, and a card whose findings changed is measured again by the list.
    pub(in crate::workspace) fn pile_findings_sync(&self, pile: &Pile, cx: &App) {
        let mut placed: Vec<Placed> = Vec::new();
        if pile.of == Of::Changes {
            let paths: Vec<String> = pile.entries.iter().map(|entry| entry.path.clone()).collect();
            let root = pile.root.display().to_string();
            for pane in self.panes.values() {
                let Some(chat) = pane.chat.as_ref() else { continue };
                for standing in chat.read(cx).standing_findings(&pile.root, cx) {
                    if let Some(card) = file_of(&paths, &standing.finding.path, &root) {
                        placed.push(Placed { card, n: 0, chat: chat.clone(), standing });
                    }
                }
            }
        }
        placed.sort_by_key(|one| (one.card, one.standing.finding.line));
        for (n, one) in placed.iter_mut().enumerate() {
            one.n = n;
        }
        let mut before = pile.found.borrow_mut();
        before.resize(pile.entries.len(), 0);
        for (card, was) in before.iter_mut().enumerate() {
            let now = sign_of(&placed, card);
            if *was != now {
                *was = now;
                pile.list.remeasure_items(card..card + 1);
            }
        }
        drop(before);
        *pile.findings.borrow_mut() = placed;
    }

    /// The findings that stand on card `ix` of the list.
    pub(in crate::workspace) fn card_findings(&self, ix: usize) -> Vec<Placed> {
        self.files.card.pile.as_ref().map(|pile| pile.findings.borrow().iter().filter(|one| one.card == ix).cloned().collect()).unwrap_or_default()
    }

    /// The agent of the Thread is told to fix what the finding says: its file, its line and its words, as the person's message in the Thread that asked for the review.
    pub(super) fn finding_fix(&mut self, placed: &Placed, cx: &mut Context<Self>) {
        let (turn, finding) = (placed.standing.turn, placed.standing.finding.clone());
        placed.chat.update(cx, |chat, cx| {
            chat.finding_fix(turn, &finding, cx);
        });
        self.finding_changed(placed.card, cx);
    }

    /// The finding is put away: the card folds away, and the review keeps that.
    pub(super) fn finding_dismiss(&mut self, placed: &Placed, cx: &mut Context<Self>) {
        let (turn, key) = (placed.standing.turn, placed.standing.finding.key());
        placed.chat.update(cx, |chat, cx| chat.finding_put_away(turn, key, cx));
        self.finding_changed(placed.card, cx);
    }

    /// The finding is rated. This stays on this computer.
    pub(super) fn finding_rate(&mut self, placed: &Placed, rate: Rate, cx: &mut Context<Self>) {
        let (turn, key) = (placed.standing.turn, placed.standing.finding.key());
        placed.chat.update(cx, |chat, cx| chat.finding_rated(turn, key, rate, cx));
        self.finding_changed(placed.card, cx);
    }

    /// What stands on a card changed: it is measured again and the window is drawn.
    fn finding_changed(&mut self, card: usize, cx: &mut Context<Self>) {
        if let Some(pile) = self.files.card.pile.as_ref() {
            pile.list.remeasure_items(card..card + 1);
        }
        cx.notify();
    }

    /// The rows of the findings of one card that stand at its head, as one block.
    pub(in crate::workspace) fn finding_head_block(&self, head: &[Placed], cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div().flex_none().w_full().flex().flex_col().pb(px(4.0)).children(head.iter().map(|one| self.finding_row(one, cx))).into_any_element()
    }

    /// One finding as a card under the line it is about: who found it and where, what it says, and its buttons. `Fix with Agent` tells the agent of the Thread, `Dismiss` puts the finding away
    /// and the thumbs say whether it helped. The card is neutral like a note's: that the agent was told shows as a dot and words in the head.
    pub(in crate::workspace) fn finding_row(&self, placed: &Placed, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let n = placed.n;
        let Standing { who, to, finding, rate, sent, .. } = &placed.standing;
        let head = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(11.5))
            .children(sent.then(|| widgets::dot(theme.done, 6.0)))
            .child(div().flex_none().font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(who.clone())))
            .child(div().flex_none().text_color(theme.text_faint).child(SharedString::from(tr_f!("line {number}", number = finding.line))))
            .children(sent.then(|| div().min_w_0().truncate().text_color(theme.ok).child(SharedString::from(tr_f!("told to {who}", who = to)))));
        // What the reviewer put between backticks is code: it stands as a chip a little darker than the card, as the Thread sets it, with the marks themselves left out.
        let (words, spans) = code_spans(&finding.text);
        let chip = HighlightStyle { color: Some(theme.text), background_color: Some(crate::theme::mix(theme.card, theme.text, 0.12)), ..Default::default() };
        let runs: Vec<(std::ops::Range<usize>, HighlightStyle)> = spans.into_iter().map(|span| (span, chip)).collect();
        let body = div().w_full().min_w_0().text_size(px(12.5)).text_color(theme.text).child(StyledText::new(SharedString::from(words)).with_highlights(runs));
        let fix = {
            let placed = placed.clone();
            small_button(("peek-finding-fix", n), tr!("Fix with Agent"), !*sent, theme)
                .tooltip(widgets::tip(tr!("Send this to the agent as your message"), None, None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.finding_fix(&placed, cx)))
        };
        let dismiss = {
            let placed = placed.clone();
            small_button(("peek-finding-dismiss", n), tr!("Dismiss"), false, theme)
                .tooltip(widgets::tip(tr!("Put this finding away"), None, None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.finding_dismiss(&placed, cx)))
        };
        let up = {
            let placed = placed.clone();
            controls::small_button(("peek-finding-up", n), assets::THUMBS_UP, theme)
                .selected(*rate == Some(Rate::Up))
                .tip(tr!("This helped"), None)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.finding_rate(&placed, Rate::Up, cx)))
        };
        let down = {
            let placed = placed.clone();
            controls::small_button(("peek-finding-down", n), assets::THUMBS_DOWN, theme)
                .selected(*rate == Some(Rate::Down))
                .tip(tr!("This did not help: it is put away"), None)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.finding_rate(&placed, Rate::Down, cx)))
        };
        let foot = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(probe::named(fix, move || format!("peek-finding-fix-{n}")))
            .child(probe::named(dismiss, move || format!("peek-finding-dismiss-{n}")))
            .child(div().flex_1())
            .child(probe::named(up, move || format!("peek-finding-up-{n}")))
            .child(probe::named(down, move || format!("peek-finding-down-{n}")));
        let card = div()
            .flex_none()
            .w_full()
            .pl(px(UNDER_TEXT))
            .pr(px(14.0))
            .py(px(3.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .px(px(12.0))
                    .py(px(8.0))
                    .shaped(Form::Control)
                    .bg(theme.card)
                    // The one rim token, mixed into the card's own fill: no alpha is laid over the box (`look_rules::one_rounding_tests`).
                    .edged(theme.outline_of(theme.card))
                    .child(head)
                    .child(body)
                    .child(foot),
            );
        probe::named(card, move || format!("peek-finding-{n}")).into_any_element()
    }
}
