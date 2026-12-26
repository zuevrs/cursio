use super::*;
use std::cell::RefCell;

struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "piper-test-{}-{:?}-{}",
            std::process::id(),
            std::thread::current().id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Road {
    bodies: [Vec<u8>; 2],
    offsets: RefCell<Vec<u64>>,
}

impl Road {
    fn new() -> Self {
        Self {
            bodies: [vec![17; 155_239], br#"{"audio":{"sample_rate":22050}}"#.to_vec()],
            offsets: RefCell::default(),
        }
    }
    fn body(&self, url: &str) -> &[u8] {
        &self.bodies[usize::from(url.ends_with(".json"))]
    }
}

impl Transport for Road {
    fn size(&self, url: &str) -> Result<u64> {
        Ok(self.body(url).len() as u64)
    }
    fn get(
        &self,
        url: &str,
        from: u64,
        _: u64,
        receive: &mut dyn FnMut(&mut dyn Read, u64) -> Result<()>,
    ) -> Result<()> {
        self.offsets.borrow_mut().push(from);
        receive(&mut &self.body(url)[from as usize..], from)
    }
}

// Compare every byte with independent trusted inputs; the real SHA check
// lives at the boundary with the existing speech verifier.
impl Check for Road {
    fn check(&self, path: &Path, hash: &str, config: bool) -> Result<()> {
        if fs::read(path)? != self.bodies[usize::from(config)] || hash != source().hashes[usize::from(config)] {
            return Err(Fault::Integrity);
        }
        Ok(())
    }
}

fn source() -> Source {
    Source::parse(["https://speech.invalid/folder/blue.onnx", &"ab".repeat(32), &"39".repeat(32)]).unwrap()
}

#[test]
fn direct_pair_only() {
    let source = source();
    for bad in [
        "http://a.example/m.onnx",
        "https://a.example/a.onnx?key",
        "https://a.example/../x.onnx",
        "https://a.example/{a,b}.onnx",
        "https://a.example@b.org/m.onnx",
        "https://a.example/piper",
        "https://127.0.0.1/m.onnx",
        "https://a.example/x.onnx#f",
        "https://a.example/x.onnx\n--location",
    ] {
        assert_eq!(Source::parse([bad, &source.hashes[0], &source.hashes[1]]), Err(Fault::Input));
    }
    assert!(Source::parse([&source.url, &"g".repeat(64), &source.hashes[1]]).is_err());
    assert!(Source::parse([&source.url, &source.hashes[0], &source.hashes[0]]).is_err());
    assert!(validate([u64::MAX, 1]).is_err());
    assert!(validate([1, CAPS[1] + 1]).is_err());
}

#[test]
fn interrupt_resume_publish_reopen_select_and_remove() {
    let temp = Sandbox::new();
    let root = temp.0.join("one");
    let other = temp.0.join("two");
    let road = Road::new();
    let plan = preview(source(), &road).unwrap();
    let key = plan.source.key();
    let end = plan.sizes[0];
    assert_eq!(
        install(&root, &plan, &road, &road, &mut |n| { if n > 0 && n < end { Err(Fault::Cancelled) } else { Ok(()) } }),
        Err(Fault::Cancelled)
    );
    assert!(library(&root).unwrap().iter().all(|name| partial(name).is_some()));
    let path = install(&root, &plan, &road, &road, &mut |_| Ok(())).unwrap();
    assert!(road.offsets.borrow()[1] > 0);
    assert_eq!(library(&root).unwrap(), [key.clone()]);
    assert_eq!(select(&root, &key, &road).unwrap(), path);
    assert!(select(&other, &key, &road).is_err());
    assert_eq!(install(&root, &plan, &road, &road, &mut |_| Ok(())).unwrap(), path);
    assert_eq!(road.offsets.borrow().len(), 3);
    assert_eq!(remove(&root, &key, path.to_str().unwrap(), &road), Err(Fault::Selected));
    let extra = path.parent().unwrap().join("notes");
    File::create_new(&extra).unwrap();
    assert!(remove(&root, &key, "", &road).is_err());
    assert!(extra.exists());
    fs::remove_file(extra).unwrap();
    remove(&root, &key, "", &road).unwrap();
    assert!(!path.exists());
    assert!(remove(&root, "..", "", &road).is_err());
}

#[test]
fn corrupt_second_file_is_never_published_and_can_be_retried() {
    let temp = Sandbox::new();
    let root = temp.0.join("data");
    let trusted = Road::new();
    let mut broken = Road::new();
    broken.bodies[1][3] ^= 1;
    let plan = preview(source(), &broken).unwrap();
    assert_eq!(install(&root, &plan, &broken, &trusted, &mut |_| Ok(())), Err(Fault::Integrity));
    assert!(library(&root).unwrap().iter().all(|name| partial(name).is_some()));
    let model = install(&root, &plan, &trusted, &trusted, &mut |_| Ok(())).unwrap();
    assert_eq!(*trusted.offsets.borrow(), [0]);
    File::options().write(true).open(&model).unwrap().write_all(b"altered").unwrap();
    assert_eq!(select(&root, &plan.source.key(), &trusted), Err(Fault::Integrity));
    assert!(remove(&root, &plan.source.key(), "", &trusted).is_err());
    assert!(model.exists());
}

#[test]
fn oversized_stream_and_concurrent_writer_are_refused() {
    let temp = Sandbox::new();
    let root = temp.0.join("data");
    let road = Road::new();
    let mut plan = preview(source(), &road).unwrap();
    let guard = lock(&root).unwrap();
    assert_eq!(install(&root, &plan, &road, &road, &mut |_| Ok(())), Err(Fault::Busy));
    drop(guard);
    plan.sizes[0] -= 1;
    assert_eq!(install(&root, &plan, &road, &road, &mut |_| Ok(())), Err(Fault::Size));
    assert!(library(&root).unwrap().iter().all(|name| partial(name).is_some()));
}

#[cfg(unix)]
#[test]
fn links_never_redirect_writes_or_deletion() {
    use std::os::unix::fs::symlink;
    let temp = Sandbox::new();
    let root = temp.0.join("data");
    let road = Road::new();
    let plan = preview(source(), &road).unwrap();
    let user = temp.0.join("personal.onnx");
    create(&user).unwrap().write_all(b"mine").unwrap();
    install(&root, &plan, &road, &road, &mut |_| Err(Fault::Cancelled)).unwrap_err();
    fs::remove_file(root.join(format!(".partial-{}", plan.source.key())).join(MODEL)).unwrap();
    symlink(&user, root.join(format!(".partial-{}", plan.source.key())).join(MODEL)).unwrap();
    assert!(install(&root, &plan, &road, &road, &mut |_| Ok(())).is_err());
    assert_eq!(fs::read(user).unwrap(), b"mine");
}

#[test]
fn incomplete_pack_is_explicitly_discardable_but_unowned_files_are_not() {
    let temp = Sandbox::new();
    let root = temp.0.join("data");
    let road = Road::new();
    let plan = preview(source(), &road).unwrap();
    let id = plan.source.key();
    let stage = format!(".partial-{id}");
    assert_eq!(install(&root, &plan, &road, &road, &mut |_| Err(Fault::Cancelled)), Err(Fault::Cancelled));
    assert_eq!(library(&root).unwrap(), [stage.clone()]);
    assert!(select(&root, &stage, &road).is_err());
    remove(&root, &stage, "", &road).unwrap();
    assert!(library(&root).unwrap().is_empty());
    let dir = root.join(&id);
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(&dir).unwrap();
    for file in FILES {
        create(&dir.join(file)).unwrap();
    }
    assert!(remove(&root, &id, "", &road).is_err());
    assert!(dir.join(MODEL).exists());
    assert!(library(&root).unwrap().is_empty());
}

#[test]
fn replacing_a_staged_file_even_with_another_private_regular_file_breaks_ownership() {
    let temp = Sandbox::new();
    let root = temp.0.join("storage");
    let road = Road::new();
    let plan = preview(source(), &road).unwrap();
    let key = format!(".partial-{}", plan.source.key());
    assert_eq!(install(&root, &plan, &road, &road, &mut |_| Err(Fault::Cancelled)), Err(Fault::Cancelled));
    let path = root.join(&key).join(MODEL);
    let user = temp.0.join("recording");
    create(&user).unwrap().write_all(b"private").unwrap();
    fs::rename(user, &path).unwrap();
    assert!(install(&root, &plan, &road, &road, &mut |_| Ok(())).is_err());
    assert!(remove(&root, &key, "", &road).is_err());
    assert_eq!(fs::read(path).unwrap(), b"private");
}

#[test]
fn no_network_needed_to_retry_after_cancel_during_verification() {
    let temp = Sandbox::new();
    let root = temp.0.join("storage");
    let road = Road::new();
    let plan = preview(source(), &road).unwrap();
    let total = plan.sizes.iter().sum::<u64>();
    assert_eq!(
        install(&root, &plan, &road, &road, &mut |have| { if have == total { Err(Fault::Cancelled) } else { Ok(()) } }),
        Err(Fault::Cancelled)
    );
    let calls = road.offsets.borrow().len();
    install(&root, &plan, &road, &road, &mut |_| Ok(())).unwrap();
    assert_eq!(calls, road.offsets.borrow().len());
}

#[test]
fn short_response_then_full_reply_to_a_range_restarts_without_duplicate_bytes() {
    struct Restart<'a>(&'a Road);
    impl Transport for Restart<'_> {
        fn size(&self, url: &str) -> Result<u64> {
            self.0.size(url)
        }

        fn get(
            &self,
            url: &str,
            from: u64,
            _: u64,
            receive: &mut dyn FnMut(&mut dyn Read, u64) -> Result<()>,
        ) -> Result<()> {
            let bytes = self.0.body(url);
            if url.ends_with(".json") {
                return receive(&mut &bytes[..], 0);
            }
            if from == 0 {
                return receive(&mut &bytes[..bytes.len() / 3], 0);
            }
            assert_eq!(from, (bytes.len() / 3) as u64);
            receive(&mut &bytes[..], 0)
        }
    }

    let temp = Sandbox::new();
    let root = temp.0.join("storage");
    let good = Road::new();
    let server = Restart(&good);
    let plan = preview(source(), &server).unwrap();
    assert_eq!(install(&root, &plan, &server, &good, &mut |_| Ok(())), Err(Fault::Network));
    let path = install(&root, &plan, &server, &good, &mut |_| Ok(())).unwrap();
    assert_eq!(fs::read(path).unwrap(), good.bodies[0]);
}
