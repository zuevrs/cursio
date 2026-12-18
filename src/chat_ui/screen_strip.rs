//! The strip that floats over the screen while an agent is shown a window or a screen, and the marks it draws over what is shown.
//!
//! The person is mostly in the app that is shown, not in the Thread, so what says that an agent is looking, and what stops it, cannot be a card in the Thread. The strip is a panel of its own, of
//! the quick terminal's kind: over every app and on every Space, never taking the keyboard, left out of what the system shares of the screen (the agent is not shown its own strip), and
//! movable by its left part to wherever it is least in the way. It says who sees what and whether it is paused, and has the microphone, Pause and Stop; while the agent asks about its next step the question stands under it, with
//! its answers, so that it is answered where the person is. The marks are a second panel over one display that lets every press through: a ring round the element the agent points at or is
//! about to work, with its name and what the agent says of it.
//!
//! What is shown lives in `screen::attended_ui`; both panels read it when they draw, and `sync` only opens, moves and closes them as the share goes on.

use super::screen_ask;
use super::screen_card::scope_words;
use super::*;
use crate::panel::{self, Look, Native};
use crate::screen::attended_ui as share;
use crate::summon::Frame;
use futures::StreamExt as _;
use gpui_kit::{AnyWindowHandle, CursorStyle, Global, MouseDownEvent, px};

/// How wide the strip is, and how high with nothing asked and with a question under it, in points: wide enough for the agent's words, the microphone, Pause and Stop.
const STRIP_WIDTH: f64 = 440.0;
const BAR_HEIGHT: f64 = 44.0;
const ASK_HEIGHT: f64 = 156.0;
/// How far from the edges of the free part of the screen the strip is first put.
const EDGE: f64 = 12.0;
/// How big the card that explains a mark is, and how far a ring stands from what it rings.
const MARK_CARD: (f64, f64) = (300.0, 84.0);
const RING_GAP: f64 = 3.0;

// ---- what the screen holds for a share (pure) --------------------------------------------------------------------------------

/// What the screen holds for a share that goes on: its strip (taller while a question waits) and, where the agent points at something or asks to work it, the marks over the display that
/// thing is on.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Plan {
    pub asking: bool,
    pub pointed: Option<share::Rect>,
}

/// The plan for a share's step: none where no share goes on. A question's element is pointed at before a mark is: it is what the person has to answer for.
pub(super) fn plan(step: &share::Step) -> Option<Plan> {
    let share::Step::Live(live) = step else { return None };
    // A window whose place is not known has nothing to be rung.
    let pointed = live.asking.as_ref().map(|ask| ask.target.rect).or_else(|| live.marking.as_ref().map(|mark| mark.rect)).filter(|rect| rect.w > 0.0 && rect.h > 0.0);
    Some(Plan { asking: live.asking.is_some(), pointed })
}

/// The display that holds the middle of a rectangle of the screen (counted from the top of the main display, going down), the first where none does. `wholes` are the displays as the system counts
/// them (going up from the bottom of the main display), and `ceiling` is how high the main display is.
pub(super) fn display_of(rect: &share::Rect, wholes: &[Frame], ceiling: f64) -> usize {
    let (x, y) = (rect.x + rect.w / 2.0, ceiling - (rect.y + rect.h / 2.0));
    wholes.iter().position(|whole| x >= whole.x && x < whole.x + whole.w && y >= whole.y && y < whole.y + whole.h).unwrap_or(0)
}

/// Where a rectangle of the screen stands in a window laid over `whole`, counted from that window's top left corner as the window draws.
pub(super) fn local(rect: &share::Rect, whole: &Frame, ceiling: f64) -> share::Rect {
    let top = ceiling - (whole.y + whole.h);
    share::Rect::new(rect.x - whole.x, rect.y - top, rect.w, rect.h)
}

/// Where the strip is first put: the middle of the top of the free part of the main screen, under the menu bar.
pub(super) fn first_frame(area: &Frame, height: f64) -> Frame {
    let width = STRIP_WIDTH.min(area.w);
    Frame { x: area.x + ((area.w - width) / 2.0).max(0.0), y: area.y + area.h - height - EDGE, w: width, h: height }
}

