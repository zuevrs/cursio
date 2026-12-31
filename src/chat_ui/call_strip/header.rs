//! The pane owns the space. The Thread owns the call and validates each
//! press against the model that is still attached to it.
use super::*;
use crate::chat_ui::voice_orb::{self, Signal};

impl Model {
    /// Capture can close for playback, recovery or a pending turn. Only a
    /// person can move the switch. Host acknowledgements can lag a click.
    pub(in crate::chat_ui) fn user_muted(&self) -> bool {
        match &self.what {
            What::Call { snapshot } => snapshot.muted || snapshot.phase == Phase::Paused(Pause::Person),
            #[cfg(any(target_os = "macos", windows))]
            What::Direct { mic, .. } => mic.requested,
            _ => false,
        }
    }

    fn header_signal(&self) -> Signal {
        if self.user_muted() { return Signal::Muted }
        match Signal::of(self) {
            Signal::Muted => Signal::Idle,
            signal => signal,
        }
    }
}

pub(in crate::chat_ui) fn actions(model: &Model) -> Vec<Pressing> {
    let (end, mic) = match &model.what {
        What::Call { snapshot } if !matches!(snapshot.phase, Phase::Ended(_)) => ("call-end", microphone(snapshot)),
        #[cfg(any(target_os = "macos", windows))]
        What::Direct { call, stage, .. } => {
            use crate::codex_bridge::subscription::Stage;
            if !matches!(stage, Stage::Listening | Stage::Connecting | Stage::Reconnecting) { return Vec::new() }
            let mic = (*stage == Stage::Listening).then(|| Pressing {
                probe: "call-direct-mic", label: if model.user_muted() { tr!("Unmute") } else { tr!("Mute") },
                event: Some(CallPanelEvent::DirectMute { call: *call, muted: !model.user_muted() }), main: true, danger: false,
            });
            ("call-direct-end", mic)
        }
        _ => return Vec::new(),
    };
    let mut ways = Vec::with_capacity(2);
    ways.extend(mic);
    // A playback interruption keeps hands-free armed. Only capture controls mute.
    if let What::Call { snapshot } = &model.what
        && snapshot.mode == Mode::HandsFree
        && let Some(mic) = ways.iter_mut().find(|way| way.probe == "call-main")
    {
        if matches!(mic.event, Some(CallPanelEvent::StopListening | CallPanelEvent::CancelPhrase)) {
            mic.label = tr!("Mute");
        } else if model.user_muted() {
            mic.label = tr!("Unmute");
        } else if mic.event == Some(CallPanelEvent::Listen) {
            mic.label = tr!("Resume");
        }
    }
    ways.push(Pressing { probe: end, label: tr!("End call"), event: Some(CallPanelEvent::End), main: false, danger: true });
    ways
}

fn bars(signal: Signal) -> [u8; 3] {
    match signal {
        Signal::Listening(level) if widgets::moves() => [7.0, 10.0, 5.0].map(|span| 3 + (span * level).round() as u8),
        Signal::Speaking => [5, 11, 7],
        Signal::Listening(_) => [4, 7, 5],
        _ => [3; 3],
    }
}

impl ChatView {
    pub(in crate::chat_ui) fn mic_slash(ink: gpui_kit::Hsla) -> impl IntoElement {
        gpui_kit::canvas(|_, _, _| {}, move |bounds, (), window, _| {
            let mut path = gpui_kit::PathBuilder::stroke(px(1.6));
            path.move_to(gpui_kit::point(bounds.left() + px(5.0), bounds.top() + px(5.0)));
            path.line_to(gpui_kit::point(bounds.right() - px(5.0), bounds.bottom() - px(5.0)));
            if let Ok(path) = path.build() { window.paint_path(path, ink); }
        }).absolute().inset_0()
    }
}

#[derive(PartialEq)]
pub(in crate::chat_ui) struct HeaderState {
    owner: Option<(bool, u64)>,
    muted: bool,
    seconds: u64,
    status: &'static str,
    levels: [u8; 3],
    microphone: Option<Pressing>,
    engine: &'static str,
}

impl ChatView {
    pub(in crate::chat_ui) fn call_header_state(&self) -> Option<HeaderState> {
        let model = self.call.as_ref()?;
        let signal = model.header_signal();
        Some(HeaderState {
            owner: identity(Some(model)),
            muted: model.user_muted(),
            seconds: model.elapsed.unwrap_or_default().as_secs(),
            status: signal.status(model),
            levels: bars(signal),
            engine: call_gear::engine(model, self.call_input),
            microphone: actions(model).into_iter().find(|way| !way.danger),
        })
    }

