//! The strip that floats over the screen while an agent is shown a window or a screen, and the marks it draws over what is shown.
//!
//! The person is mostly in the app that is shown, not in the Thread, so what says that an agent is looking, and what stops it, cannot be a card in the Thread. The strip is a panel of its own, of
//! the rail's height: above floating tools and on every Space, never taking the keyboard, left out of what the system shares of the screen (the agent is not shown its own strip), and
//! movable by its left part to wherever it is least in the way. It says who sees what and whether it is paused, and has the microphone, Pause and Stop; while the agent asks about its next step the question stands under it, with
//! its answers, so that it is answered where the person is. The marks are a second panel over one display that lets every press through: a ring round the element the agent points at or is
//! about to work, with its name and what the agent says of it.
//!
//! What is shown lives in `screen::attended_ui`; both panels read it when they draw, and `sync` only opens, moves and closes them as the share goes on and as the displays change: a strip that a
//! display took with it (unplugged, or made smaller) is brought back into sight, and marks are drawn only over a display that holds what they mark.

use super::screen_ask;
use crate::screen::attended_guard::controls::{self as host, ActionPacing, AppControlPolicy, Card, ExecutionMode};
use super::screen_overlay::OverlayPlan;
use crate::screen::attended_host::station;
use crate::screen::attended_visual::{ReviewSnapshot, canvas::AnnotationScene, review::{Token, now_ms}};
use super::screen_card::{Access, app_name, scope_words};
use super::*;
use crate::panel::{self, Look, Native};
use crate::quick_terminal::{overlap, usable};
use crate::screen::attended_ui as share;
use crate::shell::{guide, strip_voice::Recording};
use crate::summon::Frame;
use futures::StreamExt as _;
use gpui_kit::{AnyWindowHandle, CursorStyle, Global, MouseDownEvent, px};

/// How wide the strip is, and how high with nothing asked and with a question under it, in points: wide enough for the agent's words, the microphone, Pause and Stop.
const STRIP_WIDTH: f64 = 368.0;
const BAR_HEIGHT: f64 = 40.0;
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

