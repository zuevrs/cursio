use super::*;

impl super::assistant_room::Panel<'_> {
    pub(crate) fn draw(&self, cx: &mut Context<crate::workspace::Workspace>) -> AnyElement {
        let model = self.room.map(|room| super::assistant_room::RoomViewModel::from_room(room, &self.theme));
        self.content(model, cx)
    }
}

// A worker can report after the assistant has already ended its turn. The
// assistant's prose has no receipt of its own. Keep it available for inspection.
fn worker_wait(text: &str) -> bool {
    let line = text.trim().lines().next().unwrap_or_default();
    if line.len() > 320 || line.contains('?') { return false; }
    // Match whole words across punctuation, Markdown and curly apostrophes.
    let line = line.to_lowercase();
    let words: Vec<_> = line.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    words.windows(3).any(|part| matches!(part,
        ["waiting", "for", "worker"] | ["pending", "worker", "review"]
        | ["жду" | "ожидаю", "ответа", "воркера" | "исполнителя"]))
        || words.windows(4).any(|part| matches!(part, ["waiting", "for", "the" | "my", "worker"]))
        || words.windows(5).any(|part| matches!(part,
            ["worker", "hasn", "t", "answered", "yet"] | ["worker", "has", "not", "answered", "yet"]))
}

fn answered_wait(rows: &[Item], ix: usize) -> bool {
    let Some(Item::Said(text)) = rows.get(ix) else { return false };
    if !worker_wait(text) { return false; }
    for item in &rows[ix + 1..] {
        match item {
            Item::User { queued: false, .. } | Item::Ask(_) | Item::Failure(_) => break,
            Item::Said(words) if !worker_wait(words) => break,
            Item::Report { state: crate::wire::AgentState::Done, task_key: Some(key), .. } => {
                let Some((id, round)) = key.rsplit_once("-r") else { continue };
                if crate::assistant_tasks::id::OperationId::parse(id).is_some() && round.parse::<u32>().is_ok()
                    && (!text.contains("task-") || text.contains(id)) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

#[cfg(test)]
#[test]
fn a_worker_wait_folds_only_after_a_result_in_this_turn() {
    use crate::wire::AgentState;
    let wait = Item::Said("The proofreading offer is pending worker review.\n\n- Excerpt".into());
    let report = Item::Report { pane: 0, name: String::new(), state: AgentState::Done, said: "Answer".into(),
        task_key: Some("task-0123456789abcdef0123456789abcdef-r1".into()) };
    assert!(answered_wait(&[wait.clone(), report.clone()], 0));
    assert!(worker_wait("The worker hasn’t answered yet; I’m checking again."));
    assert!(worker_wait("The task was sent and the worker has not answered yet."));
    assert!(!worker_wait("Are you waiting for the worker?"));
    assert!(!answered_wait(&[wait.clone(), Item::User { text: String::new(), queued: false, files: vec![] }, report.clone()], 0));
    assert!(!answered_wait(&[Item::Said("The worker has answered.".into()), report.clone()], 0));
    assert!(!answered_wait(&[Item::Said("Waiting for worker task-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into()), report.clone()], 0));
    assert!(!answered_wait(&[wait], 0));
}

#[path = "empty_assistant.rs"]
pub(super) mod empty_assistant;
use crate::whole_letters::WholeLetters as _;
use super::view_styled::DraftKeys as _;
use gpui_kit::Keystroke;
use crate::design::{Form, Shaped};

/// Whether a press opens the plan over the field, or shuts it: the secondary key of the system, Alt and L, and no other modifier. That is Option-Command-L on a Mac and
/// Control-Alt-L on a PC (`windows::secondary`: a PC read the Windows key here, which the system keeps for itself and no person holds for a chord). The other system's
/// secondary key (Control on a Mac, the Windows key on a PC) and Shift are no part of it. On a PC, Control and Alt together is also what the AltGr key of a keyboard sends, and
/// where that key types a letter with the L (`ł` on a Polish one) the press is the letter, which the field takes, and not the chord. A Mac reads the press as it always did.
pub(super) fn opens_the_plan(pc: bool, keys: &Keystroke) -> bool {
    let held = &keys.modifiers;
    keys.key == "l"
        && crate::keymap::windows::secondary_as(pc, held)
        && held.alt
        && !held.shift
        && !crate::keymap::windows::other_than_secondary_as(pc, held)
        && !(pc && keys.key_char.is_some())
}

/// Whether a press opens the first menu of the model from the field (the owner's A959, P4; Cursor's key): the secondary key of the system and the slash, and no other modifier:
/// Command-/ on a Mac and Control-/ on a PC. The table binds neither, and nothing in the Thread read them before.
pub(super) fn opens_the_models(pc: bool, keys: &Keystroke) -> bool {
    keys.key == "/" && crate::keymap::windows::secondary_alone_as(pc, &keys.modifiers)
}

/// Whether a press steps the find, and which way: F3 is the next match (b3571) and Shift-F3 the one before it (b3655), as Command-G and Shift-Command-G are. No other chord with it is (Option and
/// Control with F3 are other keys, and Command is the system's).
pub(super) fn steps_the_find(keys: &Keystroke) -> Option<bool> {
    let held = &keys.modifiers;
    (keys.key == "f3" && !held.control && !held.platform && !held.alt).then_some(!held.shift)
}

/// Whether dictation is on in the settings, and its key in the words of a tip (`dictation_settings`).
type Dictation = (bool, Option<String>, bool);

/// What the settings say of dictation: whether it is on, and its key in the words a tip says keys in (`⌃⌥V`; `Ctrl+Alt+V` on a PC; none where it is off or the key is no key that the
/// window can read). The settings are read from the file at most once in `DICTATION_KEEP`, never at each frame (the button and its tip are made at every draw of the Thread).
fn dictation_settings() -> Dictation {
    thread_local! {
        static KEPT: RefCell<Option<(Instant, Dictation)>> = const { RefCell::new(None) };
    }
    #[cfg(test)]
    if DICTATION_OFF_IN_TEST.with(|off| off.get()) {
        return (false, None, false);
    }
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        if let Some((at, said)) = kept.as_ref()
            && at.elapsed() < DICTATION_KEEP
        {
            return said.clone();
        }
        let config = config_of_the_thread();
        let said = (config.voice.enabled, config.voice.enabled.then(|| crate::hotkey::parse(&config.voice.key).ok().map(|key| key.describe())).flatten(), config.voice.raw_audio);
        *kept = Some((Instant::now(), said.clone()));
        said
    })
}

#[cfg(test)]
thread_local! {
    /// A test that wants dictation off in the settings says so here (the settings file is not read in a test, `config_of_the_thread`); the thread is the test's own.
    static DICTATION_OFF_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A test says that dictation is off in the settings, or on again (`DICTATION_OFF_IN_TEST`).
#[cfg(test)]
pub(super) fn dictation_off_in_test(off: bool) {
    DICTATION_OFF_IN_TEST.with(|cell| cell.set(off));
}

/// The key of dictation as its tip says it (`dictation_settings`); the box that edits a message says it too (`edit_row`).
pub(super) fn dictation_key_words() -> Option<String> {
    dictation_settings().1
}

/// Whether dictation is on in the settings: the microphone is offered in Send's place while nothing is written (`ChatView::draw`), and in the controls of the box that edits a message
/// (`edit_row`).
pub(super) fn dictation_is_on() -> bool {
    dictation_settings().0
}

/// How long what the settings said of dictation is kept (`dictation_settings`): a change made in the settings is in the button and its tip within a few seconds.
const DICTATION_KEEP: Duration = Duration::from_secs(3);

thread_local! {
    /// The way the wave begins a conversation, as the settings last said it, and when they were read (`call_is_hands_free`).
    static CALL_WAY: RefCell<Option<(Instant, bool)>> = const { RefCell::new(None) };
}

/// Whether the wave (and its row in the overflow of the bar) begins a conversation hands-free: the way that the person chose last (`voice.call_mode`), which is hands-free until a choice or the
/// file says hold to talk. The settings are read at most once in `DICTATION_KEEP`, as dictation's are, and a way that is chosen in this window is known at once (`call_way_chosen`). Reading it
/// opens nothing: only a press on the wave begins a conversation.
pub(crate) fn call_is_hands_free() -> bool {
    CALL_WAY.with(|kept| {
        let mut kept = kept.borrow_mut();
        if let Some((at, hands_free)) = kept.as_ref()
            && at.elapsed() < DICTATION_KEEP
        {
            return *hands_free;
        }
        let hands_free = config_of_the_thread().voice.call_mode.is_hands_free();
        *kept = Some((Instant::now(), hands_free));
        hands_free
    })
}

/// A way of beginning a conversation was chosen, by the wave or a row of its menu, in the gear of a strip or in Settings (the window tells it when the file was written): it is the way that the wave
/// begins the next one at once, and not once the few seconds that the settings are kept for are over, or before the settings file has been written and read again.
pub(crate) fn call_way_chosen(hands_free: bool) {
    CALL_WAY.with(|kept| *kept.borrow_mut() = Some((Instant::now(), hands_free)));
}

/// A test that has chosen a way, or has read one from a file of its own, lets go of what the thread kept of it when it is done, for the thread may run another test (`CALL_WAY`).
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn call_way_forgotten() {
    CALL_WAY.with(|kept| *kept.borrow_mut() = None);
}

/// How big the way to the end is: a round button of 24 (the ladder's picture in it is 16, `controls::round_picture`) that stands where the pill stood, with the same middle and the same bottom edge.
const WAY: f32 = 24.0;
/// The ring of the way to the end is the ink at this share of an alpha, one point thick, and its wash under the pointer the ink at this one (the picture's numbers, design66 `P5_A`).
const WAY_RING: f32 = 0.12;
const WAY_WASH: f32 = 0.08;
/// The count on the way to the end: 14 high, at least as wide, its middle on the corner of the button, the digits at 9 points.
const WAY_COUNT: f32 = 14.0;
const WAY_COUNT_OUT: f32 = 6.0;
const WAY_COUNT_DIGITS: f32 = 9.0;

/// The count of what has come while the reader was above the end, on the top right corner of the way to it: the accent under the digits, which are written in the colour that is
/// written on a fill, and `99+` for what is more than a count can say in the room (`chat-latest-count`).
fn way_count(unread: usize, theme: Theme) -> AnyElement {
    let words = if unread > 99 { "99+".to_string() } else { unread.to_string() };
    named(
        div()
            .absolute()
            .top(px(-WAY_COUNT_OUT))
            .right(px(-WAY_COUNT_OUT))
            .h(px(WAY_COUNT))
            .min_w(px(WAY_COUNT))
            .px(px(S1))
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Press)
            // accent: press — the count on the way to the end
            .bg(theme.accent)
            .text_size(px(WAY_COUNT_DIGITS))
            .text_color(theme.on_fill)
            .child(words),
        || "chat-latest-count".to_string(),
    )
    .into_any_element()
}

/// What the pill over the field says that the agent is doing, in the two parts it is set in: the first word, which is the verb
/// (`Reading`, `Searching`, `Editing`) and shimmers while motion is wanted, and the rest of it.
pub(super) fn doing_parts(doing: &str) -> (&str, &str) {
    let doing = doing.trim();
    match doing.split_once(char::is_whitespace) {
        Some((verb, rest)) => (verb, rest.trim_start()),
        None => (doing, ""),
    }
}

/// What the `+` of the field's bar is filled with when it is pointed at (or has the keyboard) and when it is pressed; at rest it has none, a bare sign. The field is itself lit a step over the pane
/// (`field_ground`), so the plain quiet fill would be the very colour of what it stands on and read as no fill at all (3 of 256 apart in Cursio Dark); the quiet button on a lit thing is the step
/// further that the ladder keeps for it.
pub(super) fn attach_fills(theme: &Theme) -> design::Fills {
    design::quiet_on_picked(theme)
}

/// The `+` of the field's bar before it opens its list (his A810, as Cursor's): the bar's round button with the same picture at the same size, a box of `slots::HEIGHT`. It is the library's button, which is what a list hangs from (`plus_button`), and it is a stop of the Tab key. It is the click box and the picture and has no fill of its
/// own: the disc that is seen is behind it (`attach_circle`), the whole box, 24 points and 0.60 of the one row (`field::PLUS_CIRCLE`; his A964e asked for 0.61, which does not fit).
pub(super) fn plus_base(stop: &gpui_kit::FocusHandle) -> Button {
    Button::new("chat-attach-button")
        // The stop of the Tab key is the Thread's own handle (`ChatView::stop_handle`), so that the frame that draws the disc behind the button knows whether the keyboard is on it.
        .track_focus(stop)
        .icon(Icon::empty().path(assets::PLUS))
        // The library draws the picture at three quarters of the size it is given: this makes it one of the three sizes of a picture (as `widgets::round_button` does).
        .with_size(Size::Size(px(crate::controls::round_picture(slots::HEIGHT) * 4.0 / 3.0)))
        .shaped(Form::Round)
        .size(px(slots::HEIGHT))
        .p_0()
        .cursor_pointer()
        // No fill at rest (and none under the pointer, `plus_button`): the disc that is behind the button is what is seen, and what changes.
        .bg(gpui_kit::transparent_black())
        .tab_stop(true)
        .key_context(crate::controls::stop_context("chat-attach"))
}

/// How wide the list of the `+` is at the least: its rows are short, and a list that is no wider than they are looks cut.
const PLUS_LIST_LEAST: f32 = 200.0;

/// The plus menu offers attachments, picture comments, file mentions and commands. Commands require an empty field.
/// Tool access for this Thread and the defaults for new Threads appear separately, leaving the composer one line high.
fn plus_list(view: WeakEntity<ChatView>, theme: Theme) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, window, cx| {
        let nothing_written = view.read_with(cx, |this, cx| this.composer.read(cx).value().trim().is_empty()).unwrap_or(false);
        let can_comment = view.read_with(cx, |this, cx| this.can_comment_on_a_picture(cx)).unwrap_or(false);
        // `why` is what a row that is dim says when it is pointed at.
        let row = |words: &'static str, name: &'static str, why: Option<&'static str>, run: fn(&mut ChatView, &mut Window, &mut Context<ChatView>)| {
            let view = view.clone();
            crate::controls::menu_item(move |_, _| {
                let mut words = div().id(name).w_full().text_size(px(MENU_WORDS)).child(words);
                if let Some(why) = why {
                    words = words.tooltip(widgets::tip(why, None, None, theme));
                }
                named(words, move || name.to_string())
            })
            .on_click(move |_, window, cx| {
                view.update(cx, |this, cx| run(this, window, cx)).ok();
            })
        };
        let menu = menu
            .item(row(tr!("Attach files"), "chat-attach-files", None, |this, window, cx| this.pick_files(window, cx)))
            .item(row(tr!("Comment on an image\u{2026}"), "chat-attach-comment", (!can_comment).then(|| tr!("This Thread cannot take pictures")), ChatView::comment_on_an_image).disabled(!can_comment))
            .item(row(tr!("Mention a file"), "chat-attach-mention", None, ChatView::mention_a_file))
            .item(row(tr!("Commands"), "chat-attach-commands", (!nothing_written).then(|| tr!("Only in an empty field")), ChatView::show_commands).disabled(!nothing_written));
        // Where the capture of a window is on, the window behind Cursio and the others are offered under them (b2604, d). A PC's build offers no other window to attach (the eyes of that
        // capture are the Mac's), so those rows are not added there.
        #[cfg(not(all(windows, not(test))))]
        let menu = attach_window::rows(menu, &view, window, cx);
        // The tools of this Thread and, apart, those that a new Thread would be given.
        let menu = super::tools_list::plus_rows(menu, window, cx, view.clone());
        menu.min_w(px(PLUS_LIST_LEAST))
    }
}

/// The `+` as a button that opens its list from its top left corner, upward over itself as the overflow's does: the button of `plus_base` with its picture in `ink` (the quiet words' ink at
/// rest, a quieter one while the agent works: `field::working::signs`), with the tip that it has always had, which is not drawn over the list (`widgets::list_button`). It draws nothing at
/// rest and nothing under the pointer: the fill of a `+` that is pointed at (`attach_fills`) is the disc's, which stands behind it and takes it from the box that the pointer is on (`attach_circle`).
/// Its pressed fill (`attach_fills`) is the button's own, as it was before the disc: the library's button says `prevent_default` at the press, which keeps a group that stands behind it
/// from being pressed through it, and the library's popover opens the list on the press itself. The names are the old ones, so nothing that finds the button moves: a script presses
/// `chat-attach` and then the row it wants.
fn plus_button(theme: Theme, ink: gpui_kit::Hsla, stop: &gpui_kit::FocusHandle, view: WeakEntity<ChatView>, cx: &mut App) -> widgets::ListButton {
    let none = gpui_kit::transparent_black();
    let look = ButtonCustomVariant::new(cx).color(none).foreground(ink).hover(none).active(attach_fills(&theme).pressed);
    widgets::list_button("chat-attach-list", plus_base(stop).custom(look), Anchor::BottomLeft, plus_list(view, theme), widgets::tip(tr!("Attach files"), None, None, theme))
}

/// The disc of the `+` that is seen: `field::PLUS_CIRCLE` across, in the middle of the button's box. It has no fill at rest, so the `+` is a bare sign (the field's own hover, focus ring and
/// the model's chip are as they were, and nothing here lights a second thing); it takes the fill of a `+` that is pointed at (`attach_fills`) from the `group` that the box is, because the
/// button above it is the one that the pointer is on, and the same fill where the keyboard is on the button (`keyed`: the stop of the Tab key has the focus and the last input was a key).
pub(super) fn attach_circle(theme: Theme, group: &'static str, keyed: bool) -> impl IntoElement {
    let fills = attach_fills(&theme);
    let room = (slots::HEIGHT - field::PLUS_CIRCLE) / 2.0;
    named(
        div()
            .id("chat-attach-circle")
            .absolute()
            .top(px(room))
            .left(px(room))
            .size(px(field::PLUS_CIRCLE))
            .shaped(Form::Press)
            .bg(if keyed { fills.hover } else { gpui_kit::transparent_black() })
            .group_hover(group, move |style| style.bg(fills.hover)),
        || "chat-attach-circle".to_string(),
    )
}

/// Render under the header's own element path. Resolving the recipient can read
/// the Workspace, so it must wait until the window has finished building the pane.
#[derive(IntoElement)]
struct HeaderMedia {
    view: Entity<ChatView>,
    call: bool,
    width: f32,
    side: f32,
}

impl gpui_kit::RenderOnce for HeaderMedia {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // A transcript can redraw without its Workspace. Invalidate the header
        // once per displayed second or call transition, never on every sound level.
        if self.call {
            let key = ("thread-call-clock", self.view.entity_id().as_u64());
            window.use_keyed_state(key, cx, |_, cx: &mut Context<Subscription>| {
                let mut shown = self.view.read(cx).header_clock();
                cx.observe(&self.view, move |_, view, cx| {
                    let current = view.read(cx).header_clock();
                    if current != shown {
                        shown = current;
                        cx.notify();
                    }
                })
            });
        }
        self.view.update(cx, |chat, cx| chat.media_button(self.call, self.width, self.side, window, cx))
    }
}

impl ChatView {
    fn header_clock(&self) -> Option<(Option<u64>, u64, bool)> {
        self.call.as_ref().map(|model| (self.screen_call(), model.elapsed.unwrap_or_default().as_secs(), model.is_paused()))
    }

    /// Each available control reports whether it has a live session to identify.
    pub(crate) fn header_media(&self, cx: &Context<Self>) -> (Option<bool>, Option<bool>) {
        let call = self.in_conversation();
        let calls = call || (crate::voice::call::is_supported()
            && self.terminal.read(cx).chat().is_some_and(|log| !log.agentless && !log.over));
        let sharing = self.has_live_share(cx);
        let windows = sharing || (self.local && crate::screen::attended_ui::connected() && self.attended_agent(cx).is_some());
        (calls.then_some(call), windows.then_some(sharing))
    }

    pub(crate) fn header_button(view: &Entity<Self>, call: bool, width: f32, side: f32) -> AnyElement {
        HeaderMedia { view: view.clone(), call, width, side }.into_any_element()
    }

    pub(crate) fn inspector_key_available(&self, window: &Window, cx: &App) -> bool {
        !self.a_sheet_covers_the_cards() && self.edit_session.is_none() && !self.find.is_open()
            && (!self.focus.is_focused(window) || self.composer.read(cx).selected_range().is_empty())
    }

    fn media_button(&self, call: bool, width: f32, side: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        use crate::screen::attended_ui as share;
        let theme = self.theme;
        let (id, icon, shortcut) = if call {
            ("chat-voice-call", assets::AUDIO_LINES, crate::keymap::live::chord_or("⌥⌘J", "ctrl-alt-j"))
        } else {
            ("chat-screen", assets::DESKTOP, crate::keymap::live::chord_or("⌥⌘Y", "ctrl-alt-y"))
        };
        if !call && let Some(pill) = self.live_share_pill(width, side, cx) {
            return pill;
        }
        let active = if call { self.in_conversation() } else { self.has_live_share(cx) };
        let pending = !call && !active && share::with(|ui| ui.is_of(&self.share_owner(cx))
            && matches!(ui.step(), share::Step::Preview(_) | share::Step::Starting(_)));
        let tip = match (call, active) {
            (true, false) => tr!("Call"),
            (true, true) => tr!("Return to call"),
            (false, false) if pending => tr!("Cancel"),
            (false, false) => tr!("Share window"),
            (false, true) => tr!("Sharing options"),
        };
        let mut face = div().id(id).relative().flex_none().flex().items_center().justify_center()
            .w(px(width)).h(px(side)).gap(px(S1)).cursor_pointer()
            .role(gpui_kit::Role::Button).aria_label(tip)
            .shaped(if active { Form::Round } else { Form::Control })
            .when(active, |pill| pill.bg(theme.pill_hover))
            .hover(move |style| style.bg(design::hover(&theme, Tone::Raised)))
            .active(move |style| style.bg(design::pressed(&theme, Tone::Raised)))
            .tooltip(widgets::tip(tip, None, Some(shortcut.to_owned()), theme));
        if active && width > side {
            face = face.px(px(S2)).text_size(px(THREAD_META)).text_color(theme.text);
            if call {
                let (_, elapsed, paused) = self.header_clock().unwrap_or_default();
                face = face.child(widgets::dot(if paused { theme.waiting } else { theme.done }, 6.0))
                    .child(format!("{:02}:{:02}", elapsed / 60, elapsed % 60))
                    .child(glyph(icon, crate::controls::ICON_SMALL, theme.text_dim));
            } else {
                let owner = self.share_owner(cx);
                let label = share::with(|ui| ui.live().filter(|_| ui.is_of(&owner)).map(|live| match &live.scope {
                    share::Scope::Window { app, title, .. } => screen_choose::target::label(if app.is_empty() { title } else { app }),
                    share::Scope::Display { name, .. } => screen_choose::target::label(name),
                })).filter(|s| !s.is_empty()).unwrap_or_else(|| tr!("Window").to_string());
                face = face.child(glyph(icon, crate::controls::ICON_SMALL, theme.text_dim))
                    .child(div().min_w_0().truncate().child(label));
            }
        } else {
            face = face.child(glyph(icon, crate::controls::ICON, if active { theme.done } else { theme.text_dim }));
        }
        let button = crate::controls::key_stop(face, &self.stop_handle(id, cx), id, &theme);
        if call {
            let guard = self.voice_guard(id, window, cx);
            let session = self.screen_call();
            let button = button.child(guard.measure).on_mouse_down(MouseButton::Left, guard.down)
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    let allowed = match event {
                        ClickEvent::Mouse(_) => (guard.accept)(this, event, window, cx),
                        _ => this.stop_handle(id, cx).is_focused(window),
                    };
                    if allowed && this.screen_call() == session {
                        this.header_call(window, cx);
                    }
                }));
            let button = named(named(button, move || id.to_string()), || "chat-more-wave".to_string());
            let control = self.mic_with_menu(button, theme, cx);
            div().flex_none().on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation()).child(control).into_any_element()
        } else {
            let session = self.share_generation(cx);
            let generation = share::with(|ui| ui.control_stamp().0);
            let button = button.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if this.share_generation(cx) == session && share::with(|ui| ui.control_stamp().0 == generation) {
                    this.header_share(event.position(), window, cx);
                }
            }));
            named(named(button, move || id.to_string()), || "chat-more-screen".to_string()).into_any_element()
        }
    }

    fn header_call(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.call_is_on() {
            self.converse_as_chosen(cx);
            return;
        }
        self.focus_call_controls(window, cx);
    }

    pub(super) fn header_share(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        use crate::screen::attended_ui as share;
        use super::screen_share::Stand;
        if !self.local || !share::connected() { return }
        let Some(agent) = self.share_agent(cx) else { return };
        let picker = self.screen_picker(agent, cx);
        let owner = self.share_owner(cx);
        let (stand, stamp, call, live) = share::with(|ui| (
            screen_share::stand(ui, &owner), ui.control_stamp(), ui.call_of(&owner),
            ui.live().filter(|_| ui.is_of(&owner)).map(|live| (live.scope.clone(), live.reach, live.paused.is_some())),
        ));
        if stand == Stand::Mine && live.is_none() {
            let preview = share::with(|ui| matches!(ui.step(), share::Step::Preview(_)));
            self.press_share(if preview { share::Intent::Cancel } else { share::Intent::Stop }, window, cx);
            return;
        }
        let can_control = self.can_hand_over_share(call);
        self.open_popup_with("chat-screen-list", at, Anchor::TopRight, move |menu, view, theme, window, cx| {
            let Some((scope, reach, paused)) = live else {
                return screen_choose::list(view, picker, theme, stand)(menu, window, cx);
            };
            let item = |words: &'static str, command: share::Command, selected: bool| {
                let view = view.clone();
                let picker = picker.clone();
                let scope = scope.clone();
                let owner = owner.clone();
                crate::controls::menu_item(move |_, _| {
                    let icon = if selected { assets::CHECK } else { assets::BLANK };
                    crate::controls::menu_line(words.to_owned(), crate::controls::MenuLook { icon: Some(icon), ..Default::default() }, true, theme)
                }).on_click(move |_, window, cx| {
                    view.update(cx, |this, cx| {
                        this.close_small_menu(window, cx);
                        let valid = share::with(|ui| {
                            let now = ui.control_stamp();
                            ui.is_of(&owner) && ui.call_of(&owner) == call && now.0 == stamp.0
                                && ui.live().is_some_and(|live| live.scope == scope)
                                && (now == stamp || matches!(command, share::Command::Stop | share::Command::Access(share::Reach::Look)))
                        });
                        if valid && picker.current(this.share_agent(cx).as_deref(), this.share_generation(cx), this.screen_call(), stamp.0) {
                            this.voice_command(command.clone(), window, cx);
                        }
                    }).ok();
                })
            };
            let menu = menu.item(item(tr!("View only"), share::Command::Access(share::Reach::Look), reach == share::Reach::Look))
                .item(item(tr!("Control allowed"), share::Command::Access(share::Reach::Work), reach == share::Reach::Work)
                    .disabled(!can_control || paused || scope.is_display()))
                .separator()
                .item(item(tr!("Stop showing"), share::Command::Stop, false));
            menu.submenu(tr!("Choose another window"), window, cx, move |menu, window, cx| {
                screen_choose::rows(menu, &view, picker.clone(), theme, window, cx)
            })
        }, window, cx);
    }
}

