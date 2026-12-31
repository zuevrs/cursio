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
        #[cfg(any(target_os = "macos", windows))]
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
        let live = current == tr!("Codex Live") || crate::speech::providers::bridge_installed("codex-v3");
        let buttons = options.into_iter().skip(usize::from(!live)).map(|(id, label)| {
            let view = view.clone();
            let button = crate::controls::segment(id, label, label == current, theme)
                .min_w_0().flex_1().px(px(S1)).justify_center()
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    if label != current { send(&view, session, CallPanelEvent::OpenOwnSettings, window, cx); }
                });
            named(button, move || id.into())
        });
        crate::controls::segmented(theme).flex_1().min_w_0().children(buttons)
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

#[derive(Default)]
struct DirectInput {
    call: Option<Session>,
    order: Vec<String>,
}
impl gpui_kit::Global for DirectInput {}

type Inputs = (Vec<crate::speech::mic_priority::MicDevice>, Option<String>);

fn microphones(order: &[String]) -> Inputs {
    if cfg!(test) || crate::flavour::offscreen() { return (Vec::new(), None) }
    #[cfg(target_os = "macos")]
    {
        use crate::speech::mic_priority::MacInput;
        (MacInput::devices(), MacInput::current(order).map(|mic| mic.uid))
    }
    #[cfg(windows)]
    {
        use crate::speech::mic_priority::WindowsEndpoint;
        (WindowsEndpoint::devices(), WindowsEndpoint::current(order).map(|mic| mic.id))
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    (Vec::new(), None)
}

fn microphone_list(mut menu: PopupMenu, (devices, active): Inputs, order: Vec<String>,
    view: WeakEntity<ChatView>, session: Session, theme: Theme) -> PopupMenu {
    if devices.is_empty() { return menu.item(PopupMenuItem::label(tr!("Microphone unavailable"))) }
    if session.0 { menu = menu.item(PopupMenuItem::label(tr!("Changes apply to the next call"))) }
    for (index, device) in devices.into_iter().enumerate() {
        let checked = active.as_ref() == Some(&device.id);
        let label = SharedString::from(device.name);
        let (target, expected) = (view.clone(), order.clone());
        menu = menu.item(menu_item(move |_, _| {
            let look = MenuLook { icon: Some(if checked { assets::CHECK } else { assets::BLANK }), ..Default::default() };
            named(menu_line(label.clone(), look, true, theme), move || format!("chat-call-gear-mic-{index}"))
        }).on_click(move |_, window, cx| {
            let _ = target.update(cx, |this, cx| {
                this.close_small_menu(window, cx);
                if call_strip::identity(this.call.as_ref()) != Some(session) || !this.in_conversation() { return }
                let (id, before) = (device.id.clone(), expected.clone());
                cx.spawn_in(window, async move |this, cx| {
                    let result = cx.background_executor().spawn(async move { choose_microphone(before, id) }).await;
                    if result.is_err() {
                        let _ = this.update_in(cx, |this, window, cx| {
                            if call_strip::identity(this.call.as_ref()) == Some(session) {
                                this.call_pressed(CallPanelEvent::OpenOwnSettings, window, cx);
                            }
                        });
                    }
                }).detach();
            });
        }));
    }
    menu
}

fn choose_microphone(mut order: Vec<String>, id: String) -> Result<(), String> {
    use crate::config_edit::{Change, Setting};
    use crate::config::{Config, TEMPLATE, config_path};
    if !microphones(&order).0.iter().any(|mic| mic.connected && mic.id == id) {
        return Err(tr!("Microphone unavailable").to_owned());
    }
    crate::install::rewrite_keeping_first(&config_path(), |old| {
        let text = old.unwrap_or(TEMPLATE);
        if Config::parse(text).map_err(|_| tr!("Try again").to_owned())?.voice.mic_priority != order {
            return Err(tr!("Try again").to_owned());
        }
        order.retain(|other| other != &id);
        order.insert(0, id);
        let changes = [Change::Set { table: "voice", key: "mic_priority", value: Setting::List(order) }];
        crate::config_edit::apply(text, &changes).map(Some)
    }).map(|_| ())
}

impl ChatView {
    #[cfg(any(target_os = "macos", windows))]
    pub(crate) fn pin_direct_input(call: u64, order: &[String], cx: &mut App) {
        *cx.default_global::<DirectInput>() = DirectInput { call: Some((true, call)), order: order.to_vec() };
    }

    pub(in crate::chat_ui) fn call_gear_open(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, collapsed: bool,
        window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.call.as_ref().filter(|_| self.in_conversation()) else { return };
        let Some(session) = call_strip::identity(Some(model)) else { return };
        let current = engine(model, self.call_input);
        let on = captions_enabled(cx);
        let order = config_of_the_thread().voice.mic_priority;
        // A direct channel pins its input for the entire call, including retries.
        let current_order = cx.try_global::<DirectInput>().filter(|pinned| pinned.call == Some(session))
            .map_or_else(|| order.clone(), |pinned| pinned.order.clone());
        let fallback = collapsed.then(|| call_strip::header_actions(model)).unwrap_or_default();
        self.open_popup_with(MENU, at, gpui_kit::Anchor::TopRight, move |menu, view, theme, window, cx| {
            // Leave room for the menu's icon gutter and the longer Russian segment.
            let width = px(MENU_LEAST.max(LIST_LEAST) + crate::controls::ICON_BUTTON * 2.0);
            // Keep the devices inside the anchored, scrollable menu. A child
            // popup would need its own width in addition to the parent width.
            let fill = move |menu: PopupMenu, inputs: Option<Inputs>| {
                let mut menu = menu.min_w(width).max_w(width).max_h(px(LIST_MOST)).scrollable(true);
                for action in &fallback {
                    let id = action.probe;
                    let label = action.label;
                    let target = view.clone();
                    let Some(event) = action.event.clone() else {
                        // A click-only menu action would leave capture running.
                        // Keep the row mounted for key-up and release outside.
                        menu = menu.item(menu_item(move |_, cx| {
                            target.update(cx, |this, cx| {
                                let row = menu_line(label, MenuLook::default(), true, theme).id(id)
                                    .role(gpui_kit::Role::Button).aria_label(label).cursor_pointer();
                                let button = crate::controls::key_stop(row, &this.stop_handle(id, cx), id, &theme);
                                named(ChatView::call_hold_button(button, Some(session), cx), move || id.into()).into_any_element()
                            }).unwrap_or_else(|_| div().into_any_element())
                        }));
                        continue
                    };
                    let look = MenuLook { destructive: action.danger, ..Default::default() };
                    menu = menu.item(menu_item(move |_, _| {
                        named(menu_line(label, look.clone(), true, theme), move || id.into())
                    }).on_click(move |_, window, cx| {
                        if target.upgrade().is_some_and(|view| view.read(cx).call.as_ref().is_some_and(|model|
                            call_strip::header_actions(model).iter().any(|way| way.probe == id && way.event.as_ref() == Some(&event)))) {
                            send(&target, session, event.clone(), window, cx);
                        }
                    }));
                }
                let menu = menu.item(PopupMenuItem::label(tr!("Voice engine")))
                    .item(engines(view.clone(), session, current, theme)).separator();
                let menu = menu.item(PopupMenuItem::label(tr!("Microphone")));
                let menu = match inputs {
                    Some(devices) => microphone_list(menu, devices, order.clone(), view.clone(), session, theme),
                    None => menu.item(PopupMenuItem::label(tr!("Checking…"))),
                };
                let view = view.clone();
                menu.separator().item(captions(view.clone(), session, on, theme)).separator()
                    .item(menu_item(move |_, _| {
                        named(menu_line(tr!("Sound settings…"), Default::default(), true, theme), || "chat-call-gear-sound".into())
                    }).on_click(move |_, window, cx| send(&view, session, CallPanelEvent::Choose(CallChoice::SoundSettings), window, cx)))
            };
            let menu = fill(menu, None);
            cx.spawn_in(window, async move |list, cx| {
                let devices = cx.background_executor().spawn(async move { microphones(&current_order) }).await;
                let _ = list.update_in(cx, |list, window, cx| {
                    list.rebuild(window, cx, |list, _, _| fill(list, Some(devices)));
                });
            }).detach();
            menu
        }, window, cx);
    }
}
