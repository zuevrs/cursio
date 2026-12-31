//! Voice captions and the independent controls for a shared window.
//! Only the controller may change access or confirm that an action succeeded.

mod whisper;
mod recovery;

use super::screen_card::{asking_card, scope_words};
use super::screen_choose;
use super::screen_share::{self, cannot_words};
use super::*;
use crate::call_panel::What;
use crate::screen::attended_ui as share;
use gpui_kit::{Image, ImageFormat};

/// How far a ring stands from what it rings, in points: as far as the ring over the screen stands (`screen_strip`).
const RING_GAP: f32 = 3.0;
/// How wide the lists are at the least: their rows are short, and a list that is no wider than they are looks cut.
const LIST_LEAST: f32 = 220.0;
mod layout;

// ---- what the screen says (pure) ---------------------------------------------------------------------------------------------

/// The mark in front of what the access control says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dot {
    /// The agent may work the window.
    Allowed,
    /// It looks and points, and works nothing.
    Quiet,
    /// It stands still, or waits for the person.
    Waiting,
}

/// What the access control at the head says: how far the agent reaches, or that it stands still or waits for the person's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Access {
    pub words: String,
    pub dot: Dot,
}

/// The access control for a share: a share that stands still says so, whatever it may do; a question that waits is said before what the agent may do.
pub(super) fn access_of(voice: &share::Voice) -> Access {
    let (words, dot) = match (&voice.paused, &voice.asking, voice.access) {
        (Some(_), _, _) => (tr!("Paused"), Dot::Waiting),
        (None, Some(_), _) => (tr!("Waiting for your answer"), Dot::Waiting),
        (None, None, share::Reach::Work) => (tr!("Control allowed"), Dot::Allowed),
        (None, None, share::Reach::Look) => (tr!("View only"), Dot::Quiet),
    };
    Access { words: words.to_string(), dot }
}

/// What a step that the platform confirmed says, in the words of what was done to what, and then what the window came to after it where it was looked at: a step that was carried out is not
/// yet a step that did something, and a window that changed says nothing more than the step does.
pub(super) fn done_words(done: &share::Done) -> String {
    let label = done.label.trim();
    let what = if label.is_empty() { tr!("an element").to_string() } else { label.to_string() };
    let said = match done.action.as_str() {
        "click" | "press" => tr_f!("Clicked {what}", what = what),
        "type" => tr_f!("Typed in {what}", what = what),
        "key" => tr_f!("Pressed a key in {what}", what = what),
        "scroll" => tr_f!("Scrolled {what}", what = what),
        "focus" => tr_f!("Focused {what}", what = what),
        other => tr_f!("Did {action} on {what}", action = other, what = what),
    };
    match done.came {
        None | Some(share::Came::Changed) => said,
        Some(share::Came::Unchanged) => format!("{said} \u{b7} {}", tr!("the window did not change")),
        Some(share::Came::Gone) => format!("{said} \u{b7} {}", tr!("the window is gone")),
        Some(share::Came::Unseen) => format!("{said} \u{b7} {}", tr!("not checked afterwards")),
    }
}

/// The picture before the words of a step: a check where the step is known to have done something (or where nothing was looked at after it, as before), and the sign of a fact where the window
/// did not change, is gone, or could not be seen: those are no check.
fn done_glyph(done: &share::Done) -> &'static str {
    match done.came {
        None | Some(share::Came::Changed) => assets::CHECK,
        Some(share::Came::Unchanged | share::Came::Gone | share::Came::Unseen) => assets::INFORMATION_CIRCLE,
    }
}

/// A preview can give the agent the window tree without a picture. The absence of pixels says nothing about whether it looked.
pub(super) fn waiting_words(voice: &share::Voice) -> String {
    let what = voice.scope.as_ref().map_or_else(|| tr!("the window").to_string(), scope_words);
    match voice.paused {
        Some(why) => tr_f!("Paused: {why}", why = super::screen_strip::pause_words(why, &voice.agent)),
        None => tr_f!("Sharing {what} with {agent}", agent = voice.agent, what = what),
    }
}

