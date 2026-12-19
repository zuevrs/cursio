//! The card for a Cursio that runs from a disk image, or from another disk: where it runs, which Cursio is installed (path and version, and the copies that are older or doubled), and what the person may do about it:
//! open the installed Cursio, or move this one into Applications.
//!
//! The look is made once, at the start, in the background (`mac_install::standing::look`, then `offer`): only a Mac does it, only a person's own window (`update_check::own_run`), and only where this build stands on an image
//! (`standing::image_app`). Nothing is written by the look, and no program is run. The card is the update card's neighbour: it is drawn in the same place and frame, waits behind a sheet, the overview and a question
//! of a pane, and `Later` puts it away for this run (the next start from the image brings it again, because the app still runs from there).
//!
//! What the buttons do, in the order of how much they can lose:
//! - `Open installed` opens the installed Cursio: this window is saved and quits as `Quit` does (a session server that holds the panes stays), after the helper that opens it has been started (`mac_install::open_again`, or
//!   `bring_forward` where that Cursio runs already, so that its window comes to the front and no second copy is started; both wait for this window to end first, and give up after two minutes, so a quit that the person
//!   declines leaves nothing opened). An app that speaks another language than this window's server is not opened from here: it would end the programs that run, which only the person's own end of the panes does.
//! - `Move to Applications` puts this Cursio where `offer` said (`place::carry_out`): where nothing stands under the name, one press; where an older Cursio of this person's stands, a SECOND card asks by itself whether to replace it,
//!   and only its `Replace` goes on (`Agreed::Replace`). The move can be cancelled while it is made. Whatever stops it (a read-only folder, an app that is open, a stage another window holds, a name taken meanwhile) is said in words
//!   and leaves the image, the installed app and the person's files as they were; `Try again` looks again from the start.
//! - After a move the app is asked who it is, and it is opened in its new place as `Open installed` opens one.

use super::update_notice;
use super::*;
use crate::command_link::shown;
use crate::design::{Tone, card as anatomy};
use crate::mac_install;
use crate::mac_install::offer::{self, Offer, Refusal};
use crate::mac_install::place::{self, Agreed, Placed, Stop};
use crate::mac_install::standing::{self, Bundle, Relation, Standing};
use crate::update_check;
use crate::win_install::says::{self, Language};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What a step that goes on in the background is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Doing {
    /// This Cursio is being moved into Applications; it can be cancelled.
    Moving,
    /// The installed Cursio is being asked its language before it is opened.
    Opening,
}

/// How the card stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// It says where this Cursio runs and what is installed, and asks what to do.
    Ask,
    /// The person chose to replace the Cursio that is installed: the card asks that by itself, and only its own button goes on.
    Confirm,
    Working(Doing),
    /// It did not happen, in words that say why and what is as it was.
    Stopped(Doing, String),
}

/// What the window holds of a Cursio that runs from an image: what was looked at, what is offered, and where the card stands.
pub(super) struct ImageLaunch {
    pub(super) standing: Standing,
    pub(super) offer: Offer,
    pub(super) home: PathBuf,
    /// Cursio's own folder, where the stage of a move is made (`updates/`) and nothing else is written.
    root: PathBuf,
    pub(super) step: Step,
    /// Set by `Cancel` while the move is made.
    cancel: Arc<AtomicBool>,
    /// The move or the open that goes on in the background.
    task: Option<Task<()>>,
    /// Whether a program of the app at a place runs now (`place::app_in_use`): the installed Cursio that runs is brought forward and not started a second time. A function, so that a test says what runs.
    pub(super) runs: fn(&Path) -> bool,
}

impl ImageLaunch {
    pub(super) fn new(standing: Standing, offer: Offer, home: PathBuf, root: PathBuf) -> ImageLaunch {
        ImageLaunch { standing, offer, home, root, step: Step::Ask, cancel: Arc::new(AtomicBool::new(false)), task: None, runs: place::app_in_use }
    }

    /// The line that says what an app is, as a person reads it: where it stands and which version it says, and how it stands to this one when it is an installed app.
    fn line(&self, bundle: &Bundle, installed: bool) -> String {
        let place = shown(&bundle.app, Some(&self.home));
        let version = bundle.version_shown();
        let relation = match standing::relation(bundle, &self.standing.running) {
            _ if !installed => "",
            Relation::Older => tr!("older"),
            Relation::Same => tr!("the same version"),
            Relation::Newer => tr!("newer"),
            Relation::Unknown => tr!("version unclear"),
        };
        match (version.is_empty(), relation.is_empty()) {
            (false, false) => format!("{place}  {version}, {relation}"),
            (false, true) => format!("{place}  {version}"),
            (true, false) => format!("{place}, {relation}"),
            (true, true) => place,
        }
    }
}

