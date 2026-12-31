//! Only the selected Thread's app-server runs Thread work. Client-side
//! requests belong to a separately granted window and return fixed statuses.
mod recovery;

use super::*;
use crate::codex_bridge::subscription::{Invitation, assignment::{Request, Status}};
use crate::screen::attended::SpokenResult;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc};

fn window_result(result: Option<SpokenResult>) -> Status {
    use SpokenResult::*;
    match result {
        Some(Pressed(n) | Verified(n)) => Status::Window(Some(n)),
        Some(NeedsTitle(n)) => Status::WindowTitle(n),
        Some(Covered(n)) => Status::WindowCovered(n),
        _ => Status::Window(None),
    }
}

#[derive(Default)]
struct Tasks {
    window: Option<mpsc::Receiver<Request>>,
    view: Option<ViewCall>,
    running: Option<Arc<AtomicBool>>,
}

impl Drop for Tasks {
    fn drop(&mut self) { self.interrupt(); }
}

impl Tasks {
    fn clear(&mut self) {
        self.interrupt();
        self.window = None;
        self.view = None;
    }

    fn interrupt(&mut self) {
        if let Some(flag) = self.running.take() { flag.store(true, Ordering::Release); }
        if let Some(inbox) = &self.window {
            for request in inbox.try_iter() { request.cancelled.store(true, Ordering::Release); }
        }
    }

    fn step(&mut self, seat: &Seat, thread: &str, window: Option<&WindowCall>, config: &crate::config::VoiceConfig, cx: &mut Context<Shell>) {
        let (space, pane) = (&seat.workspace, seat.pane);
        let Some(request) = self.window.as_ref().and_then(|inbox| inbox.try_recv().ok()) else { return };
        self.running = Some(request.cancelled.clone());
        if !request.current(Instant::now()) { return }
        let Some((chat, false)) = space.read(cx).voice_chat_to_say(pane, cx) else { return };
        if crate::screen::attended::thread_name(chat.entity_id().as_u64()) != thread { return }
        {
            let view = self.view.clone().filter(|_| window.is_none() && SpokenResult::is_inspection(&request.words));
            let work = window.and_then(|control| control.mark.clone().zip(control.grant));
            if view.is_none() && work.is_none() {
                let _ = request.answer.try_send(Status::Window(None));
                return;
            };
            if chat.read(cx).agent_at_work(cx) != Some(false) || self.window.is_none() {
                let _ = request.answer.try_send(Status::Window(None));
                return;
            }
            let owner = thread.to_owned();
            let port = config.window_port;
            let model = config.window_model.clone();
            let call_number = seat.number;
            cx.background_executor().spawn(async move {
                // The worker can start after Pause or after a new voice grant
                // on the same station. The station mark alone cannot tell.
                let current = || match (&view, &work) {
                    (Some(view), None) => view.current(&owner, call_number),
                    (None, Some((_, grant))) => WindowCall::granted(&owner, call_number, *grant),
                    _ => false,
                };
                let result = if !request.current(Instant::now()) || !current() { None }
                else if let Some(view) = &view {
                    view.inspect(&owner, call_number, &request)
                } else if let Some((mark, _)) = &work {
                    let mut advise = |used: &[Option<String>], choices: &[String]| {
                        if request.cancelled.load(Ordering::Acquire) || !current() { return None }
                        let suggestion = crate::voice::turns::suggest_step(port, &model, &request.words, used, choices);
                        if !current() {
                            request.cancelled.store(true, Ordering::Release);
                            return None;
                        }
                        suggestion
                    };
                    let planner: Option<&mut crate::screen::attended::Adviser<'_>> =
                        if port > 0 && !model.trim().is_empty() { Some(&mut advise) } else { None };
                    station::window_handoff_while(&owner, mark, &request.words, request.cancelled.clone(), planner, &current)
                } else { None };
                if !current() {
                    request.cancelled.store(true, Ordering::Release);
                }
                if !request.cancelled.load(Ordering::Acquire) {
                    if crate::codex_bridge::subscription::assignment::tracing() {
                        match &result {
                            Some(SpokenResult::Covered(n)) => println!("Window occluded after {n}"),
                            Some(SpokenResult::NeedsTitle(n)) => println!("Window needs title after {n}"),
                            Some(SpokenResult::Pressed(n) | SpokenResult::Verified(n)) => println!("Window verified {n}"),
                            Some(_) => println!("Window local result"),
                            None => println!("Window unconfirmed"),
                        }
                    }
                    let _ = request.answer.try_send(window_result(result));
                }
            }).detach();
        }
    }
}

