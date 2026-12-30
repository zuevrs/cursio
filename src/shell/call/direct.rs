//! A Codex call starts with a live route to the selected Thread. Sharing
//! earlier messages still requires a separate choice and a fresh relay check.
mod recovery;
mod delivery;
mod playback;

use super::*;
use crate::codex_bridge::subscription::assignment::{Request, Status};
use crate::voice::turns::{Call, Delivery, SpeechId};
use std::sync::mpsc;

use playback::WindowTurn;
use crate::screen::attended::SpokenResult;

// Only fixed statuses can leave the device. Read control names with the
// existing local speaker after the bridge grants this exact turn.
fn window_result(result: Option<SpokenResult>, ru: bool) -> (Status, Option<String>) {
    use SpokenResult::*;
    let text = match result {
        Some(Pressed(n) | Verified(n)) => return (Status::Window(Some(n)), None),
        Some(NeedsTitle(n)) => return (Status::WindowTitle(n), None),
        Some(Covered(n)) => return (Status::WindowCovered(n), None),
        None => return (Status::Window(None), None),
        Some(outcome) => outcome.local_reply(ru),
    };
    (Status::Window(None), text)
}

use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

struct Job {
    screen_turn: Option<crate::screen::attended::DelegatedTurn>,
    last_event: Instant,
    cancelled: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    speech: playback::ThreadSpeech,
    pending: Option<Status>,
    tap: delivery::Reply,
    inbox: Option<inbox::Inbox>,
    renewed: Instant,
    attempt: Attempt,
    notify: mpsc::SyncSender<Status>,
}

impl Job {
    // The tool and the final reply share one grant. Never let the tool
    // speaker outlive the request, or play over the realtime channel.
    fn play(&mut self, seat: &Seat, config: &crate::config::VoiceConfig, count: &mut u32) -> Option<Status> {
        if self.cancelled.load(Ordering::Acquire) { return None }
        if self.speech.finished {
            self.inbox = None;
        } else if self.tap.speaking() {
            self.speech.stop();
            if let Some(status) = self.speech.request() { return Some(status) }
            if self.muted.load(Ordering::Acquire) && let Some(inbox) = &mut self.inbox {
                inbox.tick(config);
                self.renewed = Instant::now();
            }
            return None;
        } else if self.renewed.elapsed() >= Duration::from_secs(8) {
            // An idle inbox cannot be ticked just to renew its ten-second
            // lease: tick also plays pending speech without a grant.
            self.inbox = inbox::Inbox::open(seat.pane);
            self.renewed = Instant::now();
        }
        self.speech.step(config, &self.muted, &self.cancelled, Call(seat.number), count)
    }
}

#[derive(Default)]
struct Tasks {
    control: Option<WindowTurn>,
    local_reply: Option<mpsc::Receiver<String>>,
    incoming: Option<mpsc::Receiver<Request>>,
    window: Option<mpsc::Receiver<Request>>,
    view: Option<ViewCall>,
    waiting: Option<(Request, bool)>,
    running: Option<Job>,
    count: u32,
}

impl Tasks {
    #[cfg(target_os = "macos")]
    fn stop_window_reader(&mut self) {
        if let Some(turn) = &mut self.control && turn.reading.is_some() {
            // Dropping the reader stops this speech id and sends the sole
            // WindowCut. Leave that notice for the bridge to drain.
            turn.reading = None;
            turn.settled = true;
            self.local_reply = None;
            self.control = None;
        }
    }

    fn clear(&mut self, seat: &Seat, cx: &mut Context<Shell>) {
        self.interrupt(seat, cx);
        self.incoming = None;
        self.window = None;
        self.view = None;
    }

    // Retire the utterance before releasing its tap. Preserve the route on
    // mute and speech identity across handovers within the same call.
    fn interrupt(&mut self, seat: &Seat, cx: &mut Context<Shell>) {
        self.control = None;
        self.local_reply = None;
        for inbox in [self.incoming.as_ref(), self.window.as_ref()].into_iter().flatten() {
            if let Ok(request) = inbox.try_recv() { request.cancelled.store(true, Ordering::Release); }
        }
        if let Some((request, _)) = self.waiting.take() { request.cancelled.store(true, Ordering::Release); }
        if let Some(job) = self.running.take() {
            job.cancelled.store(true, Ordering::Release);
            drop(job);
            seat.workspace.update(cx, |ws, cx| ws.voice_tap(seat.pane, false, cx));
        }
    }

