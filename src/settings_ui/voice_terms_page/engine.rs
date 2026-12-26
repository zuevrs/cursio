pub(crate) use crate::voice::sample::engine::{Engine, engine};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_preserves_opt_in_and_explicit_system_override() {
        for mac in [true, false] {
            assert_eq!(engine(mac, false, "", ""), Engine::System);
            assert_eq!(engine(mac, true, "/bin/piper", "/model.onnx"), Engine::System);
        }
        assert_eq!(engine(true, false, "/bin/piper", "/model.onnx"), Engine::Piper);
        assert_eq!(engine(false, false, "/bin/piper", "/model.onnx"), Engine::Unsupported);
    }

    #[test]
    fn broken_opt_in_is_distinct_from_automatic_selection() {
        for (binary, model) in [("", "/model.onnx"), ("piper", "/model.onnx"), ("/bin/piper", ""), ("/bin/piper", "/model")] {
            assert_eq!(engine(true, false, binary, model), Engine::Incomplete);
        }
    }
}

pub(crate) use crate::codex_bridge::presets::{PRESETS, offered};
