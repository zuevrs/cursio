//! A file drawn by a viewer of a Luau plugin (`[[file_viewers]]`, `Open with TITLE`): the peek opens on the file as for any file, the window reads the file for the viewer (`viewer_grant`: one file, the head of
//! it, as text), the plugin's code draws it in the window's half (`Order::View`), and what comes back is the document that the peek puts in front, with the file as it is written one switch away
//! (`Source`). Nothing is written and nothing is run in the name of what the file holds, and the viewer is given no path.
//!
//! The peek is the file's own all the time a viewer has not answered, and again whenever it fails (it does not read, the file is not text, it does not answer in time, its document is not taken):
//! a quiet line says why, and Esc or the cross closes the peek, which is the one way to give the asking up: an answer that comes after is for an asking that is not there, and is left alone.
//! What the person types in a field of the viewer's document asks the viewer again, with the same text of the file and what was typed (`ViewerAsk::state`), one asking at a time: what is typed while one is
//! out is asked when it answers.

use super::*;
use crate::plugin_host::file_viewers::{self, Provider};
use crate::plugin_proto::PluginStatus;
use crate::plugin_host::viewer_grant::{self, Granted, Refusal};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The number of the next asking of a viewer: an answer carries the number of the asking it is for, so that one that is for an asking that was given up, or that another has taken the place of, is known.
static TICKETS: AtomicU64 = AtomicU64::new(1);

/// What a viewer is asked, and what the peek keeps to ask it again.
pub(super) struct ViewerAsk {
    pub(super) provider: Provider,
    /// The asking that the answer is for.
    pub(super) ticket: u64,
    /// What the viewer was given of the file, kept so that a field that is typed in asks again with the same text. None until the file has been read.
    given: Option<Arc<Granted>>,
    /// What the person has typed in the fields of the document, by the id of the node (`viewer_grant::keep`).
    state: BTreeMap<String, String>,
    /// The viewer has been asked and has not answered.
    out: bool,
    /// More was typed while it was out: it is asked again when it answers.
    again: bool,
}

/// What the peek says, in a line, when a viewer's function did not draw the file: the words of a plugin that opens files, except for one that no longer runs, which is said as the page of the plugins says it
/// and not as a refusal of what the plugin asked for.
fn failed_words(plugin: &str, why: &str) -> String {
    plugins::open_failure_words(plugin, if why.contains("is not running") { "is not running" } else { why })
}

/// What the peek says, in a line, when the file is not given to a viewer.
fn refusal_words(refusal: &Refusal, plugin: &str) -> String {
    match refusal {
        Refusal::Gone => tr!("The file is not there any more.").to_string(),
        Refusal::NotAFile => tr!("Only a plain file can be opened with a plugin.").to_string(),
        Refusal::Outside => tr!("That file is outside the project, so no plugin is given it.").to_string(),
        Refusal::NotText => tr_f!("{plugin} draws text, and this file is not text.", plugin = plugin),
        Refusal::Unreadable(why) => tr_f!("The file could not be read: {why}.", why = why),
    }
}