use crate::codex_bridge::ConfirmedThread;
use crate::codex_bridge::subscription::{Preview, Stage, WindowPress};
use crate::voice::turns::{Agent, Binding, VoiceEngine};

use crate::screen::attended_ui as share;
use crate::screen::attended_host::station;

// A window explicitly shared with this call can answer state questions
// before the person elects to allow input. Never install a press handler.
#[derive(Clone)]
struct ViewCall {
    stamp: (u64, u64),
    mark: String,
}

impl ViewCall {
    fn stamp(ui: &share::Ui, thread: &str, call: u64) -> Option<(u64, u64)> {
        ui.call_window(thread, call)?;
        let live = ui.live()?;
        (ui.strip_up() && !ui.fronting() && live.reach == share::Reach::Look && live.paused.is_none()
            && live.asking.is_none() && live.turned.is_none() && (!live.handed || live.listening))
            .then(|| ui.control_stamp())
    }

    fn current(&self, thread: &str, call: u64) -> bool {
        share::with(|ui| Self::stamp(ui, thread, call)) == Some(self.stamp)
            && station::tool_wait_of(Agent::Codex.key(), thread).1.as_ref() == Some(&self.mark)
    }

    fn inspect(&self, thread: &str, call: u64, request: &Request) -> Option<SpokenResult> {
        let live = crate::screen::attended::live()?;
        let station = station::the_app()?;
        if !self.current(thread, call) || !SpokenResult::is_inspection(&request.words) { return None }
        live.controller().follow_spoken_controls(thread, &self.mark, &request.words, request.cancelled.clone(), |_| {
            // Explicit scope requests a fresh preview instead of the primed first frame.
            station.relay(thread, &serde_json::json!({"op":"preview","scope":"window"}))
        })
    }
}

struct WindowCall {
    thread: String,
    call: u64,
    generation: u64,
    release_on_drop: bool,
    grant: Option<(u64, u64)>,
    mark: Option<String>,
    until: Instant,
}

impl WindowCall {
    fn granted(thread: &str, call: u64, grant: (u64, u64)) -> bool {
        share::with(|ui| ui.voice_grant(thread, call) == Some(grant))
    }

    fn current(&self) -> bool {
        share::with(|ui| ui.call_window(&self.thread, self.call) == Some(self.generation)
            && self.grant.is_none_or(|key| ui.voice_grant(&self.thread, self.call) == Some(key)))
            && self.mark.as_ref().is_none_or(|m| station::tool_wait_of(Agent::Codex.key(), &self.thread).1.as_ref() == Some(m))
    }
}

impl Drop for WindowCall {
    fn drop(&mut self) {
        if self.release_on_drop && let Some(request) = share::with(|ui| ui.release_window(&self.thread, self.call, self.generation)) {
            share::send(request);
        }
    }
}

enum OwnerCheck {
    Waiting { request: String, until: Instant },
    Retry(Instant),
}

pub(super) struct Direct {
    recovery: recovery::Recovery,
    preset: crate::codex_bridge::subscription::Choice,
    tasks: Tasks,
    thread: Option<String>,
    thread_tasks: bool,
    local_intro: Option<Intro>,
    pub(super) scoped: bool,
    /// Consent follows this share generation through a mute, never a new picker choice.
    window_call: Option<u64>,
    offer: Option<share::Command>,
    control: Option<WindowCall>,
    owner: Binding,
    stage: Stage,
    channel: Option<Preview>,
    context: Option<ConfirmedThread>,
    checking: Option<OwnerCheck>,
    invitation: Option<Invitation>,
}

impl Direct {
    pub(super) fn eligible(target: &call::Target) -> bool {
        VoiceEngine::select(&target.binding, target.facts.link_up, !crate::flavour::scripted(), || true) == VoiceEngine::Realtime
    }

    pub(super) fn new(owner: Binding) -> Self {
        Self { preset: Default::default(), recovery: recovery::Recovery::default(), tasks: Tasks::default(), thread: None, thread_tasks: false, local_intro: None, scoped: false, window_call: None, offer: None, control: None, owner, stage: Stage::Offer, channel: None, context: None, checking: None, invitation: None }
    }

    pub(super) fn restore_local(self, seat: &mut Seat) {
        if let Some(intro) = self.local_intro {
            seat.intro = Some(intro);
            seat.begun = None;
            seat.over = None;
        }
    }

    pub(super) fn what(&self, call: u64) -> What {
        What::Direct { scoped: self.scoped, call, mic: self.channel.as_ref().map(Preview::mic).unwrap_or_default(), stage: self.stage, window: self.offer.is_some(), history: self.stage == Stage::Offer && self.context.is_some() }
    }

