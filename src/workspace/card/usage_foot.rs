//! The foot of the Sessions panel, where how far the limits of the agents are and what they used is told in ONE quiet line (the owner chose
//! it from `design6_usage_block`, option A): the mark of the agent whose limit is nearest, a thin scale and its percent, and what was
//! used today; from `usage_words::NEAR_LIMIT` the reset is told in the place of the words. A press on it opens the card (`usage_card`) above it.
//!
//! The foot is 32 points tall at every height of the window and width of the panel: it is `flex_none` under the list of sessions, which is
//! what gives way, so a short window has a shorter list and never a taller foot. A foot with nothing to tell is not there.

use super::usage_card;
use super::usage_words::{self as words, AT_LIMIT, NEAR_LIMIT, Told};
use super::*;

/// How tall the foot is: the one line, whatever the window.
pub(super) const FOOT_H: f32 = 32.0;
/// The mark of an agent in the meter, and the width of its scale.
const MARK: f32 = 14.0;
const SCALE_W: f32 = 36.0;

/// What the foot and its card keep from one frame to the next.
#[derive(Default)]
pub(super) struct Usage {
    /// The card is open over the foot.
    pub(super) open: bool,
    /// Where the keyboard goes while the card is open (Esc puts it away), and what puts the card away when the keyboard leaves.
    pub(super) focus: Option<FocusHandle>,
    leaving: Option<Subscription>,
    /// How far the card is scrolled, when the window is not tall enough for all of it.
    pub(super) scroll: ScrollHandle,
    /// The lists of the models and of the folders are open to every row, and not to the first few.
    pub(super) models_all: bool,
    pub(super) folders_all: bool,
    /// The agent whose limits the card shows alone, as the card of its plan (`controls::limits_card`), where a press on its group of `Plan limits` opened them; its back sign
    /// brings the sections again. None is the sections.
    pub(super) detail: Option<&'static str>,
    /// The top edge of the foot, in the pixels of the window, as it was last painted: the card is no taller than the room above it.
    pub(super) top: Rc<std::cell::Cell<Option<f32>>>,
    /// The width of the foot's block, in the same pixels: what of the foot there is room for in a narrow panel (`usage_words::fit`).
    pub(super) width: Rc<std::cell::Cell<Option<f32>>>,
}

/// What the foot and the card are made of, taken once for a frame.
pub(super) struct Facts<'a> {
    /// What each agent told of its limits (for this computer's agents only).
    pub(super) told: Vec<Told>,
    /// What the agents used in the days that the switch is at, when anything was used.
    pub(super) spend: Option<&'a sessions::Spend>,
    /// Why what another computer's agents used is not told.
    pub(super) trouble: Option<&'a str>,
}

impl Facts<'_> {
    /// There is nothing to say, and so no foot.
    pub(super) fn silent(&self) -> bool {
        self.told.is_empty() && self.spend.is_none() && self.trouble.is_none()
    }
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// What a test says that the agents told of their limits, in the place of what was read (`told_in_test`): `limits::told_in_test` holds one
    /// agent, and the foot is about the nearest of several.
    static TOLD_IN_TEST: std::cell::RefCell<Option<Vec<Told>>> = const { std::cell::RefCell::new(None) };
}

/// What `told_in_test` hands back: while it is held the foot says what the test said, and when it is dropped it is as before.
#[cfg(all(test, feature = "offscreen"))]
pub(super) struct TestTold;

#[cfg(all(test, feature = "offscreen"))]
impl Drop for TestTold {
    fn drop(&mut self) {
        TOLD_IN_TEST.with(|told| *told.borrow_mut() = None);
    }
}

/// For a window that is drawn with limits that were told, and without them: the foot reads `told` and not the files.
#[cfg(all(test, feature = "offscreen"))]
pub(super) fn told_in_test(told: Vec<Told>) -> TestTold {
    TOLD_IN_TEST.with(|slot| *slot.borrow_mut() = Some(told));
    TestTold
}