    fn step(&mut self, seat: &Seat, thread: &str, window: Option<&WindowCall>, config: &crate::config::VoiceConfig, cx: &mut Context<Shell>) {
        let (space, pane) = (&seat.workspace, seat.pane);
        // On barge-in the bridge cancels the exact request. Retire both
        // speakers with it, leaving the next utterance in the channel.
        if self.running.as_ref().is_some_and(|job| job.cancelled.load(Ordering::Acquire)) {
            self.running = None;
            space.update(cx, |ws, cx| ws.voice_tap(pane, false, cx));
        }
        if let Some(turn) = self.control.as_mut() {
            let preparing = turn.reading.is_none();
            if turn.done(config, SpeechId::in_reading(Call(seat.number), self.count)) {
                self.control = None;
                self.local_reply = None;
            } else if preparing && let Some((reader, _)) = &mut turn.reading
                && let Some(line) = self.local_reply.take().and_then(|inbox| inbox.try_recv().ok()) {
                reader.replace_line(line);
            }
            return;
        }
        if let Some(job) = self.running.as_mut() {
            let status = if let Some(result) = job.pending.take_if(|status| *status != Status::Approval) {
                Some(result)
            } else if job.speech.finished {
                job.play(seat, config, &mut self.count)
            } else {
                let events = space.update(cx, |ws, cx| ws.voice_events(pane, cx));
                let outcome = space.read(cx).voice_outcome(pane, job.attempt, cx);
                // Recheck a blocked approval against new events before retrying it.
                let approval = job.pending.take().is_some();
                // Read the host's verified receipt promptly. Do not wait on a model
                // round trip or speak a second time when the Thread finishes.
                let receipt = job.screen_turn.as_ref().and_then(|turn| turn.report());
                let response = receipt.map_or_else(|| delivery::batch(&mut job.tap, &events, outcome, &mut job.last_event, Instant::now(), approval, || {
                    let Some((chat, false)) = space.read(cx).voice_chat_to_say(pane, cx) else { return false };
                    if crate::screen::attended::thread_name(chat.entity_id().as_u64()) != thread { return false }
                    let facts = chat.read(cx).voice_facts(cx);
                    facts.link_up && !facts.over && (facts.working || facts.ask_waits)
                }), delivery::Response::Read);
                // Keep draining the tap during playback. A new tool or an
                // approval can withdraw the entire queued prefix on this beat.
                job.speech.observe(response).or_else(|| job.play(seat, config, &mut self.count))
            };
            if job.cancelled.load(Ordering::Acquire) {
                self.running = None;
                space.update(cx, |ws, cx| ws.voice_tap(pane, false, cx));
                return;
            }
            if let Some(result) = status {
                if !matches!(result, Status::Approval | Status::Local) {
                    job.screen_turn = None;
                }
                job.pending = recovery::pending(&job.notify, result);
                if job.pending.is_some() { return }
                if matches!(result, Status::Local | Status::Approval) { return }
                self.running = None;
                space.update(cx, |ws, cx| ws.voice_tap(pane, false, cx));
            }
            return;
        }
        // These tasks belong to one confirmed Thread or window. Losing the grant drops
        // the inbox and any waiting phrase. Never continue under a new grant.
        let first = self.waiting.is_none();
        let Some((request, stopping)) = self.waiting.take().or_else(||
            delivery::next(self.incoming.as_ref(), self.window.as_ref()).map(|r| (r, false))) else { return };
        if !request.current(Instant::now()) { return }
        let Some((chat, false)) = space.read(cx).voice_chat_to_say(pane, cx) else { return };
        if crate::screen::attended::thread_name(chat.entity_id().as_u64()) != thread { return }
        let ru = request.words.contains(|c| matches!(c, 'а'..='я' | 'А'..='Я' | 'Ё' | 'ё'));
        // A window-scoped handoff must never inherit the ordinary agent's
        // terminal, files or speech tools. Disconnection is not a fallback.
        if self.window.is_some() || window.is_some() {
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
            let (receipt, result) = mpsc::sync_channel(1);
            let (local, lines) = mpsc::sync_channel(1);
            self.local_reply = Some(lines);
            self.count += 1;
            self.control = Some(WindowTurn {
                cancelled: request.cancelled.clone(), grant: request.muted.clone(), result,
                notify: request.answer.clone(), reading: None, settled: false,
                ru, prepared: Some(playback::prepare(config)),
            });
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
                    let (reply, line) = window_result(result, ru);
                    if let Some(line) = line { let _ = local.try_send(line); }
                    let _ = receipt.try_send(reply);
                }
            }).detach();
            return;
        }
        let tools_pending = station::tool_wait_of(Agent::Codex.key(), thread).0;
        // A new transcript can steer work left behind by a cancelled reader.
        match delivery::admit(request.current(Instant::now()), tools_pending, chat.read(cx).agent_at_work(cx)) {
            delivery::Admission::Retire => return,
            delivery::Admission::Wait => {
                if first && tools_pending { crate::codex_bridge::subscription::assignment::trace_delivery(false); }
                self.waiting = Some((request, stopping));
                return;
            }
            delivery::Admission::Send => {}
        }
        let facts = chat.read(cx).voice_facts(cx);
        // Decide on the actual transcript before wrapping it for the agent.
        // Waiting for tools must not consume the one interrupt of a busy turn.
        match delivery::place(&facts, &request.words, stopping) {
            delivery::Place::Refuse => {
                let _ = request.answer.try_send(Status::Refused);
                return;
            }
            delivery::Place::Stop => {
                chat.update(cx, |chat, cx| chat.stop_for_voice(cx));
                self.waiting = Some((request, true));
                return;
            }
            delivery::Place::Wait => {
                self.waiting = Some((request, stopping));
                return;
            }
            delivery::Place::Send => {}
        }
        let call = Call(seat.number);
        space.update(cx, |ws, cx| ws.voice_tap(pane, true, cx));
        if !request.current(Instant::now()) {
            space.update(cx, |ws, cx| ws.voice_tap(pane, false, cx));
            return;
        }
        // The relay supplies the completed user transcript. Install the fence
        // before the chat can synchronously publish a tool request.
        let screen_turn = if let Some(controller) = crate::screen::attended::shared() {
            let Some(turn) = controller.delegate_voice(thread, None, &request.words, request.cancelled.clone()) else {
                space.update(cx, |ws, cx| ws.voice_tap(pane, false, cx));
                return;
            };
            Some(turn)
        } else {
            None
        };
        if !request.current(Instant::now()) {
            space.update(cx, |ws, cx| ws.voice_tap(pane, false, cx));
            return;
        }
        let words = voice_message(&request.words);
        let inbox = inbox::Inbox::open(pane);
        let result = chat.update(cx, |chat, cx| {
            let facts = chat.voice_facts(cx);
            let delivery = if facts.working { Delivery::Steer } else { Delivery::Turn };
            chat.say_by_voice_placed(&words, false, delivery, Some(call), cx).map(|(attempt, _)| (attempt, delivery))
        });
        let Ok((attempt, delivery)) = result else {
            space.update(cx, |ws, cx| ws.voice_tap(pane, false, cx));
            return;
        };
        crate::codex_bridge::subscription::assignment::trace_delivery(true);
        self.count += 1;
        let tap = delivery::Reply::new(TurnId::for_direct(call, self.count), &words, delivery == Delivery::Steer);
        self.running = Some(Job {
            screen_turn, inbox, renewed: Instant::now(), last_event: Instant::now(), cancelled: request.cancelled, muted: request.muted,
            speech: playback::ThreadSpeech::new(config, ru), pending: None, tap, attempt, notify: request.answer,
        });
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
    checking: Option<(String, Instant)>,
    checked: Option<Instant>,
}

