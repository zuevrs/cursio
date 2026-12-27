//! The update from the window on a Mac (`mac_install`): the same card, the same phases and the same two buttons as Windows has, with the steps of a Mac behind them. The dmg that the download kept is opened and
//! its app copied out into Cursio's own folder, the copy is asked who it is, and a press of `Restart to update` puts it in the place of the app that runs (the old one is kept for a way back), ends the panes when
//! the language differs, starts the small helper that opens the new app once this window has ended, and quits as `Quit` does. What cannot be undone, the end of the panes, is the last step before the helper
//! starts, and the one after it: where either fails, the old app is put back and the card says why.
//!
//! Only a window whose app can be replaced from where it stands has any of this (`Notice::mac`, `mac_install::running`); any other keeps the button that opens the page of the release and one line that says
//! why (`Notice::mac_why`).

use super::*;
use crate::mac_install::{self, Restart};

impl Notice {
    /// Looks at where this build stands, for the folder of its record: the app that the update would replace (none where it cannot be replaced from where it stands), the sentence that says why not (a
    /// person's window only: a test, a script or a run of pictures has none, so that no card of theirs grows a line), and what an earlier start left, if it did not come up: the sentence for the card
    /// (`stopped`), and the marker of the start that did (`came_up`). Only a Mac has any of it.
    pub(in crate::workspace) fn see_mac(&mut self) {
        let root = self.root();
        let program = std::env::current_exe().ok().and_then(|exe| crate::os_fs::canonical(exe).ok());
        let running = match program.as_deref() {
            Some(exe) => mac_install::running(exe, &root),
            None => mac_install::Running::NotABundle,
        };
        self.mac = running.app().map(Path::to_path_buf);
        self.mac_origin = self.mac.as_deref().zip(program.as_deref()).and_then(|(app, exe)| crate::update_check::lineage::Origin::read(app, exe));
        self.mac_why = if cfg!(target_os = "macos") && crate::update_check::own_run() { running.why() } else { None };
        if cfg!(target_os = "macos") {
            mac_install::came_up(&root, &self.installed);
            self.stopped = mac_install::take_note(&root);
        }
    }

    /// Whether the update can be made from this window: it runs from the folders of a setup on Windows, or from an app that can be replaced on a Mac. The row of Cursio then has the button that updates from
    /// the window.
    pub(in crate::workspace) fn installs_itself(&self) -> bool {
        self.install.is_some() || self.mac.is_some()
    }

    /// A start that did not come up, if the last start left a note and it is about the version this row is for: the update stopped, with the words that the old build was left with. The card comes up with them.
    pub(in crate::workspace) fn see_stopped(&mut self) {
        let Some(newest) = self.rows.iter().find(|row| row.action == Action::InWindow).map(|row| row.newest.clone()) else { return };
        let Some((version, words)) = self.stopped.take() else { return };
        if version != newest {
            return;
        }
        self.inside = Some(Inside::new(&version, Phase::Failed(words)));
        self.card = self.rows.iter().filter(|row| row.action == Action::InWindow).cloned().collect();
    }
}

impl Workspace {
    /// The dmg is opened and its app copied out beside the build that runs, and the copy is asked who it is: two steps in the background, each said on the card when it begins (`update_inside_open`, for a Mac).
    pub(super) fn update_inside_open_mac(&mut self, dmg: PathBuf, cx: &mut Context<Self>) {
        let Some(app) = self.update.mac.clone() else { return };
        // The version is the newest that the record names now: the file that is whole is the one of that version.
        let Some(version) = self.update.record.newer_than(&self.update.installed).map(str::to_string) else {
            self.update.inside = None;
            return;
        };
        self.update.inside = Some(Inside::new(&version, Phase::Open));
        let (root, programs) = (self.update.root(), self.update.programs.clone());
        let (origin, installed) = (self.update.mac_origin.clone(), self.update.installed.clone());
        let task = cx.spawn(async move |this, cx| {
            let (staging, place, wanted) = (root.clone(), app.clone(), version.clone());
            let opened = cx.background_executor().spawn(async move {
                let app = mac_install::retry_place(&place, &installed, origin.as_ref())?;
                mac_install::stage(&programs, &staging, &app, &wanted, &dmg)?;
                Ok::<_, String>(app)
            }).await;
            let app = match opened {
                Ok(app) => app,
                Err(words) => {
                    let _ = this.update(cx, |this, cx| this.update_inside_failed(words, cx));
                    return;
                }
            };
            if this.update(cx, |this, cx| {
                this.update.mac = Some(app.clone());
                this.update_inside_step(Phase::Check, cx);
            }).is_err() {
                return;
            }
            let checked = cx.background_executor().spawn(async move { mac_install::check_restart(&root, &app, &version, crate::wire::VERSION, says::ask) }).await;
            let _ = this.update(cx, |this, cx| match checked {
                Ok((checked, verified)) => {
                    let Some(inside) = this.update.inside.as_mut().filter(|inside| inside.version == checked.version) else { return };
                    inside.verified_mac = Some(verified);
                    this.update_inside_ready(&checked, cx);
                }
                Err(words) => this.update_inside_failed(words, cx),
            });
        });
        self.update_inside_keep(task);
        cx.notify();
    }

