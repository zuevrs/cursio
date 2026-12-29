//! The recognizer that runs on this computer, in the Dictation page: the choice of it, and the model it needs, with what the model costs told before a byte of it is fetched.
//!
//! The group is drawn only where `ready::readiness` says there is something to offer, or the person has chosen it already, or a model is on the disk that can be taken away. Where the system's
//! recognizer is enough there is no second recognizer to see: today that is everywhere, since no engine program is staged (`pins::program`). The choice is one row, `Recognizer`, and the model
//! one more, `Speech model`. A download is a button that a person presses: a page that is merely opened fetches nothing, and a failure is never tried again by itself. A line says how things
//! stand in words (`says`), and the one button that goes with it is the thing to do about it.
//!
//! What the page asks of the computer is `Env`, so that a test gives it a folder, a kind of computer and a road that serves a made-up model, and shows the whole of it with nothing fetched.

use super::*;
use crate::config::VoiceRecognizer;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use crate::speech::local::{
    cancel::Cancel,
    catalogue::{self, Platform, System},
    disk, live,
    fetch::{self, Event, Outcome, Transport},
    pins::{self, Model},
    ready::{self, Look, Microphone, Need, ProgramLook, Readiness},
    says::{self, Fix, Said},
    store::{NotRemoved, Removed, Standing, Store},
};
use futures::StreamExt as _;
use futures::channel::mpsc::unbounded;

/// The title of the group, the line under it, and the words that find it in a search. The line names the model, who made it and under which terms it is had, where it is offered.
pub(super) const TITLE: &str = tr_const!("Offline speech");
const ABOUT: &str = tr_const!("NVIDIA Parakeet TDT 0.6B v3, CC BY 4.0. It runs on this computer and sends nothing");
/// The row that chooses the recognizer, and what it says of where the voice goes.
const RECOGNIZER_TITLE: &str = tr_const!("Recognizer");
const RECOGNIZER_ABOUT: &str = tr_const!("On this computer your voice is never sent; the system's may be");
const RECOGNIZER_WORDS: &str = "recognizer recognition engine speech offline local private on this computer system online parakeet";
/// The two choices of the recognizer, as the window says them.
const SYSTEM_WORD: &str = tr_const!("System");
const LOCAL_WORD: &str = tr_const!("This computer");
/// The row of the model: how it stands, and the button that goes with that.
const MODEL_TITLE: &str = tr_const!("Speech model");
const MODEL_WORDS: &str = "speech model download parakeet size disk space remove delete resume cancel check verify offline";

/// What the page asks of the computer. The page holds one; a test puts its own in.
#[derive(Clone)]
pub(super) struct Env {
    pub platform: Platform,
    /// What the system's own recognizer has for the language with no network. Unknown until the system says, which is the Windows integration's to supply; while it is unknown nothing is
    /// offered and only a choice that a person made is kept.
    pub system: System,
    pub store: Store,
    /// The language that the system is set to, which a language of `auto` or none goes by; none where the system does not say.
    pub system_language: Option<String>,
    /// The folder of Cursio's own program, where the engine program is looked for.
    pub exe_dir: Option<PathBuf>,
    pub model: Model,
    /// What a look at the program says, where a test is to say it itself; none looks at the disk.
    pub program: Option<ProgramLook>,
    /// The room at a place.
    pub free: Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>,
    /// A new road for each download.
    pub road: Arc<dyn Fn() -> Box<dyn Transport + Send> + Send + Sync>,
}

impl Env {
    /// This computer.
    pub(super) fn real() -> Env {
        Env {
            platform: Platform::this(),
            system: System::Unknown,
            store: Store::new(crate::config::data_dir().join("speech")),
            system_language: crate::host::system_languages().into_iter().next(),
            exe_dir: std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)),
            model: pins::MODEL,
            program: None,
            free: Arc::new(|place| disk::free_bytes(place)),
            road: Arc::new(|| Box::new(fetch::Curl::new(crate::agents::on_path("curl")))),
        }
    }

    fn program_look(&self) -> ProgramLook {
        self.program.unwrap_or_else(|| {
            let path = self.exe_dir.as_deref().and_then(|dir| pins::program_path(dir, self.platform));
            ready::look_program(self.platform, path.as_deref())
        })
    }
}

