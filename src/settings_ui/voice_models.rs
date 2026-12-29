//! Each call route owns its draft. Only an explicit action writes both keys together.
use super::*;
mod input;
mod provider;
use self::input::{Invalid, validate};

pub(super) const WORDS: &str = "voice provider external api secret local gpu cpu idle spoken conversation controlled window local model port loopback button labels";
pub(super) const CONVERSATION: &str = tr_const!("Voice call port");
pub(super) const WINDOW: &str = tr_const!("Controlled window port");
pub(super) const QUESTIONS: &str = tr_const!("Voice call model");
pub(super) const BUTTONS: &str = tr_const!("Controlled window model");

#[derive(Clone, Copy)]
enum Route {
    Conversation,
    Window,
}

impl Route {
    fn saved(self, voice: &config::VoiceConfig) -> (u16, &str) {
        match self {
            Self::Conversation => (voice.conversation_port, &voice.conversation_model),
            Self::Window => (voice.window_port, &voice.window_model),
        }
    }

    fn pick(self, port: u16, model: String) -> Pick {
        match self {
            Self::Conversation => Pick::ConversationEndpoint(port, model),
            Self::Window => Pick::WindowEndpoint(port, model),
        }
    }
}

struct Editor {
    route: Route,
    port: Entity<Field>,
    model: Entity<Field>,
    saved: (u16, String),
    refused: bool,
    _subscriptions: Vec<Subscription>,
}

fn port_text(port: u16) -> String {
    if port == 0 { String::new() } else { port.to_string() }
}

impl Editor {
    fn new(route: Route, config: &Config, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        let (number, name) = route.saved(&config.voice);
        let mut field = |hint: &'static str, value: &str| cx.new(|cx| {
            let mut field = Field::new(hint, theme, 13.0, window, cx);
            field.preset(value, window, cx);
            field
        });
        let port = field(tr!("Local port"), &port_text(number));
        let model = field(tr!("Model ID"), name);
        let subscriptions = [&port, &model].into_iter().map(|field| {
            cx.subscribe(field, |_, _, _: &FieldEvent, cx| cx.notify())
        }).collect();
        Self { route, port, model, saved: (number, name.to_owned()), refused: false, _subscriptions: subscriptions }
    }

    fn restore(&mut self, window: &mut Window, cx: &mut Context<SettingsView>) {
        self.port.update(cx, |field, cx| field.preset(&port_text(self.saved.0), window, cx));
        self.model.update(cx, |field, cx| field.preset(&self.saved.1, window, cx));
        self.refused = false;
    }

    fn draft(&self, cx: &gpui_kit::App) -> Result<(u16, String), Invalid> {
        validate(self.port.read(cx).text(), self.model.read(cx).text())
    }
}

pub(super) struct Models([Editor; 2], provider::ProviderForm, Microphones);

impl Models {
    pub(super) fn new(config: &Config, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        Self([Route::Conversation, Route::Window].map(|route| Editor::new(route, config, theme, window, cx)), provider::ProviderForm::new(theme, window, cx), Microphones::default())
    }

    pub(super) fn fields(&self) -> impl Iterator<Item = &Entity<Field>> {
        self.0.iter().flat_map(|editor| [&editor.port, &editor.model]).chain(self.1.fields())
    }

    pub(super) fn has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.fields().any(|field| field.read(cx).focus.is_focused(window))
    }

    // Only a changed pair replaces its own draft. Failed writes leave the text ready for retry.
    pub(super) fn sync(&mut self, voice: &config::VoiceConfig, window: &mut Window, cx: &mut Context<SettingsView>) {
        for editor in &mut self.0 {
            let (port, model) = editor.route.saved(voice);
            if editor.saved.0 != port || editor.saved.1 != model {
                editor.saved = (port, model.to_owned());
                editor.restore(window, cx);
            }
        }
    }
}

