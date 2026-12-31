//! One private panel below the shared window. Only the instruction field
//! asks for keyboard focus. Approval opens above the controls, and a separate
//! click-through layer marks the target on its own display.

mod input;

use super::{screen_ask, voice_orb};
use crate::screen::attended_guard::controls::{self as host, ActionPacing, AppControlPolicy, Card, ExecutionMode};
use super::screen_overlay::OverlayPlan;
use crate::screen::attended_host::station;
use crate::screen::attended_visual::{ReviewSnapshot, canvas::AnnotationScene, plan::VisualAction, review::{Token, now_ms}};
use super::screen_card::{Access, app_name, scope_words};
use super::*;
use crate::panel::{self, Look, Native};
use crate::quick_terminal::{overlap, usable};
use crate::screen::attended_ui as share;
use crate::shell::{guide, strip_voice::Recording};
use crate::summon::Frame;
use futures::StreamExt as _;
use gpui_kit::{AnyWindowHandle, CursorStyle, Global, MouseDownEvent, px};

const STRIP_WIDTH: f64 = 540.0;
const BAR_HEIGHT: f64 = 46.0;
const ASK_HEIGHT: f64 = 64.0;
const DRAWER_GAP: f64 = 6.0;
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

/// In display coordinates measured down from the top, keep the bottom
/// of the bar in place as the drawer rises above it.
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
/// side by side, and otherwise moved as little as it takes to be wholly on
/// the display holding most of it or the nearest remaining display.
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

/// Resize in top-down display coordinates, leaving a dragged panel alone
/// until its content or the available screen space changes.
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
    BAR_HEIGHT + if asking { ASK_HEIGHT + DRAWER_GAP } else { 0.0 }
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
    draft: Option<input::Draft>,
    mic_down: Option<(u64, Instant)>,
    mic_held: bool,
    displayed: Option<Token>,
    expanded: bool,
    more: bool,
    granting: Option<(String, AppControlPolicy)>,
    failed: bool,
    marked: Option<share::Rect>,
    pulse: Option<u64>,
    thread: Option<(u64, Subscription)>,
    _keys: Option<Subscription>,
    #[cfg(target_os = "macos")]
    pointer: Option<crate::screen::attended_mac::review::Review<'static>>,
}

impl Strip {
    pub(super) fn new(theme: Theme) -> Self {
        Strip {
            theme, draft: None, mic_down: None, mic_held: false, displayed: None, _keys: None, expanded: false, more: false, granting: None, failed: false, marked: None, pulse: None, thread: None,
            #[cfg(target_os = "macos")]
            pointer: None,
        }
    }

    /// A short press keeps the existing tap-to-record behaviour. Holding
    /// starts the same microphone and releasing finishes only this share.
    fn hold_mic(&mut self, stamp: (u64, u64), cx: &mut Context<Self>) {
        self.mic_held = false;
        let began = Instant::now();
        self.mic_down = Some((stamp.0, began));
        cx.spawn(async move |strip, cx| {
            cx.background_executor().timer(Duration::from_millis(220)).await;
            strip.update(cx, |strip, cx| {
                if strip.mic_down == Some((stamp.0, began)) && Recording::current(cx).is_none()
                    && share::with(|ui| ui.control_stamp() == stamp && ui.live().is_some_and(|live| !live.listening))
                {
                    strip.mic_held = true;
                    press(share::Intent::Listen(true), cx);
                }
            }).ok();
        }).detach();
    }

