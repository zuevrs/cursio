//! The window's side of a key that runs a program of the person's own (k3 of `build184`; `keymap/scripts.rs` is what the file says and
//! `keymap/scripts_run.rs` the run itself). A key of `[[key_run]]` reaches the window as the action `RunKeyScript`, with the entry's place in the list.
//!
//! THE FIRST RUN OF EACH COMMAND LINE ASKS ONCE, in a small sheet that names the program (the line as the file has it), the folder it will run in and the
//! key and the place: Return does not answer it (a press that was meant for the pane must never run a program), Esc and a click away are `Not now`, and
//! `Run` is the one yes. The yes is kept for the text of the line, in `State::key_runs_allowed` and never in the config: an entry that is changed to say
//! another line asks again, and the same line under two entries asks once. `Not now` is not kept, so the next press asks again.
//!
//! What runs, runs where the entry says. `background` is out of sight, off the window's thread, and its end is told only when it went wrong, in ONE quiet
//! line at the foot with the first line the program said on its error output. `pane` is a NEW pane beside the one that had the keyboard that runs the
//! program itself, as its own process (it closes when the program ends, as a pane does, and one that fails at once leaves its words on the screen:
//! `pane_exited`), so a program with a screen of its own can be used there; `new-terminal` is a NEW tab whose shell is typed the line, so that what it
//! prints stays to be read. Nothing is ever typed into a pane that was there. A window of another Computer runs nothing: the key is of this Mac's
//! programs and says so.

use super::*;
use crate::design::{self, Tone, card as anatomy};
use crate::keymap::scripts::{self, Script};
use crate::keymap::scripts_run::{self, Job, Outcome};
use crate::keymap::{live, modes};
use crate::config::key_runs::Place;

/// How wide the sheet is: kept inside the window by the room of its margins.
const CARD_WIDTH: f32 = 380.0;

/// The most command lines that are remembered as allowed: the oldest go first. More than a person writes in one file.
const ALLOWED_MOST: usize = 128;

/// The question that is open.
struct Ask {
    script: Script,
    /// The folder it would run in; none where no pane has one.
    folder: Option<PathBuf>,
    /// The pane that had the keyboard when the key was pressed.
    pane: Option<PaneId>,
    /// What has the keyboard while the question is open, so that a key that comes is not typed into the pane under it.
    focus: FocusHandle,
}

/// What the window keeps of its keys that run programs.
#[derive(Default)]
pub(super) struct Here {
    /// The command lines that were said yes to, oldest first, as the files had them.
    allowed: Vec<String>,
    ask: Option<Ask>,
}

impl Here {
    /// What a layout kept: the lines that were allowed. More than `ALLOWED_MOST`, or a line that is there twice, is cut as it is read.
    pub(super) fn from_state(lines: &[String]) -> Here {
        let mut here = Here::default();
        for line in lines {
            here.allow(line);
        }
        here
    }

    /// The lines as they are written down: the order they were allowed in.
    pub(super) fn saved(&self) -> Vec<String> {
        self.allowed.clone()
    }

    /// Whether this line was said yes to.
    pub(super) fn is_allowed(&self, line: &str) -> bool {
        self.allowed.iter().any(|known| known == line)
    }

    /// Says yes to a line. True when it was not allowed before.
    pub(super) fn allow(&mut self, line: &str) -> bool {
        if self.is_allowed(line) {
            return false;
        }
        self.allowed.push(line.to_string());
        let over = self.allowed.len().saturating_sub(ALLOWED_MOST);
        self.allowed.drain(..over);
        true
    }

    /// Takes back every yes (`Forget saved answers`): each line asks again at its next run. True when there was one.
    pub(super) fn forget_all(&mut self) -> bool {
        let had = !self.allowed.is_empty();
        self.allowed.clear();
        had
    }
}