/// The display that holds the middle of a rectangle of the screen (counted from the top of the main display, going down), else the one that holds most of it, and none where it is on no display
/// at all: a display that was unplugged or made smaller leaves what was on it nowhere, and a ring and its card drawn on another display would point at something else. `wholes` are the displays as
/// the system counts them (going up from the bottom of the main display), and `ceiling` is how high the main display is.
pub(super) fn display_of(rect: &share::Rect, wholes: &[Frame], ceiling: f64) -> Option<usize> {
    let (x, y) = (rect.x + rect.w / 2.0, ceiling - (rect.y + rect.h / 2.0));
    if let Some(index) = wholes.iter().position(|whole| x >= whole.x && x < whole.x + whole.w && y >= whole.y && y < whole.y + whole.h) {
        return Some(index);
    }
    let thing = Frame { x: rect.x, y: ceiling - (rect.y + rect.h), w: rect.w, h: rect.h };
    let mut most: Option<(usize, f64)> = None;
    for (index, whole) in wholes.iter().enumerate() {
        let shared = overlap(&thing, whole);
        if shared > 0.0 && most.is_none_or(|(_, held)| shared > held) {
            most = Some((index, shared));
        }
    }
    most.map(|(index, _)| index)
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

/// How far apart two frames are, in points: none where they touch or overlap.
fn apart(a: &Frame, b: &Frame) -> f64 {
    let across = (b.x - (a.x + a.w)).max(a.x - (b.x + b.w)).max(0.0);
    let down = (b.y - (a.y + a.h)).max(a.y - (b.y + b.h)).max(0.0);
    across.hypot(down)
}

/// The frame as it is to stand among the displays (`frees` are the free parts of them in the system's coordinates): left where it is while all of it is on the free part of a display, or of several
/// side by side, and otherwise moved as little as it takes to be wholly on one display, the one that holds most of it. A strip that the person put low and that a question then opens downwards would
/// have its answers below the screen; one that stood at the edge of a display that was made smaller would have its Stop beyond it; and where nothing of it is on any display (the one it was on was
/// unplugged, or was made so small that it left the strip beyond its edge) it goes to the nearest one, at the edge that faces where it was. The bar at its top is what has to stay, so a frame taller
/// than the display keeps its top; one wider than the display is made as wide as the display. Where no display is known there is nothing to keep it in.
pub(super) fn in_sight(frame: &Frame, frees: &[Frame]) -> Frame {
    let frees: Vec<&Frame> = frees.iter().filter(|free| usable(free)).collect();
    if frees.is_empty() || !usable(frame) {
        return *frame;
    }
    let seen: f64 = frees.iter().map(|free| overlap(frame, free)).sum();
    if seen >= frame.w * frame.h - 0.5 {
        return *frame;
    }
    // The display that has most of it, the first of those that have as much; where none has any, the nearest, the first of those that are as near.
    let mut held = (frees[0], overlap(frame, frees[0]), apart(frame, frees[0]));
    for free in &frees[1..] {
        let (shared, away) = (overlap(frame, free), apart(frame, free));
        if shared > held.1 || (shared <= 0.0 && held.1 <= 0.0 && away < held.2) {
            held = (*free, shared, away);
        }
    }
    let free = held.0;
    let w = frame.w.min(free.w);
    let x = frame.x.min(free.x + free.w - w).max(free.x);
    let y = if frame.h >= free.h { free.y + free.h - frame.h } else { frame.y.min(free.y + free.h - frame.h).max(free.y) };
    Frame { x, y, w, h: frame.h }
}

/// Where the strip's window is to be put when it stands at `now`, or none where it stays: as high as what it says needs, its top edge where the person has it, and in sight (`in_sight`). It is looked at
/// only when its height is not what is needed or when the displays have changed (`displays_moved`): while the person has it where they like it, and the news is of the share, nothing is done to it, so
/// that a strip that is being dragged is never pulled back. A move of less than half a point is none.
pub(super) fn strip_frame(now: &Frame, asking: bool, displays_moved: bool, frees: &[Frame]) -> Option<Frame> {
    if !usable(now) {
        return None;
    }
    let height = strip_height(asking);
    let grows = (now.h - height).abs() > 0.5;
    if !grows && !displays_moved {
        return None;
    }
    let wanted = in_sight(&if grows { with_height(now, height) } else { *now }, frees);
    let same = |a: f64, b: f64| (a - b).abs() <= 0.5;
    (!(same(wanted.x, now.x) && same(wanted.y, now.y) && same(wanted.w, now.w) && same(wanted.h, now.h))).then_some(wanted)
}

pub(super) fn strip_height(asking: bool) -> f64 {
    BAR_HEIGHT + if asking { ASK_HEIGHT } else { 0.0 }
}

// ---- the words of the strip -------------------------------------------------------------------------------------------------

/// Why a share stands still, in a few words that follow `Paused:`.
pub(super) fn pause_words(why: share::PauseWhy, agent: &str) -> String {
    match why {
        share::PauseWhy::Person => tr!("you paused it").to_string(),
        share::PauseWhy::Typing => tr!("you are typing").to_string(),
        share::PauseWhy::Speaking => tr!("you are speaking").to_string(),
        share::PauseWhy::Away => tr!("you are in another window").to_string(),
        share::PauseWhy::Changed => tr!("the window changed").to_string(),
        share::PauseWhy::Agent => tr_f!("{agent} paused it", agent = agent),
    }
}

/// What a press that was turned away says, in the words that the platform gave for it: a button that did nothing and said nothing is one that is pressed again.
pub(super) fn turned_words(turned: &share::Turned, scope: &share::Scope) -> String {
    match turned {
        share::Turned::Front(why) => match scope {
            share::Scope::Window { app, .. } if !app.trim().is_empty() => tr_f!("Switch to {app}: {why}", app = app.trim(), why = why.trim()),
            _ => tr_f!("Switch: {why}", why = why.trim()),
        },
        share::Turned::Resume(why) => tr_f!("Resume: {why}", why = why.trim()),
    }
}

/// What the strip says: who sees what, and whether it stands still. What the last press was turned away for comes first, until the person presses something else.
pub(super) fn head_words(live: &share::Live) -> String {
    if live.covered && live.paused.is_none() && live.turned.is_none() {
        return tr!("Uncover the button and ask in the Thread").to_string();
    }
    if let Some(turned) = &live.turned {
        return turned_words(turned, &live.scope);
    }
    let what = app_name(&live.scope);
    match (&live.paused, live.reach) {
        (Some(why), _) => tr_f!("Paused: {why}", why = pause_words(*why, &live.agent)),
        (None, share::Reach::Work) => tr_f!("{agent} can control {what}", agent = live.agent, what = what),
        (None, share::Reach::Look) if live.scope.is_display() => tr_f!("{agent} can view the whole screen", agent = live.agent),
        (None, share::Reach::Look) => tr_f!("{agent} sees {what}", agent = live.agent, what = what),
    }
}

// ---- the strip --------------------------------------------------------------------------------------------------------------

/// The strip's view: what it draws is read from the share each time.
pub(super) struct Strip {
    theme: Theme,
    displayed: Option<Token>,
    expanded: bool,
    more: bool,
    granting: Option<(String, AppControlPolicy)>,
    failed: bool,
    marked: Option<share::Rect>,
    _keys: Option<Subscription>,
    #[cfg(target_os = "macos")]
    pointer: Option<crate::screen::attended_mac::review::Review<'static>>,
}

impl Strip {
    pub(super) fn new(theme: Theme) -> Self {
        Strip {
            theme, displayed: None, _keys: None, expanded: false, more: false, granting: None, failed: false, marked: None,
            #[cfg(target_os = "macos")]
            pointer: None,
        }
    }

    /// The macOS tap must know which one strip press belongs to this review.
    /// Binding the surface enumerates windows, so keep that off the UI thread.
    #[cfg(target_os = "macos")]
    fn guard_pointer(&mut self, token: Option<Token>, cx: &mut Context<Self>) {
        self.pointer = None;
        let Some(token) = token else { return };
        let Some(owner) = share::with(|ui| ui.owner().map(str::to_owned)) else { return };
        cx.spawn(async move |this, cx| {
            let guard = cx.background_executor().spawn(async move {
                let live = crate::screen::attended::live()?;
                let facts = live.controller().lease_facts(&owner)?;
                if live.pending_visual_review()?.token != token { return None; }
                crate::screen::attended_mac::review::begin(&owner, &facts.id, &facts.window, &facts.generation)
            }).await;
            let _ = this.update(cx, |strip, cx| {
                if strip.displayed == Some(token) && guard.is_some() {
                    strip.pointer = guard;
                    super::screen_share::changed(cx);
                }
            });
        }).detach();
    }
}

/// One answer of the question under the strip, or one of its controls: a press that is taken as the person's own, the same as the Thread's.
fn press(intent: share::Intent, cx: &mut App) {
    super::screen_share::press(intent, cx);
}

impl Render for Strip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let Some((live, stamp, access, hud)) = share::with(|ui| {
            Some((ui.live()?.clone(), ui.control_stamp(), control_offer(ui, cx), super::call_screen::floating_hud(ui)?))
        }) else {
            // The share is over and the window is about to go.
            return div().into_any_element();
        };
        let mut detail = format!("{} · {} · {}", live.agent, scope_words(&live.scope), hud.status);
        if !hud.hint.is_empty() { detail.push_str(&format!(" · {}", hud.hint)); }
        let recording = Recording::current(cx);
        let processing = recording.is_some() && !live.listening;
        let subject = if hud.warn || hud.settling {
            hud.status
        } else if processing {
            tr!("Processing voice input…").to_string()
        } else if recording.is_some() {
            tr!("Listening…").to_string()
        } else {
            head_words(&live)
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
                .gap(px(6.0))
                .cursor(CursorStyle::OpenHand)
                .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    if event.click_count == 1 {
                        window.start_window_move();
                    }
                })
                .child(widgets::dot(dot, 6.0))
                .tooltip(move |window, cx| widgets::tip_of(detail.clone(), None, theme)(window, cx))
                .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).font_weight(crate::theme::medium())
                    .text_color(if hud.warn { theme.warn } else { theme.text }).child(SharedString::from(subject))),
            || "screen-strip-drag".to_string(),
        );
        let sending = listening && recording.is_some();
        let mic_words = if processing { tr!("Processing voice input…") } else if sending { tr!("Send voice input") }
            else if listening { tr!("Turn the microphone off") } else { tr!("Speak to the agent") };
        let mic = named(
            round_button("screen-strip-mic", if sending { assets::SEND } else { assets::MIC },
                Theme { text_dim: if listening { theme.text } else { theme.text_dim }, ..theme }, 28.0)
                .bg(if listening { theme.pill_hover } else { gpui_kit::transparent_black() })
                .tooltip(widgets::tip_of(mic_words.to_string(), None, theme))
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    if !processing && share::with(|ui| ui.control_stamp() == stamp && ui.live().is_some_and(|now| now.listening == listening)) {
                        press(share::Intent::Listen(!listening), cx);
                    }
                })),
            || "screen-strip-mic".to_string(),
        );
        let cancel = recording.map(|input| {
            // A painted button must not keep an old capture alive or cancel its successor.
            let input = std::rc::Rc::downgrade(&input);
            let button = round_button("screen-strip-cancel", assets::CLOSE, theme, 28.0)
                .tooltip(widgets::tip(tr!("Cancel recording"), None, Some(tr!("Esc").to_string()), theme))
                .on_click(move |_, _, cx| {
                    if let Some(input) = input.upgrade() { input.cancel(cx); }
                });
            named(button, || "screen-strip-cancel".to_string())
        });
        let pause = named(
            widgets::button_of("screen-strip-pause", &[tr!("Pause"), tr!("Resume")], usize::from(paused), widgets::Kind::Quiet, theme).px(px(6.0)).on_click(cx.listener(
                move |_, _: &ClickEvent, _, cx| {
                    if share::with(|ui| if paused { ui.control_stamp() == stamp } else { ui.control_stamp().0 == stamp.0 }) {
                        press(if paused { share::Intent::Resume } else { share::Intent::Pause }, cx);
                    }
                },
            )),
            || "screen-strip-pause".to_string(),
        );
        let stop = named(
            round_button("screen-strip-stop", assets::STOP, Theme { text_dim: theme.danger, ..theme }, 28.0)
                .tooltip(widgets::tip_of(tr!("Stop showing").to_string(), None, theme))
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    if share::with(|ui| ui.control_stamp().0 == stamp.0) { press(share::Intent::Stop, cx); }
                })),
            || "screen-strip-stop".to_string(),
        );
        let review = pending();
        let token = review.as_ref().map(|r| r.token);
        if self.displayed != token {
            self.displayed = token;
            #[cfg(target_os = "macos")]
            self.guard_pointer(token, cx);
            if let Some(review) = &review {
                let delay = std::time::Duration::from_millis(review.deadline_ms.saturating_sub(now_ms()) + 1);
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(delay).await;
                    let _ = this.update(cx, |strip, cx| {
                        if strip.displayed == token { super::screen_share::changed(cx); }
                    });
                }).detach();
            }
        }
        let session = share::with(|ui| ui.owner().map(str::to_owned)).and_then(|owner| {
            let (lease, marks, trace) = station::the_app()?.session_options(&owner)?;
            Some((owner, lease, marks, trace))
        });
        let settings = session.as_ref().and_then(|(_, lease, _marks, _trace)| host::options(lease));
        let preview = settings.is_some_and(|(o, _)| o.preview());
        let mark = share::with(|ui| host_mark(ui));
        if self.marked != mark {
            self.marked = mark;
            if mark.is_some() {
                cx.spawn(async move |_, cx| {
                    cx.background_executor().timer(std::time::Duration::from_secs(4)).await;
                    cx.update(super::screen_share::changed);
                }).detach();
            }
        }
        let card = if paused || preview { None } else {
            token.map(Card::Visual).or_else(|| live.asking.as_ref()
                .filter(|ask| !matches!(ask.kind, share::AskKind::Manual(_)))
                .map(|ask| Card::Ask(stamp.0, ask.id)))
        };
        let shortcut = match (station::the_app(), session.as_ref()) {
            (Some(app), Some((owner, lease, ..))) => app.shortcut(owner, lease, card),
            _ => { host::display(None); None }
        };
        if let Some(Card::Visual(token)) = shortcut {
            decide(self, token, true, true, cx);
        } else if let Some(ask) = live.asking.as_ref() {
            // The controller answers routine targets. A request to change
            // access also needs the selecting conversation's current offer.
            let safe = ask.kind == share::AskKind::Work && access.is_some();
            let pressed = shortcut == Some(Card::Ask(stamp.0, ask.id));
            if !paused && !preview && let Some((owner, lease, ..)) = session.as_ref()
                && let Some(app) = station::the_app()
                && (pressed || app.automatic(owner, lease, !safe))
            {
                let shown = ask.clone();
                let (owner, lease) = (owner.clone(), lease.clone());
                cx.defer(move |cx| {
                    if app.session_options(&owner).is_none_or(|v| v.0 != lease)
                        || host::options(&lease).is_some_and(|(o, _)| o.preview())
                        || !pressed && !app.automatic(&owner, &lease, !safe) { return }
                    answer_ask(&shown, stamp.0, true, true, cx);
                });
            }
        }
        let options = session.filter(|_| !paused && live.asking.is_none() && token.is_none());
        let can_work = live.reach == share::Reach::Work;
        let available = options.is_some() || access.is_some() && live.asking.is_none();
        if !available {
            self.expanded = false;
            self.more = false;
            self.granting = None;
        }
        let expanded = self.expanded;
        let toggle = round_button("screen-strip-tools", if expanded { assets::CHEVRON_LEFT } else { assets::MORE }, theme, 28.0)
            .tooltip(widgets::tip_of(if expanded { tr!("Back") } else { tr!("More") }.to_string(), None, theme))
            .on_click(cx.listener(move |strip, _: &ClickEvent, _, cx| {
                strip.expanded = !expanded;
                strip.more = false;
                strip.granting = None;
                cx.notify();
            }));
        let tools = div().flex().items_center().gap(px(3.0))
            .when_some(access.filter(|_| expanded && live.asking.is_none()), |bar, lease| {
                bar.child(named(
                    widgets::button("screen-strip-do", tr!("Act"), widgets::Kind::Quiet, theme).px(px(6.0))
                        .tooltip(tr!("Allow control of this window?"))
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            share::with(|ui| {
                                let current = control_offer(ui, cx);
                                if current.as_ref() == Some(&lease) && ui.live().is_some_and(|live| live.asking.is_none()) {
                                    ui.needs(share::Needs { authority: true, approval: false });
                                }
                            });
                            super::screen_share::changed(cx);
                        })),
                    || "screen-strip-do".to_string(),
                ))
            })
            .when_some(options.filter(|_| expanded), |mut bar, (owner, lease, marks, trace)| {
                if let Some((current, bound)) = settings {
                    let more = self.more;
                    let toggle = crate::controls::chip("screen-strip-options", if more { tr!("Back") } else { tr!("More") }, theme)
                        .on(crate::design::Tone::Floating).px(px(5.0)).selected(more)
                        .on_click(cx.listener(move |strip, _: &ClickEvent, _, cx| {
                            strip.more = !more;
                            strip.granting = None;
                            cx.notify();
                        }));
                    bar = bar.child(named(toggle, || "screen-strip-options".to_owned()));
                    if !more {
                        use ExecutionMode::*;
                        let (mode, next_mode) = match current.mode {
                            Standard => (tr!("Standard"), StepConfirm),
                            StepConfirm => (tr!("Each step"), DryRun),
                            DryRun => (tr!("Dry run"), Guide),
                            Guide => (tr!("Guide"), Standard),
                        };
                        let (pace, next_pace) = match current.pace {
                            ActionPacing::Standard => (tr!("Normal"), ActionPacing::Fast),
                            ActionPacing::Fast => (tr!("Fast"), ActionPacing::Calm),
                            ActionPacing::Calm => (tr!("Calm"), ActionPacing::Standard),
                        };
                        let (policy, next_policy) = match current.policy {
                            AppControlPolicy::Ask => (tr!("Ask"), AppControlPolicy::ShowOnly),
                            AppControlPolicy::ShowOnly => (tr!("Show only"), AppControlPolicy::Always),
                            AppControlPolicy::Always => (tr!("Always"), AppControlPolicy::NeverAsk),
                            AppControlPolicy::NeverAsk => (tr!("Never ask"), AppControlPolicy::Ask),
                        };
                        let pending = self.granting.as_ref() == Some(&(lease.clone(), next_policy));
                        let policy = if self.failed { tr!("Retry") } else if pending {
                            if next_policy == AppControlPolicy::Always { tr!("Always allow") } else { tr!("Never ask") }
                        } else { policy };
                        for (id, label, next, tip) in [
                            ("screen-strip-mode", mode, host::Options { mode: next_mode, ..current }, tr!("Execution mode")),
                            ("screen-strip-pace", pace, host::Options { pace: next_pace, ..current }, tr!("Action speed")),
                            ("screen-strip-policy", policy, host::Options { policy: next_policy, ..current },
                                tr!("Access for this app. Risky actions still require approval.")),
                        ] {
                            let policy = id == "screen-strip-policy";
                            if policy && !bound { continue }
                            let lease = lease.clone();
                            let owner = owner.clone();
                            let button = crate::controls::chip(id, label, theme).on(crate::design::Tone::Floating).px(px(5.0))
                                .selected(if policy { pending || current.policy != AppControlPolicy::Ask }
                                    else if id == "screen-strip-mode" { current.mode != Standard }
                                    else { current.pace != ActionPacing::Standard })
                                .tooltip(widgets::tip_of(tip.to_string(), None, theme))
                                .on_click(cx.listener(move |strip, _: &ClickEvent, _, cx| {
                                    if !share::with(|ui| ui.control_stamp() == stamp && ui.is_of(&owner))
                                        || station::the_app().and_then(|app| app.session_options(&owner)).is_none_or(|v| v.0 != lease)
                                    { return }
                                    if policy && !pending && matches!(next.policy, AppControlPolicy::Always | AppControlPolicy::NeverAsk) {
                                        strip.granting = Some((lease.clone(), next.policy));
                                    } else {
                                        strip.granting = None;
                                        strip.failed = !host::change(&lease, current, next);
                                        if !strip.failed && next.preview() && let Some(app) = station::the_app() {
                                            app.set_visual_control(false);
                                        }
                                    }
                                    cx.notify();
                                }));
                            bar = bar.child(named(button, move || id.to_string()));
                        }
                        return bar;
                    }
                }
                // On a control lease Marks only changes presentation. It must never
                // grant visual input, even though the host shares one opt-in with annotations.
                let visible = cx.try_global::<Panels>().is_none_or(|panels| panels.hidden_marks != Some(stamp.0));
                let control = station::the_app().is_some_and(|app| app.visual_control_enabled());
                for (id, label, active) in [
                    ("screen-strip-marks", tr!("Marks"), if can_work { visible } else { marks }),
                    ("screen-strip-visual", tr!("Visual"), control),
                    ("screen-strip-trace", tr!("Trace"), trace),
                ] {
                    if id == "screen-strip-visual" && (!can_work || preview) { continue; }
                    let owner = owner.clone();
                    let lease = lease.clone();
                    let button = crate::controls::chip(id, label, theme).on(crate::design::Tone::Floating).px(px(5.0)).selected(active)
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            if !share::with(|ui| ui.control_stamp() == stamp && ui.is_of(&owner)) { return; }
                            if let Some(app) = station::the_app()
                                && let Some((current, m, t)) = app.session_options(&owner)
                                && current == lease && (m, t) == (marks, trace)
                            {
                                match id {
                                    "screen-strip-visual" => {
                                        if app.visual_control_enabled() == control { app.set_visual_control(!control); }
                                    }
                                    "screen-strip-marks" if can_work => {
                                        cx.default_global::<Panels>().hidden_marks = visible.then_some(stamp.0);
                                        super::screen_share::changed(cx);
                                    }
                                    "screen-strip-marks" => app.set_session_options(&owner, &lease, !m, t),
                                    _ => app.set_session_options(&owner, &lease, m, !t),
                                }
                                cx.notify();
                            }
                        }));
                    bar = bar.child(named(button, move || id.to_string()));
                }
                bar
            });
        let bar = div().flex_none().h(px(BAR_HEIGHT as f32 - 8.0)).w_full()
            .pl(px(10.0)).pr(px(2.0)).flex().items_center().gap(px(2.0))
            .shaped(Form::Round).bg(theme.card).edged(crate::design::edge_on(&theme, theme.card))
            .when(!expanded, |bar| bar.child(drag))
            .when(expanded, |bar| bar.child(div().id("screen-strip-controls").flex_1().min_w_0().overflow_x_scroll().child(tools)))
            .when(token.is_some(), |bar| {
                let badge = div().flex_none().shaped(Form::Round).bg(theme.pill_hover).px(px(8.0)).py(px(2.0))
                    .text_color(theme.warn).text_size(px(12.0)).child(tr!("Review"));
                bar.child(named(badge, || "screen-strip-review".to_owned()))
            })
            .children(cancel)
            .child(mic)
            .when(available, |bar| bar.child(named(toggle, || "screen-strip-tools".into())))
            .child(pause)
            .child(stop);
        let root = div().size_full().flex().flex_col().gap(px(6.0)).p(px(4.0)).child(named(bar, || "screen-strip".to_string()));
        let root = match live.asking.as_ref() {
            Some(ask) => root.child(ask_card(ask, stamp.0, &live.agent, theme, cx)),
            None => root.when_some(review, |root, review| root.child(visual_ask_card(review, theme, cx))),
        };
        root.into_any_element()
    }
}

