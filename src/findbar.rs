//! The find bar: a small card in the corner of a pane that looks for text in
//! what the pane shows and in its history.
//!
//! Matches are lit up in the pane and one of them is the current one. Enter
//! goes on to an older match, Shift-Enter to a newer one, the way scrolling
//! back through a terminal's history goes; the newest is where it starts, as
//! that is usually the one wanted.

use crate::assets;
use crate::field::{Field, FieldEvent};
use crate::find_kit::{self, Bar, Switch};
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
use std::sync::OnceLock;
use std::time::Duration;
use crate::design::{Form, Shaped, Surface as _};

/// How long the output has to pause before the matches are looked for again.
const SETTLE: Duration = Duration::from_millis(150);
/// A search that took less than this is repeated at once: waiting for a pause would buy nothing.
const QUICK: Duration = Duration::from_millis(2);
/// The rows at the top of the pane that the bar covers.
const COVERED: i32 = 3;
/// The room round the parts of the bar, and between them: Rex Beta's bar for a pane has eight points of it.
const PAD: f32 = 8.0;
/// How big the round buttons of the bar are (the steps, the close, the one that empties the field).
const BUTTON: f32 = 24.0;
/// How wide the field is where its pane has room (Rex Beta's is 200 points; the bar is as wide as its parts are, not a fixed width).
const FIELD: f32 = 200.0;
/// How much room the count of matches keeps, so that the bar does not change its width as the count goes from nothing to "No results".
const COUNT: f32 = 62.0;
/// How high the bar is at the top of its pane (its parts, the room round them and its two edges): what else floats there (the selection's buttons) stands under it.
pub const HEIGHT: f32 = BUTTON + 2.0 * PAD + 2.0;

pub enum FindEvent {
    /// The bar was dismissed.
    Close,
    /// The matches or the current one are different: the pane shows them.
    Changed,
}

/// What the bar does when the program prints something or the pane changes size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Then {
    /// Nothing: there is no query, or a search is already waiting for the output to pause.
    Nothing,
    /// Look for the matches now.
    Now,
    /// Look for them when the output has paused for this long.
    After(Duration),
}

/// What to do about one chunk of output, given whether the bar looks at once, and how long its last search took.
fn then(query_empty: bool, waiting: bool, at_once: bool, cost: Duration) -> Then {
    if query_empty || waiting {
        return Then::Nothing;
    }
    if at_once || cost < QUICK {
        return Then::Now;
    }
    // Searching takes at most a sixth of the time.
    Then::After(SETTLE.max(cost * 6))
}

/// Whether the run is a script's (`CURSIO_SCRIPT`) and whether it asked for motion (`CURSIO_MOTION`), as `widgets::moves()` reads them.
fn run_facts() -> (bool, bool) {
    static FACTS: OnceLock<(bool, bool)> = OnceLock::new();
    *FACTS.get_or_init(|| {
        let scripted = std::env::var_os("CURSIO_SCRIPT").is_some();
        let wanted = crate::widgets::parse_motion_mode(std::env::var("CURSIO_MOTION").ok().as_deref()) != crate::widgets::MotionMode::Off;
        (scripted, wanted)
    })
}

/// Whether the matches are looked for at the moment the output comes, with no pause: in a script's run that did not ask for motion, where a
/// picture is taken a moment after a step and a search that waits would be a picture of the old matches. Not for a person whose system is set to
/// Reduce Motion: that asks for less animation, not for a walk through the whole history after every chunk of output (b313: the bar asked
/// `widgets::moves()`, which is false for them too).
fn at_once(scripted: bool, wanted: bool) -> bool {
    scripted && !wanted
}

/// The rows at the top of the pane that the bar covers: its own `COVERED`, and the rows of the band above it (`clear` points, in rows of `cell` points) where a head lies over the first rows.
fn covered_rows(clear: f32, cell: f32) -> i32 {
    COVERED + (clear.max(0.0) / cell.max(1.0)).ceil() as i32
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
    /// The query is a regular expression that does not parse.
    invalid: bool,
    /// How the query is read: the three switches of the bar (the kit's, as the Thread's bar has them), `Aa` (capitals count), `ab` (a match
    /// stands by itself) and `.*` (a regular expression).
    options: search::Options,
    current: Option<usize>,
    /// Where the current match is, counted from the top of the history, so
    /// that after more output it is still the same text.
    anchor: Option<(i32, usize)>,
    refresh: Option<Task<()>>,
    /// How long the last search took: a long history is looked through less
    /// often while output keeps coming.
    cost: Duration,
    /// How far under the top of the pane's body the bar begins: the band that a head lying over the body's first rows covers (`top_room::head_band`), which the bar stands under and not
    /// in. Nothing where the head keeps a room of its own.
    clear: f32,
    _subscriptions: Vec<Subscription>,
}