/// What was read from the computer for a drawing, and is read again after anything that may have changed it.
#[derive(Clone, Debug)]
struct Seen {
    standing: Standing,
    free: Option<u64>,
    program: ProgramLook,
}

/// What a background piece of work tells the page.
enum Told {
    Event(Event),
    Over(Outcome),
    Removed(Result<Removed, NotRemoved>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doing {
    Fetching,
    Checking,
    Removing,
}

/// The work that goes on: a download with its check, or a removal. Letting go of it stops it (what was fetched is kept for a press of `Resume`).
struct Job {
    stop: Cancel,
    doing: Doing,
    /// The bytes that are on the disk for the model, and the bytes of them that were checked.
    have: u64,
    /// The two tasks are held so that letting go of the job ends them.
    _reading: Task<()>,
    _working: Task<()>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

/// What the page holds of the recognizer on this computer while it is open.
#[derive(Default)]
pub(super) struct State {
    env: RefCell<Option<Env>>,
    seen: RefCell<Option<Seen>>,
    job: Option<Job>,
    /// How the last piece of work ended, when it did not end well, until the next press or the window is in front again.
    note: Option<Said>,
}

impl State {
    /// A page that asks the computer given here and not the real one.
    #[cfg(test)]
    pub(super) fn with(env: Env) -> State {
        State { env: RefCell::new(Some(env)), ..State::default() }
    }
}

/// What the row of the model says, and the buttons that go with it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Plan {
    line: String,
    /// The line says that something is the matter, not how things stand.
    trouble: bool,
    buttons: Vec<Press>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Download,
    Resume,
    Retry,
    Cancel,
    Remove,
    Check,
    Again,
}

impl Press {
    /// The name that a script presses it by.
    fn id(self) -> &'static str {
        match self {
            Press::Download => "speech-model-download",
            Press::Resume => "speech-model-resume",
            Press::Retry => "speech-model-retry",
            Press::Cancel => "speech-model-cancel",
            Press::Remove => "speech-model-remove",
            Press::Check => "speech-model-check",
            Press::Again => "speech-model-again",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Press::Download => tr!("Download speech model"),
            Press::Resume => tr!("Resume"),
            Press::Retry => tr!("Retry"),
            Press::Cancel => tr!("Cancel"),
            Press::Remove => tr!("Remove"),
            Press::Check => tr!("Check"),
            Press::Again => tr!("Check again"),
        }
    }

    /// The one thing to do about a line, as a button; where the thing is done elsewhere (another row, another window) there is none.
    fn for_fix(fix: Fix, have: u64) -> Vec<Press> {
        match fix {
            Fix::Download if have > 0 => vec![Press::Resume],
            Fix::Download => vec![Press::Download],
            Fix::Retry => vec![Press::Retry],
            Fix::RemoveAndDownload => vec![Press::Remove],
            Fix::Verify => vec![Press::Check],
            Fix::FreeSpace | Fix::TryAgain => vec![Press::Again],
            Fix::ChooseLanguage | Fix::UseSystem | Fix::Reinstall | Fix::AllowMicrophone | Fix::ConnectMicrophone | Fix::Nothing => Vec::new(),
        }
    }
}

/// Everything that the row of the model is made from.
struct View<'a> {
    readiness: &'a Readiness,
    standing: &'a Standing,
    model: &'a Model,
    /// The language as a person names it.
    language: &'a str,
    job: Option<(Doing, u64)>,
    note: Option<&'a Said>,
}