impl Direct {
    #[cfg(target_os = "macos")]
    pub(super) fn stop_synthesis(&mut self) {
        self.tasks.stop_window_reader();
        if let Some(job) = &mut self.tasks.running {
            job.inbox = None;
            if job.speech.stop() { job.pending = Some(Status::Replied); }
        }
    }

    pub(super) fn offer(target: &call::Target) -> Option<Self> {
        let b = &target.binding;
        let engine = VoiceEngine::select(b, target.facts.link_up, !crate::flavour::scripted(),
            || crate::speech::providers::bridge_installed("codex-v3"));
        (engine == VoiceEngine::Realtime).then(|| Self::new(b.clone()))
    }

    pub(super) fn new(owner: Binding) -> Self {
        Self { preset: Default::default(), recovery: recovery::Recovery::default(), tasks: Tasks::default(), thread: None, thread_tasks: false, local_intro: None, scoped: false, window_call: None, offer: None, control: None, owner, stage: Stage::Offer, channel: None, context: None, checking: None, checked: None }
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

    pub(super) fn busy(&self) -> bool { matches!(self.stage, Stage::Connecting | Stage::Listening) }

    pub(super) fn controlling(&self) -> bool {
        self.window_call.is_some() && (self.stage == Stage::Listening || self.busy() && self.control.is_some())
            && self.channel.as_ref().is_none_or(|channel| !channel.mic().requested)
    }

    fn connect(&mut self) {
        self.channel = if self.thread_tasks {
            let (send, inbox) = mpsc::sync_channel(1);
            self.tasks.incoming = Some(inbox);
            Preview::for_tasks_with_voice(&self.preset, send)
        } else { Preview::begin_with_voice(&self.preset) };
    }

    fn fail(&mut self) {
        self.control = None;
        self.channel = None;
        self.context = None;
        self.checking = None;
        self.checked = None;
        self.stage = Stage::Failed;
    }

    fn ask(&mut self, seat: &Seat, now: Instant, cx: &App) -> bool {
        let Some(request) = seat.workspace.read(cx).read_codex_thread(seat.pane, cx) else { return false };
        self.checking = Some((request, now + Duration::from_secs(2)));
        true
    }

    /// The offer is a local read only. A second read after the press must confirm
    /// both the same id and the same generation. Never fall back to another call.
    fn check(&mut self, seat: &Seat, now: Instant, cx: &App) {
        let Some((request, until)) = &self.checking else {
            if self.busy() && let Some(last) = self.checked && now.saturating_duration_since(last) >= Duration::from_secs(1)
                && (now.saturating_duration_since(last) > Duration::from_secs(3) || !self.ask(seat, now, cx))
            {
                self.fail();
            }
            return;
        };
        let found = match seat.workspace.read(cx).codex_thread_reply(seat.pane, request, cx) {
            Ok(None) if now < *until => return,
            Ok(found) if now < *until => found,
            _ => None,
        };
        self.checking = None;
        if self.stage == Stage::Offer {
            self.context = found;
            return;
        }
        let Some(owner) = found.filter(|owner| self.context.as_ref() == Some(owner)) else {
            self.fail();
            return;
        };
        self.checked = Some(now);
        if self.channel.is_none() {
            let (send, inbox) = mpsc::sync_channel(1);
            self.tasks.incoming = Some(inbox);
            self.channel = Preview::begin_in_thread_with_voice(&self.preset, owner, send);
            if self.channel.is_none() { self.fail() }
        }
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
        (target.binding == direct.owner && target.facts.link_up).then_some(thread)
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
        // A scoped share still needs its own explicit window grant.
        if self.call_thread_in_front(cx).is_some_and(|thread| share::with(|ui| ui.scopes_voice_work(&thread))) {
            let now = self.call_clock();
            self.direct_offer_context(now, window, cx);
            self.call_refresh(now, cx);
        } else {
            self.direct_begin(false, true, window, cx);
        }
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
                direct.tasks.interrupt(seat, cx);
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
        direct.checked = None;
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
        if history {
            if direct.context.is_none() || !direct.ask(seat, now, cx) { direct.fail() }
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
            direct.tasks.clear(seat, cx);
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
        // A share may begin while a Thread request is queued or history is
        // being confirmed. Retire that route before polling either inbox.
        if direct.thread_tasks && share::with(|ui| ui.scopes_voice_work(&thread)) {
            if direct.channel.is_none() { return self.window_lost(now, cx) }
            if let Some(channel) = &direct.channel { channel.detach_window(); }
            direct.tasks.clear(seat, cx);
            direct.thread_tasks = false;
            direct.context = None;
            direct.checking = None;
            direct.checked = None;
            direct.scoped = true;
        }
        // A permission change retires the question and its reader before
        // a new channel can receive orders, even for the same window.
        if direct.tasks.view.as_ref().is_some_and(|view| direct.control.is_some() || !view.current(&thread, seat.number)) {
            if let Some(channel) = &direct.channel { channel.detach_window(); }
            direct.tasks.clear(seat, cx);
        }
        // A window can leave an established audio call. Retire only the
        // old command route, including pending work, before accepting another.
        if let Some(channel) = &direct.channel && let Some(control) = &mut direct.control
            && (control.thread != thread || !control.current() || control.grant.is_none() && now >= control.until) {
            channel.detach_window();
            if let Some(grant) = control.grant { direct.recovery.retire(grant); }
            control.release_on_drop = false;
            direct.control = None;
            direct.tasks.clear(seat, cx);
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
            if direct.tasks.incoming.is_some() && let Some(channel) = &direct.channel {
                channel.detach_window();
            }
            direct.tasks.clear(seat, cx);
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
                        parse: crate::voice::turns::exact_order,
                        apply: Box::new(move |title, stop| {
                            if !WindowCall::granted(&owner, call, key) { return Ok(None) }
                            station::press_result(&owner, &mark, title, stop)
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
            if stage == Stage::Listening {
                direct.recovery.listening();
                seat.begun.get_or_insert(now);
                seat.over = None;
            } else {
                // A new transport cannot recover the answer channel of an
                // accepted turn. Leave its work visible in the original Thread.
                let outstanding = direct.tasks.running.is_some();
                direct.tasks.clear(seat, cx);
                direct.channel = None;
                direct.checking = None;
                direct.checked = None;
                if !silenced && direct.recovery.retry(stage == Stage::Failed, direct.control.is_some() || outstanding) {
                    direct.stage = Stage::Connecting;
                    if direct.context.is_some() {
                        if !direct.ask(seat, now, cx) { direct.fail() }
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
        if direct.stage == Stage::Listening && direct.thread_tasks && direct.control.is_none() {
            if direct.channel.as_ref().is_some_and(Preview::take_task_activity)
                && let Some(job) = &mut direct.tasks.running {
                job.last_event = Instant::now();
            }
            if direct.channel.as_ref().is_some_and(Preview::take_stop_agent)
                && let Some((chat, false)) = seat.workspace.read(cx).voice_chat_to_say(seat.pane, cx)
                && chat.read(cx).voice_facts(cx).working {
                chat.update(cx, |chat, cx| chat.stop_for_voice(cx));
            }
        }
        // A failed relay check or attachment also retires any active reader.
        if !direct.busy() {
            direct.tasks.clear(seat, cx);
        }
        if direct.stage == Stage::Listening && direct.channel.as_ref().is_some_and(|channel| {
            let mic = channel.mic();
            mic.requested || mic.applied
        }) {
            direct.tasks.interrupt(seat, cx);
        } else if direct.stage == Stage::Listening
            && (direct.control.as_ref().is_some_and(|c| c.current() && c.thread == thread)
                || (direct.control.is_none() && (direct.tasks.incoming.is_some() || direct.tasks.view.is_some()))) {
            // During a history recheck keep the tap, but admit no new work.
            if direct.checking.is_none() || direct.tasks.running.is_some() || direct.tasks.control.is_some() {
                direct.tasks.step(seat, &thread, direct.control.as_ref(), &self.config.voice, cx);
            }
        } else {
            direct.tasks.control = None;
            direct.tasks.local_reply = None;
            if let Some(job) = &mut direct.tasks.running { job.screen_turn = None; }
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
    use crate::voice::reader::{fake::Script, floor};
    use crate::voice::turns::tests::fixtures::{self, Rig};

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

    #[cfg(all(target_os = "macos", feature = "offscreen"))]
    #[test]
    fn manual_revocation_cuts_once_before_or_after_the_reading_notice_is_drained() {
        let config = crate::config::VoiceConfig::default();
        for drained in [false, true] {
            let (send, result) = mpsc::sync_channel(1);
            let (notify, notices) = mpsc::sync_channel(2);
            let id = SpeechId::in_reading(Call::next(), 1);
            let mut tasks = Tasks::default();
            let turn = tasks.control.insert(WindowTurn {
                cancelled: Arc::default(), grant: Arc::default(), result, notify, reading: None,
                prepared: None, ru: false, settled: false,
            });
            send.send(Status::Window(Some(1))).unwrap();
            assert!(!turn.done(&config, id));
            if drained {
                assert!(matches!(notices.try_recv(), Ok(Status::WindowReading(_))));
                turn.grant.store(true, Ordering::Release);
                assert!(!turn.done(&config, id));
            }
            tasks.stop_window_reader();
            tasks.stop_window_reader();
            assert!(tasks.control.is_none());
            assert!(send.try_send(Status::WindowFinished).is_err());
            if !drained { assert!(matches!(notices.try_recv(), Ok(Status::WindowReading(_)))); }
            assert_eq!(notices.try_iter().collect::<Vec<_>>(), [Status::WindowCut]);
        }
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