/// A visual decision must belong to this share and to the exact preview being shown.
fn pending() -> Option<ReviewSnapshot> {
    let owner = share::with(|ui| {
        let live = ui.live()?;
        if live.paused.is_some() || live.asking.is_some() || live.reach != share::Reach::Work { return None; }
        ui.owner().map(str::to_owned)
    })?;
    let app = station::the_app()?;
    let review = app.pending_visual_review()?;
    let current = app.overlay(&owner, |_, session| session.review(now_ms()).map(|r| r.token()))??;
    (current == review.token && now_ms() < review.deadline_ms).then_some(review)
}

fn asking_now() -> bool {
    share::with(|ui| ui.live().is_some_and(|live| live.asking.is_some())) || pending().is_some()
}

fn decide(strip: &mut Strip, token: Token, approve: bool, keyboard: bool, cx: &mut App) {
    let Some(app) = station::the_app() else { return };
    let approve = approve && !share::with(|ui| ui.owner().map(str::to_owned))
        .and_then(|owner| station::the_app()?.session_options(&owner))
        .and_then(|(lease, ..)| host::options(&lease)).is_some_and(|(o, _)| o.preview());
    if strip.displayed != Some(token) || pending().is_none_or(|review| review.token != token) { return; }
    #[cfg(target_os = "macos")]
    let pointer = strip.pointer.take();
    #[cfg(not(target_os = "macos"))]
    let _ = keyboard;
    cx.spawn(async move |cx| {
        cx.background_executor().spawn(async move {
            #[cfg(target_os = "macos")]
            let approve = {
                let clicked = pointer.is_some_and(|guard| guard.answered());
                approve && (keyboard || clicked)
            };
            if approve {
                if app.approve_visual_token(token).is_err() { eprintln!("cursio: visual action was not confirmed"); }
            } else {
                app.reject_visual_token(token);
            }
        }).await;
        cx.update(super::screen_share::changed);
    }).detach();
}

