//! The Mac file chooser and resumable Unix store are absent on Windows.
//! Publish both verified files from a new private directory in one move.
use super::*;
use crate::speech::{local::{cancel::Cancel, verify}, providers::packs::{self, runtime}};
use std::path::PathBuf;
use store::{Fault, Transport};

#[path = "contract.rs"]
mod store;
#[path = "catalog.rs"]
mod catalog;
#[path = "https.rs"]
mod https;

fn model(plan: &store::Plan, stop: &Cancel) -> store::Result<PathBuf> {
    let root = config::data_dir().join("piper-packs");
    if crate::os_fs::is_far(&root) { return Err(Fault::Storage) }
    crate::atomic_file::private_folder(&root)?;
    let dir = root.join(plan.source.key());
    let path = dir.join("voice.onnx");
    if !dir.try_exists()? {
        let stage = crate::atomic_file::fresh_private_folder(&root, "install")?;
        let result = (|| {
            let road = https::Https::new(stop, Some(plan))?;
            for (i, url) in plan.source.urls().iter().enumerate() {
                let file = stage.join(["voice.onnx", "voice.onnx.json"][i]);
                let size = plan.sizes[i];
                road.get(url, 0, size, &mut |body, _| {
                    use std::io::Read as _;
                    crate::atomic_file::write_quick_in_parts(&file, crate::atomic_file::PRIVATE, |output| {
                        std::io::copy(&mut body.take(size + 1), output).map(|_| ())
                    })?;
                    Ok(())
                })?;
                if verify::size_of(&file) != Ok(size)
                    || verify::sha256_of(&file, &mut |_| {}, stop).ok().as_ref() != Some(&plan.source.hashes[i]) {
                    return Err(Fault::Integrity)
                }
            }
            if stop.is_cancelled() { return Err(Fault::Cancelled) }
            crate::os_fs::rename_over(&stage, &dir)?;
            Ok(())
        })();
        let _ = std::fs::remove_dir_all(stage);
        result?;
    }
    if !packs::verified(&path) { return Err(Fault::Integrity) }
    Ok(path)
}

#[derive(Default)]
struct Job {
    stop: Cancel,
    owner: Option<gpui_kit::WeakEntity<SettingsView>>,
    running: bool,
    retry: Option<(&'static str, bool)>,
    note: &'static str,
    preview: Option<(&'static str, Task<()>)>,
}
impl gpui_kit::Global for Job {}

pub(super) fn leave(cx: &mut Context<SettingsView>) {
    let id = cx.entity_id();
    let job = cx.default_global::<Job>();
    if job.owner.as_ref().is_none_or(|view| view.entity_id() != id) { return }
    job.stop.cancel();
    job.preview = None;
}

fn start(view: &mut SettingsView, voice: &'static catalog::Voice<'static>, preview: bool, cx: &mut Context<SettingsView>) {
    let owner = cx.weak_entity();
    let job = cx.default_global::<Job>();
    if job.running && job.owner.as_ref().and_then(|view| view.upgrade()).is_some() { return }
    let playing = job.preview.take().is_some_and(|(id, _)| id == voice.id);
    if playing && preview { cx.notify(); return }
    *job = Job { running: true, owner: Some(owner), note: tr!("Downloading"), ..Default::default() };
    let stop = job.stop.clone();
    let before = view.config.voice.clone();
    let saved = before.piper_binary.clone();
    let worker = cx.background_executor().spawn(async move {
        let path = model(&voice.plan(), &stop).map_err(|_| tr!("Voice download failed. Check your connection and retry"))?;
        let binary = runtime::resolve(&saved, &stop, |pin, path| https::Https::new(&stop, None).ok()?.engine(pin, path))
            .ok_or(tr!("Piper installation failed. Check your connection and free space, then retry."))?;
        Ok::<_, &'static str>((binary, path.to_string_lossy().into_owned()))
    });
    cx.spawn(async move |view, cx| {
        let result = worker.await;
        let _ = view.update(cx, |view, cx| {
            cx.notify();
            let job = cx.default_global::<Job>();
            job.running = false;
            job.note = "";
            if job.stop.is_cancelled() || view.page != Page::Dictation || view.config.voice != before { return }
            let (binary, path) = match result {
                Ok(pair) => pair,
                Err(note) => {
                    job.note = note;
                    job.retry = Some((voice.id, preview));
                    return
                }
            };
            if !preview {
                let mut changes = Pick::PiperVoice(path).changes();
                changes.push(crate::config_edit::Change::Set { table: "voice", key: "piper_binary",
                    value: crate::config_edit::Setting::Text(binary) });
                changes.extend(Pick::PiperDisabled(false).changes());
                changes.extend(Pick::SpeechService(false).changes());
                view.save_voice_changes(changes, cx);
                return
            }
            let selected = config::VoiceConfig { piper_binary: binary, piper_model: path,
                piper_disabled: false, speech_service_enabled: false, ..before };
            let Ok(sample) = crate::voice::sample::play_config(&selected, voice.language(), None) else {
                job.note = tr!("Piper failed. Check the executable and model or select System");
                return
            };
            let task = cx.spawn(async move |view, cx| loop {
                cx.background_executor().timer(std::time::Duration::from_millis(80)).await;
                let result = sample.poll();
                if matches!(result, Ok(false)) { continue }
                let _ = view.update(cx, |_, cx| {
                    let job = cx.default_global::<Job>();
                    job.preview = None;
                    if result.is_err() { job.note = tr!("Piper failed. Check the executable and model or select System"); }
                    cx.notify();
                });
                break
            });
            cx.default_global::<Job>().preview = Some((voice.id, task));
        });
    }).detach();
    cx.notify();
}

pub(super) fn grid(view: &SettingsView, cx: &mut Context<SettingsView>) -> Item {
    let job = cx.default_global::<Job>();
    let (note, retry, playing) = (job.note, job.retry, job.preview.as_ref().map(|(id, _)| *id));
    let theme = view.theme;
    let mut body = div().w_full().flex().flex_col().gap(px(controls::SM)).child(tr!("Voice packs"));
    for voice in catalog::VOICES.iter() {
        let id = SharedString::from(format!("{}-tile", voice.id));
        let active = reply_engine(&view.config.voice) == ReplyEngine::Piper && !view.config.voice.speech_service_enabled
            && std::path::Path::new(&view.config.voice.piper_model).parent().and_then(|p| p.file_name())
                .is_some_and(|key| key == voice.plan().source.key().as_str());
        let again = retry.filter(|(id, _)| *id == voice.id);
        let label = if again.is_some() { tr!("Retry") } else if active { tr!("Active") } else { tr!("Use") };
        let choose = widgets::button(id.clone(), label, Kind::Secondary, theme)
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| start(view, voice, again.is_some_and(|(_, play)| play), cx)));
        let test = SharedString::from(format!("{}-play", voice.id));
        let play = controls::small_button(test.clone(), if playing == Some(voice.id) { assets::STOP } else { assets::PLAY }, theme)
            .tip(if playing == Some(voice.id) { tr!("Stop") } else { tr!("Preview without saving") }, None)
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| start(view, voice, true, cx)));
        body = body.child(div().flex().items_center().gap(px(controls::SM))
            .child(div().min_w_0().flex_1().truncate().child(voice.name))
            .child(named(choose, move || id.to_string())).child(named(play, move || test.to_string())));
    }
    if !note.is_empty() { body = body.child(note); }
    Item::Card { label: tr!("Voice packs"), #[cfg(test)] words: voice_terms_page::ENGINE_WORDS, body: body.into_any_element() }
}