    fn release_mic(&mut self, cx: &mut Context<Self>) {
        if let Some((generation, _)) = self.mic_down.take() && self.mic_held
            && share::with(|ui| ui.control_stamp().0 == generation && ui.live().is_some())
        {
            press(share::Intent::Listen(false), cx);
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

/// One answer of the question above the strip, or one of its controls: a press that is taken as the person's own, the same as the Thread's.
fn press(intent: share::Intent, cx: &mut App) {
    super::screen_share::press(intent, cx);
}

/// A painted control names a specific call and share. Re-read both when
/// clicked. A stale call button never falls through to Thread dictation.
#[derive(Clone, Copy, PartialEq)]
struct CallMic {
    owner: (bool, u64),
    muted: bool,
    offer: bool,
    label: &'static str,
}

fn calling_view(cx: &App) -> Option<Entity<ChatView>> {
    let (view, session) = cx.try_global::<Panels>()?.selecting.as_ref()?;
    let view = view.upgrade()?;
    let thread = crate::screen::attended::thread_name(view.entity_id().as_u64());
    let chat = view.read(cx);
    if chat.share_generation(cx) != *session || !chat.in_conversation() { return None }
    let call = call_strip::identity(chat.call.as_ref())?;
    let agent = chat.share_agent(cx)?;
    share::with(|ui| {
        (ui.is_of(&thread) && ui.call_of(&thread).is_none_or(|id| id == call.1)
            && ui.live()?.agent == agent).then_some(view)
    })
}

/// Keep the standalone voice panel as a fallback whenever the share
/// panel failed to open or belongs to a different Thread or call.
pub(super) fn joins(chat: &Entity<ChatView>, model: &crate::call_panel::Model, cx: &App) -> bool {
    cx.try_global::<Panels>().is_some_and(|panels| panels.strip.is_some())
        && calling_view(cx).as_ref() == Some(chat)
        && call_strip::identity(chat.read(cx).call.as_ref()) == call_strip::identity(Some(model))
}

fn call_mic(cx: &App) -> Option<(Entity<ChatView>, CallMic, crate::call_panel::CallPanelEvent)> {
    use crate::call_panel::What;
    let view = calling_view(cx)?;
    let thread = crate::screen::attended::thread_name(view.entity_id().as_u64());
    let chat = view.read(cx);
    let model = chat.call.as_ref()?;
    let owner = call_strip::identity(Some(model))?;
    let window = match &model.what {
        What::Call { snapshot } if snapshot.mode == crate::voice::turns::Mode::HandsFree => false,
        #[cfg(any(target_os = "macos", windows))]
        What::Direct { stage: crate::codex_bridge::subscription::Stage::Listening, window, .. } => *window,
        _ => return None,
    };
    let action = call_strip::header_actions(model).into_iter().find(|action| !action.danger)?;
    let state = share::with(|ui| {
        if !ui.is_of(&thread) || ui.call_of(&thread).is_some_and(|id| id != owner.1)
            || chat.share_agent(cx)? != ui.live()?.agent { return None }
        Some(CallMic { owner, muted: model.user_muted(), label: action.label,
            offer: window && ui.during_call_offer(&thread, owner.1).is_some() })
    })?;
    Some((view, state, action.event?))
}

fn press_call(stamp: (u64, u64), shown: CallMic, bind: bool, cx: &mut App) {
    let Some((view, current, mut event)) = call_mic(cx) else { return };
    if current != shown || share::with(|ui| ui.control_stamp()) != stamp { return }
    if bind {
        if !current.offer { return }
        #[cfg(any(target_os = "macos", windows))]
        { event = crate::call_panel::CallPanelEvent::DirectWindow; }
    }
    view.update(cx, |_, cx| cx.emit(ChatEvent::Call(event)));
    cx.refresh_windows();
}

impl Render for Strip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let Some((live, stamp, access, hud, progress)) = share::with(|ui| {
            Some((ui.live()?.clone(), ui.control_stamp(), control_offer(ui, cx), super::call_screen::floating_hud(ui)?, ui.hud()?.step))
        }) else {
            // The share is over and the window is about to go.
            return div().into_any_element();
        };
        let review = pending().filter(|review| !needs_marks(&review.action)
            || cx.try_global::<Panels>().is_some_and(|panels| panels.marked_review == Some(review.token)));
        let token = review.as_ref().map(|r| r.token);
        let missing = cx.try_global::<Panels>().is_some_and(|panels| panels.missing_marks == Some(stamp.0))
            && token.is_none() && live.asking.is_none() && live.paused.is_none();
        let asking = token.is_some() || live.asking.is_some();
        let input = self.input(stamp.0, &live.agent, window, cx);
        let refused = self.draft.as_ref().is_some_and(|draft| draft.refused);
        let recording = Recording::current(cx);
        let processing = recording.is_some() && !live.listening;
        let selected = cx.try_global::<Panels>().and_then(|panels| panels.selecting.as_ref()?.0.upgrade());
        if self.thread.as_ref().map(|(id, _)| *id) != selected.as_ref().map(|view| view.entity_id().as_u64()) {
            self.thread = selected.map(|view| (view.entity_id().as_u64(), cx.observe(&view, |_, _, cx| cx.notify())));
        }
        let chat = calling_view(cx);
        let joined = chat.as_ref().and_then(|chat| voice_orb::joined(chat, cx));
        let signal = chat.as_ref().and_then(|view| view.read(cx).call.as_ref()).map(voice_orb::Signal::of);
        let call = call_mic(cx).map(|(_, mic, _)| mic);
        let paused = live.paused.is_some();
        let listening = call.map_or(live.listening, |mic| !mic.muted);
        let extension = if !asking && !paused {
            share::with(|ui| ui.owner().map(str::to_owned)).and_then(|owner| {
                let app = station::the_app()?;
                let (lease, ..) = app.session_options(&owner)?;
                app.expiring(&lease).then_some((app, owner, lease))
            })
        } else { None };
        let subject = if asking {
            tr!("Needs you").to_string()
        } else if missing {
            format!("{} · {}", tr!("Preview"), tr!("Try again"))
        } else if extension.is_some() {
            tr_f!("Expires in {time}", time = tr!("1 minute")).to_string()
        } else if refused {
            tr!("Message not sent").to_string()
        } else if paused && signal.is_some() {
            tr!("Paused").to_owned()
        } else if hud.warn {
            hud.status.clone()
        } else if processing {
            tr!("Processing voice input…").to_string()
        } else if recording.is_some() {
            tr!("Listening…").to_string()
        } else if let Some(signal) = signal {
            let recent = share::with(|ui| ui.recent_marker().map(|m| m.kind));
            let pointing = recent == Some(share::hud::Action::Point) || live.marking.as_ref().is_some_and(|mark| !mark.doing);
            let acting = progress.is_some() || live.marking.as_ref().is_some_and(|mark| mark.doing)
                || matches!(recent, Some(share::hud::Action::Click | share::hud::Action::Type | share::hud::Action::Scroll));
            super::call_screen::combined_step(signal, paused, acting, pointing).to_owned()
        } else if live.reach == share::Reach::Look {
            tr!("View only").to_string()
        } else if hud.settling {
            tr!("Settling").to_string()
        } else if let Some(mark) = &live.marking {
            screen_ask::step_text(&mark.says, &mark.label)
        } else if progress.is_some() {
            tr!("Working").to_string()
        } else {
            tr!("Control allowed").to_string()
        };
        let subtitle = match progress {
            Some((step, total)) if !missing && (asking || !hud.warn) => tr_f!("Step {step} of {total} · {status}", step = step, total = total, status = subject),
            _ => subject,
        };
        let title = if missing { format!("{} · {}", tr!("Marks"), tr!("Unavailable")) } else { scope_words(&live.scope) };
        let mut detail = format!("{} · {} · {}", head_words(&live), title, hud.status);
        if !hud.hint.is_empty() { detail.push_str(&format!(" · {}", hud.hint)); }
        if missing { detail.push_str(&format!(" · {subtitle}")); }
        let warning = missing || asking || refused || hud.warn || extension.is_some();
        let dot = widgets::dot(if warning { theme.waiting } else { theme.done }, 7.0);
        let mode = signal.map(|_| {
            let marks = share::with(|ui| station::the_app()?.session_options(ui.owner()?).map(|(_, marks, _)| marks));
            let word = if live.reach == share::Reach::Work { tr!("Act") }
                else if marks == Some(true) { tr!("Point") } else { tr!("Watch") };
            div().flex_none().rounded_full().bg(theme.pill_hover).px(px(5.0)).text_size(px(11.0)).text_color(theme.text).child(word)
        });
        let orb = signal.map(|signal| {
            let orb = div().id("screen-strip-orb").flex_none().child(signal.orb(22.0, theme));
            if let Some(joined) = joined.clone() {
                let orb = orb.cursor_pointer().tooltip(widgets::tip(tr!("Back to Thread"), None, None, theme))
                    .on_click(move |_, _, cx| joined.press(voice_orb::Action::Return, cx));
                named(orb, || "voice-orb-return".into())
            } else { orb }
        });
        let drag = named(
            div().id("screen-strip-drag").w(px(150.0)).min_w_0().h_full().flex().items_center().gap(px(8.0))
                .cursor(CursorStyle::OpenHand)
                .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    if event.click_count == 1 {
                        cx.default_global::<Panels>().dragged = true;
                        window.start_window_move();
                    }
                })
                .tooltip(widgets::tip_of(detail, None, theme))
                .child(dot)
                .child(div().flex_1().min_w_0().flex().flex_col()
                    .child(div().truncate().text_size(px(12.5)).line_height(px(16.0)).font_weight(crate::theme::medium())
                        .text_color(theme.text).child(title))
                    .child(div().flex().min_w_0().items_center().gap(px(4.0)).line_height(px(14.0))
                        .children(mode)
                        .child(div().min_w_0().truncate().text_size(px(11.0))
                            .text_color(if warning { theme.warn } else { theme.text_dim }).child(subtitle)
                            .when(token.is_some(), |el| named(el, || "screen-strip-review".to_owned()))))),
            || "screen-strip-drag".to_string(),
        );
        let combined = signal.is_some();
        let sending = !combined && listening && recording.is_some();
        let toggle = joined.as_ref().and_then(|joined| Some((joined.clone(), joined.microphone(cx)?)));
        let mic_words = if let Some((_, voice_orb::Action::Mute(on))) = &toggle {
            if *on { tr!("Mute microphone") } else { tr!("Unmute microphone") }
        } else if let Some(mic) = call {
            mic.label
        } else if combined { tr!("Microphone unavailable") }
        else if processing { tr!("Processing voice input…") } else if sending { tr!("Send voice input") }
            else if listening { tr!("Turn the microphone off") } else { tr!("Speak to the agent") };
        let muted = call.is_some_and(|mic| mic.muted);
        let ink = if muted { theme.danger.opacity(0.78) } else if listening { theme.text } else { theme.text_dim };
        let mic = named(
            round_button("screen-strip-mic", if sending { assets::SEND } else { assets::MIC },
                Theme { text_dim: ink, ..theme }, 28.0)
                .relative().when(muted, |button| button.child(ChatView::mic_slash(ink)))
                .bg(if listening { theme.pill_hover } else { gpui_kit::transparent_black() })
                .tooltip(widgets::tip_of(mic_words.to_string(), None, theme))
                .on_mouse_down(MouseButton::Left, cx.listener(move |strip, _, _, cx| {
                    strip.mic_held = false;
                    if !combined && !processing && !listening { strip.hold_mic(stamp, cx); }
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(|strip, _, _, cx| strip.release_mic(cx)))
                .on_mouse_up_out(MouseButton::Left, cx.listener(|strip, _, _, cx| strip.release_mic(cx)))
                .on_click(cx.listener(move |strip, event: &ClickEvent, _, cx| {
                    if matches!(event, ClickEvent::Mouse(_)) && strip.mic_held { return }
                    if let Some((joined, action)) = &toggle {
                        if share::with(|ui| ui.control_stamp()) == stamp { joined.press(*action, cx); }
                        return;
                    }
                    if let Some(mic) = call { return press_call(stamp, mic, false, cx) }
                    if !combined && calling_view(cx).is_none() && !processing && share::with(|ui| ui.control_stamp() == stamp && ui.live().is_some_and(|now| now.listening == listening)) {
                        press(share::Intent::Listen(!listening), cx);
                    }
                })),
            || "screen-strip-mic".to_string(),
        );
        let mic = mic.when(joined.is_some(), |button| named(button, || "voice-orb-mic".into()));
        let end = joined.map(|joined| {
            let button = round_button("voice-orb-end", assets::CALL_END, Theme { text_dim: theme.danger, ..theme }, 28.0)
                .tooltip(widgets::tip(tr!("End call"), None, None, theme))
                .on_click(move |_, _, cx| joined.press(voice_orb::Action::End, cx));
            named(button, || "voice-orb-end".into())
        });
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
            crate::controls::destructive_button("screen-strip-stop", tr!("Stop"), true, theme)
                .shaped(Form::Round).px(px(10.0)).icon(Icon::empty().path(assets::STOP))
                .tooltip(if live.reach == share::Reach::Work { tr!("Stop showing (Esc ×2)") } else { tr!("Stop showing") })
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    if share::with(|ui| ui.control_stamp().0 == stamp.0) { press(share::Intent::Stop, cx); }
                })),
            || "screen-strip-stop".to_string(),
        );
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
        let recent = share::with(|ui| ui.recent_marker().map(|marker| (marker.serial, marker.at)));
        if self.pulse != recent.map(|pair| pair.0) {
            self.pulse = recent.map(|pair| pair.0);
            if let Some((serial, at)) = recent {
                cx.spawn(async move |strip, cx| {
                    let delay = share::hud::RECENT.saturating_sub(at.elapsed());
                    cx.background_executor().timer(delay).await;
                    let _ = strip.update(cx, |strip, cx| {
                        if strip.pulse == Some(serial) { super::screen_share::changed(cx); }
                    });
                }).detach();
            }
        }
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
            let watching = cx.try_global::<Panels>().and_then(|panels| panels.choice)
                .is_some_and(|(generation, mode)| generation == stamp.0 && !mode.acts());
            let safe = !watching && ask.kind == share::AskKind::Work && access.is_some();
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
        let available = !asking && (options.is_some() || access.is_some());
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
                                            app.set_session_options(&owner, &lease, false, trace);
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
                let control = marks;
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
                                        app.set_session_options(&owner, &lease, !control, t);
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
        let bar = div().flex_none().h(px(BAR_HEIGHT as f32)).w_full()
            .pl(px(12.0)).pr(px(7.0)).flex().items_center().gap(px(4.0))
            .shaped(Form::Round).bg(theme.card).edged(crate::design::edge_on(&theme, theme.card))
            .children(orb)
            .when(!expanded, |bar| bar.child(drag)
                .child(div().flex_none().w(px(1.0)).h(px(20.0)).bg(design::edge_on(&theme, theme.card)))
                .child(input)
                .when_some(call.filter(|mic| mic.offer && !asking && !preview), |bar, mic| {
                    let button = crate::controls::chip("screen-strip-link-call", tr!("Allow voice control"), theme)
                        .on(crate::design::Tone::Floating).px(px(5.0))
                        .tooltip(widgets::tip_of(tr!("Allow control and talk").to_string(), None, theme))
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| press_call(stamp, mic, true, cx)));
                    bar.child(named(button, || "screen-strip-link-call".into()))
                }))
            .when(expanded, |bar| bar.child(div().id("screen-strip-controls").flex_1().min_w_0().overflow_x_scroll().child(tools)))
            .when_some(extension, |bar, (app, owner, lease)| {
                let button = crate::controls::chip("screen-strip-extend", tr!("Extend"), theme)
                    .on(crate::design::Tone::Floating).px(px(5.0))
                    .on_click(move |_, _, _| app.extend(owner.clone(), lease.clone(), stamp));
                bar.child(named(button, || "screen-strip-extend".into()))
            })
            .child(mic).children(end).children(cancel)
            .when(available, |bar| bar.child(named(toggle, || "screen-strip-tools".into())))
            .child(pause).child(stop);
        let root = div().size_full().flex().flex_col().justify_end().gap(px(DRAWER_GAP as f32));
        let root = match live.asking.as_ref() {
            Some(ask) => root.child(ask_card(ask, stamp.0, &live.agent, theme, cx)),
            None => root.when_some(review, |root, review| root.child(visual_ask_card(review, theme, cx))),
        };
        root.child(named(bar, || "screen-strip".to_string())).into_any_element()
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
    let Some(review) = pending().filter(|r| strip.displayed == Some(token) && r.token == token) else { return };
    if approve && needs_marks(&review.action) && !cx.try_global::<Panels>().is_some_and(|panels|
        panels.marked_review == Some(token) && marks_ready(panels, token, cx))
    {
        reject_unmarked(&review, false, |token| app.reject_visual_token(token));
        let panels = cx.default_global::<Panels>();
        panels.marked_review = None;
        panels.missing_marks = Some(share::with(|ui| ui.control_stamp().0));
        host::display(None);
        return;
    }
    #[cfg(target_os = "macos")]
    let pointer = strip.pointer.take();
    let target = share::with(|ui| overlay(ui, |place, badge, _| {
        let badge = badge.filter(|badge| badge.token == token)?;
        Some((ui.control_stamp(), badge.pointer(place?)?))
    }).flatten());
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
                if app.approve_visual_token(token).is_err() {
                    eprintln!("cursio: visual action was not confirmed");
                } else if let Some((stamp, target)) = target {
                    share::with(|ui| ui.note_visual_target(stamp, target));
                }
            } else {
                app.reject_visual_token(token);
            }
        }).await;
        cx.update(super::screen_share::changed);
    }).detach();
}