impl SettingsView {
    pub(super) fn voice_model_rows(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let mut rows = self.provider_rows(window, cx);
        for editor in &self.voice_models.0 {
            let route = editor.route;
            let (id, port_title, model_title, detail, port_id, model_id) = match route {
                Route::Conversation => ("voice-conversation", tr!(CONVERSATION), tr!(QUESTIONS),
                    tr!("A local server gets spoken questions and the last exchange as text and may forward them"),
                    "voice-conversation-port", "voice-conversation-model"),
                Route::Window => ("voice-window", tr!(WINDOW), tr!(BUTTONS),
                    tr!("A local server may forward the spoken task as text and current and past button labels"),
                    "voice-window-port", "voice-window-model"),
            };
            let draft = editor.draft(cx);
            let error = if editor.refused { draft.as_ref().err() } else { None };
            let configured = editor.saved.0 != 0 || !editor.saved.1.is_empty();
            let active = validate(&port_text(editor.saved.0), &editor.saved.1).is_ok();
            let status = if active { tr!("On") } else if configured { tr!("Incomplete") } else { tr!("Off") };
            let port_hint = if error == Some(&Invalid::Port) {
                (tr!("Enter a port from 1 to 65535").to_string(), self.theme.danger)
            } else {
                (tr_f!("{status} · Use only a trusted server on 127.0.0.1", status = status), self.theme.text_dim)
            };
            let reset = self.form_act(format!("{id}-reset"), tr!("Reset"), form::Act::Reset, false, move |view, window, cx| {
                view.voice_models.0[route as usize].restore(window, cx);
                window.focus(&view.focus, cx);
                cx.notify();
            }, cx);
            let mut acts = vec![reset];
            if configured {
                acts.push(self.form_act(format!("{id}-disable"), tr!("Disable"), form::Act::Reset, false, move |view, window, cx| {
                    window.focus(&view.focus, cx);
                    view.pick(route.pick(0, String::new()), cx);
                }, cx));
            }
            let port = self.form_well(port_id, &editor.port, error == Some(&Invalid::Port), acts, window, cx);
            rows.push(self.field_row(port_title, Some(port_hint), WORDS, port));
            let live = draft.as_ref().is_ok_and(|pair| pair != &editor.saved);
            let apply = self.form_act(format!("{id}-apply"), if active { tr!("Update") } else { tr!("Enable") }, form::Act::Use, live,
                move |view, window, cx| {
                    let editor = &mut view.voice_models.0[route as usize];
                    match editor.draft(cx) {
                        Ok((port, model)) => {
                            editor.refused = false;
                            window.focus(&view.focus, cx);
                            view.pick(route.pick(port, model), cx);
                        }
                        Err(problem) => {
                            editor.refused = true;
                            let field = if problem == Invalid::Port { &editor.port } else { &editor.model };
                            let focus = field.read(cx).focus.clone();
                            window.focus(&focus, cx);
                            cx.notify();
                        }
                    }
                }, cx);
            let model = self.form_well(model_id, &editor.model, error == Some(&Invalid::Model), vec![apply], window, cx);
            let hint = if error == Some(&Invalid::Model) {
                (tr!("Enter a model ID of up to 256 bytes without control characters").to_string(), self.theme.danger)
            } else {
                (detail.to_string(), self.theme.text_dim)
            };
            rows.push(self.field_row(model_title, Some(hint), WORDS, model));
        }
        rows
    }
}

use crate::speech::mic_priority::{LoopbackBuffer, MicDevice, resolve_priority};
#[cfg(any(test, windows))]
use crate::speech::mic_priority::MicKind;
use crate::config_edit::{Change, Setting};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Microphones {
    devices: Vec<MicDevice>,
    test: Option<Arc<AtomicBool>>,
    saving: bool,
}

impl Drop for Microphones {
    fn drop(&mut self) {
        if let Some(cancel) = self.test.take() { cancel.store(true, Ordering::Release); }
    }
}

impl Models {
    pub(super) fn stop_mic_test(&mut self) {
        if let Some(cancel) = self.2.test.take() { cancel.store(true, Ordering::Release); }
    }

    pub(super) fn refresh_mics(&mut self, devices: Vec<MicDevice>, cx: &mut Context<SettingsView>) {
        if self.2.devices != devices {
            self.2.devices = devices;
            cx.notify();
        }
    }
}

fn preferred_id(order: &[String], devices: &[MicDevice]) -> Option<String> {
    resolve_priority(order, devices).map(|device| device.id.clone())
}