/// The ink of a scale and of the percent beside it: the quiet one, warm from `NEAR_LIMIT`, red from `AT_LIMIT`.
pub(super) fn tint(percent: u32, theme: &Theme) -> Hsla {
    if percent >= AT_LIMIT {
        theme.danger
    } else if percent >= NEAR_LIMIT {
        theme.warn
    } else {
        theme.text_dim
    }
}

/// A thin scale that is `fill` (of 0 to 1) full, on a track one step off the tone it stands on (`on`); the width is the caller's.
pub(super) fn scale(fill: f32, percent: u32, height: f32, on: Tone, theme: Theme) -> gpui_kit::Div {
    div()
        .h(px(height))
        .rounded_full()
        .bg(design::pressed(&theme, on))
        .child(div().h_full().w(gpui_kit::relative(fill.clamp(0.02, 1.0))).rounded_full().bg(tint(percent, &theme)))
}

/// The mark of an agent, as the rows of the sessions have it.
pub(super) fn agent_mark(name: &'static str, size: f32, theme: Theme) -> gpui_kit::Div {
    let face = match crate::mark::auto_logo(name) {
        Some(path) => widgets::Face::Logo(path),
        None => widgets::Face::Initials(rail::monogram(name)),
    };
    widgets::disc(size, crate::mark::auto_rgb(name), face, None, theme)
}

impl Card {
    /// The card of the foot is open over the window: Esc puts it away before it does anything else.
    pub(in crate::workspace) fn usage_open(&self) -> bool {
        self.usage.open
    }
}

impl Workspace {
    /// What the agents told of their limits, with the name of each: this computer's agents, so none for another computer (their files are
    /// read here, and a number that is not of the project that is shown would be a wrong one).
    pub(super) fn usage_told(&self) -> Vec<Told> {
        if self.machine.is_some() {
            return Vec::new();
        }
        #[cfg(all(test, feature = "offscreen"))]
        if let Some(told) = TOLD_IN_TEST.with(|told| told.borrow().clone()) {
            return told;
        }
        let (now, offset) = (limits::now(), sessions::utc_offset(sessions::wall_now()));
        limits::shown().each().into_iter().filter_map(|(name, told)| Some(Told { name, said: limits::said(told, now, offset)? })).collect()
    }

    /// What the agents used, for the days that the switch is at, and why it is not told when it is not. None for a computer that the
    /// config does not name any more.
    fn usage_spent(&self) -> Option<&Spent> {
        if self.machine.is_some() && self.far.is_none() {
            return None;
        }
        self.files.card.spend.as_ref()
    }