/// The words of an app that speaks another language than the window's server: opening it would end what runs.
fn another_language(app: &Path, home: &Path) -> String {
    tr_f!(
        "{app} speaks another version of the session language, so opening it from here would end the programs that run. Quit this window first, or keep working here.",
        app = shown(app, Some(home))
    )
}

impl Workspace {
    /// The window starts: where this build stands on a disk image, the look at what is installed is made in the background and the card is made from it. Anywhere else, and in a window of another computer, a test, a script
    /// or a run of pictures, nothing is looked at (`stage_image_launch` is the way a script puts the card up).
    pub(super) fn image_launch_look(&mut self, cx: &mut Context<Self>) {
        if !cfg!(target_os = "macos") || !update_check::own_run() || self.machine.is_some() {
            return;
        }
        // The update's own folder is told to the notice only when the check starts, which is after this look: it is the folder of the record that is meant.
        let root = update_check::Record::path().parent().map(Path::to_path_buf).unwrap_or_default();
        let Some(app) = std::env::current_exe().ok().and_then(|exe| standing::image_app(&exe, &root)) else { return };
        let home = crate::procinfo::home().unwrap_or_else(crate::os_paths::home_dir);
        let folders = standing::application_folders(&home);
        self.image_launch_start(app, folders, home, root, cx);
    }

    /// The look, in the background, and the card made from it.
    fn image_launch_start(&mut self, app: PathBuf, folders: Vec<PathBuf>, home: PathBuf, root: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let looked = {
                let (home, root) = (home.clone(), root.clone());
                cx.background_executor()
                    .spawn(async move {
                        let found = standing::look(&app, &folders);
                        let offered = offer::offer(&found, &home, &offer::System { root: &root });
                        (found, offered)
                    })
                    .await
            };
            let _ = this.update(cx, |this, cx| {
                let (found, offered) = looked;
                // A card that was pressed meanwhile is not taken from under the person's hand.
                if this.update.image.as_ref().is_none_or(|image| image.step == Step::Ask) {
                    this.update.image = Some(ImageLaunch::new(found, offered, home, root));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A script puts the card up from folders of its own: `dir` holds the app that runs (`Volumes/Cursio/Cursio.app`), and the folders that are looked in (`Applications` and `home/Applications`). The look is the one a start makes,
    /// and what it offers is the real answer about those folders; nothing that is not under `dir` is looked at.
    #[cfg(feature = "offscreen")]
    pub fn stage_image_launch(&mut self, dir: &Path, cx: &mut Context<Self>) {
        let home = dir.join("home");
        let folders = vec![dir.join("Applications"), home.join("Applications")];
        // Cursio's own folder is one of the script's, so that the stage of a move is made under `dir` too.
        let root = dir.join("data");
        self.update.image = None;
        self.image_launch_start(dir.join("Volumes").join("Cursio").join("Cursio.app"), folders, home, root, cx);
    }

    /// `Later` and `Close`: the card is put away for this run, and nothing was changed. A move that is under way is not put away by it: it has `Cancel`.
    pub(super) fn image_launch_later(&mut self, cx: &mut Context<Self>) {
        if self.update.image.as_ref().is_some_and(|image| matches!(image.step, Step::Working(_))) {
            return;
        }
        self.update.image = None;
        cx.notify();
    }

    /// `Move to Applications`: a move where nothing stands under the name goes on; one that replaces an app asks by itself first (`Replace`).
    pub(super) fn image_launch_move(&mut self, cx: &mut Context<Self>) {
        let Some(image) = self.update.image.as_mut().filter(|image| image.step == Step::Ask) else { return };
        match &image.offer.put {
            Ok(plan) if plan.replaces.is_some() => {
                image.step = Step::Confirm;
                cx.notify();
            }
            Ok(_) => self.image_launch_copy(Agreed::Put, cx),
            Err(_) => {}
        }
    }

    /// `Replace`, the answer of the card that asked.
    pub(super) fn image_launch_replace(&mut self, cx: &mut Context<Self>) {
        if self.update.image.as_ref().is_some_and(|image| image.step == Step::Confirm) {
            self.image_launch_copy(Agreed::Replace, cx);
        }
    }

    /// `Cancel`: while the move is made it is stopped (what was begun is taken away, nothing else was touched); on the card that asks to replace, it is the way back to the first card.
    pub(super) fn image_launch_cancel(&mut self, cx: &mut Context<Self>) {
        let Some(image) = self.update.image.as_mut() else { return };
        match image.step {
            Step::Working(Doing::Moving) => image.cancel.store(true, Ordering::SeqCst),
            Step::Confirm => image.step = Step::Ask,
            _ => return,
        }
        cx.notify();
    }

    /// `Try again`: the look is made again from the folders as they are now.
    pub(super) fn image_launch_again(&mut self, cx: &mut Context<Self>) {
        let Some(image) = self.update.image.as_ref().filter(|image| matches!(image.step, Step::Stopped(..))) else { return };
        let (app, folders, home, root) = (image.standing.running.app.clone(), image.standing.folders.clone(), image.home.clone(), image.root.clone());
        self.update.image = None;
        self.image_launch_start(app, folders, home, root, cx);
    }

    /// The move, in the background, with the answers of this Mac; its end is `image_launch_done`.
    fn image_launch_copy(&mut self, agreed: Agreed, cx: &mut Context<Self>) {
        let Some(image) = self.update.image.as_mut() else { return };
        let Ok(plan) = image.offer.put.clone() else { return };
        image.step = Step::Working(Doing::Moving);
        image.cancel = Arc::new(AtomicBool::new(false));
        let (cancel, root, programs) = (image.cancel.clone(), image.root.clone(), self.update.programs.clone());
        image.task = Some(cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    let places = offer::System { root: &root };
                    let out = place::Outside {
                        programs: &programs,
                        root: &root,
                        places: &places,
                        in_use: &place::app_in_use,
                        ours: crate::wire::VERSION,
                        ask: &says::ask,
                        cancel: &cancel,
                        wait: place::STAGE_WAIT,
                    };
                    place::carry_out(&out, &plan, agreed)
                })
                .await;
            let _ = this.update(cx, |this, cx| this.image_launch_done(done, cx));
        }));
        cx.notify();
    }

