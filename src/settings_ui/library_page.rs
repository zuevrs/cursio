//! The Library page of the settings: the prompts, skills and MCP servers that every agent can use, kept once.
//!
//! It reads the store that `cursio library` reads and does what a click asks by running that command's own functions:
//! a change to an agent's files is first shown as the dry run says it, with the exact files, and is made only when
//! Apply is pressed, so that what is written is what was read. What is added to the library itself (a folder of
//! Cursio's own) is made at once, and a remove takes two presses.

use super::*;
use crate::library::{self as store, Agent as Who, State as Has};
use crate::library_cmd::{self, Said};
use crate::{library_mcp, library_skills};
use gpui_kit::App;
use crate::design::{Form, Shaped};

/// A prompt of the library, as its row says it.
struct PromptRow {
    name: String,
}

/// A skill, and how each agent that is here stands with it.
struct SkillRow {
    name: String,
    chips: Vec<(Who, Has)>,
}

/// A server with its secrets left out, and how each agent that is here stands with it.
struct ServerRow {
    name: String,
    chips: Vec<(Who, Has)>,
}

/// What a chip of a skill or a server says, as what a press does or that it was done, with the agent's name because the chips of
/// a row are one for each agent. It used to say "Claude Code: not installed" of a skill that the agent had not been given, which
/// reads as the program missing: the programs that are missing have no chip, and the note under the list says "Not found".
fn chip_words(agent: Who, has: &Has) -> String {
    match has {
        Has::Not => tr_f!("Give to {}", agent.title()),
        Has::Installed => tr_f!("Given to {}", agent.title()),
        Has::Different(_) => tr_f!("Changed in {}", agent.title()),
    }
}

/// The words of all the chips of a row, in the order they are drawn: what the page says of them, for tests.
fn chip_line(chips: &[(Who, Has)]) -> String {
    chips.iter().map(|(agent, has)| chip_words(*agent, has)).collect::<Vec<_>>().join(" | ")
}

/// A change to the agents that was asked for, as its dry run said it, waiting for Apply.
struct Preview {
    title: String,
    /// What Apply runs: the same command, without `--dry-run`.
    args: Vec<String>,
    lines: Vec<(String, bool)>,
    /// Whether the dry run found anything to do, and so whether Apply is offered.
    changes: bool,
    /// What will happen to the agent, said in a sentence; the lines of the dry run (the exact paths) are behind Details. None when the
    /// change is of a kind that has no one sentence, or the dry run refused something: then the lines are all there is, in view.
    sentence: Option<String>,
}

/// A kind of thing the Library keeps (`kind.word()`, the word of the command line, which never changes) as a sentence of the window names it; `whole` says `MCP server`
/// for a server and not `server`. Each name is a text of its own, so that a language that bends the noun says it in the form the sentences of this page need: the three
/// are masculine nouns of things in Russian, so one form serves `the {noun} {name}` as the subject and as the object.
fn kind_noun(kind: &str, whole: bool) -> &str {
    match (kind, whole) {
        ("server", true) => tr!("MCP server"),
        ("server", false) => tr!("server"),
        ("skill", _) => tr!("skill"),
        ("prompt", _) => tr!("prompt"),
        _ => kind,
    }
}

/// What a change that was asked for will do, in the window's words and not those of a command's report (P3-8 of the third audit):
/// "Claude Code will be given the skill review (a link; nothing is copied). Nothing else changes." A change of one thing for one agent
/// (the chips) has such a sentence; the taking in of all that the agents have, and a dry run that refused a line, have none.
fn preview_sentence(args: &[String], lines: &[(String, bool)], changes: bool) -> Option<String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let [verb @ ("install" | "uninstall"), kind, name, "--agent", agent] = words[..] else { return None };
    if lines.iter().any(|(_, bad)| *bad) {
        return None;
    }
    let agent = Who::all().iter().copied().find(|who| who.word() == agent)?.title();
    if !changes {
        return Some(tr!("Nothing would change.").to_string());
    }
    let noun = kind_noun(kind, true);
    Some(if verb == "install" {
        // A skill is made as a link to the folder that the library keeps: no copy of it is made.
        if kind == "skill" && lines.iter().any(|(text, _)| text.contains("would link")) {
            tr_f!("{agent} will be given the {noun} {name} (a link; nothing is copied). Nothing else changes.", agent = agent, noun = noun, name = name)
        } else {
            tr_f!("{agent} will be given the {noun} {name}. Nothing else changes.", agent = agent, noun = noun, name = name)
        }
    } else {
        tr_f!("The {noun} {name} will be taken back from {agent}. Nothing else changes.", noun = noun, name = name, agent = agent)
    })
}

    /// What the Library page remembers between frames.