    pub(super) fn usage_facts(&self) -> Facts<'_> {
        let spent = self.usage_spent();
        let spend = spent.map(|spent| spent.of(self.files.card.usage_month)).filter(|spend| spend.all().total() > 0);
        Facts { told: self.usage_told(), spend, trouble: spent.and_then(|spent| spent.trouble.as_deref()) }
    }

    /// Opens the card over the foot, or puts it away. It takes the keyboard (Esc), and gives it back to the pane when it goes.
    pub(super) fn usage_toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.usage.open {
            self.usage_close(true, window, cx);
            return;
        }
        let focus = self.files.card.usage.focus.get_or_insert_with(|| cx.focus_handle()).clone();
        self.files.card.usage.open = true;
        // The keyboard that leaves the card (the palette opens, the foot goes with its panel) puts it away.
        self.files.card.usage.leaving = Some(cx.on_focus_out(&focus, window, |this, _, window, cx| this.usage_left(window, cx)));
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Puts the card away; `restore` gives the keyboard back to the pane that had it.
    pub(super) fn usage_close(&mut self, restore: bool, window: &mut Window, cx: &mut Context<Self>) {
        let usage = &mut self.files.card.usage;
        if !std::mem::take(&mut usage.open) {
            return;
        }
        usage.leaving = None;
        usage.detail = None;
        usage.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)));
        if restore {
            self.focus_current(window, cx);
        }
        cx.notify();
    }

    /// The keyboard left the card by itself. When it went somewhere (the palette's field) it stays there; when it is nowhere, because the
    /// card was taken out of the window with the foot it was in, it goes back to the pane.
    fn usage_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let nowhere = self.files.card.usage.focus.as_ref().is_some_and(|focus| focus.is_focused(window));
        self.usage_close(nowhere, window, cx);
    }

    /// What the foot says and what the card behind it holds, as the lines that the scripts read: the limits of each agent, the foot as it
    /// is drawn (`usage foot: Usage, Claude 71%, 211k today, card shut`), and then the days that the switch is at, the models, the
    /// days and the folders.
    pub(super) fn usage_describe(&self) -> String {
        let mut out = String::new();
        let facts = self.usage_facts();
        for told in &facts.told {
            out.push_str(&format!("usage limits: {}: {}\n", told.name, told.said.text()));
        }
        if !facts.silent() {
            let near = words::nearest(&facts.told);
            let aside = words::aside(near.as_ref(), facts.spend.map(|spend| spend.today().total()), facts.trouble);
            let mut line = Vec::new();
            if words::says_usage(near.as_ref()) {
                line.push("Usage".to_string());
            }
            line.extend(near.as_ref().map(|near| format!("{} {}%", near.told.name, near.part.percent)));
            line.extend(aside.map(|aside| aside.text().to_string()));
            line.push(format!("card {}", if self.files.card.usage.open { "open" } else { "shut" }));
            out.push_str(&format!("usage foot: {}\n", line.join(", ")));
        }
        let Some(spent) = &self.files.card.spend else { return out };
        let spend = spent.of(self.files.card.usage_month);
        if let Some(trouble) = &spent.trouble {
            out.push_str(&format!("usage: not told: {trouble}\n"));
        } else if spend.all().total() > 0 {
            out.push_str(&format!(
                "usage: {} today, {} in {} days ({} sessions){}\n",
                sessions::tokens_said(spend.today().total()),
                self.spent_said(&spend.all()),
                spend.days.len(),
                spend.sessions,
                if self.files.card.usage.open { ", open" } else { "" }
            ));
            out.push_str(&format!("usage period: {}\n", if self.files.card.usage_month { "30 days" } else { "7 days" }));
            let rows = model_rows_for_spend(spend);
            if let Some((said, _)) = words::cost_per_use(spend, &rows, sessions::wall_now()) {
                out.push_str(&format!("usage cost: {said}\n"));
            }
            for row in &rows {
                let cost = row.cents.map_or_else(|| "no price".to_string(), pricing::cost_said);
                out.push_str(&format!("usage model: {} {} {cost}\n", row.name, sessions::tokens_said(row.tokens)));
            }
            let days: Vec<String> = spend.days.iter().map(|kinds| sessions::tokens_said(kinds.total())).collect();
            out.push_str(&format!("usage days: {}\n", days.join(" ")));
            for (root, kinds) in &spend.projects {
                out.push_str(&format!("usage project: {} {}\n", projects::name_of(root), self.spent_said(kinds)));
            }
        }
        out
    }

    /// The foot: one line of 32 points on a hairline, with no well and no edge round it. The word `Usage`, then the nearest limit of any
    /// agent as its mark, a thin scale and its percent, then the words that matter now: what was used today, or, when the nearest limit
    /// is at `NEAR_LIMIT` or more, when it resets (and then no `Usage`: the coloured scale says what it is, and the reset needs the room).
    /// A foot with nothing to say is not there. It stands where the block did, inset as the rows of the list above it are. While the card is
    /// open it is the card's layer that stands over it (`usage_card::layer`).
    pub(super) fn usage_foot(&self, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let facts = self.usage_facts();
        if facts.silent() {
            return None;
        }
        let near = words::nearest(&facts.told);
        let aside = words::aside(near.as_ref(), facts.spend.map(|spend| spend.today().total()), facts.trouble);
        let says_usage = words::says_usage(near.as_ref());
        let place = self.machine.as_deref();
        // What there is room for: the room of the frame before, in design points, inside the padding of the row.
        let width = self.files.card.usage.width.clone();
        let room = width.get().map(|real| crate::scale::design(real) - 2.0 * design::SM);
        let meter_w = near.as_ref().map(|near| words::meter_width(MARK + SCALE_W, near.part.percent));
        let fit = words::fit(room, says_usage, meter_w, aside.as_ref());

        let meter = near.as_ref().map(|near| {
            probe::named(
                div()
                    .id("card-usage-meter")
                    .flex_none()
                    .h(px(controls::HIT))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .tooltip(widgets::tip_with(near.told.name.to_string(), limits::left_tip(&near.told.said).unwrap_or_default(), theme))
                    .child(agent_mark(near.told.name, MARK, theme))
                    .child(scale(near.part.fill, near.part.percent, 4.0, Tone::Ground, theme).w(px(SCALE_W)))
                    .child(div().flex_none().text_color(tint(near.part.percent, &theme)).child(SharedString::from(format!("{}%", near.part.percent)))),
                || "card-usage-meter".to_string(),
            )
        });
        let words_cell = aside.as_ref().filter(|_| fit.words).map(|aside| {
            probe::named(
                div()
                    .id("card-usage-words")
                    .flex_1()
                    .min_w_0()
                    .h(px(controls::HIT))
                    .flex()
                    .items_center()
                    .tooltip({
                        let (title, text) = words::aside_tip(aside, near.as_ref(), place);
                        widgets::tip_with(title, text, theme)
                    })
                    .child(div().min_w_0().truncate().text_color(theme.text_faint).child(SharedString::from(aside.text().to_string()))),
                || "card-usage-words".to_string(),
            )
            .into_any_element()
        });
        let row = probe::named(
            div()
                .id("card-usage")
                .w_full()
                .h(px(FOOT_H))
                .flex_none()
                .px(px(design::SM))
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(design::R_SMALL))
                .cursor_pointer()
                .text_size(px(11.0))
                .hover_tone(&theme, Tone::Ground)
                .pressed_tone(&theme, Tone::Ground)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.usage_toggle(window, cx)))
                .children(fit.label.then(|| {
                    probe::named(
                        div().flex_none().font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text_faint).child("Usage"),
                        || "card-usage-label".to_string(),
                    )
                }))
                .children(meter)
                // Words that are not there leave the room to the chevron at the far end.
                .child(words_cell.unwrap_or_else(|| div().flex_1().into_any_element()))
                .child(glyph(assets::CHEVRON_UP, controls::ICON_SMALL, theme.text_faint)),
            || "card-usage".to_string(),
        );
        // The keyboard stops here too: Tab reaches the foot, Enter and Space open the card, Esc leaves it.
        let row = self.card_stop("card-usage", row, design::R_SMALL, window, cx, |this, window, cx| this.usage_toggle(window, cx));
        let open = self.files.card.usage.open;
        let top = self.files.card.usage.top.clone();
        let block = div()
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .mt(px(design::XS))
            .mb(px(design::XS))
            .mx(px(USAGE_INSET))
            // Where the foot is and how wide, in the pixels of the window: the card stands on its top edge and is no taller than the room
            // over it, and the foot says what there is room for (`usage_words::fit`). A change of either draws one more frame, so that a
            // window that is resized does not keep the old height.
            .child(
                gpui_kit::canvas(
                    move |bounds, window, _| {
                        let at = f32::from(bounds.origin.y);
                        let across = f32::from(bounds.size.width);
                        if top.get().is_none_or(|was| (was - at).abs() > 0.5) || width.get().is_none_or(|was| (was - across).abs() > 0.5) {
                            top.set(Some(at));
                            width.set(Some(across));
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(probe::named(design::divider(&theme, Tone::Ground), || "card-usage-edge".to_string()))
            .child(row)
            .children(open.then(|| usage_card::layer(self, &facts, window, cx)));
        Some(probe::named(block, || "card-usage-block".to_string()).into_any_element())
    }
}
