//! File readiness is a snapshot for the picker. Playback always checks again.
#[cfg(any(target_os = "macos", test))]
use super::engine::{Engine, engine};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Files {
    MissingProgram,
    MissingModel,
    Checking,
    Program,
    Model,
    Metadata,
    Ready,
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn inspect(
    binary: &str,
    model: &str,
    executable: impl FnOnce(&str) -> bool,
    nonempty: impl FnOnce(&str) -> bool,
    valid_rate: impl FnOnce(&str) -> bool,
) -> Files {
    if !binary.starts_with('/') || binary.contains('\0') || !executable(binary) {
        Files::Program
    } else if engine(true, false, binary, model) != Engine::Piper || model.contains('\0') || !nonempty(model) {
        Files::Model
    } else if !valid_rate(&format!("{model}.json")) {
        Files::Metadata
    } else {
        Files::Ready
    }
}

#[derive(Default)]
pub(super) struct Check {
    paths: Option<Arc<(String, String)>>,
    result: Option<Files>,
}

impl Check {
    pub(super) fn status(&self, binary: &str, model: &str) -> Option<Files> {
        if binary.is_empty() {
            return Some(Files::MissingProgram);
        }
        if model.is_empty() {
            return Some(Files::MissingModel);
        }
        self.paths.as_deref().filter(|(b, m)| b == binary && m == model).map(|_| self.result.unwrap_or(Files::Checking))
    }

    pub(super) fn begin(&mut self, paths: Arc<(String, String)>) {
        self.paths = Some(paths);
        self.result = None;
    }

    pub(super) fn finish(&mut self, paths: &Arc<(String, String)>, result: Files) -> bool {
        if !self.paths.as_ref().is_some_and(|job| Arc::ptr_eq(job, paths)) || self.result.is_some() {
            return false;
        }
        self.result = Some(result);
        true
    }
}

pub(super) fn requirement_matches(saved: &str, selected: &str, available: &[String]) -> bool {
    saved.is_empty() || (saved == selected && available.iter().any(|id| id == saved))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleted_files_and_unusable_sidecars_have_distinct_repairs() {
        let run = |program, model, metadata| inspect("/opt/bin/speech", "/data/luna.onnx", |_| program, |_| model, |path| {
            assert_eq!(path, "/data/luna.onnx.json");
            metadata
        });
        assert_eq!(run(false, true, true), Files::Program);
        assert_eq!(run(true, false, true), Files::Model);
        assert_eq!(run(true, true, false), Files::Metadata);
        assert_eq!(run(true, true, true), Files::Ready);
        for path in ["relative.onnx", "/a.onnx\0.onnx", "/a.onnx.json"] {
            assert_eq!(inspect("/bin/program", path, |_| true, |_| panic!(), |_| panic!()), Files::Model);
        }
    }

    #[test]
    fn replacement_and_late_checks_cannot_publish_the_previous_model() {
        let mut check = Check::default();
        let first = Arc::new(("/usr/bin/local".to_string(), "/a.onnx".to_string()));
        let next = Arc::new(("/usr/bin/local".to_string(), "/b.onnx".to_string()));
        check.begin(first.clone());
        assert_eq!(check.status(&next.0, &next.1), None);
        check.begin(next.clone());
        assert!(!check.finish(&first, Files::Ready));
        let superseded = Arc::new((*next).clone());
        assert!(!check.finish(&superseded, Files::Ready));
        assert_eq!(check.status(&next.0, &next.1), Some(Files::Checking));
        assert!(check.finish(&next, Files::Model));
        assert!(!check.finish(&next, Files::Ready));
        check.begin(next.clone());
        assert!(check.finish(&next, Files::Ready));
        assert_eq!(check.status(&next.0, &next.1), Some(Files::Ready));
    }

    #[test]
    fn a_listed_voice_is_not_necessarily_the_account_selection() {
        let available = ["elm".to_owned(), "wave".to_owned()];
        assert!(!requirement_matches("elm", "wave", &available));
        assert!(!requirement_matches("elm", "elm", &[]));
        assert!(requirement_matches("elm", "elm", &available));
        assert!(requirement_matches("", "", &[]));
    }
}