pub(super) struct LibraryPage {
    prompts: Vec<PromptRow>,
    skills: Vec<SkillRow>,
    servers: Vec<ServerRow>,
    /// The agents that have a folder on this Mac.
    here: Vec<Who>,
    /// What could not be read of the library or of an agent's file, and why.
    problems: Vec<String>,
    /// Which form is open, and its fields.
    form: store::Kind,
    name: Entity<Field>,
    first: Entity<Field>,
    second: Entity<Field>,
    /// What the last change said, line by line, and whether a line is a failure.
    said: Vec<(String, bool)>,
    preview: Option<Preview>,
    /// Whether the lines of the dry run (the exact paths) are shown under the sentence of the preview.
    details: bool,
    /// The thing whose Remove was pressed once: a second press removes it.
    sure: Option<(store::Kind, String)>,
    task: Option<gpui_kit::Task<()>>,
    /// The block of the page that a button asked to see (the form, after the Add of a card): the page lays it out under the top
    /// of the window once, and the next frame leaves it where it is.
    bring: std::cell::Cell<Option<&'static str>>,
}

#[derive(Default)]
struct Snapshot {
    prompts: Vec<PromptRow>,
    skills: Vec<SkillRow>,
    servers: Vec<ServerRow>,
    here: Vec<Who>,
    problems: Vec<String>,
}

#[cfg(test)]
thread_local! {
    static LIBRARY_READ_COUNT: std::sync::Arc<std::sync::atomic::AtomicUsize> =
        std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    static TEST_LIBRARY_HOME: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(super) fn set_test_library_home(home: Option<std::path::PathBuf>) {
    TEST_LIBRARY_HOME.with(|slot| *slot.borrow_mut() = home);
}

#[cfg(test)]
pub(super) fn reset_library_read_count() {
    LIBRARY_READ_COUNT.with(|slot| slot.store(0, std::sync::atomic::Ordering::SeqCst));
}

#[cfg(test)]
pub(super) fn library_read_count() -> usize {
    LIBRARY_READ_COUNT.with(|slot| slot.load(std::sync::atomic::Ordering::SeqCst))
}

impl Snapshot {
    fn read(library: &store::Library, folders: &store::Folders) -> Self {
        let mut problems = Vec::new();
        let here: Vec<Who> = Who::all().iter().copied().filter(|agent| folders.here(*agent)).collect();
        let prompts = library.prompts();
        problems.extend(prompts.problems);
        let prompts = prompts
            .items
            .iter()
            .map(|prompt| PromptRow { name: prompt.name.clone() })
            .collect();
        let skills = library.skills();
        problems.extend(skills.problems);
        let skills = skills
            .items
            .into_iter()
            .map(|skill| SkillRow { chips: library_skills::chips(library, folders, &skill.name), name: skill.name })
            .collect();
        let mut standing: Vec<(Who, Vec<(String, Has)>)> = Vec::new();
        for agent in &here {
            if agent.spec().mcp_config_rel.is_none() {
                continue;
            }
            match library_mcp::states(library, folders, *agent) {
                Ok(found) => standing.push((*agent, found)),
                Err(why) => problems.push(format!("{}: {why}", agent.title())),
            }
        }
        let servers = match library.servers() {
            Ok(servers) => servers
                .iter()
                .map(|server| ServerRow {
                    name: server.name.clone(),
                    chips: standing
                        .iter()
                        .filter_map(|(agent, found)| found.iter().find(|(name, _)| *name == server.name).map(|(_, has)| (*agent, has.clone())))
                        .collect(),
                })
                .collect(),
            Err(why) => {
                problems.push(why);
                Vec::new()
            }
        };
        Self { prompts, skills, servers, here, problems }
    }
}

/// What each field of a form asks for, by the kind of thing the form makes.
fn hints(kind: store::Kind) -> [&'static str; 3] {
    match kind {
        store::Kind::Prompt => [tr!("Name, like fix-bug"), tr!("The text, with {{variables}} (\\n is a new line)"), tr!("A line about it")],
        store::Kind::Skill => [tr!("Name, like review"), tr!("A folder with a SKILL.md, like ~/skills/review"), tr!("Or its instructions, in a line")],
        store::Kind::Server => [tr!("Name, like files"), tr!("A program and its words, or an address (https://\u{2026})"), tr!("NAME=VALUE for its environment or headers, if any")],
    }
}

/// What the form of a kind takes as its first line, for the empty lists of Customize to show. Each is real: what the form of its kind makes
/// something of (a test asks `form_args`), and the server is a program that any Mac with `npx` can run.
pub(super) fn example_of(kind: store::Kind) -> &'static str {
    match kind {
        store::Kind::Prompt => tr!("Explain what {{file}} does in five lines."),
        store::Kind::Skill => "~/skills/review",
        store::Kind::Server => "npx -y @modelcontextprotocol/server-memory",
    }
}

