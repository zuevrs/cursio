//! A call owns the lifetime of its floating controls. The panel never owns
//! the call, the Thread or the main window.
use super::*;
use crate::call_panel::{Model, What};
use crate::controls;
use crate::voice::turns::{Mode, Phase};
use gpui_kit::{Animation, AnimationExt as _, linear_color_stop, linear_gradient};

const WIDTH: f32 = 220.0;
const HEIGHT: f32 = controls::ICON_BUTTON + 2.0 * controls::SM;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Return,
    Mute(bool),
    End,
}

#[derive(Clone, PartialEq)]
struct Face {
    theme: Theme,
    status: &'static str,
    elapsed: u64,
    muted: Option<bool>,
    signal: Signal,
}

fn visible(active: bool, foreground: bool, in_thread: bool) -> bool {
    active && !(foreground && in_thread)
}

fn microphone(muted: Option<bool>) -> Option<Action> {
    muted.map(|on| Action::Mute(!on))
}

/// The stage, dock and floating controls all consume the same signal. Only
/// microphone samples drive the listening ring, even during barge-in.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Signal {
    Idle,
    Listening(f32),
    Thinking,
    Speaking,
    Muted,
    Error,
}

fn rms(levels: &[f32]) -> f32 {
    let mut energy = 0.0;
    let mut weight = 0.0;
    for (index, sample) in levels.iter().rev().take(6).enumerate() {
        let w = (6 - index) as f32;
        let level = if sample.is_finite() { sample.clamp(0.0, 1.0) } else { 0.0 };
        energy += w * level * level;
        weight += w;
    }
    (energy / weight.max(1.0_f32)).sqrt()
}

impl Signal {
    pub(super) fn of(model: &Model) -> Self {
        match &model.what {
            What::Intro { lack, .. } => if lack.is_some() { Self::Error } else { Self::Idle },
            What::Call { snapshot: s } => match s.phase {
                Phase::Paused(_) => Self::Error,
                _ if s.muted => Self::Muted,
                Phase::Idle if s.mode == Mode::HandsFree && !s.armed && !s.listening => Self::Muted,
                Phase::Speaking => Self::Speaking,
                Phase::Finalizing | Phase::Pending | Phase::Sending | Phase::Waiting => Self::Thinking,
                _ if s.listening => Self::Listening(rms(&s.levels)),
                _ => Self::Idle,
            },
            #[cfg(any(target_os = "macos", windows))]
            What::Direct { stage, mic, .. } => {
                use crate::codex_bridge::subscription::Stage;
                match stage {
                    Stage::Offer | Stage::Connecting | Stage::Reconnecting | Stage::Ended => Self::Idle,
                    Stage::Listening if mic.applied || mic.requested => Self::Muted,
                    Stage::Listening => Self::Listening(rms(&mic.levels())),
                    _ => Self::Error,
                }
            }
        }
    }