/// How large the picture of a window is drawn, in points: as large as the window was where its size is known (and half the pixels of the picture where it is not: a window is taken at twice
/// its points on a screen that is twice as sharp), taken down to fit `room` and never up, in the proportions of the picture.
pub(super) fn picture_size(frame: &share::Frame, room: (f32, f32)) -> (f32, f32) {
    let (width, height) = (frame.width.max(1) as f64, frame.height.max(1) as f64);
    let wide = frame.at.filter(|window| window.w > 0.0).map_or(width / 2.0, |window| window.w);
    let natural = (wide, wide * height / width);
    let scale = (room.0 as f64 / natural.0).min(room.1 as f64 / natural.1).clamp(0.0, 1.0);
    (((natural.0 * scale) as f32).max(1.0), ((natural.1 * scale) as f32).max(1.0))
}

/// What a window is called in the head: its app and its title, as the chip of a window is called. The head cuts it where the room is short.
fn target_words(voice: &share::Voice) -> String {
    voice.scope.as_ref().map_or_else(|| tr!("a window").to_string(), scope_words)
}

// ---- what the screen keeps between frames -------------------------------------------------------------------------------------

/// Frame IDs are local to a lease. A window-scoped GPUI state retires
/// automatically when its view disappears, including on Thread close.
struct Held {
    generation: u64,
    frame: String,
    png: std::sync::Weak<Vec<u8>>,
    image: Arc<Image>,
}

impl Held {
    fn matches(&self, generation: u64, frame: &share::Frame) -> bool {
        self.generation == generation && self.frame == frame.id && self.png.ptr_eq(&Arc::downgrade(&frame.png))
    }
}

fn image_of(owner: &str, frame: &share::Frame, window: &mut Window, cx: &mut App) -> Arc<Image> {
    let generation = share::with(|ui| ui.control_stamp().0);
    let key = SharedString::from(format!("voice-picture-{owner}"));
    let state = window.use_keyed_state(key, cx, |window, cx: &mut Context<Option<Held>>| {
        let handle = window.window_handle();
        cx.on_release(move |held, cx| {
            if let Some(old) = held.take() {
                cx.defer(move |cx| {
                    if handle.update(cx, |_, window, cx| crate::picture_cache::let_go_of_this(&old.image, window, cx)).is_err() {
                        old.image.remove_asset(cx);
                    }
                });
            }
        }).detach();
        None
    });
    if let Some(held) = state.read(cx).as_ref().filter(|held| held.matches(generation, frame)) {
        return held.image.clone();
    }
    let image = Arc::new(Image::from_bytes(ImageFormat::Png, frame.png.to_vec()));
    let old = state.update(cx, |held, _| held.replace(Held {
        generation, frame: frame.id.clone(), png: Arc::downgrade(&frame.png), image: image.clone(),
    }));
    if let Some(old) = old && old.image.id != image.id {
        window.defer(cx, move |window, cx| crate::picture_cache::let_go_of_this(&old.image, window, cx));
    }
    image
}

impl ChatView {
    /// What this Thread's Voice screen shows, where it is up: the Thread is on this computer and its share of a window goes on. A share that is chosen, started or over, and a Thread that holds
    /// none, keep the list of messages and the card of the share; a live share belongs to the pane header.
    pub(super) fn voice_state(&self, cx: &Context<Self>) -> Option<share::Voice> {
        if !self.local || !share::connected() {
            return None;
        }
        share::voice(&self.share_owner(cx)).filter(|voice| voice.phase == share::Phase::Live)
    }

    /// Whether a spoken conversation is tied to this Thread: the middle of the screen stands only then.
    pub(super) fn in_conversation(&self) -> bool {
        match self.call.as_ref().map(|model| &model.what) {
            Some(What::Call { .. }) => self.screen_call().is_some(),
            #[cfg(any(target_os = "macos", windows))]
            Some(What::Direct { stage, .. }) => {
                use crate::codex_bridge::subscription::Stage;
                matches!(stage, Stage::Connecting | Stage::Listening)
            }
            _ => false,
        }
    }

    pub(super) fn call_work(&self, cx: &App) -> Option<crate::chat::filed_rows::RowId> {
        let log = self.terminal.read(cx).chat()?;
        let from = self.call_rows_from(log)?;
        let at = (*log.items.memo_for("voice-work", from, |rows| layout::work(rows, from)))?;
        log.items.id_of(at)
    }