/// The same frame at another height with its top edge where it was: a strip that a question opens grows downwards, wherever the person has put it.
pub(super) fn with_height(frame: &Frame, height: f64) -> Frame {
    Frame { x: frame.x, y: frame.y + frame.h - height, w: frame.w, h: height }
}

/// The frame lifted by as much as it is below the bottom of the free part of the display that holds its bar, and not moved otherwise (`frees` are the free parts of the displays in the system's
/// coordinates, the main one's first; the first holds it where none does): a strip that the person put low and that a question then opens downwards would have its answers below the screen,
/// where nothing can press them.
pub(super) fn in_sight(frame: &Frame, frees: &[Frame]) -> Frame {
    let (x, y) = (frame.x + frame.w / 2.0, frame.y + frame.h - BAR_HEIGHT / 2.0);
    let held = |free: &&Frame| x >= free.x && x < free.x + free.w && y >= free.y && y < free.y + free.h;
    let Some(free) = frees.iter().find(held).or(frees.first()) else { return *frame };
    Frame { y: frame.y.max(free.y), ..*frame }
}

fn strip_height(asking: bool) -> f64 {
    BAR_HEIGHT + if asking { ASK_HEIGHT } else { 0.0 }
}

// ---- the words of the strip -------------------------------------------------------------------------------------------------

/// Why a share stands still, in a few words that follow `Paused:`.
fn pause_words(why: share::PauseWhy, agent: &str) -> String {
    match why {
        share::PauseWhy::Person => tr!("you paused it").to_string(),
        share::PauseWhy::Typing => tr!("you are typing").to_string(),
        share::PauseWhy::Speaking => tr!("you are speaking").to_string(),
        share::PauseWhy::Away => tr!("you are in another window").to_string(),
        share::PauseWhy::Changed => tr!("the window changed").to_string(),
        share::PauseWhy::Agent => tr_f!("{agent} paused it", agent = agent),
    }
}

/// What the strip says: who sees what, and whether it stands still.
pub(super) fn head_words(live: &share::Live) -> String {
    let what = scope_words(&live.scope);
    match (&live.paused, live.reach) {
        (Some(why), _) => tr_f!("Paused: {why}", why = pause_words(*why, &live.agent)),
        (None, share::Reach::Work) => tr_f!("{agent} is working in {what}", agent = live.agent, what = what),
        (None, share::Reach::Look) if live.scope.is_display() => tr_f!("{agent} sees the whole screen", agent = live.agent),
        (None, share::Reach::Look) => tr_f!("{agent} sees {what}", agent = live.agent, what = what),
    }
}

// ---- the strip --------------------------------------------------------------------------------------------------------------

/// The strip's view: what it draws is read from the share each time.
pub(super) struct Strip {
    theme: Theme,
}

impl Strip {
    pub(super) fn new(theme: Theme) -> Self {
        Strip { theme }
    }
}

/// One answer of the question under the strip, or one of its controls: a press that is taken as the person's own, the same as the Thread's.
fn press(intent: share::Intent, cx: &mut App) {
    super::screen_share::press(intent, cx);
}

