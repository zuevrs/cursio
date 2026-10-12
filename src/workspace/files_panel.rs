use super::*;
use crate::watch;

/// What follows the files of the project while the card is open, so that what the card shows is not left to a timer
/// alone: the folder is listened to (see `watch`), and what an agent says is taken for a sign that it wrote something.
pub(super) struct Live {
    /// The project on this computer that is listened to, and what listens.
    heard: Option<Heard>,
    /// The project that was last tried, whether or not it could be listened to: not tried again at every frame.
    tried: Option<PathBuf>,
    /// What agents said, as the wakes they may make: at once for the first, and no more than one a second.
    nudge: watch::Debounce,
    nudging: Option<Task<()>>,
}

/// The listening to a folder, and the task that carries what is heard to the window.
struct Heard {
    _watch: watch::Watch,
    _task: Task<()>,
}

impl Default for Live {
    fn default() -> Live {
        Live { heard: None, tried: None, nudge: watch::Debounce::new(Duration::ZERO, NUDGE_EVERY), nudging: None }
    }
}

impl Live {
    /// Whether the folder is listened to: the timer is then only the net under what the listening misses.
    pub(super) fn listening(&self) -> bool {
        self.heard.is_some()
    }
}

/// The most often what an agent says wakes the card.
const NUDGE_EVERY: Duration = Duration::from_secs(1);

/// How long the timer of the files waits before it looks again: the files of another computer that have not come yet
/// are looked for quickly, a folder that is listened to is looked at now and then as a net, and any other is looked at
/// every little while, as it always was.
fn tick_every(listening: bool, waiting: bool) -> Duration {
    if waiting {
        FILES_QUICKLY
    } else if listening {
        FILES_SLOW
    } else {
        FILES_EVERY
    }
}

/// How long the timer of the files sleeps in one go: never as long as the net under a folder that is listened to, as
/// the folder that is shown when it wakes may be another than the one the wait was worked out for (a pane that goes
/// from a clone to a folder that is none would be looked at half a minute late).
fn nap(listening: bool, waiting: bool) -> Duration {
    tick_every(listening, waiting).min(FILES_EVERY)
}

/// Whether the timer looks now, when it woke `ago` after the last look (never looked, at first): as often as the folder
/// that is shown now is looked at.
fn tick_due(ago: Option<Duration>, listening: bool, waiting: bool) -> bool {
    ago.is_none_or(|ago| ago >= tick_every(listening, waiting))
}

impl Workspace {
    // ---- the files ---------------------------------------------------------

