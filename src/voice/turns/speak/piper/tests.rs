use super::*;
use crate::voice::turns::Call;

#[test]
fn no_search_for_a_binary_or_model_and_no_system_fallback_on_an_incomplete_choice() {
    assert!(Source::from_paths("", "").is_none());
    for (binary, model) in [("", "en"), ("piper", "voice.onnx"), ("/bin/cat", ""), ("/bin/cat", "model.onnx")] {
        assert!(Source::from_paths(binary, model).unwrap().command(Pace::Normal).is_none());
    }
}

#[test]
fn only_the_local_model_and_its_rate_are_used_with_one_argument_per_path() {
    let dir = std::env::temp_dir().join(format!("cursio-piper-{}-{}", std::process::id(), Call::next().0));
    std::fs::create_dir(&dir).unwrap();
    let model = dir.join("a voice ; --other.onnx");
    let config = model.with_extension("onnx.json");
    let write = |path: &Path, bytes: &[u8]| crate::atomic_file::write_quick(path, bytes, crate::atomic_file::PRIVATE).unwrap();
    write(&model, b"example");
    let source = Source::from_paths("/bin/cat", model.to_str().unwrap()).unwrap();
    assert!(source.command(Pace::Normal).is_none());
    for bad in [r#"{"audio":{"sample_rate":0}}"#, "{}", "x"] {
        write(&config, bad.as_bytes());
        assert!(source.command(Pace::Slow).is_none());
    }
    write(&config, br#"{"audio":{"sample_rate":22050}}"#);
    let (command, rate) = source.command(Pace::Normal).unwrap();
    assert_eq!(rate, 22_050);
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args[4], model.as_os_str());
    assert_eq!(args.len(), 6);
    assert_eq!(args[5], "--output-raw");
    std::fs::remove_file(config).unwrap();
    std::fs::remove_file(model).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn speech_is_one_private_line_even_when_it_looks_like_arguments() {
    assert!(line(" ").is_none());
    assert!(line("\0").is_none());
    assert!(line(&"a".repeat(8193)).is_none());
    let mut bytes = line("--model\n$HOME ; 'a b'").unwrap();
    if bytes.len() % 2 == 1 { bytes.insert(0, b' '); }
    let mut result = Vec::new();
    assert!(pump(fenced(Path::new("/bin/cat")), bytes.clone(), &AtomicBool::new(false), Instant::now(), |part| {
        result.extend_from_slice(part);
        true
    }));
    assert_eq!(result, bytes);
    assert_eq!(result.iter().filter(|b| **b == b'\n').count(), 1);
}

#[test]
fn an_exit_alone_an_odd_frame_or_a_closed_receiver_never_counts_as_speech() {
    for (tool, bytes, receive) in [("/usr/bin/true", "ab", true), ("/usr/bin/false", "ab", true),
                                    ("/bin/cat", "a", true), ("/bin/cat", "\0\0", true), ("/bin/cat", "ab", false)] {
        assert!(!pump(fenced(Path::new(tool)), bytes.as_bytes().to_vec(), &AtomicBool::new(false), Instant::now(), |_| receive));
    }
}

#[test]
fn a_stalled_voice_can_be_interrupted_without_waiting_for_its_exit() {
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let trigger = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
        stop.store(true, Ordering::Release);
    });
    let mut command = fenced(Path::new("/bin/sleep"));
    command.arg("10");
    let start = Instant::now();
    assert!(!pump(command, vec![b'a'], &cancel, start, |_| true));
    assert!(start.elapsed() < crate::testkit::slack_for(Duration::from_secs(3)));
    trigger.join().unwrap();
    assert!(!pump(fenced(Path::new("/bin/cat")), vec![1, 2], &AtomicBool::new(false), Instant::now() - FIRST, |_| true));
}

#[test]
fn failure_reaches_the_call_and_drop_signals_cancellation_before_any_sound() {
    let id = SpeechId::new(Call::next(), 1);
    let mut reply = Source::from_paths("missing", "").unwrap().start(id, "test", Pace::Normal).unwrap();
    let cancel = reply.cancel.clone();
    let start = Instant::now();
    let how = loop {
        if let Some(how) = reply.poll() { break how; }
        assert!(start.elapsed() < crate::testkit::slack_for(Duration::from_secs(3)));
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(matches!(how, Spoke::Failed(NoVoice::Failed(_))));
    assert!(reply.began.is_none());
    drop(reply);
    assert!(cancel.load(Ordering::Acquire));
}