    pub(super) fn voice_settings_available(&self) -> bool {
        !self.busy() || self.stage == Stage::Listening
    }

    pub(super) fn busy(&self) -> bool { matches!(self.stage, Stage::Connecting | Stage::Reconnecting | Stage::Listening) }

    pub(super) fn controlling(&self) -> bool {
        self.window_call.is_some() && (self.stage == Stage::Listening || self.busy() && self.control.is_some())
            && self.channel.as_ref().is_none_or(|channel| !channel.mic().requested)
    }

    fn connect(&mut self) {
        self.channel = Preview::begin_with_voice(&self.preset);
    }

    fn fail(&mut self) {
        self.control = None;
        self.channel = None;
        self.context = None;
        self.checking = None;
        self.invitation = None;
        self.stage = Stage::Failed;
    }

    fn ask(&mut self, seat: &Seat, now: Instant, cx: &App) -> bool {
        let Some((chat, false)) = seat.workspace.read(cx).voice_chat_to_say(seat.pane, cx) else { return false };
        let Some(request) = chat.read(cx).ask_live_owner(cx) else { return false };
        self.checking = Some(OwnerCheck::Waiting { request, until: now + Duration::from_secs(2) });
        true
    }

    fn wait_for_owner(&mut self, now: Instant) {
        self.tasks.interrupt();
        self.stage = Stage::Reconnecting;
        self.checking = Some(OwnerCheck::Retry(now + Duration::from_secs(2)));
    }

    fn request_owner(&mut self, seat: &Seat, now: Instant, cx: &App) {
        if self.invitation.is_none() {
            self.fail();
        } else if !self.ask(seat, now, cx) {
            self.wait_for_owner(now);
        }
    }

    fn can_dispatch(&self) -> bool {
        self.stage == Stage::Listening && self.checking.is_none()
    }

    // Only the offer and the explicit press need a UI round trip. Once the
    // relay owns the call, account and connection events are authoritative.
    fn check(&mut self, seat: &Seat, now: Instant, cx: &App) {
        let Some(check) = &self.checking else { return };
        let request = match check {
            OwnerCheck::Retry(at) => {
                if now >= *at && !self.ask(seat, now, cx) { self.wait_for_owner(now); }
                return;
            }
            OwnerCheck::Waiting { request, .. } => request,
        };
        let found = seat.workspace.read(cx).voice_chat_to_say(seat.pane, cx)
            .filter(|(_, changed)| !changed).ok_or(()).and_then(|(chat, _)| chat.read(cx).live_owner(request, cx));
        if !self.owner_reply(found, now) { return }
        let Some(invitation) = self.invitation.take() else { return self.fail() };
        self.channel = Preview::for_owner(&self.preset, invitation);
        if self.channel.is_none() { self.fail() }
    }

    // True only when the verified invitation still needs its first transport.
    fn owner_reply(&mut self, found: Result<Option<ConfirmedThread>, ()>, now: Instant) -> bool {
        let Some(OwnerCheck::Waiting { until, .. }) = &self.checking else { return false };
        if matches!(found, Ok(None)) && now < *until { return false }
        if self.stage == Stage::Offer {
            self.checking = None;
            self.context = found.ok().flatten();
            return false
        }
        let owner = match found {
            Ok(Some(owner)) => owner,
            Ok(None) if now < *until + Duration::from_secs(8) => {
                // Keep accepting a late reply to this exact request.
                self.tasks.interrupt();
                self.stage = Stage::Reconnecting;
                return false;
            }
            // An unavailable history read cannot establish a changed account.
            // The pane binding and account are checked separately every tick.
            Ok(None) | Err(()) => {
                self.wait_for_owner(now);
                return false;
            }
        };
        self.checking = None;
        if !self.context.as_ref().is_some_and(|expected| expected.generation == owner.generation
            && expected.thread_id == owner.thread_id) || self.invitation.as_ref().is_some_and(|i| !i.matches(&owner)) {
            self.tasks.clear();
            self.fail();
            self.stage = Stage::AccountChanged;
            return false
        }
        if self.channel.is_some() {
            if self.stage == Stage::Reconnecting { self.tasks.interrupt(); }
            self.stage = Stage::Listening;
            return false;
        }
        self.stage = Stage::Connecting;
        true
    }

}

