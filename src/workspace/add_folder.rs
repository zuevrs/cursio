//! `Add folder…` in the head menu of a Thread (b4764): a folder that the person wants an agent to be able to work in besides the one it was started in.
//!
//! The protocol has one place for it, `additionalDirectories` in the request that begins a session (`session/new`), and an agent that lists it among its session capabilities takes it there and
//! nowhere else (`vendors::session_reach`; the Thread asks the agent again when it begins, as for every other act). A session that is running cannot be given a folder, so the line says what it
//! does, `applies to the next Thread`: the folder is kept here, and the next Thread of the same agent that this window begins is told it (`line_for_new_pane`, `agents::with_extra_folders`,
//! `cursio acp --add-dir`). It is told once: the Thread after that has to be asked again, and a Thread that goes back to an old session (`--resume`, `--fork`) is none that begins.
//! Nothing is written in the agent's files. The screens' own `/add-dir` and `/directory` stay what they were, a door to the agent's own screen.

use super::*;
use crate::sessions::Product;
use crate::vendors::{VendorId, session_reach};

/// What the line says beside its name: a folder is told to an agent as a session begins, so the Thread that is open is not given it.
pub(super) const NEXT_THREAD: &str = tr_const!("applies to the next Thread");

impl Workspace {
    /// The agent of the Thread in the pane `id`, when that agent takes more folders than the one it works in: it lists `additionalDirectories`, or its own start line has a flag for them (`session_reach`). None for a Terminal, for a
    /// Thread of any other agent, and in the window of another computer, whose agent could not see a folder chosen on this Mac.
    pub(super) fn folder_taker_of(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Product> {
        if self.machine.is_some() || !self.panes.get(&id)?.shows_chat() {
            return None;
        }
        let product = self.product_of_pane(id, cx)?;
        session_reach::of(product.id()).takes_folders().then_some(product)
    }

    /// `Add folder…`: the system's dialog for folders (more than one may be chosen), and what it answers goes to `folders_chosen`. A pane whose agent takes none asks nothing.
    pub(super) fn add_folder(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(product) = self.folder_taker_of(id, cx) else { return };
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: false, directories: true, multiple: true, prompt: Some(tr!("Add").into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await {
                let _ = this.update_in(cx, |this, _, cx| this.folders_chosen(id, product, paths, cx));
            }
        })
        .detach();
    }

    /// The folders that were chosen are kept for the next Thread of `product`, and the pane says so. Only a folder that is there is kept (a script may answer the dialog with any path), a folder
    /// that is kept already is not kept twice, and a choice with nothing new in it says nothing.
    pub(super) fn folders_chosen(&mut self, pane: PaneId, product: Product, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let mut added = Vec::new();
        for path in paths {
            if path.is_absolute() && super::project_follow::folder_asked(&path) == Some(true) && !self.added_folders.iter().any(|(who, kept)| *who == product.id() && *kept == path) && !added.contains(&path) {
                added.push(path);
            }
        }
        if added.is_empty() {
            return;
        }
        let what = match added.as_slice() {
            [one] => one.file_name().map_or_else(|| one.display().to_string(), |name| name.to_string_lossy().into_owned()),
            many => tr_n!(many.len(), "{n} folder", "{n} folders"),
        };
        self.added_folders.extend(added.into_iter().map(|path| (product.id(), path)));
        let line = tr_f!("{what} will be given to the next {agent} Thread", what = what, agent = product.name());
        self.say(pane, line.clone(), false, cx);
        cx.emit(WorkspaceEvent::Tell(line));
    }

    /// The line that begins a Thread, with the folders that the person added for the next Thread of its agent (`--add-dir`) as Cursio's own words: they are taken out of what is kept, so that
    /// the Thread after this one is given none. A line that begins no Thread, a Thread of an agent that nothing was added for, and one that goes back to an older session (`--resume`, `--fork`)
    /// are as they were, and what was added for the agent waits for the Thread that does begin.
    pub(super) fn with_added_folders(&mut self, line: String) -> String {
        if self.added_folders.is_empty() || line.contains(" --resume ") || line.contains(" --fork ") {
            return line;
        }
        let Some(card) = agent_of_line(&line) else { return line };
        let (mine, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.added_folders).into_iter().partition(|(who, _)| *who == card);
        self.added_folders = others;
        let folders: Vec<PathBuf> = mine.into_iter().map(|(_, folder)| folder).collect();
        crate::agents::with_extra_folders(&line, &folders)
    }
}

/// The agent that the line of a Thread starts: the card that the words behind its ` -- ` name (`config::card_of_line`) and, where they name none (a wrapper that the person made of the
/// command), the name that the entry gives the Thread before the bracket of a suffix (`--name "Claude Code (chat)"`). The pane that offered `Add folder…` knows its agent by what the
/// Thread said (`product_of_pane`), so the Thread that begins is known by what the person called it as well: a folder that was promised to it is not lost on a command it does not know.
fn agent_of_line(line: &str) -> Option<VendorId> {
    crate::config::card_of_line(line).or_else(|| {
        let own = &line[..line.find(" -- ")?];
        let rest = own[own.find("--name ")? + "--name ".len()..].trim_start();
        let name = match rest.strip_prefix('"') {
            Some(quoted) => quoted.split('"').next()?,
            None => rest.split_whitespace().next()?,
        };
        Product::named(name.split(" (").next().unwrap_or(name)).map(|product| product.id())
    })
}