fn visual_ask_card(review: ReviewSnapshot, theme: Theme, cx: &mut Context<Strip>) -> impl IntoElement {
    let token = review.token;
    let reject = named(widgets::button("screen-visual-reject", tr!("Reject · Esc"), widgets::Kind::Quiet, theme)
        .on_click(cx.listener(move |strip, _: &ClickEvent, _, cx| decide(strip, token, false, false, cx))),
        || "screen-visual-reject".to_owned());
    let approve = named(widgets::button("screen-visual-approve", tr!("Approve · Ctrl+Enter"), widgets::Kind::Secondary, theme) // words-allow: exact keyboard shortcut
        .on_click(cx.listener(move |strip, _: &ClickEvent, _, cx| decide(strip, token, true, false, cx))),
        || "screen-visual-approve".to_owned());
    named(widgets::card(theme).p(px(12.0)).flex().flex_col().gap(px(6.0))
        .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text)
            .child(super::call_screen::visual_title(&review.action)))
        .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.warn)
            .child(SharedString::from(review.summary.replace(['\r', '\n', '\t'], " "))))
        .child(div().flex().justify_end().gap(px(8.0)).child(reject).child(approve)),
        || "screen-strip-ask".to_owned())
}

/// The question under the strip, with its answers: the Thread names the same step. During a guarded review only this panel can answer it.
fn answer_ask(shown: &share::Ask, generation: u64, allow: bool, hands_free: bool, cx: &mut App) {
    let request = share::with(|ui| {
        if allow && shown.kind == share::AskKind::Work && control_offer(ui, cx).is_none() {
            return None;
        }
        if hands_free && ui.live()?.paused.is_some() { return None }
        let request = super::screen_share::authority::answer(ui, generation, shown, allow);
        #[cfg(target_os = "macos")]
        if hands_free && request.is_some() && shown.kind != share::AskKind::Work {
            crate::screen::attended_mac::review::accept_current();
        }
        request
    });
    if let Some(request) = request { share::send(request); }
    super::screen_share::changed(cx);
}

