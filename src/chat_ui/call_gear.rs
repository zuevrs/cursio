//! The gear of the strip of a spoken conversation: one small menu, opened over the strip, for what a call lets be changed while it goes, and nothing else.
//!
//! It is the one place of the call for how it listens (hold to talk or hands-free, and the language of the next words), how it reads (the voice and the speed of the next reply, and a sentence to hear
//! them by), and the way to where the system lets the microphone and the recognizer be allowed. The strip stays what it was: the gear is a quiet button beside End, and the menu is open only while a person
//! looks at it, so the field under the strip is never made taller and nothing is explained on the screen for good.
//!
//! The voices are a list with a field to search it in, as the models are (`model_search::with_field_asking`), and a voice that is picked is heard once where the call is quiet. The way that the call is
//! talked to is chosen here and nowhere else: the strip has no second switch for it. The words say when each choice takes hold (`Row::When`): a choice never changes what is being said, heard or read, it is the next words' or the next reply's. The choices are the Settings' own, written
//! where the Settings write them (`shell/call/gear.rs`), so that the Settings show the same afterwards. The menu is the small menu of the Thread (`small_menu.rs`): a pick or Escape puts it away
//! and the keyboard goes back to where it was, which is in the field where a person was typing, so the call is as it was and the unsent draft is as it was.
//!
//! Nothing here decides anything: a row asks the window (`ChatEvent::Call`), as every way of the strip does. What the menu is made of is a plain list (`plan`) that a test reads.

use super::*;
use super::foot_card::Way;
use crate::call_panel::{CallChoice, CallPanelEvent, Gear, What};
use crate::config::SpeechRate;
use crate::controls::{MenuLook, menu_item, menu_line};
use crate::voice::turns::{Mode, Phase, Snapshot};
use gpui_kit::component::menu::PopupMenuItem;

/// The name that a script knows the menu by; each of its rows is `{MENU}-{name}`.
const MENU: &str = "chat-call-gear";
/// How wide the menu is at least, in points.
const MENU_LEAST: f32 = 236.0;
/// How wide a list that a row opens is at least, and how tall it may be before it scrolls: the voices of a Mac are many.
const LIST_LEAST: f32 = 200.0;
const LIST_MOST: f32 = 320.0;
/// How far the menu stands from where the gear was pressed, in points.
const GAP: f32 = 12.0;

/// A row that is pressed: it asks the window for `event` and puts the menu away.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Choice {
    /// The end of the name that a script presses it by.
    pub(super) name: String,
    pub(super) label: String,
    /// A row of a list of choices says whether it is the one chosen now; the rows that act have no mark.
    pub(super) ticked: Option<bool>,
    pub(super) enabled: bool,
    /// What it says at its end, where there is something to say of it (why it cannot be pressed now).
    pub(super) note: Option<&'static str>,
    pub(super) event: CallPanelEvent,
}

/// One line of the menu.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Row {
    /// A quiet line that says when the rows under it take hold.
    When(&'static str),
    Rule,
    Choice(Choice),
    /// A row that opens a list of choices, and says what is chosen in it.
    List { name: &'static str, label: String, choices: Vec<Choice> },
}

/// The words that a choice of `value` in `options` is shown by, or `fallback` for a value that none of them has.
fn shown(options: &[(String, String)], value: &str, fallback: &str) -> String {
    options.iter().find(|(_, known)| known == value).map_or_else(|| fallback.to_string(), |(label, _)| label.clone())
}

/// The words of a speed.
fn speed_words(speed: SpeechRate) -> &'static str {
    match speed {
        SpeechRate::Slow => tr!("Slow"),
        SpeechRate::Normal => tr!("Normal"),
        SpeechRate::Fast => tr!("Fast"),
    }
}

/// The name that a script gives a choice of a list: the list's, then what it is.
fn name_of(list: &str, value: &str) -> String {
    let value: String = value.chars().map(|letter| if letter.is_ascii_alphanumeric() { letter.to_ascii_lowercase() } else { '-' }).collect();
    format!("{list}-{}", if value.is_empty() { "system" } else { value.as_str() })
}