fn drawer(title: String, detail: String, deny: Button, approve: Button, theme: Theme) -> impl IntoElement {
    let title = super::screen_choose::target::label(&title);
    let detail = super::screen_choose::target::label(&detail);
    let tip = format!("{title}\n{detail}");
    let words = div().id("screen-strip-question").flex_1().min_w_0().flex().flex_col().gap(px(2.0))
        .tooltip(widgets::tip_of(tip, None, theme))
        .child(div().truncate().text_size(px(13.0)).font_weight(crate::theme::medium()).text_color(theme.text).child(title))
        .child(div().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(detail));
    let panel = named(widgets::card(theme).relative().w_full().h(px(ASK_HEIGHT as f32)).flex_none().px(px(10.0))
        .flex_row().items_center().gap(px(8.0))
        .child(div().flex_none().size(px(26.0)).shaped(Form::Round).bg(design::fade(theme.warn, 0.16))
            .flex().items_center().justify_center().child(glyph(assets::HAND, 14.0, theme.warn)))
        .child(words).child(deny).child(approve), || "screen-strip-ask".to_owned());
    widgets::eased(widgets::moves(), panel, "screen-strip-drawer", widgets::FADE,
        |panel, progress| panel.top(px((1.0 - progress) * DRAWER_GAP as f32)).opacity(progress))
}