fn ask_card(ask: &share::Ask, generation: u64, agent: &str, theme: Theme, cx: &mut Context<Strip>) -> impl IntoElement {
    let said = super::screen_card::question(ask, agent);
    let shown = ask.clone();
    let answer = move |allow: bool, cx: &mut App| answer_ask(&shown, generation, allow, false, cx);
    let decline = answer.clone();
    let (no, yes) = if said.by_hand { (tr!("Skip"), tr!("Done")) } else { (tr!("Don't allow"), tr!("Allow")) };
    let refuse = named(
        widgets::button("screen-strip-refuse", no, widgets::Kind::Quiet, theme).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| decline(false, cx))),
        || "screen-strip-refuse".to_string(),
    );
    // A step that asks for a yes of its own is not offered as the thing to do: its button is the quiet kind of filled, not the primary one.
    let kind = if said.warns { widgets::Kind::Secondary } else { widgets::Kind::Primary };
    let allow = named(
        widgets::button("screen-strip-allow", yes, kind, theme).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| answer(true, cx))),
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

fn window_place(live: &share::Live) -> Option<share::Rect> {
    match live.scope {
        share::Scope::Window { .. } => live.frame.filter(|r| r.w > 0.0 && r.h > 0.0),
        share::Scope::Display { .. } => None,
    }
}