fn reordered(mut order: Vec<String>, id: Option<String>) -> Vec<String> {
    let Some(id) = id else { return Vec::new() };
    order.retain(|other| other != &id);
    order.insert(0, id);
    order
}

pub(super) fn microphones() -> Vec<MicDevice> {
    #[cfg(any(target_os = "macos", windows))]
    if !cfg!(test) && !crate::flavour::offscreen() { return native_mic::devices() }
    Vec::new()
}

#[derive(Clone, Copy)]
enum RouteChoice { Input, Output }

impl SettingsView {
    pub(super) fn input_mode_row(&self, cx: &mut Context<Self>) -> Item {
        use crate::speech::providers::{Provider, input};
        let selected = match input(&self.config.voice) {
            Provider::Parakeet => 1,
            Provider::External(_) => 2,
            _ => 0,
        };
        self.mode_row(RouteChoice::Input, selected, cx)
    }

    pub(super) fn output_mode_row(&self, cx: &mut Context<Self>) -> Item {
        use super::voice_terms_page::{reply_engine, engine::Engine};
        let voice = &self.config.voice;
        let selected = if voice.speech_service_enabled { 2 } else if reply_engine(voice) == Engine::Piper { 1 } else { 0 };
        self.mode_row(RouteChoice::Output, selected, cx)
    }