/// What the menu is made of for a conversation at this moment, with what the settings hold.
pub(super) fn plan(snapshot: &Snapshot, gear: &Gear) -> Vec<Row> {
    // The way that the call is talked to is chosen while nothing is being said, as the strip's own switch is.
    let idle = snapshot.phase == Phase::Idle;
    let quiet = crate::voice::call::quiet(snapshot);
    let hands_free = snapshot.mode == Mode::HandsFree;
    let way = |value: &str, label: &'static str, on: bool, event: CallPanelEvent| Choice {
        name: name_of("mode", value),
        label: label.into(),
        ticked: Some(on),
        enabled: idle,
        note: (!idle).then(|| tr!("Not now")),
        event,
    };
    let choice = |list: &str, label: &str, value: &str, on: bool, event: CallChoice| Choice {
        name: name_of(list, value),
        label: label.to_string(),
        ticked: Some(on),
        enabled: true,
        note: None,
        event: CallPanelEvent::Choose(event),
    };
    let action = |name: &str, label: String, enabled: bool, note: Option<&'static str>, event: CallPanelEvent| Choice { name: name.into(), label, ticked: None, enabled, note, event };
    // Native tokens are case sensitive. Preserve the usual probe for the
    // first match, reserving the engine shortcuts even after filtering.
    let service = gear.voice == crate::call_panel::SERVICE_VOICE;
    let pending = gear.voice == crate::call_panel::NEXT_CALL_VOICE;
    let mut probes = std::collections::HashSet::from(["voice-system".to_string(), "voice-piper".to_string(), "voice-service".to_string(), "voice-settings".to_string(), "voice-refresh".to_string()]);
    let mut rows = vec![
        Row::List {
            name: "mode",
            label: tr_f!("Mode: {mode}", mode = if hands_free { tr!("Hands-free") } else { tr!("Hold to talk") }),
            choices: vec![way("hold", tr!("Hold to talk"), !hands_free, CallPanelEvent::HandsFree(false)), way("hands-free", tr!("Hands-free"), hands_free, CallPanelEvent::HandsFree(true))],
        },
        Row::When(tr!("From your next words")),
        Row::List {
            name: "language",
            label: tr_f!("Listen in: {language}", language = shown(&gear.languages, &gear.language, &gear.language)),
            choices: gear.languages.iter().map(|(label, value)| choice("language", label, value, *value == gear.language, CallChoice::Language(value.clone()))).collect(),
        },
        Row::When(if service {
            tr!("Choosing another voice turns off the service")
        } else if pending {
            tr!("Service enabled for new calls")
        } else {
            tr!("Local playback · next reply")
        }),
        Row::List {
            name: "voice",
            label: tr_f!("Reply voice: {voice}", voice = shown(&gear.voices, &gear.voice, tr!("Unavailable — choose System"))),
            choices: gear.voices.iter().map(|(label, value)| {
                let mut row = choice("voice", label, value, *value == gear.voice, CallChoice::Voice(value.clone()));
                if matches!(value.as_str(), crate::call_panel::SERVICE_VOICE | crate::call_panel::NEXT_CALL_VOICE) {
                    row.name = "voice-service".into();
                    row.event = CallPanelEvent::OpenOwnSettings;
                    row.note = Some(tr!("Settings"));
                } else if value == "\0" {
                    row.name = "voice-piper".into();
                } else if !value.is_empty() && !probes.insert(row.name.clone()) {
                    // A dot cannot occur in the normalized base name.
                    row.name.push('.');
                    row.name.push_str(&probes.len().to_string());
                    probes.insert(row.name.clone());
                }
                let changes_engine = if service {
                    *value != gear.voice
                } else {
                    value.starts_with('\0') != gear.voice.starts_with('\0')
                };
                if !quiet && changes_engine {
                    row.enabled = false;
                    row.note = Some(tr!("When idle"));
                }
                row
            }).collect(),
        },
        Row::List {
            name: "speed",
            label: tr_f!("Speed: {speed}", speed = speed_words(gear.speed)),
            choices: [SpeechRate::Slow, SpeechRate::Normal, SpeechRate::Fast]
                .into_iter()
                .map(|speed| choice("speed", speed_words(speed), &format!("{speed:?}"), speed == gear.speed, CallChoice::Speed(speed)))
                .collect(),
        },
        Row::Rule,
    ];
    // The pause is a row here and no picture of the strip, which holds the four that a person needs at hand (the microphone, this gear, the transcript and the end): it is there where the
    // conversation can be paused (`call_strip::pausable`), and a click on it asks the window as the strip's own press did.
    if super::call_strip::pausable(snapshot) {
        rows.push(Row::Choice(action("pause", tr!("Pause").to_string(), true, None, CallPanelEvent::Pause)));
    }
    if snapshot.phase == Phase::Speaking {
        rows.push(Row::Choice(action("stop", tr!("Stop speaking").to_string(), true, None, CallPanelEvent::StopSpeaking)));
    } else {
        let available = gear.voices.iter().any(|(_, id)| id == &gear.voice);
        let hear = gear.can_hear && available;
        rows.push(Row::Choice(action(
            "hear",
            tr!("Hear the voice").to_string(),
            hear,
            (!hear).then(|| if available { tr!("Not now") } else { tr!("Unavailable") }),
            CallPanelEvent::Choose(CallChoice::Hear),
        )));
    }
    rows.push(Row::Choice(action("sound", tr!("Open sound settings").to_string(), true, None, CallPanelEvent::Choose(CallChoice::SoundSettings))));
    rows.push(Row::Choice(action("access", tr!("Microphone and speech access").to_string(), true, None, CallPanelEvent::OpenAccess)));
    rows
}

