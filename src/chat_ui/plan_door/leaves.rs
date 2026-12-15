//! Where a decided plan can go besides a new Thread of the same agent (b2078, N23): the arrow beside `Implement in a new Thread` lists the other agents that are here, and a
//! press opens a new Thread of that agent with the same plan in its field (the plan and the to-dos go along, as the hand-off level `Plan & To-dos Only` carries them; nothing is
//! said to the agent), and `Save to file…` writes the plan as Markdown into the Thread's folder, under `plans/`, with a small card under the row that asks for the name. A file
//! is never written over another: a name that is taken says so and waits for another.
//!
//! The words and the rules of a name are pure (`default_path`, `target_in`, `save`); the menu and the card are drawn from them, and what a press asks of the window is
//! `ChatEvent::ImplementPlanWith` (`Workspace::implement_plan_with_agent`). Save is the Thread's own: it writes a file and tells nobody.

use super::*;
use crate::field::Field;
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};
use thread_card::{Foot, Head, Seat, ThreadCard};

/// The folder of a plan's file, inside the folder of the Thread: a plan of a Thread is a thing of the project, so it stays with it.
const DIR: &str = "plans";
/// How many letters of a plan's title the name of its file keeps.
const NAME_MOST: usize = 40;
/// How wide the list of agents is: the width of the model's list rows (`agent_list::WIDTH`) is more than a plan's menu needs.
const WIDTH: f32 = 240.0;
/// How wide what stands in a row of the list is: the menu pads its rows by 4 pt, a row by 8 pt on each side, and the menu keeps a column of 18 pt for the tick.
const INNER: f32 = WIDTH - 24.0 - 18.0;

/// What the card of `Save to file…` says of a name that cannot be used, or of a file that could not be written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// Nothing was typed.
    Empty,
    /// The name goes out of the folder of the Thread (an absolute path, `..`): the file stays in the folder.
    Away,
    /// The Thread has no folder here to write in (it works on another computer, or the folder is gone).
    NoFolder,
    /// A file of that name is there already: it is never written over.
    There(String),
    /// The name cannot be used on this computer (`files::names`: a colon, the name of a device, a dot at the end on Windows): why, as the words that follow a colon.
    Unfit(String),
    /// The disk said no: why, as `io_words::why` has it.
    Failed(String),
}

impl Refused {
    /// The words under the field of the card, a sentence in the Thread's own voice.
    pub(crate) fn words(&self) -> String {
        match self {
            Refused::Empty => tr!("Write a name for the file").to_string(),
            Refused::Away => tr!("The file stays in this folder: write a name inside it").to_string(),
            Refused::NoFolder => tr!("This Thread has no folder here to save in").to_string(),
            Refused::There(path) => tr_f!("{path} is there already. Write another name", path = path),
            Refused::Unfit(why) | Refused::Failed(why) => tr_f!("The plan was not saved: {why}", why = why),
        }
    }
}

/// The first line of a plan that has words, as a title: a heading without its marks, or a step without its number, a bullet and the marks that wrap it.
fn title_of(plan: &str) -> Option<String> {
    let line = plan.lines().map(str::trim).find(|line| line.chars().any(char::is_alphanumeric))?;
    let line = line.trim_start_matches('#').trim_start();
    let line = line.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['.', ')']).trim_start();
    let line = line.trim_start_matches(['-', '*', '+']).trim_start();
    let words: String = line.chars().filter(|c| !matches!(c, '`' | '*')).collect();
    let words = words.trim().to_string();
    (!words.is_empty()).then_some(words)
}

/// A name for a file out of words: the letters and digits of any script in lower case, one `-` where anything else stood between them, none at the ends, and no more than
/// `NAME_MOST` letters (cut by whole clusters, never in the middle of one).
fn slug(words: &str) -> String {
    // A letter written as a letter and its mark is one letter (`worktree::name::words_of` does the same): the mark is no letter, so left apart it would be a dash in the name.
    let words = crate::fold::form(words);
    let mut out = String::new();
    for c in words.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    crate::graphemes::head(&out, NAME_MOST).trim_end_matches('-').to_string()
}

/// The path that the card offers: `plans/` and the plan's title as a name, `plans/plan.md` where the plan has no words to take one from.
pub(crate) fn default_path(plan: &str) -> String {
    let name = title_of(plan).map(|title| slug(&title)).filter(|name| !name.is_empty()).unwrap_or_else(|| "plan".to_string());
    format!("{DIR}/{name}.md")
}