    pub(super) fn status(self, model: &Model) -> &'static str {
        #[cfg(any(target_os = "macos", windows))]
        if matches!(model.what, What::Direct { stage: crate::codex_bridge::subscription::Stage::Reconnecting, .. }) {
            return tr!("Reconnecting…")
        }
        #[cfg(any(target_os = "macos", windows))]
        if let What::Direct { stage: crate::codex_bridge::subscription::Stage::Listening, mic, .. } = &model.what
            && mic.applied != mic.requested {
            return tr!("Updating microphone…");
        }
        match self {
            Self::Idle => match &model.what {
                What::Call { snapshot } if snapshot.phase == Phase::Listening => tr!("Not listening"),
                What::Call { snapshot } => crate::call_panel::stage_word(snapshot),
                _ => tr!("Connecting"),
            },
            Self::Listening(_) => tr!("Listening"),
            Self::Thinking => tr!("Thinking"),
            Self::Speaking => tr!("Speaking"),
            Self::Muted => tr!("Mic muted"),
            Self::Error => tr!("Voice unavailable"),
        }
    }

    fn period(self) -> Option<u64> {
        match self {
            Self::Idle => Some(3800),
            Self::Thinking => Some(2600),
            // The speaker port only reports start and finish, never PCM levels.
            Self::Speaking => Some(840),
            Self::Listening(_) | Self::Muted | Self::Error => None,
        }
    }

    fn paint(self, root: Div, theme: Theme, size: f32, phase: f32) -> Div {
        let circle = |fraction: f32| {
            let inset = px(size * (1.0 - fraction) * 0.5);
            div().absolute().left(inset).top(inset).size(px(size * fraction)).rounded_full()
        };
        if matches!(self, Self::Muted | Self::Error) {
            let dim = if self == Self::Muted { 0.26 } else { 0.48 };
            return root.child(circle(0.80).bg(theme.text_faint.opacity(dim)));
        }
        let angle = std::f32::consts::TAU * phase;
        let breath = 0.5 - 0.5 * angle.cos();
        let ink = if self == Self::Speaking { theme.waiting } else { theme.accent };
        let energy = match self {
            Self::Listening(level) => level,
            Self::Speaking => breath * 0.72 + (0.5 - 0.5 * (angle * 3.0).cos()) * 0.28,
            _ => breath * 0.52,
        };
        let rim = 0.83 + energy * 0.17;
        let core = if self == Self::Speaking { 0.69 + energy * 0.10 } else { 0.72 };
        let light = mix(ink, theme.on_fill, 0.38);
        let turn = if self == Self::Thinking { phase * 360.0 } else { 0.0 };
        let fill = linear_gradient(150.0 + turn, linear_color_stop(light, 0.0), linear_color_stop(ink, 0.86));
        let mut orb = root
            .child(circle(1.0).bg(ink.opacity(0.045 + 0.08 * energy)))
            .child(circle(rim).border_1().border_color(ink.opacity(0.45 + energy * 0.48)).bg(ink.opacity(0.12)))
            .child(circle(core).bg(fill));
        if self == Self::Thinking {
            let radius = rim * 0.5 * size;
            let dot = (size * 0.055).max(2.0);
            let center = (size - dot) * 0.5;
            orb = orb.child(div().absolute().size(px(dot)).rounded_full().bg(ink)
                .left(px(center + radius * angle.sin())).top(px(center - radius * angle.cos())));
        }
        orb
    }

    pub(super) fn orb(self, size: f32, theme: Theme) -> AnyElement {
        let root = div().relative().flex_none().size(px(size));
        if !widgets::moves() {
            let still = if matches!(self, Self::Listening(_)) { Self::Listening(0.0) } else { self };
            return still.paint(root, theme, size, 0.0).into_any_element();
        }
        let Some(ms) = self.period() else {
            return self.paint(root, theme, size, 0.0).into_any_element();
        };
        if widgets::step_mode() {
            let phase = (widgets::clock_elapsed().as_millis() % ms as u128) as f32 / ms as f32;
            return self.paint(root, theme, size, phase).into_any_element();
        }
        let fps = widgets::Motion::paced(widgets::Motion::PULSE_FPS);
        let cycle = Animation::new(Duration::from_millis(ms)).repeat().with_max_fps(fps);
        root.with_animation(("voice-breath", ms), cycle, move |root, t| self.paint(root, theme, size, t)).into_any_element()
    }
}

