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

/// A prompt of the library, as its row says it.
struct PromptRow {
    name: String,
    about: String,
    asks: usize,
}

/// A skill, and how each agent that is here stands with it.
struct SkillRow {
    name: String,
    about: String,
    chips: Vec<(Who, Has)>,
}

/// A server with its secrets left out, and how each agent that is here stands with it.
struct ServerRow {
    name: String,
    about: String,
    chips: Vec<(Who, Has)>,
}

/// A change to the agents that was asked for, as its dry run said it, waiting for Apply.
struct Preview {
    title: String,
    /// What Apply runs: the same command, without `--dry-run`.
    args: Vec<String>,
    lines: Vec<(String, bool)>,
    /// Whether the dry run found anything to do, and so whether Apply is offered.
    changes: bool,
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
    /// The thing whose Remove was pressed once: a second press removes it.
    sure: Option<(store::Kind, String)>,
    task: Option<gpui_kit::Task<()>>,
}

#[derive(Default)]
struct Snapshot {
    prompts: Vec<PromptRow>,
    skills: Vec<SkillRow>,
    servers: Vec<ServerRow>,
    here: Vec<Who>,
    problems: Vec<String>,
}

impl Snapshot {
    fn read(library: &store::Library, folders: &store::Folders) -> Self {
        let mut problems = Vec::new();
        let here: Vec<Who> = Who::ALL.into_iter().filter(|agent| folders.here(*agent)).collect();
        let prompts = library.prompts();
        problems.extend(prompts.problems);
        let prompts = prompts
            .items
            .iter()
            .map(|prompt| PromptRow { name: prompt.name.clone(), about: prompt.description.clone(), asks: prompt.asks().len() })
            .collect();
        let skills = library.skills();
        problems.extend(skills.problems);
        let skills = skills
            .items
            .into_iter()
            .map(|skill| SkillRow { chips: library_skills::chips(library, folders, &skill.name), name: skill.name, about: skill.description })
            .collect();
        let mut standing: Vec<(Who, Vec<(String, Has)>)> = Vec::new();
        for agent in &here {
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
                    about: server.summary(),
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
        store::Kind::Prompt => ["Name, like fix-bug", "The text, with {{variables}} (\\n is a new line)", "A line about it"],
        store::Kind::Skill => ["Name, like review", "A folder with a SKILL.md, like ~/skills/review", "Or its instructions, in a line"],
        store::Kind::Server => ["Name, like files", "A program and its words, or an address (https://...)", "NAME=VALUE for its environment or headers, if any"],
    }
}

/// What an empty list of the Library says: that it is empty, what to do about it (the form that adds one is a block of the same page,
/// below the lists, and the import is the block under that), and the picture of its kind.
fn library_empty_words(kind: store::Kind) -> (&'static str, &'static str, &'static str) {
    match kind {
        store::Kind::Prompt => ("No prompts yet", "Add one below, then insert it with Insert Prompt", assets::PROMPT),
        store::Kind::Skill => ("No skills yet", "Add one below, or take in what your agents have", assets::FILE_TEXT),
        store::Kind::Server => ("No servers yet", "Add one below, or take in what your agents have", assets::SERVER),
    }
}

fn field(hint: &'static str, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Entity<Field> {
    cx.new(|cx| Field::new(hint, theme, 13.0, window, cx))
}

/// A path as typed, with `~/` meaning the home folder.
fn expand_home(path: &str) -> String {
    match (path.strip_prefix("~/"), crate::procinfo::home()) {
        (Some(rest), Some(home)) => home.join(rest).display().to_string(),
        _ => path.to_string(),
    }
}

/// The command a form is, as `cursio library` takes it, or what is missing.
fn form_args(kind: store::Kind, name: &str, first: &str, second: &str) -> Result<Vec<String>, String> {
    if name.is_empty() {
        return Err("It needs a name: letters, digits and - only".to_string());
    }
    let mut args = vec!["add".to_string(), kind.word().to_string(), name.to_string()];
    match kind {
        store::Kind::Prompt => {
            if first.is_empty() {
                return Err("A prompt needs its text".to_string());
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
                return Err("A skill needs a folder to copy, or its instructions".to_string());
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
                    return Err("A server needs a program to start, or an address to reach".to_string());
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
            sure: None,
            task: None,
        }
    }

    /// The fields of the form, for the theme to be told of.
    pub(super) fn fields(&self) -> [&Entity<Field>; 3] {
        [&self.name, &self.first, &self.second]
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
        self.library.task = Some(cx.spawn(async move |this, cx| {
            let snap = cx
                .background_executor()
                .spawn(async { Snapshot::read(&store::Library::current(), &store::Folders::current()) })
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
                this.library.preview = Some(Preview { title, args, lines, changes });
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
    fn library_chip(&mut self, kind: store::Kind, name: &str, agent: Who, has: &Has, cx: &mut Context<Self>) {
        let take = *has == Has::Installed;
        let args = vec![
            if take { "uninstall" } else { "install" }.to_string(),
            kind.word().to_string(),
            name.to_string(),
            "--agent".to_string(),
            agent.word().to_string(),
        ];
        let title = if take {
            format!("Take the {} {name} back from {}", kind.word(), agent.title())
        } else {
            format!("Give the {} {name} to {}", kind.word(), agent.title())
        };
        self.library_ask(title, args, cx);
    }

    /// What the page says, for tests: the lists with how each agent stands, and the change being looked at.
    pub(super) fn library_describe(&self) -> String {
        if self.page != Page::Library {
            return String::new();
        }
        let chips = |chips: &[(Who, Has)]| chips.iter().map(|(agent, has)| format!("{} {}", agent.word(), has.word())).collect::<Vec<_>>().join(", ");
        let mut out = format!("  library form: {}\n", self.library.form.word());
        for row in &self.library.prompts {
            out.push_str(&format!("  library prompt {}\n", row.name));
        }
        for row in &self.library.skills {
            out.push_str(&format!("  library skill {}: {}\n", row.name, chips(&row.chips)));
        }
        for row in &self.library.servers {
            out.push_str(&format!("  library server {}: {}\n", row.name, chips(&row.chips)));
        }
        if let Some(preview) = &self.library.preview {
            out.push_str(&format!("  library preview: {} ({})\n", preview.title, if preview.changes { "apply offered" } else { "nothing to apply" }));
            for (line, bad) in &preview.lines {
                out.push_str(&format!("    {}{line}\n", if *bad { "! " } else { "" }));
            }
        }
        for (line, bad) in &self.library.said {
            out.push_str(&format!("  library said: {}{line}\n", if *bad { "! " } else { "" }));
        }
        out
    }

    // ---- what is drawn -------------------------------------------------------------------------

    pub(super) fn library_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        if let Some(preview) = &self.library.preview {
            items.push(Item::Block {
                label: "A change to look at",
                words: "library preview dry run apply cancel files change look",
                body: self.library_card("Look before it is done", &preview.title, &preview.lines, Some(preview.changes), cx).into_any_element(),
            });
        } else if !self.library.said.is_empty() {
            let bad = self.library.said.iter().any(|(_, bad)| *bad);
            items.push(Item::Block {
                label: "What was done",
                words: "library done said result",
                body: self.library_card(if bad { "It could not be done" } else { "Done" }, "", &self.library.said, None, cx).into_any_element(),
            });
        }
        for problem in &self.library.problems {
            items.push(Item::Trouble(SharedString::from(problem.clone())));
        }
        items.push(Item::Heading("Prompts"));
        items.push(Item::Block {
            label: "Prompts",
            words: "library prompts insert palette variables text snippets reuse",
            body: self.library_prompts(cx).into_any_element(),
        });
        items.push(Item::Heading("Skills"));
        items.push(Item::Block {
            label: "Skills",
            words: "library skills skill md folder link install agents claude codex cursor omp pi",
            body: self.library_skills_block(cx).into_any_element(),
        });
        items.push(Item::Heading("MCP servers"));
        items.push(Item::Block {
            label: "MCP servers",
            words: "library mcp servers tools install agents claude codex cursor gemini opencode omp pi token secret",
            body: self.library_servers_block(cx).into_any_element(),
        });
        items.push(Item::Heading("Add to the library"));
        items.push(Item::Block {
            label: "Add to the library",
            words: "library add new form prompt skill server mcp folder command address",
            body: self.library_form(window, cx).into_any_element(),
        });
        items.push(Item::Heading("Take in what agents have"));
        items.push(Item::Block {
            label: "Import",
            words: "library import take in agents already have read copy",
            body: self.library_import_block(cx).into_any_element(),
        });
        items
    }

    /// One thing of a list: its name, what it says of itself, the chips of the agents under that, and what can be done with it.
    fn library_row(&self, title: &str, about: String, chips: Vec<AnyElement>, action: AnyElement) -> Div {
        let theme = self.theme;
        self.list_row()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(title.to_string())),
                    )
                    .when(!about.is_empty(), |column| {
                        column.child(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(about)))
                    })
                    .when(!chips.is_empty(), |column| column.child(div().flex().flex_wrap().gap(px(6.0)).children(chips))),
            )
            .child(div().flex_none().child(action))
    }

    fn library_remove_button(&self, kind: store::Kind, name: &str, cx: &mut Context<Self>) -> AnyElement {
        let sure = self.library.sure.as_ref().is_some_and(|(sure_kind, sure_name)| *sure_kind == kind && sure_name == name);
        // What is said while it waits for the second press: a skill or a server is taken back from the agents too.
        let label = match (sure, kind) {
            (false, _) => "Remove",
            (true, store::Kind::Prompt) => "Sure?",
            (true, _) => "Sure? Takes it back too",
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

    /// The agents of a row as chips: how each stands with it, and a press asks for what would change that.
    fn library_chips(&self, kind: store::Kind, name: &str, chips: &[(Who, Has)], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        chips
            .iter()
            .map(|(agent, has)| {
                let (agent, has) = (*agent, has.clone());
                let id = format!("library-chip-{}-{name}-{}", kind.word(), agent.word());
                let label = format!("{}: {}", agent.title(), has.word());
                let own = name.to_string();
                let on = has == Has::Installed;
                let different = matches!(has, Has::Different(_));
                let chip = widgets::chip(SharedString::from(id.clone()), label, on, theme)
                    .when(different, |chip| chip.text_color(theme.warn))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.library_chip(kind, &own, agent, &has, cx)));
                named(chip, move || id).into_any_element()
            })
            .collect()
    }

    /// A list of the Library: its rows in a card, or, when it has none, the card with what the empty list is for and where the
    /// form that fills it is (`library_empty_words`; the form is a block of this page, so there is no button of its own here).
    fn library_list(&self, kind: store::Kind, rows: Vec<Div>) -> Div {
        if !rows.is_empty() {
            return self.list_card(rows);
        }
        let (title, hint, icon) = library_empty_words(kind);
        let block = controls::state_block(controls::Phase::Empty, controls::Room::Panel, title, &self.theme)
            .icon(icon)
            .hint(hint)
            .named(format!("state-library-{}", kind.word()));
        self.list_card(vec![div().child(block)])
    }

    fn library_prompts(&self, cx: &mut Context<Self>) -> Div {
        let rows: Vec<Div> = self
            .library
            .prompts
            .iter()
            .map(|row| {
                let about = match row.asks {
                    0 => row.about.clone(),
                    1 => format!("{}  (asks for 1 value)", row.about),
                    many => format!("{}  (asks for {many} values)", row.about),
                };
                self.library_row(&row.name, about, Vec::new(), self.library_remove_button(store::Kind::Prompt, &row.name, cx))
            })
            .collect();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.lead(
                "Text you use again",
            ))
            .child(self.library_list(store::Kind::Prompt, rows))
    }