/// Where the name that was typed is, inside `folder`: the file and the words that name it. A name with no extension takes `.md`; an absolute name, or one that goes up
/// (`..`), is refused (the file is for the project's own folder), and so is a name that is nothing, and on Windows one that the system would keep as another name or as no file
/// (a colon, a name of a device, a dot at the end: `files::names::why_not`, which the Files panel's new file asks too), before the `.md` is added.
pub(crate) fn target_in(folder: &Path, typed: &str) -> Result<(PathBuf, String), Refused> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err(Refused::Empty);
    }
    let mut relative = PathBuf::new();
    for part in Path::new(typed).components() {
        match part {
            Component::Normal(name) => {
                if let Some(why) = crate::files::names::why_not(&name.to_string_lossy()) {
                    return Err(Refused::Unfit(why));
                }
                relative.push(name)
            }
            Component::CurDir => {}
            _ => return Err(Refused::Away),
        }
    }
    if relative.as_os_str().is_empty() {
        return Err(Refused::Empty);
    }
    if relative.extension().is_none() {
        relative.set_extension("md");
    }
    let shown = relative.to_string_lossy().replace('\\', "/");
    Ok((folder.join(relative), shown))
}

/// Writes `plan` as Markdown to the file that `typed` names inside `folder`, the folders on the way made, and says where it is (the name as it is shown). The file is made
/// only if it is not there (`create_new`), so that nothing a person has is written over; its last line ends with a line break.
pub(crate) fn save(folder: &Path, typed: &str, plan: &str) -> Result<String, Refused> {
    let (file, shown) = target_in(folder, typed)?;
    if !folder.is_dir() {
        return Err(Refused::NoFolder);
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|error| Refused::Failed(crate::io_words::why(&error)))?;
    }
    let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(&file).map_err(|error| match error.kind() {
        std::io::ErrorKind::AlreadyExists => Refused::There(shown.clone()),
        _ => Refused::Failed(crate::io_words::why(&error)),
    })?;
    out.write_all(format!("{}\n", plan.trim_end()).as_bytes()).map_err(|error| Refused::Failed(crate::io_words::why(&error)))?;
    Ok(shown)
}

/// The card that `Save to file…` opened under the row of a plan: the field with the name, and what the last Save said of it.
pub(in crate::chat_ui) struct Drawer {
    /// The row of the plan it is for.
    pub ix: usize,
    pub field: Entity<Field>,
    /// What the last Save was refused for, until the name is changed.
    pub said: Option<Refused>,
    _changes: gpui_kit::Subscription,
}

/// What the Thread holds of the doors out of a plan: the card of `Save to file…` while it is open, and where a file was just written (the button says `Saved` for a moment).
#[derive(Default)]
pub(in crate::chat_ui) struct Leaves {
    pub drawer: Option<Drawer>,
    pub saved: Option<(usize, std::time::Instant)>,
}

impl ChatView {
    /// The folder that the plan of this Thread is saved in: where the agent works on this computer, and none otherwise.
    pub(super) fn plan_folder(&self, cx: &App) -> Option<PathBuf> {
        let here = self.agent_is_here();
        self.terminal.read(cx).chat().and_then(|log| log.folder_text_here(here)).map(PathBuf::from)
    }