    // A detached helper can restore the app after quit, but it cannot revive
    // work owned by this window or a server we shut down.
    fn mac_restart_would_end_work(&self, end_panes: bool, cx: &Context<Self>) -> bool {
        !self.restart_impact(end_panes, cx).is_nothing()
    }

    /// `Restart to update` on a Mac (`update_inside_leave`): where the place still holds the app that runs (otherwise the update stops with words and nothing is moved), the copy is put in the place of the app in
    /// the background, and then, here, the panes are ended or the layout is saved, the helper that opens the new
    /// app is started, and this window quits.
    pub(super) fn update_inside_leave_mac(&mut self, end_panes: bool, cx: &mut Context<Self>) {
        let Some(app) = self.update.mac.clone() else { return };
        if self.mac_restart_would_end_work(end_panes, cx) {
            self.update_inside_failed(tr!("Finish running sessions and terminal commands before restarting for this update.").to_string(), cx);
            return;
        }
        let Some(inside) = self.update.inside.as_mut().filter(|inside| matches!(inside.phase, Phase::Ready(_))) else { return };
        let Some(verified) = inside.verified_mac.clone() else { return };
        let version = inside.version.clone();
        inside.phase = Phase::Leaving;
        cx.notify();
        let origin = self.update.mac_origin.clone();
        let (root, installed) = (self.update.root(), self.update.installed.clone());
        let task = cx.spawn(async move |this, cx| {
            let (staging, place, wanted) = (root, app.clone(), version.clone());
            // The place is looked at again before anything moves: the press may come long after the window chose it (`still_stands`).
            let replaced = cx
                .background_executor()
                .spawn(async move {
                    mac_install::check_origin(&place, &installed, origin.as_ref())?;
                    verified.replace(&staging, &place, &wanted)
                })
                .await;
            let _ = this.update(cx, |this, cx| match replaced {
                Ok(replaced) => this.update_inside_go_mac(&app, &version, replaced, end_panes, cx),
                Err(words) => this.update_inside_failed(words, cx),
            });
        });
        self.update_inside_keep(task);
    }

    /// The new app is in place: the panes end first where the language differs (the new build must not meet the old server), or the layout is saved so that the new window reads what this one leaves; then the helper
    /// is started, and this window quits as `Quit` does (the standalone server stays and holds the panes). A step that fails puts the old app back, and the card says why.
    fn update_inside_go_mac(&mut self, app: &Path, version: &str, replaced: Restart, end_panes: bool, cx: &mut Context<Self>) {
        let root = self.update.root();
        // The last look before anything is ended or started: what the restart would end now is all that the person was shown, or the old app is put back and the card asks again.
        if self.update.record.newer_than(&self.update.installed) != Some(version) {
            let words = tr!(RELEASE_CHANGED).to_string();
            self.update_mac_put_back(&root, app, version, &replaced, words, cx);
            return;
        }
        if !self.update_boundary_holds(end_panes, cx) {
            match replaced.undo(&root, app, version) {
                Ok(()) => self.update_asks_again(end_panes, cx),
                Err(stuck) => self.update_inside_failed(stuck, cx),
            }
            return;
        }
        if self.mac_restart_would_end_work(end_panes, cx) {
            let words = tr!("Finish running sessions and terminal commands before restarting for this update.").to_string();
            self.update_mac_put_back(&root, app, version, &replaced, words, cx);
            return;
        }
        if let Err(words) = self.save_for_update(end_panes, cx) {
            self.update_mac_put_back(&root, app, version, &replaced, words, cx);
            return;
        }
        if end_panes {
            if let Err(words) = self.end_panes() {
                let words = tr_f!("{words}, so the new build was not started", words = words);
                self.update_mac_put_back(&root, app, version, &replaced, words, cx);
                return;
            }
        }
        // The version is written down before the new app is opened, and taken out again where it does not start (`update_tried`).
        self.update.tried_mark(version);
        match replaced.start(&self.update.programs, &root, app, version) {
            Ok(()) => cx.emit(WorkspaceEvent::Quit),
            Err(words) => {
                self.update.tried_clear(version);
                self.update_mac_put_back(&root, app, version, &replaced, words, cx);
            }
        }
    }

    /// The step after the replacement failed: the old app is put back, and the card says why the update stopped. Where the old app cannot be put back, the card says that, and where it is.
    fn update_mac_put_back(&mut self, root: &Path, app: &Path, version: &str, replaced: &Restart, why: String, cx: &mut Context<Self>) {
        let words = match replaced.undo(root, app, version) {
            Ok(()) => why,
            Err(stuck) => stuck,
        };
        self.update_inside_failed(words, cx);
    }
}
