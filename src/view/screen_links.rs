//! The links on a pane's screen, for `Open a link on the screen...` (`links::screen`, b3628): the pane reads its own screen, and opens the one that is picked as a Command-click on it would.

use super::*;
use crate::links::apps::{self, Door};
use crate::links::screen::{self, Found};

impl TerminalView {
    /// The links of the screen that is drawn now, the one nearest its foot first: the addresses and the links a program marked that a click would open (the setting `Links that open apps`
    /// leaves out the kinds it refuses, as it leaves them as text on the screen), and the paths of files that are there. Those paths are this Mac's, so a pane of another computer, or one
    /// whose program is the way to another computer, lists none (`links::file_at` asks the same); its addresses are listed all the same.
    pub(crate) fn screen_links(&self, cx: &App) -> Vec<Found> {
        let terminal = self.terminal.read(cx);
        let paths_are_here = self.far.is_none() && !terminal.process.as_deref().is_some_and(links::paths::is_a_way_to_another_computer);
        let texts: Vec<screen::Text> = {
            let term = terminal.term.lock();
            self.screen_line_starts(&term).into_iter().map(|start| screen::Text::read(&term, start)).collect()
        };
        let folder = terminal.cwd.as_deref().filter(|_| paths_are_here);
        let project = folder.and_then(links::paths::project_of);
        let mut found = screen::found_in(&texts, folder, project.as_deref());
        let trusted = apps::trusted();
        found.retain(|each| each.file.is_some() || apps::door(self.app_links, &trusted, &each.uri) != Door::Refuse);
        found
    }

    /// A link of that list is opened as a Command-click on it opens it (`open_target`).
    pub(crate) fn open_found(&mut self, found: &Found, cx: &mut Context<Self>) {
        self.open_target(&found.uri, found.file.as_ref(), cx);
    }
}