/// The block of the page that holds the form: what an Add of a card brings into view, and what a search lists it as.
const FORM: &str = tr_const!("Add to the library");

fn field(hint: &'static str, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Entity<Field> {
    cx.new(|cx| Field::new(hint, theme, 13.0, window, cx))
}

/// A path as typed, with `~/` meaning the home folder.
fn expand_home(path: &str) -> String {
    match (crate::os_paths::tilde_below(path), crate::procinfo::home()) {
        (Some(rest), Some(home)) => crate::os_paths::below(&home, rest).display().to_string(),
        _ => path.to_string(),
    }
}

/// The command a form is, as `cursio library` takes it, or what is missing.
fn form_args(kind: store::Kind, name: &str, first: &str, second: &str) -> Result<Vec<String>, String> {
    if name.is_empty() {
        return Err(tr!("It needs a name: letters, digits and - only").to_string());
    }
    let mut args = vec!["add".to_string(), kind.word().to_string(), name.to_string()];
    match kind {
        store::Kind::Prompt => {
            if first.is_empty() {
                return Err(tr!("A prompt needs its text").to_string());
            }
            args.extend(["--text".to_string(), first.replace("\\n", "\n")]);
            if !second.is_empty() {
                args.extend(["--description".to_string(), second.to_string()]);
            }
        }
        store::Kind::Skill => {
            if !first.is_empty() {
                args.extend(["--from".to_string(), expand_home(first)]);
            } else if !second.is_empty() {
                args.extend(["--text".to_string(), second.replace("\\n", "\n")]);
            } else {
                return Err(tr!("A skill needs a folder to copy, or its instructions").to_string());
            }
        }
        store::Kind::Server => {
            let remote = first.starts_with("http://") || first.starts_with("https://");
            if remote {
                args.extend(["--url".to_string(), first.to_string()]);
            }
            for pair in store::split_words(second)? {
                args.extend([if remote { "--header" } else { "--env" }.to_string(), pair]);
            }
            if !remote {
                let command = store::split_words(first)?;
                if command.is_empty() {
                    return Err(tr!("A server needs a program to start, or an address to reach").to_string());
                }
                // What follows `--` is the program and its words, as typed.
                args.push("--".to_string());
                args.extend(command);
            }
        }
    }
    Ok(args)
}

/// What a run said, as lines to show.
fn told(said: &Said) -> Vec<(String, bool)> {
    let mut lines: Vec<(String, bool)> =
        said.out.lines().filter(|line| !line.trim().is_empty()).map(|line| (line.trim_start_matches("! ").to_string(), line.starts_with("! "))).collect();
    lines.extend(said.err.lines().map(|line| (line.trim_start_matches("cursio library: ").to_string(), true)));
    lines
}

impl LibraryPage {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> LibraryPage {
        let [name, first, second] = hints(store::Kind::Prompt);
        LibraryPage {
            prompts: Vec::new(),
            skills: Vec::new(),
            servers: Vec::new(),
            here: Vec::new(),
            problems: Vec::new(),
            form: store::Kind::Prompt,
            name: field(name, theme, window, cx),
            first: field(first, theme, window, cx),
            second: field(second, theme, window, cx),
            said: Vec::new(),
            preview: None,
            details: false,
            sure: None,
            task: None,
            bring: std::cell::Cell::new(None),
        }
    }

    /// The fields of the form, for the theme to be told of.
    pub(super) fn fields(&self) -> [&Entity<Field>; 3] {
        [&self.name, &self.first, &self.second]
    }

    /// What a change made from Customize outside the library's own forms says (a switch of a server that could not be written): the lines the card of the page's top shows, replacing what was there.
    pub(super) fn say(&mut self, lines: Vec<(String, bool)>) {
        self.said = lines;
    }

    fn apply_snapshot(&mut self, snap: Snapshot) {
        self.prompts = snap.prompts;
        self.skills = snap.skills;
        self.servers = snap.servers;
        self.here = snap.here;
        self.problems = snap.problems;
    }
}

