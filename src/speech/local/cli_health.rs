//! Read-only voice diagnostics. Runtime state belongs to the calling process.
use super::{bundle_health::{BundleHealth, RecognizerState}, catalogue::Platform, engine::Backend, pins};
use std::io;

#[derive(Debug)]
pub struct VoiceHealthReport(pub BundleHealth);

impl VoiceHealthReport {
    /// Hash installed assets on a worker or in the command-line process.
    pub fn inspect() -> io::Result<Self> {
        let exe = std::env::current_exe()?;
        let dir = exe.parent().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        Ok(Self(BundleHealth::inspect(dir, &crate::config::data_dir(), Platform::this(), pins::this_system())))
    }

    pub fn fallback_latched(&self) -> bool {
        self.0.runtime.backend == Backend::Cpu
    }
}

pub fn to_json(report: &VoiceHealthReport) -> serde_json::Result<String> {
    let mut value = serde_json::to_value(&report.0)?;
    value["runtime"]["fallback_latched"] = report.fallback_latched().into();
    serde_json::to_string(&value)
}

pub fn format_human(report: &VoiceHealthReport) -> String {
    let health = &report.0;
    let runtime = &health.runtime;
    let mut output = if health.program == super::bundle_health::ProgramHealth::Ready {
        "transcribe-cli: Verified\n".to_string()
    } else {
        format!("transcribe-cli: {:?}\n", health.program)
    };
    for (name, status) in &health.notices {
        output.push_str(&format!("{name}: {status:?}\n"));
    }
    output.push_str(&format!("Parakeet GGUF: {:?}\n", health.model));
    let packs = &health.piper;
    output.push_str(&format!("Piper verified: {} {:?}\n", packs.verified.len(), packs.verified));
    output.push_str(&format!("Piper incomplete: {} {:?}\n", packs.incomplete.len(), packs.incomplete));
    output.push_str(&format!("Piper tampered: {} {:?}\n", packs.tampered.len(), packs.tampered));
    output.push_str(if report.fallback_latched() {
        "Backend (this process): CPU fallback\n"
    } else {
        "Backend (this process): Auto\n"
    });
    output.push_str(if runtime.prewarming {
        "State: Prewarming\n"
    } else if runtime.warm {
        "State: Ready (warm)\n"
    } else if health.recognizer == Some(RecognizerState::VerifiedOneShot) {
        "State: Verified (one-shot)\n"
    } else if health.recognizer == Some(RecognizerState::Verified) && !runtime.idle_unloaded {
        "State: Verified\n"
    } else if runtime.idle_unloaded {
        "State: Idle (unloaded)\n"
    } else {
        "State: Idle\n"
    });
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{atomic_file, speech::{local::bundle_health::BackendHealth, providers::packs}, testkit::scratch::Scratch};

    fn inspect(root: &std::path::Path) -> VoiceHealthReport {
        let mut health = BundleHealth::inspect(root, root, Platform::WindowsX64, None);
        health.runtime = BackendHealth { backend: Backend::Auto, prewarming: true, warm: false, idle_unloaded: false };
        VoiceHealthReport(health)
    }

    #[test]
    fn both_formats_distinguish_loading_ready_and_fallback() {
        let scratch = Scratch::new("voice-runtime-report");
        let mut report = inspect(scratch.create());
        let json = |r: &VoiceHealthReport| serde_json::from_str::<serde_json::Value>(&to_json(r).unwrap()).unwrap();
        assert_eq!(json(&report)["notices"].as_object().unwrap().len(), 4);
        assert_eq!(json(&report)["runtime"]["fallback_latched"], false);
        assert!(format_human(&report).contains("Prewarming"));
        report.0.runtime.prewarming = false;
        report.0.recognizer = Some(RecognizerState::VerifiedOneShot);
        assert!(format_human(&report).contains("Verified (one-shot)"));
        assert_eq!(json(&report)["recognizer"], "VerifiedOneShot");
        report.0.recognizer = Some(RecognizerState::Ready);
        report.0.runtime.warm = true;
        assert!(format_human(&report).contains("Auto\nState: Ready (warm)"));
        report.0.recognizer = None;
        report.0.runtime.backend = Backend::Cpu;
        report.0.runtime.warm = false;
        report.0.runtime.idle_unloaded = true;
        assert!(format_human(&report).contains("CPU fallback\nState: Idle"));
        assert_eq!(json(&report)["runtime"], serde_json::json!({
            "backend": "Cpu", "warm": false, "prewarming": false, "idle_unloaded": true, "fallback_latched": true
        }));
    }

    #[test]
    fn a_replaced_pack_is_named_in_both_formats() {
        let scratch = Scratch::new("voice-pack-report");
        let root = scratch.create();
        let pack = &packs::voices(Platform::WindowsX64)[0];
        let dir = root.join("piper-packs").join(pack.hashes.join("-"));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["voice.onnx", "voice.onnx.json"] {
            atomic_file::write(&dir.join(name), b"replaced", atomic_file::PRIVATE).unwrap();
        }
        let report = inspect(root);
        let json: serde_json::Value = serde_json::from_str(&to_json(&report).unwrap()).unwrap();
        assert_eq!(json["piper"]["tampered"][0], pack.id);
        assert_eq!(json["piper"]["installed"], 0);
        assert!(format_human(&report).contains(&format!("tampered: 1 {:?}", [pack.id])));
    }
}