    /// Keep a screen decision reachable even while reading. Other decisions need the Thread.
    pub(super) fn voice_middle_state(&self, cx: &Context<Self>) -> Option<share::Voice> {
        let voice = self.voice_state(cx)?;
        self.show_call_picture(&voice, cx).then_some(voice)
    }

    fn show_call_picture(&self, voice: &share::Voice, cx: &Context<Self>) -> bool {
        let owner = self.share_owner(cx);
        if !recovery::combined(self.screen_call(), share::with(|ui| ui.call_of(&owner))) {
            return false;
        }
        if voice.asking.is_some() {
            return true;
        }
        let reading = self.call_transcript_open() || self.find.is_open() || self.link_ask.is_some() || self.call_work(cx).is_some()
            || self.terminal.read(cx).chat().is_none_or(|log| log.asked().is_some());
        match self.call.as_ref().map(|model| &model.what) {
            Some(What::Call { snapshot }) => {
                use crate::voice::turns::Phase;
                !reading && !snapshot.ask_waits && !self.call_shown.contains(&snapshot.call.0)
                    && !matches!(snapshot.phase, Phase::Ended(_) | Phase::Paused(_) | Phase::Editing)
            }
            _ => !reading,
        }
    }

    /// The head of the screen and, where a conversation is tied to the Thread, its middle: none where the screen is not up (and then what it held is let go of).
    pub(super) fn voice_screen(&mut self, margin: f32, window: &mut Window, cx: &mut Context<Self>) -> Option<(AnyElement, Option<AnyElement>)> {
        let owner = self.share_owner(cx);
        let voice = self.voice_state(cx);
        if voice.is_none() && !share::with(|ui| ui.live().is_some()) {
            forget_named("voice-");
        }
        if voice.is_none() && !self.in_conversation() { return None }
        // A standalone Thread has no pane header. Give it the same controls
        // in one row, without ever mounting a second header in a workspace.
        let standalone = window.root::<gpui_kit::base::Root>().flatten()
            .is_some_and(|root| root.read(cx).view().entity_id() == cx.entity_id());
        let head = if standalone {
            let width = (self.foot_width() - 2.0 * S2).max(0.0);
            let combined = voice.is_some() && recovery::combined(self.screen_call(), share::with(|ui| ui.call_of(&owner)));
            let quick = combined && width >= 328.0;
            let reserved = if quick { 136.0 } else { CHIP + S1 };
            let target_width = (width - reserved - 92.0).clamp(CHIP, if combined { 220.0 } else { 160.0 });
            let share = if let Some(voice) = &voice {
                forget_named("voice-");
                Some(self.share_pill(voice, target_width, CHIP, true, cx))
            } else if self.header_media(cx).1.is_some() {
                Some(self.media_button(false, 28.0, 28.0, window, cx))
            } else { None };
            let room = width - if voice.is_some() { target_width + reserved } else if share.is_some() { 28.0 } else { 0.0 };
            let call = self.in_conversation().then(|| self.media_button(true, room.clamp(84.0, 224.0), 28.0, window, cx));
            let row = div().flex().items_center().gap(px(S1)).children(call).children(share)
                .when(combined, |row| row.shaped(Form::Round).bg(self.theme.chip).pr(px(S1)))
                .when(quick, |row| {
                    let stamp = share::with(|ui| ui.control_stamp());
                    let paused = voice.as_ref().is_some_and(|voice| voice.paused.is_some());
                    let pause = widgets::button("voice-share-pause", if paused { tr!("Resume") } else { tr!("Pause") },
                        widgets::Kind::Quiet, self.theme).px(px(S1)).on_click(cx.listener(move |this, _, window, cx| {
                            if share::with(|ui| ui.is_of(&this.share_owner(cx)) && ui.control_stamp() == stamp) {
                                this.voice_command(if paused { share::Command::Resume } else { share::Command::Pause }, window, cx);
                            }
                        }));
                    let stop = round_button("voice-share-stop", assets::STOP, Theme { text_dim: self.theme.danger, ..self.theme }, CHIP)
                        .tooltip(widgets::tip(tr!("Stop showing"), None, None, self.theme))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if share::with(|ui| ui.is_of(&this.share_owner(cx)) && ui.control_stamp().0 == stamp.0) {
                                this.voice_command(share::Command::Stop, window, cx);
                            }
                        }));
                    row.child(named(pause, || "voice-share-pause".into())).child(named(stop, || "voice-share-stop".into()))
                });
            Some(div().flex_none().flex().justify_end().px(px(margin)).child(row).into_any_element())
        } else { None };
        let Some(voice) = voice else { return head.map(|head| (head, None)) };
        if self.call_transcript_open() || !self.show_call_picture(&voice, cx) {
            return head.map(|head| (head, None));
        }
        let middle = self.voice_middle(margin, &voice, &owner, window, cx);
        Some((head.unwrap_or_else(|| div().h_0().into_any_element()), Some(middle)))
    }

    /// A Thread without a call may hand over its own window. During a call only the window
    /// chosen for that exact call may be handed over, even if an older menu is still open.
    pub(super) fn can_hand_over_share(&self, call: Option<u64>) -> bool {
        screen_share::authority::eligible(call, self.screen_call(), self.in_conversation())
    }

    /// A press of the person on the screen's controls, which is the same as a conversation's word for it: the command goes to the share, and the screen follows how it stands.
    pub(super) fn voice_command(&mut self, command: share::Command, window: &mut Window, cx: &mut Context<Self>) {
        let owner = self.share_owner(cx);
        if matches!(&command, share::Command::Access(share::Reach::Work) | share::Command::WorkAndFront { .. } | share::Command::FrontAndResume { .. })
            && !self.can_hand_over_share(share::with(|ui| ui.call_of(&owner)))
        {
            return;
        }
        let stopped = matches!(&command, share::Command::Stop);
        super::screen_strip::follow(self.theme, cx);
        if let Err(why) = share::command(&owner, command) {
            self.terminal.update(cx, |terminal, cx| terminal.note(&cannot_words(&why), cx));
        }
        screen_share::changed(cx);
        if stopped || crate::controls::stop_here(window).is_some_and(|here| here.starts_with("voice-")) {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Reuse the pane's allotted width. The dropdown follows the button's
    /// lower edge even when a click lands at the very top of the pill.
    pub(super) fn live_share_pill(&self, width: f32, side: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let voice = self.voice_state(cx)?;
        Some(self.share_pill(&voice, width, side, false, cx))
    }

    fn share_pill(&self, voice: &share::Voice, width: f32, side: f32, standalone: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let view = cx.weak_entity();
        let owner = self.share_owner(cx);
        let picker = self.screen_picker(voice.agent.clone(), cx);
        let call = share::with(|ui| ui.call_of(&owner));
        let menu = AccessMenu {
            active: picker.call, session: picker.session, generation: picker.generation,
            view: view.clone(), owner, scope: voice.scope.clone(), call,
        };
        let access = access_of(voice);
        let ink = match access.dot {
            Dot::Waiting => theme.warn,
            Dot::Allowed => theme.ok,
            Dot::Quiet => theme.text_dim,
        };
        let combined = recovery::combined(self.screen_call(), call);
        let signal = self.call.as_ref().filter(|_| combined).map(super::voice_orb::Signal::of);
        let name = voice.scope.as_ref().map(|scope| if combined { scope_words(scope) } else { super::screen_card::app_name(scope) })
            .unwrap_or_default();
        let face = div().min_w_0().flex().items_center().gap(px(S1))
            .when(signal.is_none(), |el| el.child(glyph(assets::DESKTOP, crate::controls::ICON_SMALL, ink)))
            .when_some(signal, |el, signal| el.child(signal.orb(18.0, theme)))
            .when(width > side, |el| el.child(div().min_w_0().truncate().child(name)))
            .when_some(signal.filter(|_| width >= 160.0), |el, signal| {
                let step = super::call_screen::combined_step(signal, voice.paused.is_some(),
                    voice.ring.as_ref().is_some_and(|ring| ring.doing), voice.ring.is_some());
                el.child(div().max_w(relative(0.45)).truncate().text_color(theme.text_dim).child(step))
            });
        let button = self.voice_chip("chat-screen", face, theme.text, cx)
            .w(px(width)).h(px(side)).px(px(if width > side { S2 } else { 0.0 }))
            .shaped(Form::Round).bg(theme.pill_hover)
            .accessibility_label(tr_f!("What {agent} may do", agent = voice.agent));
        let tip = widgets::tip_of(format!("{} · {}", target_words(voice), access.words), None, theme);
        let rows = access_rows(menu, theme);
        let targets = view.clone();
        let selection = picker.clone();
        let list = move |menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>| {
            let menu = rows(menu, window, cx);
            if standalone { return menu }
            let view = targets.clone();
            let picker = selection.clone();
            menu.separator().submenu(tr!("Choose another window"), window, cx, move |menu, window, cx| {
                screen_choose::rows(menu, &view, picker.clone(), theme, window, cx)
            })
        };
        let pill = widgets::list_button("voice-access-list", button, Anchor::TopRight, list, tip);
        let pill = named(pill, || "voice-access".to_string());
        let pill = if self.screen_call().is_some() { named(pill, || "call-screen".into()) } else { pill };
        let head = if standalone {
            let target = self.voice_chip("voice-target-button", glyph(assets::CHEVRON_DOWN, crate::controls::ICON_SMALL, theme.text_dim), theme.text, cx);
            let list = move |menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>| {
                screen_choose::rows(menu, &view, picker.clone(), theme, window, cx)
            };
            let tip = widgets::tip_of(tr_f!("Show another window to {agent}", agent = voice.agent), None, theme);
            let target = widgets::list_button("voice-target-list", target, Anchor::TopRight, list, tip);
            div().flex_none().flex().items_center().child(pill).child(named(target, || "voice-target".to_string()))
        } else {
            let pill = named(named(pill, || "chat-screen".into()), || "chat-more-screen".into());
            div().flex_none().flex().child(named(pill, || "voice-target".into()))
        };
        named(head, || "voice-head".to_string()).into_any_element()
    }

    /// A chip of the head: a quiet button that is a stop of the Tab key and opens a list, like the chips over the field.
    fn voice_chip(&self, id: &'static str, content: impl IntoElement, ink: gpui_kit::Hsla, cx: &mut Context<Self>) -> Button {
        let theme = self.theme;
        let look = ButtonCustomVariant::new(cx).color(gpui_kit::transparent_black()).foreground(ink).hover(design::hover(&theme, Tone::Raised)).active(design::pressed(&theme, Tone::Raised));
        Button::new(id)
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(CHIP))
            .px(px(S2))
            .shaped(Form::Chip)
            .text_size(px(THREAD_META))
            .tab_stop(true)
            .key_context(crate::controls::stop_context(id))
            .child(content)
    }

    /// The middle: the picture that the agent last saw with the ring over it, and under it what it did and the question that waits for the person. Where the agent has been handed no picture, the
    /// words that say so.
    fn voice_middle(&self, margin: f32, voice: &share::Voice, owner: &str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let dim = dim(theme);
        let height = self.rest.marks.pane_height().map(crate::scale::design).unwrap_or_else(|| f32::from(crate::scale::viewport(window).height));
        let preview = layout::preview_height(height, voice.asking.is_some());
        let mut middle = div().flex_1().min_h_0().w_full().px(px(margin)).flex().flex_col().items_center().justify_center().gap(px(S3)).overflow_hidden();
        middle = match voice.frame.as_ref().filter(|_| preview > 0.0) {
            Some(frame) => {
                let room = (self.foot_width().max(1.0), preview);
                let size = picture_size(frame, room);
                let source = gpui_kit::ImageSource::Image(image_of(owner, frame, window, cx));
                let words = move || div().size_full().flex().items_center().justify_center().text_size(px(THREAD_META)).text_color(dim).child(tr!("The picture could not be drawn")).into_any_element();
                let mut picture = div().relative().flex_none().w(px(size.0)).h(px(size.1)).child(super::pictures::laid_over(source, words));
                if voice.paused.is_some() {
                    picture = picture.opacity(0.6);
                }
                if let Some(ring) = voice.ring.as_ref() {
                    picture = picture.child(ring_of(ring, theme));
                }
                middle.child(named(picture, || "voice-picture".to_string()))
            }
            None if voice.asking.is_some() => middle,
            None => middle.child(named(div().text_size(px(THREAD_META)).text_color(dim).child(SharedString::from(waiting_words(voice))), || "voice-wait".to_string())),
        };
        if let Some(done) = voice.done.as_ref().filter(|_| voice.asking.is_none()) {
            let line = div()
                .max_w_full()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(S2))
                .text_size(px(THREAD_META))
                .text_color(dim)
                .child(glyph(done_glyph(done), crate::controls::ICON_SMALL, dim))
                .child(div().min_w_0().truncate().child(SharedString::from(done_words(done))));
            middle = middle.child(named(line, || "voice-done".to_string()));
        }
        if let Some(ask) = voice.asking.clone() {
            middle = middle.child(asking_card(theme, ask, &voice.agent, cx).width(self.foot_width()).element());
        }
        named(middle, || "voice-middle".to_string()).into_any_element()
    }
}