impl SettingsView {
    /// Reads the library and the agents' files on the background executor while keeping the last result visible.
    pub(super) fn library_refresh(&mut self, cx: &mut Context<Self>) {
        #[cfg(test)]
        let test_home = TEST_LIBRARY_HOME.with(|slot| slot.borrow().clone());
        #[cfg(test)]
        let read_counter = LIBRARY_READ_COUNT.with(std::clone::Clone::clone);
        self.library.task = Some(cx.spawn(async move |this, cx| {
            let snap = cx
                .background_executor()
                .spawn(async move {
                    #[cfg(test)]
                    if let Some(home) = test_home {
                        read_counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        return Snapshot::read(&store::Library::at(home.join("library")), &store::Folders::under(&home));
                    }
                    Snapshot::read(&store::Library::current(), &store::Folders::current())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.library.apply_snapshot(snap);
                this.library.task = None;
                cx.notify();
            });
        }));
    }

    /// The page is opened: the library and the agents' files are read again, and what was said is let go.
    pub(super) fn library_open(&mut self, cx: &mut Context<Self>) {
        self.library.said.clear();
        self.library.details = false;
        self.library.preview = None;
        self.library.sure = None;
        self.library_refresh(cx);
    }

    /// Whether the keyboard is in a field of the form.
    pub(super) fn library_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.library.fields().into_iter().any(|field| field.read(cx).focus.is_focused(window))
    }

    /// Escape in a field of the form empties it; with nothing in it, it is for the settings.
    pub(super) fn library_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        for field in self.library.fields() {
            if field.read(cx).focus.is_focused(window) && !field.read(cx).text().is_empty() {
                field.update(cx, |field, cx| field.clear(window, cx));
                return true;
            }
        }
        false
    }

    /// Tab goes to the next field of the form, and Shift-Tab to the one before it.
    pub(super) fn library_tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let fields = self.library.fields();
        let at = fields.iter().position(|field| field.read(cx).focus.is_focused(window)).unwrap_or(0);
        let to = fields[if back { (at + 2) % 3 } else { (at + 1) % 3 }];
        let focus = to.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    /// Types into a field of the form: `name`, `first` or `second`.
    pub fn type_library(&mut self, which: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = match which {
            "first" => &self.library.first,
            "second" => &self.library.second,
            _ => &self.library.name,
        };
        field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    fn library_form_kind(&mut self, kind: store::Kind, window: &mut Window, cx: &mut Context<Self>) {
        if self.library.form != kind {
            self.library.form = kind;
            for (field, hint) in self.library.fields().into_iter().zip(hints(kind)) {
                field.update(cx, |field, cx| {
                    field.clear(window, cx);
                    field.set_placeholder(hint, window, cx);
                });
            }
        }
        cx.notify();
    }

    /// The Add of a card: the form takes the kind of the card, the keyboard goes to its name, and the page shows the form.
    pub(super) fn library_start(&mut self, kind: store::Kind, window: &mut Window, cx: &mut Context<Self>) {
        self.library_form_kind(kind, window, cx);
        let focus = self.library.name.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.library.bring.set(Some(tr!(FORM)));
        cx.notify();
    }

    /// Whether `title` is the block that a button asked to see; it is then to be at the top of the page (`at` is where it is laid
    /// out) and is asked for no more.
    pub(super) fn library_bring(&self, title: &'static str, at: usize) -> bool {
        if self.page != Page::Customize || self.library.bring.get() != Some(title) {
            return false;
        }
        self.library.bring.set(None);
        self.flash_at.set(Some(at));
        true
    }

    /// What the form makes is added to the library, at once: it is Cursio's own folder, and no agent's file.
    pub(super) fn library_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = |field: &Entity<Field>, cx: &App| field.read(cx).text().trim().to_string();
        let (name, first, second) = (text(&self.library.name, cx), text(&self.library.first, cx), text(&self.library.second, cx));
        if name.is_empty() && first.is_empty() && second.is_empty() {
            return;
        }
        self.library.preview = None;
        self.library.sure = None;
        match form_args(self.library.form, &name, &first, &second) {
            Err(why) => self.library.said = vec![(why, true)],
            Ok(args) => {
                let focus = self.library.name.read(cx).focus.clone();
                window.focus(&focus, cx);
                self.library.task = Some(cx.spawn_in(window, async move |this, cx| {
                    let (code, said, snap) = cx
                        .background_executor()
                        .spawn(async move {
                            let library = store::Library::current();
                            let folders = store::Folders::current();
                            let mut said = Said::default();
                            let code = library_cmd::run_with(&library, &folders, &args, &mut said);
                            let snap = Snapshot::read(&library, &folders);
                            (code, said, snap)
                        })
                        .await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        this.library.said = told(&said);
                        if code == 0 {
                            for field in this.library.fields() {
                                field.update(cx, |field, cx| field.clear(window, cx));
                            }
                        }
                        this.library.apply_snapshot(snap);
                        this.library.task = None;
                        // The list of Customize is read again whatever its stamp says: the library and the agents' files just changed.
                        this.customize_changed();
                        if code == 0 {
                            this.customize_form_done();
                        }
                        cx.notify();
                    });
                }));
            }
        }
        cx.notify();
    }

    /// Remove takes two presses: the first says what it will do.
    fn library_remove(&mut self, kind: store::Kind, name: &str, cx: &mut Context<Self>) {
        self.library.preview = None;
        if self.library.sure.as_ref().is_some_and(|(sure_kind, sure_name)| *sure_kind == kind && sure_name == name) {
            let args = vec!["remove".to_string(), kind.word().to_string(), name.to_string()];
            self.library.sure = None;
            self.library_run(args, cx);
        } else {
            self.library.sure = Some((kind, name.to_string()));
            self.library.said.clear();
        }
        cx.notify();
    }

    /// A change to the agents' files is asked for: the dry run says what it would do, and it waits for Apply.
    fn library_ask(&mut self, title: String, args: Vec<String>, cx: &mut Context<Self>) {
        let mut dry = args.clone();
        dry.push("--dry-run".to_string());
        self.library.said.clear();
        self.library.sure = None;
        // The look is above the lists, where the click was not: the page is brought to it.
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        self.library.task = Some(cx.spawn(async move |this, cx| {
            let (code, said) = cx
                .background_executor()
                .spawn(async move {
                    let mut said = Said::default();
                    let code = library_cmd::run_with(&store::Library::current(), &store::Folders::current(), &dry, &mut said);
                    (code, said)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let lines = told(&said);
                let changes = code == 0
                    && !lines.iter().any(|(text, _)| text.contains("nothing would be written"))
                    && lines.iter().any(|(text, _)| text.starts_with("files it would write") || text.trim_start().starts_with("would take"));
                let sentence = preview_sentence(&args, &lines, changes);
                this.library.details = false;
                this.library.preview = Some(Preview { title, args, lines, changes, sentence });
                this.library.task = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The change that was looked at is made, as it was read.
    fn library_apply(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.library.preview.take() else { return };
        self.library_run(preview.args, cx);
        cx.notify();
    }

    fn library_run(&mut self, args: Vec<String>, cx: &mut Context<Self>) {
        self.library.task = Some(cx.spawn(async move |this, cx| {
            let (said, snap) = cx
                .background_executor()
                .spawn(async move {
                    let library = store::Library::current();
                    let folders = store::Folders::current();
                    let mut said = Said::default();
                    library_cmd::run_with(&library, &folders, &args, &mut said);
                    let snap = Snapshot::read(&library, &folders);
                    (said, snap)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.library.said = told(&said);
                this.library.apply_snapshot(snap);
                this.library.task = None;
                this.customize_changed();
                cx.notify();
            });
        }));
    }

    fn library_let_go(&mut self, cx: &mut Context<Self>) {
        self.library.preview = None;
        self.library.said.clear();
        cx.notify();
    }

    /// A chip was pressed: an agent that has the thing is asked to give it up, and one that has not is given it.
    pub(super) fn library_chip(&mut self, kind: store::Kind, name: &str, agent: Who, has: &Has, cx: &mut Context<Self>) {
        let take = *has == Has::Installed;
        let args = vec![
            if take { "uninstall" } else { "install" }.to_string(),
            kind.word().to_string(),
            name.to_string(),
            "--agent".to_string(),
            agent.word().to_string(),
        ];
        let title = if take {
            tr_f!("Take the {} {name} back from {}", kind_noun(kind.word(), false), agent.title(), name = name)
        } else {
            tr_f!("Give the {} {name} to {}", kind_noun(kind.word(), false), agent.title(), name = name)
        };
        self.library_ask(title, args, cx);
    }

    /// What the page says, for tests: the lists with how each agent stands, and the change being looked at.
    pub(super) fn library_describe(&self, cx: &App) -> String {
        if self.page != Page::Customize {
            return String::new();
        }
        let chips = |chips: &[(Who, Has)]| chips.iter().map(|(agent, has)| format!("{} {}", agent.word(), has.word())).collect::<Vec<_>>().join(", ");
        let mut out = format!("  library form: {}\n", self.library.form.word());
        let [name, first, second] = self.library.fields().map(|field| field.read(cx).text().to_string());
        out.push_str(&format!("  library fields: name {name:?}, first {first:?}, second {second:?}\n"));
        for row in &self.library.prompts {
            out.push_str(&format!("  library prompt {}\n", row.name));
        }
        for row in &self.library.skills {
            out.push_str(&format!("  library skill {}: {}\n", row.name, chips(&row.chips)));
            out.push_str(&format!("  library chips {}: {}\n", row.name, chip_line(&row.chips)));
        }
        for row in &self.library.servers {
            out.push_str(&format!("  library server {}: {}\n", row.name, chips(&row.chips)));
            out.push_str(&format!("  library chips {}: {}\n", row.name, chip_line(&row.chips)));
        }
        if let Some(preview) = &self.library.preview {
            out.push_str(&format!("  library preview: {} ({})\n", preview.title, if preview.changes { "apply offered" } else { "nothing to apply" }));
            if let Some(sentence) = &preview.sentence {
                out.push_str(&format!("  library preview says: {sentence} (details {})\n", if self.library.details { "shown" } else { "behind a press" }));
            }
            for (line, bad) in &preview.lines {
                out.push_str(&format!("    {}{line}\n", if *bad { "! " } else { "" }));
            }
        }
        for (line, bad) in &self.library.said {
            out.push_str(&format!("  library said: {}{line}\n", if *bad { "! " } else { "" }));
        }
        out
    }

    // ---- what Customize takes from here ----------------------------------------------------------------------------------------

    /// The card of the change that is being looked at, or of what the last one said: it stands at the top of the page that holds the library's
    /// doors (`customize.rs`), over what it changes.
    pub(super) fn library_look_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        if let Some(preview) = &self.library.preview {
            items.push(Item::Block {
                label: tr!("A change to look at"),
                words: "library preview dry run apply cancel files change look",
                body: self
                    .library_card(tr!("Look before it is done"), &preview.title, &preview.lines, Some(preview.changes), preview.sentence.as_deref(), cx)
                    .into_any_element(),
            });
        } else if !self.library.said.is_empty() {
            let bad = self.library.said.iter().any(|(_, bad)| *bad);
            items.push(Item::Block {
                label: tr!("What was done"),
                words: "library done said result",
                body: self.library_card(if bad { tr!("It could not be done") } else { tr!("Done") }, "", &self.library.said, None, None, cx).into_any_element(),
            });
        }
        for problem in &self.library.problems {
            items.push(Item::Trouble(SharedString::from(problem.clone())));
        }
        items
    }

    /// How an agent stands with a skill or a server of the library, by the last time they were read: none where the agent is not one the library
    /// gives to, or the thing is not in the library.
    pub(super) fn library_state_of(&self, kind: store::Kind, name: &str, agent: Who) -> Option<Has> {
        let chips = match kind {
            store::Kind::Skill => &self.library.skills.iter().find(|row| row.name == name)?.chips,
            store::Kind::Server => &self.library.servers.iter().find(|row| row.name == name)?.chips,
            store::Kind::Prompt => return None,
        };
        chips.iter().find(|(who, _)| *who == agent).map(|(_, has)| has.clone())
    }

    pub(super) fn library_remove_button(&self, kind: store::Kind, name: &str, cx: &mut Context<Self>) -> AnyElement {
        let sure = self.library.sure.as_ref().is_some_and(|(sure_kind, sure_name)| *sure_kind == kind && sure_name == name);
        // What is said while it waits for the second press: a skill or a server is taken back from the agents too.
        let label = match (sure, kind) {
            (false, _) => tr!("Remove"),
            (true, store::Kind::Prompt) => tr!("Sure?"),
            (true, _) => tr!("Sure? Takes it back too"),
        };
        let id = format!("library-remove-{}-{name}", kind.word());
        let own = name.to_string();
        named(
            controls::destructive_button(SharedString::from(id.clone()), label, sure, self.theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.library_remove(kind, &own, cx))),
            move || id,
        )
        .into_any_element()
    }

    /// The card that says what a change would do, or what was done.
    /// The card of a change that is looked at, or of what a change said: a caption, what it is about, then either its lines or, for a
    /// change that has a sentence, the sentence with the lines (the exact paths) behind a Details press.
    pub(super) fn library_card(&self, caption: &str, title: &str, lines: &[(String, bool)], apply: Option<bool>, sentence: Option<&str>, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let close = if apply == Some(true) { tr!("Cancel") } else { tr!("Close") };
        let details = self.library.details;
        let lines_shown = sentence.is_none() || details;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .p(px(controls::MD))
            .shaped(Form::Panel)
            .tone(&theme, Tone::Card)
            .edge(&theme, Tone::Card)
            .child(div().text_size(px(13.0)).line_height(px(18.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(caption.to_string())))
            .when(!title.is_empty(), |card| {
                card.child(
                    div()
                        .text_size(px(controls::SETTING_TITLE))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(SharedString::from(title.to_string())),
                )
            })
            .when_some(sentence, |card, sentence| {
                card.child(named(
                    div().text_size(px(12.5)).line_height(px(18.0)).text_color(theme.text).child(SharedString::from(sentence.to_string())),
                    || "library-preview-sentence".to_string(),
                ))
            })
            .when(lines_shown, |card| {
                card.child(div().flex().flex_col().gap(px(2.0)).children(lines.iter().map(|(text, bad)| {
                    div()
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .font_family(mono.clone())
                        .text_color(if *bad { theme.danger } else { theme.text_dim })
                        .child(SharedString::from(text.clone()))
                })))
            })
            .child(
                div()
                    .flex()
                    .gap(px(controls::SM))
                    .when(apply == Some(true), |row| {
                        row.child(named(
                            widgets::button("library-apply", tr!("Apply"), Kind::Primary, theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.library_apply(cx))),
                            || "library-apply".to_string(),
                        ))
                    })
                    .child(named(
                        widgets::button("library-cancel", close, Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.library_let_go(cx))),
                        || "library-cancel".to_string(),
                    ))
                    .when(sentence.is_some(), |row| {
                        row.child(named(
                            widgets::button("library-details", if details { tr!("Hide details") } else { tr!("Details") }, Kind::Quiet, theme).on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.library.details = !this.library.details;
                                    cx.notify();
                                }),
                            ),
                            || "library-details".to_string(),
                        ))
                    }),
            )
    }

    pub(super) fn library_form(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let kinds = [(store::Kind::Prompt, tr!("Prompt")), (store::Kind::Skill, tr!("Skill")), (store::Kind::Server, tr!("MCP server"))];
        let chips: Vec<AnyElement> = kinds
            .into_iter()
            .map(|(kind, label)| {
                let id = format!("library-form-{}", kind.word());
                named(
                    widgets::chip(SharedString::from(id.clone()), label, self.library.form == kind, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.library_form_kind(kind, window, cx))),
                    move || id,
                )
                .into_any_element()
            })
            .collect();
        let ready = form_args(
            self.library.form,
            self.library.name.read(cx).text().trim(),
            self.library.first.read(cx).text().trim(),
            self.library.second.read(cx).text().trim(),
        )
        .is_ok();
        let name = self.text_box("library-name", &self.library.name, false, window, cx).flex_none().w(px(FORM_NAME));
        let first = self.text_box("library-first", &self.library.first, false, window, cx).flex_1();
        let second = self.text_box("library-second", &self.library.second, false, window, cx).flex_1();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(controls::settings_section_header(tr!("New"), "", &theme).w_auto().flex_1())
                    .child(div().flex().items_center().gap(px(6.0)).children(chips)),
            )
            .child(div().flex().items_center().gap(px(8.0)).child(name).child(first))
            .child(div().flex().items_center().gap(px(8.0)).child(second).child(named(
                widgets::button("library-add", tr!("Add"), if ready { Kind::Primary } else { Kind::Secondary }, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.library_add(window, cx))),
                || "library-add".to_string(),
            )))
    }

    pub(super) fn library_import_block(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .child(named(
                widgets::button("library-import", tr!("Look at what agents have"), Kind::Secondary, self.theme).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| this.library_ask(tr!("Take in what the agents have").to_string(), vec!["import".to_string()], cx),
                )),
                || "library-import".to_string(),
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(args: Result<Vec<String>, String>) -> Vec<String> {
        args.unwrap_or_else(|why| vec![format!("refused: {why}")])
    }

    #[test]
    fn a_server_form_is_the_command_that_the_library_takes() {
        assert_eq!(
            words(form_args(store::Kind::Server, "files", "npx -y @acme/files \"/my docs\"", "TOKEN=abc")),
            ["add", "server", "files", "--env", "TOKEN=abc", "--", "npx", "-y", "@acme/files", "/my docs"]
        );
        assert_eq!(
            words(form_args(store::Kind::Server, "docs", "https://x.example/mcp", "Authorization=Bearer-t")),
            ["add", "server", "docs", "--url", "https://x.example/mcp", "--header", "Authorization=Bearer-t"]
        );
    }

    #[test]
    fn a_prompt_form_turns_backslash_n_into_a_new_line_and_a_skill_form_takes_a_folder_first() {
        assert_eq!(
            words(form_args(store::Kind::Prompt, "fix", "Fix {{bug}}.\\nThen test.", "Fixes a bug")),
            ["add", "prompt", "fix", "--text", "Fix {{bug}}.\nThen test.", "--description", "Fixes a bug"]
        );
        assert_eq!(words(form_args(store::Kind::Skill, "review", "/skills/review", "ignored")), ["add", "skill", "review", "--from", "/skills/review"]);
        assert_eq!(words(form_args(store::Kind::Skill, "review", "", "Review it.")), ["add", "skill", "review", "--text", "Review it."]);
    }

    #[test]
    fn the_examples_in_the_empty_lists_are_what_their_forms_take() {
        // A prompt: the example is its text, with one blank that the library knows to ask for.
        let prompt = example_of(store::Kind::Prompt);
        assert_eq!(store::placeholders(prompt), ["file"]);
        assert_eq!(
            words(form_args(store::Kind::Prompt, "explain", prompt, "")),
            ["add", "prompt", "explain", "--text", "Explain what {{file}} does in five lines."]
        );
        // A skill: a folder, as the form takes it first, with the home as it is written.
        let skill = example_of(store::Kind::Skill);
        let args = words(form_args(store::Kind::Skill, "review", skill, ""));
        assert_eq!(args[..4], ["add", "skill", "review", "--from"]);
        assert!(crate::os_paths::with_slashes(&args[4]).ends_with("skills/review"), "{args:?}");
        assert_eq!(args[4].starts_with('~'), crate::procinfo::home().is_none(), "the home is written out where there is one: {args:?}");
        // A server: a program and its words, the way the form splits them, and a program that needs nothing else to start.
        let server = example_of(store::Kind::Server);
        assert_eq!(
            words(form_args(store::Kind::Server, "memory", server, "")),
            ["add", "server", "memory", "--", "npx", "-y", "@modelcontextprotocol/server-memory"]
        );
    }

    #[test]
    fn a_form_that_is_not_finished_says_what_is_missing() {
        for (kind, name, first, second) in [
            (store::Kind::Prompt, "", "text", ""),
            (store::Kind::Prompt, "fix", "", ""),
            (store::Kind::Skill, "review", "", ""),
            (store::Kind::Server, "files", "", "A=b"),
        ] {
            assert!(form_args(kind, name, first, second).is_err(), "{kind:?} {name} {first} {second}");
        }
    }

    #[test]
    fn reading_and_applying_a_library_of_200_skills_is_measured() {
        if !crate::testkit::links::allowed() { return; }
        let dir = std::env::temp_dir().join(format!("cursio-lib-measure-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folders = store::Folders::under(&dir);
        std::fs::create_dir_all(&folders.claude).unwrap();
        std::fs::create_dir_all(&folders.codex).unwrap();
        let library = store::Library::at(dir.join("lib"));
        for idx in 0..200 {
            let name = format!("skill-{idx:03}");
            let folder = library.skills_dir().join(&name);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("SKILL.md"), format!("---\nname: {name}\ndescription: Skill {idx}\n---\nDo {idx}.\n")).unwrap();
            for file_idx in 0..49 {
                std::fs::write(folder.join(format!("part-{file_idx:02}.txt")), format!("line {idx} {file_idx}\n")).unwrap();
            }
        }
        let read_started = std::time::Instant::now();
        let snap = Snapshot::read(&library, &folders);
        let read_elapsed = read_started.elapsed();
        assert_eq!(snap.skills.len(), 200);

        let args = vec!["install".into(), "skill".into(), "skill-000".into(), "--agent".into(), "claude".into()];
        let apply_started = std::time::Instant::now();
        let mut said = Said::default();
        assert_eq!(library_cmd::run_with(&library, &folders, &args, &mut said), 0);
        let snap_after = Snapshot::read(&library, &folders);
        let apply_elapsed = apply_started.elapsed();
        assert_eq!(snap_after.skills.len(), 200);
        println!("LIBRARY_PAGE_MEASURE read={read_elapsed:?} apply_with_read={apply_elapsed:?}");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(read_elapsed < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "read took {read_elapsed:?}");
        assert!(apply_elapsed < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "apply took {apply_elapsed:?}");
    }

    #[test]
    fn library_read_counter_is_isolated_per_test_thread() {
        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for t in 0..2 {
                handles.push(s.spawn(move || {
                    for i in 0..200 {
                        reset_library_read_count();
                        assert_eq!(library_read_count(), 0);
                        for _ in 0..(t + (i % 3)) {
                            LIBRARY_READ_COUNT.with(|c| c.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
                        }
                        assert_eq!(library_read_count(), t + (i % 3));
                    }
                }));
            }
            for h in handles {
                h.join().unwrap();
            }
        });
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "library_page/chip_tests.rs"]
mod chip_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "library_page/preview_tests.rs"]
mod preview_tests;