    fn mode_row(&self, route: RouteChoice, selected: usize, cx: &mut Context<Self>) -> Item {
        let input = matches!(route, RouteChoice::Input);
        let id = if input { "voice-input-mode" } else { "voice-output-mode" };
        let mut track = controls::segmented(self.theme);
        for (index, label) in [tr!("System"), if input { tr!("Local") } else { tr!("Local Piper") }, tr!("Cloud")].into_iter().enumerate() {
            if index == 1 && !input && !cfg!(target_os = "macos") { continue }
            if index == 2 && input && !cfg!(target_os = "macos") { continue }
            let segment = controls::segment((id, index), label, index == selected, self.theme)
                .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                    let voice = &view.config.voice;
                    let setup = if input {
                        index == 2 || (index == 1 && !view.local_speech_shown())
                    } else {
                        (index == 1 && (voice.piper_binary.is_empty() || voice.piper_model.is_empty()))
                            || (index == 2 && !voice.speech_service_enabled)
                    };
                    if setup {
                        if !view.expanded_advanced.contains(dictation_page::MORE_ID) {
                            view.toggle_advanced(dictation_page::MORE_ID, window, cx);
                        }
                        return;
                    }
                    if index == selected { return }
                    let changes = if input {
                        let kind = if index == 1 { config::VoiceRecognizer::Local } else { config::VoiceRecognizer::System };
                        let mut changes = Pick::DictationRecognizer(kind).changes();
                        changes.push(Change::Unset { table: "voice", key: "cloud_input" });
                        changes
                    } else {
                        let mut changes = Pick::SpeechService(false).changes();
                        changes.extend(Pick::PiperDisabled(index == 0).changes());
                        changes
                    };
                    view.save_voice_changes(changes, cx);
                }));
            track = track.child(named(segment, move || format!("{id}-{index}")));
        }
        let hint = if selected != 2 { None } else {
            let name = if input { crate::speech::providers::input(&self.config.voice).label().to_owned() }
                else { self.config.voice.speech_service_voice.clone() };
            Some((name, self.theme.text_dim))
        };
        self.calm_drawn(tr!("Mode"), hint, WORDS, track)
    }

    fn save_voice_changes(&mut self, changes: Vec<Change>, cx: &mut Context<Self>) {
        if self.voice_models.2.saving { return }
        self.voice_models.2.saving = true;
        self.problem = None;
        let expected = self.config.voice.clone();
        let write = cx.background_executor().spawn(async move {
            crate::install::rewrite_keeping_first(&config::config_path(), |old| {
                let text = old.unwrap_or(config::TEMPLATE);
                let voice = Config::parse(text).map_err(|_| tr!("Try again").to_owned())?.voice;
                if voice.mic_priority != expected.mic_priority || voice.cloud_input != expected.cloud_input
                    || voice.recognizer != expected.recognizer || voice.piper_disabled != expected.piper_disabled
                    || voice.speech_service_enabled != expected.speech_service_enabled {
                    return Err(tr!("Try again").to_owned());
                }
                crate::config_edit::apply(text, &changes).map(Some)
            })
        });
        cx.spawn(async move |view, cx| {
            let result = write.await;
            let _ = view.update(cx, |view, cx| {
                view.voice_models.2.saving = false;
                if let Err(why) = result { view.problem = Some(why); }
                cx.notify();
            });
        }).detach();
    }

    pub(super) fn microphone_row(&self, cx: &mut Context<Self>) -> Item {
        let devices = &self.voice_models.2.devices;
        let saved = &self.config.voice.mic_priority;
        let active = preferred_id(saved, devices);
        let chosen = devices.iter().position(|mic| Some(&mic.id) == active.as_ref()).map_or(0, |at| at + 1);
        let labels = std::iter::once(SharedString::from(tr!("System default")))
            .chain(devices.iter().map(|mic| SharedString::from(mic.name.clone()))).collect();
        let ids: Vec<_> = devices.iter().map(|mic| mic.id.clone()).collect();
        let view = cx.weak_entity();
        let id = "voice-microphone";
        let picker = controls::select(id, labels, Some(chosen), self.theme, move |index, _, cx| {
            let _ = view.update(cx, |view, cx| {
                let selected = index.checked_sub(1).and_then(|at| ids.get(at)).cloned();
                let order = reordered(view.config.voice.mic_priority.clone(), selected);
                view.voice_models.stop_mic_test();
                view.save_voice_changes(vec![Change::Set { table: "voice", key: "mic_priority", value: Setting::List(order) }], cx);
            });
        }).within(self.scroll.bounds()).stop(self.stop(id, cx));
        let running = self.voice_models.2.test.is_some();
        let test = widgets::button("voice-test-mic", if running { tr!("Stop") } else { tr!("Test mic") }, Kind::Secondary, self.theme)
            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.toggle_mic_test(cx)));
        let control = div().flex().items_center().gap(px(controls::SM)).child(picker).child(named(test, || "voice-test-mic".into()));
        let hint = running.then(|| (tr!("Recording…").to_owned(), self.theme.text_dim));
        self.calm_drawn(tr!(dictation_page::MICROPHONE_TITLE), hint, INPUT_WORDS, control)
    }

    fn toggle_mic_test(&mut self, cx: &mut Context<Self>) {
        if self.voice_models.2.test.is_some() {
            self.voice_models.stop_mic_test();
            cx.notify();
            return;
        }
        if cfg!(test) || crate::flavour::offscreen() || self.voice_models.2.saving { return }
        if crate::speech::listening() != 0 {
            self.problem = Some(tr!("Microphone in use").into());
            cx.notify();
            return;
        }
        #[cfg(target_os = "macos")]
        if crate::speech::standing().microphone != crate::speech::Grant::Given {
            use futures::StreamExt as _;
            let pending = Arc::new(AtomicBool::new(false));
            self.voice_models.2.test = Some(pending.clone());
            let (tx, mut rx) = futures::channel::mpsc::unbounded();
            crate::speech::ask_microphone(tx);
            cx.notify();
            cx.spawn(async move |view, cx| {
                let answer = rx.next().await;
                let _ = view.update(cx, |view, cx| {
                    if pending.load(Ordering::Acquire) || view.page != Page::Dictation { return }
                    view.voice_models.stop_mic_test();
                    if matches!(answer, Some(crate::speech::Heard::Access(Ok(()))))
                        && crate::speech::standing().microphone == crate::speech::Grant::Given {
                        view.toggle_mic_test(cx);
                    } else {
                        view.problem = Some(tr!("Check mic").into());
                        cx.notify();
                    }
                });
            }).detach();
            return;
        }
        #[cfg(any(target_os = "macos", windows))]
        {
            #[cfg(target_os = "macos")]
            let selected = self.config.voice.mic_priority.clone();
            #[cfg(windows)]
            let selected = preferred_id(&self.config.voice.mic_priority, &self.voice_models.2.devices);
            let cancel = Arc::new(AtomicBool::new(false));
            self.voice_models.2.test = Some(cancel.clone());
            self.problem = None;
            let worker = cancel.clone();
            let (send, capture) = futures::channel::oneshot::channel();
            // The native capture waits on a device. Leave GPUI's executor free for other work.
            if std::thread::Builder::new().name("microphone-test".into()).spawn(move || {
                #[cfg(target_os = "macos")]
                let result = native_mic::record(selected, &worker);
                #[cfg(windows)]
                let result = native_mic::record(selected, &worker).ok_or_else(|| tr!("Check mic").to_owned());
                let _ = send.send(result);
            }).is_err() {
                self.voice_models.stop_mic_test();
                self.problem = Some(tr!("Check mic").into());
                cx.notify();
                return;
            }
            cx.spawn(async move |view, cx| {
                let result = capture.await.unwrap_or_else(|_| Err(tr!("Check mic").to_owned()));
                let _ = view.update(cx, |view, cx| {
                    if cancel.load(Ordering::Acquire) || view.page != Page::Dictation { return }
                    view.voice_models.stop_mic_test();
                    let audio = match result {
                        Err(why) => {
                            view.problem = Some(why);
                            cx.notify();
                            return;
                        }
                        Ok(audio) => audio,
                    };
                    let (a, b) = audio.samples();
                    let wav = if a.is_empty() { crate::speech::local::audio::wav::encode(b) }
                        else { crate::speech::local::audio::wav::encode(&[a, b].concat()) };
                    native_mic::play(wav, cx);
                    cx.notify();
                });
            }).detach();
            cx.notify();
        }
    }
}

