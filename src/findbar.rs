//! The find bar: a small card in the corner of a pane that looks for text in
//! what the pane shows and in its history.
//!
//! Matches are lit up in the pane and one of them is the current one. Enter
//! goes on to an older match, Shift-Enter to a newer one, the way scrolling
//! back through a terminal's history goes; the newest is where it starts, as
//! that is usually the one wanted.

use crate::assets;
use crate::field::{Field, FieldEvent};
use crate::search::{self, Match};
use crate::terminal::Terminal;
use crate::theme::Theme;
use alacritty_terminal::grid::Dimensions as _;
use crate::scale::px;
use gpui_kit::{
    AppContext as _, BoxShadow, ClickEvent, Context, Entity, EventEmitter, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Subscription, Task, Window, div, point, svg,
};
use std::time::Duration;

/// How long the output has to pause before the matches are looked for again.
const SETTLE: Duration = Duration::from_millis(150);
/// The rows at the top of the pane that the bar covers.
const COVERED: i32 = 3;

pub enum FindEvent {
    /// The bar was dismissed.
    Close,
    /// The matches or the current one are different: the pane shows them.
    Changed,
}

impl EventEmitter<FindEvent> for FindBar {}

pub struct FindBar {
    terminal: Entity<Terminal>,
    field: Entity<Field>,
    theme: Theme,
    /// What the matches below were looked for.
    query: String,
    matches: Vec<Match>,
    /// There were more matches than are kept.
    truncated: bool,
    current: Option<usize>,
    /// Where the current match is, counted from the top of the history, so
    /// that after more output it is still the same text.
    anchor: Option<(i32, usize)>,
    refresh: Option<Task<()>>,
    /// How long the last search took: a long history is looked through less
    /// often while output keeps coming.
    cost: Duration,
    _subscriptions: Vec<Subscription>,
}