/// The line and the buttons for how things stand.
fn plan(view: &View) -> Plan {
    let model = view.model;
    let calm = |line: String, buttons: Vec<Press>| Plan { line, trouble: false, buttons };
    let matter = |line: String, buttons: Vec<Press>| Plan { line, trouble: true, buttons };
    if let Some((doing, have)) = view.job {
        return match doing {
            Doing::Fetching => calm(tr_f!("Downloading {have} of {size}", have = says::size(have), size = says::size(model.bytes)), vec![Press::Cancel]),
            Doing::Checking => calm(tr!("Checking the file").to_string(), vec![Press::Cancel]),
            Doing::Removing => calm(tr!("Removing the model").to_string(), Vec::new()),
        };
    }
    // A bad download discards its part. A failed check leaves the owner's
    // file in place, where Retry would just check the same bytes forever.
    if view.note.is_some_and(|note| note.fix == Fix::Retry)
        && matches!(view.standing, Standing::Unverified | Standing::Damaged(_))
    {
        let said = says::need(&Need::Damaged, view.language);
        return matter(said.line, Press::for_fix(said.fix, 0));
    }
    if let Some(note) = view.note {
        let have = if let Standing::Partial { have } = view.standing { *have } else { 0 };
        return matter(note.line.clone(), Press::for_fix(note.fix, have));
    }
    let installed = || calm(tr_f!("Installed \u{b7} {size}", size = says::size(model.bytes)), vec![Press::Remove]);
    match view.readiness {
        Readiness::Ready => installed(),
        Readiness::Needs(Need::Download { bytes, have: 0, free }) => calm(says::facts(view.language, *bytes, *free), vec![Press::Download]),
        Readiness::Needs(need) => {
            let said = says::need(need, view.language);
            let have = if let Need::Download { have, .. } = need { *have } else { 0 };
            // A model that is there and is the matter (damaged, not checked) is the one thing that a press can take away.
            let buttons = Press::for_fix(said.fix, have);
            let is_download = matches!(need, Need::Download { .. });
            Plan { line: said.line, trouble: !is_download, buttons }
        }
        // Not offered and not chosen: a model that is on the disk is still the person's to take away.
        Readiness::Hidden(_) => match view.standing {
            Standing::Installed => installed(),
            Standing::Partial { have } => calm(tr_f!("Stopped at {have} of {size}", have = says::size(*have), size = says::size(model.bytes)), vec![Press::Remove]),
            Standing::Unverified | Standing::Damaged(_) => matter(tr!("A file of the model is there that cannot be used").to_string(), vec![Press::Remove]),
            Standing::Unreadable(why) => matter(tr_f!("The model file cannot be read: {why}", why = why), vec![Press::Again]),
            Standing::Absent => calm(String::new(), Vec::new()),
        },
    }
}

/// The language as a person names it: the word that the row `Language` gives it, or the code as it was written.
fn language_name(code: &str) -> String {
    if code.trim().is_empty() {
        return tr!("System").to_string();
    }
    LANGUAGES.iter().find(|(_, known)| *known == code).map(|(label, _)| tr!(*label).to_string()).unwrap_or_else(|| code.to_string())
}