impl Render for Strip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let Some(live) = share::with(|ui| ui.live().cloned()) else {
            // The share is over and the window is about to go.
            return div().into_any_element();
        };
        let (paused, listening) = (live.paused.is_some(), live.listening);
        let dot = if paused { theme.waiting } else { theme.danger };
        // The left part moves the strip: a press there asks the system for the move, which follows the pointer until it is let go.
        let drag = named(
            div()
                .id("screen-strip-drag")
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .gap(px(8.0))
                .cursor(CursorStyle::OpenHand)
                .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    if event.click_count == 1 {
                        window.start_window_move();
                    }
                })
                .child(div().size(px(8.0)).flex_none().rounded_full().bg(dot))
                .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(head_words(&live)))),
            || "screen-strip-drag".to_string(),
        );
        let mic_words = if listening { tr!("Turn the microphone off") } else { tr!("Speak to the agent") }.to_string();
        let mic = named(
            round_button("screen-strip-mic", assets::MIC, Theme { text_dim: if listening { theme.text } else { theme.text_dim }, ..theme }, 28.0)
                .bg(if listening { theme.pill_hover } else { gpui_kit::transparent_black() })
                .tooltip(move |window, cx| widgets::tip_of(mic_words.clone(), None, theme)(window, cx))
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| press(share::Intent::Listen(!listening), cx))),
            || "screen-strip-mic".to_string(),
        );
        let pause = named(
            widgets::button_of("screen-strip-pause", &[tr!("Pause"), tr!("Resume")], usize::from(paused), widgets::Kind::Quiet, theme).on_click(cx.listener(
                move |_, _: &ClickEvent, _, cx| press(if paused { share::Intent::Resume } else { share::Intent::Pause }, cx),
            )),
            || "screen-strip-pause".to_string(),
        );
        let stop = named(
            widgets::button("screen-strip-stop", tr!("Stop"), widgets::Kind::Secondary, theme).on_click(cx.listener(|_, _: &ClickEvent, _, cx| press(share::Intent::Stop, cx))),
            || "screen-strip-stop".to_string(),
        );
        let bar = div()
            .h(px(36.0))
            .w_full()
            .px(px(10.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .shaped(Form::Control)
            .bg(theme.card)
            .edged(crate::design::edge_on(&theme, theme.card))
            .child(drag)
            .child(mic)
            .child(pause)
            .child(stop);
        let root = div().size_full().flex().flex_col().gap(px(6.0)).p(px(4.0)).child(named(bar, || "screen-strip".to_string()));
        let root = match live.asking.as_ref() {
            Some(ask) => root.child(ask_card(ask, &live.agent, theme, cx)),
            None => root,
        };
        root.into_any_element()
    }
}

/// The question under the strip, with its answers: the Thread's card says the same words (`screen_card.rs`), and either answers.
fn ask_card(ask: &share::Ask, agent: &str, theme: Theme, cx: &mut Context<Strip>) -> impl IntoElement {
    let said = screen_ask::question(ask, agent);
    let id = ask.id;
    let (no, yes) = if said.by_hand { (tr!("Skip"), tr!("Done")) } else { (tr!("Don't allow"), tr!("Allow")) };
    let refuse = named(
        widgets::button("screen-strip-refuse", no, widgets::Kind::Quiet, theme).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| press(share::Intent::Refuse(id), cx))),
        || "screen-strip-refuse".to_string(),
    );
    // A step that asks for a yes of its own is not offered as the thing to do: its button is the quiet kind of filled, not the primary one.
    let kind = if said.warns { widgets::Kind::Secondary } else { widgets::Kind::Primary };
    let allow = named(
        widgets::button("screen-strip-allow", yes, kind, theme).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| press(share::Intent::Allow(id), cx))),
        || "screen-strip-allow".to_string(),
    );
    named(
        widgets::card(theme)
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(said.title)))
            .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(if said.warns { theme.warn } else { theme.text_dim }).child(SharedString::from(said.says)))
            .child(div().flex().justify_end().gap(px(8.0)).child(refuse).child(allow)),
        || "screen-strip-ask".to_string(),
    )
}

// ---- the marks --------------------------------------------------------------------------------------------------------------

/// The marks' view: a window over one whole display, drawn from the share each time. `whole` is the display as the system counts it.
pub(super) struct Marks {
    theme: Theme,
    whole: Frame,
    ceiling: f64,
}

impl Marks {
    pub(super) fn new(theme: Theme, whole: Frame, ceiling: f64) -> Self {
        Marks { theme, whole, ceiling }
    }
}

/// A box at a place in the window.
fn at(x: f64, y: f64, w: f64, h: f64) -> Div {
    div().absolute().left(px(x as f32)).top(px(y as f32)).w(px(w.max(0.0) as f32)).h(px(h.max(0.0) as f32))
}