    /// The move ended: an app that is in place is opened; a cancel goes back to the first card; anything else is said.
    fn image_launch_done(&mut self, done: Result<Placed, Stop>, cx: &mut Context<Self>) {
        let Some(home) = self.update.image.as_ref().map(|image| image.home.clone()) else { return };
        match done {
            Ok(placed) => match placed.checked.language {
                // The app was put in place a moment ago, so it is a new copy that is opened: nothing of it runs.
                Language::Same => self.image_launch_leave(&placed.app, false, cx),
                Language::Another { .. } => self.image_launch_stopped(Doing::Opening, another_language(&placed.app, &home), cx),
            },
            Err(Stop::Cancelled) => {
                if let Some(image) = self.update.image.as_mut() {
                    image.step = Step::Ask;
                }
                cx.notify();
            }
            Err(stop) => self.image_launch_stopped(Doing::Moving, stop.words(Some(&home)), cx),
        }
    }

    fn image_launch_stopped(&mut self, doing: Doing, words: String, cx: &mut Context<Self>) {
        if let Some(image) = self.update.image.as_mut() {
            image.step = Step::Stopped(doing, words);
            cx.notify();
        }
    }

    /// `Open installed`: the app is asked its language first, in the background.
    pub(super) fn image_launch_open(&mut self, cx: &mut Context<Self>) {
        let Some(image) = self.update.image.as_mut().filter(|image| image.step == Step::Ask) else { return };
        let Some(open) = image.offer.open.clone() else { return };
        let Some(program) = standing::program_of(&open.app) else {
            let words = tr_f!("{app} has no program that can be started.", app = shown(&open.app, Some(&image.home)));
            image.step = Step::Stopped(Doing::Opening, words);
            cx.notify();
            return;
        };
        image.step = Step::Working(Doing::Opening);
        let (runs, app) = (image.runs, open.app.clone());
        image.task = Some(cx.spawn(async move |this, cx| {
            // Whether the installed Cursio runs is asked after what it says of its language, as late as the window can: it decides how the helper opens it (`image_launch_leave`).
            let (wire, running) = cx
                .background_executor()
                .spawn(async move {
                    let wire = says::wire_of(&program);
                    (wire, runs(&app))
                })
                .await;
            let _ = this.update(cx, |this, cx| match wire {
                Ok(theirs) if says::compare(theirs, crate::wire::VERSION) == Language::Same => this.image_launch_leave(&open.app, running, cx),
                Ok(_) => {
                    let home = this.update.image.as_ref().map(|image| image.home.clone()).unwrap_or_default();
                    this.image_launch_stopped(Doing::Opening, another_language(&open.app, &home), cx)
                }
                Err(words) => this.image_launch_stopped(Doing::Opening, tr_f!("{app} did not say who it is: {why}", app = open.name(), why = words), cx),
            });
        }));
        cx.notify();
    }