impl Workspace {
    /// Opens the peek on a file for a viewer to draw (`Open with TITLE`): the peek is on the file as for any file, read as ever, the viewer is told nothing yet, and the file is read for it out of the way of the window
    /// (`viewer_grant::read`, which looks at the file as the disk has it now). The viewer has `OPEN_WAIT` and a moment more, read and draw together; until then a quiet line says that it was asked. A viewer that
    /// the list of plugins no longer offers for this file (the plugin was turned off or changed while the menu stood open) is asked nothing: the line says why, and the file stays as the peek had it. A file that is
    /// outside the project that the Files panel shows is not given to anybody (`viewer_grant`), and nor is a file of another Computer.
    pub(in crate::workspace) fn preview_ask_viewer(&mut self, provider: &Provider, plugin_name: &str, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let refusal = if file_viewers::allows(&self.plugins, provider, path) {
            None
        } else if self.plugins.iter().any(|plugin| plugin.id == provider.plugin && plugin.status == PluginStatus::Running) {
            Some("does not open that kind of file")
        } else {
            Some("is not running")
        };
        if self.files.card.preview.as_ref().is_none_or(|preview| preview.path != path) {
            self.preview_open(path, window, cx);
        } else {
            // The peek stays on the file it was on, and the Thread that asks for it now is the one that has the keys, not the one that had them when the peek was first opened: `Add to prompt` goes to it.
            let asker = self.preview_asking_pane();
            if let Some(preview) = self.files.card.preview.as_mut() {
                preview.asker = asker;
            }
        }
        let Some(preview) = self.files.card.preview.as_mut().filter(|preview| preview.path == path && !preview.far) else { return };
        // What the peek has of the file is what it had: another asking of the same file keeps the text that was read under the new one.
        let source = match std::mem::replace(&mut preview.shown, Shown::Reading) {
            Shown::Plugin(open) => open.source,
            file => file,
        };
        preview.hears = None;
        let opener = format!("view:{}", provider.viewer);
        let due = refusal.is_none().then(|| {
            let (plugin, id, waiting) = (provider.plugin.clone(), opener.clone(), path.to_path_buf());
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(crate::plugin_host::OPEN_WAIT + ANSWER_GRACE).await;
                let _ = this.update(cx, |this, cx| this.preview_plugin_due(&plugin, &id, &waiting, cx));
            })
        });
        let ticket = TICKETS.fetch_add(1, Ordering::Relaxed);
        preview.shown = Shown::Plugin(Box::new(Opened {
            plugin: provider.plugin.clone(),
            name: plugin_name.to_string(),
            opener,
            asking: refusal.map_or(Asking::Waiting, |why| Asking::Failed(plugins::open_failure_words(plugin_name, why))),
            side: Side::Source,
            source,
            _due: due,
            viewer: refusal.is_none().then(|| ViewerAsk { provider: provider.clone(), ticket, given: None, state: BTreeMap::new(), out: true, again: false }),
        }));
        self.files_menu = None;
        window.focus(&self.peek_focus, cx);
        if refusal.is_some() {
            cx.notify();
            return;
        }
        let (root, file) = (preview.root.clone(), path.to_path_buf());
        let reading = cx.background_executor().spawn(async move { viewer_grant::read(&root, &file) });
        cx.spawn(async move |this, cx| {
            let read = reading.await;
            let _ = this.update(cx, |this, cx| this.preview_viewer_read(ticket, read, cx));
        })
        .detach();
        cx.notify();
    }

    /// The file has been read for the viewer (or why not): the viewer is asked with it, or the peek says why it was not given, and is the file's own.
    fn preview_viewer_read(&mut self, ticket: u64, read: Result<Granted, Refusal>, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let Shown::Plugin(open) = &mut preview.shown else { return };
        let Some(ask) = open.viewer.as_mut().filter(|ask| ask.ticket == ticket) else { return };
        match read {
            Ok(given) => {
                ask.given = Some(Arc::new(given));
                self.preview_viewer_send(cx);
            }
            Err(refusal) => {
                ask.out = false;
                open._due = None;
                open.asking = Asking::Failed(refusal_words(&refusal, &open.name));
                cx.notify();
            }
        }
    }

    /// Asks the viewer to draw the file with what was typed so far: the function `view_ID` of its plugin is called in the window's half with the text of the file and the typed words, and the answer is
    /// `preview_viewer_answer`. A viewer that cannot be asked (its plugin does not run here any more) leaves the peek the file's own, with a line that says so.
    fn preview_viewer_send(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let Shown::Plugin(open) = &mut preview.shown else { return };
        let Some(ask) = open.viewer.as_mut() else { return };
        let Some(given) = ask.given.clone() else { return };
        ask.ticket = TICKETS.fetch_add(1, Ordering::Relaxed);
        ask.out = true;
        ask.again = false;
        let (plugin, function, ticket) = (ask.provider.plugin.clone(), ask.provider.function(), ask.ticket);
        let argument = given.argument(&ask.provider.viewer, &ask.state);
        if self.luau_view(&plugin, &function, ticket, argument) {
            return;
        }
        if let Some(Shown::Plugin(open)) = self.files.card.preview.as_mut().map(|preview| &mut preview.shown) {
            open.viewer.iter_mut().for_each(|ask| ask.out = false);
            open._due = None;
            open.asking = Asking::Failed(failed_words(&open.name, "is not running"));
        }
        cx.notify();
    }

    /// What the viewer drew for asking `ticket` (`Said::Viewed`): its document, which the peek draws and puts in front (or, for an asking that is again, takes in the place of the one it had, so that the fields keep
    /// what was typed), or the reason that there is none, which the peek says in a line and is then the file's own. An answer for an asking that is not the one waited for is left alone.
    pub(in crate::workspace) fn preview_viewer_answer(&mut self, plugin: &str, ticket: u64, drawn: Result<crate::tsp::Native, String>, window: &mut Window, cx: &mut Context<Self>) {
        let again = {
            let Some(preview) = self.files.card.preview.as_mut() else { return };
            let Shown::Plugin(open) = &mut preview.shown else { return };
            // An answer that comes after the time was over (the peek said so) is not drawn: the line stands.
            let over = matches!(open.asking, Asking::Failed(_));
            let Some(ask) = open.viewer.as_mut().filter(|ask| !over && ask.ticket == ticket && ask.out && ask.provider.plugin == plugin) else { return };
            ask.out = false;
            open._due = None;
            match &drawn {
                Ok(news) if crate::tsp::panel::is_open(news) => std::mem::take(&mut ask.again),
                other => {
                    let why = other.as_ref().err().cloned().unwrap_or_else(|| "the plugin drew nothing".to_string());
                    open.asking = Asking::Failed(failed_words(&open.name, &why));
                    open.side = Side::Source;
                    preview.hears = None;
                    cx.notify();
                    return;
                }
            }
        };
        if let Ok(news) = drawn {
            self.preview_draw(news, window, cx);
        }
        if again {
            self.preview_viewer_send(cx);
        }
    }

    /// The person typed in a field of the viewer's document: what was typed is kept, and the viewer is asked again with it, one asking at a time.
    fn preview_viewer_said(&mut self, id: &str, text: &str, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let Shown::Plugin(open) = &mut preview.shown else { return };
        let Some(ask) = open.viewer.as_mut() else { return };
        viewer_grant::keep(&mut ask.state, id, text);
        if ask.out {
            ask.again = true;
            return;
        }
        self.preview_viewer_send(cx);
    }

    /// The news of a document that a plugin drew of the file is drawn in the peek and put in front. The first document makes the view (which listens to the person: a click that no field took gives the keyboard
    /// back to the peek, where Esc is, and what is typed in a field of a viewer's document asks the viewer again); a document that comes after takes the place of the one that is shown, in the same view.
    pub(in crate::workspace) fn preview_draw(&mut self, news: crate::tsp::Native, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, mono) = (self.theme, SharedString::from(self.config.font.family.clone()));
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let Shown::Plugin(open) = &mut preview.shown else { return };
        if let Asking::Drawn { summary, _doc, .. } = &mut open.asking {
            _doc.update(cx, |doc, cx| doc.apply(&news, cx));
            *summary = crate::tsp::panel::describe(_doc.read(cx).doc());
            cx.notify();
            return;
        }
        let doc = cx.new(|_| PanelDoc::default());
        let view = cx.new(|cx| TspView::for_plugin(doc.clone(), theme, mono, cx));
        let hears = cx.subscribe_in(&view, window, |this, _, event: &TspEvent, window, cx| match event {
            TspEvent::GiveBack => window.focus(&this.peek_focus, cx),
            TspEvent::Said(crate::tsp::Input::Edit { id, text, .. }) => this.preview_viewer_said(id, text, cx),
            _ => {}
        });
        doc.update(cx, |doc, cx| doc.apply(&news, cx));
        let summary = crate::tsp::panel::describe(doc.read(cx).doc());
        open.asking = Asking::Drawn { view, summary, _doc: doc };
        open.side = Side::Preview;
        preview.hears = Some(hears);
        cx.notify();
    }
}

#[cfg(test)]
mod identity_tests;