/// A short click toggles dictation. Holding the mouse records only until release,
/// including a release outside the circle or after a redraw.
#[derive(Clone, Default)]
struct MicHold {
    pending: std::rc::Rc<std::cell::Cell<Option<Instant>>>,
    consumed: std::rc::Rc<std::cell::Cell<bool>>,
    released: std::rc::Rc<std::cell::Cell<Option<Instant>>>,
}

/// Touch has a native long press. Open the same menu as the keyboard and right button.
fn mic_long_press(handle: FocusHandle) -> AnyElement {
    gpui_kit::canvas(|_, _, _| {}, move |bounds, _, window, _| {
        window.on_mouse_event(move |event: &gpui_kit::LongPressEvent, phase, window, cx| {
            if phase == gpui_kit::DispatchPhase::Bubble && event.phase == gpui_kit::TouchPhase::Started
                && bounds.contains(&event.start_position) && bounds.contains(&event.position)
            {
                window.prevent_default();
                cx.stop_propagation();
                handle.dispatch_action(&crate::actions::ContextMenu, window, cx);
            }
        });
    }).absolute().inset_0().into_any_element()
}

impl ChatView {
    /// `Mention a file` of the `+`: an `@` where the words end, which opens the list of what can be named, and the person writes its first letters. It goes after a space where the words
    /// do not end in one (an `@` in the middle of a word is no mention: `chat_offer::word_at`).
    pub(super) fn mention_a_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().to_string();
        let mark = if text.is_empty() || text.ends_with(char::is_whitespace) { "@" } else { " @" };
        self.type_at_the_end(mark, window, cx);
    }

    /// `Commands` of the `+`: a `/` as the first word, which opens the list of the agent's commands. A `/` is a command only as the first word, so where words are written the row is
    /// dimmed and this does nothing; where only blanks are, they go, so that the `/` is the first word.
    pub(super) fn show_commands(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().to_string();
        if !text.trim().is_empty() {
            return;
        }
        if !text.is_empty() {
            self.composer.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.type_at_the_end("/", window, cx);
    }

    /// Types `mark` after what is written, with the keyboard in the field: the caret goes to the end (a draft that is written is added to, not broken into), and the field's own change
    /// opens the list that the mark asks for.
    fn type_at_the_end(&mut self, mark: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().to_string();
        self.composer.update(cx, |input, cx| {
            input.focus(window, cx);
            input.set_cursor_position(end_of(&text), window, cx);
        });
        self.type_text(mark, window, cx);
    }

    /// The right button came up on the root of the Thread, where nothing inside took it: the menu of the pane opens where it came up, if its press was noted here (`pane_press`: a press
    /// that a row took was never noted) and the pointer has not gone far since (a hand that slides is no click, `edit_box::is_a_click`). The window opens the menu (`ChatEvent::PaneMenu`).
    fn pane_menu_up(&mut self, up: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut Context<Self>) {
        let Some(down) = self.pane_press.take() else { return };
        let place = |point: gpui_kit::Point<gpui_kit::Pixels>| (f32::from(point.x), f32::from(point.y));
        if super::edit_box::is_a_click(place(down), place(up), false) {
            cx.emit(ChatEvent::PaneMenu(up));
        }
    }
}

/// What kind of row `item` is, as one word of `scroll_jumps::KINDS`, for the record of a page that jumped: the line of a run of work is a `run` whatever begins it; an answer (each block of
/// it) is an `answer`, a thought a `thought`, a call a `tool`, what the person said a `user`; a row that is about a picture (a message that carries one, a call that printed one) is a
/// `picture`, for such a row takes its height from a file that may come late; what stands at the end of a turn (its footer, the line of its checkpoint, an undo, the git card) is a
/// `footer`; anything else is `other`. `shown` is how the slot of the item has it.
pub(super) fn kind_word(item: &Item, shown: Option<Shown>) -> &'static str {
    if matches!(shown, Some(Shown::Run(_))) {
        return "run";
    }
    match item {
        Item::Said(_) => "answer",
        Item::Thought(_) => "thought",
        Item::Tool(tool) if super::pictures::carries(&tool.details) => "picture",
        Item::Tool(_) => "tool",
        Item::User { files, .. } if !files.is_empty() => "picture",
        Item::User { .. } => "user",
        Item::Footer { .. } | Item::Checkpoint { .. } | Item::Undone { .. } | Item::Git(_) => "footer",
        Item::Plan(_) | Item::Ask(_) | Item::Note { .. } | Item::Report { .. } | Item::Failure(_) | Item::Help(_) => "other",
    }
}