/// The ring over the picture: a rounded edge round the element, a few points out from it, in the colour of what is pointed at (`screen_strip` draws the one over the screen).
fn ring_of(ring: &share::Ring, theme: Theme) -> AnyElement {
    let place = ring.place;
    let ink = if ring.doing { theme.danger } else { theme.waiting };
    let edge = div().absolute().top(px(-RING_GAP)).left(px(-RING_GAP)).right(px(-RING_GAP)).bottom(px(-RING_GAP)).border_2().border_color(ink).shaped(Form::Chip);
    let at = div().absolute().left(relative(place.x as f32)).top(relative(place.y as f32)).w(relative(place.w as f32)).h(relative(place.h as f32)).child(edge);
    named(at, || "voice-ring".to_string()).into_any_element()
}

/// A menu can outlive its target. Check the recipient call and scope again on press.
#[derive(Clone)]
struct AccessMenu {
    active: Option<u64>,
    session: u64,
    owner: String,
    generation: u64,
    view: WeakEntity<ChatView>,
    scope: Option<share::Scope>,
    call: Option<u64>,
}

impl AccessMenu {
    fn state(&self, this: &ChatView, cx: &App) -> Option<(u64, share::Voice, Option<share::Command>, Option<share::Command>)> {
        if !this.local || !share::connected() || self.active != this.screen_call() || self.session != this.share_generation(cx) {
            return None;
        }
        share::with(|ui| {
            let (generation, epoch) = ui.control_stamp();
            let voice = ui.voice(&self.owner)?;
            if !recovery::same_share(&self.owner, self.generation, self.call, ui.owner(), generation, ui.call_of(&self.owner))
                || voice.phase != share::Phase::Live || voice.scope != self.scope {
                return None;
            }
            let eligible = this.can_hand_over_share(self.call);
            let work = eligible.then(|| ui.work_and_front(&self.owner)).flatten();
            let resume = eligible.then(|| ui.front_and_resume(&self.owner)).flatten();
            Some((epoch, voice, work, resume))
        })
    }