fn overlay<R>(ui: &share::Ui, read: impl FnOnce(Option<share::Rect>, Option<&share::visual::Badge<'_>>, &AnnotationScene) -> R) -> Option<R> {
    let live = ui.live()?;
    if live.paused.is_some() || !matches!(live.scope, share::Scope::Window { .. }) { return None; }
    station::the_app()?.overlay(ui.owner()?, |place, session| {
        let now = now_ms();
        use crate::screen::attended_visual::plan::VisualAction;
        let badge = session.review(now).and_then(|review| share::visual::badge(review, now)).and_then(|mut badge| {
            let pointer = |step: &VisualAction| matches!(step, VisualAction::Click { .. } | VisualAction::DoubleClick { .. }
                | VisualAction::Drag { .. } | VisualAction::Scroll { .. } | VisualAction::Hover { .. });
            if let VisualAction::Batch(batch) = &badge.action {
                // A batch spans the whole window. Only draw a real step's pointer.
                let step = batch.actions.iter().find(|step| pointer(step))?;
                let anchor = session.anchor()?;
                (badge.crosshair, badge.end) = step.points(anchor).ok()?;
                badge.crop = anchor.bounds;
            } else if !pointer(&badge.action) { return None }
            Some(badge)
        });
        read(place, badge.as_ref(), session.annotations())
    })
}

fn host_mark(ui: &share::Ui) -> Option<share::Rect> {
    if ui.live()?.paused.is_some() { return None }
    station::the_app()?.pointer_mark(ui.owner()?)
}

fn overlay_target(ui: &share::Ui) -> Option<share::Rect> {
    if let Some(rect) = host_mark(ui) { return Some(rect) }
    // A full-display border alone covers the target in the system window list.
    // Open that panel only while there is something to point out or review.
    overlay(ui, |_, badge, scene| {
        if let Some(badge) = badge {
            return Some(share::Rect::new(badge.crosshair.0, badge.crosshair.1, 1.0, 1.0));
        }
        let area = scene.bounds()?;
        Some(share::Rect::new(area.x, area.y, area.width, area.height))
    }).flatten()
}

impl Render for Marks {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (mark, ask, overlay) = share::with(|ui| {
            let mark = guide::panel_mark(ui).map(|(mark, area)| (mark.clone(), area));
            let place = ui.live().and_then(window_place);
            let plan = overlay(ui, |current, badge, scene| OverlayPlan::new(&self.whole, self.ceiling, current.or(place), badge, scene))
                .unwrap_or_else(|| OverlayPlan::new(&self.whole, self.ceiling, place, None, &AnnotationScene::default()));
            (mark, ui.live().and_then(|live| live.asking.clone()), plan)
        });
        let within = (self.whole.w, self.whole.h);
        let reviewing = overlay.reviewing();
        let mut root = overlay.render(theme);
        if reviewing { return root; }
        // What the agent points at, with what it calls it and says of it; and what it is about to work, with the step it is about to take, in the colour of what is not only shown. The
        // question's element is on top.
        let mut things: Vec<(share::Rect, String, String, bool)> = Vec::new();
        if let Some(rect) = share::with(|ui| host_mark(ui)) {
            things.push((rect, String::new(), String::new(), false));
        }
        if let Some((mark, Some(area))) = &mark {
            let display = share::Rect::new(0.0, 0.0, within.0, within.1);
            let area = local(area, &self.whole, self.ceiling);
            let element = local(&mark.rect, &self.whole, self.ceiling);
            if let Some(step) = guide::layout(area, element, display, RING_GAP) {
                root = guide::draw(root, theme, step, &mark.label);
            }
        }
        if let Some((mark, None)) = mark {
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
        root
    }
}

// ---- keeping the panels ----------------------------------------------------------------------------------------------------

/// One panel that is open.
struct Opened {
    handle: AnyWindowHandle,
    /// The display the marks lie over, as the system counts it, and how high the main display was when they were laid out: where a thing is on the display is counted from that height, so a
    /// main display that was made another size moves every ring, whichever display it lies over.
    over: Option<(Frame, f64)>,
}

/// The two panels, and what they were opened with.
#[derive(Default)]
struct Panels {
    theme: Option<Theme>,
    selecting: Option<(WeakEntity<ChatView>, u64)>,
    pending_access: Option<(u64, Access)>,
    listening: bool,
    hidden_marks: Option<u64>,
    strip: Option<Opened>,
    marks: Option<Opened>,
}

impl Global for Panels {}

/// Keep no Thread alive for the floating panel. A failed selection from
/// another Thread must leave the current window's controls with its owner.
pub(super) fn selected(session: u64, cx: &mut Context<ChatView>) {
    let view = cx.entity().downgrade();
    cx.default_global::<Panels>().selecting = Some((view, session));
}

/// A grant may arrive after the picker is gone. Consume its preference only
/// on the direct Starting -> Live transition for the selecting conversation.
pub(super) fn after_grant(starting: u64, access: Access, cx: &mut App) {
    cx.default_global::<Panels>().pending_access = Some((starting, access));
}

fn apply_access(cx: &mut App) {
    let Some((starting, access)) = cx.global::<Panels>().pending_access else { return };
    let (generation, waiting) = share::with(|ui| (ui.control_stamp().0, matches!(ui.step(), share::Step::Starting(_))));
    if generation == starting && waiting { return }
    cx.global_mut::<Panels>().pending_access = None;
    if starting.checked_add(1) != Some(generation) { return }
    let Some(owner) = share::with(|ui| {
        if ui.control_stamp().0 != generation || control_offer(ui, cx).is_none() { return None }
        ui.owner().map(str::to_owned)
    }) else { return };
    match access {
        Access::Act => {
            let asked = share::with(|ui| ui.control_stamp().0 == generation && ui.is_of(&owner)
                && ui.needs(share::Needs { authority: true, approval: false }));
            if asked { super::screen_share::changed(cx); }
        }
        Access::Point | Access::Watch => {
            if let Some(app) = station::the_app()
                && let Some((lease, marks, trace)) = app.session_options(&owner)
                && marks != (access == Access::Point)
            {
                app.set_session_options(&owner, &lease, access == Access::Point, trace);
            }
        }
    }
}

fn control_offer(ui: &share::Ui, cx: &App) -> Option<share::Command> {
    let (view, session) = cx.try_global::<Panels>()?.selecting.as_ref()?;
    let thread = view.upgrade()?;
    let owner = crate::screen::attended::thread_name(thread.entity_id().as_u64());
    let chat = thread.read(cx);
    if chat.attended_agent(cx).is_none() || chat.share_generation(cx) != *session || chat.share_agent(cx)? != ui.live()?.agent {
        return None;
    }
    super::screen_share::authority::offer(ui, &owner, chat.screen_call(), chat.in_conversation())
}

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
    let wake: share::Wake = Arc::new(move || {
        if let Ok(tell) = tell.lock() {
            let _ = tell.unbounded_send(());
        }
    });
    if let Some(station) = station::the_app() { station.on_overlay_change(wake.clone()); }
    host::listen(wake.clone());
    share::on_change(wake);
    cx.spawn(async move |cx| {
        while told.next().await.is_some() {
            while told.try_recv().is_ok() {}
            cx.update(|cx| super::screen_share::changed(cx));
        }
    })
    .detach();
    // A display that is plugged in, unplugged or made another size or scale does not say anything to the share, and the panels stand where the system left them: the strip is brought back into sight
    // and the marks go to the display of what they mark. The task is after the news, as the share's are, so that no window is changed in the middle of the system's own update.
    cx.observe_displays(|_, cx| {
        cx.spawn(async move |cx| {
            cx.update(displays_changed);
        })
        .detach();
    })
    .detach();
}

