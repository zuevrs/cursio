//! The check of the program that runs, in the window (`update_check/official.rs` knows HOW: the release's signed list against the checksum of the program file; this file knows WHEN).
//!
//! It is asked after the same looks as the download (`update_download_start`), and only when the version that runs is the newest one that the look found, the build holds the release key, this
//! is the window of this computer, and no verdict was made for this very program file (`official::due`). Like the download it waits while an agent of the window is at work, and it runs in the
//! background: the window never waits for it. What it came to is kept in the record, and the About page reads it from there when it is opened (`About::read`), so nothing here draws or tells a page.

use super::*;
use crate::update_check::{self, Step, download, official, signed};

impl Workspace {
    /// Begins the check of the program that runs, when it is due and none is under way. A build that is told no repository (a test, a scripted run, a build of the source) asks nothing, as the
    /// look does not.
    pub(super) fn update_official_begin(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() || !self.config.check_updates() || self.update.official.is_some() {
            return;
        }
        let (Some(repo), Some(program), Some(system)) = (self.update.repo.clone(), self.update.program.clone(), download::System::this()) else { return };
        let Some(key) = signed::this_build_key() else { return };
        let Ok(exe) = std::env::current_exe() else { return };
        let version = self.update.installed.clone();
        let Some(stamp) = official::stamp(&version, &exe) else { return };
        if !official::due(&self.update.record, &version, &stamp, update_check::now()) {
            return;
        }
        let dir = self.update.root().join("official");
        self.update.official = Some(cx.spawn(async move |this, cx| {
            // The rule of the check: while an agent of this window is at work nothing is asked; the look is made again after a minute, ten times at the most, and one that has to give up
            // leaves no trace (the next start makes it again).
            let mut waited = 0;
            loop {
                let Ok((on, working)) = this.update(cx, |this, cx| (this.config.check_updates(), this.any_agent_working(cx))) else { return };
                if !on {
                    let _ = this.update(cx, |this, _| this.update.official = None);
                    return;
                }
                match update_check::step(working, waited) {
                    Step::Ask => break,
                    Step::Wait => {
                        waited += 1;
                        cx.background_executor().timer(update_check::WAIT).await;
                    }
                    Step::GiveUp => {
                        let _ = this.update(cx, |this, _| this.update.official = None);
                        return;
                    }
                }
            }
            let asked = version.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let tools = download::Tools { key: Some(key), ..download::Tools::new(&program) };
                    official::check(&tools, &repo, &asked, system, &exe, &dir)
                })
                .await;
            let _ = this.update(cx, |this, cx| this.update_official_over(&stamp, result, cx));
        }));
    }

    /// The check ended: a verdict (or the lack of one) is kept in the record, which the window learns as it learns every answer, and the file is written when it changed.
    fn update_official_over(&mut self, stamp: &str, result: Result<Option<official::Verdict>, download::Failure>, cx: &mut Context<Self>) {
        self.update.official = None;
        let record = official::learn(self.update.record.clone(), stamp, &result, update_check::now());
        self.update_learn(record, true, cx);
    }
}