    /// The app that is to be opened has the language of this window's server: the layout is saved so that its window reads what this one leaves, the helper that opens it once this window has ended is started, and this window
    /// quits as `Quit` does (a session server that holds the panes stays, and a window that holds them alone asks first). An app that `running` says runs already is brought to the front by the helper and not started a
    /// second time: its window holds the Threads, and what is typed in them, that the person came back for. Where the helper cannot be started the card says so and this window stays.
    fn image_launch_leave(&mut self, app: &Path, running: bool, cx: &mut Context<Self>) {
        self.save_now(cx);
        let started = if running { mac_install::bring_forward(&self.update.programs, app) } else { mac_install::open_again(&self.update.programs, app) };
        match started {
            Ok(()) => cx.emit(WorkspaceEvent::Quit),
            Err(words) => {
                let home = self.update.image.as_ref().map(|image| image.home.clone()).unwrap_or_default();
                self.image_launch_stopped(Doing::Opening, tr_f!("{app} could not be opened: {why}", app = shown(app, Some(&home)), why = words), cx);
            }
        }
    }

    /// Whether the card may be drawn now: not over the overview or a sheet of the shell, and not while a pane asks the person something.
    fn image_launch_now(&self, cx: &gpui_kit::App) -> bool {
        if self.update.image.is_none() || self.machine.is_some() || self.overview.is_some() || self.update.covered {
            return false;
        }
        let agents = self.agents(cx);
        !self.board_alerts(&agents, cx).urgent()
    }

    /// What a script is told of the card (`describe`): nothing while there is none, else the lines that say what was looked at and what is offered, in the order that the card draws them.
    pub(super) fn describe_image_launch(&self, cx: &gpui_kit::App) -> String {
        let Some(image) = self.update.image.as_ref() else { return String::new() };
        let up = if self.image_launch_now(cx) { "up" } else { "waits" };
        let step = match &image.step {
            Step::Ask => "asks".to_string(),
            Step::Confirm => "asks to replace".to_string(),
            Step::Working(Doing::Moving) => "moves".to_string(),
            Step::Working(Doing::Opening) => "opens".to_string(),
            Step::Stopped(_, words) => ["stopped", words.as_str()].join(": "),
        };
        let mut out = format!("image launch: {step} (card {up})\n");
        out.push_str(&format!("image launch running: {}\n", image.line(&image.standing.running, false)));
        for (at, copy) in image.standing.copies().enumerate() {
            out.push_str(&format!("image launch installed {}: {}\n", at + 1, image.line(copy, true)));
        }
        let open = image.offer.open.as_ref().map_or("none".to_string(), |open| shown(&open.app, Some(&image.home)));
        let put = match &image.offer.put {
            Ok(plan) => format!("{} ({})", shown(&plan.target, Some(&image.home)), if plan.replaces.is_some() { "replaces" } else { "new" }),
            Err(refusal) => ["none".to_string(), refusal.words(Some(&image.home))].join(": "),
        };
        out.push_str(&format!("image launch offers: open {open}; put {put}\n"));
        out
    }