    /// Shows the files of the project beside the panes, or puts them away.
    pub fn toggle_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.open = !self.files.open;
        if !self.files.open {
            self.files.watch = None;
            // Nothing is listened to where nothing is looked at.
            self.files.live = Live::default();
            self.files_menu = None;
            self.files.card.put_away();
            // The keyboard does not stay in a place that is not there.
            if self.files.search.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window)) {
                self.focus_current(window, cx);
            }
        }
        self.touch(cx);
        cx.notify();
    }

    /// Whether the pane the keyboard is in runs an agent: what a file is
    /// named to is told by it.
    fn focused_runs_agent(&self, cx: &gpui_kit::App) -> bool {
        let Some(pane) = self.focused_pane() else {
            return false;
        };
        let terminal = pane.terminal.read(cx);
        terminal.exited.is_none()
            && !terminal.lost
            && (terminal.status.is_some() || terminal.process.as_deref().is_some_and(|process| self.is_agent(process)))
    }

    /// Keeps the files on the project of the pane the keyboard is in, as that
    /// pane moves from folder to folder or another pane is in front, and has
    /// them read again now and then. Called with every frame; it does
    /// something only when something is different.
    pub(super) fn follow_files(&mut self, cx: &mut Context<Self>) {
        self.follow_files_tree(cx);
        self.follow_live(cx);
        self.sync_files_list(cx);
        if self.files.open {
            self.card_follow(cx);
        }
    }

    fn follow_files_tree(&mut self, cx: &mut Context<Self>) {
        if !self.files.open {
            return;
        }
        if self.files.watch.is_none() {
            self.files.watch = Some(cx.spawn(async move |this, cx| {
                let mut wait = FILES_EVERY;
                let mut looked = None::<Instant>;
                loop {
                    cx.background_executor().timer(wait).await;
                    let Ok((shown, next)) = this.update(cx, |this, cx| {
                        let (listening, waiting) = (this.files.live.listening(), this.files_waiting());
                        if tick_due(looked.map(|at| at.elapsed()), listening, waiting) {
                            looked = Some(Instant::now());
                            this.files_tick(cx);
                        }
                        (this.files.open, nap(this.files.live.listening(), this.files_waiting()))
                    }) else {
                        break;
                    };
                    if !shown {
                        break;
                    }
                    wait = next;
                }
            }));
        }
        // What a machine over there has is asked of it.
        if self.machine.is_some() {
            self.follow_files_far(cx);
            return;
        }
        let cwd = self.current_directory(cx);
        if cwd == self.files.following {
            return;
        }
        self.files.following = cwd.clone();
        let Some(cwd) = cwd else {
            self.files.tree = None;
            return;
        };
        let root = files::root_of(&cwd);
        let mut another = false;
        match self.files.tree.as_mut() {
            Some(tree) if tree.root() == root => tree.reveal(&cwd),
            _ => {
                let mut tree = files::Tree::new(root);
                tree.reveal(&cwd);
                self.files.tree = Some(tree);
                another = true;
            }
        }
        // What was typed to find a file is looked for in this project now.
        if another {
            self.files.index = None;
            self.files.reading = None;
            self.search_changed(cx);
            self.files.changes_at = None;
            self.files.changed_only = false;
            self.ask_changes(cx);
        }
        // Where the pane is should be in view.
        if let Some(line) = self.files.tree.as_ref().and_then(|tree| tree.line_of(&cwd)) {
            self.scroll_files_to(line, cx);
        }
    }

    /// The tree of the library the rows of the files are drawn by, made the first time it is wanted. When one of
    /// its folders is opened or shut (by a click, or by the keys) the files are told, and open or shut it.
    fn files_list(&mut self, cx: &mut Context<Self>) -> Entity<TreeState> {
        if let Some(list) = &self.files.list {
            return list.clone();
        }
        let list = cx.new(|cx| TreeState::new(cx));
        cx.subscribe(&list, |this, _, event: &TreeEvent, cx| this.files_list_event(event, cx)).detach();
        self.files.list = Some(list.clone());
        list
    }

    /// A folder was opened or shut in the tree of the library: the files are told, which read what is in it, here
    /// or over there, and the rows are made again from them.
    fn files_list_event(&mut self, event: &TreeEvent, cx: &mut Context<Self>) {
        let (id, open) = match event {
            TreeEvent::Expanded(id) => (id, true),
            TreeEvent::Collapsed(id) => (id, false),
        };
        if !files_list::is_path(id) {
            return;
        }
        let path = PathBuf::from(id.as_ref());
        if let Some(tree) = self.files.tree.as_mut()
            && tree.is_open(&path) != open
        {
            tree.toggle(&path);
        }
        // What is over there is asked for now, and the folder says so until it has come.
        self.read_far(cx);
        self.sync_files_list(cx);
        cx.notify();
    }

    /// Has the tree of the library show the rows of the files as they are now, when they are not as they were:
    /// the row that is picked is the folder of the pane, and stays where a click put it until that moves.
    fn sync_files_list(&mut self, cx: &mut Context<Self>) {
        if !self.files.open || self.files.card.view != card::View::Files {
            return;
        }
        let Some(tree) = self.files.tree.as_ref() else {
            return;
        };
        let only = self.files.changed_only && tree.changed() > 0;
        let rows = if only { tree.changed_rows() } else { tree.rows() };
        let here = self.files.following.clone();
        let signature = files_list::signature(tree, &rows, here.as_deref(), only);
        if self.files.list.is_some() && signature == self.files.list_made {
            return;
        }
        let items = files_list::items(&rows, tree.root());
        *self.files.looks.borrow_mut() = files_list::looks(tree, &rows);
        self.files.list_rows = rows.len();
        self.files.list_made = signature;
        let moved = here != self.files.list_here;
        let here_id = here.as_ref().map(|path| SharedString::from(path.to_string_lossy().into_owned()));
        self.files.list_here = here;
        let list = self.files_list(cx);
        list.update(cx, |list, cx| {
            let kept = list.selected_item().map(|item| item.id.clone());
            list.set_items(items, cx);
            let picked = if moved { here_id.clone().or(kept) } else { kept.or(here_id.clone()) };
            if let Some(id) = picked {
                list.set_selected_item(Some(&TreeItem::new(id, "")), cx);
            }
        });
    }

    /// Takes the tree of the files to a row, the least that shows it.
    fn scroll_files_to(&mut self, line: usize, cx: &mut Context<Self>) {
        let list = self.files_list(cx);
        list.update(cx, |list, _| list.scroll_to_item(line, ScrollStrategy::Nearest));
    }

    /// What is done every little while for the files that are shown: the open
    /// folders are read again, here or over there.
    fn files_tick(&mut self, cx: &mut Context<Self>) {
        self.card_follow(cx);
        if self.machine.is_some() {
            // What could not be asked is asked again, a little later.
            if self.files.trouble.is_some() && self.files.finding.is_none() {
                self.files.following = None;
                cx.notify();
            }
            self.read_far(cx);
            self.ask_changes(cx);
            return;
        }
        if let Some(tree) = self.files.tree.as_mut()
            && tree.refresh()
        {
            cx.notify();
        }
        self.ask_changes(cx);
    }

    /// Whether something that was asked of another computer has not come yet.
    fn files_waiting(&self) -> bool {
        self.machine.is_some()
            && (self.files.finding.is_some()
                || self.files.reading_far.is_some()
                || self.files.tree.as_ref().is_some_and(|tree| tree.is_waiting()))
    }

    // ---- as they change ----------------------------------------------------

    /// Has the folder of the project that is shown listened to while the card is open, and lets go of it when the card
    /// is put away or the project is another: one at a time. Called with every frame; it does something only when
    /// the project is different. A project on another computer is not heard from here (it is asked of, on the timer
    /// and when its agent speaks), nor is a folder that is no clone, or one that the system will not be listened to
    /// in: they are looked at on the timer, as they were.
    fn follow_live(&mut self, cx: &mut Context<Self>) {
        let wanted = if self.files.open && self.machine.is_none() { self.files.tree.as_ref().map(|tree| tree.root()) } else { None };
        if self.files.live.tried.as_deref() == wanted {
            return;
        }
        let wanted = wanted.map(Path::to_path_buf);
        self.files.live.heard = None;
        self.files.live.tried = wanted.clone();
        let Some(root) = wanted else { return };
        match watch::start(&root) {
            Ok((watch, mut woken)) => {
                let task = cx.spawn(async move |this, cx| {
                    use futures::StreamExt as _;
                    while woken.next().await.is_some() {
                        if this.update(cx, |this, cx| this.card_woken(cx)).is_err() {
                            break;
                        }
                    }
                });
                self.files.live.heard = Some(Heard { _watch: watch, _task: task });
            }
            Err(why) => log::info!("the files of {} are not listened to: {why}", root.display()),
        }
    }

    /// How long a thing that is looked at again by itself is believed, when it is looked at because of a wake as well:
    /// what the timer would do, as often, until the folder is listened to, and then only as a net.
    pub(super) fn safety_net(&self, polled: Duration) -> Duration {
        if self.files.live.listening() { FILES_SLOW } else { polled }
    }

    /// Something changed in the project, as the folder was heard to, or as an agent in it said: what the card shows
    /// of it is looked at again now, and not when the timer comes round. The folders that are open are read, and git is
    /// asked what has changed; when it has said, the change that is looked at and the counts of the list follow it
    /// (see `changes_came`).
    pub(super) fn card_woken(&mut self, cx: &mut Context<Self>) {
        if !self.files.open {
            return;
        }
        self.files.card.woke();
        if self.machine.is_some() {
            self.read_far(cx);
        } else if let Some(tree) = self.files.tree.as_mut()
            && tree.refresh()
        {
            cx.notify();
        }
        self.ask_changes_now(cx);
    }

    /// An agent said how it is, or began or ended a conversation, in a pane: when it is in the project that is shown
    /// it may have written to it, and where the files are not heard (a computer over ssh) that is all there is to
    /// tell. The first word wakes the card at once, and a burst of them is a wake a second.
    pub(super) fn nudge_card(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        if !self.files.open {
            return;
        }
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root()) else { return };
        let in_front = self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane);
        let in_project = self
            .panes
            .get(&pane)
            .is_some_and(|held| held.terminal.read(cx).cwd.as_deref().is_some_and(|cwd| cwd.starts_with(root)));
        if !in_front && !in_project {
            return;
        }
        self.files.live.nudge.event(Instant::now());
        self.nudge_due(cx);
    }

    /// Wakes the card when what agents said has waited long enough, and has the next wake that is due made when the
    /// time comes.
    fn nudge_due(&mut self, cx: &mut Context<Self>) {
        if self.files.live.nudge.take(Instant::now()) {
            self.card_woken(cx);
        }
        if self.files.live.nudging.is_some() {
            return;
        }
        let Some(due) = self.files.live.nudge.due() else { return };
        self.files.live.nudging = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(due.saturating_duration_since(Instant::now())).await;
            let _ = this.update(cx, |this, cx| {
                this.files.live.nudging = None;
                this.nudge_due(cx);
            });
        }));
    }

    /// The files of a machine over there: the project of the folder of the
    /// pane in front is asked of it, and the folders that are open are read
    /// there, out of the way of the window.
    fn follow_files_far(&mut self, cx: &mut Context<Self>) {
        let Some(far) = self.far.clone() else {
            let said = "This computer is not in the config any more.".to_string();
            if self.files.trouble.as_ref() != Some(&said) {
                self.files.trouble = Some(said);
            }
            return;
        };
        let cwd = self.front_folder(cx);
        if cwd == self.files.following {
            return;
        }
        self.files.following = cwd.clone();
        let Some(cwd) = cwd else {
            self.files.tree = None;
            return;
        };
        // Still in the project that is shown: the tree is only taken to the folder.
        if let Some(tree) = self.files.tree.as_mut()
            && cwd.starts_with(tree.root())
        {
            tree.reveal(&cwd);
            let line = tree.line_of(&cwd);
            if let Some(line) = line {
                self.scroll_files_to(line, cx);
            }
            self.read_far(cx);
            return;
        }
        if self.files.finding.is_some() {
            // What is being asked is for another folder: it is asked again when it is back.
            self.files.following = None;
            return;
        }
        let asked = cwd.clone();
        self.files.finding = Some(cx.spawn(async move |this, cx| {
            let dir = far::text_of(&asked);
            let told = cx.background_executor().spawn(async move { far.ask(Question::Root { dir }) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.finding = None;
                this.far_found(&asked, told, cx);
            });
        }));
    }

    /// The other computer said which project a folder is in.
    fn far_found(&mut self, asked: &Path, told: Result<far::Told, String>, cx: &mut Context<Self>) {
        // The pane moved on while it was being asked.
        if self.files.following.as_deref() != Some(asked) {
            self.files.following = None;
            cx.notify();
            return;
        }
        let told = match told {
            Ok(told) => told,
            Err(why) => {
                // Asked again after a while, by the look at the files every little while.
                self.files.trouble = Some(why);
                cx.notify();
                return;
            }
        };
        self.files.trouble = None;
        if let Some(home) = told.home.as_deref() {
            self.projects.far_home = Some(PathBuf::from(home));
        }
        let Some(root) = told.root.as_deref().map(PathBuf::from) else {
            return;
        };
        let mut another = false;
        match self.files.tree.as_mut() {
            Some(tree) if tree.root() == root => tree.reveal(asked),
            _ => {
                let mut tree = files::Tree::far(root);
                tree.set_branch(told.branch.clone());
                tree.reveal(asked);
                self.files.tree = Some(tree);
                another = true;
            }
        }
        if another {
            self.files.index = None;
            self.files.reading = None;
            self.search_changed(cx);
            self.files.changes_at = None;
            self.files.changed_only = false;
            self.ask_changes(cx);
        }
        self.read_far(cx);
        cx.notify();
    }

    /// Asks the other computer what the folders that are open have, and the
    /// branch, all at once. What is asked is not asked again while it is on its way.
    fn read_far(&mut self, cx: &mut Context<Self>) {
        let Some(far) = self.far.clone() else { return };
        let Some(tree) = self.files.tree.as_ref() else { return };
        if self.files.reading_far.is_some() {
            return;
        }
        let root = tree.root().to_path_buf();
        let dirs = tree.wanted();
        let mut questions: Vec<Question> = dirs.iter().map(|dir| Question::List { dir: far::text_of(dir) }).collect();
        questions.push(Question::Branch { root: far::text_of(&root) });
        self.files.reading_far = Some(cx.spawn(async move |this, cx| {
            let answers = cx.background_executor().spawn(async move { far.ask_all(questions) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.reading_far = None;
                this.far_read(&root, &dirs, answers, cx);
            });
        }));
    }

    /// The other computer said what the folders have.
    fn far_read(&mut self, root: &Path, dirs: &[PathBuf], answers: Vec<Result<far::Told, String>>, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_mut() else { return };
        // Another project is shown now.
        if tree.root() != root {
            return;
        }
        let mut changed = false;
        let mut trouble = None;
        for (dir, answer) in dirs.iter().zip(&answers) {
            match answer {
                Ok(told) => changed |= tree.fill(dir, told.listing(dir)),
                Err(why) => trouble = Some(why.clone()),
            }
        }
        if let Some(Ok(told)) = answers.get(dirs.len()) {
            changed |= tree.set_branch(told.branch.clone());
        }
        if self.files.trouble != trouble {
            self.files.trouble = trouble;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    /// How wide the card of the files is, in a window this wide.
    pub(super) fn files_width(&self, window_width: f32) -> f32 {
        let most = (window_width * FILES_MOST).max(FILES_LEAST);
        self.files.width.unwrap_or(FILES_WIDTH).clamp(FILES_LEAST, most)
    }

    /// The edge of the card is being taken along: it is as wide as it is from
    /// the left of the window to the pointer. Letting go ends it.
    pub(super) fn drag_files(&mut self, event: &MouseMoveEvent, window_width: f32, cx: &mut Context<Self>) {
        if !self.files.resizing {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.files.resizing = false;
            self.touch(cx);
            cx.notify();
            return;
        }
        // The sidebar, when there is one, is what the card is measured from.
        let left = self.side_width(window_width);
        let most = ((window_width - left) * FILES_MOST).max(FILES_LEAST);
        self.files.width = Some((f32::from(event.position.x) - left - INSET).clamp(FILES_LEAST, most));
        cx.notify();
    }

    /// A click on a line of the files: a folder opens or closes, and a file
    /// is named on the line of the pane the keyboard is in.
    pub(super) fn file_clicked(&mut self, path: &Path, dir: bool, window: &mut Window, cx: &mut Context<Self>) {
        if dir {
            if let Some(tree) = self.files.tree.as_mut() {
                tree.toggle(path);
            }
            // What is over there is asked for now, and the folder says so until it has come.
            self.read_far(cx);
            cx.notify();
            return;
        }
        self.mention_path(path, window, cx);
    }

    /// Puts the name of a file or a folder on the line of the pane the
    /// keyboard is in, and the keyboard back there: with an `@` for an agent,
    /// and as a shell is told one for a shell. A pane that shows a conversation
    /// takes it in the field that is written in, not on the screen behind it.
    pub(super) fn mention_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let base = self.current_directory(cx).unwrap_or_default();
        let text = files::mention(path, &base, self.focused_runs_agent(cx));
        let chat = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone());
        if let Some(chat) = chat {
            chat.update(cx, |chat, cx| chat.add_text(&format!("{text} "), window, cx));
            self.focus_current(window, cx);
        } else if self.paste_into_focused(&text, cx) {
            self.focus_current(window, cx);
        }
    }

    // ---- finding a file ----------------------------------------------------

    /// Puts the keyboard where a file is looked for by a few letters of its
    /// name, with the files shown for it.
    pub fn find_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // What a machine over there has is looked through there.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        if !self.files.open {
            self.files.open = true;
            self.touch(cx);
        }
        let field = self.files_search(window, cx);
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        field.update(cx, |field, cx| field.select_all(window, cx));
        cx.notify();
    }

    /// The place a file is looked for in, made the first time it is wanted.
    fn files_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Field> {
        if let Some(field) = &self.files.search {
            return field.clone();
        }
        let theme = self.theme;
        let field = cx.new(|cx| Field::new("Find a file", theme, 12.5, window, cx));
        cx.subscribe_in(&field, window, |this, _, _: &FieldEvent, _, cx| this.search_changed(cx)).detach();
        self.files.search = Some(field.clone());
        field
    }

    /// What was typed to find a file.
    pub(super) fn files_query(&self, cx: &gpui_kit::App) -> String {
        self.files.search.as_ref().map(|field| field.read(cx).text().trim().to_string()).unwrap_or_default()
    }

    /// What is typed is different: what goes with it is looked for, in the
    /// files of the project that are read first when they have not been, or
    /// not lately.
    fn search_changed(&mut self, cx: &mut Context<Self>) {
        self.files.pick = 0;
        let query = self.files_query(cx);
        if query.is_empty() {
            self.files.found.clear();
            cx.notify();
            return;
        }
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else {
            return;
        };
        let stale = self.files.index.as_ref().is_none_or(|index| index.root != root || index.at.elapsed() > INDEX_FRESH);
        if stale && self.files.reading.is_none() {
            self.read_index(root, cx);
        }
        self.search_now(&query);
        cx.notify();
    }

    /// Reads the files of a project, out of the way of the window.
    fn read_index(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        let far = self.far.clone();
        self.files.reading = Some(cx.spawn(async move |this, cx| {
            let listed = {
                let root = root.clone();
                cx.background_executor()
                    .spawn(async move {
                        match far {
                            Some(far) => {
                                far.ask(Question::Index { root: far::text_of(&root) }).map(|told| told.files).unwrap_or_default()
                            }
                            None => files::index(&root),
                        }
                    })
                    .await
            };
            let _ = this.update(cx, |this, cx| {
                this.files.reading = None;
                this.files.index = Some(FilesIndex { root, files: Arc::new(listed), at: Instant::now() });
                let query = this.files_query(cx);
                this.search_now(&query);
                cx.notify();
            });
        }));
    }

    /// Looks, in the files that were read, for what goes with the query.
    fn search_now(&mut self, query: &str) {
        let root = self.files.tree.as_ref().map(|tree| tree.root());
        self.files.found = match &self.files.index {
            Some(index) if root == Some(index.root.as_path()) => files::find(&index.files, query, FOUND_MOST),
            _ => Vec::new(),
        };
        self.files.pick = self.files.pick.min(self.files.found.len().saturating_sub(1));
    }

    /// The file the keys are on among those found.
    fn picked_file(&self) -> Option<PathBuf> {
        let index = self.files.index.as_ref()?;
        let at = *self.files.found.get(self.files.pick)?;
        Some(index.root.join(index.files.get(at)?))
    }

    /// What was typed is taken back, and the keyboard goes back to the pane.
    pub(super) fn end_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.files.search.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// A key in the place where a file is looked for that is not for the
    /// text: Enter names the file that is picked, Esc gives the keyboard
    /// back, and the arrows pick another.
    pub(super) fn search_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.end_search(window, cx),
            "enter" => match self.picked_file() {
                Some(path) => {
                    self.mention_path(&path, window, cx);
                    if let Some(field) = self.files.search.clone() {
                        field.update(cx, |field, cx| field.clear(window, cx));
                    }
                }
                None => return,
            },
            "down" | "up" => {
                let last = self.files.found.len().saturating_sub(1);
                self.files.pick = if event.keystroke.key == "down" {
                    (self.files.pick + 1).min(last)
                } else {
                    self.files.pick.saturating_sub(1)
                };
                self.files.results.scroll_to_item(self.files.pick);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// A file that was found is clicked: its name goes on the line of the pane.
    pub(super) fn found_clicked(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.mention_path(path, window, cx);
        if let Some(field) = self.files.search.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timer_is_a_net_under_a_folder_that_is_listened_to_and_as_it_was_for_any_other() {
        // Without a listening (another computer, a folder that is no clone, the system refusing) the look is as often as ever.
        assert_eq!(tick_every(false, false), FILES_EVERY);
        assert_eq!(FILES_EVERY, Duration::from_secs(2));
        // With one it is a net: every half minute.
        assert_eq!(tick_every(true, false), FILES_SLOW);
        assert_eq!(FILES_SLOW, Duration::from_secs(30));
        // What has not come yet from another computer is looked for quickly, whatever else is so.
        assert_eq!(tick_every(false, true), FILES_QUICKLY);
        assert_eq!(tick_every(true, true), FILES_QUICKLY);
    }

    #[test]
    fn the_timer_wakes_often_and_looks_as_often_as_the_folder_that_is_shown_when_it_wakes() {
        let secs = Duration::from_secs;
        // It never sleeps as long as the net: the folder may be another when it wakes.
        assert_eq!(nap(true, false), FILES_EVERY);
        assert_eq!(nap(false, false), FILES_EVERY);
        assert_eq!(nap(false, true), FILES_QUICKLY);
        assert_eq!(nap(true, true), FILES_QUICKLY);
        // The first time it looks, whatever the folder.
        assert!(tick_due(None, true, false));
        assert!(tick_due(None, false, false));
        // A folder that is listened to is looked at as the net, half a minute after the look before.
        assert!(!tick_due(Some(secs(2)), true, false));
        assert!(!tick_due(Some(secs(29)), true, false));
        assert!(tick_due(Some(secs(30)), true, false));
        // Another that is not is looked at after two seconds, though the look before was waiting for the net.
        assert!(tick_due(Some(secs(2)), false, false));
        assert!(!tick_due(Some(Duration::from_millis(1_900)), false, false));
        assert!(tick_due(Some(FILES_QUICKLY), false, true));
    }

    #[test]
    fn what_agents_say_wakes_the_card_at_once_and_then_once_a_second() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut nudge = Live::default().nudge;
        nudge.event(at(0));
        assert!(nudge.take(at(0)), "the first word wakes at once");
        // A burst: a word every 50 ms for a second and a half, in the card's own debounce.
        let mut wakes = Vec::new();
        for ms in (50..1_500).step_by(50) {
            nudge.event(at(ms));
            if nudge.take(at(ms)) {
                wakes.push(ms);
            }
        }
        assert_eq!(wakes, [1_000]);
    }
}