mod ownership;
mod input;
use crate::speech::providers::Provider;
type Owner = std::rc::Rc<Opened>;

struct Opened {
    target: (crate::voice::turns::Call, crate::voice::turns::Binding),
    mode: Mode,
    gear: Gear,
    saying: Option<String>,
}

impl Opened {
    fn new(snapshot: &Snapshot, gear: &Gear) -> Owner {
        std::rc::Rc::new(Self {
            target: (snapshot.call, snapshot.binding.clone()),
            mode: snapshot.mode,
            gear: gear.clone(),
            saying: snapshot.saying.clone(),
        })
    }
}

// A menu can stay open through a device refresh or a change in Settings.
// Never preview a different selection or apply a now-disabled engine change.
fn accepts(snapshot: &Snapshot, gear: &Gear, owner: &Owner, event: &CallPanelEvent) -> bool {
    if !ownership::current(&owner.target, &snapshot.call, &snapshot.binding) || matches!(snapshot.phase, Phase::Ended(_)) {
        return false;
    }
    if matches!(event, CallPanelEvent::Choose(CallChoice::SoundSettings) | CallPanelEvent::OpenAccess) {
        return true;
    }
    if matches!(event, CallPanelEvent::StopSpeaking) {
        return snapshot.phase == Phase::Speaking && snapshot.saying == owner.saying;
    }
    if snapshot.mode != owner.mode || gear != &owner.gear {
        return false;
    }
    if matches!(event, CallPanelEvent::OpenOwnSettings | CallPanelEvent::Choose(CallChoice::RefreshVoices)) {
        return true;
    }
    if matches!(event, CallPanelEvent::Choose(CallChoice::Input { .. })) {
        return input::can_switch(snapshot);
    }
    let allows = |choice: &Choice| choice.enabled && &choice.event == event;
    plan(snapshot, gear).iter().any(|row| match row {
        Row::Choice(choice) => allows(choice),
        Row::List { choices, .. } => choices.iter().any(allows),
        _ => false,
    })
}

fn item_of(owner: &Owner, choice: Choice, view: &WeakEntity<ChatView>, theme: Theme) -> PopupMenuItem {
    let owner = (*owner).clone();
    let Choice { name, label, ticked, enabled, note, event } = choice;
    let (name, label, on) = (SharedString::from(name), SharedString::from(label), view.clone());
    menu_item(move |_, _| {
        let look = MenuLook {
            icon: ticked.map(|ticked| if ticked { assets::CHECK } else { assets::BLANK }),
            note: note.map(SharedString::from),
            ..MenuLook::default()
        };
        let name = name.clone();
        named(menu_line(label.clone(), look, enabled, theme), move || format!("{MENU}-{name}"))
    })
    .disabled(!enabled)
    .on_click(move |_, window, cx| {
        let event = event.clone();
        on.update(cx, |this, cx| {
            this.close_small_menu(window, cx);
            // The popup can outlive a call or its assistant.
            if let (Some(gear), Some(What::Call { snapshot })) = (this.call_gear.as_ref(), this.call.as_ref().map(|model| &model.what))
                && accepts(snapshot, gear, &owner, &event)
                && !matches!(&event, CallPanelEvent::Choose(CallChoice::Input { from, .. }) if this.call_input != Some(*from))
            {
                this.call_pressed(event, window, cx);
            }
        })
        .ok();
    })
}