impl FindBar {
    pub fn new(
        terminal: Entity<Terminal>,
        theme: Theme,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            let mut field = Field::new("Find in this pane", theme, 13.5, window, cx);
            field.preset(query, window, cx);
            field
        });
        let subscriptions = vec![
            cx.subscribe(&field, |this, _, _: &FieldEvent, cx| this.query_changed(cx)),
            cx.observe(&terminal, |this, _, cx| this.output_changed(cx)),
        ];
        let mut bar = FindBar {
            terminal,
            field,
            theme,
            query: query.to_string(),
            matches: Vec::new(),
            truncated: false,
            current: None,
            anchor: None,
            refresh: None,
            cost: Duration::ZERO,
            _subscriptions: subscriptions,
        };
        bar.focus(window, cx);
        bar.search(true, cx);
        bar
    }

    /// Moves the keyboard here, with the old query selected so that typing
    /// replaces it.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus: FocusHandle = self.field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.field.update(cx, |field, cx| field.select_all(window, cx));
    }

    pub fn has_focus(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.field.read(cx).focus.is_focused(window)
    }

    /// Types into the query, as the input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    /// What the bar says, as the test harness reads it: what is looked for, and where among the matches it is.
    pub fn describe(&self) -> String {
        format!("{:?} {}", self.query, self.label())
    }

    pub fn matches(&self) -> &[Match] {
        &self.matches
    }

    pub fn current(&self) -> Option<usize> {
        self.current
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.field.update(cx, |field, cx| field.set_theme(theme, cx));
        cx.notify();
    }

    fn query_changed(&mut self, cx: &mut Context<Self>) {
        let query = self.field.read(cx).text().to_string();
        if query == self.query {
            return;
        }
        self.query = query;
        self.search(true, cx);
    }

    /// The program printed something, or the pane changed size: what was
    /// found may no longer be where it was.
    fn output_changed(&mut self, cx: &mut Context<Self>) {
        if self.query.is_empty() || self.refresh.is_some() {
            return;
        }
        // Searching takes at most a sixth of the time.
        let wait = SETTLE.max(self.cost * 6);
        self.refresh = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| {
                this.refresh = None;
                this.search(false, cx);
            });
        }));
    }

    /// Looks for the query again. The current match stays on the same text
    /// where it can; with none yet, it is the newest.
    fn search(&mut self, reveal: bool, cx: &mut Context<Self>) {
        let started = std::time::Instant::now();
        let term = self.terminal.read(cx).term.clone();
        let mut term = term.lock();
        let history = term.grid().history_size();
        let search::Found { matches, truncated } = search::find_all(&term, &self.query, search::LIMIT);

        let current = if matches.is_empty() {
            None
        } else if let Some(anchor) = self.anchor {
            let before = matches.partition_point(|found| search::absolute(found.start, history) <= anchor);
            Some(before.saturating_sub(1))
        } else {
            Some(matches.len() - 1)
        };
        if let Some(found) = current.map(|index| matches[index]) {
            self.anchor = Some(search::absolute(found.start, history));
            if reveal {
                search::reveal(&mut term, found.start, COVERED);
            }
        }
        drop(term);
        self.cost = started.elapsed();

        self.truncated = truncated;
        self.matches = matches;
        self.current = current;
        cx.emit(FindEvent::Changed);
        cx.notify();
    }

    /// Goes to the next match, toward older text or toward newer, wrapping
    /// around at the ends.
    pub fn step(&mut self, older: bool, cx: &mut Context<Self>) {
        let count = self.matches.len();
        if count == 0 {
            return;
        }
        let next = match self.current {
            None => count - 1,
            Some(index) if older => (index + count - 1) % count,
            Some(index) => (index + 1) % count,
        };
        let found = self.matches[next];
        {
            let term = self.terminal.read(cx).term.clone();
            let mut term = term.lock();
            let history = term.grid().history_size();
            self.anchor = Some(search::absolute(found.start, history));
            search::reveal(&mut term, found.start, COVERED);
        }
        self.current = Some(next);
        cx.emit(FindEvent::Changed);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = &keystroke.modifiers;
        match keystroke.key.as_str() {
            "escape" => cx.emit(FindEvent::Close),
            "enter" => self.step(!modifiers.shift, cx),
            "up" => self.step(true, cx),
            "down" => self.step(false, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn label(&self) -> SharedString {
        if self.query.is_empty() {
            return SharedString::default();
        }
        match self.current {
            None => "No results".into(),
            Some(index) => format!(
                "{}/{}{}",
                index + 1,
                self.matches.len(),
                if self.truncated { "+" } else { "" }
            )
            .into(),
        }
    }
}

fn button(id: &'static str, icon: &'static str, theme: Theme) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .size(px(24.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
        .child(svg().path(icon).size(px(crate::controls::ICON)).flex_none().text_color(theme.text_dim))
}

impl Render for FindBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let nothing = !self.query.is_empty() && self.current.is_none();
        div()
            .id("find-bar")
            .key_context("Find")
            .absolute()
            .top(px(0.0))
            .right(px(6.0))
            .w(px(380.0))
            .max_w(gpui_kit::relative(0.92))
            .h(px(40.0))
            .pl(px(13.0))
            .pr(px(8.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            // Clicks on the bar are not clicks on the terminal under it.
            .occlude()
            .rounded(px(crate::design::R_CONTROL))
            .bg(theme.overlay)
            .border_1()
            .border_color(theme.overlay_border)
            .shadow(vec![BoxShadow {
                color: gpui_kit::black().opacity(0.16),
                offset: point(px(0.0), px(6.0)),
                blur_radius: px(20.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .on_key_down(cx.listener(Self::key_down))
            .child(
                svg()
                    .path(assets::SEARCH)
                    .size(px(crate::controls::ICON))
                    .flex_none()
                    .text_color(theme.text_faint),
            )
            .child(div().flex_1().min_w_0().child(self.field.clone()))
            .child(
                div()
                    .flex_none()
                    .text_size(px(11.5))
                    .text_color(if nothing { theme.danger } else { theme.text_faint })
                    .child(self.label()),
            )
            .child(
                button("find-older", assets::CHEVRON_UP, theme).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| this.step(true, cx),
                )),
            )
            .child(
                button("find-newer", assets::CHEVRON_DOWN, theme).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| this.step(false, cx),
                )),
            )
            .child(
                button("find-close", assets::CLOSE, theme)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(FindEvent::Close))),
            )
    }
}
