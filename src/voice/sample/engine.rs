//! Keep legacy profiles working, including incomplete ones. A broken opt-in
//! must stay visible until the owner explicitly switches to the OS.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Engine {
    System,
    Piper,
    Incomplete,
    Unsupported,
}

pub(crate) fn engine(mac: bool, disabled: bool, binary: &str, model: &str) -> Engine {
    if disabled || (binary.is_empty() && model.is_empty()) {
        Engine::System
    } else if cfg!(windows) && !mac && std::path::Path::new(binary).is_absolute()
        && std::path::Path::new(model).is_absolute() && model.ends_with(".onnx")
        && binary.to_ascii_lowercase().ends_with(".exe") {
        Engine::Piper
    } else if !mac {
        Engine::Unsupported
    } else if !binary.starts_with('/') || !model.starts_with('/') || !model.ends_with(".onnx") {
        Engine::Incomplete
    } else {
        Engine::Piper
    }
}
