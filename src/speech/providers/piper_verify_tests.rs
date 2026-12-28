use super::{Platform, packs};
use crate::{atomic_file, speech::local::fake_tests::digest, testkit::scratch::Scratch};

#[test]
fn desktop_selections_match_the_catalogue() {
    let catalogue: Vec<serde_json::Value> = serde_json::from_str(include_str!("../../settings_ui/voice_download/piper.json")).unwrap();
    for platform in [Platform::MacArm, Platform::WindowsX64] {
        let voices = packs::voices(platform);
        assert_eq!(voices.len(), catalogue.len());
        for locale in ["en-US", "ru-RU"] {
            assert!(catalogue.iter().any(|entry| entry["name"].as_str().unwrap().ends_with(locale)
                && voices.iter().any(|voice| entry["id"] == voice.id)));
        }
    }
    assert!(packs::voices(Platform::Other).is_empty());
    for voice in packs::voices(Platform::this()) {
        let path = crate::config::data_dir().join("piper-packs").join(voice.hashes.join("-")).join("voice.onnx");
        assert_eq!(packs::selected(&format!("pack:{}", voice.id)), path.to_string_lossy());
    }
    assert_eq!(packs::selected("/custom/voice.onnx"), "/custom/voice.onnx");
    assert_eq!(packs::selected("pack:unknown"), "pack:unknown");
}

#[test]
fn piper_rechecks_both_files_after_selection() {
    // verified() deliberately accepts custom paths outside the app home.
    // Give only this child a private home, even when the parent has an override.
    const CHILD: &str = "CURSIO_PIPER_VERIFY_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let scratch = Scratch::new("piper-verify");
        let output = crate::os_exec::command(std::env::current_exe().unwrap())
            .env(CHILD, "1").env("CURSIO_HOME", scratch.create())
            .arg("piper_verify_tests::piper_rechecks_both_files_after_selection").output().unwrap();
        assert!(output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"), "{output:?}");
        return
    }
    let root = crate::config::data_dir().join("piper-packs");
    let model = digest(b"audio");
    let side = digest(b"json");
    let dir = root.join(format!("{model}-{side}"));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("voice.onnx");
    let json = file.with_extension("onnx.json");
    let write = |path: &std::path::Path, bytes: &[u8]| atomic_file::write(path, bytes, atomic_file::PRIVATE).unwrap();
    write(&file, b"audio");
    assert!(!packs::verified(&file));
    write(&json, b"json");
    assert!(packs::verified(&file));
    let wrong = dir.join("other.onnx");
    write(&wrong, b"audio");
    write(&wrong.with_extension("onnx.json"), b"json");
    assert!(!packs::verified(&wrong));
    for key in ["a".to_owned(), "x".repeat(64)] {
        let invalid = root.join(format!("{key}-{side}"));
        std::fs::create_dir(&invalid).unwrap();
        write(&invalid.join("voice.onnx"), b"audio");
        write(&invalid.join("voice.onnx.json"), b"json");
        assert!(!packs::verified(&invalid.join("voice.onnx")));
    }
    write(&file, b"");
    assert!(!packs::verified(&file));
    write(&file, b"audip");
    assert!(!packs::verified(&file));
    write(&file, b"audio");
    write(&json, b"jsom");
    assert!(!packs::verified(&file));
}