#[cfg(target_os = "macos")]
mod native_mic {
    use super::*;
    use std::{ffi::c_void, ptr, sync::Mutex};
    use crate::speech::mic_priority::MacInput;
    use objc2_foundation::NSString;

    pub(super) fn devices() -> Vec<MicDevice> {
        MacInput::devices()
    }

    #[repr(C)]
    struct Format {
        rate: f64, format: u32, flags: u32, packet_bytes: u32, packet_frames: u32,
        frame_bytes: u32, channels: u32, bits: u32, reserved: u32,
    }

    // Only the fixed prefix of AudioQueueBuffer is read.
    #[repr(C)]
    struct Block { capacity: u32, data: *const i16, bytes: u32 }
    type Queue = *mut c_void;
    type Callback = unsafe extern "C" fn(*mut c_void, Queue, *const Block, *const c_void, u32, *const c_void);

    #[link(name = "AudioToolbox", kind = "framework")]
    unsafe extern "C" {
        fn AudioQueueNewInput(format: &Format, callback: Callback, data: *mut c_void, run_loop: *const c_void,
            mode: *const c_void, flags: u32, queue: &mut Queue) -> i32;
        fn AudioQueueSetProperty(queue: Queue, property: u32, value: *const c_void, size: u32) -> i32;
        #[link_name = "AudioQueueAllocateBuffer"]
        fn allocate_buffer(queue: Queue, bytes: u32, out: *mut *mut c_void) -> i32;
        fn AudioQueueEnqueueBuffer(queue: Queue, block: *mut Block, count: u32, packets: *const c_void) -> i32;
        fn AudioQueueStart(queue: Queue, at: *const c_void) -> i32;
        fn AudioQueueDispose(queue: Queue, immediate: u8) -> i32;
    }

    #[allow(non_snake_case)]
    unsafe fn AudioQueueAllocateBuffer(queue: Queue, bytes: u32, out: &mut *mut Block) -> i32 {
        // AudioToolbox writes one queue-owned buffer pointer into the output slot.
        unsafe { allocate_buffer(queue, bytes, ptr::from_mut(out).cast()) }
    }

    struct Capture(Queue);
    impl Drop for Capture {
        fn drop(&mut self) {
            // SAFETY: disposal is synchronous, before the callback context is dropped.
            unsafe { AudioQueueDispose(self.0, 1); }
        }
    }

    unsafe extern "C" fn receive(context: *mut c_void, _: Queue, block: *const Block, _: *const c_void, _: u32, _: *const c_void) {
        // SAFETY: capture retains the context until disposal. The queue owns this packed mono block for the callback.
        let (audio, block) = unsafe { (&*context.cast::<Mutex<LoopbackBuffer>>(), &*block) };
        if block.bytes == 0 || block.bytes > block.capacity || block.data.is_null() { return }
        let samples = unsafe { std::slice::from_raw_parts(block.data, block.bytes as usize / 2) };
        if let Ok(mut audio) = audio.lock() { audio.push(samples); }
    }

