//! The adapter and its ordinary fake provider, including a change during hit testing.
use super::super::backend::{Backend, Hwnd, Monitor, Rect, WindowFacts};
use super::super::fake_tests::{Fake, OTHER, Rig, SAVE_AT, WINDOW, code, is_ok, window_token};
use super::super::{display, identity::Identity, presence};
use std::cell::Cell;

#[test]
fn a_secondary_scale_change_spends_the_review_even_when_the_control_did_not_move() {
    let mut rig = Rig::new();
    rig.fake().monitors.push(Monitor { id: 9, rect: Rect::new(-1200, -100, 1200, 900), dpi: 144 });
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.fake().monitors[1].dpi = 192;
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "stale_frame");
    rig.fake().monitors[1].dpi = 144;
    assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "stale_frame");
    assert!(rig.fake().done.is_empty());
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert!(is_ok(&rig.act(&generation, &frame, 2, "invoke")));
    assert_eq!(rig.fake().done.len(), 1);
}

#[test]
fn losing_the_desktop_or_covering_the_target_during_the_read_pauses_input() {
    for reason in ["cloaked", "minimized", "covered"] {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
        rig.fake().on_read = Some(Box::new(move |fake, _| match reason {
            "cloaked" => fake.window_mut(WINDOW).cloaked = true,
            "minimized" => fake.window_mut(WINDOW).minimized = true,
            _ => {
                fake.window_mut(OTHER).rect = SAVE_AT;
                fake.windows.sort_by_key(|w| w.hwnd != OTHER);
            }
        }));
        assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), reason);
        assert!(rig.fake().done.is_empty() && rig.fake().lit.is_none());
        assert_eq!(code(&rig.show(&generation, &frame, 2, "invoke")), "paused");
    }
}

struct Changing {
    fake: Fake,
    changed: Cell<bool>,
}

impl Backend for Changing {
    fn wired(&self) -> bool { true }
    fn dpi_aware(&self) -> bool { true }
    fn input_desktop_is_default(&self) -> bool { true }
    fn monitors(&self) -> Vec<Monitor> {
        let mut screens = self.fake.monitors();
        if self.changed.get() { screens[0].dpi = 144 }
        screens
    }
    fn window(&self, hwnd: Hwnd) -> Option<WindowFacts> { self.fake.window(hwnd) }
    fn foreground(&self) -> Option<Hwnd> { Some(WINDOW) }
    fn top_levels(&self) -> Vec<Hwnd> {
        self.changed.set(true);
        vec![WINDOW]
    }
    fn window_at(&self, _: i32, _: i32) -> Option<Hwnd> { Some(WINDOW) }
}

#[test]
fn a_scale_change_during_enumeration_withholds_both_names_and_input() {
    let backend = Changing { fake: Fake::new(), changed: Cell::new(false) };
    let monitor = backend.monitors().remove(0);
    let tree = display::list(&backend, &monitor);
    assert_eq!(tree["code"], "display_changed");
    assert_eq!(tree["windows"], serde_json::json!([]));
    backend.changed.set(false);
    let identity = Identity::parse(&window_token()).unwrap();
    assert_eq!(presence::uncovered(&backend, &identity, &[SAVE_AT]).unwrap_err().code, "stale_frame");
}