impl Render for Marks {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (mark, ask) = share::with(|ui| ui.live().map(|live| (live.marking.clone(), live.asking.clone())).unwrap_or((None, None)));
        let within = (self.whole.w, self.whole.h);
        let mut root = div().size_full().relative().overflow_hidden();
        // What the agent points at, with what it calls it and says of it; and what it is about to work, with the step it is about to take, in the colour of what is not only shown. The
        // question's element is on top.
        let mut things: Vec<(share::Rect, String, String, bool)> = Vec::new();
        if let Some(mark) = mark {
            if mark.doing {
                things.push((mark.rect, screen_ask::step_text(&mark.says, &mark.label), String::new(), true));
            } else {
                things.push((mark.rect, mark.label, mark.says, false));
            }
        }
        if let Some(ask) = ask {
            // The right to work the window has no step to name: its ring stands alone.
            let title = if ask.kind == share::AskKind::Work { String::new() } else { screen_ask::step_words(&ask.target) };
            things.push((ask.target.rect, title, String::new(), true));
        }
        for (rect, title, says, doing) in things {
            if rect.w <= 0.0 || rect.h <= 0.0 {
                continue;
            }
            let at_rect = local(&rect, &self.whole, self.ceiling);
            root = root.child(named(
                at(at_rect.x - RING_GAP, at_rect.y - RING_GAP, at_rect.w + 2.0 * RING_GAP, at_rect.h + 2.0 * RING_GAP)
                    .border_2()
                    .border_color(if doing { theme.danger } else { theme.waiting })
                    .shaped(Form::Chip),
                || "screen-mark-ring".to_string(),
            ));
            if title.trim().is_empty() && says.trim().is_empty() {
                continue;
            }
            let (x, y) = crate::region::label_at(
                crate::region::Rect { x: at_rect.x, y: at_rect.y, w: at_rect.w, h: at_rect.h },
                within,
                MARK_CARD,
            );
            let mut card = at(x, y, MARK_CARD.0, MARK_CARD.1)
                .p(px(10.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .overflow_hidden()
                .shaped(Form::Control)
                .bg(theme.card)
                .edged(crate::design::edge_on(&theme, theme.card));
            if !title.trim().is_empty() {
                card = card.child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text).truncate().child(SharedString::from(title)));
            }
            if !says.trim().is_empty() {
                card = card.child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(says)));
            }
            root = root.child(named(card, || "screen-mark-card".to_string()));
        }
        named(root, || "screen-marks".to_string())
    }
}

// ---- keeping the panels ----------------------------------------------------------------------------------------------------

/// One panel that is open.
struct Opened {
    handle: AnyWindowHandle,
    /// The display the marks lie over, as the system counts it.
    over: Option<Frame>,
}

/// The two panels, and what they were opened with.
#[derive(Default)]
struct Panels {
    theme: Option<Theme>,
    listening: bool,
    strip: Option<Opened>,
    marks: Option<Opened>,
}

impl Global for Panels {}

/// The windows of the two panels as they are now (the strip's, then the marks'), for the tests that draw them and the scripted runs that take their pictures.
#[cfg(any(test, feature = "offscreen"))]
pub(super) fn open_panels(cx: &App) -> (Option<AnyWindowHandle>, Option<AnyWindowHandle>) {
    let Some(panels) = cx.try_global::<Panels>() else { return (None, None) };
    (panels.strip.as_ref().map(|opened| opened.handle), panels.marks.as_ref().map(|opened| opened.handle))
}

/// The Thread that began or changed a share tells the screen how it looks, so that the panels are drawn in it, and the screen listens for what the controller says from now on.
pub(super) fn follow(theme: Theme, cx: &mut App) {
    let panels = cx.default_global::<Panels>();
    panels.theme = Some(theme);
    if !std::mem::replace(&mut panels.listening, true) {
        listen(cx);
    }
}

/// What the controller says comes from wherever it works: it is told to the windows at their own pace, once for however many changes came before it.
fn listen(cx: &mut App) {
    let (tell, mut told) = futures::channel::mpsc::unbounded::<()>();
    let tell = std::sync::Mutex::new(tell);
    share::on_change(Arc::new(move || {
        if let Ok(tell) = tell.lock() {
            let _ = tell.unbounded_send(());
        }
    }));
    cx.spawn(async move |cx| {
        while told.next().await.is_some() {
            while told.try_recv().is_ok() {}
            cx.update(|cx| super::screen_share::changed(cx));
        }
    })
    .detach();
}

fn is_dark(theme: &Theme) -> bool {
    theme.appearance == crate::theme::Appearance::Dark
}