pub(super) fn timer(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn face(model: &Model, theme: Theme) -> Option<Face> {
    let muted = match &model.what {
        What::Intro { .. } => return None,
        What::Call { snapshot: s } => {
            if matches!(s.phase, Phase::Ended(_) | Phase::Paused(_)) { return None }
            let off = s.muted;
            (s.mode == Mode::HandsFree && s.phase != Phase::Editing || s.listening).then_some(off)
        }
        #[cfg(any(target_os = "macos", windows))]
        What::Direct { stage, mic, .. } => {
            use crate::codex_bridge::subscription::Stage;
            match stage {
                Stage::Connecting | Stage::Reconnecting => None,
                Stage::Listening => Some(mic.requested),
                _ => return None,
            }
        }
    };
    let signal = Signal::of(model);
    Some(Face { theme, status: signal.status(model), muted, signal, elapsed: model.elapsed.map_or(0, |time| time.as_secs()) })
}

#[derive(Default)]
struct Floating(std::collections::HashMap<u64, (u64, Option<Joined>)>);

/// A combined panel keeps the same call lease and routes Return, Mute and
/// End through the shell's original call-number checks.
#[derive(Clone)]
pub(super) struct Joined {
    call: (bool, u64),
    pill: WeakEntity<Pill>,
}

impl Joined {
    pub(super) fn microphone(&self, cx: &App) -> Option<Action> {
        microphone(self.pill.upgrade()?.read(cx).face.muted)
    }

    pub(super) fn press(&self, action: Action, cx: &mut App) {
        if matches!(action, Action::Mute(_)) && self.microphone(cx) != Some(action) { return }
        let _ = self.pill.update(cx, |pill, cx| (pill.press)(action, cx));
    }
}

pub(super) fn joined(chat: &Entity<ChatView>, cx: &App) -> Option<Joined> {
    let (_, joined) = cx.try_global::<Floating>()?.0.get(&chat.entity_id().as_u64())?;
    let joined = joined.as_ref()?;
    (call_strip::identity(chat.read(cx).call.as_ref()) == Some(joined.call)).then(|| joined.clone())
}

impl gpui_kit::Global for Floating {}

pub(super) fn replaces_inline(chat: u64, cx: &App) -> bool {
    cx.try_global::<Floating>().is_some_and(|shown| shown.0.contains_key(&chat))
}

pub(crate) struct Orb {
    view: WeakEntity<Pill>,
    _lease: Entity<()>,
    combined: Option<Entity<Pill>>,
}

struct Pill {
    face: Face,
    press: Box<dyn Fn(Action, &mut App)>,
}

pub(crate) fn sync(
    orb: &mut Option<Orb>, chat: &Entity<ChatView>, model: &Model, foreground: bool, in_thread: bool,
    theme: Theme, cx: &mut App, press: impl Fn(Action, &mut App) + 'static,
) {
    let next = face(model, theme);
    if !visible(next.is_some(), foreground, in_thread) {
        *orb = None;
        return;
    }
    let Some(next) = next else { return };
    let combined = super::screen_strip::joins(chat, model, cx);
    if let Some(view) = orb.as_ref().filter(|orb| orb.combined.is_some() == combined).and_then(|orb| orb.view.upgrade()) {
        if view.read(cx).face != next {
            view.update(cx, |pill, cx| {
                pill.face = next;
                cx.notify();
            });
        }
        return;
    }
    let lease = cx.new(|_| ());
    let id = lease.entity_id().as_u64();
    let owner = chat.entity_id();
    let pill = Pill { face: next, press: Box::new(press) };
    let (handle, view) = if combined {
        (None, cx.new(|_| pill))
    } else {
        let Ok((handle, view)) = crate::panel::open_voice(WIDTH, HEIGHT, theme.appearance, cx, |_, cx| {
            cx.new(|_| pill)
        }) else { return };
        (Some(handle), view)
    };
    cx.observe_release(&lease, move |_, cx| {
        let shown = cx.default_global::<Floating>();
        if shown.0.get(&owner.as_u64()).is_some_and(|entry| entry.0 == id) {
            shown.0.remove(&owner.as_u64());
            cx.notify(owner);
        }
        let Some(handle) = handle else { cx.refresh_windows(); return };
        let _ = handle.update(cx, |_, window, _| {
            if let Some(native) = crate::panel::Native::of(window) { native.forget(); }
            window.remove_window();
        });
    }).detach();
    let joined = call_strip::identity(Some(model)).filter(|_| combined)
        .map(|call| Joined { call, pill: view.downgrade() });
    cx.default_global::<Floating>().0.insert(owner.as_u64(), (id, joined));
    cx.notify(owner);
    if combined { cx.refresh_windows(); }
    *orb = Some(Orb { view: view.downgrade(), _lease: lease, combined: combined.then_some(view) });
}

impl Render for Pill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Face { theme, status, elapsed, muted, signal } = &self.face;
        let theme = *theme;
        let toggle = microphone(*muted);
        let off = muted.unwrap_or(true);
        let body = div().id("voice-orb-return").flex_1().min_w_0().h_full().flex().items_center()
            .gap(px(controls::SM)).cursor_pointer().tooltip(widgets::tip(tr!("Back to Thread"), None, None, theme))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| (this.press)(Action::Return, cx)))
            .child(signal.orb(24.0, theme))
            .child(div().flex_1().min_w_0().truncate().child(*status))
            .child(div().text_color(theme.text_dim).child(timer(*elapsed)));
        let mic = controls::icon_button("voice-orb-mic", assets::MIC, theme)
            .on(Tone::Floating).selected(off).disabled(toggle.is_none())
            .tip(if off { tr!("Unmute microphone") } else { tr!("Mute microphone") }, None)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Some(action) = toggle { (this.press)(action, cx); }
            }));
        let end = controls::icon_button("voice-orb-end", assets::CALL_END, theme)
            .on(Tone::Floating).ink(theme.danger).tip(tr!("End"), None)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| (this.press)(Action::End, cx)));
        div().size_full().flex().items_center().gap(px(controls::XS)).pl(px(controls::MD)).pr(px(controls::SM))
            .rounded_full().bg(theme.overlay).border_1().border_color(theme.overlay_border)
            .text_size(px(thread_card::FIGURE)).text_color(theme.text)
            .child(named(body, || "voice-orb-return".into()))
            .child(named(mic, || "voice-orb-mic".into()))
            .child(named(end, || "voice-orb-end".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_recent_input_drives_the_live_ring() {
        assert_eq!(rms(&[]), 0.0);
        assert!(rms(&[0.0, 1.0]) > rms(&[1.0, 0.0]));
        assert_eq!(rms(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), 0.0);
        assert!((0.0..=1.0).contains(&rms(&[f32::NAN, -2.0, 3.0])));
        assert!(Signal::Listening(0.5).period().is_none());
        assert!(Signal::Muted.period().is_none() && Signal::Error.period().is_none());
    }

    #[test]
    fn only_a_live_call_away_from_its_thread_floats() {
        assert!(!visible(true, true, true));
        assert!(visible(true, true, false));
        assert!(visible(true, false, true));
        assert!(visible(true, false, false));
        assert!(!visible(false, false, false));
    }

    #[test]
    fn mute_is_an_explicit_request_and_unavailable_during_connection() {
        assert_eq!(microphone(None), None);
        assert_eq!(microphone(Some(false)), Some(Action::Mute(true)));
        assert_eq!(microphone(Some(true)), Some(Action::Mute(false)));
    }
}