impl Workspace {
    /// A key that runs a program was pressed: it runs, or it asks first.
    pub(super) fn run_key_script(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(script) = live::scripts().get(at).cloned() else { return };
        if let Some(computer) = self.machine.clone() {
            self.notice(tr_f!("{} is a program of {}, and this window is of {computer}", script.name, crate::this_computer::in_a_sentence(), computer = computer), true, cx);
            return;
        }
        let folder = script.cwd.as_deref().map(PathBuf::from).or_else(|| self.current_directory(cx));
        let pane = self.tabs.get(self.active).map(|tab| tab.focused);
        if self.key_run.is_allowed(&script.line) {
            self.start_key_script(&script, folder, pane, window, cx);
            return;
        }
        // The first run of this line: a newer press replaces a question that is open.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.key_run.ask = Some(Ask { script, folder, pane, focus });
        cx.notify();
    }

    /// The question was answered: `Run` is yes and is kept, `Not now` is not.
    pub(super) fn answer_key_run(&mut self, yes: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = self.key_run.ask.take() else { return };
        self.focus_current(window, cx);
        cx.notify();
        if !yes {
            return;
        }
        if self.key_run.allow(&ask.script.line) {
            self.touch(cx);
        }
        self.start_key_script(&ask.script, ask.folder, ask.pane, window, cx);
    }

    /// What the program is given in its environment besides this program's own: the pane that had the keyboard, the folder it runs in, and the root of
    /// the project that folder is in (empty where there is none). Nothing else is added, and nothing of a person's secrets is read to be added.
    pub(super) fn key_run_env(&self, pane: Option<PaneId>, folder: Option<&Path>) -> Vec<(String, String)> {
        let project = folder.and_then(|dir| self.find_project(dir, crate::procinfo::home().as_deref())).map(|found| found.root);
        let text = |path: Option<&Path>| path.map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
        vec![
            ("CURSIO_PANE".to_string(), pane.map(|id| id.to_string()).unwrap_or_default()),
            ("CURSIO_FOLDER".to_string(), text(folder)),
            ("CURSIO_PROJECT".to_string(), text(project.as_deref())),
        ]
    }

    /// Runs the script where its entry says.
    fn start_key_script(&mut self, script: &Script, folder: Option<PathBuf>, pane: Option<PaneId>, window: &mut Window, cx: &mut Context<Self>) {
        match script.place {
            Place::Background => {
                let job = Job { argv: script.argv.clone(), folder: folder.clone(), env: self.key_run_env(pane, folder.as_deref()) };
                let name = script.name.clone();
                cx.spawn(async move |this, cx| {
                    let outcome = cx.background_executor().spawn(async move { scripts_run::run(&job) }).await;
                    this.update(cx, |this, cx| this.key_script_ended(&name, &outcome, cx)).ok();
                })
                .detach();
            }
            // A pane that this press makes runs the program as its own process, and nothing is typed. A window with no tab has no pane to go beside, so
            // the program gets a tab, as the dialog of moving in does (`start_keys_agent`). A program that cannot run is told, and no pane is opened for it.
            Place::Pane => match found_program(script, folder.as_deref()) {
                Ok(program) if self.tabs.is_empty() => self.open_tab_with_program(folder, None, Some(program), window, cx),
                Ok(program) => {
                    // A pane that has no room for two is not split, and says so (`split_into_program`): the program is not started.
                    self.split_into_program(Axis::Columns, folder, None, Some(program), window, cx);
                }
                Err(outcome) => self.key_script_ended(&script.name, &outcome, cx),
            },
            // The line is typed into the shell of a tab that this press makes (with the Return that runs it), so that what it prints stays to be read;
            // never into a pane that was there.
            Place::NewTerminal => self.open_tab(folder, Some(format!("{}\r", script.line)), window, cx),
        }
    }

    /// A run in the background ended: one quiet line if it went wrong, nothing if it did not.
    fn key_script_ended(&mut self, name: &str, outcome: &Outcome, cx: &mut Context<Self>) {
        if let Some(words) = outcome.words(name) {
            self.notice(words, true, cx);
        }
    }

    /// What a script reads of the question: the program, the folder and the key, or nothing while none is open.
    pub(super) fn key_run_report(&self) -> String {
        let Some(ask) = &self.key_run.ask else { return String::new() };
        format!("key run ask: {} | {} | {} | {}\n", ask.script.name, ask.script.line, shown_folder(ask.folder.as_deref()), keys_words(&ask.script))
    }