    fn library_skills_block(&self, cx: &mut Context<Self>) -> Div {
        let rows: Vec<Div> = self
            .library
            .skills
            .iter()
            .map(|row| {
                let chips = self.library_chips(store::Kind::Skill, &row.name, &row.chips, cx);
                self.library_row(&row.name, row.about.clone(), chips, self.library_remove_button(store::Kind::Skill, &row.name, cx))
            })
            .collect();
        let not_for: Vec<String> = Who::ALL
            .into_iter()
            .filter_map(|agent| agent.no_skills_because().map(|_| agent.title().to_string()))
            .collect();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.lead(
                "A folder with a SKILL.md; an agent’s own skills are never touched",
            ))
            .child(
                div()
                    .flex_none()
                    .px(px(controls::MD))
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(self.theme.text_dim)
                    .child(SharedString::from(format!("Not for {}", not_for.join(" or ")))),
            )
            .child(self.library_list(store::Kind::Skill, rows))
    }

    fn library_servers_block(&self, cx: &mut Context<Self>) -> Div {
        let rows: Vec<Div> = self
            .library
            .servers
            .iter()
            .map(|row| {
                let chips = self.library_chips(store::Kind::Server, &row.name, &row.chips, cx);
                self.library_row(&row.name, row.about.clone(), chips, self.library_remove_button(store::Kind::Server, &row.name, cx))
            })
            .collect();
        let absent: Vec<&str> = Who::ALL.into_iter().filter(|agent| !self.library.here.contains(agent)).map(Who::title).collect();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.lead(
                "Programs and addresses agents use as tools; taking one back removes only its entry",
            ))
            .when(!absent.is_empty(), |column| {
                column.child(
                    div()
                        .px(px(controls::MD))
                        .text_size(px(12.0))
                        .text_color(self.theme.text_dim)
                        .child(SharedString::from(format!("Not found on {}: {}", controls::Host::ThisMac.in_a_sentence(), absent.join(", ")))),
                )
            })
            .child(self.library_list(store::Kind::Server, rows))
    }

    /// The card that says what a change would do, or what was done.
    fn library_card(&self, caption: &str, title: &str, lines: &[(String, bool)], apply: Option<bool>, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let close = if apply == Some(true) { "Cancel" } else { "Close" };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .p(px(controls::MD))
            .rounded(px(controls::RADIUS_CARD))
            .tone(&theme, Tone::Sunken)
            .child(div().text_size(px(13.0)).line_height(px(18.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(caption.to_string())))
            .when(!title.is_empty(), |card| {
                card.child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(SharedString::from(title.to_string())),
                )
            })
            .child(div().flex().flex_col().gap(px(2.0)).children(lines.iter().map(|(text, bad)| {
                div()
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .font_family(mono.clone())
                    .text_color(if *bad { theme.danger } else { theme.text_dim })
                    .child(SharedString::from(text.clone()))
            })))
            .child(
                div()
                    .flex()
                    .gap(px(controls::SM))
                    .when(apply == Some(true), |row| {
                        row.child(named(
                            widgets::button("library-apply", "Apply", Kind::Primary, theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.library_apply(cx))),
                            || "library-apply".to_string(),
                        ))
                    })
                    .child(named(
                        widgets::button("library-cancel", close, Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.library_let_go(cx))),
                        || "library-cancel".to_string(),
                    )),
            )
    }

    fn library_form(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let kinds = [(store::Kind::Prompt, "Prompt"), (store::Kind::Skill, "Skill"), (store::Kind::Server, "MCP server")];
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
            .child(self.lead(
                "No agent’s files change until you give it one",
            ))
            .child(div().flex().flex_wrap().items_center().gap(px(6.0)).children(chips))
            .child(div().flex().items_center().gap(px(8.0)).child(name).child(first))
            .child(div().flex().items_center().gap(px(8.0)).child(second).child(named(
                widgets::button("library-add", "Add", if ready { Kind::Primary } else { Kind::Secondary }, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.library_add(window, cx))),
                || "library-add".to_string(),
            )))
    }

    fn library_import_block(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.lead(
                "Nothing in their folders changes",
            ))
            .child(div().flex().child(named(
                widgets::button("library-import", "Look at what agents have", Kind::Secondary, self.theme).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| this.library_ask("Take in what the agents have".to_string(), vec!["import".to_string()], cx),
                )),
                || "library-import".to_string(),
            )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(args: Result<Vec<String>, String>) -> Vec<String> {
        args.unwrap_or_else(|why| vec![format!("refused: {why}")])
    }

    #[test]
    fn an_empty_list_of_the_library_says_what_to_do_and_where_the_form_that_does_it_is() {
        let kinds = [store::Kind::Prompt, store::Kind::Skill, store::Kind::Server];
        let words: Vec<_> = kinds.iter().map(|kind| library_empty_words(*kind)).collect();
        assert_eq!(
            words.iter().map(|(title, hint, _)| (*title, *hint)).collect::<Vec<_>>(),
            [
                ("No prompts yet", "Add one below, then insert it with Insert Prompt"),
                ("No skills yet", "Add one below, or take in what your agents have"),
                ("No servers yet", "Add one below, or take in what your agents have"),
            ]
        );
        // Each kind has a picture of its own, and none of the lines ends in a full stop (they are lines, not sentences of a text).
        assert!(words[0].2 != words[1].2 && words[1].2 != words[2].2 && words[0].2 != words[2].2);
        assert!(words.iter().all(|(title, hint, _)| !title.ends_with('.') && !hint.ends_with('.')));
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
        assert!(read_elapsed < std::time::Duration::from_secs(5), "read took {read_elapsed:?}");
        assert!(apply_elapsed < std::time::Duration::from_secs(5), "apply took {apply_elapsed:?}");
    }
}