fn visual_ask_card(review: ReviewSnapshot, theme: Theme, cx: &mut Context<Strip>) -> impl IntoElement {
    use crate::screen::attended_visual::plan::VisualAction;
    let token = review.token;
    let reject = named(widgets::button("screen-visual-reject", tr!("Deny"), widgets::Kind::Quiet, theme)
        .tooltip(tr!("Reject · Esc"))
        .on_click(cx.listener(move |strip, _: &ClickEvent, _, cx| decide(strip, token, false, false, cx))),
        || "screen-visual-reject".to_owned());
    let approve = named(widgets::button("screen-visual-approve", tr!("Approve"), widgets::Kind::Primary, theme)
        .tooltip(tr!("Approve · Ctrl+Enter"))
        .on_click(cx.listener(move |strip, _: &ClickEvent, _, cx| decide(strip, token, true, false, cx))),
        || "screen-visual-approve".to_owned());
    // The host redacts typed text and supplies a checked batch summary.
    // Keep the action type independent of the agent's description.
    let title = match &review.action {
        VisualAction::Click { .. } => tr!("Click the marked target?"),
        VisualAction::DoubleClick { .. } => tr!("Double-click the marked target?"),
        VisualAction::Drag { .. } => tr!("Drag between the marked points?"),
        VisualAction::Scroll { .. } => tr!("Scroll at the marked point?"),
        VisualAction::Hover { .. } => tr!("Hover over the marked target?"),
        VisualAction::TypeText { .. } => tr!("Insert text?"),
        VisualAction::Key { .. } => tr!("Press these keys?"),
        VisualAction::Wait { .. } => tr!("Wait?"),
        VisualAction::Batch(_) => tr!("Approve these steps?"),
    };
    let detail = if review.summary.trim().is_empty() {
        super::call_screen::visual_title(&review.action).to_owned()
    } else { review.summary };
    drawer(title.to_owned(), detail, reject, approve, theme)
}