    /// The question, or nothing while none is open.
    pub(super) fn render_key_run_ask(&self, size: (f32, f32), cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(ask) = &self.key_run.ask else {
            probe::forget_named("key-run-ask");
            return None;
        };
        let theme = self.theme;
        let (width, _) = size;
        let wide = (width - 2.0 * INSET).clamp(0.0, CARD_WIDTH);
        let top = self.bar_height() + design::LG;
        let no = probe::named(
            widgets::button("key-run-ask-no", tr!("Not now"), widgets::Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.answer_key_run(false, window, cx);
            })),
            || "key-run-ask-no".to_string(),
        );
        let yes = probe::named(
            widgets::button("key-run-ask-yes", tr!("Run"), widgets::Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.answer_key_run(true, window, cx);
            })),
            || "key-run-ask-yes".to_string(),
        );
        let fact = |label: &str, words: String| anatomy::fact(anatomy::label(&theme, label.to_string()), anatomy::sub(theme.text).child(SharedString::from(words)));
        let card = anatomy::frame(&theme, Tone::Floating)
            .absolute()
            .top(px(top))
            .left(px(((width - wide) / 2.0).max(0.0)))
            .w(px(wide))
            .p(px(anatomy::SHEET_PAD))
            .gap(px(controls::MD))
            // A press on the card is not a press on the pane under it, nor the click away that says `Not now`.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(anatomy::head(
                &theme,
                tr_f!("Run {} from a key?", ask.script.name),
                [anatomy::sub(theme.text_dim).child(SharedString::from(tr!("A line of your own file asks to run a program. It is asked once for each line.")))],
            ))
            .child(fact(tr!("Program"), ask.script.line.clone()))
            .child(fact(tr!("Folder"), shown_folder(ask.folder.as_deref())))
            .child(fact(tr!("Key"), keys_words(&ask.script)))
            .child(anatomy::foot([no.into_any_element(), yes.into_any_element()]));
        Some(
            div()
                .id("key-run-ask-layer")
                // Where the keyboard is, a mode's keys are never heard (`keymap::modes::TEXT_PLACES`).
                .key_context(modes::KEY_RUN_ASK)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .track_focus(&ask.focus)
                // Esc and a click away are `Not now`. Return is nothing: a press that was meant for a pane must not run a program.
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.answer_key_run(false, window, cx);
                    }
                }))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| this.answer_key_run(false, window, cx)))
                .child(controls::mount(probe::named(card, || "key-run-ask".to_string()), "key-run-ask"))
                .into_any_element(),
        )
    }
}

/// The words of a script's line with its program as the path where it was found (looked for where an agent is: `agents::search_dirs`), which is what a
/// pane is asked to run, so that the server starts exactly that and a pane is never a dead one; or the outcome that tells why it cannot run.
fn found_program(script: &Script, folder: Option<&Path>) -> Result<Vec<String>, Outcome> {
    let mut words = script.argv.clone();
    let Some(program) = words.first().cloned() else {
        return Err(Outcome::NotStarted(tr!("the line has no program in it").to_string()));
    };
    match crate::terminal_command::resolve(&program, folder, &crate::agents::search_dirs_within()) {
        Ok(path) => {
            words[0] = path.to_string_lossy().into_owned();
            Ok(words)
        }
        Err(crate::terminal_command::Why::NotAProgram(_)) => Err(Outcome::NotStarted(tr_f!("{program} is not a program that can run", program = program))),
        Err(_) => Err(Outcome::NotStarted(tr_f!("{program} is not there", program = program))),
    }
}

/// The folder a program would run in, as a person writes it: `~` for the home folder; where there is none, the words that say which it is.
pub(super) fn shown_folder(folder: Option<&Path>) -> String {
    match (folder, crate::procinfo::home()) {
        (Some(folder), Some(home)) => crate::agent_sheet::tilde_in(&home, folder),
        (Some(folder), None) => folder.display().to_string(),
        (None, _) => tr!("the folder this program started in").to_string(),
    }
}

/// The key and the place, as the sheet and a script say them: `⇧⌘U, in the background`.
pub(super) fn keys_words(script: &Script) -> String {
    let keys: Vec<String> = script.keys.iter().map(|chord| chord.glyphs()).collect();
    format!("{}, {}", keys.join(format!(" {} ", tr!("or")).as_str()), scripts::in_words(script.place))
}