    fn toggle(&self, this: &ChatView, cx: &App) -> Option<(u64, share::Command)> {
        let (epoch, voice, _, resume) = self.state(this, cx)?;
        let command = recovery::toggle(voice.paused.is_some(), resume, share::Command::Pause, share::Command::Resume);
        Some((epoch, command))
    }
}

fn toggle_words(command: &share::Command) -> String {
    match command {
        share::Command::FrontAndResume { .. } => tr!("Switch and resume").to_string(),
        share::Command::Resume => tr!("Resume").to_string(),
        _ => tr!("Pause").to_string(),
    }
}

fn access_row(menu: &AccessMenu, epoch: u64, name: &'static str, words: String, current: bool, enabled: bool, command: share::Command, theme: Theme) -> PopupMenuItem {
    let shown = SharedString::from(words);
    let menu = menu.clone();
    crate::controls::menu_item(move |_, _| {
        let mark = if current { glyph(assets::CHECK, crate::controls::ICON_SMALL, theme.text).into_any_element() } else { div().size(px(crate::controls::ICON_SMALL)).into_any_element() };
        let row = div().id(name).w_full().flex().items_center().gap(px(S2)).text_size(px(MENU_WORDS)).child(mark).child(shown.clone());
        named(row, move || name.to_string())
    })
    .disabled(!enabled)
    .on_click(move |_, window, cx| {
        menu.view.update(cx, |this, cx| {
            let Some((now, current, work, _)) = menu.state(this, cx) else { return };
            if !enabled || this.share_owner(cx) != menu.owner { return }
            // Stopping and withdrawing control remain available throughout this lease.
            if now != epoch && !matches!(command, share::Command::Stop | share::Command::Access(share::Reach::Look)) {
                return;
            }
            if matches!(command, share::Command::WorkAndFront { .. }) && work.as_ref() != Some(&command) { return }
            if matches!(command, share::Command::Access(share::Reach::Work))
                && (!this.can_hand_over_share(menu.call) || current.paused.is_some() || current.scope.as_ref().is_none_or(|scope| scope.is_display())) {
                return;
            }
            this.voice_command(command.clone(), window, cx);
        })
        .ok();
    })
}