impl ChatView {
    /// What kind of row the row `row` of the list is (`kind_word`): the rows are numbered as the list has them, the first being the way to the earlier rows while some are left out
    /// (`self.from`), as the row that draws them reads them.
    pub(super) fn row_kind(&self, row: usize, cx: &App) -> &'static str {
        let built = self.from;
        if built > 0 && row == 0 {
            return "other";
        }
        let at = row - usize::from(built > 0);
        let ix = self.rows.get(at).map(|entry| entry.ix).or_else(|| chat_msgs::item_at(row, built));
        let item = ix.and_then(|ix| self.terminal.read(cx).chat().and_then(|log| log.items.get(ix)).map(|item| (ix, item)));
        item.map_or("other", |(ix, item)| kind_word(item, self.slots.get(ix).map(|slot| slot.shown)))
    }

    /// `row_kind` told finer, for the record of the frames that were slow (`slow_frames::KINDS`): the block of an answer that is a table is a `table` and one that is code is `code` (a
    /// short answer that is one row says the dearest of what it holds), and a call that put lines into a file or took them out is a `diff`; every other row says what `row_kind` says.
    pub(super) fn row_kind_fine(&self, row: usize, cx: &App) -> &'static str {
        let built = self.from;
        if built > 0 && row == 0 {
            return "other";
        }
        let entry = self.rows.get(row - usize::from(built > 0)).copied();
        let ix = entry.map(|entry| entry.ix).or_else(|| chat_msgs::item_at(row, built));
        let item = ix.and_then(|ix| self.terminal.read(cx).chat().and_then(|log| log.items.get(ix)).map(|item| (ix, item)));
        let Some((ix, item)) = item else { return "other" };
        match (kind_word(item, self.slots.get(ix).map(|slot| slot.shown)), item) {
            ("answer", Item::Said(text)) => {
                let cached = said_for_draw(&self.said_blocks, ix, text);
                super::slow_frames::answer_kind(&cached.blocks, entry.filter(|entry| entry.parts_len > 1).map(|entry| entry.part))
            }
            ("tool", Item::Tool(tool)) if super::slow_frames::is_diff(&tool.details) => "diff",
            (kind, _) => kind,
        }
    }

    /// Whether a sheet is over the Thread: the settings of an agent and the lists of its picker, the table that `Expand` opens, a helper's panel and the question about a link. They are the
    /// last layers of `draw`; a sheet that is added there is added here too, or the cards of the foot stand over it. (`a_sheet_is_up` of the empty room knows the first two only.)
    fn a_sheet_covers_the_cards(&self) -> bool {
        self.omp_sheet.is_some() || self.picker_sheet.is_some() || self.table_big.is_some() || self.report.is_some() || self.subs.open.is_some() || self.link_ask.is_some()
    }

    /// Reuse the text slot while it is empty. A draft keeps its own editable
    /// line inside the same composer, including when dictation began by key.
    fn inline_dictation(&self, bar: &crate::dictation::Bar, room: f32) -> Div {
        let listening = bar.stage == crate::dictation::Stage::Listening;
        let filtered = crate::dictation::FILLER_LANGUAGE.with_borrow(|language| language.as_deref()
            .map(|language| crate::dictation::cleanup::strip_fillers(&bar.words, language)));
        let words = filtered.as_deref().unwrap_or(&bar.words).trim();
        let bars = if room < 160.0 { 5 } else { 10 };
        let meter = bars as f32 * (dictation_bar::BAR_WIDTH + dictation_bar::BAR_GAP) + S2;
        let heard = if !listening { tr!("Processing voice input…").to_owned() }
            else if words.is_empty() { tr!("Listening…").to_owned() }
            else { dictation_bar::latest(&words.replace(['\r', '\n', '\t'], " "), room - meter) };
        let line = div().min_w_0().flex_1().truncate().text_color(self.theme.text).child(heard);
        let row = div().w_full().min_w_0().h(px(field::LINE)).flex().items_center().gap(px(S2)).overflow_hidden()
            .text_size(px(THREAD_META))
            .when(listening, |row| row.child(named(call_strip::meter(&bar.levels, bars, true, self.theme), || "chat-dictation-chart".into())))
            .child(named(line, || "chat-dictation-words".into()));
        named(row, || "chat-dictation".into())
    }

    /// Stop keeps the normal dictation behavior. The two explicit alternatives
    /// stay on its context menu without adding another row of buttons.
    fn dictation_menu(&self, stop: Div, cx: &Context<Self>) -> AnyElement {
        use crate::summon::{Command, send};
        use gpui_kit::component::menu::ContextMenuExt as _;
        let view = cx.entity().downgrade();
        let theme = self.theme;
        div().id("chat-dictation-menu").flex_none().child(stop)
            .context_menu(move |menu, _, _| {
                let item = |name: &'static str, label: &'static str, command| {
                    let view = view.clone();
                    crate::controls::menu_item(move |_, _| {
                        named(crate::controls::menu_line(label, Default::default(), true, theme), || name.into())
                    }).on_click(move |_, _, cx| {
                        view.update(cx, |this, _| {
                            if this.dictation.as_ref().is_some_and(|bar| bar.stage == crate::dictation::Stage::Listening) {
                                send(command);
                            }
                        }).ok();
                    })
                };
                menu.item(item("chat-dictation-send", tr!("Send voice input"), Command::DictateSend))
                    .item(item("chat-dictation-cancel", tr!("Cancel recording"), Command::DictateCancel))
            }).into_any_element()
    }

    fn recording(&self) -> bool {
        self.dictation.as_ref().is_some_and(|bar| bar.stage == crate::dictation::Stage::Listening)
            || self.attach.audio.as_ref().is_some_and(|audio| matches!(audio.state, super::call_field::AudioState::Capturing { stopping: false, .. }))
    }

    fn end_recording(&mut self, cx: &mut Context<Self>) {
        if self.recording() && !self.stop_audio(false, cx) {
            crate::summon::send(crate::summon::Command::Dictate);
        }
    }

    fn hold_mic(&self, held: MicHold, window: &mut Window, cx: &mut Context<Self>) {
        let began = Instant::now();
        held.released.set(None);
        held.pending.set(Some(began));
        let owner = self.who_now(cx);
        let focus = window.focused(cx);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(220)).await;
            this.update_in(cx, |this, window, cx| {
                if held.pending.get() == Some(began) && window.is_window_active() && focus == window.focused(cx)
                    && this.focus.contains_focused(window, cx) && this.who_now(cx) == owner
                    && this.empty && this.files.is_empty() && this.dictation.is_none() && this.attach.audio.is_none()
                    && !this.call_is_on() && !this.can_stop(cx)
                {
                    held.consumed.set(true);
                    this.composer_mic(window, cx);
                }
            }).ok();
        }).detach();
    }

    fn release_mic(&mut self, held: &MicHold, cx: &mut Context<Self>) {
        if held.pending.take().is_some() && held.consumed.get() {
            if self.recording() {
                self.end_recording(cx);
            } else if self.dictation.is_none() && self.attach.audio.is_none() {
                // A release can beat the shell's first listening frame.
                held.released.set(Some(Instant::now()));
            }
        }
    }

    pub(super) fn composer_mic_label(&self, cx: &App) -> &'static str {
        if self.attach.audio.is_some() { tr!("Stop recording") }
        else if dictation_settings().2 && self.can_record_audio(cx) { tr!("Record audio") }
        else { tr!("Dictate") }
    }

    /// The frame of the Thread. `Render::render` (`undrawable.rs`) asks for it inside the guard that catches a panic of the drawing: a Thread that cannot be
    /// drawn is a card with Reload, and the window goes on (`build156_when_things_go_away`, D4).
    pub(super) fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The frame of a Thread begins here for the record of the slow ones, whatever else the window draws before it (a view that only a scroll made dirty is drawn without its parents).
        super::slow_frames::began();
        if self.attach.audio.is_some() && !self.audio_current(cx) { self.remove_audio(cx); }
        // The detector of a flash reads the numbers of the list of the Thread that drew last (scripts and tests only).
        #[cfg(feature = "offscreen")]
        super::flash_frames::this_list(&self.list);
        // The cards between the last row and the field are laid after the tree, over everything plain, and so over a sheet that is only a child of it: while a sheet is over the Thread they stand
        // in their place instead, and the sheet, which comes after them, is over them and takes the presses (`foot_card::sheet_over_cards`).
        super::foot_card::sheet_over_cards(super::foot_card::SheetOf::Thread, self.a_sheet_covers_the_cards());
        let theme = self.theme;
        // Where the files that the words of the Thread name are looked for, for the chips of them (`file_chip`): the folder of an agent that works on this computer.
        file_chip::keep_root(cx.entity_id(), if self.local { self.agent_root(cx) } else { None });
        // A folder that did not answer in time is looked at again soon, for the files that the Thread's words and offers name (`late_links`).
        self.look_again_for_late_links(cx);
        // The pictures that the rows of this frame draw are the Thread's own, and the ones of its own that this frame leaves out are far from the reader (`picture_watch.rs`). The window is told too: what the
        // Threads of a window that rests had in view is on its screen, and the system's last word of trouble leaves it, whichever window drew last.
        crate::picture_cache::thread_framed(cx.entity_id(), cx);
        crate::picture_cache::thread_drawn_in(window.window_handle().window_id(), cx.entity_id(), cx);
        self.pictures_framed(cx);
        file_chip::keep_also(cx.entity_id(), if self.local { self.also_roots(cx) } else { Vec::new() });
        // The pictures drawn from bytes (diagrams, pictures in an answer) that were not drawn for a while are given back, once this frame has noted the ones it draws.
        crate::picture_cache::let_go_of_bytes_after_the_frame(window, cx);
        // This draw gives the platform the field's input handler, so a letter no longer has to be put in by hand (`letter_on_words`).
        self.letters_by_hand = false;
        // The key of the access menu is a wish for the chip of this frame only (`field_keys`).
        self.serve_key_asks();
        // A field that holds as many words as it would cost the frame to lay out is a chip over a file, before the frame lays them out (`fold_big_field`).
        self.fold_big_field(window, cx);
        // An assistant's Thread asks the window who it is told that it is, for the first message that it says (`standing.rs`).
        self.look_for_standing(cx);
        // Controls that only some rows have are made again by the rows that are drawn now, and are not known where they were.
        forget_named("chat-unqueue-");
        forget_named("chat-send-now-");
        forget_named("chat-goal-");
        forget_named("chat-subagent-tree-stop-");
        forget_named("chat-subagent-transcript-");
        forget_named("queue-up-");
        forget_named("queue-down-");
        forget_named("queue-edit-");
        forget_named("queue-send-now-");
        forget_named("queue-remove-");
        forget_named("queue-more-");
        forget_named("queue-take-back-");
        forget_named("chat-queued-row-");
        forget_named("chat-queue-steer-back");
        forget_named("chat-queue-room");
        forget_named("chat-send-now-");
        forget_named("chat-find-");
        forget_named("chat-retry");
        forget_named("chat-stopped-continue");
        forget_named("chat-failed-continue");
        forget_named("chat-error-");
        forget_named("chat-note-");
        forget_named("msg-");
        forget_named("user-file-");
        forget_named("chat-copy-");
        forget_named("chat-table-");
        forget_named("chat-link-ask");
        forget_named("chat-file-");
        forget_named("chat-footer-");
        forget_named("chat-code-");
        forget_named("chat-block-lines-");
        forget_named("chat-block-run-");
        forget_named("chat-call-");
        forget_named("chat-rule-");
        forget_named("chat-well-");
        forget_named("chat-prose-");
        forget_named("chat-heading-");
        forget_named("chat-quote-");
        forget_named("chat-list-");
        forget_named("chat-bullet-");
        forget_named("chat-web-place-");
        forget_named("chat-tool-");
        forget_named("chat-verb-");
        forget_named("chat-fold-");
        forget_named("chat-thought-");
        forget_named("chat-thinking-label-");
        forget_named("chat-visual-");
        forget_named("chat-math-");
        forget_named("chat-earlier");
        forget_named("turn-undo-");
        forget_named("undo-");
        forget_named("chat-hunk-accept-");
        forget_named("chat-hunk-reject-");
        forget_named("turn-changes-");
        forget_named("turn-keep-all-");
        forget_named("turn-revert-");
        forget_named("revert-");
        forget_named("turn-open-changes-");
        forget_named("chat-file-");
        forget_named("chat-context-");
        forget_named("chat-ask-");
        forget_named("chat-answered-");
        forget_named("chat-drift-");
        forget_named("chat-suggest-");
        forget_named("chat-stop-spinner");
        forget_named("chat-sticky-");
        forget_named("computer-card");
        forget_named("chat-todos-");
        forget_named("chat-todo-");
        forget_named("chat-subagents-");
        forget_named("chat-subagent-");
        forget_named("chat-latest");
        forget_named("chat-said-");
        forget_named("chat-edit-");
        forget_named("chat-changed-");
        forget_named("chat-edits-more-");
        forget_named("offer-");
        forget_named("omp-");
        // The chips of the settings and the rows of their menus are named by the id that the agent gave the setting (`effort`, `thinking`,
        // `reasoning_effort`, or none, for the chip of an agent that says nothing of its options), and the model's chip has its name and how
        // much it thinks in it: a level that the chip does not say any more, or a mode that the agent no longer has, is not where it was.
        forget_named("chat-setting-");
        forget_named("chat-model-");
        // The card of the effort row, beside those rows: its box and the stops are drawn only while the card is open.
        forget_named("chat-effort-");
        forget_named("chat-opt-");
        // The words, the dot, the note and the brain of the rows of those menus (`chat-menu-mode-plan-note`): they go with the menu, as its rows do.
        forget_named("chat-menu-");
        forget_named("chat-reconnecting-line");
        forget_named("chat-restart-agent");
        forget_named("chat-retry-line");
        // The one line after the last row of a Thread at work: its box, its verb and what it says are drawn again in each frame (`live_line`).
        forget_named("chat-live-");
        forget_named("chat-new-line");
        // The card of a side (`side`), which is drawn over the pane while one is open: all its names begin with this.
        forget_named("chat-side");
        // The row over the field of the empty Thread (`newroom`): its words and its door are drawn only while the field stands in the middle.
        for name in ["chat-new-agent", "chat-new-folder", "chat-new-where", "chat-starting"] {
            forget_named(name);
        }
        // The new tab's page (`start_page`) names its tiles `chat-start-*`, and they are drawn again in each frame of the page.
        forget_named("chat-start-");
        // The card of an adapter that is being fetched (`start_card`): it stands in the place of the quiet start line only while the fetch goes on.
        forget_named("chat-fetch");
        // A Thread that is the new tab's page draws nothing of itself: no row, no field, no list. The page is a view of its own that fills the pane, and the
        // keyboard handle that the field has is the page's.
        if let Some(state) = &self.page {
            if state.page.read(cx).has_tiles(cx) {
                return named(div().size_full().min_h_0().flex().flex_col().child(div().flex_1().min_h_0().child(state.page.clone())), || "chat".to_string());
            }
            // Nothing is left to choose from (every agent of it is gone, or something was said in the Thread): the Thread is a Thread again, and the window is told.
            self.page = None;
            cx.emit(ChatEvent::PageDone);
        }
        // The message that was sent has come, or the page that it stands on goes on or ends: before the list is read and built (`send_top`).
        self.send_top_step(cx);
        // Back at the end of the conversation, there is nothing in it that was not seen.
        if self.unread > 0 && !self.list.read(cx).is_scrolled_up() {
            self.unread = 0;
        }
        let view = cx.entity().downgrade();
        // A pane under 200 points has no room for the row, the field and the rows of the list: the Thread says so and offers `Zoom pane` (`give_up`).
        if self.narrow_class() == narrow::Class::Tiny {
            self.keyboard_to_what_is_drawn(window, cx);
            // A move of the foot of the list that stood when the pane shrank is asked for again at every frame by the canvas of the pane, and nothing here takes it (`Marks::forget_the_foot`).
            self.rest.marks.forget_the_foot();
            return self.give_up_view(&view, cx);
        }
        let terminal = self.terminal.clone();
        let mono = self.mono.clone();
        // How the Thread is coming up in this frame, read once: the room, the list, the field and the animation behind the room all follow this one value (`Start::of`).
        let start = self.states.read(cx).start(cx);
        let (covered, hides) = (start.covers, start.hides_the_list());
        self.follow_voice_layout(start.plain_fresh, cx);
        let docked = self.call_transcript_open();
        let shared = self.voice_middle_state(cx);
        // A shared-window decision normally lives under its picture. Keep the
        // same decision in the foot when the transcript occupies the middle.
        let sharing = self.screen_card(window, cx).or_else(|| {
            let voice = shared.as_ref().filter(|_| docked)?;
            Some(screen_card::asking_card(self.theme, voice.asking.clone()?, &voice.agent, cx).width(self.foot_width()))
        });
        let blocked = covered && !start.plain_fresh;
        let call_stage = self.call_stage(cx);
        let voiced = (!docked && shared.is_some()) || call_stage.is_some();
        let space = if blocked || voiced || self.call_is_on() || sharing.is_some() || self.voice_state(cx).is_some() || self.ask_now(cx).is_some() {
            None
        } else {
            self.space_up(cx)
        };
        self.prepare_history_search(space.is_some(), window, cx);
        let spaced = false;
        // A saved Thread whose session has just loaded comes in over 150 ms, the WHOLE list at once and never a row at a time (F05, `quiet_start::ListFade`): a list that was in
        // sight, a turn that is alive and a row that is added fade nothing. A frame is asked for while it goes, unless the clock is stepped by hand.
        let list_in = {
            let done = self.list_fade.progress(hides, widgets::moves(), widgets::now());
            if self.list_fade.is_going() && !widgets::step_mode() && !self.still {
                window.request_animation_frame();
            }
            widgets::Tempo::ARRIVE.curve.at(done)
        };
        // A list of offers over the room of a Thread that began anew cuts its mark in half where it is tall (a pi Thread's, which has the most
        // commands, at 760 points of window): while one is open that room is left out, and it is there again when the list goes.
        let room_under_offers = self.offering.is_some() && start.fresh;
        self.address(window, cx);
        let restarting = self.restarting;
        // `agent_up`: the agent can be asked for what it has (the chips of the bar). `usable`: the field takes words, which are held for the agent where it
        // is still on its way (`held`). What stands in the way of the tray's buttons is `compact_blocker`, which the palette's `Compact context` asks as well and which the bar writes down at every frame (`tray_buttons`).
        let (who, cwd, (_, usable), nothing, starting, working, hints) = terminal
            .read(cx)
            .chat()
            .map(|log| {
                (
                    log.who.clone(),
                    log.cwd.clone(),
                    {
                        let agent_up = (log.ready || restarting) && !log.over;
                        (agent_up, agent_up || (chat_states::takes_words_while_starting(log) && !log.over))
                    },
                    log.ready && !log.over && log.items.is_empty(),
                    !log.ready && !log.over && log.items.is_empty() && log.asked().is_none(),
                    log.working.is_some(),
                    (!log.commands.is_empty(), self.local),
                )
            })
            .unwrap_or_default();
        // The first message waits for a worktree to be made: the field takes no words until it is there or the person cancelled (`isolation`).
        let usable = usable && !self.isolation_busy(cx);
        // A Thread whose agent ended has its field under the band, and a message typed in it resumes the Thread and goes with it (`resume_by_message`, b2415).
        let resumes = self.resumes_on_message(cx);
        let usable = usable || resumes;
        // The line of a silent start may carry the row of the card about a version that is known not to work: it is looked at once for each start.
        if starting {
            self.look_for_known_bad(cx);
        } else if self.silent_bad != SilentBad::Unasked {
            self.silent_bad = SilentBad::Unasked;
        }
        let preparing = terminal.read(cx).chat().and_then(|log| log.preparing.as_ref().map(|(_, secs)| *secs));
        // What the first start of this agent is about to fetch, said before a byte has come (`Event::Fetching`): the card that says it and offers Stop (`start_card`).
        let fetching = terminal.read(cx).chat().and_then(|log| log.fetching);
        // The field stands in the middle of the pane while the Thread has nothing said in it or its agent is starting (see `newroom`), unless the middle of the Voice screen is up: it fills the
        // pane over the field, which then stands at the foot, under the strip of the conversation.
        let plain_fresh = start.plain_fresh && !spaced && !voiced;
        let wants_middle = start.field_in_middle && !voiced && !spaced;

        // The answer that is being written comes into view by whole words, at a pace that follows the stream (see `reveal`).
        self.reveal_frame(cx);
        // The end of the list glides in its box while the reader follows it and motion is wanted (see `glide`).
        self.find_end(cx);
        // What the foot of the list did in the frame before (a bar came over the field or went) is taken into the room under the last row (see `rest`).
        let up = self.list.read(cx).is_scrolled_up();
        self.take_the_foot(working, up);
        // A glide of the list to a message that a key between messages went to (`prompt_walk`): the list is taken the part of the way that the time says,
        // before the rows are laid out, and put at the message to the last bit when the time is up.
        self.glide_walk(window, cx);
        // Where the two keys would go, for a scripted run to read (`prompt_walk`): the rows of the last frame, so it is the place that the keys will act from.
        #[cfg(feature = "offscreen")]
        {
            crate::probe::forget_exact("chat-prompt-prev");
            crate::probe::forget_exact("chat-prompt-next");
            self.say_the_ways(cx);
        }
        // The line after the last row that says what the agent does now, and the room that it keeps under the last row: the end of a Thread that fills the pane rises by it once,
        // in the first frame of a turn at work, before the line comes (see `live_line`). A frame is asked for while it comes, changes its words or moves the room, unless the clock is stepped by hand.
        // The card of the wait for a session says nothing for its first `quiet_start::LOADING_AFTER` (build240): the frame that draws it is asked for when that
        // is over. The line of a start has its own wait (`live_line::START_AFTER`), counted from the beginning of the start (`began_ago`), and the room and the
        // pill that need that line to have come (`line_up`) come with it.
        if self.loading_is_young(cx) {
            self.wake_for_loading(window, cx);
        }
        // A start that has gone on long, a session that is read for long and a link that is picked up again count their seconds by the beat (`time_keeping`): a wait that says nothing draws no
        // frame by itself, and the beat is asked for here, in the frame that finds it old enough (it keeps nothing running while the wait is young).
        self.keep_time(cx);
        // A Stop of this window that the agent has not heard for `STOP_WAIT`: the line says so, and the button is Force stop in the same frame.
        let unheard = self.stop_look(cx) == super::view_draft::StopLook::Force;
        // A Stop of this window, or of the agent's own word that it is stopping: the line says `Stopping` from the frame of the press (b2055).
        let stopped = self.stop_standing(cx);
        // The computer came back while this turn was at work (`returned`): what the agent had told then, while it has told nothing since.
        let returned = self.returned_now(cx);
        let laid = {
            let term = terminal.read(cx);
            // The agent at work, or the agent on its way up: one line for both, under the last row (`live_line::start_facts`).
            let facts = term
                .chat()
                .and_then(|log| live_line::facts_for_frame(log, term.link_is_said(), covered, term.chat_command()))
                .map(|facts| {
                    // Helpers of this chat that are at work are named where the line would only say `Working` (`Facts::helped_by`): the window knows its panes, and
                    // asks for the roster only then.
                    facts
                        .began_ago(term.start_age())
                        .not_stopped(unheard)
                        .stopped(stopped)
                        .returned(returned)
                        .carried(term.chat().is_some_and(|log| self.row_tells_the_work(log)))
                        .helped_by(|| self.family_working(cx))
                });
            // A turn that failed and is sent again by itself says so in the line (`build53_retry_after_failure`).
            let tries = term.chat().and_then(|log| log.retrying);
            let now = live_line::clock();
            self.live.hold_room_for_words(!self.reveal.is_idle());
            self.live.card_asks(term.chat().is_some_and(|log| log.asked().is_some()), now);
            self.live.lay_with(facts.as_ref(), tries, now, widgets::moves())
        };
        if laid.frames && !widgets::step_mode() && !self.still {
            window.request_animation_frame();
        }
        // A plugin that checks turns holds the end of this turn (`turn_hold`): its words hang under the last row as the live line does, in the room that the line
        // would keep, and never while the line stands (the agent works: the hold is for the turn that ended).
        let hold = self.turn_hold(cx).filter(|_| laid.line.is_none() && !laid.quiet);
        // In a Thread that is not wide the question of an `ask` and its two buttons do not stand on one line (`turn_hold::stacked`).
        let hold_stacked = turn_hold::stacked(self.narrow_class());
        // What holds the answer (`work_block`) hangs under the last row as well, under the line or the hold where one stands, and keeps its room under them.
        let work = self.work_shown(cx);
        self.work_stop_kept(work.as_ref(), window, cx);
        let work_below = if laid.line.is_some() { live_line::ROOM } else { hold.as_ref().map_or(0.0, |hold| turn_hold::room(hold, hold_stacked)) };
        // The room of the tray of to-dos is the top of the list; the room under the end is what the line and the hold keep, and is one number (see `rest`).
        let todos_room = self.todos_room(cx);
        let work_room = work.as_ref().map_or(0.0, |work| work.room);
        let room = self.room_for_rows(laid.room.max(hold.as_ref().map_or(0.0, |hold| turn_hold::room(hold, hold_stacked))) + work_room, working, window);
        // The line of the start has come (`COME_AFTER`): where there is no row to hang it under, the room or the pill says it in the same frames.
        let line_up = laid.line.is_some();
        let live = laid.line;
        let marks = self.rest.marks.clone();
        let has_todos = todos_room > 0.0;
        // How far the column stands from the Thread's edge: 16 where there is room, 8 in a Small pane (`narrow::margin`), for the rows, the sticky head and the field alike.
        let margin = self.column_margin();
        // Where the foot of what sticks to the top is drawn in this frame, for the list to be cut at where the pane is see-through (`cursor::shown_rows`).
        let foot = cursor::Foot::default();
        // How far the strip on the field's top edge lifts the way back to the latest over where it stands without one: told below, once the strip is known, and read when the
        // pill is drawn, which is after this.
        let strip_reach: std::rc::Rc<std::cell::Cell<f32>> = Default::default();
        // Words that are selected here hold the list where it stands (`selection_holds_the_list`).
        let holds = self.selection_holds_the_list(window, cx);
        let rows = {
            let pill_reach = strip_reach.clone();
            let (terminal, view, mono) = (terminal.clone(), view.clone(), mono.clone());
            let unread = self.unread;
            let scrolled_up = self.list.read(cx).is_scrolled_up();
            // While the earlier rows are left out, the first row of the list is the way to them and the items are the rows after it.
            let (built, earlier) = (self.from, chat_msgs::earlier(self.from));
            let seen = self.spans.clone();
            let row_items = self.row_items.clone();
            // The way to the end is a quiet round arrow (the owner's A959, design66 `P5_A`; Cursor's): no fill, the arrow in the dim ink, a wash of the ink at 8 per cent (the picture's number; the
            // recipe's own is 6, `design::wash`) under the pointer and the recipe's when pressed.
            let jump = ButtonCustomVariant::new(cx)
                .color(gpui_kit::transparent_black())
                .foreground(dim(theme))
                .hover(crate::theme::wash_of(theme.text, WAY_WASH))
                .active(design::press(&theme));
            let live_rows = live.clone();
            let hold_rows = hold.clone();
            let work_rows = work.clone();
            // The last item that has a row (a message that waits and a question that waits have none: `list_slots::parked`, `waits`): the end of its last row is
            // where the conversation ends for the eye, and the line and the room under the end of the list belong to that row (as the box of the glide does, `glide::tail`).
            let drawn_item = last_drawn(&self.slots);
            // The view's own handle for the guard of the rows, taken before `row_at` takes the other one.
            let guard = view.clone();
            // And for the record of a page that jumped, which asks what kind of row a number is (`row_kind`) when a frame jumps and never otherwise.
            let kinds = view.clone();
            // And for the record of the frames that were slow, which asks the same of the rows of a frame that took long, in more kinds (`row_kind_fine`).
            let fine_kinds = view.clone();
            // The row at `at`, and whether it is the end of the last item that has a row.
            let row_at = move |at: usize, window: &mut Window, cx: &mut App| -> (AnyElement, bool) {
                if built > 0 && at == 0 {
                    return (earlier_row(earlier, theme, &view), false);
                }
                let idx = at - usize::from(built > 0);
                let entry = view
                    .read_with(cx, |this, _| this.rows.get(idx).copied())
                    .ok()
                    .flatten()
                    .or_else(|| chat_msgs::item_at(at, built).map(|ix| RowEntry { ix, part: 0, parts_len: 1, sig: 0 }));
                let Some(entry) = entry else {
                    return (div().into_any_element(), false);
                };
                let ends = drawn_item.is_some_and(|item| entry.ix == item && entry.part + 1 == entry.parts_len);
                if entry.parts_len > 1 {
                    let is_end = entry.part + 1 == entry.parts_len;
                    let part = cursor::recorded_part(
                        said_part_row(entry.ix, entry.part, entry.parts_len, theme, &mono, &view, window, cx),
                        entry.ix,
                        at,
                        is_end,
                        &seen,
                        &view,
                    );
                    // The line hangs under the row INSIDE the box of the glide, so that it goes up with the row (see `live_line::hang`).
                    let hung = turn_hold::under(live_line::hang(part, ends, live_rows.as_ref(), theme, &view, cx), ends, hold_rows.as_ref(), theme, &view, hold_stacked);
                    let hung = work_block::under(hung, ends, work_rows.as_ref(), work_below, theme, &view);
                    let glided = glide::tail(hung, entry, at, &view, cx);
                    #[cfg(feature = "offscreen")]
                    let glided = super::flash_frames::row_mark(glided, entry.ix, entry.part, "answer");
                    return (glided, ends);
                }
                let item = terminal.read(cx).chat().and_then(|log| row_items.borrow_mut().item_of(log, entry.ix));
                match item {
                    Some(item) => {
                        let ix = entry.ix;
                        let fold = !ends && matches!(&*item, Item::Said(_)) && terminal.read(cx).chat().is_some_and(|log| {
                            *log.items.memo_for("answered-worker-wait", ix, |rows| answered_wait(rows, ix))
                        });
                        let content = if fold {
                            let key = format!("worker-wait-{ix}");
                            let open = view.read_with(cx, |this, _| this.is_open(&key, false)).unwrap_or(true);
                            let handle = view.clone();
                            let toggle = crate::controls::chip(SharedString::from(key.clone()),
                                if open { tr!("Show less") } else { tr!("Show more") }, theme)
                                .on_click(move |_: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    handle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                                });
                            div().flex().flex_col().items_start()
                                .children(open.then(|| row(&item, ix, theme, &mono, &view, window, cx)))
                                .child(named(toggle, move || format!("worker-wait-{ix}"))).into_any_element()
                        } else {
                            row(&item, ix, theme, &mono, &view, window, cx)
                        };
                        let row = cursor::recorded(content, ix, at, &seen, &view);
                        let hung = turn_hold::under(live_line::hang(row, ends, live_rows.as_ref(), theme, &view, cx), ends, hold_rows.as_ref(), theme, &view, hold_stacked);
                        let hung = work_block::under(hung, ends, work_rows.as_ref(), work_below, theme, &view);
                        let glided = glide::tail(hung, entry, at, &view, cx);
                        #[cfg(feature = "offscreen")]
                        let glided = {
                            let shown = view.read_with(cx, |this, _| this.slots.get(entry.ix).map(|slot| slot.shown)).ok().flatten();
                            super::flash_frames::row_mark(glided, entry.ix, entry.part, kind_word(&item, shown))
                        };
                        (glided, ends)
                    }
                    None => (div().into_any_element(), false),
                }
            };
            let stand = foot.clone();
            let row_marks = marks.clone();
            let moves = widgets::moves();
            // While the way back to the latest is up, the foot of the list lets go of the rows over clear ground that the way back stands on: a soft band of the
            // pane's colour where the pane is solid, and the list cut above that ground where it is see-through, for nothing of the Thread's own can be painted in
            // the colour of such a pane. The list is cut once, as a whole, at the same place as under the stand at the top (`cursor::trimmed`), and no row is cut for itself.
            let see_through = theme.glass || theme.pane_is_see_through();
            let rise: std::rc::Rc<std::cell::Cell<f32>> = Default::default();
            MessageScroller::new("chat-list", self.list.clone(), move |at, window, cx| {
                // The last row takes the height that a bar took from the foot of the list in this very frame from its room, so that no row moves (see `rest`).
                // A row that cannot be made is caught here: the Thread says so in a card and the window goes on (`undrawable::guard_row`).
                let (row, ends) = undrawable::guard_row(&guard, cx, |cx| row_at(at, window, cx));
                let under = if ends { row_marks.room_under(room, moves) } else { 0.0 };
                if ends {
                    row_marks.laid_under(under);
                }
                rest::under(row, under)
            })
            .jump_button(self.pill_in_this_frame(cx))
            // A reader whom a small turn of the wheel left a few points short of the end is taken back to it once his hand is still (`takes_the_end_back`).
            .with_idle_relatch()
            .with_hold(holds)
            .with_foot(super::scroller::Foot { ground: (!see_through).then(|| pane(theme)), glass: theme.glass.then_some(theme), rise, stand })
            // Each row brings the room above it (see `slots`), and stands in a column of its own that is as wide as a line
            // is read at ease (`COLUMN`), in the middle of a pane that is wider.
            .with_row_style(StyleRefinement::default().pb(px(0.0)).pl(px(margin)).pr(px(margin)))
            .with_list_padding(px(S4 + todos_room), px(END))
            // The room of the page that a message that was sent stands on is the end of the list, and no Thread: the scrollbar leaves it out (`send_top`).
            .with_page(self.rest.top.shared.clone())
            .with_log_room(room + self.rest.top.shared.room())
            .with_blank({
                let (marks, page) = (marks.clone(), self.rest.top.shared.clone());
                move || marks.blank_laid() + page.room_now()
            })
            .with_reader_name(tr!("Thread messages"))
            .with_kind(move |row, cx| kinds.read_with(cx, |this, cx| this.row_kind(row, cx)).unwrap_or("other"))
            .with_slow_kind(move |row, cx| fine_kinds.read_with(cx, |this, cx| this.row_kind_fine(row, cx)).unwrap_or("other"))
            .with_jump_button_label(tr!("Back to the latest"))
            // The pill comes up and goes down over `Tempo::ARRIVE` (the table's `normal`, the one fade that the button of Cursor's Thread has both ways); where motion is not
            // wanted it is there or not.
            .with_jump_button_transition(if widgets::moves() { widgets::Tempo::ARRIVE.time } else { Duration::ZERO })
            .with_jump_button_renderer(move |button| {
                let anchor = widgets::Anchor::default();
                let mut button = button
                    .custom(jump)
                    // A button that a hand presses is a stop of the Tab key too: it is the way back to the latest when the list was scrolled up.
                    .tab_stop(true)
                    .key_context(crate::controls::stop_context("chat-latest"))
                    // The button stands over the rows of the list, over the box of one of his messages too, and a press on it is its own: under it
                    // that box would open the message for editing and take the keyboard from the field. A wheel goes on to the list.
                    .block_mouse_except_scroll()
                    // The library draws the picture at three quarters of the size it is given: this makes it one of the three sizes of a picture (as `round_button` does).
                    .with_size(Size::Size(px(crate::controls::round_picture(WAY) * 4.0 / 3.0)))
                    // No fill, a ring of one point of the ink at 12 per cent, and the arrow in the dim ink.
                    .bg(gpui_kit::transparent_black())
                    .border_color(crate::theme::wash_of(theme.text, WAY_RING))
                    .text_color(dim(theme))
                    .shaped(Form::Round)
                    .size(px(WAY))
                    .p_0()
                    // Clear of the strip that stands on the top edge of the field, which reaches up into the list by its whole height (`foot_chips::STRIP`): S2 over it, and with
                    // no strip as far over the foot as the scroller lifts it (one rem) and S2 more.
                    .mb(px(S2 + pill_reach.get()))
                    .accessibility_label(tr!("Go to the end of the Thread"));
                // It says what it is and the key that goes there (the table's own words and its key: `thread-end`), standing beside it as the other round buttons' tips do.
                anchor.hang(button.interactivity(), widgets::tip(tr!("Go to the end of the Thread"), None, crate::keymap::live::hint("thread-end").map(str::to_string), theme));
                let button = button.child(anchor.mark());
                // What has come while the reader was away is a count on the button's top right corner, and no word is on the button.
                let button = if unread > 0 { button.child(way_count(unread, theme)) } else { button };
                if scrolled_up {
                    named(named(button, || "chat-latest".to_string()), move || format!("chat-latest-{unread}"))
                } else {
                    button
                }
            })
        };

        let has_waiting_queue = !working
            && self
                .terminal
                .read(cx)
                .chat()
                .is_some_and(|log| log.items.queued_users() > 0);
        let written = self.attach.audio.is_some() || !self.empty || !self.files.is_empty() || has_waiting_queue;
        // A message that was sent and has not come into the Thread yet (`Latest::in_flight`) is still being sent: the field is empty and no turn is at work in those frames, and the button was the
        // microphone for them, a blink of the round button at every message (the arrow, the microphone, the Stop). It stays the arrow until the turn takes it over.
        let in_flight = terminal.read(cx).chat().is_some_and(|log| self.rest.latest.in_flight(log.items.len()));
        let sending = (written || in_flight) && usable;
        // While the agent works or waits to be answered and there is nothing to send, the button is the way to stop it, as Escape is.
        // The question to sign in is no turn of the agent's to stop: nothing runs while it waits, and a stop square there asked what it would stop
        // (build240, his A712); the arrow is the muted one, as in a Thread that has nothing written.
        let busy = self.can_stop(cx);
        let recording = self.recording();
        let as_stop = busy && !sending && !recording;
        // A stop that this window asked for is over with the turn it stopped.
        if !busy || !self.stop_stands(cx) {
            self.stop_asked = false;
        }
        // The attachment button is quieter while the agent works.
        let signs = field::working::signs(theme, working);
        let clip = (self.local && usable).then(|| {
            // The box that is clicked is `slots::HEIGHT` as it was, and it is the library's button that opens the list of the `+` (`plus_button`); the disc that is seen in it is
            // `field::PLUS_CIRCLE` and stands behind the button's picture, in the box that the pointer is on (`attach_circle`).
            let group = "chat-attach-group";
            // The keyboard lights the `+` as the pointer does, and only where the last input was a key (the rule of GPUI's own `focus_visible`, `controls::ring_shown`).
            let stop = self.stop_handle("chat-attach", cx);
            let keyed = crate::controls::ring_shown(stop.is_focused(window), window.last_input_was_keyboard());
            let button = plus_button(theme, signs.0, &stop, cx.entity().downgrade(), cx);
            named(div().group(group).relative().flex_none().size(px(slots::HEIGHT)).child(attach_circle(theme, group, keyed)).child(button), || "chat-attach".to_string())
        });
        let clip = clip.map(|clip| named(clip, || "chat-attach-menu".to_string()));
        // Keep the attachment slot while the agent starts. The primary slot never changes width.
        let coming = !usable && terminal.read(cx).chat().is_some_and(|log| !log.over);
        let clip = clip.map(IntoElement::into_any_element)
            .or_else(|| (self.local && coming).then(|| div().flex_none().size(px(slots::HEIGHT)).into_any_element()));
        let listening = self.dictation.as_ref().is_some_and(|bar| bar.stage == crate::dictation::Stage::Listening);
        let processing = self.dictation.as_ref().is_some_and(|bar| bar.stage == crate::dictation::Stage::Processing);
        let inline = listening || processing;
        if inline { forget_named("chat-dictation"); }
        let enabled = dictation_is_on() || (dictation_settings().2 && self.can_record_audio(cx));
        let mic_here = recording || (usable && !sending && !as_stop && enabled && !self.call_is_on());
        let mic_tip = if recording { tr!("Stop recording") } else { self.composer_mic_label(cx) };
        let held = window.use_keyed_state(("mic-hold", cx.entity_id().as_u64()), cx, |_, _| MicHold::default()).read(cx).clone();
        if !mic_here {
            held.pending.set(None);
            held.released.set(None);
        } else if recording && held.released.take().is_some_and(|at| at.elapsed() < Duration::from_millis(500)) {
            self.end_recording(cx);
        }
        let files = self.files_row(cx);
        // What the card is in this frame: one row, or the stacked card that it was before the row (`field::shape`, from what is written,
        // what is attached and what the bar measured last).
        self.settle_most_rows(cx);
        let shape = self.settle_shape(files.is_some() || (inline && !self.empty), window, cx);
        let action = if processing {
            for name in ["chat-voice", "chat-voice-circle", "chat-send", "chat-send-circle", "chat-stop", "chat-stop-spinner"] {
                crate::probe::forget_exact(name);
            }
            let id = "chat-dictation-cancel";
            let cancel = round_button(id, assets::CLOSE, theme, SEND).stop(id)
                .tooltip(widgets::tip(tr!("Cancel recording"), None, None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, _| {
                    if this.dictation.as_ref().is_some_and(|bar| bar.stage == crate::dictation::Stage::Processing) {
                        crate::summon::send(crate::summon::Command::DictateCancel);
                    }
                }));
            named(cancel, || id.into()).into_any_element()
        } else {
            // The microphone in Send's place has the fill of a lit Send: it is lit for the change from one look to another (the arrow that comes with the first word is no fade out of a muted one).
            let lit = sending || as_stop || mic_here;
            // The button is muted when there is nothing to send and in the accent when there is: it changes from one to the other, not in a
            // blink. Send is a little smaller at the moment it becomes lit, and grows to its size.
            self.morph = self.morph.look(lit, as_stop);
            let epoch = self.morph.epoch;
            // What the button is made of is one function, which the field of a side's card asks too (`cards::send_colours`).
            let colours_of = |lit: bool, as_stop: bool| send_colours(theme, lit, as_stop);
            let colours = colours_of(lit, as_stop || recording);
            forget_named(if as_stop || mic_here { "chat-send" } else { "chat-stop" });
            if mic_here {
                forget_named("chat-stop");
                forget_named("chat-send-circle");
            } else {
                forget_named("chat-voice");
                forget_named("chat-voice-circle");
            }
            forget_named("chat-stop-spinner");
            // The ring of the keyboard is round the round control while the keyboard is on it and a key put it there (`controls::ring_shown`); one stop is Send, the microphone and Stop.
            let action_stop = if mic_here { "chat-voice-disc" } else { "chat-send-stop" };
            let ring = crate::controls::ring_shown(self.stop_handle(action_stop, cx).is_focused(window), window.last_input_was_keyboard());
            if as_stop {
                // Stop is the round button that Send is, with the stop square in it and no word, in the same place and of the same size: one
                // button that changes into the other (the working indicator is the edge of the transcript's: no second spinner here).
                let from = colours_of(self.morph.from_lit, false);
                let button = self.stop_button(colours, from, epoch, ring, cx);
                named(div().flex_none().size(px(SEND)).flex().items_center().justify_center().child(button), || "chat-stop".to_string()).into_any_element()
            } else {
                // Send is the arrow at the size of a button's picture; with nothing written and dictation on it is the microphone, at the same size and in the same place.
                let disc = self.voice_guard("chat-voice-disc", window, cx);
                let id = if mic_here { "chat-voice" } else { "chat-send" };
                let group = "chat-send-group";
                // The disc that is seen is `field::SEND_CIRCLE` across (his A1028: the `+`'s size, which is the whole of the box now), in the middle of the box that is clicked, which is `SEND`; it is the
                // same disc for the arrow and for the microphone that stands in its place. The box is the group and the disc takes the fills of the pointer from it; a button that changed
                // fades, and it is the disc that fades and grows to its size.
                let circle_id = if mic_here { "chat-voice-circle" } else { "chat-send-circle" };
                let circle = div()
                    .id(circle_id)
                    .flex_none()
                    .size(px(field::SEND_CIRCLE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(Form::Round)
                    .bg(colours.fill)
                    .group_hover(group, move |style| style.bg(colours.hover))
                    .group_active(group, move |style| style.bg(colours.press))
                    // The arrow is half of its disc, 12 on the 24, where the microphone keeps the 16 of a button's picture.
                    .child(if recording {
                        crate::controls::stop_mark(colours.text)
                    } else if mic_here {
                        glyph(assets::MIC, crate::controls::ICON, colours.text)
                    } else {
                        glyph(assets::SEND, crate::controls::ICON_SMALL, colours.text)
                    });
                let from = colours_of(self.morph.from_lit, false);
                let circle = if epoch == 0 {
                    circle.into_any_element()
                } else {
                    widgets::eased(widgets::moves(), circle, ("chat-send-fill", epoch as usize), widgets::Dur::FAST, move |circle, time| {
                        circle.bg(mix(from.fill, colours.fill, widgets::settle(time))).size(px(widgets::scaled(field::SEND_CIRCLE, SEND_FROM, time)))
                    })
                };
                // What is named is the place that the disc ends in, `field::SEND_CIRCLE` across, and not the disc: a box that is named is read as it stands in this frame, and the disc is
                // smaller than that while it grows to its size, so nothing that eases is named (the box that is clicked is the fixed one, as it was).
                let circle = named(div().flex_none().size(px(field::SEND_CIRCLE)).flex().items_center().justify_center().child(circle), move || circle_id.to_string());
                let button = div()
                    .id(id)
                    .group(group)
                    .relative()
                    .size(px(SEND))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(Form::Round)
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
                    })
                    .child(circle);
                let button = if mic_here {
                    let handle = self.stop_handle(action_stop, cx);
                    let button = button.role(gpui_kit::Role::Button).aria_label(mic_tip);
                    let menu = !recording && self.voice_menu_agent(cx).is_some();
                    let press = held.clone();
                    let outside = held.clone();
                    let release = held.clone();
                    disc_stop(button, &handle, id, &theme, ring)
                        .tooltip(move |window, cx| {
                            let hint = menu.then(|| tr_f!("Hold to talk. {key}-click starts a call.", key = crate::os_words::alt_key()).into());
                            let rows = vec![(mic_tip.into(), dictation_key_words().map(SharedString::from))];
                            widgets::tip_rows_of(rows, hint, theme)(window, cx)
                        })
                        .child(disc.measure)
                        .when(menu, |button| button.child(mic_long_press(handle)))
                        .on_mouse_down(MouseButton::Left, disc.down)
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &gpui_kit::MouseDownEvent, window, cx| {
                            press.consumed.set(false);
                            press.released.set(None);
                            if !recording && !event.modifiers.alt && !event.first_mouse {
                                this.hold_mic(press.clone(), window, cx);
                            }
                        }))
                        .on_mouse_up(MouseButton::Left, cx.listener(move |this, _, _, cx| this.release_mic(&release, cx)))
                        .on_mouse_up_out(MouseButton::Left, cx.listener(move |this, _, _, cx| this.release_mic(&outside, cx)))
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            if !(disc.accept)(this, event, window, cx) || this.call_is_on() || (matches!(event, ClickEvent::Mouse(_)) && held.consumed.get()) {
                                return;
                            }
                            if recording {
                                this.end_recording(cx);
                            } else if menu && event.modifiers().alt {
                                this.converse_as_chosen(cx);
                            } else {
                                this.composer_mic(window, cx);
                            }
                        }))
                } else {
                    // What the keys do now is what the tip and the button's name say (`send_ways`: `Send`, or `Queue` and `Steer` while a turn is at
                    // work). With no turn at work they are the two rows and the arrow that this button has always had.
                    let facts = self.send_facts(cx);
                    let ways = send_ways::ways(facts);
                    // A screen reader is told what a press does: the button has no word of its own, only the arrow.
                    let button = button.role(gpui_kit::Role::Button).aria_label(ways.plain.word());
                    // One stop for both: it is the same button that changes into the other, and the keyboard stays on it while it does.
                    disc_stop(button, &self.stop_handle(action_stop, cx), id, &theme, ring)
                        // The rows of the tip are made when it is shown, from the facts of this frame, and not at each frame.
                        .tooltip(move |window, cx| {
                            let tip = send_ways::tip(facts);
                            let rows: Vec<widgets::TipRow> = tip.rows.into_iter().map(|(words, key)| (SharedString::from(words), key.map(SharedString::from))).collect();
                            widgets::tip_rows_of(rows, tip.hint.map(SharedString::from), theme)(window, cx)
                        })
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.send(window, cx);
                        }))
                };
                let button = button.when(listening, |button| named(button, || "chat-dictation-stop".to_string()));
                let sent = named(div().flex_none().size(px(SEND)).flex().items_center().justify_center().child(button), move || id.to_string());
                // The two menus share a slot, so a change of state leaves no second focus stop.
                if listening {
                    self.dictation_menu(named(sent, || "chat-more-voice".into()), cx)
                } else if mic_here {
                    self.mic_with_menu(named(sent, || "chat-more-voice".to_string()), theme, cx)
                } else {
                    self.send_with_menu(sent, cx)
                }
            }
        };
        let spell_layer = self.spell_layer(usable, window, cx);
        // The words stand `field::SIDE` from the edge of the card, where the words of every row of the Thread begin, wherever nothing stands before them: the
        // box of the text is `field::TEXT_INSET` in from the edge (the bar's own room in a one row that has no `+`, the box that holds it in the stacked card),
        // and what the kit leaves at the side of its smallest textarea, inside the box, is the rest. In the one row with the `+` it is the `+` that stands
        // `field::SIDE` in and the words follow it. The box is named for the lint of the edges, which reads the words `KIT_SIDE` inside it.
        let input = div()
            .min_w_0()
            .key_context(if self.offering.is_some() { "Composer Offering" } else { "Composer" })
            // The right button in the field is the system's menu (Cut, Copy, Paste), which the kit shows when it comes up and does not stop: this takes both halves, so that
            // the Thread's root (the menu of the pane) never hears them.
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            // The pointer is down in the field while words may still be selected with it: the bar over them waits for it to be let go (`format_press`). The capture phase hears
            // it before the field does, and only where the field is the box under the pointer, so a press on the bar (which stands over the field) is none of these.
            .capture_any_mouse_down(cx.listener(|this, event: &gpui_kit::MouseDownEvent, window, cx| {
                // The left click that only brings the window to the front (`first_mouse`) gives the field the keyboard and stops here: no caret is put where it came down and no selection begins (b1850, B7).
                if event.first_mouse && event.button == MouseButton::Left {
                    this.press_in_the_pane(window, cx);
                    cx.stop_propagation();
                    return;
                }
                if event.button == MouseButton::Left {
                    this.format_press(true, cx);
                }
            }))
            .capture_any_mouse_up(cx.listener(|this, event: &gpui_kit::MouseUpEvent, _, cx| {
                if event.button == MouseButton::Left {
                    this.format_press(false, cx);
                }
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _: &gpui_kit::MouseUpEvent, _, cx| this.format_press(false, cx)))
            // The arrows to the right and to the left, while the list of offers is open, are the passages of an earlier Thread: the right one opens them (and marks one), the left one goes back. They are
            // heard before the field's own and take the key only where they did something (`offer_into`), so that the caret moves as it always did everywhere else.
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::MoveRight, _, cx| {
                if this.offer_into(cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::MoveLeft, _, cx| {
                if this.offer_out(cx) {
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|this, _: &OfferUp, _, cx| this.offer_step(-1, cx)))
            .on_action(cx.listener(|this, _: &OfferDown, _, cx| this.offer_step(1, cx)))
            .on_action(cx.listener(|this, _: &OfferAccept, window, cx| this.offer_accept(None, window, cx)))
            .on_action(cx.listener(|this, _: &OfferClose, _, cx| this.offer_close(cx)))
            .on_action(cx.listener(|this, _: &crate::actions::OpenPromptHistory, window, cx| {
                if !this.open_history_by_key(window, cx) {
                    cx.propagate();
                }
            }))
            // Shift-Tab steps the agent's mode (`key_steps`); a permission that waits has the key first (it brings the keyboard to its card, in the handler of the keys below), and an agent with no
            // mode to step leaves it to the window, which moves the keyboard back.
            .on_action(cx.listener(|this, _: &crate::actions::CycleMode, _, cx| {
                if this.ask.permit || !this.step_mode(cx) {
                    cx.propagate();
                }
            }))
            // Option-P, Option-T and Option-O switch the model, how much it thinks and fast mode where the agent lists them (`key_steps`); elsewhere the key goes on and types what the Option key types, and
            // so it does where the layout types a letter there (`option_types_a_letter`: the `ó` of Option-O on an Irish keyboard).
            .on_action(cx.listener(|this, _: &crate::actions::ThreadNextModel, window, cx| {
                if field_keys::option_letter_pressed(window) || !this.step_model(cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &crate::actions::ThreadNextThinking, window, cx| {
                if field_keys::option_letter_pressed(window) || !this.step_thinking(cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &crate::actions::ThreadSwitchFast, window, cx| {
                if field_keys::option_letter_pressed(window) || !this.switch_fast(cx) {
                    cx.propagate();
                }
            }))
            // Control-S puts the draft of a Thread aside, or brings it back into an empty field (`draft_stash`); where there is nothing to do, or the key is another command's, it goes on.
            .on_action(cx.listener(|this, _: &crate::actions::StashDraft, window, cx| {
                if !this.stash_key(window, cx) {
                    cx.propagate();
                }
            }))
            // Control-G hands the draft to the person's own editor (`view_editor`); where a queued message or a message is being edited in the field the key goes on.
            .on_action(cx.listener(|this, _: &crate::actions::EditDraft, window, cx| {
                if !this.edit_draft_key(window, cx) {
                    cx.propagate();
                }
            }))
            // The keys that bring back what was sent, and the paste of a picture, are asked before the
            // field is: it would move its caret, or take the paste for words, once they got to it.
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                // The lines that wait come before the history of what was sent: Up goes into them where something waits and the key is not the editor's (`queue_walk`).
                if this.queue_enter(window, cx) || this.recall_step(true, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                if this.recall_step(false, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                // When Escape was pressed before, if it did nothing: only two that did nothing, one soon after the other, are a double Escape.
                let before = this.last_escape.take();
                // While showing a window, the emergency gesture takes priority over editing a message.
                let first = this.share_escape.take();
                if this.has_live_share(cx) {
                    let now = widgets::now();
                    if first.is_some_and(|at| now.saturating_duration_since(at).as_millis() <= 700) {
                        super::screen_share::press(crate::screen::attended_ui::Intent::Stop, cx);
                    } else {
                        this.share_escape = Some(now);
                    }
                    cx.stop_propagation();
                    return;
                }
                // A sheet is up over the Thread (a table opened large): Escape puts it away, and does not stop the agent.
                if this.close_layer(window, cx) {
                    cx.stop_propagation();
                    return;
                }
                // The bar over a selection is up: Escape takes it away, and does not stop the agent.
                if this.close_selection_bar(window, cx) {
                    cx.stop_propagation();
                    return;
                }
                // The bar over the selected words of the field is up: Escape takes it away from those words, and does not stop the agent.
                if this.close_format_bar(cx) {
                    cx.stop_propagation();
                    return;
                }
                // A worktree is being made for the first message: Escape is the Cancel under the field.
                if this.isolation_cancel(cx) {
                    cx.stop_propagation();
                    return;
                }
                // A queued message or the goal is being changed: Escape is the Cancel of the banner over the card, and does not stop the agent (`edit_session`).
                if this.cancel_edit(window, cx) {
                    cx.stop_propagation();
                    return;
                }
                if this.recall_leave(cx) {
                    cx.stop_propagation();
                    return;
                }
                // The comment of a citation is being written: Escape puts it away as it was, and does not stop the agent.
                if this.cancel_cite_edit(window, cx) {
                    cx.stop_propagation();
                    return;
                }
                // The card that shows what another agent would receive is up: Escape puts it away, and does not stop the agent.
                if this.cancel_handoff_preview(window, cx) {
                    cx.stop_propagation();
                    return;
                }
                // The card that shows a run of messages that was picked to be copied is up: Escape puts it away, and does not stop the agent.
                if this.cancel_range_copy(window, cx) || this.delegate_escape(cx) || this.cancel_plugin_act(window, cx) {
                    cx.stop_propagation();
                    return;
                }
                // The box that edits his message is open: Escape closes it, and does not stop the agent.
                if this.editing.is_some() {
                    this.close_edit(Some(window), cx);
                    cx.stop_propagation();
                    return;
                }
                // The bar of the find is open: Escape shuts it before the card over the chips, the stop of the agent and the rest, whichever field has the keyboard (its own, the field of the
                // message, the card that asks). Where the keyboard is on a button or a row, the same is said below (`on_key_down`).
                if this.escape_is_the_finds() {
                    this.close_find(window, cx);
                    cx.stop_propagation();
                    return;
                }
                // The card over the row of chips is open: Escape shuts it, and does not stop the agent.
                if this.foot_close(cx) {
                    cx.stop_propagation();
                    return;
                }
                if this.dictation.as_ref().is_some_and(|bar| matches!(bar.stage, crate::dictation::Stage::Listening | crate::dictation::Stage::Processing)) {
                    crate::summon::send(crate::summon::Command::DictateCancel);
                    cx.stop_propagation();
                    return;
                }
                // What the agent predicted that the person writes next stands in the empty field: Escape puts it away.
                if this.put_away_suggestion(window, cx) {
                    cx.stop_propagation();
                    return;
                }
                if this.empty && this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some()) {
                    // The window has something of its own that Escape puts away first (the tabs that are chosen, a list or a strip that was brought): the key goes on to it, and the press
                    // that meant that does not stop the agent. With nothing of the window's up, the stop is the next step, as it was.
                    if super::stops::window_has_the_escape(window) {
                        return;
                    }
                    this.stop(cx);
                    cx.stop_propagation();
                    return;
                }
                // Escape twice on an empty field goes back to a message: in an omp Thread it is the rewind (`doubleEscapeAction`), in the Thread of any other agent it is the edit of the last
                // message that can be edited (`open_edit_by_key`). The first one stays what it was: nothing.
                if this.empty {
                    let now = widgets::now();
                    if omp_sheets::escape_twice(before, now) {
                        let taken = if this.is_omp_thread(cx) { this.open_rewind_by_key(window, cx) } else { this.open_edit_by_key(window, cx) };
                        if taken {
                            cx.stop_propagation();
                        }
                    } else {
                        this.last_escape = Some(now);
                    }
                }
            }))
            .capture_action(cx.listener(|this, _: &Paste, window, cx| {
                if this.paste_picture(window, cx) {
                    cx.stop_propagation();
                } else {
                    // The field pastes words that were cut with pictures in them as it always did; the pictures are written into them where they stood (`paste_cut_pictures`).
                    this.paste_cut_pictures(window, cx);
                }
            }))
            // The key that writes a line, at the end of an item of a list, begins the next item before the field would write a bare line (`list_on_enter`); in a block of code Return is a
            // line that keeps the indentation, and sends nothing (`code_on_enter`).
            .capture_action(cx.listener(|this, action: &Enter, window, cx| {
                if this.code_on_enter(action, window, cx) || this.list_on_enter(action, window, cx) {
                    cx.stop_propagation();
                }
            }))
            // The keys that go by a letter or a word go by what is seen where the draft leaves characters out of its drawing, and stand before the keys of the chips and of whole letters (`view_styled`).
            .draft_keys(cx)
            // The words that Cut takes out of the field leave their pictures among the files; which of them stood where is kept for the paste (`remember_cut`). It is read after the keys above have
            // settled what is selected, for it is that which the field cuts.
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::Cut, _, cx| this.remember_cut(cx)))
            // Backspace at the start of the field takes back a chip of the row over it, before the field would do nothing with it; so do the keys that delete to the start of
            // the line or of the word, which have nothing before the start either (`take_back_chip`).
            .capture_action(cx.listener(|this, _: &Backspace, _, cx| {
                if this.take_back_chip(cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &DeleteToBeginningOfLine, _, cx| {
                if this.take_back_chip(cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &DeleteToPreviousWordStart, _, cx| {
                if this.take_back_chip(cx) {
                    cx.stop_propagation();
                }
            }))
            // Undo takes away the chip that a long paste made, where nothing has been done to the draft since (`take_pasted_chip`); else it puts back the chip that was taken off a moment ago, where
            // no letter has been typed since (`put_back_chip`); else it is the field's own.
            // The rewrite that a plugin made of the draft, which a yes put in, is the last thing that was done to it while no letter was typed since: Undo takes it back, once (`undo_plugin_change`).
            // A rewrite lets go of the steps of the chips that stood before it, so the steps that stand are later than it, and they come first: a quote taken off after a rewrite is put back by the next Undo,
            // and the one after that takes the rewrite back. Where it is none of these it is the field's own, and takes with it the chips that a paragraph was given in steps of their own (`undo_together`).
            .capture_action(cx.listener(|this, _: &Undo, window, cx| {
                if this.take_pasted_chip(cx) || this.put_back_chip(cx) || this.undo_plugin_change(window, cx) {
                    cx.stop_propagation();
                } else {
                    this.step_of_history(window, cx);
                    this.undo_together(window, cx);
                }
            }))
            // Redo, straight after the Undo that took such a chip away, brings it back; else it is the field's own (`put_pasted_chip_back`), and gives back with it the chips that Undo took (`redo_together`)
            // and takes off again the picture whose x an Undo took back (`redo_returned`, `take_off_again`).
            .capture_action(cx.listener(|this, _: &Redo, window, cx| {
                if this.put_pasted_chip_back(cx) || this.take_off_again(cx) {
                    cx.stop_propagation();
                } else {
                    this.step_of_history(window, cx);
                    this.redo_together(window, cx);
                    this.redo_returned(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &crate::actions::PasteAsText, window, cx| this.paste_as_text(window, cx)))
            .on_action(cx.listener(|_, _: &crate::actions::CopySelection, window, cx| {
                window.dispatch_action(Box::new(gpui_kit::component::input::Copy), cx);
            }))
            .on_action(cx.listener(|_, _: &crate::actions::PasteClipboard, window, cx| {
                window.dispatch_action(Box::new(Paste), cx);
            }))
            .on_action(cx.listener(|_, _: &crate::actions::SelectAllText, window, cx| {
                window.dispatch_action(Box::new(gpui_kit::component::input::SelectAll), cx);
            }))
            .on_action(cx.listener(|this, action: &spelling::Respell, window, cx| this.respell(action, window, cx)))
            // A line that a plugin added to the menu of the field: a rewrite of the draft that the person asked for by name.
            .on_action(cx.listener(|this, action: &spelling::RunDraftTransform, _, cx| this.run_draft_transform(action, cx)))
            // Backspace, Delete, Left and Right take a whole letter where it is made of several chars (a family of emoji, a flag): `whole_letters`.
            .whole_letters_of(&self.composer)
            // The smallest size is the one that has nothing above and below the text; the line is `field::LINE`, not the kit's 20 points.
            .child(
                Textarea::new(&self.composer)
                    .when(inline && self.empty, |field| field.opacity(0.))
                    .appearance(false)
                    .bordered(false)
                    .disabled(!usable)
                    .xsmall()
                    .text_size(px(PROSE))
                    .line_height(px(field::LINE))
                    // What was chosen from the list of an `@` is one piece of the words, drawn as a chip (`view_chips`).
                    .token(view_chips::chip_drawer(self.theme, cx.entity().downgrade(), self.field_chips.tips()))
                    // The menu of the right button: the guesses of the spell checker for the word at the cursor over the field's own lines (`spelling`).
                    .context_menu(spelling::menu_of(self.composer.downgrade(), self.draft_act_source())),
            )
            // The quiet `Tab` key at the end of the first line while a prediction of the agent stands in the empty field (`suggest.rs`).
            .relative()
            .when(!recording && !processing, |input| input.children(self.suggestion_tab(cx)))
            .when_some(self.dictation.as_ref().filter(|_| inline), |input, bar| {
                let room = if shape == field::Shape::OneRow {
                    self.row_room().unwrap_or(field::TEXT_FLOOR)
                } else {
                    self.foot_width() - 2.0 * field::TEXT_INSET
                };
                let caption = self.inline_dictation(bar, room);
                if self.empty { input.child(caption.absolute().inset_0()) } else { input.child(caption) }
            })
            // The lines under the words that the system calls wrong, over the field (`view_spell`).
            .children(spell_layer);
        let input = named(input, || "chat-input".to_string());
        // What goes along the bottom control bar of the card, with no rule above it (the field is one card): the `+` attachment button at the left, then the mode where the agent has one,
        // and the model, the ring of the context and the primary button at the right, one row of 24 point controls (`slots`); where the Thread works is its head's. In the one
        // row the text is the bar's own control, between the `+` and the model; in the stacked card it stands over the bar, with nothing above the bar (the text has its own room over it)
        // and `field::BOTTOM` under, as the numbers of `field.rs` say.
        let one_row = shape == field::Shape::OneRow;
        let (inside, stacked_text) = if one_row { (Some(self.row_text(input, usable, cx)), None) } else { (None, Some(input)) };
        let frame = self.footer_frame(cx);
        let bar = self.bar(clip, None, None, None, action.into_any_element(), inside, &frame, cx);
        let bottom = div().w_full().min_w_0().px(px(field::SIDE_CONTROLS)).when(!one_row, |this| this.pb(px(field::BOTTOM))).child(bar);
        // What is going on, and the chips of the plan, the queued follow-ups and the changes, stand on the top edge of the composer card in one line,
        // the strip with the branch and the ring under it, and the prompt that is being answered, with the drawer of to-dos
        // under it, sticks to the top of the list.
        let todos = self.todos_drawer(cx);
        // The windows that the agent looks at, as a small card over the top right of the list while it works with a computer: under what sticks to the top, where something does, so that
        // it covers neither, and at the top of the list where nothing does. The stand puts it, in the frame that has drawn the rows (`stand::Stand`).
        let computer = self.computer_card_row(window, cx);
        // The rows were told to the spans as every frame tells them: what is made of the first row in sight in this pass (the strip at the side) is made for the row that they said.
        self.spans.borrow_mut().first_shown();
        let history_rail = history_rail::draw(self, has_todos, cx);
        let selection = self.selection_menu(window, cx);
        let format = self.format_bar(window, cx);
        // What asks the user something is one card over the field, and nothing else stands there while it is open: not the row of pills on the card's top edge (the
        // working line, and the pills of the plan, the agents that run, what waits in the queue, what is offered to the message, the changes
        // and the server: `foot_chips`), and not what else asks (`over_order`).
        let asking = self.ask_dock(window, cx);
        let status = self.edge(covered, wants_middle, line_up, cx);
        let footer = self.footer_bar(cx);
        // The chips of the line stand in for a card of the conversation (the plan's while the agent works, the changes' once it has ended) and watch
        // whether the card is in sight: the first to say which card it is, is the one that is asked.
        self.spans.borrow_mut().unwatch();
        self.watch_end(cx);
        // A conversation whose program ended has no field: a band stands where it was, with the line that says how it ended and the way on (see
        // `chat_states::ended`). It is as wide as the card was and as high as the card is at rest (the one row where the pane has the room for it), and
        // what is round the card (the line on its edge, the line under it) stays, so that the list above it does not move where its line and its buttons
        // stand in one row.
        let band_height = field::rest_height(self.row.rest);
        let band = self.states.update(cx, |states, cx| states.band(band_height, cx));
        // The working line and the pills of the row are ONE row that stands over the field's top edge, the working line first (`foot_chips`): as wide as the field, its pills
        // `POD_AIR` over the field, with nothing under them and no ground of its own (Cursor's row, not a band docked on the field: his A1146). It is no part of the flow, so nothing
        // moves when a pill comes or goes, and it stands in the same place whatever it holds.
        let over = self.foot(asking.is_some(), working, band.is_none(), status, window, cx);
        // The bar of the find is made after the foot, where the card of the plan tells the find which of its steps say the words (`Find::plan_lights`): the count that it says is the count of this frame.
        // A Thread that is kept as a picture has no strip of the find that was open (`still`).
        let finding = if self.still { None } else { self.find_bar(cx) };
        // The list of what can be named stands 8 points over what is highest over the card, which is the row: all of it is over the card, so the list clears the
        // row and not only the card, and so does what stands over the field in the flow (below).
        let lift = if over.line.is_some() { foot_chips::STRIP } else { 0.0 };
        // The way back to the latest stands S2 over the row: the scroller lifts it one rem (16) and its renderer adds the rest.
        strip_reach.set((lift - 16.0).max(0.0));
        // What is read aloud stands over that strip too, at the right of the list's foot (`read_aloud_bar`).
        let reading = self.read_aloud_bar(lift, cx);
        // Where the field stands: in the middle of the pane, or at the foot, where a list of offers that would reach over the head puts it.
        let middle = self.field_stands(wants_middle, lift) == newroom::Stand::Middle;
        let offers = self.offers_list(lift, window, cx);
        // The composer is one card, as thin as Cursor's: the fill and the edge that every field of the app has (`Theme::form_fill`, `Theme::form_border`), with no tint of the
        // mode. While the pointer is on it and while the keyboard has the field, its edge is one step firmer (`Theme::form_border_lit`, never a ring and never the 3 : 1 of
        // `Theme::focus`: the caret says the rest), and the keyboard's fades in and out. It is an overlay of its own, so that it takes no room: nothing inside the card moves
        // for the edge, the lit edge, nor the outline of a file dragged over it.
        let ringed = field::ring_shown(self.focus.is_focused(window), window.last_input_was_keyboard());
        if ringed != self.ring.0 {
            self.ring = (ringed, self.ring.1 + 1);
        }
        // The box that edits his message has the lit edge (the composer's own, `Theme::form_border_lit`) while the keyboard is in its words
        // (the rows are drawn after this, and read it).
        let in_words = self.editing.as_ref().is_some_and(|edit| gpui_kit::Focusable::focus_handle(&edit.field, cx).is_focused(window));
        if let Some(edit) = self.editing.as_mut() {
            edit.keyed = in_words;
        }
        let epoch = self.ring.1;
        let (rest, lit) = (theme.form_border(), theme.form_border_lit());
        let (from, to) = if ringed { (rest, lit) } else { (lit, rest) };
        // The text over the bar, in the stacked card; the one row has the text in its bar, and no area of its own over it.
        let top_area = stacked_text.map(|input| {
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .pt(px(field::TOP))
                .pb(px(field::GAP))
                .children(files.map(|files| div().px(px(field::SIDE)).child(files)))
                .child(div().w_full().min_w_0().px(px(field::TEXT_INSET)).child(input))
                // The text is one line thin and the card is not: a click on what is round the text (above it, between it and the controls)
                // gives the field the focus, as a click on the card does in Cursor, where the whole card is the field.
                .when(usable, |this| {
                    this.cursor_text().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| window.focus(&this.focus, cx)),
                    )
                })
        });
        // The card has the corner of the field (`design::Form::Composer`: a capsule at its one row; the panels that stand over it keep the corner of
        // a panel): all four of its corners are round, whatever stands over it (the row of pills is no part of it, `foot_chips`). It is the same corner whether the card is one row or
        // stacked and however far it grows.
        // The pointer on the card lights the edge the way the keyboard does: the overlay takes the hover and lets every hitbox under it have it too.
        let outline = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .shaped(Form::Composer)
            .border_1()
            .border_color(to)
            .lit_border_on_hover(lit);
        // Known by name while it is drawn, so that a script can see that the keyboard has the field.
        let outline = if ringed { named(outline, || "chat-ring".to_string()) } else { outline };
        let outline = if epoch == 0 {
            outline.into_any_element()
        } else {
            widgets::eased(widgets::moves(), outline, ("chat-ring", epoch as usize), widgets::Dur::FAST, move |outline, time| {
                outline.border_color(mix(from, to, widgets::settle(time)))
            })
        };
        // What is in the card is one box of its own, as high as its content whatever the card is held at while it goes from one shape to the other;
        // the edge after it is as big as the card. The card's listener (`field_row`) reads both.
        let inside = div().w_full().min_w_0().flex_none().flex().flex_col().children(top_area).child(bottom);
        let field = div()
            .w_full()
            .min_w_0()
            // Never thinner than an empty field is: the one row of 40, and a line of text over a row of the controls where the card is
            // stacked, which has more than a row to hold.
            .min_h(px(field::rest_height(shape)))
            .relative()
            .flex()
            .flex_col()
            .shaped(Form::Composer)
            // The fill is not on the card but under it (`field_filled`), and is the same while the agent works as at rest (his A1159b: Cursor's box has no working look).
            .when(self.local, |this| {
                // A file that is dragged over the field lifts its fill by the design's one wash (6 per cent of the text), as the card of a question that takes files does
                // (`ask_dock`); the edge stays what it is, and nothing moves. It is no outline of the accent's colour any more, and no thicker line.
                this.drag_over::<ExternalPaths>(move |style, _, _, _| ask_card::dropping(style, theme))
            })
            // A Thread on another Computer takes no files, and the drop says why (`drop_paths`).
            .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                this.drop_paths(dropped.paths(), window, cx);
                // The drop comes out of the system's own loop for a drag: the window looks, as it does after a wake, whether it kept drawing.
                crate::frame_watch::after_a_drop(window, dropped.paths().len(), cx);
            }))
            .child(inside)
            .child(outline)
            .on_children_prepainted(self.card_listener());
        // Known by name, so that a script can see that what is in the field stays in it (the lint of the layout reads it).
        let field = named(field, || "chat-field".to_string());
        // A change of shape that what is written made (`settle_shape`) is a move of the card's height and not a jump of it by 36 points.
        let field = self.field_glide(field);
        let field = self.field_filled(field);
        // The field is what had the keyboard, and it is not drawn while the band stands in its place: a window with nothing focused hears no
        // Tab (the root hears it from a focus that is inside), so the keyboard goes to the band, and back to the field when it returns.
        let band_focus = self.states.read(cx).band_focus();
        if band.is_some() && !resumes && self.focus.is_focused(window) {
            window.focus(&band_focus, cx);
        } else if (band.is_none() || resumes) && band_focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        // Where a message resumes the Thread the field stays, under the band: the keyboard stays in it for a person who was typing when the agent ended, and the list above gives
        // way by the band and the room between the two (`resume_by_message`, b2415). Where it does not (the program is not installed, the folder is gone) the band is in its place.
        let field = match band {
            Some(band) if resumes => div().w_full().min_w_0().flex().flex_col().gap(px(super::foot_card::GAP)).child(band).child(field).into_any_element(),
            Some(band) => band,
            None => field,
        };
        // What stands over the field in the flow clears the row of pills that stands on it (`lift`), as the list of offers does: the row lies over the last points of what is
        // under it and would cover their words. Where there is no row nothing is added, and they stand as they stood.
        let clear = move |piece: AnyElement| if lift > 0.0 { div().w_full().min_w_0().pb(px(lift)).child(piece).into_any_element() } else { piece };
        // What asks the person something stands over the field ONE at a time, in the order of `over_order` (his A1146: up to twelve strips stood there, each with a frame of its own): the first that has
        // something to say takes the place, and each of the others is told that the place is taken, as it is told that the Thread asks, and draws nothing; it is asked again in the frame after.
        // A switch of agent that would end programs (`leaving.rs`, b2080), the cards that show what another agent would receive and what a run of messages would copy as Markdown (`handoff_preview.rs`, `range_copy.rs`: the person asked for them), a spent budget (`budget_guard.rs`, b1721: nothing is sent while it stands), an omp that died in the middle of a turn and
        // was opened again (`continue_where.rs`), the offer to compact a quiet Thread that holds a lot (`compact_offer.rs`, b2837), the words of an answer that a question took with it
        // (`ask_dock/lost_answer.rs`, b2079), the one line that says the folder is on another branch (`branch_notice.rs`), and a NEW Thread's plan that is full before the first message
        // (`limit_ahead.rs`, b2853).
        let mut held = over_order::Held::begin(asking.is_some());
        let mut stands: Option<(over_order::Over, AnyElement)> = None;
        for kind in over_order::Over::ORDER {
            let taken = held.is_taken();
            let strip = match kind {
                over_order::Over::Leaving => self.leaving_strip(taken, cx),
                over_order::Over::Preview => self.handoff_preview_strip(taken, cx),
                over_order::Over::Range => self.range_strip(taken, cx),
                over_order::Over::Delegate => self.delegate_strip(taken, cx),
                over_order::Over::PluginAct => self.plugin_act_strip(taken, middle, cx),
                over_order::Over::Budget => self.budget_strip(taken, cx),
                over_order::Over::Unsent => self.unsent_strip(taken, cx),
                over_order::Over::Continuing => self.continue_strip(taken, cx),
                over_order::Over::Compact => self.compact_offer_strip(taken, cx),
                over_order::Over::Lost => self.lost_strip(taken, cx),
                over_order::Over::Notice => self.notice_strip(taken, cx).or_else(|| self.earlier_strip(taken, cx)),
                over_order::Over::Ahead => self.limit_ahead_strip(taken, cx),
                over_order::Over::Later => self.later_strip(taken, cx),
            };
            if let Some(strip) = held.take(strip) {
                stands = Some((kind, clear(strip)));
            }
        }
        // The one line that says a Claude Thread's prompt cache has expired and the next message reads the context again (`cache_hint.rs`) TELLS and asks nothing, and it stays where it stood, a line of
        // words over the field in the flow: under the field it would move the field up when it comes (`cache_hint_window` holds that it takes no room from the field). It gives way to the offer to
        // compact and to the spent budget, which say the same and more. (The one thing of the sort that is not moved off the field: `zone.md`.)
        let cache = self.cache_strip(asking.is_some(), cx).filter(|_| !matches!(stands, Some((over_order::Over::Compact | over_order::Over::Budget, _)))).map(clear);
        // A handoff needs a decision even when the call takes the place of the field.
        let handoff = matches!(stands, Some((over_order::Over::Delegate, _)));
        let stands = stands.map(|(_, strip)| strip);
        // The banner of a queued message or the goal that the field is changing (`edit_session.rs`): what the person started, nearest the card.
        let changing = self.edit_banner(asking.is_some(), cx).map(clear);
        // The question that a reply handed over by a card of the rail asks while the field has words of its own (`card_reply.rs`): what the person may do with it, over the field.
        let handing = self.card_reply_strip(asking.is_some(), cx).map(clear);
        // The line that says when a message that was set for a later moment goes (`later_send.rs`): what the person started and keeps, with `Cancel` and `Edit`.
        let later = self.later_waiting_strip(asking.is_some(), cx).map(clear);
        // Only recovery and corrections need a separate card. Capturing and
        // finalizing speech already have a single home in the composer.
        let hearing = if inline { None } else {
            self.audio_chip(cx).or_else(|| self.dictation_strip()).or_else(|| self.dictation_kept_strip(cx))
                .or_else(|| self.term_offer_strip(cx)).map(clear)
        };
        // The strip of a spoken conversation with this Thread's agent (`call_strip.rs`): whom it is with, the stage it is at, the words, and the few things to do. It stands where the listening strip does.
        // The field of the message that the conversation puts together follows what the conversation holds, before the strip is made (`call_field.rs`).
        self.call_field_follow(window, cx);
        let calling = self.call_card(window, cx);
        // The question that a window or a screen shown to this Thread's agent asks before anything is given, and the line that holds its place while the share starts (`screen_card.rs`): the person's own yes.
        // While a conversation stands too, the share's card is a section of the conversation's own frame under its rows: one panel, and no band drawn twice.
        let screen_over_row = sharing.is_some();
        let (calling, sharing) = match (calling, sharing) {
            (Some(call), Some(share)) => (Some(call.then(share)), None),
            other => other,
        };
        let (calling, sharing) = (calling.map(|card| clear(card.element())), sharing.map(|card| clear(card.element())));
        // What stands over the field takes its room from the list over it and none from the field. Where the field stands in the middle of the pane (an empty Thread) there is no list over it
        // that could give the room, and a card in the flow would move the field by half its height: the cards hang over the field's top edge instead, out of the flow, so that the field
        // stays where it is whether a card stands or not.
        let call_only = voiced && calling.is_some() && asking.is_none() && !blocked;
        let (stands, cache) = if call_only { (stands.filter(|_| handoff), None) } else { (stands, cache) };
        let over_the_field: Vec<AnyElement> = asking.map(clear).into_iter().chain(stands).chain(cache).chain(changing).chain(handing).chain(later).chain(calling).chain(sharing).chain(hearing).collect();
        let (in_flow, hung) = if middle && !call_only { (Vec::new(), over_the_field) } else { (over_the_field, Vec::new()) };
        let hung = (!hung.is_empty()).then(|| div().absolute().left(px(0.0)).w_full().bottom(relative(1.0)).flex().flex_col().children(hung).into_any_element());
        let composer = in_column(
            div()
                .flex()
                .flex_col()
                .children(in_flow)
                // What stands on the card: the strip of the working line and the chips, which hold what the strips held, on its top edge and out of the flow, and the
                // list of offers, which is as wide as the card and ends 8 points over the top of what is highest over it. The glide of the field
                // (`newroom::slide`) takes the place of the field from this box. The card that a chip has open is before the field in the tree, so that its stops of
                // the Tab key stay before the field's, as the row's were; the strip is after it.
                .when(!call_only, |column| column.child(
                    self.card_known(
                        div()
                            .w_full()
                            .min_w_0()
                            .relative()
                            .flex()
                            .flex_col()
                            .children(offers)
                            .children(hung)
                            .child(div().w_full().min_w_0().relative().flex().flex_col().children(over.card).child(field).children(over.line))
                            .when(middle, |this| this.child(self.anchor_mark())),
                    ),
                ))
                // Under the card, with no card of its own, only where it has something to say: the computer of a Thread whose link is not up, and the line of the subscription.
                .when(!call_only, |column| column.children(footer)),
        )
        // How tall the composer is, for the window to put a note over it (`field_room`).
        .on_children_prepainted(self.foot_listener(middle, lift))
        .flex_none()
        // The same two edges as the rows have, before the first message and after it (the strip of the history stands in the margin and takes none of it).
        .pl(px(margin))
        .pr(px(margin))
        .pb(px(S2));

        // What hangs under the field in the middle of the pane: nothing of its own for any agent (the starters are gone, fix394: the empty Thread is the same for every one;
        // the view of the states is held there empty, as it was for an agent that told its commands, so that nothing of the room moves), or the line of the start. A Thread
        // that began anew keeps its room in the box of the list, as it was.
        // While a worktree is made for the first message the line that says so hangs there (`isolation`); so does the note of the first Task, where the pane has the room for it.
        // In a pane that is too low for the making line (it is not drawn there) nothing hangs in its place, not even the empty view of the states: the first message is said already.
        let making = if middle { self.isolation_line(window, cx) } else { None };
        let hanging = plain_fresh && middle && self.offering.is_none() && making.is_none() && !self.isolation_busy(cx);
        let states_in_list = !plain_fresh && !room_under_offers && !spaced && !voiced;
        if !hanging && !states_in_list {
            forget_named("chat-state-");
        }
        let agentless = self.terminal.read(cx).chat().is_some_and(|log| log.agentless);
        // The empty room has the quiet line of tips under its field, where the setting is on and the pane has the room for it (`tips`); the states are held beside it, as they were.
        // Where the agent has no `/init` that the Thread can run and the folder has no rules file, the offer to have one written stands in the place of the tips (`rules_offer`, b4769).
        forget_named("chat-assistant-start");
        let assistant_start = empty_assistant::placement(
            start.room_is_alive && self.addressee(cx).is_some(),
            middle && self.assistant_row_visible(lift, screen_over_row),
        );
        let thread_start = assistant_start == empty_assistant::Placement::Thread;
        let onboarding = hanging && thread_start;
        let rules = if onboarding { self.rules_offer_line(cx) } else { None };
        if rules.is_none() {
            forget_named("chat-rules");
        }
        let tips = if onboarding && rules.is_none() { self.tips_line(window, cx) } else { None };
        if tips.is_none() {
            forget_named("chat-tips");
        }
        let hang = if making.is_some() {
            making
        } else if hanging {
            Some(match rules.or(tips) {
                Some(line) => div().flex().flex_col().child(self.states.clone()).child(line).into_any_element(),
                None => self.states.clone().into_any_element(),
            })
        } else if agentless {
            (starting && !covered && middle).then(|| cards::agentless_view(theme, cx))
        } else {
            (starting && !covered && middle && (line_up || fetching.is_some())).then(|| {
                // A start that fetches something is a card, from the first moment: it names what is asked for and where, says how long it has gone on and (where it is known) how big it is and how far it
                // has come, and has the person's Stop.
                if let Some((mb, _)) = fetching {
                    let bytes = preparing.filter(|secs| *secs >= crate::adapters::COUNT_FROM).and_then(|_| if self.local { crate::adapters::fetched_so_far(&who) } else { None });
                    let idle = preparing.filter(|secs| *secs >= crate::adapters::COUNT_FROM).and_then(|_| if self.local { crate::adapters::idle_for(&who) } else { None });
                    let place = self.machine.clone().filter(|_| !self.local);
                    let fetch = start_card::Fetch { who: who.clone(), place, mb, secs: preparing, bytes, idle };
                    return start_card::start_card(
                        fetch,
                        theme,
                        self.foot_width(),
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.tell(&crate::chat::Input::Cancel, cx);
                        }),
                    );
                }
                let terminal = self.terminal.read(cx);
                starting_view(
                    &who,
                    terminal.chat_command(),
                    self.local,
                    theme,
                    preparing,
                    self.silent_bad.words(),
                    cards::SoFar {
                        already: terminal.start_age(),
                        slow_shell: terminal.slow_shell(),
                        awaiting: terminal.awaiting(),
                        up: terminal.program_is_up(),
                        goes_back: terminal.thread_goes_back_to().is_some(),
                        beat: self.beat_draws_the_wait(cx),
                    },
                    terminal.chat().and_then(|log| log.printing.clone()),
                    // `Stop waiting` is the engine's own way of giving a start up: it ends it with the card of a Thread that did not start.
                    Some(std::rc::Rc::new(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.tell(&crate::chat::Input::StopWaiting, cx);
                    }))),
                    // And the agent's own screen beside it, the way that the line names where the agent is silent (`cards::offers_terminal`).
                    Some(std::rc::Rc::new(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ChatEvent::OpenTerminal)))),
                )
            })
        };
        // The room has its animation, the field of glyphs behind it, while nothing was said in the Thread and no state covers it:
        // in the plain empty room, and from the first frame of a start, while the agent is still on its way (`chat_states::room_is_alive`; a start that is covered
        // by a state, or that is a Thread that began anew, has none until the agent is up, as it never had).
        // His word of 2026-11-17 (A949h): the creature that stood in the lower right corner of this room is out; the room has the field and nothing else.
        let alive = start.room_is_alive && !spaced && !voiced;
        // The field of glyphs behind the room: in an empty Thread, wherever the field stands (a list of offers that puts it at the
        // foot does not take the background away: it would dissolve and begin again each time a slash is typed). A sheet over the pane does: it covers the
        // room, and the field would be painted under it for nothing. A picture of the list or a scene stands behind a conversation too (`backdrops::calm_of`): the Thread
        // that no state covers is `open`.
        let sheet = self.omp_sheet.is_some() || self.picker_sheet.is_some();
        let backdrop = if thread_start {
            glyph_field::paint::room(self, super::backdrops::Room { empty: alive, open: !covered, sheet }, &who, window, cx)
        } else {
            Vec::new()
        };
        let placed = if spaced { Vec::new() } else { self.field_placed(middle, assistant_start, composer, hang, lift, screen_over_row, window, cx) };
        // Shared window controls stay in the header. A docked call always
        // leaves the list in place, including during a permission request.
        let (voice_head, voice_middle) = match self.voice_screen(margin, window, cx) {
            Some((head, middle)) => (Some(head), middle),
            None => (None, None),
        };
        let voice_middle = voice_middle.filter(|_| !docked).or(call_stage);
        let head = voice_head.or_else(|| {
            if spaced || voiced || assistant_start == empty_assistant::Placement::ByField {
                None
            } else {
                self.addressee_head(margin, cx)
            }
        });
        let thread = named(
            div()
                .size_full()
                .min_h_0()
                .flex()
                .flex_col()
                .children(backdrop)
                .when(call_only, |root| root.track_focus(&self.focus))
                // words-allow: A key context of the keymap (a permission waits for Tab), never read as words; the bindings name it
                .key_context(selection::key_context(if self.ask.permit { "Chat Permit" } else { "Chat" }, self.bar_is_up()))
                // A press anywhere on the Thread that nothing inside took gives the keyboard to the field and tells the window which pane it is (`press_focus`).
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| this.press_in_the_pane(window, cx)))
                // The right button on what nothing inside took is the menu of the pane, as on a Terminal's screen and on a PC too (a Thread is a document: Windows Terminal's copy or paste
                // on the right button is the screen's). The press is noted only when it came up to here (a message, a block of code, a picture, a link and a row take theirs and stop it;
                // so does the field, which keeps the system's), and every press forgets the one before, so that one that was never let go cannot turn a later release into this.
                .capture_any_mouse_down(cx.listener(|this, _: &gpui_kit::MouseDownEvent, _, _| this.pane_press = None))
                .on_mouse_down(MouseButton::Right, cx.listener(|this, event: &gpui_kit::MouseDownEvent, _, _| this.pane_press = Some(event.position)))
                .on_mouse_up(MouseButton::Right, cx.listener(|this, event: &gpui_kit::MouseUpEvent, _, cx| this.pane_menu_up(event.position, cx)))
                // Quote's key, which is bound in the context of a bar that is up and nowhere else (`app.rs`): the bar's button, from the keyboard.
                .on_action(cx.listener(|this, _: &selection::QuoteSelection, window, cx| this.quote_by_key(window, cx)))
                // The keys between the person's messages, bound in this context only: the field's own `⌘↑` and `⌘↓` are in a deeper one and win when it has the keyboard.
                .on_action(cx.listener(|this, _: &crate::actions::ThreadPreviousPrompt, window, cx| this.walk_by_key(Toward::Previous, window, cx)))
                .on_action(cx.listener(|this, _: &crate::actions::ThreadNextPrompt, window, cx| this.walk_by_key(Toward::Next, window, cx)))
                // Option-Shift-Tab goes back whatever the agent lists (`key_steps::field_back`): Shift-Tab is the mode's key where there is a mode to step. It is the Thread's, not the
                // field's: from a chip over the field or a stop of the messages it goes on to the stop before that one (`chat_chips_keys_gui.sh`), as it went from the field to the first.
                .on_action(cx.listener(|this, _: &crate::actions::ChatFieldBack, window, cx| this.field_back(window, cx)))
                // The keys that page it, bound in this context only, as those are: the field's own page, start and end keys are in a deeper one and win when it has the keyboard.
                .on_action(cx.listener(|this, _: &crate::actions::ThreadPageUp, window, cx| this.page_by_key(super::page_keys::PageKey::Up, window, cx)))
                .on_action(cx.listener(|this, _: &crate::actions::ThreadPageDown, window, cx| this.page_by_key(super::page_keys::PageKey::Down, window, cx)))
                .on_action(cx.listener(|this, _: &crate::actions::ThreadStart, window, cx| this.page_by_key(super::page_keys::PageKey::Start, window, cx)))
                .on_action(cx.listener(|this, _: &crate::actions::ThreadEnd, window, cx| this.page_by_key(super::page_keys::PageKey::End, window, cx)))
                // Copy, while a bar is up, is the words that it holds. A field with the keyboard takes the key and does nothing with it when
                // it has no selection of its own, so the window's copy would never be asked: it is asked here, before the field is.
                .capture_action(cx.listener(|this, _: &gpui_kit::component::input::Copy, window, cx| {
                    let taken = this.copy_by_key(window, cx);
                    // Control and C is the copy on Windows, and the stop of the agent where there is nothing to copy (on a Mac it is the stop alone, below).
                    #[cfg(windows)]
                    let taken = taken || this.stop_by_copy_key(window, cx);
                    if taken {
                        cx.stop_propagation();
                    }
                }))
                // Select-all, by the keyboard that is on the words of an answer, brings the bar that a drag brings over a selection; the block that has the keyboard selects as it did
                // (`select_by_key`). It is asked here, over the whole Thread, and not in the composer's own chain: the words of an answer are not under the composer.
                .capture_action(cx.listener(|this, _: &gpui_kit::component::input::SelectAll, window, cx| this.select_by_key(window, cx)))
                // Command-F, Command-G and Shift-Command-G are the window's find of a terminal; with the keyboard in the chat they are the
                // chat's own (asked before the window is: the one that stops it takes it).
                .capture_action(cx.listener(|this, _: &OpenFind, window, cx| {
                    this.find_by_key(window, cx);
                    cx.stop_propagation();
                }))
                .capture_action(cx.listener(|this, _: &FindNext, _, cx| {
                    if this.find.is_open() {
                        this.find_step(true, cx);
                        cx.stop_propagation();
                    }
                }))
                .capture_action(cx.listener(|this, _: &FindPrevious, _, cx| {
                    if this.find.is_open() {
                        this.find_step(false, cx);
                        cx.stop_propagation();
                    }
                }))
                .capture_action(cx.listener(|this, _: &crate::actions::ContextMenu, window, cx| {
                    // A list of offers that is open on a skill has the menu key first: it puts the keyboard on «Insert text» of the chosen row (`skill_text`).
                    if this.offer_aside_menu_key(window, cx) || this.open_focused_msg_context_menu(window, cx) {
                        cx.stop_propagation();
                    }
                }))
                // The arrows to the right and to the left, where the field would not move: the keyboard goes onto «Insert text» of the chosen skill of the list of offers and back (`skill_text`).
                .capture_action(cx.listener(|this, _: &gpui_kit::component::input::MoveRight, window, cx| {
                    if this.offer_aside_right(window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .capture_action(cx.listener(|this, _: &gpui_kit::component::input::MoveLeft, _, cx| {
                    if this.offer_aside_left(cx) {
                        cx.stop_propagation();
                    }
                }))
                // Ctrl-C stops the agent, as it does on the screen of the program; the field has no use for it.
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    let keys = &event.keystroke;
                    let mods = &keys.modifiers;
                    if mods.alt && !mods.shift && crate::keymap::windows::secondary(mods)
                        && !crate::keymap::windows::other_than_secondary(mods) && !event.prefer_character_input
                        && !(crate::keymap::windows::windows_keys() && keys.key_char.is_some())
                        && matches!(keys.key.as_str(), "j" | "y") && !this.a_sheet_covers_the_cards()
                    {
                        let (call, share) = this.header_media(cx);
                        if keys.key == "j" && call.is_some() {
                            cx.stop_propagation();
                            if !event.is_held { this.header_call(window, cx); }
                            return;
                        }
                        if keys.key == "y" && share.is_some() {
                            cx.stop_propagation();
                            if !event.is_held && let (Some((_, right)), Some(top)) = (this.rest.marks.pane_span(), this.rest.marks.pane_top()) {
                                this.header_share(gpui_kit::point(gpui_kit::px(right), gpui_kit::px(top)), window, cx);
                            }
                            return;
                        }
                    }
                    let plain = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt && !keys.modifiers.shift;
                    // A letter while the keyboard is on the words of a message goes to the field, and the keyboard goes with it.
                    if this.letter_on_words(keys, window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // A key that formats the words of the field (italic, underline, a list) while the keyboard is in it.
                    if this.format_by_key(keys, window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // Alt and F10 put the keyboard on the bar over the selected words of the field, and the arrows walk along its buttons.
                    if this.format_walk(event, window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // A sheet is up over the Thread: Escape puts it away wherever the keyboard is in the chat, and stops there.
                    if keys.key == "escape" && plain && this.close_layer(window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // The bar over a selection is up: Escape takes it away wherever the keyboard is in the chat (a press that selected has put it in
                    // the words that were pressed), and stops there: it is not the stop of the agent.
                    if keys.key == "escape" && plain && this.close_selection_bar(window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // The comment of a citation is being written: Escape puts it away as it was wherever the keyboard is in the chat, and stops there.
                    if keys.key == "escape" && plain && this.cancel_cite_edit(window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // The card that shows what another agent would receive is up: Escape puts it away wherever the keyboard is in the chat, and stops there.
                    if keys.key == "escape" && plain && this.cancel_handoff_preview(window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // Escape closes the range preview before deferring a handoff, in the same order as the cards.
                    if keys.key == "escape" && plain && (this.cancel_range_copy(window, cx) || this.delegate_escape(cx) || this.cancel_plugin_act(window, cx)) {
                        cx.stop_propagation();
                        return;
                    }
                    // The box that edits his message is open: Escape closes it wherever the keyboard is in the chat, and stops there.
                    if keys.key == "escape" && plain && this.editing.is_some() {
                        this.close_edit(Some(window), cx);
                        cx.stop_propagation();
                        return;
                    }
                    // The bar of the find is open: Escape shuts it wherever the keyboard is on the Thread (a button, a row, the card that asks), and stops there. It is not the stop of the agent, nor
                    // the way out of a question that waits: the bar is the thing to leave first (the field's own Escape is above, and `ask_key` says the same where the card has the keyboard).
                    if keys.key == "escape" && plain && this.escape_is_the_finds() {
                        this.close_find(window, cx);
                        cx.stop_propagation();
                        return;
                    }
                    // The keyboard is in the card of the windows that the agent looks at (a frame or its close button): Escape closes the card and gives the keyboard back to the field,
                    // and it is not the stop of the agent.
                    if keys.key == "escape" && plain && this.computer_card_has_the_keyboard(window, cx) {
                        this.close_computer_card(window, cx);
                        cx.stop_propagation();
                        return;
                    }
                    // The keyboard is on a button or a row of the conversation (a stop of the Tab key): Escape is one step back, to the field,
                    // and it is not the stop of the agent yet.
                    if keys.key == "escape" && plain && this.step_back_to_field(window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // The panel of the strip at the side is up (the pointer is on it): Escape shuts it, and stops there, as it is not the stop.
                    if keys.key == "escape" && plain && this.rail.update(cx, |rail, cx| rail.shut(cx)) {
                        cx.stop_propagation();
                        return;
                    }
                    // Words of a dictation that were kept over the field: Escape lets them go, and stops there: it is not the stop of the agent.
                    if keys.key == "escape" && plain && !this.composing.get() && this.attach.audio.is_some() {
                        this.remove_audio(cx);
                        cx.stop_propagation();
                        return;
                    }
                    if keys.key == "escape" && plain && this.dismiss_kept_by_key(cx) {
                        cx.stop_propagation();
                        return;
                    }
                    // Escape, with nothing written, lets go of the question that waits; it is the card's own key when the card has the
                    // keyboard, and this is the field's (see `ask_dock`).
                    if keys.key == "escape" && plain && this.empty && this.terminal.read(cx).chat().is_some_and(|log| log.asked().is_some()) {
                        this.ask_act(ask_card::Act::Skip, window, cx);
                        cx.stop_propagation();
                        return;
                    }
                    // A permission waits and the keyboard is not in its card: Tab brings it there (`app.rs` leaves Tab to the chat while one
                    // waits), at the primary button, or at the first for Shift-Tab. The card's own keys go on from there.
                    if keys.key == "tab"
                        && !keys.modifiers.control
                        && !keys.modifiers.platform
                        && !keys.modifiers.alt
                        && this.ask.permit
                        && !this.ask.focus.contains_focused(window, cx)
                        && this.ask_take_keyboard(keys.modifiers.shift, window, cx)
                    {
                        cx.stop_propagation();
                        return;
                    }
                    // Escape stops it too, when there is nothing written that it would be taken for.
                    let escape = keys.key == "escape"
                        && plain
                        && this.empty
                        && this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some());
                    let interrupt = field_keys::interrupts(keys);
                    if escape || interrupt {
                        this.stop(cx);
                        cx.stop_propagation();
                    }
                    // Option-Command-L opens the plan over the field, or shuts it (Option-Command-P is the tab's pin); Control-Alt-L on a PC.
                    if opens_the_plan(crate::keymap::windows::windows_keys(), keys) {
                        this.toggle_strip(cx);
                        cx.stop_propagation();
                    }
                    // Command-/ (Control-/ on a PC) opens the first menu of the model from the field, as Cursor's key does, and the tip of the model's chip says so.
                    if opens_the_models(crate::keymap::windows::windows_keys(), keys) {
                        this.ask_model_menu_by_key(cx);
                        cx.stop_propagation();
                    }
                    // Shift-Command-/ (Control-Shift-/ on a PC) goes on to the next level of how much the agent thinks, as Cursor's key cycles its parameter; Command-. (Control-.) opens the menu of the access.
                    if field_keys::cycles_the_effort(crate::keymap::windows::windows_keys(), keys) {
                        this.cycle_effort_by_key(cx);
                        cx.stop_propagation();
                    }
                    if field_keys::opens_the_access(crate::keymap::windows::windows_keys(), keys) {
                        this.open_access_by_key(cx);
                        cx.stop_propagation();
                    }
                    // F3 is the next match of the find and Shift-F3 the one before it, as Command-G and Shift-Command-G are (`FindNext`, `FindPrevious`), whoever of the Thread has the keyboard; with the bar
                    // shut they open the bar, as those keys do.
                    if let Some(forward) = steps_the_find(keys) {
                        this.find_step_by_key(forward, window, cx);
                        cx.stop_propagation();
                    }
                    // Shift-Command-I (Control-Alt-M on a PC) edits the message of the person that stands at the top of the list, as Cursor's key does (b3594).
                    if field_keys::edits_the_nearest(crate::keymap::windows::windows_keys(), keys) {
                        this.edit_nearest(window, cx);
                        cx.stop_propagation();
                    }
                    // Control-1..9 (or Option-1..9) picks a row of the question that waits without leaving the field.
                    if let Some(at) = field_keys::picks_row(crate::keymap::windows::windows_keys(), keys)
                        && this.ask_reaches(at, cx)
                    {
                        this.ask.draft.keys = true;
                        this.ask_act(ask_card::Act::Row(at), window, cx);
                        cx.stop_propagation();
                    }
                    // Option-H hides the card of the question that waits, and shows it again (`ask_card::HIDE`); with no question it is the key of a letter.
                    if keys.key == "h" && keys.modifiers.alt && !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.shift && this.ask_toggle_shut(window, cx) {
                        cx.stop_propagation();
                    }
                }))
                // A Thread is typed in before a file is brought to it, and a key leaves the window in keyboard mode, where no element is hovered and a file let go is taken by none
                // (`file_drag`). The pane of a terminal has this listener; the Thread's own window needs it too, for the field and the card of a question alike.
                .on_drag_move::<ExternalPaths>(crate::view::file_drag::wake_the_pointer)
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .flex()
                        .flex_col()
                        // Whom the Thread is with, where it is an assistant's (`addressee.rs`): a line at its head, over the bar of the find and the list.
                        .children(head)
                        // The bar of the find is drawn whether the list is or not: while the session is asked for the list is not, and a bar that went with it took the keyboard that was in
                        // its field (the element that has the keyboard is gone from the frame), so what was typed there when the agent woke went nowhere.
                        .children(finding)
                        // The pinned chip has a line above the list (see `pins_chip`), so that it covers none of it.
                        .when(!hides && !spaced && voice_middle.is_none(), |this| {
                            this.child(
                                // The whole of it, the rows with the rail and the sticky stand, is faded as ONE thing while a loaded Thread comes in (`list_in`; never a row at a time).
                                named(div().flex_1().min_h_0().relative().when(list_in < 1.0, |this| this.opacity(list_in)), || "chat-transcript".to_string())
                                    // A press anywhere in the Thread lets go of the lines that were selected in a block of code; the press in a line of a block begins its own after it (`code_pick`).
                                    .capture_any_mouse_down(cx.listener(|this, event: &gpui_kit::MouseDownEvent, _, cx| {
                                        // Which message a drag over its words began in: a line of a plugin is offered for words of ONE message only (`look_at_selection`).
                                        if event.button == gpui_kit::MouseButton::Left {
                                            this.spans.borrow_mut().note_down(event.position);
                                        }
                                        this.let_go_of_code_pick(cx)
                                    }))
                                    // Where the pointer was last let go here is where a selection that the keyboard makes puts its bar (`select_by_key`), noted before anything inside can take the release.
                                    .capture_any_mouse_up(cx.listener(|this, event: &gpui_kit::MouseUpEvent, _, _| {
                                        if event.button == gpui_kit::MouseButton::Left {
                                            this.spans.borrow_mut().note_up(event.position);
                                        }
                                    }))
                                    // A selection, in what the agent said or in his words, is finished where the pointer is let go.
                                    .on_mouse_up(gpui_kit::MouseButton::Left, cx.listener(|this, event: &gpui_kit::MouseUpEvent, window, cx| this.look_at_selection(event.position, window, cx)))
                                    .child(cursor::top_of_list(&self.spans))
                                    // How tall the box of the list is in this very pass, before any row is laid out: what the room of a page is worked out from (`send_top`).
                                    .child(super::scroller::page::view_mark(&self.rest.top.shared))
                                    .child(rest::card_mark(&marks, &view))
                                    .child(rows)
                                    .child(cursor::end_of_list(&self.spans, &view))
                                    .child(super::scroller::page::settle_mark(&self.rest.top.shared, {
                                        let view = view.clone();
                                        move |cx| {
                                            let view = view.clone();
                                            cx.defer(move |cx| {
                                                view.update(cx, |_, cx| cx.notify()).ok();
                                            });
                                        }
                                    }))
                                    .child(history_rail)
                                    // The message that is being answered sticks to the top, with the drawer of to-dos docked under it. What
                                    // they stand on is the pane's own ground from the top of the list to their foot, with the eight points of
                                    // air over them and the four between them in it: the list scrolls under all of that, and a half line of
                                    // the answer must not show in the air over the card (T2-8). Where the pane is see-through (the glass lets the
                                    // desktop through, and a card that is only a part of itself, as in every plain look, lets the window under it
                                    // through) a solid ground would show as a square round the card: there the stand has no fill and the rows are
                                    // cut at its foot instead (`cursor::shown_rows`), which hides the same rows and leaves the pane as it is. A card that is
                                    // pinned has the rows pass under it, and they come out from under its foot at an edge, never through a fade. Where the
                                    // card stands is decided by the rows of THIS frame, after they are laid out (`stand::Stand`).
                                    .child(stand::Stand { view: cx.entity(), seen: self.spans.clone(), foot: foot.clone(), theme, margin, sticks: self.sticky_prompt, todos, computer }),
                            )
                        })
                        .children(voice_middle)
                        .when(nothing && !covered && !voiced && !spaced, |this| this.child(greeting(&who, &cwd, hints, theme)))
                        .when(states_in_list, |this| this.child(self.states.clone()))
                        .when(middle, |this| this.child(self.top_mark())),
                )
                .child(rest::pane_mark(&marks, &view))
                .children(placed)
                .children(selection)
                .children(reading)
                .children(format)
                .children(self.msg_menu_layer(window, cx))
                .children(self.small_menu_layer(window, cx))
                // The sheets over the Thread, and the two cards at its side that are none: a sheet that is added here is added to `a_sheet_covers_the_cards` as well, or the cards of the foot stand over it.
                .children(self.omp_sheet.as_ref().map(|open| open.sheet.clone()))
                .children(self.picker_sheet.as_ref().map(|open| open.sheet.clone()))
                .children(self.side_card((margin, margin), cx))
                .children(self.btw_card())
                .children(self.table_layer(cx))
                .children(self.context_report_layer(window, cx))
                .children(self.subagent_view_layer(cx))
                .children(self.link_ask_layer(cx))
                .children(self.attach_list_layer(window, cx))
                // The card of a picture that a chip names, over the Thread while the pointer rests on the chip or the keyboard is on it (`peek`).
                .children(self.peek_layer(window, cx)),
            || "chat".to_string(),
        );
        self.with_bot_inspector(thread, space, cx)
    }
}

#[cfg(test)]
mod plan_key_tests {
    use super::{dictation_key_words, opens_the_models, opens_the_plan, steps_the_find};

    #[test]
    fn the_models_open_with_the_secondary_key_and_the_slash_and_with_no_other_modifier() {
        let opens = |pc: bool, text: &str| opens_the_models(pc, &crate::testkit::keys::parse(text).expect("a key"));
        // A Mac: Command and the slash, and nothing else held with them.
        assert!(opens(false, "cmd-/"), "Command-/ opens them on a Mac");
        for key in ["/", "ctrl-/", "cmd-shift-/", "alt-cmd-/", "ctrl-cmd-/", "cmd-."] {
            assert!(!opens(false, key), "{key} does not open them on a Mac");
        }
        // A PC: Control, which is its secondary key; the Windows key is the system's own.
        assert!(opens(true, "ctrl-/"), "Control-/ opens them on a PC");
        for key in ["/", "cmd-/", "ctrl-shift-/", "ctrl-alt-/", "ctrl-cmd-/", "ctrl-."] {
            assert!(!opens(true, key), "{key} does not open them on a PC");
        }
    }

    #[test]
    fn f3_is_the_next_match_of_the_find_and_shift_f3_the_one_before_and_no_other_chord_with_it_is() {
        let steps = |text: &str| steps_the_find(&crate::testkit::keys::parse(text).expect("a key"));
        assert_eq!(steps("f3"), Some(true), "F3 is the next match");
        assert_eq!(steps("shift-f3"), Some(false), "Shift-F3 is the one before it");
        for other in ["cmd-f3", "ctrl-f3", "alt-f3", "ctrl-cmd-f3", "cmd-shift-f3", "alt-shift-f3", "shift-f4", "f4", "g", "cmd-g"] {
            assert_eq!(steps(other), None, "{other} is no step of the find");
        }
    }

    #[test]
    fn the_tip_of_dictation_says_the_key_the_settings_give_it_in_the_words_of_the_window() {
        // The settings of a test are the defaults: dictation is on, and its key is Control-Option-V (`⌃⌥V`; a PC says `Ctrl+Alt+V`).
        let said = dictation_key_words().expect("dictation is on in the defaults and has a key");
        assert_eq!(said, if crate::keymap::windows::windows_keys() { "Ctrl+Alt+V" } else { "\u{2303}\u{2325}V" });
        // Said again at once, it is what was read (the file is not read at every draw): the same words.
        assert_eq!(dictation_key_words(), Some(said));
    }

    #[test]
    fn the_plan_opens_with_option_and_command_on_a_mac_and_with_control_and_alt_on_a_pc_and_with_no_other_modifier() {
        let opens = |pc: bool, text: &str| opens_the_plan(pc, &crate::testkit::keys::parse(text).expect("a key"));
        // A Mac: Option and Command, as it was, and nothing else held with them.
        assert!(opens(false, "alt-cmd-l"), "Option-Command-L opens it on a Mac");
        for key in ["cmd-l", "alt-l", "alt-cmd-shift-l", "ctrl-alt-cmd-l", "ctrl-alt-l", "alt-cmd-k"] {
            assert!(!opens(false, key), "{key} does not open it on a Mac");
        }
        // A PC: Control, which is its secondary key, and Alt; the Windows key is the other system's secondary key, and the system's own.
        assert!(opens(true, "ctrl-alt-l"), "Control-Alt-L opens it on a PC");
        for key in ["alt-cmd-l", "ctrl-l", "alt-l", "ctrl-alt-shift-l", "ctrl-alt-cmd-l", "ctrl-alt-k"] {
            assert!(!opens(true, key), "{key} does not open it on a PC");
        }
        // Control and Alt is also the AltGr key of a keyboard that has one: where it types a letter with the L (a Polish one does) the press is that letter.
        assert!(!opens(true, "ctrl-alt-l->\u{142}"), "AltGr and L types a letter on a Polish keyboard, and is not the chord");
        assert!(opens(false, "alt-cmd-l->\u{ac}"), "a Mac reads the press as it always did, whatever it types");
    }
}
