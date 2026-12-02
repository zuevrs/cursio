//! What the remark key keeps of the panes and of the scene (`remarks.rs`: `panes.txt` and `scene.txt`): two short reports that say what is there and carry nothing of what is
//! in it. A pane is a Terminal, a Thread or a Browser and is told by its kind and its number, never by what it shows, what was typed in it or where it runs.
//!
//! `panes.txt` has a line for each tab, `tab N: panes=COUNT active=YES`, and under it a line for each pane, `pane ID: KIND front=YES` (`front` is the pane that is in front of its tab).
//! The kinds are `browser`, `thread`, `terminal`, and `terminal+thread` for a Terminal that has a Thread behind it.

use super::*;

impl Workspace {
    /// The panes of every tab by kind, and which one is in front: a line for each tab and a line under it for each pane. Nothing of the content of a pane is in it.
    pub(crate) fn remark_panes(&self) -> String {
        let mut out = String::new();
        for (ix, tab) in self.tabs.iter().enumerate() {
            let ids: Vec<PaneId> = self.float.panes(tab).into_iter().collect();
            out.push_str(&format!("tab {ix}: panes={} active={}\n", ids.len(), ix == self.active));
            for id in ids {
                out.push_str(&format!("  pane {id}: {} front={}\n", self.remark_kind(id), id == tab.focused));
            }
        }
        if self.tabs.is_empty() {
            out.push_str("no tabs\n");
        }
        out
    }

    /// What kind a pane is: the Browser's, the Thread's where the conversation is what it shows, and a Terminal's otherwise (with a mark where a Thread is behind it).
    fn remark_kind(&self, id: PaneId) -> &'static str {
        if self.is_browser_pane(id) {
            return "browser";
        }
        match self.panes.get(&id) {
            Some(pane) if pane.shows_chat() => "thread",
            Some(pane) if pane.chat.is_some() => "terminal+thread",
            _ => "terminal",
        }
    }

    /// The scene behind the Threads and what makes it: the one that a Thread with nothing of its own wears now, the setting, and whether the card is trying one, a project or a Thread has
    /// one of its own, and the window moves. The word of a scene is its key, which is no path.
    pub(crate) fn remark_scene(&self) -> String {
        use crate::chat_ui::backdrops;
        let preview = backdrops::preview().map_or_else(|| "none".to_string(), |trying| trying.word().to_string());
        let yes = |is: bool| if is { "yes" } else { "no" };
        format!(
            "scene: {}\nsetting: {}\npreview: {preview}\nprojects with a scene of their own: {}\nthreads with a scene of their own: {}\nmotion: {}\n",
            backdrops::worn_in(|| None, || None).word(),
            self.config.thread_background.word(),
            yes(self.config.projects_say_thread_background()),
            yes(backdrops::thread_scene::any()),
            if widgets::moves() { "on" } else { "off" },
        )
    }
}