/// The row of the list that asks for the app of the shared window to come in front, in the words that a person says it with ("Switch to Notes"): the way from talking to the agent in Cursio to
/// watching it work the window, which only the person's press makes. None for a whole screen, which has no app to bring, and for a window that names no app.
pub(super) fn front_words(voice: &share::Voice) -> Option<String> {
    match voice.scope.as_ref()? {
        share::Scope::Window { app, .. } if !app.trim().is_empty() => Some(tr_f!("Switch to {app}", app = app.trim()).to_string()),
        _ => None,
    }
}

/// The list that the access control opens: to work or to look alone (the person's own press is the right to work), to switch to the app of the window that is shown, to pause or go on, and to stop
/// showing. A whole screen is never given the right to work, and has no app to switch to.
fn access_rows(view: AccessMenu, theme: Theme) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, _, cx| {
        let Some(entity) = view.view.upgrade() else { return menu };
        let this = entity.read(cx);
        let Some((epoch, voice, handoff, _)) = view.state(this, cx) else { return menu };
        let reach = voice.access;
        let can_work = this.can_hand_over_share(view.call)
            && voice.paused.is_none() && voice.scope.as_ref().is_some_and(|scope| !scope.is_display());
        let front = front_words(&voice);
        let menu = match handoff.clone() {
            Some(command) => menu.item(access_row(&view, epoch, "voice-access-work-front", tr!("Allow control and switch").to_string(), false, true, command, theme)),
            None => menu,
        };
        let mut menu = menu
            .item(access_row(&view, epoch, "voice-access-work", tr!("Control allowed").to_string(), reach == share::Reach::Work, can_work, share::Command::Access(share::Reach::Work), theme))
            .item(access_row(&view, epoch, "voice-access-look", tr!("View only").to_string(), reach == share::Reach::Look, true, share::Command::Access(share::Reach::Look), theme))
            .separator();
        if let Some(words) = front.clone() {
            menu = menu.item(access_row(&view, epoch, "voice-access-front", words, false, true, share::Command::Front, theme));
        }
        // A popup can stay open through focus loss. Only dispatch the action last painted.
        let painted = std::rc::Rc::new(std::cell::RefCell::new(None));
        let snapshot = painted.clone();
        let target = view.clone();
        let toggle = crate::controls::menu_item(move |_, cx| {
            let action = target.view.upgrade().and_then(|entity| target.toggle(entity.read(cx), cx));
            let words = action.as_ref().map(|(_, command)| toggle_words(command));
            snapshot.replace(action);
            let row = div().id("voice-access-pause").w_full().flex().items_center().gap(px(S2))
                .text_size(px(MENU_WORDS)).child(div().size(px(crate::controls::ICON_SMALL))).child(SharedString::from(words.unwrap_or_default()));
            named(named(row, || "voice-access-pause".to_string()), || "voice-toggle".to_string())
        }).on_click({
            let target = view.clone();
            move |_, window, cx| {
                target.view.update(cx, |this, cx| {
                    let Some(action) = target.toggle(this, cx) else { return };
                    if painted.borrow().as_ref() == Some(&action) && this.share_owner(cx) == target.owner {
                        this.voice_command(action.1, window, cx);
                    }
                }).ok();
            }
        });
        menu.item(toggle)
            .item(access_row(&view, epoch, "voice-access-stop", tr!("Stop showing").to_string(), false, true, share::Command::Stop, theme))
            .min_w(px(LIST_LEAST))
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod mode_tests;
