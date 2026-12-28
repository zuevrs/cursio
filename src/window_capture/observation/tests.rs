use super::*;
use crate::screen::leave::AttachmentNode;
use crate::testkit::scratch::Scratch;

#[test]
fn an_expired_observation_cannot_deliver_to_another_capture() {
    let (release, wait) = std::sync::mpsc::channel();
    let result = within(Duration::ZERO, move || wait.recv().ok());
    assert_eq!(result, None);
    let _ = release.send(3);
    assert_eq!(within(AX_BUDGET, || 4), Some(4));
}

#[test]
fn direct_selection_rejects_own_gone_and_reused_windows_before_capture() {
    let eyes = StandIn::sample();
    let scratch = Scratch::new("capture-stale-selection");
    let path = scratch.join("selection.png");
    assert_eq!(take(&eyes, &eyes.windows[0], &path, true), Err(Refusal::OwnWindow));
    let mut stale = eyes.windows[1].clone();
    stale.id += 50;
    assert_eq!(take(&eyes, &stale, &path, true), Err(Refusal::NoWindow));
    assert_eq!(current(&eyes, &eyes.windows[1], Some(1)), Err(Refusal::NoWindow));
    assert_eq!(eyes.taken.load(Ordering::SeqCst), 0);
    assert!(!path.exists());
}

#[test]
fn secure_subtrees_and_password_labels_leave_no_semantics() {
    for (role, subrole, label) in [
        ("AXSecureTextField", None, ""),
        ("AXTextField", Some("AXSecureTextField"), ""),
        ("AXTextField", None, "Enter password"),
        ("AXTextField", None, "Пароль"),
    ] {
        let mut node = AttachmentNode {
            role: role.into(), subrole: subrole.map(str::to_owned), title: label.into(), value: Some("private".into()),
            children: vec![AttachmentNode { role: "AXStaticText".into(), value: Some("hidden".into()), ..Default::default() }],
            ..Default::default()
        };
        let mut masks = Vec::new();
        redact(&mut node, &mut masks);
        assert_eq!(masks, vec![None]);
        assert!(screen::words_of(&[node], 100).is_empty());
    }
}

#[test]
fn masks_cover_fractional_edges_on_negative_origin_displays() {
    let mut window = StandIn::sample().windows.remove(1);
    window.x = -800.0;
    window.y = -600.0;
    let mut raw = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(8, 6, image::Rgba([255u8; 4])).write_to(&mut raw, image::ImageFormat::Png).unwrap();
    let bytes = raw.into_inner();
    let result = masked(&window, &bytes, &[Some((-699.5, -499.5, 100., 100.))]).unwrap();
    let output = image::load_from_memory(&result).unwrap().into_rgba8();
    assert_eq!(output.get_pixel(1, 1).0, [0, 0, 0, 255]);
    assert_eq!(output.get_pixel(2, 2).0, [0, 0, 0, 255]);
    assert_eq!(output.get_pixel(3, 3).0, [255; 4]);
    assert!(masked(&window, &bytes, &[None]).is_none());
    assert!(bounded(vec![0; MAX_BYTES + 1]).is_err());
    let mut about = Glimpse::new("Notes", "", Some("Visible"));
    about.locate(&window, "2 at -800,-600");
    assert!(about.words().contains("-800,-600"));
    assert_eq!(Glimpse::read(&about.words()), Some(about));
}

#[test]
fn closing_reconfiguring_or_revoking_during_capture_discards_the_temporary_picture() {
    struct Changed(StandIn, &'static str);
    impl Eyes for Changed {
        fn may_record(&self) -> bool { true }
        fn front(&self) -> Option<Front> { self.0.front() }
        fn windows(&self) -> Result<Vec<Window>, String> {
            if self.1 == "close" && self.0.taken.load(Ordering::SeqCst) != 0 { Ok(Vec::new()) } else { self.0.windows() }
        }
        fn layout(&self) -> Option<String> {
            (self.1 == "display").then(|| self.0.taken.load(Ordering::SeqCst).to_string())
        }
        fn picture(&self, window: &Window, out: &Path) -> Result<(), String> {
            if self.1 == "revoke" { screen::forget_leave() }
            self.0.picture(window, out)
        }
    }
    let scratch = Scratch::new("capture-discarded");
    let path = scratch.join("captures").join("attachment.png");
    for event in ["close", "display", "revoke"] {
        let eyes = Changed(StandIn::sample(), event);
        assert!(capture_front(&eyes, &path, false).is_err());
        assert_eq!(eyes.0.taken.load(Ordering::SeqCst), 1);
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 0);
    }
}
