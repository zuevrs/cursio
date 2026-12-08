//! What started a Thread that an Automation's run made, in one muted line under its field (`strip::started_by_words`). The window knows which run began the pane (`runs::Run::why`);
//! the Thread words it and draws it first in the strip (`footer_bar`). A Thread that a person began has no line.

use super::*;

/// How the Thread asks the window what started the run that began its pane (`runs::Run::why`): none for a Thread that a person began.
pub type Source = std::rc::Rc<dyn Fn(&App) -> Option<String>>;

impl ChatView {
    /// Gives the Thread the window's answer to what started it. A Thread with none says nothing of the kind.
    pub fn set_started_source(&mut self, source: Source) {
        self.started_source = Some(source);
    }

    /// The strip's item for what started this Thread, when an Automation's run made it.
    pub(super) fn started_item(&self, cx: &App) -> Option<strip::StripItem> {
        let why = self.started_source.as_ref().and_then(|source| source(cx));
        strip::started_item(why.as_deref())
    }
}