fn open_strip(theme: Theme, asking: bool, cx: &mut App) -> Option<Opened> {
    let (area, ceiling) = panel::area(crate::flavour::scripted());
    let height = strip_height(asking);
    // Place the capsule on the shared window once. Subsequent drags belong
    // to the person, even while the target moves.
    let frame = share::with(|ui| ui.live().and_then(window_place)).and_then(|rect| {
        let displays = displays_now();
        let wholes: Vec<_> = displays.iter().map(|display| display.whole).collect();
        let display = &displays[display_of(&rect, &wholes, ceiling)?];
        let mut frame = first_frame(&display.free, height);
        frame.x = rect.x + (rect.w - frame.w) / 2.0;
        frame.y = ceiling - rect.y - EDGE - height;
        Some(in_sight(&frame, &[display.free]))
    }).unwrap_or_else(|| first_frame(&area, height));
    let mut options = panel::options(frame, ceiling, false);
    options.is_movable = true;
    // The screen controls stay above floating windows, on every Space and beside a full-screen window, so that what says an agent is looking is in sight wherever the person goes; and
    // left out of what the system shares of the screen, so that the agent is not shown its own strip.
    match panel::open_share(options, theme.appearance, frame, false, cx, move |window, cx| {
        cx.new(|_cx: &mut Context<Strip>| {
            let strip = _cx.weak_entity();
            let keys = _cx.intercept_keystrokes(move |event, window, cx| {
                let key = &event.keystroke;
                let approve = key.key == "enter" && key.modifiers == gpui_kit::Modifiers::control();
                if !approve && !(key.key == "escape" && key.modifiers == gpui_kit::Modifiers::none()) { return; }
                if !approve && let Some(input) = Recording::current(cx) {
                    if !crate::key_repeat::repeats(window, key) { input.cancel(cx); }
                    cx.stop_propagation();
                    window.prevent_default();
                    return;
                }
                let Some(token) = strip.upgrade().and_then(|view| view.read(cx).displayed) else { return };
                if !crate::key_repeat::repeats(window, key) {
                    let _ = strip.update(cx, |strip, cx| decide(strip, token, approve, true, cx));
                }
                cx.stop_propagation();
                window.prevent_default();
            });
            #[cfg(not(target_os = "macos"))]
            let _ = window;
            #[cfg(target_os = "macos")]
            {
                _cx.observe_window_bounds(window, |_, window, _| {
                    let asking = asking_now();
                    publish_strip(Native::of(window).as_ref(), asking);
                }).detach();
                publish_strip(Native::of(window).as_ref(), asking);
            }
            Strip { _keys: Some(keys), ..Strip::new(theme) }
        })
    }) {
        Ok((handle, _)) => Some(Opened { handle, over: None }),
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
    match panel::open_share(options, theme.appearance, whole, true, cx, move |_, cx| cx.new(|_| Marks::new(theme, whole, ceiling))) {
        Ok((handle, _)) => Some(Opened { handle, over: Some((whole, ceiling)) }),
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

/// The displays as the system counts them, the one with the menu bar first (a test says its own: no screen is there to be plugged in or taken out).
fn displays_now() -> Vec<crate::quick_terminal::Display> {
    #[cfg(test)]
    if let Some(told) = PRETENDED.with(|slot| slot.borrow().clone()) {
        return told;
    }
    crate::quick_terminal::displays(crate::flavour::scripted())
}

#[cfg(test)]
std::thread_local! {
    static PRETENDED: std::cell::RefCell<Option<Vec<crate::quick_terminal::Display>>> = const { std::cell::RefCell::new(None) };
}

/// The displays a test says there are, until it lets go of this (the tests may share a thread, one after the other).
#[cfg(test)]
pub(super) struct Pretended;

#[cfg(test)]
impl Pretended {
    pub(super) fn new(displays: Vec<crate::quick_terminal::Display>) -> Self {
        PRETENDED.with(|slot| *slot.borrow_mut() = Some(displays));
        Self
    }

    /// The displays are these now.
    pub(super) fn now(&self, displays: Vec<crate::quick_terminal::Display>) {
        PRETENDED.with(|slot| *slot.borrow_mut() = Some(displays));
    }
}

#[cfg(test)]
impl Drop for Pretended {
    fn drop(&mut self) {
        PRETENDED.with(|slot| *slot.borrow_mut() = None);
    }
}

/// Which display the marks lie over and how high the main display was when they were laid out, for the tests.
#[cfg(test)]
pub(super) fn marks_over(cx: &App) -> Option<(Frame, f64)> {
    cx.try_global::<Panels>()?.marks.as_ref()?.over
}

/// The strip is as high as what it says needs, its top edge where the person has it, and in sight (`strip_frame`): when a question made it taller, and when the displays changed, for nothing else here
/// would bring back a strip that a display took with it. The window is taken out of the update and changed by a task that does nothing else, after it: changed in the middle of an update, GPUI would
/// not hear of its new size and would draw the strip clipped to the old one (`macos::native`).
fn fit_strip(opened: &Opened, asking: bool, displays_moved: bool, cx: &mut App) {
    let Ok(Some(native)) = opened.handle.update(cx, |_, window, _| Native::of(window)) else {
        #[cfg(target_os = "macos")]
        publish_strip(None, false);
        return;
    };
    let Some(now) = native.frame() else {
        #[cfg(target_os = "macos")]
        publish_strip(None, false);
        return;
    };
    let frees: Vec<Frame> = displays_now().iter().map(|display| display.free).collect();
    if let Some(frame) = strip_frame(&now, asking, displays_moved, &frees) {
        #[cfg(target_os = "macos")]
        publish_strip(None, false);
        let handle = opened.handle;
        cx.spawn(async move |cx| {
            // A withdrawal or a replacement strip can precede this deferred resize.
            let current = handle.update(cx, |_, _, _| {
                asking_now() == asking
            });
            if !matches!(current, Ok(true)) { return }
            native.show(&Look { frame, shapes: Vec::new(), parts: None });
            #[cfg(target_os = "macos")]
            publish_strip(Some(&native), asking);
        }).detach();
    } else {
        #[cfg(target_os = "macos")]
        publish_strip(Some(&native), asking);
    }
}

/// AppKit can constrain the requested frame or move it without a share event.
/// The event tap uses Quartz points measured down from the primary display.
#[cfg(target_os = "macos")]
fn publish_strip(native: Option<&Native>, asking: bool) {
    let screens = crate::macos::displays();
    let rect = review_rect(native.and_then(Native::frame), asking, screens.first().map(|d| d.whole.y + d.whole.h));
    crate::screen::attended_mac::review::position(rect);
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn review_rect(frame: Option<Frame>, asking: bool, ceiling: Option<f64>) -> Option<(f64, f64, f64, f64)> {
    let frame = frame?;
    let top = ceiling? - frame.y - frame.h;
    (asking && usable(&frame) && top.is_finite() && (frame.h - strip_height(true)).abs() <= 0.5)
        .then_some((frame.x, top, frame.w, frame.h))
}

/// Brings the panels to what the share asks of the screen now: both are opened for a share that goes on and closed for one that does not; the strip grows for a question and the marks go to the
/// display of what is pointed at. Nothing where no Thread has begun a share in this app.
pub(super) fn sync(cx: &mut App) {
    keep(false, cx);
}

/// The displays are not what they were (one was plugged in or taken out, or made another size or scale): the same, and the strip is brought into sight whatever its height, the marks go where what they
/// mark is now, and are not drawn where it is on no display.
fn displays_changed(cx: &mut App) {
    share::with(|ui| {
        if ui.point_area != share::PointArea::Standard && ui.live().is_some_and(|live| live.marking.is_some()) {
            ui.apply(share::Event::Unmarked);
        }
    });
    keep(true, cx);
}

fn keep(displays_moved: bool, cx: &mut App) {
    if !cx.has_global::<Panels>() {
        return;
    }
    let mut held = std::mem::take(cx.global_mut::<Panels>());
    let mut lost = false;
    if let Some(theme) = held.theme {
        let reviewing = pending().is_some();
        match share::with(|ui| {
            let mut wanted = plan(ui.step())?;
            if reviewing {
                wanted.asking = true;
                wanted.pointed = overlay_target(ui);
                return Some(wanted);
            }
            if !wanted.asking && ui.point_area != share::PointArea::Standard {
                wanted.pointed = guide::panel_mark(ui).and_then(|(mark, area)| guide::target(area?, mark.rect));
            }
            if !wanted.asking && held.hidden_marks == Some(ui.control_stamp().0) {
                wanted.pointed = None;
            } else {
                wanted.pointed = wanted.pointed.or_else(|| overlay_target(ui));
            }
            Some(wanted)
        }) {
            None => {
                host::display(None);
                held.hidden_marks = None;
                #[cfg(target_os = "macos")]
                crate::screen::attended_mac::review::position(None);
                for opened in [held.strip.take(), held.marks.take()].into_iter().flatten() {
                    close(opened, cx);
                }
            }
            Some(plan) => {
                match &held.strip {
                    Some(strip) => fit_strip(strip, plan.asking, displays_moved, cx),
                    None => held.strip = open_strip(theme, plan.asking, cx),
                }
                // Over the display that holds what is pointed at, and over none where it is on none.
                let wanted = plan.pointed.and_then(|rect| {
                    let displays = displays_now();
                    let ceiling = crate::quick_terminal::ceiling(&displays);
                    let wholes: Vec<Frame> = displays.iter().map(|display| display.whole).collect();
                    display_of(&rect, &wholes, ceiling).map(|index| (wholes[index], ceiling))
                });
                let kept = matches!((&held.marks, &wanted), (Some(marks), Some(over)) if marks.over == Some(*over));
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
        // What is heard for the agent from the app that a window was handed to is heard only while this strip is up, and it is what the person sees and presses over that app: the model is told whether it is, and a strip that
        // could not be opened or is gone hands the screen back (`Intent::Back`) at once, which shuts the microphone and holds the lease back. Nothing brings the hand-over back by itself.
        let up = held.strip.is_some();
        lost = share::with(|ui| {
            ui.strip_is(up);
            ui.handed_without_strip()
        });
    }
    *cx.global_mut::<Panels>() = held;
    apply_access(cx);
    if lost {
        super::screen_share::press(share::Intent::Back, cx);
    }
}
