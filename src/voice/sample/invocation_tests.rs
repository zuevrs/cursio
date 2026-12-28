//! Loaded by the macOS Piper module so the fixture uses its real fence and transport.
use super::*;

#[test]
fn isolated_synthesis_checks_arguments_input_cancellation_and_retry() {
    let dir = std::env::temp_dir().join(format!("voice-sample-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let model = dir.join("a ; --voice.onnx");
    let sidecar = model.with_extension("onnx.json");
    let binary = dir.join("fake piper");
    let source = Source { binary: binary.clone(), model: model.clone() };
    assert!(source.command(Pace::Fast).is_none());
    std::fs::write(&binary, r#"#!/bin/sh
[ "$#" = 5 ] && [ "$1" = --model ] && [ "${2##*/}" = 'a ; --voice.onnx' ] &&
[ "$3" = --output-raw ] && [ "$4" = --length-scale ] && [ "$5" = 0.8 ] || exit 3
IFS= read -r words || exit 4
case "$words" in
    'test --model') printf '\001\002\003\004' ;;
    odd) printf '\001\002\003' ;;
    # Format detection needs four bytes before the first PCM callback.
    wait) printf '\001\002\003\004'; while :; do :; done ;;
    *) exit 5 ;;
esac
"#).unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
    let settings = serde_json::to_vec(&serde_json::json!({"audio": {"sample_rate": 22050}})).unwrap();
    std::fs::write(&model, b"").unwrap();
    std::fs::write(&sidecar, &settings).unwrap();
    assert!(source.command(Pace::Fast).is_none());
    std::fs::write(&model, b"fixture").unwrap();
    std::fs::write(&sidecar, b"{}").unwrap();
    assert!(source.command(Pace::Fast).is_none());
    std::fs::write(&sidecar, &settings).unwrap();
    let run = |words: &str| {
        let (command, rate) = source.command(Pace::Fast).unwrap();
        assert_eq!(rate, 22050);
        let cancel = AtomicBool::new(false);
        let mut audio = Vec::new();
        let start = Instant::now();
        let ok = pump(command, line(words).unwrap(), &cancel, start, |chunk| {
            audio.extend_from_slice(chunk);
            cancel.store(words == "wait", Ordering::Release);
            true
        });
        if words == "wait" {
            assert!(cancel.load(Ordering::Acquire));
            assert!(start.elapsed() < crate::testkit::slack_for(Duration::from_secs(3)));
        }
        (ok, audio)
    };
    assert_eq!(run("test\n--model"), (true, vec![1, 2, 3, 4]));
    assert!(!run("odd").0);
    assert!(!run("wait").0);
    assert_eq!(run("test\n--model"), (true, vec![1, 2, 3, 4]));
    for file in [model, sidecar, binary] {
        std::fs::remove_file(file).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}