    /// `Save to file…` under the plan of the row `ix`: the card opens with the name that the plan's title gives, selected, and the keyboard is in it. A second press puts it away.
    pub(super) fn save_plan_open(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.leaves.drawer.as_ref().is_some_and(|drawer| drawer.ix == ix) {
            self.save_plan_close(cx);
            return;
        }
        let Some(plan) = self.terminal.read(cx).chat().filter(|log| door_at(log, ix) != Door::Shut).and_then(|log| log.items.get(ix)).and_then(text_of) else { return };
        let theme = self.theme;
        let field = cx.new(|cx| Field::new(tr!("plans/plan.md"), theme, 12.5, window, cx));
        field.update(cx, |field, cx| {
            field.preset(&default_path(&plan), window, cx);
            field.select_all(window, cx);
        });
        let changes = cx.subscribe(&field, |this, _, _: &crate::field::FieldEvent, cx| {
            if let Some(drawer) = this.leaves.drawer.as_mut() {
                drawer.said = None;
            }
            cx.notify();
        });
        let focus = field.read(cx).focus.clone();
        self.leaves.drawer = Some(Drawer { ix, field, said: None, _changes: changes });
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The card is put away: its words are not kept.
    pub(super) fn save_plan_close(&mut self, cx: &mut Context<Self>) {
        if self.leaves.drawer.take().is_some() {
            cx.notify();
        }
    }

    /// `Save` on the card (or Return in its field): the plan is written, and the card goes with the button saying `Saved`; a name that cannot be used, or a disk that says no,
    /// stays on the card under the field. Nothing is said to the agent and nothing is added to the Thread.
    pub(super) fn save_plan_press(&mut self, cx: &mut Context<Self>) {
        let Some((ix, typed)) = self.leaves.drawer.as_ref().map(|drawer| (drawer.ix, drawer.field.read(cx).text().to_string())) else { return };
        let plan = self.terminal.read(cx).chat().and_then(|log| log.items.get(ix)).and_then(text_of);
        let Some(plan) = plan else {
            self.save_plan_close(cx);
            return;
        };
        let result = match self.plan_folder(cx) {
            Some(folder) => save(&folder, &typed, &plan),
            None => Err(Refused::NoFolder),
        };
        match result {
            Ok(_) => {
                self.leaves.drawer = None;
                self.leaves.saved = Some((ix, widgets::now()));
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(COPIED).await;
                    this.update(cx, |this, cx| {
                        if this.leaves.saved.is_some_and(|(_, since)| widgets::now().saturating_duration_since(since) >= COPIED) {
                            this.leaves.saved = None;
                            cx.notify();
                        }
                    })
                    .ok();
                })
                .detach();
            }
            Err(refused) => {
                if let Some(drawer) = self.leaves.drawer.as_mut() {
                    drawer.said = Some(refused);
                }
            }
        }
        cx.notify();
    }

    /// The arrow's row of an agent was chosen: the plan of the row `ix` goes to a new Thread of agent `agent` (its id in the catalogue), in its field, unsent. The agent that
    /// this Thread is with is the main button's own act, and the window knows it by the same event. The door is read again, as the main button's is.
    pub(super) fn implement_plan_with(&mut self, ix: usize, agent: String, cx: &mut Context<Self>) {
        let plan = self.terminal.read(cx).chat().filter(|log| door_at(log, ix) == Door::Both).and_then(|log| log.items.get(ix)).and_then(text_of);
        if let Some(plan) = plan {
            cx.emit(ChatEvent::ImplementPlanWith { agent, draft: draft(&plan) });
        }
    }
}

#[cfg(test)]
impl ChatView {
    /// What the field of the card says, for a test: none while the card is not open.
    pub(in crate::chat_ui) fn leaves_field_text(&self, cx: &App) -> Option<String> {
        self.leaves.drawer.as_ref().map(|drawer| drawer.field.read(cx).text().to_string())
    }

    /// The name in the card is typed over, as a person selects it and types: the card is told of the change.
    pub(in crate::chat_ui) fn type_in_leaves_field(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(drawer) = &self.leaves.drawer {
            drawer.field.update(cx, |field, cx| {
                field.select_all(window, cx);
                field.type_text(text, window, cx);
            });
        }
    }
}

/// A quiet heading of the list.
fn heading(words: &'static str, theme: Theme) -> Div {
    div().w(px(INNER)).h(px(24.0)).flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(words)
}

