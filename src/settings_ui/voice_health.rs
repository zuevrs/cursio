//! Settings keeps only the last asset inspection. Reading the runtime never rescans a pack.
#![cfg(feature = "gui")]

use crate::speech::{
    local::{
        bundle_health::{BackendHealth, ModelHealth, ProgramHealth, RecognizerState},
        catalogue::Platform, cli_health::VoiceHealthReport, engine::Backend, live,
    },
    providers::packs,
};
use gpui_kit::{BackgroundExecutor, Task};
use std::io;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Phase { Prewarming, Warm, Idle }

#[derive(Debug, PartialEq, Eq)]
pub(super) enum BackendBadge { Auto, CpuFallback }

#[derive(Debug)]
pub(super) struct RuntimeBadges {
    pub backend: BackendBadge,
    pub phase: Phase,
    pub idle_unloaded: bool,
}

impl From<BackendHealth> for RuntimeBadges {
    fn from(snapshot: BackendHealth) -> Self {
        Self {
            backend: match snapshot.backend {
                Backend::Auto => BackendBadge::Auto,
                Backend::Cpu => BackendBadge::CpuFallback,
            },
            phase: if snapshot.prewarming { Phase::Prewarming } else if snapshot.warm { Phase::Warm } else { Phase::Idle },
            idle_unloaded: snapshot.idle_unloaded,
        }
    }
}

#[derive(Debug)]
pub(super) struct VoiceHealthSummary {
    pub program: ProgramHealth,
    pub notices_ready: usize,
    pub notices_total: usize,
    pub model: ModelHealth,
    pub verified: usize,
    pub incomplete: usize,
    pub tampered: usize,
    pub runtime: RuntimeBadges,
    pub recognizer: Option<RecognizerState>,
}

impl From<VoiceHealthReport> for VoiceHealthSummary {
    fn from(VoiceHealthReport(health): VoiceHealthReport) -> Self {
        Self {
            program: health.program,
            notices_ready: health.notices.values().filter(|s| **s == ProgramHealth::Ready).count(),
            notices_total: health.notices.len(),
            model: health.model,
            verified: health.piper.verified.len(),
            incomplete: health.piper.incomplete.len(),
            tampered: health.piper.tampered.len(),
            runtime: health.runtime.into(),
            recognizer: health.recognizer,
        }
    }
}

#[derive(Default)]
pub(super) struct VoiceHealthState {
    pub summary: Option<io::Result<VoiceHealthSummary>>,
    generation: u64,
}

impl VoiceHealthState {
    /// The caller can await this from a window task. Only the executor runs the inspection.
    pub fn inspect_in_background(&mut self, executor: &BackgroundExecutor) -> Task<(u64, io::Result<VoiceHealthSummary>)> {
        self.generation += 1;
        let generation = self.generation;
        executor.spawn(async move { (generation, VoiceHealthReport::inspect().map(VoiceHealthSummary::from)) })
    }

    /// An older scan finishing after a download must not replace the new result.
    pub fn finish(&mut self, (generation, result): (u64, io::Result<VoiceHealthSummary>)) {
        if generation == self.generation {
            self.summary = Some(result);
            self.refresh_runtime();
        }
    }

    pub fn refresh_runtime(&mut self) {
        if let Some(Ok(summary)) = &mut self.summary {
            let runtime = live::health_snapshot();
            summary.recognizer = runtime.recognizer(&summary.program, &summary.model);
            summary.runtime = runtime.into();
        }
    }

    pub fn trigger_prewarm(&mut self, idle_secs: Option<u32>) {
        live::prewarm(idle_secs);
        self.refresh_runtime();
    }

    pub fn trigger_unload(&mut self) {
        live::invalidate();
        self.refresh_runtime();
    }
}

/// Capture the requested catalogue key when starting Download & use. Consume
/// it only on successful verified installation, before the existing consent checks.
pub(super) struct DownloadAndUse(String);

impl DownloadAndUse {
    pub fn new(requested_key: String) -> Self { Self(requested_key) }

    pub fn verified(self, installed_key: &str) -> Option<String> {
        self.selection(installed_key, Platform::this())
    }

    fn selection(self, installed_key: &str, platform: Platform) -> Option<String> {
        if self.0 != installed_key { return None }
        let (model, config) = installed_key.split_once('-')?;
        let pack = packs::voices(platform).iter().find(|pack| pack.hashes == [model, config])?;
        Some(format!("pack:{}", pack.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::local::bundle_health::{BundleHealth, PiperPackHealth};

    #[test]
    fn summary_keeps_partial_assets_and_pack_failures_separate() {
        let summary = VoiceHealthSummary::from(VoiceHealthReport(BundleHealth {
            recognizer: None, first_transcript: Default::default(),
            program: ProgramHealth::WrongHash,
            notices: [("one".into(), ProgramHealth::Ready), ("two".into(), ProgramHealth::Missing)].into(),
            model: ModelHealth::Partial { have: 17 },
            piper: PiperPackHealth {
                installed: 1, verified: vec!["a".into()], incomplete: vec!["b".into(), "c".into()], tampered: vec!["d".into()],
            },
            runtime: BackendHealth { backend: Backend::Auto, prewarming: true, warm: false, idle_unloaded: false },
        }));
        assert_eq!(summary.program, ProgramHealth::WrongHash);
        assert_eq!((summary.notices_ready, summary.notices_total), (1, 2));
        assert_eq!(summary.model, ModelHealth::Partial { have: 17 });
        assert_eq!((summary.verified, summary.incomplete, summary.tampered), (1, 2, 1));
        assert_eq!(summary.runtime.phase, Phase::Prewarming);
        assert_eq!(summary.recognizer, None);
    }

    #[test]
    fn idle_eviction_keeps_the_cpu_badge() {
        let mut state = live::prewarm::RuntimeState::default();
        let now = std::time::Instant::now();
        state.set_active(false, now);
        assert!(state.record_gpu_failure());
        let badges = |backend, idle: bool| RuntimeBadges::from(BackendHealth {
            backend, prewarming: false, warm: !idle, idle_unloaded: idle,
        });
        assert_eq!(badges(state.backend(), false).phase, Phase::Warm);
        assert!(state.check_idle(now, std::time::Duration::ZERO));
        assert_eq!(state.backend(), Backend::Cpu);
        let idle = badges(state.backend(), true);
        assert!(idle.idle_unloaded);
        assert_eq!(idle.phase, Phase::Idle);
        assert_eq!(idle.backend, BackendBadge::CpuFallback);
    }

    #[test]
    fn only_the_requested_verified_catalogue_pair_becomes_a_selection() {
        let platform = Platform::WindowsX64;
        let pack = &packs::voices(platform)[0];
        let key = pack.hashes.join("-");
        let request = || DownloadAndUse::new(key.clone());
        assert_eq!(request().selection(&key, platform), Some(format!("pack:{}", pack.id)));
        assert_eq!(DownloadAndUse::new("other".into()).selection(&key, platform), None);
        assert_eq!(request().selection(&key, Platform::Other), None);
        assert_eq!(DownloadAndUse::new("custom-key".into()).selection("custom-key", platform), None);
    }
}