impl Shell {
    // A replacement Thread may use the same pane, agent and account. Bind
    // audio and window-only sessions as tightly as calls that can send tasks.
    fn direct_thread(&self, window: &Window, cx: &App) -> Option<String> {
        let direct = self.talk.direct.as_ref()?;
        let seat = self.talk.seat.as_ref()?;
        if !self.config.voice.enabled || self.voice.has_the_microphone() { return None }
        // Consent still requires the focused Thread. Once connected, resolve
        // the original chat again on every beat, even when another tab is up.
        let thread = if direct.busy() {
            self.position_of(&seat.workspace)?;
            let chat = seat.workspace.read(cx).voice_chat_to_stop(seat.pane)?;
            crate::screen::attended::thread_name(chat.entity_id().as_u64())
        } else {
            if !self.call_in_front(window, cx) { return None }
            self.call_thread_in_front(cx)?
        };
        if direct.thread.as_ref().is_some_and(|original| original != &thread) { return None }
        let target = seat.workspace.read(cx).voice_target(seat.pane, cx).ok()?;
        if target.binding != direct.owner || seat.workspace.read(cx).voice_chat_to_say(seat.pane, cx)
            .is_some_and(|(_, changed)| changed) { return None }
        // An established transport owns its liveness. A stale UI readiness
        // flag cannot revoke it or trigger another connection.
        (direct.channel.is_some() || direct.invitation.is_some() || target.facts.link_up).then_some(thread)
    }

    /// Approving a preview redraws this window even when the call picker is already open.
    /// A changed grant first drops the old command. Only the explicit press can bind it.
    pub(in crate::shell) fn follow_window_offer(&mut self, cx: &mut Context<Self>) {
        if !self.talk.direct.as_ref().is_some_and(|direct| direct.stage == Stage::Offer) { return }
        let (offered, scoped) = self.call_thread_in_front(cx).map(|thread| share::with(|ui|
            (ui.window_call_offer(&thread), ui.scopes_voice_work(&thread)))).unwrap_or_default();
        let Some(direct) = self.talk.direct.as_mut() else { return };
        if direct.offer == offered && (!scoped || direct.scoped) { return }
        direct.scoped |= scoped;
        direct.offer = if direct.offer.is_some() { None } else { offered };
        self.call_refresh(self.call_clock(), cx);
    }