impl FindBar {
    pub fn new(
        terminal: Entity<Terminal>,
        theme: Theme,
        query: &str,
        options: search::Options,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            let mut field = Field::new(tr!("Find in scrollback"), theme, 13.0, window, cx);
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
            invalid: false,
            options,
            current: None,
            anchor: None,
            refresh: None,
            cost: Duration::ZERO,
            clear: 0.0,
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

    /// Tells the bar how far under the top of the body the pane's head reaches (the window says it in every frame that it draws the pane): the bar begins under it, and the rows that the
    /// bar covers are the rows of that band as well (`covered_rows`).
    pub fn set_clear(&mut self, clear: f32, cx: &mut Context<Self>) {
        if (self.clear - clear).abs() > 0.01 {
            self.clear = clear;
            cx.notify();
        }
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
        let options = self.options;
        format!(
            "{:?} {}{}{}{}",
            self.query,
            self.label(),
            if options.case { " case" } else { "" },
            if options.word { " word" } else { "" },
            if options.regex { " regex" } else { "" }
        )
    }

    pub fn matches(&self) -> &[Match] {
        &self.matches
    }

    pub fn current(&self) -> Option<usize> {
        self.current
    }

    /// How the query is read now: the pane keeps it for the next time the bar is opened.
    pub fn options(&self) -> search::Options {
        self.options
    }

    /// Turns a switch the other way and looks again; the current match stays on its text where it can. `Aa` tells capitals from small letters (or
    /// stops telling them), `ab` wants a match to stand by itself, `.*` reads the query as a regular expression, or as the letters it is.
    pub fn turn(&mut self, switch: Switch, cx: &mut Context<Self>) {
        self.options = switch.flipped(self.options);
        self.search(true, cx);
    }

    /// Empties the query, and the keyboard stays in the field to type another.
    pub fn empty(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.clear(window, cx));
        self.focus(window, cx);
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
        let (scripted, wanted) = run_facts();
        match then(self.query.is_empty(), self.refresh.is_some(), at_once(scripted, wanted), self.cost) {
            Then::Nothing => {}
            Then::Now => self.search(false, cx),
            Then::After(wait) => {
                self.refresh = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(wait).await;
                    let _ = this.update(cx, |this, cx| {
                        this.refresh = None;
                        this.search(false, cx);
                    });
                }));
            }
        }
    }

    /// Looks for the query again. The current match stays on the same text
    /// where it can; with none yet, it is the newest.
    fn search(&mut self, reveal: bool, cx: &mut Context<Self>) {
        let started = std::time::Instant::now();
        let covered = covered_rows(self.clear, self.terminal.read(cx).dimensions().3);
        let term = self.terminal.read(cx).term.clone();
        let mut term = term.lock();
        let (search::Found { matches, truncated, invalid }, current, next_anchor) = search::research_with(
            &mut term,
            &self.query,
            self.options,
            search::LIMIT,
            self.anchor,
            reveal,
            covered,
        );
        if next_anchor.is_some() {
            self.anchor = next_anchor;
        }
        drop(term);
        self.cost = started.elapsed();

        self.truncated = truncated;
        self.invalid = invalid;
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
        let covered = covered_rows(self.clear, self.terminal.read(cx).dimensions().3);
        {
            let term = self.terminal.read(cx).term.clone();
            let mut term = term.lock();
            let history = term.grid().history_size();
            self.anchor = Some(search::absolute(found.start, history));
            search::reveal(&mut term, found.start, covered);
        }
        self.current = Some(next);
        cx.emit(FindEvent::Changed);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = &keystroke.modifiers;
        // Option with C, W or R turns a switch (and types no letter of its own into the field).
        if let Some(switch) = find_kit::switch_for(keystroke) {
            self.turn(switch, cx);
            cx.stop_propagation();
            return;
        }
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
        if self.invalid {
            return tr!("Invalid pattern").into();
        }
        search::count_text(&self.query, self.current, self.matches.len(), self.truncated).into()
    }
}

fn button(id: &'static str, icon: &'static str, theme: Theme) -> Stateful<gpui_kit::Div> {
    crate::controls::fade_fill(
        div().id(id).size(px(BUTTON)).flex_none().flex().items_center().justify_center().shaped(Form::Round).cursor_pointer(),
        theme.pill_hover,
    )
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
            .top(px(self.clear))
            .right(px(6.0))
            // The bar is as wide as its parts are; only where the pane is narrow does the field give way.
            .max_w(gpui_kit::relative(0.92))
            .p(px(PAD))
            .flex()
            .items_center()
            .gap(px(PAD))
            // Clicks on the bar are not clicks on the terminal under it.
            .occlude()
            .shaped(Form::Popup)
            .bg(theme.overlay)
            .shadow(vec![BoxShadow {
                color: gpui_kit::black().opacity(0.16),
                offset: point(px(0.0), px(6.0)),
                blur_radius: px(20.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .edge(&theme, crate::design::Tone::Floating)
            .on_key_down(cx.listener(Self::key_down))
            .child(
                svg()
                    .path(assets::SEARCH)
                    .size(px(crate::controls::ICON))
                    .flex_none()
                    .text_color(theme.text_faint),
            )
            .child(div().w(px(FIELD)).min_w_0().child(self.field.clone()))
            // The button that empties the field is there while the field has words in it; its room is kept while it is not, so that the bar
            // (which is as wide as its parts are, and grows to the left) does not move the field under the hand that types the first letter.
            .child(if self.query.is_empty() {
                div().size(px(BUTTON)).flex_none().into_any_element()
            } else {
                find_kit::empty_button(Bar::Terminal, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.empty(window, cx)))
                    .into_any_element()
            })
            .child(
                div()
                    .flex_none()
                    .min_w(px(COUNT))
                    .text_size(px(13.0))
                    .text_color(if nothing { theme.danger } else { theme.text_faint })
                    .child(self.label()),
            )
            // A press on a switch keeps the keyboard in the field, as the press on the button that empties it does.
            .child(find_kit::strip(Bar::Terminal, self.options, theme, |switch| {
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.turn(switch, cx);
                    this.focus(window, cx);
                })
            }))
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

#[cfg(test)]
mod clear_tests;
#[cfg(test)]
mod throttle_tests;