fn open_strip(theme: Theme, asking: bool, cx: &mut App) -> Option<Opened> {
    let (area, ceiling) = panel::area(crate::flavour::scripted());
    let frame = first_frame(&area, strip_height(asking));
    let mut options = panel::options(frame, ceiling, false);
    options.is_movable = true;
    // The quick terminal's kind of panel: over ordinary windows, on every Space and beside a full-screen window, so that what says an agent is looking is in sight wherever the person goes; and
    // left out of what the system shares of the screen, so that the agent is not shown its own strip.
    match panel::open_quick(options, &[], is_dark(&theme), true, cx, move |_, cx| cx.new(|_| Strip::new(theme))) {
        Ok((handle, _)) => {
            if let Ok(Some(native)) = handle.update(cx, |_, window, _| Native::of(window)) {
                native.show(&Look { frame, shapes: Vec::new(), parts: None });
            }
            Some(Opened { handle, over: None })
        }
        Err(error) => {
            eprintln!("cursio: could not open the strip of the screen share: {error:#}");
            None
        }
    }
}

fn open_marks(theme: Theme, whole: Frame, ceiling: f64, cx: &mut App) -> Option<Opened> {
    // A panel that lets presses through is the system's to make: where it cannot be, the marks are not drawn, and the strip and the Thread say what they would.
    if !Native::moves_panels() && !crate::flavour::scripted() {
        return None;
    }
    let options = panel::options(whole, ceiling, false);
    match panel::open_quick(options, &[], is_dark(&theme), true, cx, move |_, cx| cx.new(|_| Marks::new(theme, whole, ceiling))) {
        Ok((handle, _)) => {
            if let Ok(Some(native)) = handle.update(cx, |_, window, _| Native::of(window)) {
                native.show(&Look { frame: whole, shapes: Vec::new(), parts: None });
                native.click_through(true);
            }
            Some(Opened { handle, over: Some(whole) })
        }
        Err(error) => {
            eprintln!("cursio: could not draw the marks over the screen: {error:#}");
            None
        }
    }
}

fn close(opened: Opened, cx: &mut App) {
    let _ = opened.handle.update(cx, |_, window, _| {
        if let Some(native) = Native::of(window) {
            native.forget();
        }
        window.remove_window();
    });
}

/// The strip is as high as what it says needs, its top edge where the person has it, unless that would put its answers below the screen: then it is lifted by what is missing (`in_sight`).
fn fit_strip(opened: &Opened, asking: bool, cx: &mut App) {
    let height = strip_height(asking);
    let _ = opened.handle.update(cx, |_, window, _| {
        let Some(native) = Native::of(window) else { return };
        let Some(now) = native.frame() else { return };
        if (now.h - height).abs() > 0.5 {
            let frees: Vec<Frame> = crate::quick_terminal::displays(crate::flavour::scripted()).iter().map(|display| display.free).collect();
            native.show(&Look { frame: in_sight(&with_height(&now, height), &frees), shapes: Vec::new(), parts: None });
        }
    });
}

/// Brings the panels to what the share asks of the screen now: both are opened for a share that goes on and closed for one that does not; the strip grows for a question and the marks go to the
/// display of what is pointed at. Nothing where no Thread has begun a share in this app.
pub(super) fn sync(cx: &mut App) {
    if !cx.has_global::<Panels>() {
        return;
    }
    let mut held = std::mem::take(cx.global_mut::<Panels>());
    if let Some(theme) = held.theme {
        match share::with(|ui| plan(ui.step())) {
            None => {
                for opened in [held.strip.take(), held.marks.take()].into_iter().flatten() {
                    close(opened, cx);
                }
            }
            Some(plan) => {
                match &held.strip {
                    Some(strip) => fit_strip(strip, plan.asking, cx),
                    None => held.strip = open_strip(theme, plan.asking, cx),
                }
                let wanted = plan.pointed.and_then(|rect| {
                    let displays = crate::quick_terminal::displays(crate::flavour::scripted());
                    let ceiling = crate::quick_terminal::ceiling(&displays);
                    let wholes: Vec<Frame> = displays.iter().map(|display| display.whole).collect();
                    wholes.get(display_of(&rect, &wholes, ceiling)).map(|whole| (*whole, ceiling))
                });
                let kept = matches!((&held.marks, &wanted), (Some(marks), Some((whole, _))) if marks.over == Some(*whole));
                if !kept {
                    if let Some(old) = held.marks.take() {
                        close(old, cx);
                    }
                    if let Some((whole, ceiling)) = wanted {
                        held.marks = open_marks(theme, whole, ceiling, cx);
                    }
                }
            }
        }
    }
    *cx.global_mut::<Panels>() = held;
}
