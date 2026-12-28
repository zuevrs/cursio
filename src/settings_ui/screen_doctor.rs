//! Settings keeps only the newest preflight. A return from privacy settings may
//! start a fresh check while a previous observation is still on its way back.
#![cfg(feature = "gui")]

use super::*;
use crate::screen::doctor::{self, CheckStatus, DoctorReport};

#[derive(Default)]
pub(super) struct ScreenDoctor {
    generation: u64,
    result: Option<DoctorReport>,
}

impl ScreenDoctor {
    pub(super) fn summary(&self) -> &'static str {
        match &self.result {
            None if self.generation == 0 => tr!("Not checked"),
            None => tr!("Checking…"),
            Some(report) if report.checks.iter().all(|c| c.status == CheckStatus::Unsupported) => tr!("Unavailable"),
            Some(report) if !report.ready_for_ax && !report.ready_for_visual => tr!("Blocked"),
            Some(report) if report.checks.iter().any(|c| c.status != CheckStatus::Ok) => tr!("Needs attention"),
            Some(_) => tr!("Ready"),
        }
    }
}

impl SettingsView {
    pub(super) fn refresh_screen_doctor(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Permissions || cfg!(test) || crate::flavour::offscreen() {
            return;
        }
        self.screen_doctor.generation += 1;
        self.screen_doctor.result = None;
        let generation = self.screen_doctor.generation;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async { doctor::run() }).await;
            let _ = this.update(cx, |this, cx| {
                if this.screen_doctor.generation == generation {
                    this.screen_doctor.result = Some(result);
                    cx.notify();
                }
            });
        }).detach();
    }
}