/// Whether a voice is found by what is typed: every word of it is in the name of the voice (which says its language too), whatever the case. Nothing typed finds them all.
pub(super) fn voice_matches(label: &str, query: &str) -> bool {
    let label = label.to_lowercase();
    query.split_whitespace().all(|word| label.contains(&word.to_lowercase()))
}

/// The rows of the list of voices for what is typed: the voices that it finds, in the order of the list, or a quiet line that says there is none.
fn voices_in(owner: &Owner, menu: PopupMenu, choices: &[Choice], query: &str, view: &WeakEntity<ChatView>, theme: Theme) -> PopupMenu {
    let found: Vec<&Choice> = choices.iter().filter(|choice| voice_matches(&choice.label, query)).collect();
    if found.is_empty() {
        return menu.item(PopupMenuItem::label(tr!("No voice found")));
    }
    let menu = found.into_iter().fold(menu, |menu, choice| menu.item(item_of(owner, choice.clone(), view, theme)));
    // The service is an explicit opt-in. A search result must never
    // enable a destination or impersonate an installed voice.
    if !query.trim().is_empty() {
        return menu;
    }
    let shortcut = |name: &str, label: &str, event| Choice {
        name: name.into(),
        label: label.to_string(),
        ticked: None,
        enabled: true,
        note: None,
        event,
    };
    let refresh = shortcut("voice-refresh", tr!("Refresh voices"), CallPanelEvent::Choose(CallChoice::RefreshVoices));
    let menu = menu.separator().item(item_of(owner, refresh, view, theme));
    if choices.iter().any(|row| row.event == CallPanelEvent::OpenOwnSettings) {
        return menu;
    }
    let settings = shortcut("voice-settings", tr!("Open Cursio Settings"), CallPanelEvent::OpenOwnSettings);
    menu.item(item_of(owner, settings, view, theme))
}

/// The menu's rows, put in `menu`.
fn fill(owner: Owner, menu: PopupMenu, rows: Vec<Row>, view: WeakEntity<ChatView>, theme: Theme, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let mut menu = menu.min_w(px(MENU_LEAST));
    for row in rows {
        menu = match row {
            Row::When(words) => menu.item(PopupMenuItem::label(words)),
            Row::Rule => menu.separator(),
            Row::Choice(choice) => menu.item(item_of(&owner, choice, &view, theme)),
            Row::List { name, label, choices } => {
                let view = view.clone();
                let owner = owner.clone();
                menu.submenu(label, window, cx, move |list, window, cx| {
                    let list = list.min_w(px(LIST_LEAST)).max_h(px(LIST_MOST)).scrollable(true);
                    // The voices of a Mac are many: their list has a field to search it with, the one that the list of models has (`chat-model-search` to a script), and a pick is heard once where the
                    // call is quiet (`shell/call/gear.rs`). The list is made with the menu, so its field takes the keyboard when the key to the right enters the list (`Takes::OnEntry`), not as the
                    // menu opens: the keyboard stays on the menu while a person goes down its lines.
                    if name == "voice" {
                        let (choices, view, owner) = (choices.clone(), view.clone(), owner.clone());
                        let live: LiveTheme = std::rc::Rc::new(std::cell::Cell::new(theme));
                        let takes = super::model_search::Takes::OnEntry;
                        return super::model_search::with_field_asking(tr!("Search voices"), takes, list, window, cx, live, view.clone(), None, move |menu, query| {
                            voices_in(&owner, menu, &choices, query, &view, theme)
                        });
                    }
                    choices.iter().fold(list, |list, choice| list.item(item_of(&owner, choice.clone(), &view, theme)))
                })
            }
        };
    }
    menu
}

impl ChatView {
    pub(crate) fn set_call_input(&mut self, provider: Option<Provider>, cx: &mut Context<Self>) {
        self.call_input = provider;
        cx.notify();
    }

