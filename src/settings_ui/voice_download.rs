//! Only verified catalogue voices can be activated from a tile. Manual
//! downloads retain the separate model and executable selection steps.
#[cfg(test)]
use super::voice_terms_page::ENGINE_WORDS;
use super::voice_terms_page::PIPER_TITLE;
use super::*;
use crate::speech::local::{cancel::Cancel, says::size, verify::sha256_of};
use futures::{StreamExt as _, channel::mpsc::unbounded};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[path = "voice_download/catalog.rs"]
mod catalog;
#[path = "voice_download/https.rs"]
mod https;
#[path = "voice_download/store.rs"]
mod store;
use store::{Check, Fault, Plan, Source};

fn root() -> PathBuf {
    crate::config::data_dir().join("piper-packs")
}

struct Trusted<'a>(&'a Cancel, &'a dyn Fn(u64));

impl Check for Trusted<'_> {
    fn check(&self, path: &Path, hash: &str, config: bool) -> store::Result<()> {
        let got = sha256_of(path, &mut |bytes| (self.1)(bytes), self.0)
            .map_err(|_| if self.0.is_cancelled() { Fault::Cancelled } else { Fault::Storage })?;
        if got != hash {
            return Err(Fault::Integrity);
        }
        if config {
            use std::io::Read as _;
            // Match the native Piper reader's sidecar limit and sample rates.
            let data: serde_json::Value =
                serde_json::from_reader(std::io::BufReader::new(std::fs::File::open(path)?.take(1_048_576)))
                    .map_err(|_| Fault::Integrity)?;
            if !matches!(data["audio"]["sample_rate"].as_u64(), Some(8_000..=48_000)) {
                return Err(Fault::Integrity);
            }
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Step { Download, Retry, Resume, Installed }

fn next_step(packs: &[String], key: &str, interrupted: bool) -> Step {
    if packs.iter().any(|pack| pack == key) { Step::Installed }
    else if packs.iter().any(|pack| store::partial(pack) == Some(key)) { Step::Resume }
    else if interrupted { Step::Retry }
    else { Step::Download }
}

#[cfg(test)]
mod lifecycle_tests;

#[derive(Clone, Copy)]
enum Tile { Setup, Use, Listen(&'static str) }

enum Work {
    List,
    Preview(Source),
    Download(Plan, bool, Option<voice_health::DownloadAndUse>),
    Select(String),
    Tile(String, Tile),
    Remove(String, String),
}

enum Done {
    Listed(Vec<String>),
    Sized(Plan),
    Installed(String),
    Selected(String),
    Removed(String),
}

enum News {
    Progress(u64),
    Verifying(u64),
    Engine,
    End(store::Result<Done>, Option<Vec<String>>, Option<String>),
}

fn perform(work: Work, stop: &Cancel, report: impl Fn(News)) -> store::Result<Done> {
    let dir = root();
    if crate::os_fs::is_far(&dir) {
        return Err(Fault::Storage);
    }
    let verified = std::cell::Cell::new(None::<Instant>);
    let progress = |bytes| {
        if verified.get().is_none_or(|last| last.elapsed() >= Duration::from_millis(100)) {
            verified.set(Some(Instant::now()));
            report(News::Verifying(bytes));
        }
    };
    let check = Trusted(stop, &progress);
    match work {
        Work::List => store::library(&dir).map(Done::Listed),
        Work::Preview(source) => store::preview(source, &https::Https::new(stop, None)?).map(Done::Sized),
        Work::Download(plan, pinned, _) => {
            let road = https::Https::new(stop, pinned.then_some(&plan))?;
            let mut last = Instant::now();
            let total = plan.sizes.iter().sum::<u64>();
            store::install(&dir, &plan, &road, &check, &mut |have| {
                if stop.is_cancelled() {
                    return Err(Fault::Cancelled);
                }
                if last.elapsed() >= Duration::from_millis(100) || have == total {
                    last = Instant::now();
                    report(News::Progress(have));
                }
                Ok(())
            })?;
            Ok(Done::Installed(plan.source.key()))
        }
        Work::Select(key) | Work::Tile(key, _) => {
            let path = store::select(&dir, &key, &check)?;
            Ok(Done::Selected(path.into_os_string().into_string().map_err(|_| Fault::Storage)?))
        }
        Work::Remove(key, current) => {
            store::remove(&dir, &key, &current, &check)?;
            Ok(Done::Removed(key))
        }
    }
}

struct Job {
    stop: Cancel,
    _reading: Task<()>,
    _working: Task<()>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

pub(super) struct Downloads {
    open: bool,
    manual: bool,
    language: &'static str,
    inputs: [Entity<Field>; 3],
    _subscriptions: Vec<Subscription>,
    plan: Option<Plan>,
    packs: Vec<String>,
    job: Option<Job>,
    preview: Option<(String, Task<()>)>,
    retry: Option<(String, Tile)>,
    note: String,
    confirm: Option<String>,
    interrupted: bool,
}

impl Downloads {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        let inputs = [tr!("Direct HTTPS URL ending in .onnx"), tr!("Model SHA-256"), tr!("Config SHA-256")]
            .map(|hint| cx.new(|cx| Field::new(hint, theme, 13.0, window, cx)));
        let subscriptions = inputs
            .iter()
            .map(|field| {
                cx.subscribe(field, |view, _, _: &FieldEvent, cx| {
                    let state = &mut view.voice_download;
                    if state.manual && state.job.is_none() {
                        state.reset_choice(None);
                    }
                    cx.notify();
                })
            })
            .collect();
        Self {
            open: false,
            manual: false,
            language: "",
            inputs,
            _subscriptions: subscriptions,
            plan: None,
            packs: Vec::new(),
            job: None,
            preview: None,
            retry: None,
            note: String::new(),
            confirm: None,
            interrupted: false,
        }
    }

    pub(super) fn fields(&self) -> impl Iterator<Item = &Entity<Field>> {
        self.inputs.iter()
    }

    pub(super) fn has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.open
            && self.manual
            && self.job.is_none()
            && self.fields().any(|field| field.read(cx).focus.is_focused(window))
    }

    pub(super) fn stop_preview(&mut self) {
        self.preview = None;
    }

    fn source(&self, cx: &gpui_kit::App) -> store::Result<Source> {
        Source::parse(self.inputs.each_ref().map(|field| field.read(cx).text().trim()))
    }

    fn reset_choice(&mut self, plan: Option<Plan>) {
        self.plan = plan;
        self.note.clear();
        self.interrupted = false;
        self.confirm = None;
    }

    fn finish(&mut self, result: store::Result<Done>) -> Option<String> {
        self.job = None;
        self.note.clear();
        match result {
            Ok(Done::Listed(packs)) => self.packs = packs,
            Ok(Done::Sized(plan)) => self.plan = Some(plan),
            Ok(Done::Installed(key)) => {
                self.packs.retain(|p| p != &key && store::partial(p) != Some(key.as_str()));
                self.packs.insert(0, key);
                self.note = tr!("Installed").to_owned();
                self.plan = None;
                self.interrupted = false;
            }
            Ok(Done::Selected(path)) => return Some(path),
            Ok(Done::Removed(key)) => {
                if let Some(hash) = store::partial(&key)
                    && self.plan.as_ref().is_some_and(|p| p.source.key() == hash)
                {
                    self.interrupted = false;
                }
                self.packs.retain(|p| p != &key);
            }
            Err(error) => {
                self.note = match error {
                    Fault::Input => tr!("Enter an HTTPS .onnx URL and two SHA-256 hashes."),
                    Fault::Network if !self.manual => tr!("Voice download failed. Check your connection and retry"),
                    Fault::Network => tr!("Check both direct links and retry. Redirects are blocked"),
                    Fault::Size => {
                        tr!("Size limits: ONNX 512 MiB, JSON 1 MiB.")
                    }
                    Fault::Integrity => tr!("Verification failed. Check both hashes and the Piper configuration"),
                    Fault::Busy => tr!("A voice pack is in use. Try again shortly"),
                    Fault::Storage => tr!("Check available space and private voice pack storage"),
                    Fault::Selected => tr!("Choose another model before removing this one"),
                    Fault::Cancelled => tr!("Cancelled. Retry to resume where supported"),
                }
                .to_string();
            }
        }
        None
    }
}

impl SettingsView {
    fn pack_work(&mut self, work: Work, cx: &mut Context<Self>) {
        let state = &mut self.voice_download;
        if state.job.is_some() {
            return;
        }
        state.confirm = None;
        state.note = match &work {
            Work::Download(..) => {
                state.interrupted = true;
                tr!("Downloading").to_string()
            }
            Work::Preview(_) => {
                state.plan = None;
                tr!("Checking file sizes").to_string()
            }
            _ => tr!("Checking local files").to_string(),
        };
        state.stop_preview();
        state.retry = None;
        let tile = match &work {
            Work::Tile(_, action) => Some(*action),
            Work::Select(key) if catalog::find(key).is_some() => Some(Tile::Use),
            Work::Download(_, true, Some(_)) => Some(Tile::Use),
            _ => None,
        };
        let mut work = work;
        let mut requested = match &mut work {
            Work::Download(_, true, request) => request.take(),
            _ => None,
        };
        let stop = Cancel::new();
        let token = stop.clone();
        let (send, mut inbox) = unbounded();
        let saved = self.config.voice.piper_binary.clone();
        let working = cx.background_executor().spawn(async move {
            let refresh = matches!(work, Work::Download(..) | Work::Remove(..));
            let result = perform(work, &token, |news| {
                let _ = send.unbounded_send(news);
            });
            let packs = if refresh { store::library(&root()).ok() } else { None };
            let binary = match &result {
                Ok(Done::Installed(key)) if catalog::find(key).is_some() => Some(key),
                Ok(Done::Selected(path)) if tile.is_some() => Some(path),
                _ => None,
            }.and_then(|_| {
                let _ = send.unbounded_send(News::Engine);
                let road = https::Https::new(&token, None).ok()?;
                crate::speech::providers::packs::runtime::resolve(&saved, &token, |pin, path| road.engine(pin, path))
            });
            let _ = send.unbounded_send(News::End(result, packs, binary));
        });
        // An explicit choice made while the pair is being hashed wins.
        let selection = |voice: &crate::config::VoiceConfig| {
            (voice.speech_service_enabled, voice.piper_disabled, voice.piper_binary.clone(), voice.piper_model.clone())
        };
        let previous_voice = selection(&self.config.voice);
        let token_for_view = stop.clone();
        let reading = cx.spawn(async move |view, cx| {
            while let Some(news) = inbox.next().await {
                let end = matches!(news, News::End(..));
                if view
                    .update(cx, |view, cx| {
                        let state = &mut view.voice_download;
                        match news {
                            News::Verifying(bytes) => {
                                state.note = format!("{} · {}", tr!("Checking the file"), size(bytes));
                            }
                            News::Progress(bytes) => {
                                if let Some(plan) = &state.plan {
                                    state.note = tr_f!(
                                        "Downloading {have} of {size}",
                                        have = size(bytes),
                                        size = size(plan.sizes.iter().sum())
                                    );
                                }
                            }
                            News::Engine => state.note = tr!("Setting up Piper…").into(),
                            News::End(result, packs, binary) => {
                                if let Some(packs) = packs {
                                    state.packs = packs;
                                }
                                // Dropping the finished job also sets its token. Snapshot the user decision first.
                                let cancelled = token_for_view.is_cancelled();
                                let changed = matches!(result, Ok(Done::Installed(_) | Done::Removed(_)));
                                let verified = match &result {
                                    Ok(Done::Installed(key)) => requested.take().and_then(|request| request.verified(key)),
                                    _ => None,
                                };
                                let installed = match &result {
                                    Ok(Done::Installed(key)) if catalog::find(key).is_some() => Some(key.clone()),
                                    _ => None,
                                };
                                let path = state.finish(result).or(verified);
                                if cancelled {
                                    state.note = tr!("Cancelled. Retry to resume where supported").into();
                                } else if binary.is_none() && (installed.is_some() || tile.is_some() && path.is_some()) {
                                    let key = installed.or_else(|| Path::new(path.as_ref()?).parent()?.file_name()?.to_str().map(str::to_owned));
                                    state.retry = key.map(|key| (key, tile.unwrap_or(Tile::Setup)));
                                    state.note = tr!("Piper installation failed. Check your connection and free space, then retry.").into();
                                } else if let Some(path) = path
                                    && selection(&view.config.voice) == previous_voice
                                {
                                    state.note.clear();
                                    if let Some(action) = tile {
                                        if let Some(binary) = binary {
                                            view.run_tile(binary, crate::speech::providers::packs::selected(&path).into_owned(), action, cx);
                                        }
                                    } else {
                                        view.pick(catalog_choice(&view.config.voice, path), cx);
                                    }
                                }
                                if changed { view.inspect_voice_health(cx); }
                            }
                        }
                        cx.notify();
                    })
                    .is_err()
                    || end
                {
                    break;
                }
            }
        });
        state.job = Some(Job { stop, _reading: reading, _working: working });
        cx.notify();
    }

    fn pack_action(
        &self,
        id: &'static str,
        label: &'static str,
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        named(
            widgets::button(id, label, Kind::Secondary, self.theme).on_click(cx.listener(
                move |view, _: &ClickEvent, window, cx| {
                    window.focus(&view.focus, cx);
                    run(view, cx);
                    cx.notify();
                },
            )),
            move || id.to_string(),
        )
        .into_any_element()
    }

    #[cfg(target_os = "macos")]
    pub(super) fn refresh_voice_packs(&mut self, cx: &mut Context<Self>) {
        if self.voice_download.job.is_none() && !self.voice_download.manual {
            self.pack_work(Work::List, cx);
        }
    }

    fn run_tile(&mut self, binary: String, model: String, action: Tile, cx: &mut Context<Self>) {
        let mut voice = self.config.voice.clone();
        let check = cx.background_executor().spawn(async move {
            let ready = voice_terms_page::local_voice_ready(&binary, &model);
            (binary, model, ready)
        });
        cx.spawn(async move |view, cx| {
            let (binary, model, ready) = check.await;
            let _ = view.update(cx, |view, cx| {
                let current = &view.config.voice;
                if current.piper_binary != voice.piper_binary || current.piper_model != voice.piper_model
                    || current.piper_disabled != voice.piper_disabled || current.speech_service_enabled != voice.speech_service_enabled
                    || view.voice_download.job.is_some() { return }
                view.voice_download.note.clear();
                if !ready {
                    view.voice_download.note = tr!("Piper failed. Check the executable and model or select System").into();
                } else if matches!(action, Tile::Setup) {
                    view.voice_download.note = tr!("Installed").into();
                } else if let Tile::Listen(language) = action {
                    if view.page != Page::Dictation { return }
                    voice.piper_disabled = false;
                    voice.speech_service_enabled = false;
                    voice.piper_binary = binary;
                    voice.piper_model = model;
                    view.play_pack(voice, language, cx);
                } else {
                    let mut changes = Pick::PiperVoice(model).changes();
                    if binary != voice.piper_binary {
                        changes.push(crate::config_edit::Change::Set { table: "voice", key: "piper_binary",
                            value: crate::config_edit::Setting::Text(binary) });
                    }
                    changes.extend(Pick::PiperDisabled(false).changes());
                    changes.extend(Pick::SpeechService(false).changes());
                    view.reset_piper_check();
                    view.save_voice_changes(changes, cx);
                }
                cx.notify();
            });
        }).detach();
    }

    fn play_pack(&mut self, voice: config::VoiceConfig, language: &'static str, cx: &mut Context<Self>) {
        use crate::voice::sample::{self, Wrong};
        self.speech_stop(cx);
        let failure = |why| match why {
            Wrong::Busy => tr!("A voice call has the voice now"),
            Wrong::Voice(_) => tr!("Piper failed. Check the executable and model or select System"),
        };
        let sample = match sample::play_config(&voice, language, None) {
            Ok(sample) => sample,
            Err(why) => {
                self.voice_download.note = failure(why).to_string();
                return
            }
        };
        let watch = cx.spawn(async move |view, cx| loop {
            cx.background_executor().timer(Duration::from_millis(80)).await;
            let result = sample.poll();
            if matches!(result, Ok(false)) { continue }
            let _ = view.update(cx, |view, cx| {
                view.voice_download.stop_preview();
                if let Err(why) = result { view.voice_download.note = failure(why).to_string(); }
                cx.notify();
            });
            break;
        });
        self.voice_download.preview = Some((voice.piper_model, watch));
    }

    #[cfg(target_os = "macos")]
    pub(super) fn voice_pack_grid(&self, cx: &mut Context<Self>) -> Item {
        let state = &self.voice_download;
        let theme = self.theme;
        let title = tr!("Voice packs");
        let info = div().id("voice-pack-info").child(glyph(assets::INFORMATION_CIRCLE, controls::ICON_SMALL, theme.text_dim))
            .tooltip(widgets::tip_of(tr!("The first download selects your voice and installs Piper if needed.").to_owned(), None, theme));
        let header = div().flex().items_center().gap(px(controls::XS)).text_size(px(calm::NAME_SIZE))
            .text_color(theme.text).child(title).child(info);
        let mut grid = div().w_full().flex().flex_wrap();
        for voice in catalog::VOICES.iter() {
            let plan = voice.plan();
            let key = plan.source.key();
            let selected = state.plan.as_ref() == Some(&plan);
            let step = next_step(&state.packs, &key, selected && state.interrupted);
            let id = SharedString::from(format!("{}-tile", voice.id));
            let size = size(plan.sizes.iter().sum());
            let control = if step == Step::Installed {
                let config = &self.config.voice;
                let active = !config.speech_service_enabled && reply_engine(config) == ReplyEngine::Piper
                    && selected_pack(&key, &config.piper_model);
                let mut actions = div().flex().items_center().gap(px(controls::XS));
                if active {
                    let badge = div().rounded_full().px(px(controls::SM)).py(px(controls::XS))
                        .text_size(px(calm::HINT_SIZE)).text_color(theme.accent).bg(theme.accent.opacity(0.10))
                        .child(tr!("Active"));
                    actions = actions.child(named(badge, move || id.to_string()));
                } else {
                    let pick = key.clone();
                    let button = widgets::button(id.clone(), tr!("Use"), Kind::Secondary, theme)
                        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                            view.pack_work(Work::Tile(pick.clone(), Tile::Use), cx);
                        }));
                    actions = actions.child(named(button, move || id.to_string()));
                }
                let playing = state.preview.as_ref().is_some_and(|(path, _)| selected_pack(&key, path));
                let test = SharedString::from(format!("{}-play", voice.id));
                let play = controls::small_button(test.clone(), if playing { assets::STOP } else { assets::PLAY }, theme)
                    .tip(if playing { tr!("Stop") } else { tr!("Preview without saving") }, None)
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        if playing {
                            view.voice_download.stop_preview();
                            cx.notify();
                        } else {
                            view.pack_work(Work::Tile(key.clone(), Tile::Listen(voice.language())), cx);
                        }
                    }));
                actions.child(named(play, move || test.to_string())).into_any_element()
            } else if state.job.is_some() {
                div().text_size(px(calm::HINT_SIZE)).text_color(theme.text_dim)
                    .child(if selected { tr!("Working…") } else { tr!("Checking…") }).into_any_element()
            } else {
                let label = match step {
                    Step::Retry => tr!("Retry"),
                    Step::Resume => tr!("Resume"),
                    _ => tr!("Download"),
                };
                let button = widgets::button(id.clone(), label, Kind::Secondary, theme)
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        let state = &mut view.voice_download;
                        if state.job.is_some() || state.packs.contains(&key) { return }
                        state.manual = false;
                        state.reset_choice(Some(plan.clone()));
                        let first = !state.packs.iter().any(|pack| catalog::find(pack).is_some());
                        let request = first.then(|| voice_health::DownloadAndUse::new(key.clone()));
                        view.pack_work(Work::Download(plan.clone(), true, request), cx);
                    }));
                named(button, move || id.to_string()).into_any_element()
            };
            let tile = controls::settings_card(&theme).items_center().gap(px(controls::XS)).p(px(controls::SM))
                .child(div().max_w_full().truncate().text_size(px(calm::NAME_SIZE)).text_color(theme.text).child(voice.name))
                .child(div().text_size(px(calm::HINT_SIZE)).text_color(theme.text_dim).child(size))
                .child(div().flex().items_center().h(px(controls::ROW)).child(control));
            grid = grid.child(div().flex_1().min_w(px(166.0)).p(px(controls::XS)).child(tile));
        }
        let mut body = div().w_full().flex().flex_col().gap(px(controls::XS)).child(header).child(grid);
        if let Some((key, action)) = state.retry.clone() {
            body = body.child(self.pack_action("voice-piper-retry", tr!("Retry"), cx, move |view, cx| {
                view.pack_work(Work::Tile(key.clone(), action), cx);
            }));
        }
        if !state.open || !self.expanded_advanced.contains(dictation_page::MORE_ID) {
            let mut status = div().flex().flex_wrap().gap(px(controls::SM)).items_center()
                .text_size(px(calm::HINT_SIZE)).text_color(theme.text_dim);
            if !state.note.is_empty() {
                status = status.child(named(div().child(state.note.clone()), || "voice-pack-status".into()));
            }
            if state.job.as_ref().is_some_and(|job| !job.stop.is_cancelled()) {
                status = status.child(self.pack_action("voice-pack-cancel", tr!("Cancel"), cx, |view, _| {
                    if let Some(job) = &view.voice_download.job { job.stop.cancel(); }
                }));
            }
            body = body.child(status);
        }
        Item::Card { label: title, #[cfg(test)] words: ENGINE_WORDS, body: body.into_any_element() }
    }

    pub(super) fn pack_toggle(&self, cx: &mut Context<Self>) -> AnyElement {
        let label = if self.voice_download.open { tr!("Close") } else { tr!("Voice packs") };
        self.pack_action("voice-pack-toggle", label, cx, |view, cx| {
            let state = &mut view.voice_download;
            state.open = !state.open;
            state.confirm = None;
            if state.open && state.job.is_none() {
                view.pack_work(Work::List, cx);
            }
        })
    }

    pub(super) fn pack_panel(&self, row: Item, cx: &mut Context<Self>) -> Item {
        let state = &self.voice_download;
        if !state.open {
            return row;
        }
        let mut panel = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .pb(px(controls::MD))
            .child(self.field_line("voice-pack-files", row))
            .text_size(px(13.0))
            .text_color(self.theme.text_dim);
        let mut body = div().w_full().flex().flex_col().gap(px(controls::SM)).px(px(controls::MD));
        if let Some(job) = &state.job {
            if !job.stop.is_cancelled() {
                body = body.child(self.pack_action("voice-pack-cancel", tr!("Cancel"), cx, |view, _| {
                    if let Some(job) = &view.voice_download.job {
                        job.stop.cancel();
                    }
                }));
            } else {
                body = body.child(tr!("Stopping…"));
            }
        } else {
            body = body.child(self.pack_action(
                "voice-pack-manual",
                if state.manual { tr!("Browse voices") } else { tr!("Manual install") },
                cx,
                |view, _| {
                    let state = &mut view.voice_download;
                    state.manual = !state.manual;
                    state.reset_choice(None);
                },
            ));
            let mut buttons = div().flex().flex_wrap().items_center().gap(px(controls::SM));
            if state.manual {
                body = body
                    .child(tr!("Check size contacts both model and .json URLs."));
                for (id, field) in
                    ["voice-pack-url", "voice-pack-model-hash", "voice-pack-config-hash"].into_iter().zip(&state.inputs)
                {
                    let focus = field.read(cx).focus.clone();
                    let well = controls::field_well(&self.theme, controls::FieldState::Rest)
                        .id(id)
                        .cursor_text()
                        .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                            window.focus(&focus, cx);
                            cx.stop_propagation();
                        })
                        .child(div().flex_1().min_w_0().child(field.clone()));
                    body = body.child(named(well, move || id.to_string()));
                }
                buttons = buttons.child(self.pack_action(
                    "voice-pack-preview",
                    tr!("Check size"),
                    cx,
                    |view, cx| match view.voice_download.source(cx) {
                        Ok(source) => view.pack_work(Work::Preview(source), cx),
                        Err(error) => {
                            view.voice_download.finish(Err(error));
                        }
                    },
                ));
            } else {
                body = body.child(tr!(
                    "Hugging Face · rhasspy/piper-voices"
                ));
                let mut choices = div().flex().flex_wrap().gap(px(controls::SM));
                let mut filters = div().flex().flex_wrap().gap(px(controls::SM));
                for (id, language, label) in [
                    ("voice-pack-all", "", tr!("All")), ("voice-pack-en", "en", LANGUAGES[2].0),
                    ("voice-pack-ru", "ru", LANGUAGES[3].0), ("voice-pack-de", "de", "de"),
                ] {
                    let kind = if language == state.language { Kind::Primary } else { Kind::Secondary };
                    let button = widgets::button(id, label, kind, self.theme)
                        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                            let state = &mut view.voice_download;
                            if state.job.is_none() && !state.manual && state.language != language {
                                state.language = language;
                                state.reset_choice(None);
                                cx.notify();
                            }
                        }));
                    filters = filters.child(named(button, move || id.to_string()));
                }
                body = body.child(filters);
                for voice in catalog::VOICES.iter().filter(|v| state.language.is_empty() || v.language() == state.language) {
                    choices = choices.child(self.pack_action(voice.id, voice.name, cx, move |view, _| {
                        if !view.voice_download.manual && view.voice_download.job.is_none() {
                            view.voice_download.reset_choice(Some(voice.plan()));
                        }
                    }));
                }
                body = body.child(choices);
                if let Some(plan) = &state.plan
                    && let Some(voice) = catalog::find(&plan.source.key())
                {
                    body = body.child(named(
                        div().child(tr_f!(
                            "{voice} · Revision {revision}",
                            voice = voice.name,
                            revision = &catalog::REVISION[..12]
                        )),
                        || "voice-pack-details".to_string(),
                    ));
                }
            }
            if let Some(plan) = &state.plan
                && (!state.manual || state.source(cx).as_ref() == Ok(&plan.source))
            {
                let plan = plan.clone();
                let size_bytes = plan.sizes.iter().sum();
                let id = plan.source.key();
                let pinned = !state.manual;
                let label = match next_step(&state.packs, &id, state.interrupted) {
                    Step::Resume => tr!("Resume"),
                    Step::Retry => tr!("Retry"),
                    Step::Download => tr!("Download"),
                    Step::Installed => tr!("Installed"),
                };
                buttons = buttons.child(named(div().child(size(size_bytes)), || "voice-pack-size".to_string()));
                if next_step(&state.packs, &id, state.interrupted) != Step::Installed {
                    if pinned {
                        let request = plan.clone();
                        buttons = buttons.child(self.pack_action("voice-pack-download-use", tr!("Download & use"), cx, move |view, cx| {
                            let state = &view.voice_download;
                            if !state.manual && state.plan.as_ref() == Some(&request) {
                                let use_pack = voice_health::DownloadAndUse::new(request.source.key());
                                view.pack_work(Work::Download(request.clone(), true, Some(use_pack)), cx);
                            }
                        }));
                    }
                    buttons = buttons.child(self.pack_action("voice-pack-download", label, cx, move |view, cx| {
                        let state = &view.voice_download;
                        if state.plan.as_ref() == Some(&plan)
                            && (pinned || state.source(cx).as_ref() == Ok(&plan.source))
                        {
                            view.pack_work(Work::Download(plan.clone(), pinned, None), cx);
                        }
                    }));
                } else {
                    buttons = buttons.child(label);
                }
            }
            body = body.child(buttons);
        }
        if !state.note.is_empty() {
            body = body.child(named(div().child(state.note.clone()), || "voice-pack-status".to_string()));
        }
        if state.job.is_none() {
            for (index, key) in state.packs.iter().enumerate() {
                let partial = store::partial(key);
                let hash = partial.unwrap_or(key);
                let selected = selected_pack(key, &self.config.voice.piper_model);
                let mut line = div().flex().flex_wrap().items_center().gap(px(controls::SM));
                if let Some(voice) = catalog::find(hash) {
                    line = line.child(voice.name);
                }
                line = line.child(tr_f!(
                    "SHA-256  {}… / {}…",
                    &hash[..12],
                    &hash[65..77]
                ));
                if selected {
                    line = line.child(tr!("Selected"));
                } else {
                    let pick = key.clone();
                    let remove = key.clone();
                    let confirm = state.confirm.as_ref() == Some(key);
                    if partial.is_some() {
                        line = line.child(tr!("Incomplete"));
                    } else {
                        line = line.child(self.pack_action("voice-pack-use", tr!("Use"), cx, move |view, cx| {
                            view.pack_work(Work::Select(pick.clone()), cx)
                        }));
                    }
                    line = line.child(self.pack_action(
                        "voice-pack-remove",
                        if confirm { tr!("Confirm removal") } else { tr!("Remove") },
                        cx,
                        move |view, cx| {
                            if selected_pack(&remove, &view.config.voice.piper_model) { return }
                            if view.voice_download.confirm.as_ref() == Some(&remove) {
                                view.pack_work(Work::Remove(remove.clone(), view.config.voice.piper_model.clone()), cx);
                            } else {
                                view.voice_download.confirm = Some(remove.clone());
                            }
                        },
                    ));
                }
                body = body.child(named(line.id(("voice-pack", index)), move || format!("voice-pack-{index}")));
            }
        }
        panel = panel.child(body);
        Item::Block {
            label: tr!(PIPER_TITLE),
            #[cfg(test)]
            words: ENGINE_WORDS,
            body: panel.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest as _, Sha256};

    #[test]
    fn piper_sidecar_requires_both_the_trusted_digest_and_a_playable_rate() {
        let dir = std::env::temp_dir().join(format!(
            "piper-sidecar-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("sample.onnx.json");
        let stop = Cancel::new();
        let check = Trusted(&stop, &|_| {});
        for (text, accepted) in [
            (r#"{"audio":{"sample_rate":44100}}"#, true),
            ("null", false),
            (r#"{"audio":{"sample_rate":96000}}"#, false),
            ("{", false),
        ] {
            assert!(crate::atomic_file::write_new(&file, text.as_bytes(), crate::atomic_file::PRIVATE).unwrap());
            use std::fmt::Write as _;
            let mut hash = String::new();
            for byte in Sha256::digest(text.as_bytes()) {
                write!(hash, "{byte:02x}").unwrap();
            }
            assert_eq!(check.check(&file, &hash, true).is_ok(), accepted);
            assert_eq!(check.check(&file, &"00".repeat(32), true), Err(Fault::Integrity));
            std::fs::remove_file(&file).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }
}

fn selected_pack(key: &str, model: &str) -> bool {
    root().join(key).join(store::MODEL) == Path::new(model)
        || catalog::find(key).is_some_and(|voice| model.strip_prefix("pack:") == Some(voice.id))
}

/// Only manual models reach this fallback. Preserve an existing Piper choice.
fn catalog_choice(voice: &crate::config::VoiceConfig, path: String) -> Pick {
    if voice_terms_page::reply_engine(voice) == voice_terms_page::engine::Engine::Piper {
        Pick::PiperVoice(path)
    } else {
        Pick::PiperFile(true, path)
    }
}

#[cfg(test)]
mod catalog_consent {
    use super::*;
    use crate::config::Config;
    use crate::config_edit::apply;

    #[test]
    fn using_a_verified_model_never_grants_or_revokes_engine_access() {
        for (old, disabled) in [("", false), ("/old.onnx", true), ("/old.onnx", false)] {
            let text = format!("[voice]\npiper_binary = '/opt/piper'\npiper_model = '{old}'\npiper_disabled = {disabled}\n");
            let before = Config::parse(&text).unwrap().voice;
            let pick = catalog_choice(&before, "/sample.onnx".into());
            let saved = apply(&text, &pick.changes()).unwrap();
            let after = Config::parse(&saved).unwrap().voice;
            assert_eq!(after.piper_model, "/sample.onnx");
            assert_eq!(after.piper_disabled, disabled || old.is_empty() || !cfg!(target_os = "macos"));
            let manual = apply(&saved, &Pick::PiperFile(false, "/new/piper".into()).changes()).unwrap();
            assert!(Config::parse(&manual).unwrap().voice.piper_disabled);
        }
    }
}