    pub(super) fn record(order: Vec<String>, cancel: &AtomicBool) -> Result<LoopbackBuffer, String> {
        let input = MacInput::current(&order).ok_or_else(|| tr!("Check mic").to_owned())?;
        let failed = || tr!("Check mic").to_owned();
        if cancel.load(Ordering::Acquire) { return Err(failed()) }
        let audio = Box::new(Mutex::new(LoopbackBuffer::default()));
        let format = Format { rate: 16_000.0, format: u32::from_be_bytes(*b"lpcm"), flags: 12, packet_bytes: 2,
            packet_frames: 1, frame_bytes: 2, channels: 1, bits: 16, reserved: 0 };
        let mut queue = ptr::null_mut();
        let context = ptr::from_ref(&*audio).cast_mut().cast();
        // SAFETY: the queue is disposed on every exit. Each buffer is queued once, limiting capture to ten seconds.
        let capture = unsafe {
            if AudioQueueNewInput(&format, receive, context, ptr::null(), ptr::null(), 0, &mut queue) != 0 { return Err(failed()) }
            let capture = Capture(queue);
            let uid = NSString::from_str(&input.uid);
            let value = ptr::from_ref(&*uid);
            if AudioQueueSetProperty(queue, u32::from_be_bytes(*b"aqcd"), ptr::from_ref(&value).cast(),
                std::mem::size_of_val(&value) as u32) != 0 { return Err(failed()) }
            for _ in 0..20 {
                let mut block = ptr::null_mut();
                if AudioQueueAllocateBuffer(queue, 16_000, &mut block) != 0
                    || AudioQueueEnqueueBuffer(queue, block, 0, ptr::null()) != 0 { return Err(failed()) }
            }
            if AudioQueueStart(queue, ptr::null()) != 0 { return Err(failed()) }
            capture
        };
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(11) {
            if cancel.load(Ordering::Acquire) || crate::speech::listening() != 0 { return Err(failed()) }
            if !input.still_connected() {
                // Synchronous disposal stops callbacks before Drop wipes the ring.
                return Err(tr!(crate::speech::MIC_GONE).to_owned());
            }
            let complete = {
                let held = audio.lock().map_err(|_| failed())?;
                let (a, b) = held.samples();
                a.len() + b.len() == 160_000
            };
            if complete { break }
            std::thread::sleep(Duration::from_millis(40));
        }
        drop(capture);
        let mut audio = audio.into_inner().map_err(|_| failed())?;
        if !audio.validate(&input, MacInput::live(input.device).as_ref()) {
            return Err(tr!(crate::speech::MIC_GONE).to_owned());
        }
        let (a, b) = audio.samples();
        (a.len() + b.len() == 160_000).then_some(audio).ok_or_else(failed)
    }

    pub(super) fn play(wav: Vec<u8>, _: &mut Context<SettingsView>) { crate::macos::play_tone(&wav); }
}

#[cfg(windows)]
mod native_mic {
    use super::*;