    pub(crate) fn input_error(&mut self, words: String, cx: &mut Context<Self>) {
        self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
    }

    pub fn set_call_gear(&mut self, gear: Option<Gear>, cx: &mut Context<Self>) {
        if self.call_gear == gear {
            return;
        }
        self.call_gear = gear;
        cx.notify();
    }

    /// The gear as a way of the strip, a quiet button that stands beside End, while a conversation that has begun goes on: it is never a button that has nothing to open. It is a stop of the Tab key
    /// like the words beside it, so the keyboard reaches it, opens the menu with Enter or Space and finds itself on it again when the menu goes.
    pub(super) fn call_gear_way(&self, cx: &mut Context<Self>) -> Option<Way> {
        #[cfg(target_os = "macos")]
        if let Some(What::Direct { call, stage, .. }) = self.call.as_ref().map(|model| &model.what) {
            use crate::codex_bridge::subscription::Stage;
            if !matches!(stage, Stage::Offer | Stage::Listening | Stage::VoiceUnavailable) {
                return None;
            }
            let stamp = (*call, *stage);
            let view = cx.entity().downgrade();
            let way = Way::icon("call-settings", assets::SETTINGS, tr!("Codex subscription voice"), move |_: &ClickEvent, window, cx| {
                view.update(cx, |this, cx| {
                    if matches!(this.call.as_ref().map(|model| &model.what), Some(What::Direct { call, stage, .. }) if (*call, *stage) == stamp) {
                        this.call_pressed(CallPanelEvent::OpenOwnSettings, window, cx);
                    }
                }).ok();
            });
            return Some(way.stop(self.stop_handle("call-settings", cx)));
        }
        self.call_gear.as_ref()?;
        match self.call.as_ref().map(|model| &model.what) {
            Some(What::Call { snapshot }) if !matches!(snapshot.phase, Phase::Ended(_)) => {}
            _ => return None,
        }
        let view = cx.entity().downgrade();
        let open = self.small_menu.as_ref().is_some_and(|menu| menu.is(MENU));
        let way = Way::icon("call-settings", assets::SETTINGS, tr!("Call settings · language, voice, speed and preview"), move |event: &ClickEvent, window, cx| {
            let at = event.position();
            view.update(cx, |this, cx| this.call_gear_open(at, window, cx)).ok();
        });
        Some(way.stop(self.stop_handle("call-settings", cx)).opens_list(open))
    }

    /// The menu opens at the gear, over the strip where the strip stands in the lower half of the window and under it where it stands in the upper (an empty Thread), as the menus of the field do. The
    /// keyboard is where it was before the press and comes back there when the menu goes (`open_popup_with`).
    pub(super) fn call_gear_open(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(gear), Some(What::Call { snapshot })) = (self.call_gear.as_ref(), self.call.as_ref().map(|model| &model.what)) else { return };
        let owner = Opened::new(snapshot, gear);
        let mut rows = plan(snapshot, gear);
        if let Some(current) = self.call_input {
            let config = config_of_the_thread();
            rows.insert(2, input::row(current, config.voice.cloud_input.as_ref(), input::can_switch(snapshot)));
        }
        let high = f32::from(window.viewport_size().height);
        let (corner, at) = if f32::from(at.y) > high / 2.0 {
            (gpui_kit::Anchor::BottomRight, gpui_kit::point(at.x + px(GAP), at.y - px(GAP)))
        } else {
            (gpui_kit::Anchor::TopRight, gpui_kit::point(at.x + px(GAP), at.y + px(GAP)))
        };
        self.open_popup_with(MENU, at, corner, move |menu, view, theme, window, cx| fill(owner, menu, rows, view, theme, window, cx), window, cx);
    }

    /// What the strip was last given to draw its gear from, for a test of the window that gives it.
    #[cfg(test)]
    pub fn call_gear(&self) -> Option<&Gear> {
        self.call_gear.as_ref()
    }

    /// What the menu is made of now, for a test.
    #[cfg(test)]
    pub(super) fn call_gear_rows(&self) -> Option<Vec<Row>> {
        match (self.call_gear.as_ref(), self.call.as_ref().map(|model| &model.what)) {
            (Some(gear), Some(What::Call { snapshot })) => Some(plan(snapshot, gear)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