/// During a guarded review only this panel can answer the question.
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
    let (no, yes) = if said.by_hand { (tr!("Skip"), tr!("Done")) } else { (tr!("Deny"), tr!("Approve")) };
    let refuse = named(
        widgets::button("screen-strip-refuse", no, widgets::Kind::Quiet, theme).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| decline(false, cx))),
        || "screen-strip-refuse".to_string(),
    );
    let allow = named(
        widgets::button("screen-strip-allow", yes, widgets::Kind::Primary, theme).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| answer(true, cx))),
        || "screen-strip-allow".to_string(),
    );
    let (title, detail) = match ask.kind {
        share::AskKind::Target | share::AskKind::Risky(_) => {
            let step = screen_ask::step_words(&ask.target);
            let title = if ask.target.action == "click" && !ask.target.label.trim().is_empty() {
                tr_f!("Click “{label}”?", label = ask.target.label)
            } else {
                tr_f!("{step}?", step = step)
            };
            let detail = match ask.kind {
                share::AskKind::Risky(share::Risk::Send) => tr!("Sends content · this step only"),
                share::AskKind::Risky(share::Risk::Delete) => tr!("Deletes content · this step only"),
                share::AskKind::Risky(share::Risk::Permission) => tr!("Changes permissions · this step only"),
                share::AskKind::Risky(share::Risk::Payment) => tr!("Makes a payment · this step only"),
                _ => tr!("Only this step in the shared window"),
            };
            (title, detail.to_owned())
        }
        _ => (said.title, said.says),
    };
    drawer(title, detail, refuse, allow, theme)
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
        let badge = session.review(now).and_then(|review| share::visual::badge(review, now)).and_then(|mut badge| {
            if let VisualAction::Batch(batch) = &badge.action {
                // A batch spans the whole window. Only draw a real step's pointer.
                let step = batch.actions.iter().find(|step| needs_marks(step))?;
                let anchor = session.anchor()?;
                (badge.crosshair, badge.end) = step.points(anchor).ok()?;
                badge.crop = anchor.bounds;
            } else if !needs_marks(&badge.action) { return None }
            Some(badge)
        });
        read(place, badge.as_ref(), session.annotations())
    })
}