    pub(super) fn direct_launch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.call_clock();
        self.direct_offer_context(now, window, cx);
        self.call_refresh(now, cx);
    }

    pub(super) fn direct_offer_context(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(thread) = self.call_thread_in_front(cx)
            && let Some(direct) = self.talk.direct.as_mut()
        {
            direct.scoped = share::with(|ui| ui.scopes_voice_work(&thread));
            direct.offer = share::with(|ui| ui.window_call_offer(&thread));
            direct.thread = Some(thread);
        }
        if let (Some(direct), Some(seat)) = (&mut self.talk.direct, &self.talk.seat)
            && direct.ask(seat, now, cx)
        {
            self.call_beat_on(window, cx);
        }
    }

    pub(super) fn direct_mute(&mut self, call: u64, muted: bool, cx: &mut Context<Self>) {
        if let Some(seat) = &mut self.talk.seat && seat.number == call
            && let Some(direct) = &mut self.talk.direct
            && direct.stage == Stage::Listening
            && let Some(channel) = &direct.channel
        {
            channel.mute(muted);
            if let (Some(thread), Some(generation)) = (&direct.thread, direct.window_call) {
                share::with(|ui| ui.call_listening(thread, call, generation, !muted));
            }
            if muted {
                direct.tasks.interrupt();
            }
            self.call_refresh(self.call_clock(), cx);
            cx.refresh_windows();
        }
    }

    pub(super) fn direct_retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.direct_thread(window, cx).is_none() {
            self.end_call(window, cx);
            return;
        }
        let Some(direct) = self.talk.direct.as_ref() else { return };
        if !matches!(direct.stage, Stage::Failed | Stage::AccountChanged | Stage::VoiceUnavailable | Stage::DeviceUnavailable | Stage::WindowLost) {
            return;
        }
        let now = self.call_clock();
        self.call_leave_line(now, cx);
        let (Some(direct), Some(seat)) = (&mut self.talk.direct, &mut self.talk.seat) else { return };
        let fresh = Direct::new(direct.owner.clone());
        std::mem::replace(direct, fresh).restore_local(seat);
        self.talk.seats += 1;
        seat.number = self.talk.seats;
        seat.focus = None;
        seat.attended = false;
        seat.carry = None;
        seat.wall = (std::time::SystemTime::now(), now);
        seat.begun = None;
        seat.over = None;
        seat.closed = false;
        seat.followed = None;
        seat.handed.clear();
        seat.inbox = None;
        self.direct_launch(window, cx);
    }

    // Bind the visible offer to the original view-only grant. Never transfer
    // consent to a different share, even if its window title is identical.
    pub(super) fn direct_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(thread) = self.direct_thread(window, cx) else { return };
        let now = self.call_clock();
        let (Some(direct), Some(seat)) = (&mut self.talk.direct, &mut self.talk.seat) else { return };
        let Some(command) = direct.offer.take() else { return };
        if direct.stage == Stage::Listening {
            if direct.thread_tasks || direct.control.is_some() || direct.channel.is_none() { return }
            let Some((generation, request)) = share::with(|ui| ui.accept_call_offer(&thread, seat.number, command)) else { return };
            direct.window_call = Some(generation);
            direct.control = Some(WindowCall {
                thread, call: seat.number, generation, release_on_drop: true,
                grant: None, mark: None, until: now + Duration::from_secs(4),
            });
            direct.scoped = true;
            share::send(request);
            self.call_refresh(now, cx);
            return;
        }
        if direct.stage != Stage::Offer { return }
        let Some(generation) = share::with(|ui| {
            if !ui.bind_window_call(&thread, &command, seat.number) { return None }
            ui.call_window(&thread, seat.number)
        }) else {
            self.window_lost(now, cx);
            return;
        };
        direct.window_call = Some(generation);
        direct.thread = Some(thread.clone());
        direct.checking = None;
        direct.context = None;
        direct.invitation = None;
        direct.control = Some(WindowCall {
            thread: thread.clone(), call: seat.number, generation, release_on_drop: true,
            grant: None, mark: None, until: now + Duration::from_secs(4),
        });
        direct.stage = Stage::Connecting;
        crate::chat_ui::ChatView::pin_direct_input(seat.number, &self.config.voice.mic_priority, cx);
        direct.preset = self.config.voice.subscription_voice.clone().into();
        direct.preset.has_access = Some(|| !matches!(crate::speech::standing().microphone,
            crate::speech::Grant::Refused | crate::speech::Grant::Restricted));
        direct.local_intro = seat.intro.take();
        seat.focus = Some(true);
        if share::command(&thread, command).is_err() {
            self.window_lost(now, cx);
            return;
        }
        self.call_refresh(now, cx);
        self.call_beat_on(window, cx);
    }

    pub(super) fn direct_begin(&mut self, history: bool, tasks: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(thread) = self.direct_thread(window, cx) else {
            self.end_call(window, cx);
            return;
        };
        let now = self.call_clock();
        let (Some(direct), Some(seat)) = (&mut self.talk.direct, &mut self.talk.seat) else { return };
        if direct.stage != Stage::Offer { return }
        if tasks && (direct.scoped || share::with(|ui| ui.scopes_voice_work(&thread))) {
            self.window_lost(now, cx);
            return;
        }
        direct.stage = Stage::Connecting;
        crate::chat_ui::ChatView::pin_direct_input(seat.number, &self.config.voice.mic_priority, cx);
        direct.preset = self.config.voice.subscription_voice.clone().into();
        direct.preset.has_access = Some(|| !matches!(crate::speech::standing().microphone,
            crate::speech::Grant::Refused | crate::speech::Grant::Restricted));
        direct.local_intro = seat.intro.take();
        seat.focus = Some(true);
        direct.thread = Some(thread);
        direct.thread_tasks = tasks;
        direct.offer = None;
        if history || tasks {
            direct.invitation = direct.context.as_ref().and_then(Invitation::new);
            direct.request_owner(seat, now, cx);
        } else {
            direct.context = None;
            direct.checking = None;
            direct.connect();
            if direct.channel.is_none() { direct.fail() }
        }
        self.call_refresh(now, cx);
        self.call_beat_on(window, cx);
    }

    fn window_lost(&mut self, now: Instant, cx: &mut Context<Self>) -> bool {
        if crate::codex_bridge::subscription::assignment::tracing() { println!("Voice detached window"); }
        if let (Some(direct), Some(seat)) = (&mut self.talk.direct, &mut self.talk.seat) {
            direct.fail();
            seat.inbox = None;
            direct.tasks.clear();
            direct.stage = Stage::WindowLost;
            if seat.begun.is_some() && seat.over.is_none() { seat.over = Some(now); }
        }
        self.call_carry_ends();
        self.call_refresh(now, cx);
        false
    }

    pub(super) fn direct_tick(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.call_carry_follows(window, cx);
        let Some(thread) = self.direct_thread(window, cx) else {
            if crate::codex_bridge::subscription::assignment::tracing() {
                let reason = if !self.config.voice.enabled || self.voice.has_the_microphone() { "device" }
                    else { "binding" };
                println!("Voice detached {reason}");
            }
            self.end_call(window,cx);
            return false;
        };
        let (Some(direct), Some(seat)) = (&mut self.talk.direct, &mut self.talk.seat) else { return false };
        // A spoken screen stop belongs to the lease that was live when
        // the words arrived. A later share must never inherit the stop.
        if let Some(channel) = &direct.channel && let Some(stamp) = channel.take_share_stop()
            && let Some(request) = share::with(|ui| {
                if ui.control_stamp() != stamp { return None }
                ui.finish_call_share(&thread, seat.number)
            }) {
            channel.detach_window();
            direct.tasks.clear();
            if let Some(mut control) = direct.control.take() {
                if let Some(grant) = control.grant { direct.recovery.retire(grant); }
                control.release_on_drop = false;
            }
            direct.window_call = None;
            share::send(request);
        }
        // A share may begin while a Thread request is queued or history is
        // being confirmed. Retire that route before polling either inbox.
        if direct.thread_tasks && share::with(|ui| ui.scopes_voice_work(&thread)) {
            // A server-owned call cannot be retargeted to a new share.
            return self.window_lost(now, cx);
        }
        // A permission change retires the question and its reader before
        // a new channel can receive orders, even for the same window.
        if direct.tasks.view.as_ref().is_some_and(|view| direct.control.is_some() || !view.current(&thread, seat.number)) {
            if let Some(channel) = &direct.channel { channel.detach_window(); }
            direct.tasks.clear();
        }
        // A window can leave an established audio call. Retire only the
        // old command route, including pending work, before accepting another.
        if let Some(channel) = &direct.channel && let Some(control) = &mut direct.control
            && (control.thread != thread || !control.current() || control.grant.is_none() && now >= control.until) {
            channel.detach_window();
            if let Some(grant) = control.grant { direct.recovery.retire(grant); }
            control.release_on_drop = false;
            direct.control = None;
            direct.tasks.clear();
        }
        if direct.stage == Stage::Listening && direct.control.is_none() {
            if direct.window_call != share::with(|ui| ui.call_window(&thread, seat.number)) {
                direct.window_call = None;
            }
            if direct.tasks.view.is_none() && !direct.thread_tasks
                && let Some(channel) = &direct.channel
                && let Some(stamp) = share::with(|ui| ViewCall::stamp(ui, &thread, seat.number))
                && let Some(mark) = station::tool_wait_of(Agent::Codex.key(), &thread).1 {
                let (task, inbox) = mpsc::sync_channel(1);
                if channel.attach(WindowPress {
                    task: Some(task), used: Vec::new(), parse: |_| None, apply: Box::new(|_, _| Ok(None)),
                }) {
                    direct.tasks.view = Some(ViewCall { stamp, mark });
                    direct.tasks.window = Some(inbox);
                }
            }
            let offered = share::with(|ui| ui.during_call_offer(&thread, seat.number));
            if direct.offer != offered {
                direct.offer = offered;
                cx.refresh_windows();
            }
        }
        if direct.stage == Stage::Listening && direct.control.is_none()
            && let Some(generation) = direct.window_call
            && let Some(grant) = share::with(|ui| ui.voice_grant(&thread, seat.number))
            && grant.0 == generation
            && direct.recovery.accepts(grant)
        {
            // Retire the Thread reader and its delegated authority before
            // waiting for the window station, even if it never comes online.
            direct.tasks.clear();
            direct.control = Some(WindowCall {
                thread: thread.clone(), call: seat.number, generation: grant.0, release_on_drop: true, grant: Some(grant), mark: None, until: now,
            });
        }
        if let Some(control) = &mut direct.control {
            let grant = share::with(|ui| {
                // A combined resume can return the keyboard without a Front
                // event. Complete only the explicitly accepted handover.
                if control.grant.is_none() && now < control.until &&
                    direct.channel.as_ref().is_none_or(|channel| !channel.mic().requested && !channel.mic().applied) {
                    ui.call_listening(&control.thread, control.call, control.generation, true);
                }
                ui.voice_grant(&control.thread, control.call)
            });
            if direct.channel.is_none() && (!control.current() || now >= control.until) {
                return self.window_lost(now, cx);
            }
            if let Some(key) = grant.filter(|key| key.0 == control.generation) && control.mark.is_none() {
                // A missing station cannot route a window request back to a Thread.
                control.grant = Some(key);
                if let Some(mark) = station::tool_wait_of(Agent::Codex.key(), &control.thread).1 {
                    let owner = control.thread.clone();
                    let call = control.call;
                    control.mark = Some(mark.clone());
                    let (task, inbox) = mpsc::sync_channel(1);
                    direct.tasks.window = Some(inbox);
                    let action = WindowPress {
                        task: Some(task),
                        used: Vec::new(),
                        parse: crate::press_order::exact_order,
                        apply: Box::new(move |title, stop| {
                            let current = || !stop.load(Ordering::Acquire) && WindowCall::granted(&owner, call, key)
                                && station::tool_wait_of(Agent::Codex.key(), &owner).1.as_ref() == Some(&mark);
                            if !current() || stop.load(Ordering::Acquire) { return Ok(None) }
                            let result = station::press_result(&owner, &mark, title, stop);
                            if current() { result } else { Ok(None) }
                        }),
                    };
                    if let Some(channel) = direct.channel.as_ref() {
                        if !channel.attach(action) { direct.fail(); }
                    } else {
                        direct.channel = Preview::for_window_with_voice(&direct.preset, action);
                        if direct.channel.is_none() { direct.fail(); }
                    }
                }
            }
        }
        direct.check(seat, now, cx);
        if let Some(stage) = direct.channel.as_ref().and_then(Preview::next) {
            // A spoken hang-up follows the same teardown as the End button,
            // even while the transport is still confirming remote shutdown.
            if stage == Stage::Ended {
                self.end_call(window, cx);
                return false;
            }
            let silenced = direct.channel.as_ref().is_some_and(|channel| channel.mic().requested || channel.mic().applied);
            direct.stage = stage;
            if stage == Stage::Reconnecting || stage == Stage::Listening && direct.checking.is_some() {
                direct.stage = Stage::Reconnecting;
                direct.tasks.interrupt();
            } else if stage == Stage::Listening {
                direct.recovery.listening();
                seat.begun.get_or_insert(now);
                seat.over = None;
            } else {
                // A new transport cannot recover the answer channel of an
                // accepted turn. Leave its work visible in the original Thread.
                let outstanding = direct.tasks.running.is_some();
                direct.tasks.clear();
                direct.channel = None;
                direct.checking = None;
                direct.invitation = None;
                if !silenced && direct.recovery.retry(stage == Stage::Failed, direct.control.is_some() || outstanding) {
                    direct.stage = Stage::Connecting;
                    if let Some(owner) = &direct.context {
                        direct.invitation = Invitation::new(owner);
                        direct.request_owner(seat, now, cx);
                    } else {
                        direct.connect();
                        if direct.channel.is_none() { direct.fail() }
                    }
                } else {
                    direct.control = None;
                    direct.context = None;
                }
            }
        }
        if !direct.busy() { direct.tasks.clear(); }
        if direct.can_dispatch() && let Some(channel) = direct.channel.as_ref() {
            if channel.mic().requested || channel.mic().applied {
                direct.tasks.interrupt();
            } else if direct.control.as_ref().is_some_and(|c| c.current() && c.thread == thread)
                || (direct.control.is_none() && direct.tasks.view.is_some()) {
                direct.tasks.step(seat, &thread, direct.control.as_ref(), &self.config.voice, cx);
            }
        }
        // Dismissing a finished call later must not add the time spent reading it.
        if seat.begun.is_some() && !direct.busy() { seat.over.get_or_insert(now); }
        let more = direct.busy() || direct.checking.is_some();
        if !more { self.call_carry_ends(); }
        self.call_refresh(now, cx);
        more
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::Heard;
    use crate::voice::turns::{Call, SpeechId};
    use crate::voice::reader::{fake::Script, floor};
    use crate::voice::turns::tests::fixtures::{self, Rig};

    #[test]
    fn late_owner_confirmation_resumes_once_without_replaying_work() {
        let mut direct = Direct::new(fixtures::binding(Agent::Codex));
        let owner = ConfirmedThread { thread_id: "one".into(), generation: "lease-a".into(), history: true };
        let now = Instant::now();
        direct.context = Some(owner.clone());
        direct.stage = Stage::Connecting;
        direct.checking = Some(OwnerCheck::Waiting { request: "read".into(), until: now });
        assert!(!direct.owner_reply(Ok(None), now));
        assert_eq!(direct.stage, Stage::Reconnecting);
        assert!(direct.owner_reply(Ok(Some(owner.clone())), now + Duration::from_secs(1)));
        assert_eq!(direct.stage, Stage::Connecting);
        assert!(!direct.can_dispatch());
        assert!(!direct.owner_reply(Ok(Some(owner)), now + Duration::from_secs(1)));
        direct.stage = Stage::Listening;
        assert!(direct.can_dispatch());
    }

    #[test]
    fn history_lag_holds_dispatch_and_retains_the_bound_owner_until_a_confirmed_switch() {
        let mut direct = Direct::new(fixtures::binding(Agent::Codex));
        let owner = ConfirmedThread { thread_id: "one".into(), generation: "lease-a".into(), history: true };
        let now = Instant::now();
        direct.stage = Stage::Listening;
        direct.context = Some(owner.clone());
        assert!(direct.can_dispatch());
        direct.checking = Some(OwnerCheck::Waiting { request: "read".into(), until: now });
        let running = Arc::new(AtomicBool::new(false));
        direct.tasks.running = Some(running.clone());
        direct.owner_reply(Ok(None), now);
        assert!(direct.busy() && !direct.can_dispatch());
        assert!(running.load(Ordering::Acquire));
        assert_eq!(direct.stage, Stage::Reconnecting);
        assert_eq!(direct.context.as_ref(), Some(&owner));
        assert!(matches!(direct.checking, Some(OwnerCheck::Waiting { .. })));
        direct.owner_reply(Ok(None), now + Duration::from_secs(9));
        assert!(matches!(direct.checking, Some(OwnerCheck::Retry(_))));
        assert_eq!(direct.stage, Stage::Reconnecting);
        direct.checking = Some(OwnerCheck::Waiting { request: "renew".into(), until: now });
        direct.owner_reply(Ok(Some(ConfirmedThread { generation: "lease-b".into(), ..owner })), now);
        assert_eq!(direct.stage, Stage::AccountChanged);
        assert!(!direct.busy() && direct.context.is_none() && direct.checking.is_none());
    }

    #[test]
    fn only_a_live_view_shared_with_this_call_can_answer_without_control() {
        let mut ui = share::Ui::new();
        let scope = share::Scope::Window { id: 8, app: "Paint".into(), title: "Sheet".into() };
        ui.command("owner", share::Command::Select { agent: "Codex".into(), scope, listed: None, call: Some(12) }).unwrap();
        ui.intend(share::Intent::Share).unwrap();
        ui.apply(share::Event::Granted { frame: None });
        ui.strip_is(true);
        assert!(ui.voice_grant("owner", 12).is_none());
        let first = ViewCall::stamp(&ui, "owner", 12).unwrap();
        assert!(ViewCall::stamp(&ui, "other", 12).is_none());
        assert!(ViewCall::stamp(&ui, "owner", 13).is_none());
        ui.apply(share::Event::Paused(share::PauseWhy::Person));
        assert!(ViewCall::stamp(&ui, "owner", 12).is_none());
        ui.intend(share::Intent::Resume).unwrap();
        ui.apply(share::Event::Resumed);
        assert_ne!(ViewCall::stamp(&ui, "owner", 12).unwrap(), first);
        ui.apply(share::Event::Reach(share::Reach::Work));
        assert!(ViewCall::stamp(&ui, "owner", 12).is_none());
    }

    #[test]
    fn direct_takes_the_voice_before_connecting_and_holds_it_until_teardown() {
        let mut rig = Rig::new(Agent::Codex, Config::default());
        rig.turns.key_down(false, false, rig.at(0));
        rig.hear(300, Heard::Words("inspect".into()));
        rig.turns.key_up(rig.at(900));
        let submission = rig.hear(1000, Heard::Said("inspect".into())).unwrap();
        rig.deliver(1100, &submission, &fixtures::codex_turn("inspect", "Checked."));
        let playing = rig.voice.borrow().last();

        let script = Script::default();
        let ticket = floor::with(|floor| {
            floor.use_voice(Box::new(script.voice()));
            let ticket = floor.claim().unwrap();
            floor.voice(ticket).unwrap().speak(SpeechId::in_reading(Call::next(), 1), "Reading.", "en").unwrap();
            ticket
        });
        let mut talk = Talk::default();
        talk.turns = Some(rig.turns);
        talk.direct = Some(Direct::new(fixtures::binding(Agent::Codex)));
        let voice = talk.take_voice();
        assert!(rig.voice.borrow().stopped.contains(&playing));
        assert!(script.live().is_none());
        for stage in [Stage::Connecting, Stage::Listening, Stage::Connecting] {
            talk.direct.as_mut().unwrap().stage = stage;
            assert!(talk.turns.is_none());
            floor::with(|floor| {
                assert!(floor.voice(ticket).is_none());
                assert_eq!(floor.claim(), Err(floor::Refused::Call));
            });
        }
        drop(talk);
        drop(voice);
        assert!(floor::with(|floor| floor.claim()).is_ok());
    }
}