    /// The card, in the place and the frame of the update card (`update_notice`): under the bar at the right, one margin from the edge, the same width, with the same head and foot.
    pub(super) fn render_image_launch(&mut self, size: (f32, f32), _window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.image_launch_now(cx) {
            return None;
        }
        let image = self.update.image.as_ref()?;
        let theme = self.theme;
        let wide = (size.0 - 2.0 * INSET).max(0.0);
        let button = |id: &'static str, label: &'static str, kind: widgets::Kind, press: fn(&mut Workspace, &mut Context<Workspace>)| -> gpui_kit::AnyElement {
            probe::named(
                widgets::button(id, label, kind, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    press(this, cx);
                })),
                move || id.to_string(),
            )
            .into_any_element()
        };
        let line = |text: String, ink| anatomy::sub(ink).child(SharedString::from(text));
        let fact = |label: &'static str, lines: Vec<gpui_kit::Div>| anatomy::fact(anatomy::label(&theme, label), div().flex().flex_col().children(lines)).into_any_element();
        let (head, lines, foot): (&'static str, Vec<gpui_kit::AnyElement>, Vec<gpui_kit::AnyElement>) = match &image.step {
            Step::Ask => {
                let installed: Vec<gpui_kit::Div> = image.standing.copies().map(|copy| line(image.line(copy, true), theme.text_dim)).collect();
                let installed = if installed.is_empty() { vec![line(tr!("None found in Applications").to_string(), theme.text_dim)] } else { installed };
                let mut lines = vec![
                    fact(tr!("Running"), vec![line(image.line(&image.standing.running, false), theme.text_dim)]),
                    fact(tr!("Installed"), installed),
                ];
                if let Err(refusal) = &image.offer.put {
                    let ink = if matches!(refusal, Refusal::NothingToPut) { theme.text_dim } else { theme.warn };
                    lines.push(line(refusal.words(Some(&image.home)), ink).into_any_element());
                }
                let mut foot = vec![button("image-launch-later", tr!("Later"), widgets::Kind::Quiet, |this, cx| this.image_launch_later(cx))];
                if image.offer.open.is_some() {
                    foot.push(button("image-launch-open", tr!("Open installed"), widgets::Kind::Secondary, |this, cx| this.image_launch_open(cx)));
                }
                if let Ok(plan) = &image.offer.put {
                    let label = if plan.replaces.is_some() { tr!("Replace…") } else { tr!("Move to Applications") };
                    foot.push(button("image-launch-move", label, widgets::Kind::Primary, |this, cx| this.image_launch_move(cx)));
                }
                (tr!("Cursio is not running from Applications"), lines, foot)
            }
            Step::Confirm => {
                let (old, new, target) = match &image.offer.put {
                    Ok(plan) => (plan.replaces.as_ref().map(Bundle::version_shown).unwrap_or_default(), plan.source.version_shown(), shown(&plan.target, Some(&image.home))),
                    Err(_) => (String::new(), String::new(), String::new()),
                };
                let words = tr_f!("{app} {old} is replaced by this Cursio {new}. The old one is kept, to go back to, until the next update.", app = target, old = old, new = new);
                (
                    tr!("Replace the installed Cursio?"),
                    vec![line(words, theme.text_dim).into_any_element()],
                    vec![
                        button("image-launch-cancel", tr!("Cancel"), widgets::Kind::Quiet, |this, cx| this.image_launch_cancel(cx)),
                        button("image-launch-replace", tr!("Replace"), widgets::Kind::Primary, |this, cx| this.image_launch_replace(cx)),
                    ],
                )
            }
            Step::Working(Doing::Moving) => {
                let folder = image.offer.put.as_ref().ok().and_then(|plan| plan.target.parent().map(|folder| shown(folder, Some(&image.home)))).unwrap_or_default();
                (
                    tr!("Moving Cursio"),
                    vec![line(tr_f!("Into {folder}. Keep this window open.", folder = folder), theme.text_dim).into_any_element()],
                    vec![button("image-launch-cancel", tr!("Cancel"), widgets::Kind::Quiet, |this, cx| this.image_launch_cancel(cx))],
                )
            }
            Step::Working(Doing::Opening) => (tr!("Opening Cursio"), vec![line(tr!("This window quits when the other one is ready.").to_string(), theme.text_dim).into_any_element()], Vec::new()),
            Step::Stopped(doing, words) => (
                if *doing == Doing::Moving { tr!("Cursio was not moved") } else { tr!("Cursio was not opened") },
                vec![line(words.clone(), theme.warn).into_any_element()],
                vec![
                    button("image-launch-close", tr!("Close"), widgets::Kind::Quiet, |this, cx| this.image_launch_later(cx)),
                    button("image-launch-again", tr!("Try again"), widgets::Kind::Secondary, |this, cx| this.image_launch_again(cx)),
                ],
            ),
        };
        let foot = if foot.len() > 2 { anatomy::foot_column(foot) } else { anatomy::foot(foot) };
        Some(controls::mount(
            probe::named(
                self.hung_from_the_bar(anatomy::frame(&theme, Tone::Floating).absolute())
                    .right(px(INSET))
                    .w(px(wide.min(update_notice::CARD_WIDTH)))
                    .p(px(anatomy::PAD))
                    .gap(px(anatomy::GAP))
                    // A press on the card is not a press on the pane under it.
                    .occlude()
                    .child(anatomy::head(&theme, head, std::iter::empty::<gpui_kit::Div>()))
                    .children(lines)
                    .child(foot),
                || "image-launch-card".to_string(),
            ),
            "image-launch-card",
        ))
    }
}