fn needs_marks(action: &VisualAction) -> bool {
    match action {
        VisualAction::Batch(batch) => batch.actions.iter().any(needs_marks),
        VisualAction::Click { .. } | VisualAction::DoubleClick { .. } | VisualAction::Drag { .. }
            | VisualAction::Scroll { .. } | VisualAction::Hover { .. } => true,
        _ => false,
    }
}

/// A recent pointer or a different review's badge cannot stand in for the
/// current target. Use the same projection as the passive window's render.
fn marks_ready(panels: &Panels, token: Token, cx: &App) -> bool {
    let Some(marks) = panels.marks.as_ref() else { return false };
    let Some((whole, ceiling)) = marks.over else { return false };
    if !cx.windows().iter().any(|w| w.window_id() == marks.handle.window_id()) { return false }
    let displays = displays_now();
    if crate::quick_terminal::ceiling(&displays) != ceiling || !displays.iter().any(|d| d.whole == whole) { return false }
    share::with(|ui| overlay(ui, |place, badge, scene| {
        let Some(badge) = badge.filter(|badge| badge.token == token) else { return false };
        let display = flip(whole, ceiling);
        badge.end.is_none_or(|(x, y)| share::Rect::new(display.x, display.y, display.w, display.h).holds(x, y))
            && OverlayPlan::new(&whole, ceiling, place, Some(badge), scene).reviewing()
    }).unwrap_or(false))
}

fn reject_unmarked(review: &ReviewSnapshot, ready: bool, reject: impl FnOnce(Token)) -> bool {
    if ready || !needs_marks(&review.action) { return false }
    reject(review.token);
    true
}

#[test]
fn failed_marks_open_closes_only_the_review_needing_a_pointer() {
    use crate::screen::attended_visual::{plan::{ActionBatch, NormPoint, SurfaceAnchor, SurfaceRect}, review::VisualReview};
    let anchor = SurfaceAnchor { window_id: 1, generation: "g".into(), display_id: 1, scale_factor: 1.,
        bounds: SurfaceRect { x: 0., y: 0., width: 100., height: 100. }, frame_sha256: "ab".repeat(32) };
    let wait = VisualAction::Wait { ms: 100 };
    let click = VisualAction::Click { at: NormPoint { u: 0.5, v: 0.5 } };
    let batch = VisualAction::Batch(ActionBatch { actions: vec![wait.clone(), click.clone()], deadline_ms: 5000 });
    for action in [click, batch, wait] {
        let mut pending = VisualReview::prepare(anchor.clone(), action.clone(), "").unwrap();
        let review = ReviewSnapshot { token: pending.token(), action, summary: String::new(), deadline_ms: pending.deadline_ms() };
        assert!(!reject_unmarked(&review, true, |_| panic!()));
        let blocked = reject_unmarked(&review, false, |token| pending.reject(token).unwrap());
        assert_eq!(blocked, !matches!(review.action, VisualAction::Wait { .. }));
        assert_eq!(pending.approve(review.token, now_ms()).is_err(), blocked);
    }
}

fn host_mark(ui: &share::Ui) -> Option<share::Rect> {
    if ui.live()?.paused.is_some() { return None }
    station::the_app()?.pointer_mark(ui.owner()?)
}

fn overlay_target(ui: &share::Ui) -> Option<share::Rect> {
    if let Some(rect) = host_mark(ui) { return Some(rect) }
    if let Some(marker) = ui.recent_marker() { return Some(marker.rect) }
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
        let (mark, ask, overlay, recent) = share::with(|ui| {
            let mark = guide::panel_mark(ui).map(|(mark, area)| (mark.clone(), area));
            let place = ui.live().and_then(window_place);
            let mut verified = place;
            let plan = overlay(ui, |current, badge, scene| {
                verified = current;
                OverlayPlan::new(&self.whole, self.ceiling, current.or(place), badge, scene)
            })
                .unwrap_or_else(|| OverlayPlan::new(&self.whole, self.ceiling, place, None, &AnnotationScene::default()));
            let recent = ui.recent_marker().filter(|marker| Some(marker.window) == verified).cloned();
            (mark, ui.live().and_then(|live| live.asking.clone()), plan, recent)
        });
        let within = (self.whole.w, self.whole.h);
        let reviewing = overlay.reviewing();
        let mut root = overlay.render(theme);
        if reviewing { return root; }
        if let Some(marker) = recent {
            let guide = mark.as_ref().is_some_and(|(mark, _)| !mark.doing);
            root = super::screen_overlay::feedback(root, theme, &marker, &self.whole, self.ceiling, guide);
            if !guide { return root }
        }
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
                    .border_color(if doing { theme.accent } else { theme.waiting })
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
    choice: Option<(u64, Access)>,
    talk: Option<(u64, u64)>,
    listening: bool,
    hidden_marks: Option<u64>,
    marked_review: Option<Token>,
    missing_marks: Option<u64>,
    anchor: Option<share::Rect>,
    dragged: bool,
    strip: Option<Opened>,
    marks: Option<Opened>,
}