/// The rows of the search that go with the group.
pub(super) fn searchable() -> [(&'static str, String, &'static str, Option<&'static str>); 2] {
    [(tr!(RECOGNIZER_TITLE), tr!(RECOGNIZER_ABOUT).to_string(), RECOGNIZER_WORDS, None), (tr!(MODEL_TITLE), String::new(), MODEL_WORDS, None)]
}

impl SettingsView {
    /// What the page asks of the computer: this computer's, read once, or the stand-in that a test put in.
    fn local_env(&self) -> Env {
        self.local_speech.env.borrow_mut().get_or_insert_with(Env::real).clone()
    }

    /// The language that the recognizer is asked for: the setting, and for `auto` or none the system's own. The second try at a kept sound asks the same (`catalogue::asked_language`).
    fn local_language(&self, env: &Env) -> String {
        catalogue::asked_language(&self.config.voice.language, || env.system_language.clone())
    }

    /// What the computer says, read at the first drawing and again after what may have changed it.
    fn local_seen(&self, env: &Env) -> Seen {
        self.local_speech
            .seen
            .borrow_mut()
            .get_or_insert_with(|| Seen {
                standing: env.store.standing(&env.model),
                free: (env.free)(&env.store.dir(&env.model)),
                program: env.program_look(),
            })
            .clone()
    }

    /// The window is in front again, or something was done: what the computer says is read again at the next frame, and what an earlier piece of work could not do is forgotten.
    pub(super) fn local_look(&mut self, cx: &mut Context<Self>) {
        self.local_speech.seen.replace(None);
        if self.local_speech.job.is_none() && self.local_speech.note.take().is_some() {
            cx.notify();
        }
    }

    fn local_readiness(&self, env: &Env, seen: &Seen) -> Readiness {
        let language = self.local_language(env);
        ready::readiness(&Look {
            platform: env.platform,
            language: &language,
            system: env.system,
            program: seen.program,
            model: &env.model,
            standing: &seen.standing,
            free: seen.free,
            microphone: Microphone::Unknown,
            wants_local: self.config.voice.recognizer == VoiceRecognizer::Local,
        })
    }

    /// Whether the group is drawn: the search lists its rows only then.
    pub(super) fn local_speech_shown(&self) -> bool {
        let env = self.local_env();
        let seen = self.local_seen(&env);
        let readiness = self.local_readiness(&env, &seen);
        !matches!(readiness, Readiness::Hidden(_)) || !matches!(seen.standing, Standing::Absent)
    }

    /// What the row of the model says now, and its buttons.
    fn local_plan(&self, env: &Env, seen: &Seen, readiness: &Readiness) -> Plan {
        let language = language_name(&self.local_language(env));
        let job = self.local_speech.job.as_ref().map(|job| (job.doing, job.have));
        plan(&View { readiness, standing: &seen.standing, model: &env.model, language: &language, job, note: self.local_speech.note.as_ref() })
    }

    /// The line of the row of the model, as a person reads it, for a test.
    #[cfg(test)]
    pub(super) fn local_model_line(&self) -> String {
        let env = self.local_env();
        let seen = self.local_seen(&env);
        let readiness = self.local_readiness(&env, &seen);
        self.local_plan(&env, &seen, &readiness).line
    }

    /// The group: its heading, the line under it, the choice of the recognizer and the model. Nothing where nothing is offered, chosen or on the disk.
    pub(super) fn local_speech_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let env = self.local_env();
        let seen = self.local_seen(&env);
        let readiness = self.local_readiness(&env, &seen);
        let hidden = matches!(readiness, Readiness::Hidden(_));
        if hidden && matches!(seen.standing, Standing::Absent) {
            return Vec::new();
        }
        let plan = self.local_plan(&env, &seen, &readiness);
        let ink = if plan.trouble { self.theme.warn } else { self.theme.text_dim };
        let mut items = vec![Item::Heading(tr!(TITLE)), Item::About(tr!(ABOUT))];
        if !hidden {
            let voice = &self.config.voice;
            let kinds = self.segments_said(
                "voice-recognizer",
                &[(SYSTEM_WORD, VoiceRecognizer::System), (LOCAL_WORD, VoiceRecognizer::Local)],
                voice.recognizer,
                Pick::DictationRecognizer,
                cx,
            );
            // What a choice means for the voice is read, not rested on: the line is drawn under the name.
            items.push(self.calm_drawn(tr!(RECOGNIZER_TITLE), Some((tr!(RECOGNIZER_ABOUT).to_string(), self.theme.text_dim)), RECOGNIZER_WORDS, kinds));
        }
        let buttons = plan.buttons.iter().map(|press| self.local_button(*press, cx)).collect::<Vec<_>>();
        let progress = self.local_speech.job.as_ref().filter(|job| job.doing != Doing::Removing).map(|job| {
            let fraction = job.have.min(env.model.bytes) as f32 / env.model.bytes.max(1) as f32;
            let fill = div().h_full().w(gpui_kit::relative(fraction)).bg(self.theme.accent);
            let track = div().w(px(controls::ROW * 3.0)).h(px(crate::progress::THICK)).bg(self.theme.card_border).child(fill);
            named(track, || "speech-model-progress".into())
        });
        let control = div().flex().flex_row().items_center().gap(px(controls::XS)).children(progress).children(buttons);
        items.push(self.calm_drawn(tr!(MODEL_TITLE), Some((plan.line, ink)), MODEL_WORDS, control));
        items.push(Item::Break);
        items
    }

    fn local_button(&self, press: Press, cx: &mut Context<Self>) -> AnyElement {
        let kind = if matches!(press, Press::Download | Press::Resume) { Kind::Primary } else { Kind::Secondary };
        named(
            widgets::button(press.id(), press.label(), kind, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.local_pressed(press, cx))),
            move || press.id().to_string(),
        )
        .into_any_element()
    }

    fn local_pressed(&mut self, press: Press, cx: &mut Context<Self>) {
        match press {
            Press::Cancel => self.local_cancel(cx),
            Press::Remove => self.local_remove(cx),
            Press::Again => self.local_look(cx),
            Press::Check => self.local_download(true, cx),
            Press::Download | Press::Resume | Press::Retry => self.local_download(false, cx),
        }
        cx.notify();
    }

    fn local_cancel(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = &self.local_speech.job
            && job.doing != Doing::Removing
        {
            job.stop.cancel();
        }
        cx.notify();
    }

    /// Check only the existing file, even if it changes while the worker is queued.
    fn local_download(&mut self, check_only: bool, cx: &mut Context<Self>) {
        if self.local_speech.job.is_some() {
            return;
        }
        let env = self.local_env();
        let stop = Cancel::new();
        let idle = self.config.voice.model_idle_seconds;
        let (tell, mut heard) = unbounded::<Told>();
        let working = {
            let (env, stop, tell) = (env.clone(), stop.clone(), tell.clone());
            cx.background_executor().spawn(async move {
                let now = crate::tabs::unix_now();
                let mut progress = |event| {
                    let _ = tell.unbounded_send(Told::Event(event));
                };
                let outcome = if check_only {
                    fetch::check(&env.store, &env.model, now, &mut progress, &stop)
                } else {
                    let mut road = (env.road)();
                    fetch::run(&env.store, &env.model, &mut *road, &*env.free, now, &mut progress, &stop)
                };
                outcome.prewarm_if_verified(idle, live::prewarm);
                let _ = tell.unbounded_send(Told::Over(outcome));
            })
        };
        drop(tell);
        let reading = cx.spawn(async move |this, cx| {
            while let Some(news) = heard.next().await {
                let over = matches!(news, Told::Over(_));
                if this.update(cx, |this, cx| this.local_told(news, cx)).is_err() || over {
                    return;
                }
            }
        });
        let have = env.store.standing(&env.model);
        let from = if let Standing::Partial { have } = have { have } else { 0 };
        self.local_speech.note = None;
        let doing = if check_only { Doing::Checking } else { Doing::Fetching };
        self.local_speech.job = Some(Job { stop, doing, have: from, _reading: reading, _working: working });
    }

    fn local_remove(&mut self, cx: &mut Context<Self>) {
        if self.local_speech.job.is_some() {
            return;
        }
        let env = self.local_env();
        let (tell, mut heard) = unbounded::<Told>();
        let working = {
            let (env, tell) = (env.clone(), tell.clone());
            cx.background_executor().spawn(async move {
                let _ = tell.unbounded_send(Told::Removed(env.store.remove(&env.model)));
            })
        };
        drop(tell);
        let reading = cx.spawn(async move |this, cx| {
            if let Some(news) = heard.next().await {
                let _ = this.update(cx, |this, cx| this.local_told(news, cx));
            }
        });
        self.local_speech.note = None;
        self.local_speech.job = Some(Job { stop: Cancel::new(), doing: Doing::Removing, have: 0, _reading: reading, _working: working });
    }

    /// What the work said.
    fn local_told(&mut self, news: Told, cx: &mut Context<Self>) {
        match news {
            Told::Event(event) => {
                if let Some(job) = self.local_speech.job.as_mut() {
                    match event {
                        Event::Fetching { from } => {
                            job.doing = Doing::Fetching;
                            job.have = from;
                        }
                        Event::Fetched { have } => job.have = have,
                        Event::Checking { read } => {
                            job.doing = Doing::Checking;
                            job.have = read;
                        }
                    }
                }
            }
            Told::Over(outcome) => {
                self.local_speech.job = None;
                self.local_speech.note = says::download(&outcome);
                self.local_speech.seen.replace(None);
            }
            Told::Removed(done) => {
                self.local_speech.job = None;
                if done.is_ok() { live::invalidate(); }
                self.local_speech.note = done.err().map(|why| says::not_removed(&why));
                self.local_speech.seen.replace(None);
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::local::catalogue::Held;
    use crate::speech::local::verify::Wrong;

    const MODEL: Model = pins::MODEL;

    fn view<'a>(readiness: &'a Readiness, standing: &'a Standing) -> View<'a> {
        View { readiness, standing, model: &MODEL, language: "Russian", job: None, note: None }
    }

    fn needs(need: Need) -> Readiness {
        Readiness::Needs(need)
    }

    #[test]
    fn a_model_that_is_not_there_is_offered_with_its_language_size_and_the_room_before_a_press() {
        let readiness = needs(Need::Download { bytes: MODEL.bytes, have: 0, free: Some(128_000_000_000) });
        let plan = plan(&view(&readiness, &Standing::Absent));
        assert_eq!(plan.buttons, [Press::Download]);
        assert!(!plan.trouble);
        for fact in ["Russian", "740 MB", "128 GB free"] {
            assert!(plan.line.contains(fact), "{fact} is told before anything is fetched: {}", plan.line);
        }
        let unknown = needs(Need::Download { bytes: MODEL.bytes, have: 0, free: None });
        let line = plan_of(&unknown, &Standing::Absent).line;
        assert!(line.contains("Russian") && line.contains("740 MB") && !line.contains("free"), "room that cannot be told is not told: {line}");
    }

    fn plan_of(readiness: &Readiness, standing: &Standing) -> Plan {
        plan(&view(readiness, standing))
    }

    #[test]
    fn a_download_that_stopped_part_way_goes_on_by_a_press_and_says_where_it_is() {
        let readiness = needs(Need::Download { bytes: MODEL.bytes, have: 300_000_000, free: Some(128_000_000_000) });
        let plan = plan_of(&readiness, &Standing::Partial { have: 300_000_000 });
        assert_eq!(plan.buttons, [Press::Resume]);
        assert!(plan.line.contains("300 MB") && plan.line.contains("740 MB"), "{}", plan.line);
    }

    #[test]
    fn work_that_goes_on_has_the_one_button_that_stops_it() {
        let readiness = needs(Need::Download { bytes: MODEL.bytes, have: 0, free: None });
        let fetching = plan(&View { job: Some((Doing::Fetching, 250_000_000)), ..view(&readiness, &Standing::Absent) });
        assert_eq!(fetching.buttons, [Press::Cancel]);
        assert!(fetching.line.contains("250 MB") && fetching.line.contains("740 MB"), "{}", fetching.line);
        let checking = plan(&View { job: Some((Doing::Checking, MODEL.bytes)), ..view(&readiness, &Standing::Absent) });
        assert_eq!(checking.buttons, [Press::Cancel]);
        let removing = plan(&View { job: Some((Doing::Removing, 0)), ..view(&readiness, &Standing::Installed) });
        assert!(removing.buttons.is_empty(), "a removal is over before a press could end it");
    }

    #[test]
    fn a_model_that_is_in_place_can_be_taken_away_and_nothing_else_is_offered() {
        let plan = plan_of(&Readiness::Ready, &Standing::Installed);
        assert_eq!(plan.buttons, [Press::Remove]);
        assert!(plan.line.contains("740 MB"), "{}", plan.line);
        assert!(!plan.trouble);
    }

    #[test]
    fn what_is_the_matter_with_the_model_is_told_with_the_one_thing_to_do() {
        let damaged = plan_of(&needs(Need::Damaged), &Standing::Damaged(Wrong::Size { want: 2, got: 1 }));
        assert_eq!((damaged.buttons.clone(), damaged.trouble), (vec![Press::Remove], true));
        let verify = plan_of(&needs(Need::Verify), &Standing::Unverified);
        assert_eq!(verify.buttons, [Press::Check]);
        let room = plan_of(&needs(Need::NoRoom { need: MODEL.bytes, free: 100_000_000 }), &Standing::Absent);
        assert_eq!(room.buttons, [Press::Again]);
        assert!(room.line.contains("740 MB") && room.line.contains("100 MB"), "{}", room.line);
        for need in [Need::ProgramMissing, Need::ProgramWrong, Need::LanguageNotTaken, Need::NotOffered(Held::NoResult)] {
            let plan = plan_of(&needs(need.clone()), &Standing::Absent);
            assert!(plan.buttons.is_empty() && plan.trouble, "{need:?} is mended elsewhere, and a button here would do nothing");
        }
    }

    #[test]
    fn failed_verification_offers_explicit_removal_before_a_fresh_download() {
        let readiness = needs(Need::Verify);
        let note = says::download(&Outcome::Damaged(Wrong::Size { want: 2, got: 1 })).unwrap();
        let failed = plan(&View { note: Some(&note), ..view(&readiness, &Standing::Unverified) });
        assert_eq!(failed.buttons, [Press::Remove]);
        let absent = needs(Need::Download { bytes: MODEL.bytes, have: 0, free: None });
        assert_eq!(plan_of(&absent, &Standing::Absent).buttons, [Press::Download]);
    }

    #[test]
    fn a_failed_download_is_told_in_its_own_words_and_goes_on_by_a_press_on_retry() {
        let readiness = needs(Need::Download { bytes: MODEL.bytes, have: 5, free: None });
        let note = says::download(&Outcome::Failed { fault: fetch::Fault::Road("no network".into()), kept: 5 }).expect("words");
        let plan = plan(&View { note: Some(&note), ..view(&readiness, &Standing::Partial { have: 5 }) });
        assert_eq!(plan.buttons, [Press::Retry]);
        assert!(plan.trouble && plan.line.contains("no network"), "{}", plan.line);
    }

    #[test]
    fn a_model_that_is_on_the_disk_where_nothing_is_offered_can_still_be_taken_away() {
        let hidden = Readiness::Hidden(Held::NotStaged);
        assert_eq!(plan_of(&hidden, &Standing::Installed).buttons, [Press::Remove]);
        assert_eq!(plan_of(&hidden, &Standing::Partial { have: 10 }).buttons, [Press::Remove]);
        assert_eq!(plan_of(&hidden, &Standing::Damaged(Wrong::Size { want: 2, got: 1 })).buttons, [Press::Remove]);
        assert!(plan_of(&hidden, &Standing::Absent).buttons.is_empty());
    }

    #[test]
    fn every_button_has_its_own_name_and_word() {
        let all = [Press::Download, Press::Resume, Press::Retry, Press::Cancel, Press::Remove, Press::Check, Press::Again];
        let mut ids: Vec<&str> = all.iter().map(|press| press.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
        assert!(all.iter().all(|press| !press.label().is_empty()));
    }

    #[test]
    fn the_line_under_the_group_names_the_model_that_is_pinned() {
        let line = tr!(ABOUT);
        assert!(line.contains(MODEL.name) && line.contains(MODEL.licence) && line.contains(MODEL.credit), "the credit and the terms are the ones that were pinned: {line}");
    }

    #[test]
    fn the_language_is_named_as_the_row_of_the_language_names_it() {
        assert_eq!(language_name("ru-RU"), "\u{420}\u{443}\u{441}\u{441}\u{43a}\u{438}\u{439}");
        assert_eq!(language_name("en-US"), "English");
        assert_eq!(language_name(""), "System");
        assert_eq!(language_name("de-DE"), "de-DE");
    }
}