    #[repr(C)]
    #[derive(Default)]
    struct Caps { maker: u16, product: u16, version: u32, name: [u16; 32], formats: u32, channels: u16, reserved: u16 }
    #[repr(C, packed(2))]
    struct Format { tag: u16, channels: u16, rate: u32, bytes: u32, alignment: u16, bits: u16, extra: u16 }
    #[repr(C)]
    struct Header {
        data: *mut i16, bytes: u32, recorded: u32, user: usize, flags: u32, loops: u32, next: usize, reserved: usize,
    }
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn waveInGetNumDevs() -> u32;
        fn waveInGetDevCapsW(device: usize, caps: &mut Caps, size: u32) -> u32;
        fn waveInOpen(handle: &mut usize, device: u32, format: &Format, callback: usize, instance: usize, flags: u32) -> u32;
        fn waveInPrepareHeader(handle: usize, header: *mut Header, size: u32) -> u32;
        fn waveInAddBuffer(handle: usize, header: *mut Header, size: u32) -> u32;
        fn waveInStart(handle: usize) -> u32;
        fn waveInReset(handle: usize) -> u32;
        fn waveInUnprepareHeader(handle: usize, header: *mut Header, size: u32) -> u32;
        fn waveInClose(handle: usize) -> u32;
        fn PlaySoundW(sound: *const u8, module: isize, flags: u32) -> i32;
    }

    fn inputs() -> Vec<(u32, MicDevice)> {
        // SAFETY: the capabilities buffer is sized for the wide Windows structure.
        unsafe {
            (0..waveInGetNumDevs()).filter_map(|index| {
                let mut caps = Caps::default();
                if waveInGetDevCapsW(index as usize, &mut caps, std::mem::size_of::<Caps>() as u32) != 0 { return None }
                let end = caps.name.iter().position(|ch| *ch == 0).unwrap_or(caps.name.len());
                let name = String::from_utf16_lossy(&caps.name[..end]);
                let id = format!("winmm:{}:{}:{name}", caps.maker, caps.product);
                Some((index, MicDevice { id, name, kind: MicKind::Other, connected: true }))
            }).collect()
        }
    }

    pub(super) fn devices() -> Vec<MicDevice> { inputs().into_iter().map(|(_, mic)| mic).collect() }

    pub(super) fn record(selected: Option<String>, cancel: &AtomicBool) -> Option<LoopbackBuffer> {
        if cancel.load(Ordering::Acquire) { return None }
        let device = match selected {
            Some(id) => inputs().into_iter().find(|(_, mic)| mic.id == id)?.0,
            None => u32::MAX,
        };
        let format = Format { tag: 1, channels: 1, rate: 16_000, bytes: 32_000, alignment: 2, bits: 16, extra: 0 };
        let mut samples = vec![0i16; 160_000];
        let mut header = Header { data: samples.as_mut_ptr(), bytes: 320_000, recorded: 0, user: 0, flags: 0, loops: 0, next: 0, reserved: 0 };
        let size = std::mem::size_of::<Header>() as u32;
        let mut handle = 0;
        // SAFETY: the driver owns the header and its fixed allocation only until reset returns.
        let started = unsafe {
            if waveInOpen(&mut handle, device, &format, 0, 0, 0) != 0 { return None }
            if waveInPrepareHeader(handle, &mut header, size) != 0 { waveInClose(handle); return None }
            let started = waveInAddBuffer(handle, &mut header, size) == 0 && waveInStart(handle) == 0;
            let start = Instant::now();
            while started && start.elapsed() < Duration::from_secs(10) && !cancel.load(Ordering::Acquire)
                && crate::speech::listening() == 0 {
                std::thread::sleep(Duration::from_millis(40));
            }
            waveInReset(handle);
            waveInUnprepareHeader(handle, &mut header, size);
            waveInClose(handle);
            started
        };
        let mut audio = LoopbackBuffer::default();
        audio.push(&samples[..(header.recorded as usize / 2).min(samples.len())]);
        samples.fill(0);
        (started && header.recorded > 0 && crate::speech::listening() == 0).then_some(audio)
    }

    pub(super) fn play(wav: Vec<u8>, cx: &mut Context<SettingsView>) {
        cx.background_executor().spawn(async move {
            // SAFETY: synchronous playback keeps the WAV allocation alive until the call returns.
            unsafe { PlaySoundW(wav.as_ptr(), 0, 6); }
        }).detach();
    }
}

#[cfg(test)]
#[test]
fn picking_an_input_preserves_fallbacks_and_system_clears_them() {
    let order = reordered(vec!["usb".into(), "headset".into()], Some("headset".into()));
    assert_eq!(order, ["headset", "usb"]);
    let mut devices = vec![MicDevice { id: "usb".into(), name: String::new(), kind: MicKind::Usb, connected: true }];
    assert_eq!(preferred_id(&order, &devices).as_deref(), Some("usb"));
    devices.push(MicDevice { id: "headset".into(), name: String::new(), kind: MicKind::Bluetooth, connected: true });
    assert_eq!(preferred_id(&order, &devices).as_deref(), Some("headset"));
    assert_eq!(preferred_id(&reordered(order, None), &devices), None);
}