impl Global for Panels {}

pub(super) fn active_mode(generation: u64, cx: &App) -> Access {
    match cx.try_global::<Panels>().and_then(|panels| panels.choice) {
        Some((selected, Access::ActBlockRisk)) if selected == generation => Access::ActBlockRisk,
        _ => Access::Act,
    }
}

/// Keep no Thread alive for the floating panel. A failed selection from
/// another Thread must leave the current window's controls with its owner.
pub(super) fn selected(session: u64, cx: &mut Context<ChatView>) {
    let view = cx.entity().downgrade();
    let panels = cx.default_global::<Panels>();
    panels.selecting = Some((view, session));
    panels.dragged = false;
    panels.anchor = None;
    panels.choice = None;
    panels.talk = None;
}

/// Do not change the call identity while the host is authorizing an Act
/// grant. A cancelled, replaced or refused attempt cannot open the mic.
pub(super) fn talk_when_ready(picker: &super::screen_choose::Picker, window: u32, cx: &mut Context<ChatView>) {
    let owner = crate::screen::attended::thread_name(cx.entity_id().as_u64());
    let attempt = share::with(|ui| {
        let grant = ui.window_grant()?;
        (grant.owner == owner && grant.window == window && grant.call.is_none()
            && grant.attempt.0 > picker.generation).then_some(grant.attempt)
    });
    cx.default_global::<Panels>().talk = attempt;
}

/// The bridge confirms the native arm. A view or strip still opening
/// cannot consume a queued send or grant a second lease.
fn finish_window(cx: &mut App) {
    let Some(grant) = share::with(|ui| ui.window_grant().cloned()) else { return };
    let valid = cx.global::<Panels>().selecting.as_ref().is_some_and(|(view, session)| {
        let Some(thread) = view.upgrade() else { return false };
        let chat = thread.read(cx);
        chat.attended_agent(cx).is_some() && chat.share_generation(cx) == *session
            && (!grant.access.acts() || chat.can_hand_over_share(grant.call))
    });
    let mut stop = None;
    let ready = share::with(|ui| {
        if ui.window_grant()?.attempt != grant.attempt { return None }
        if !valid || (grant.armed && ui.live().is_some() && !ui.strip_up()) {
            let why = share::EndWhy::Refused(tr!("Choose window").to_string());
            ui.apply(share::Event::Ended(why.clone()));
            stop = Some(share::Request::Stop(why));
            return None;
        }
        let done = ui.finish_window()?;
        Some((done, ui.control_stamp()))
    });
    if let Some(stop) = stop { share::send(stop); }
    let Some((done, stamp)) = ready else { return };
    cx.global_mut::<Panels>().choice = Some((stamp.0, done.access));
    if cx.global_mut::<Panels>().talk.take() == Some(done.attempt)
        && let Some((view, session)) = cx.global::<Panels>().selecting.clone()
    {
        view.update(cx, |chat, cx| {
            let current = chat.share_generation(cx) == session && share::with(|ui| {
                ui.control_stamp() == stamp && ui.is_of(&done.owner) && ui.live().is_some_and(|live| {
                    live.paused.is_none() && chat.share_agent(cx).as_deref() == Some(live.agent.as_str())
                })
            });
            if current && chat.can_share_and_talk(cx) { chat.converse(true, cx); }
        }).ok();
    }
    if let Some(input) = done.sent && let Some(app) = station::the_app() { app.submitted_turn(&done.owner, stamp, input); }
}

