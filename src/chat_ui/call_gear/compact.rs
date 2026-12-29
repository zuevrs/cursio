use super::*;
use crate::call_panel::Model;

#[derive(Default)]
struct CaptionsHidden(bool);
impl gpui_kit::Global for CaptionsHidden {}

pub(in crate::chat_ui) fn captions_enabled(cx: &App) -> bool {
    !cx.try_global::<CaptionsHidden>().is_some_and(|hidden| hidden.0)
}

/// A Codex Thread can still be using local transcription. Only a direct
/// channel is Codex Live. Keep an external transcription provider visible.
pub(in crate::chat_ui) fn engine(model: &Model, input: Option<Provider>) -> &'static str {
    match &model.what {
        #[cfg(target_os = "macos")]
        What::Direct { .. } => tr!("Codex Live"),
        _ => match input {
            Some(provider @ Provider::External(_)) => provider.label(),
            _ => tr!("Local Voice"),
        },
    }
}

type Session = (bool, u64);

fn send(view: &WeakEntity<ChatView>, session: Session, event: CallPanelEvent, window: &mut Window, cx: &mut App) {
    let _ = view.update(cx, |this, cx| {
        this.close_small_menu(window, cx);
        if call_strip::identity(this.call.as_ref()) == Some(session) && this.in_conversation() {
            this.call_pressed(event, window, cx);
        }
    });
}

fn engines(view: WeakEntity<ChatView>, session: Session, current: &'static str, theme: Theme) -> PopupMenuItem {
    // Switching the audio destination requires the normal Settings and
    // consent path. Never mark the new engine live on a menu click.
    let open = view.clone();
    menu_item(move |_, _| {
        let options = [("chat-call-gear-live", tr!("Codex Live")), ("chat-call-gear-local", tr!("Local Voice"))];
        let buttons = options.map(|(id, label)| {
            let view = view.clone();
            let button = crate::controls::segment(id, label, label == current, theme)
                .min_w_0().flex_1().px(px(S1)).justify_center()
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    if label != current { send(&view, session, CallPanelEvent::OpenOwnSettings, window, cx); }
                });
            named(button, move || id.into())
        });
        crate::controls::segmented(theme).w_full().children(buttons)
    }).on_click(move |_, window, cx| send(&open, session, CallPanelEvent::OpenOwnSettings, window, cx))
}

fn captions(view: WeakEntity<ChatView>, session: Session, on: bool, theme: Theme) -> PopupMenuItem {
    menu_item(move |_, _| {
        let row = menu_line(tr!("Show captions"), MenuLook::default(), true, theme)
            .child(super::super::cards::switch_look(on, theme));
        named(row, || "chat-call-gear-captions".into())
    }).on_click(move |_, window, cx| {
        let _ = view.update(cx, |this, cx| {
            this.close_small_menu(window, cx);
            if call_strip::identity(this.call.as_ref()) == Some(session) && this.in_conversation() {
                cx.default_global::<CaptionsHidden>().0 = on;
                cx.notify();
            }
        });
    })
}

impl ChatView {
    pub(in crate::chat_ui) fn call_gear_open(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, collapsed: bool,
        window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.call.as_ref().filter(|_| self.in_conversation()) else { return };
        let Some(session) = call_strip::identity(Some(model)) else { return };
        let current = engine(model, self.call_input);
        let on = captions_enabled(cx);
        let mic = crate::speech::input_name().filter(|name| !name.trim().is_empty()).unwrap_or_else(|| tr!("Microphone").into());
        let local = match (&model.what, &self.call_gear) {
            (What::Call { snapshot }, Some(gear)) => {
                let mut rows = plan(snapshot, gear);
                rows.retain(|row| !matches!(row, Row::Choice(choice) if choice.name == "sound"));
                if let Some(input) = self.call_input {
                    let config = config_of_the_thread();
                    rows.insert(2, input::row(input, config.voice.cloud_input.as_ref(), input::can_switch(snapshot)));
                }
                Some((Opened::new(snapshot, gear), rows))
            }
            _ => None,
        };
        let fallback = collapsed.then(|| call_strip::header_actions(model)).unwrap_or_default();
        self.open_popup_with(MENU, at, gpui_kit::Anchor::TopRight, move |menu, view, theme, window, cx| {
            let mut menu = menu.min_w(px(MENU_LEAST)).max_w(px(MENU_LEAST));
            for action in fallback {
                let id = action.probe;
                let Some(event) = action.event else { continue };
                let target = view.clone();
                let look = MenuLook { destructive: action.danger, ..Default::default() };
                menu = menu.item(menu_item(move |_, _| {
                    named(menu_line(action.label, look.clone(), true, theme), move || id.into())
                }).on_click(move |_, window, cx| {
                    if target.upgrade().is_some_and(|view| view.read(cx).call.as_ref().is_some_and(|model|
                        call_strip::header_actions(model).iter().any(|way| way.probe == id && way.event.as_ref() == Some(&event)))) {
                        send(&target, session, event.clone(), window, cx);
                    }
                }));
            }
            let menu = menu.item(PopupMenuItem::label(tr!("Voice engine")))
                .item(engines(view.clone(), session, current, theme)).separator();
            let target = view.clone();
            let icon = Icon::empty().path(assets::MIC).text_color(theme.text_dim);
            let menu = menu.submenu_with_icon(Some(icon), mic, window, cx, move |menu, window, cx| {
                if let Some((owner, rows)) = &local {
                    return fill(owner.clone(), menu, rows.clone(), target.clone(), theme, window, cx);
                }
                let target = target.clone();
                menu.item(menu_item(move |_, _| {
                    named(menu_line(tr!("Microphone and speech access"), Default::default(), true, theme), || "chat-call-gear-access".into())
                }).on_click(move |_, window, cx| send(&target, session, CallPanelEvent::OpenAccess, window, cx)))
            });
            menu.item(captions(view.clone(), session, on, theme)).separator()
                .item(menu_item(move |_, _| {
                    named(menu_line(tr!("Sound settings…"), Default::default(), true, theme), || "chat-call-gear-sound".into())
                }).on_click(move |_, window, cx| send(&view, session, CallPanelEvent::Choose(CallChoice::SoundSettings), window, cx)))
        }, window, cx);
    }
}