    pub(in crate::chat_ui) fn call_hold_button(button: gpui_kit::Stateful<Div>, shown: Option<(bool, u64)>,
        cx: &mut Context<Self>) -> gpui_kit::Stateful<Div> {
        // A hold can cross frames, including the transition into listening.
        let hold = move |this: &mut ChatView, down: bool, window: &mut Window, cx: &mut Context<ChatView>| {
            if let Some(event) = this.call_hold_event(shown, down) {
                this.call_pressed(event, window, cx);
            }
        };
        button.on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| hold(this, true, window, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(move |this, _, window, cx| hold(this, false, window, cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(move |this, _, window, cx| hold(this, false, window, cx)))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if !event.is_held && matches!(event.keystroke.key.as_str(), "space" | "enter") {
                    hold(this, true, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_key_up(cx.listener(move |this, event: &gpui_kit::KeyUpEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "space" | "enter") {
                    hold(this, false, window, cx);
                    cx.stop_propagation();
                }
            }))
    }

    fn header_press(&self, model: &Model, action: Pressing, muted: bool, cx: &mut Context<Self>) -> AnyElement {
        let id = action.probe;
        let shown = identity(Some(model));
        let theme = self.theme;
        let end = action.danger;
        let ink = if end { theme.danger } else if muted { theme.danger.opacity(0.78) } else { theme.text_dim };
        let icon = if end { assets::CALL_END } else if action.event == Some(CallPanelEvent::StopSpeaking) {
            assets::STOP
        } else { assets::MIC };
        let tip = action.label;
        let face = div().id(id).relative().size(px(24.0)).flex_none().flex().items_center().justify_center()
            .role(gpui_kit::Role::Button).aria_label(tip).rounded_full().cursor_pointer()
            .hover(move |style| style.bg(if end || muted { theme.danger.opacity(0.12) } else { design::hover(&theme, Tone::Raised) }))
            .active(move |style| style.bg(design::pressed(&theme, Tone::Raised)))
            .child(glyph(icon, 15.0, ink)).when(!end && muted, |button| button.child(Self::mic_slash(ink)))
            .tooltip(widgets::tip(tip, None, None, theme));
        let button = crate::controls::key_stop(face, &self.stop_handle(id, cx), id, &theme);
        let button = if let Some(event) = action.event {
            button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                let Some(current) = &this.call else { return };
                if identity(Some(current)) != shown || !actions(current).iter().any(|way| way.probe == id && way.event.as_ref() == Some(&event)) { return }
                this.call_pressed(event.clone(), window, cx);
                cx.refresh_windows();
            }))
        } else {
            Self::call_hold_button(button, shown, cx)
        };
        let button = button.when(!end, |button| named(button, || "call-mic".into()));
        named(button, || id.into()).into_any_element()
    }

    pub(in crate::chat_ui) fn call_capsule(&self, model: &Model, width: f32, side: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let signal = model.header_signal();
        let muted = model.user_muted();
        let owner = identity(Some(model));
        let engine = call_gear::engine(model, self.call_input);
        let time = voice_orb::timer(model.elapsed.unwrap_or_default().as_secs());
        let dot = if muted { theme.text_faint } else if self.screen_call().is_none() { theme.waiting } else { theme.done };
        let meter = div().flex_none().h(px(14.0)).flex().items_center().gap(px(1.5))
            .children(bars(signal).map(|h| div().flex_none().w(px(2.0)).h(px(h as f32)).rounded_full().bg(theme.text_dim)));
        let meter = named(named(meter, || "chat-call-chart".into()), || "chat-call-wave".into());
        let timer = div().flex_none().text_size(px(12.5)).font_weight(crate::theme::medium()).font_features(motion::tabular()).child(time.clone());
        let label = div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(engine);
        let tip = format!("{engine} · {time} · {}", signal.status(model));
        let anchor = std::rc::Rc::new(std::cell::Cell::new(None));
        let measure = anchor.clone();
        let badge = div().id("call-settings").relative().flex_1().min_w_0().h(px(24.0)).rounded_full()
            .flex().items_center().justify_center().gap(px(if width >= 140.0 { 6.0 } else { 3.0 }))
            .role(gpui_kit::Role::Button).aria_label(tr!("Call settings")).cursor_pointer()
            .hover(move |style| style.bg(design::hover(&theme, Tone::Raised)))
            .tooltip(widgets::tip_of(tip, Some(tr!("Call settings")), theme))
            .child(gpui_kit::canvas(move |bounds, _, _| {
                measure.set(Some(gpui_kit::point(bounds.right(), bounds.bottom() + px(S1))));
            }, |_, _, _, _| {}).absolute().inset_0())
            .child(widgets::dot(dot, 6.0))
            .when(width >= 80.0, |row| row.child(meter))
            .when(width >= 130.0, |row| row.child(timer))
            .when(width >= 184.0, |row| row.child(label));
        let badge = crate::controls::key_stop(badge, &self.stop_handle("call-settings", cx), "call-settings", &theme)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if identity(this.call.as_ref()) == owner && this.in_conversation() {
                    this.call_gear_open(anchor.get().unwrap_or_else(|| event.position()), width < 80.0, window, cx);
                }
            }));
        let badge = named(named(badge, || "call-settings".into()), || "call-restore".into());
        let badge = named(named(badge, || "chat-voice-call".into()), || "chat-more-wave".into());
        let badge = named(named(badge, || "chat-call-status".into()), || "chat-call-title".into());
        let controls = width >= 80.0;
        let mut capsule = div().flex_none().flex().items_center().h(px(side)).w(px(width)).rounded_full()
            .border_1().border_color(theme.card_border).bg(theme.chip).text_color(theme.text).px(px(2.0))
            .overflow_hidden().child(badge);
        if controls {
            capsule = capsule.child(div().flex_none().w(px(1.0)).h(px(14.0)).mx(px(2.0)).bg(theme.card_border))
                .children(actions(model).into_iter().map(|action| self.header_press(model, action, muted, cx)));
        }
        let capsule = named(named(capsule, || "chat-call".into()), || "chat-call-strip".into());
        let capsule = named(named(capsule, || "chat-call-stage".into()), || "chat-call-dock".into());
        let animated = widgets::eased(widgets::moves() && !widgets::step_mode() && width > side,
            capsule, "voice-expand", widgets::Dur::FAST, move |el, t| {
                let t = widgets::settle(t);
                el.w(px(side + (width - side) * t)).opacity(0.65 + 0.35 * t)
            });
        div().flex_none().w(px(width)).h(px(side)).flex().justify_end().items_center()
            .child(self.mic_with_menu(animated, theme, cx)).into_any_element()
    }
}
