//! A call owns the lifetime of its floating controls. The panel never owns
//! the call, the Thread or the main window.
use super::*;
use crate::call_panel::{Model, What};
use crate::controls;
use crate::voice::turns::{Mode, Phase};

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
    levels: Vec<f32>,
}

fn visible(active: bool, foreground: bool, in_thread: bool) -> bool {
    active && !(foreground && in_thread)
}

fn microphone(muted: Option<bool>) -> Option<Action> {
    muted.map(|on| Action::Mute(!on))
}

fn face(model: &Model, theme: Theme) -> Option<Face> {
    let (status, muted, levels) = match &model.what {
        What::Intro { .. } => return None,
        What::Call { snapshot: s } => {
            if matches!(s.phase, Phase::Ended(_) | Phase::Paused(_)) { return None }
            let off = s.muted || (!s.listening && !s.armed);
            let status = match s.phase {
                _ if s.muted => tr!("Muted"),
                Phase::Speaking => tr!("Speaking"),
                _ if s.listening => tr!("Listening"),
                Phase::Idle | Phase::Editing => tr!("Muted"),
                _ => tr!("Working"),
            };
            let toggle = (s.mode == Mode::HandsFree && s.phase != Phase::Editing || s.listening).then_some(off);
            (status, toggle, if s.listening && !off { s.levels.clone() } else { Vec::new() })
        }
        #[cfg(target_os = "macos")]
        What::Direct { stage, mic, .. } => {
            use crate::codex_bridge::subscription::Stage;
            match stage {
                Stage::Connecting => (tr!("Working"), None, Vec::new()),
                Stage::Listening => {
                    let off = mic.requested || mic.applied;
                    (if off { tr!("Muted") } else { tr!("Listening") }, Some(mic.requested),
                        if off { Vec::new() } else { mic.levels() })
                }
                _ => return None,
            }
        }
    };
    Some(Face { theme, status, muted, levels, elapsed: model.elapsed.map_or(0, |time| time.as_secs()) })
}

#[derive(Default)]
struct Floating(std::collections::HashMap<u64, u64>);
impl gpui_kit::Global for Floating {}

pub(super) fn replaces_inline(chat: u64, cx: &App) -> bool {
    cx.try_global::<Floating>().is_some_and(|shown| shown.0.contains_key(&chat))
}

pub(crate) struct Orb {
    view: WeakEntity<Pill>,
    _lease: Entity<()>,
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
    if let Some(view) = orb.as_ref().and_then(|orb| orb.view.upgrade()) {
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
    let Ok((handle, view)) = crate::panel::open_voice(WIDTH, HEIGHT, theme.appearance, cx, |_, cx| {
        cx.new(|_| Pill { face: next, press: Box::new(press) })
    }) else { return };
    cx.observe_release(&lease, move |_, cx| {
        let shown = cx.default_global::<Floating>();
        if shown.0.get(&owner.as_u64()) == Some(&id) {
            shown.0.remove(&owner.as_u64());
            cx.notify(owner);
        }
        let _ = handle.update(cx, |_, window, _| {
            if let Some(native) = crate::panel::Native::of(window) { native.forget(); }
            window.remove_window();
        });
    }).detach();
    cx.default_global::<Floating>().0.insert(owner.as_u64(), id);
    cx.notify(owner);
    *orb = Some(Orb { view: view.downgrade(), _lease: lease });
}

impl Render for Pill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Face { theme, status, elapsed, muted, levels } = &self.face;
        let theme = *theme;
        let toggle = microphone(*muted);
        let off = muted.unwrap_or(true);
        let body = div().id("voice-orb-return").flex_1().min_w_0().h_full().flex().items_center()
            .gap(px(controls::SM)).cursor_pointer().tooltip(widgets::tip(tr!("Back to Thread"), None, None, theme))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| (this.press)(Action::Return, cx)))
            .child(call_strip::meter(levels, 5, !off && !levels.is_empty(), theme))
            .child(div().flex_1().min_w_0().truncate().child(*status))
            .child(div().text_color(theme.text_dim).child(format!("{}:{:02}", elapsed / 60, elapsed % 60)));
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
