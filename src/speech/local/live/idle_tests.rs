use super::*;
use crate::speech::local::engine::Backend;

#[test]
fn idle_expiry_waits_for_every_user_and_resets_on_reacquisition() {
    let setup = Setup::standing_in(Path::new("unused"), pins::MODEL, Store::new("unused"), PathBuf::new());
    let mut cache = Cache { host: Some(Arc::new(Host::new(setup))), timeout: Some(Duration::from_secs(3)), ..Cache::default() };
    let now = Instant::now();
    assert!(!cache.expire(now));
    let capture = cache.acquire().unwrap();
    assert_eq!(capture.backend(), Backend::Auto);
    assert!(!cache.expire(now + Duration::from_secs(10)));
    drop(capture);
    assert!(!cache.expire(now + Duration::from_secs(11)));
    assert!(cache.expire(now + Duration::from_secs(14)));
    assert!(cache.acquire().is_none());
}

#[cfg(unix)]
#[test]
fn gpu_failure_retries_once_and_a_fresh_host_can_try_auto_again() {
    use crate::{atomic_file, speech::local::fake_tests::{model_bytes, model_of}, testkit::scratch::Scratch};
    let scratch = Scratch::new("speech-idle-fallback");
    let root = scratch.create();
    let script = root.join("backend.sh");
    let bytes = model_bytes(2048);
    let model = model_of(&bytes);
    let store = Store::new(root.join("store"));
    store.make_dir(&model).unwrap();
    atomic_file::write(&store.path(&model), &bytes, atomic_file::PRIVATE).unwrap();
    atomic_file::write(&script, br#"echo "${10}" >> "$(dirname "$0")/attempts"
echo "backend error: no device" >&2
exit 1
"#, atomic_file::PRIVATE).unwrap();
    let make = || Arc::new(Host::new(Setup::standing_in(&script, model, store.clone(), root.join("work"))));
    let mut cache = Cache { host: Some(make()), timeout: Some(Duration::ZERO), ..Cache::default() };
    let host = cache.acquire().unwrap();
    assert!(host.recognize(&host.begin(), &[0; 1600], "en").is_err());
    assert_eq!(host.backend(), Backend::Cpu);
    assert_eq!(std::fs::read_to_string(root.join("attempts")).unwrap(), "auto\ncpu\n");
    drop(host);
    assert!(cache.expire(Instant::now()));
    assert_eq!(make().backend(), Backend::Auto);
}

#[cfg(target_os = "macos")]
#[test]
fn a_new_device_revokes_old_tickets_and_warm_timings_once() {
    use crate::speech::mic_priority::MacInput;
    let input = |device| MacInput { device, uid: "headset".into(), source: None };
    let setup = Setup::standing_in(Path::new("unused"), pins::MODEL, Store::new("unused"), PathBuf::new());
    let host = Arc::new(Host::new(setup));
    let ticket = host.begin();
    let mut cache = Cache { host: Some(host.clone()), ..Cache::default() };
    cache.times.warm_ms = Some(25);
    cache.select_device(input(1));
    cache.select_device(input(1));
    assert!(ticket.over().is_none());
    cache.select_device(input(2));
    assert!(ticket.over().is_some());
    assert!(host.begin().over().is_some());
    assert_eq!(cache.times(), TranscriptTimes::default());
    assert_eq!(cache.generation, 1);
    assert!(cache.acquire().is_none());
}