/// Keep the opt-out local to the selected share. It never writes an
/// application policy or changes how manual and protected fields are handled.
fn blocked_step(ui: &mut share::Ui, choice: Option<(u64, Access)>) -> Option<share::Request> {
    let (generation, Access::ActBlockRisk) = choice? else { return None };
    if ui.control_stamp().0 != generation { return None }
    let ask = ui.live()?.asking.as_ref()?;
    if !matches!(ask.kind, share::AskKind::Risky(_)) { return None }
    ui.intend(share::Intent::Refuse(ask.id))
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

/// Native panel frames are measured up from the bottom of the main
/// display. Reflect them into the same coordinates as the shared window.
fn flip(frame: Frame, ceiling: f64) -> Frame {
    Frame { y: ceiling - frame.y - frame.h, ..frame }
}

fn dock(rect: share::Rect, area: Frame, ceiling: f64, height: f64) -> Frame {
    let width = STRIP_WIDTH.min(area.w);
    let below = ceiling - rect.y - rect.h - EDGE - height;
    let above = ceiling - rect.y + EDGE;
    let frame = Frame {
        x: rect.x + (rect.w - width) / 2.0,
        y: if below < area.y && above + height <= area.y + area.h { above } else { below },
        w: width, h: height,
    };
    in_sight(&frame, &[area])
}

fn docked(rect: share::Rect, ceiling: f64, height: f64) -> Option<Frame> {
    let displays = displays_now();
    let wholes: Vec<_> = displays.iter().map(|display| display.whole).collect();
    let display = &displays[display_of(&rect, &wholes, ceiling)?];
    Some(dock(rect, display.free, ceiling, height))
}

fn open_strip(theme: Theme, asking: bool, cx: &mut App) -> Option<Opened> {
    let (area, ceiling) = panel::area(crate::flavour::scripted());
    let height = strip_height(asking);
    let frame = share::with(|ui| ui.live().and_then(window_place))
        .and_then(|rect| docked(rect, ceiling, height))
        .unwrap_or_else(|| first_frame(&area, height));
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
    // A failed passive panel leaves pointer reviews unavailable until a new preview.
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

/// Follow the selected window until the person drags the bar. Resize the
/// native panel outside GPUI's update so synchronous resize events arrive.
fn fit_strip(opened: &Opened, asking: bool, displays_moved: bool, anchor: Option<share::Rect>, cx: &mut App) {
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
    let displays = displays_now();
    let ceiling = crate::quick_terminal::ceiling(&displays);
    let frees: Vec<Frame> = displays.iter().map(|display| flip(display.free, ceiling)).collect();
    let wanted = anchor.and_then(|rect| docked(rect, ceiling, strip_height(asking))).or_else(|| {
        strip_frame(&flip(now, ceiling), asking, displays_moved, &frees).map(|frame| flip(frame, ceiling))
    });
    if let Some(frame) = wanted {
        #[cfg(target_os = "macos")]
        publish_strip(None, false);
        let handle = opened.handle;
        cx.spawn(async move |cx| {
            // A withdrawal or a replacement strip can precede this deferred resize.
            let current = handle.update(cx, |_, _, cx| {
                asking_now() == asking && anchor.is_none_or(|target| {
                    let panels = cx.global::<Panels>();
                    !panels.dragged && panels.anchor == Some(target)
                })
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
    let choice = cx.global::<Panels>().choice;
    if let Some(request) = share::with(|ui| blocked_step(ui, choice)) {
        share::send(request);
        cx.refresh_windows();
    }
    let mut held = std::mem::take(cx.global_mut::<Panels>());
    let mut lost = false;
    if let Some(theme) = held.theme {
        let review = pending();
        held.marked_review = None;
        match share::with(|ui| {
            let mut wanted = plan(ui.step())?;
            if let Some(review) = &review {
                wanted.asking = true;
                wanted.pointed = overlay(ui, |_, badge, _| {
                    let badge = badge.filter(|badge| badge.token == review.token)?;
                    Some(share::Rect::new(badge.crosshair.0, badge.crosshair.1, 1.0, 1.0))
                }).flatten();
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
            None if host::releasing_input() => {}
            None => {
                host::display(None);
                held.hidden_marks = None;
                held.missing_marks = None;
                #[cfg(target_os = "macos")]
                crate::screen::attended_mac::review::position(None);
                for opened in [held.strip.take(), held.marks.take()].into_iter().flatten() {
                    close(opened, cx);
                }
            }
            Some(plan) => {
                // Grant and move notifications update the station even when no
                // picture or highlight has ever been requested for this share.
                let target = share::with(|ui| {
                    let live = ui.live()?;
                    if let share::Scope::Window { id, .. } = live.scope
                        && let Some(place) = station::the_app().and_then(|app| app.strip_place(ui.owner()?, id))
                        && place.w > 0.0 && place.h > 0.0 && live.frame != Some(place)
                    {
                        ui.apply(share::Event::Moved(place));
                    }
                    ui.live().and_then(window_place)
                });
                let anchor = target.filter(|_| !held.dragged && (target != held.anchor || displays_moved));
                held.anchor = target;
                match &held.strip {
                    Some(strip) => fit_strip(strip, plan.asking, displays_moved, anchor, cx),
                    None => held.strip = open_strip(theme, plan.asking, cx),
                }
                // Over the display that holds what is pointed at, and over none where it is on none.
                let wanted = plan.pointed.and_then(|rect| {
                    let displays = displays_now();
                    let ceiling = crate::quick_terminal::ceiling(&displays);
                    let wholes: Vec<Frame> = displays.iter().map(|display| display.whole).collect();
                    display_of(&rect, &wholes, ceiling).map(|index| (wholes[index], ceiling))
                });
                let kept = matches!((&held.marks, &wanted), (Some(marks), Some(over)) if marks.over == Some(*over)
                    && cx.windows().iter().any(|w| w.window_id() == marks.handle.window_id()));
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
        if let Some(review) = review {
            let ready = held.strip.is_some() && needs_marks(&review.action) && marks_ready(&held, review.token, cx);
            held.marked_review = ready.then_some(review.token);
            held.missing_marks = None;
            if reject_unmarked(&review, ready, |token| {
                if let Some(app) = station::the_app() { app.reject_visual_token(token); }
            }) {
                held.missing_marks = Some(share::with(|ui| ui.control_stamp().0));
                host::display(None);
                cx.refresh_windows();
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
    finish_window(cx);
    if lost {
        super::screen_share::press(share::Intent::Back, cx);
    }
}

#[cfg(test)]
mod tests;