/// A row of an agent in the list: its mark, its name, and at the right, quiet, `same agent` for the one this Thread is with.
fn agent_row(at: usize, row: &agent_list::AgentRow, theme: Theme) -> AnyElement {
    let slug = crate::probe::slug(&row.name, || "agent".to_string());
    let same = row.in_use.then(|| div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(tr!("same agent")));
    named(
        div()
            .id(("plan-with-row", at))
            .w(px(INNER))
            .h(px(crate::controls::MENU_ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(crate::mark::tile(20.0, crate::mark::auto_rgb(&row.name), agent_list::face_of(&row.name), None, theme, ("plan-with-mark", at)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(row.name.clone())))
            .children(same),
        move || format!("chat-plan-with-{slug}"),
    )
    .into_any_element()
}

/// The list that the arrow opens, for the plan of the row `ix`: `Implement with`, the agents that are here (the one in use first, as the list of the head has them), and a foot
/// that says what goes along and that nothing is sent. A choice puts the list away and asks for the Thread (`implement_plan_with`).
pub(super) fn with_menu(
    list: agent_list::AgentList,
    key: String,
    ix: usize,
    theme: Theme,
    view: &WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let view = view.clone();
    move |menu, _, _| {
        let mut menu = menu.min_w(px(WIDTH)).max_w(px(WIDTH));
        let head_key = key.clone();
        menu = menu.item(crate::controls::menu_item(move |_, _| named(heading(tr!("Implement with"), theme), { let key = head_key.clone(); move || format!("chat-plan-with-{key}") })).disabled(true));
        for (at, row) in list.rows.iter().enumerate() {
            let (id, shown, view) = (row.id.clone(), row.clone(), view.clone());
            menu = menu.item(crate::controls::menu_item(move |_, _| agent_row(at, &shown, theme)).checked(row.in_use).on_click(move |_, _, cx| {
                view.update(cx, |this, cx| this.implement_plan_with(ix, id.clone(), cx)).ok();
            }));
        }
        let foot_key = key.clone();
        menu.separator().item(
            crate::controls::menu_item(move |_, _| {
                let key = foot_key.clone();
                named(
                    div()
                        .w(px(INNER))
                        .pb(px(design::XS))
                        .text_size(px(11.5))
                        .line_height(relative(1.4))
                        .text_color(theme.text_dim)
                        .child(tr!("The plan and the to-dos go into the new Thread's field. Nothing is sent.")),
                    move || format!("chat-plan-with-foot-{key}"),
                )
            })
            .disabled(true),
        )
    }
}

/// The card that `Save to file…` opens, under the row of buttons: what it is, the field with the name, what the last Save said of it, and `Cancel` and `Save`. A script
/// knows it as `chat-plan-save-card-KEY`, its field as `chat-plan-save-field-KEY` and its buttons as `chat-plan-save-cancel-KEY` and `chat-plan-save-ok-KEY`.
pub(super) fn drawer(key: &str, ix: usize, folder: &str, field: &Entity<Field>, said: Option<&Refused>, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let (cancel_view, save_view, keys_view) = (view.clone(), view.clone(), view.clone());
    let (cancel_key, save_key, field_key, card_key) = (key.to_string(), key.to_string(), key.to_string(), key.to_string());
    let title = tr_f!("Save the plan as Markdown in {folder}", folder = thread_card::folder_cut(folder, 36));
    let field = named(
        div()
            .id(("plan-save-field", ix))
            .w_full()
            .h(px(thread_card::ROW))
            .px(px(thread_card::SIDE))
            .flex()
            .items_center()
            .on_key_down(move |event, _, cx| {
                // Return saves and Escape puts the card away: the field leaves both to who holds it (`Field`), and they stop here, so that Escape does not reach the turn.
                match event.keystroke.key.as_str() {
                    "enter" => {
                        keys_view.update(cx, |this, cx| this.save_plan_press(cx)).ok();
                        cx.stop_propagation();
                    }
                    "escape" => {
                        keys_view.update(cx, |this, cx| this.save_plan_close(cx)).ok();
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            })
            .child(field.clone()),
        move || format!("chat-plan-save-field-{field_key}"),
    );
    let said = said.map(|refused| {
        named(
            div().w_full().px(px(thread_card::SIDE)).pb(px(S1)).text_size(px(thread_card::FIGURE)).line_height(px(thread_card::LINE)).text_color(theme.warn).child(SharedString::from(refused.words())),
            move || format!("chat-plan-save-said-{card_key}"),
        )
    });
    let cancel = named(
        thread_card::action(("plan-save-cancel", ix), "chat-plan-save-cancel", tr!("Cancel"), dim(theme)).on_click(move |_: &ClickEvent, _, cx| {
            cancel_view.update(cx, |this, cx| this.save_plan_close(cx)).ok();
        }),
        move || format!("chat-plan-save-cancel-{cancel_key}"),
    );
    let ok = named(
        thread_card::action(("plan-save-ok", ix), "chat-plan-save-ok", tr!("Save"), theme.text).on_click(move |_: &ClickEvent, _, cx| {
            save_view.update(cx, |this, cx| this.save_plan_press(cx)).ok();
        }),
        move || format!("chat-plan-save-ok-{save_key}"),
    );
    ThreadCard::new(Seat::Thread, theme)
        .named(format!("chat-plan-save-card-{key}"))
        .head(Head::new(("plan-save-head", ix), title))
        .parts([field.into_any_element()])
        .parts(said)
        .foot(Foot::new().actions([cancel.into_any_element(), ok.into_any_element()]))
        .element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-plan-leaves-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_name_of_a_plan_is_its_title_in_the_plans_folder() {
        assert_eq!(default_path("# Tidy the parser\n\n1. Read it\n"), "plans/tidy-the-parser.md", "a heading, its marks taken off");
        assert_eq!(default_path("1. Read `src/parse.rs`\n2. Split `parse` in two\n"), "plans/read-src-parse-rs.md", "a step: its number and its backticks do not stand in a name");
        assert_eq!(default_path("\n\n- **Split** the parser\n"), "plans/split-the-parser.md", "a bullet and its bold marks too, and blank lines before it");
        assert_eq!(default_path("# План разбора\n"), "plans/план-разбора.md", "any script: the letters stay, in lower case");
        assert_eq!(default_path("```\n```\n"), "plans/plan.md", "nothing to take a name from");
        assert_eq!(default_path(""), "plans/plan.md");
        let long = default_path(&format!("# {}", "word ".repeat(40)));
        assert!(long.len() <= DIR.len() + 1 + NAME_MOST + ".md".len() && long.ends_with("word.md"), "cut at the letters it keeps, and no dash left at the end: {long}");
    }

    #[test]
    fn a_name_is_a_path_inside_the_folder_with_the_extension_of_markdown() {
        let folder = Path::new("/work/alpha");
        assert_eq!(target_in(folder, "plans/a.md"), Ok((PathBuf::from("/work/alpha/plans/a.md"), "plans/a.md".to_string())));
        assert_eq!(target_in(folder, "  notes  "), Ok((PathBuf::from("/work/alpha/notes.md"), "notes.md".to_string())), "spaces round it go, and an extension is added where there is none");
        assert_eq!(target_in(folder, "./plans/b.txt"), Ok((PathBuf::from("/work/alpha/plans/b.txt"), "plans/b.txt".to_string())), "the person's own extension stays");
        for away in ["/etc/passwd", "../outside.md", "plans/../../outside.md", "~/x.md"] {
            let got = target_in(folder, away);
            // `~` is an ordinary name for a path: it stays a folder of the project and is not the home folder.
            if away.starts_with('~') {
                assert!(got.is_ok(), "{away}: {got:?}");
            } else {
                assert_eq!(got, Err(Refused::Away), "{away}");
            }
        }
        assert_eq!(target_in(folder, ""), Err(Refused::Empty));
        assert_eq!(target_in(folder, "   "), Err(Refused::Empty));
        assert_eq!(target_in(folder, "."), Err(Refused::Empty), "no name in it");
    }

    #[test]
    fn a_plan_is_written_whole_with_the_folders_on_the_way_and_never_over_a_file_that_is_there() {
        let folder = temp("write");
        let shown = save(&folder, "plans/a plan.md", "# Tidy\n\n1. Read\n2. Split\n\n").expect("saved");
        assert_eq!(shown, "plans/a plan.md");
        let written = std::fs::read_to_string(folder.join("plans/a plan.md")).unwrap();
        assert_eq!(written, "# Tidy\n\n1. Read\n2. Split\n", "the plan as it was worded, ended by one line break");
        // The second time the name is taken: nothing is written over it.
        assert_eq!(save(&folder, "plans/a plan.md", "something else"), Err(Refused::There("plans/a plan.md".into())));
        assert_eq!(std::fs::read_to_string(folder.join("plans/a plan.md")).unwrap(), written, "the first file is as it was");
        // A folder that is not there is said, and nothing is made.
        let gone = folder.join("gone");
        assert_eq!(save(&gone, "x.md", "plan"), Err(Refused::NoFolder));
        assert!(!gone.exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn every_refusal_has_words_that_say_what_to_do() {
        for refused in [Refused::Empty, Refused::Away, Refused::NoFolder, Refused::There("plans/a.md".into()), Refused::Unfit("a name cannot hold a colon here".into()), Refused::Failed("permission denied".into())] {
            let words = refused.words();
            assert!(!words.is_empty() && !words.ends_with('.'), "{refused:?}: {words}");
        }
        assert!(Refused::There("plans/a.md".into()).words().contains("plans/a.md"), "it names the file");
        assert!(Refused::Failed("permission denied".into()).words().contains("permission denied"), "and the disk's own reason");
    }
}

#[cfg(test)]
mod windows_names_tests;

#[cfg(test)]
mod form_tests;
