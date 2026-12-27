use super::*;
use share::{Asked, Event, Highlight, Intent, PauseWhy, Reach, Recipient, Scope, Ui};

fn window(id: u32) -> Scope {
    Scope::Window { id, app: String::new(), title: String::new() }
}

fn grant(ui: &mut Ui, owner: &str, scope: Scope, area: Option<Rect>) {
    let recipient = Recipient { agent: owner.into(), computer: None };
    ui.choose(owner, recipient, scope, Asked::Person).unwrap();
    ui.intend(Intent::Share).unwrap();
    ui.apply(Event::Granted { frame: area });
}

fn point(rect: Rect) -> Event {
    let highlight = Highlight { rect, label: "Δ".into(), says: String::new(), doing: false };
    Event::Pointed { frame: None, highlight }
}

#[test]
fn each_point_needs_its_own_window_and_a_live_grant() {
    let area = Rect::new(-312.0, 27.0, 513.0, 216.0);
    let rect = Rect::new(-108.0, 70.0, 68.0, 31.0);
    let mut ui = Ui::new();
    ui.apply_at(point(rect), Some(area));
    assert!(panel_mark(&ui).is_none());
    grant(&mut ui, "first", window(17), None);
    ui.apply_at(point(rect), Some(area));
    assert_eq!(panel_mark(&ui).unwrap().1, Some(area));
    ui.apply_at(point(rect), None);
    assert!(panel_mark(&ui).is_none());
    ui.apply_at(point(rect), Some(area));
    assert!(panel_mark(&ui).is_some());
    ui.apply(Event::Paused(PauseWhy::Person));
    ui.apply_at(point(rect), Some(area));
    assert!(panel_mark(&ui).is_none());
    ui.intend(Intent::Resume).unwrap();
    ui.apply(Event::Resumed);
    assert!(panel_mark(&ui).is_none());
    ui.apply_at(point(rect), Some(area));
    assert!(panel_mark(&ui).is_some());
    ui.apply(Event::Reach(Reach::Look));
    assert!(panel_mark(&ui).is_none());
    ui.apply_at(point(rect), Some(area));
    ui.apply(Event::Moved(Rect { x: area.x + 1.0, ..area }));
    assert!(panel_mark(&ui).is_none());
    ui.apply_at(point(rect), Some(area));
    ui.intend(Intent::Stop).unwrap();
    assert!(panel_mark(&ui).is_none());
    ui.dismiss();
    grant(&mut ui, "second", window(19), None);
    assert!(!ui.is_of("first"));
    assert!(panel_mark(&ui).is_none());
    ui.apply(point(rect));
    assert!(panel_mark(&ui).is_none());
    ui.apply_at(point(rect), Some(area));
    assert_eq!(panel_mark(&ui).unwrap().1, Some(area));
    ui.apply(Event::Ended(share::EndWhy::WindowGone));
    assert!(panel_mark(&ui).is_none());
}

#[test]
fn even_a_known_frame_does_not_authorize_a_display_for_guidance() {
    let mut ui = Ui::new();
    let scope = Scope::Display { id: 8, name: String::new() };
    let recipient = Recipient { agent: "guest".into(), computer: None };
    ui.choose("other", recipient, scope, Asked::Person).unwrap();
    ui.intend(Intent::Share).unwrap();
    let picture = share::Picture { id: "preview".into(), width: 3, height: 5, png: Default::default() };
    ui.apply(Event::Pictured(picture));
    ui.intend(Intent::Share).unwrap();
    let area = Rect::new(0.0, 0.0, 935.0, 778.0);
    ui.apply(Event::Granted { frame: Some(area) });
    assert!(ui.live().unwrap().scope.is_display());
    ui.apply_at(point(area), Some(area));
    assert!(panel_mark(&ui).is_none());
}

#[test]
fn takeover_and_cancellation_require_a_fresh_point() {
    let area = Rect::new(49.0, 41.0, 500.0, 288.0);
    let rect = Rect::new(104.0, 102.0, 100.0, 34.0);
    let mut ui = Ui::new();
    grant(&mut ui, "source", window(31), Some(area));
    ui.apply(point(rect));
    ui.apply(Event::Moved(area));
    assert!(panel_mark(&ui).is_some());
    ui.apply(Event::Unmarked);
    assert!(panel_mark(&ui).is_none());
    ui.apply(point(rect));
    assert!(panel_mark(&ui).is_some());
    ui.apply(Event::Paused(PauseWhy::Typing));
    ui.apply(Event::Resumed);
    ui.apply(point(rect));
    assert!(panel_mark(&ui).is_none());
    ui.intend(Intent::Resume).unwrap();
    ui.apply(Event::Resumed);
    assert!(panel_mark(&ui).is_none());
    ui.apply(point(rect));
    assert!(panel_mark(&ui).is_some());
    ui.intend(Intent::DoubleEscape).unwrap();
    ui.apply(point(rect));
    assert!(panel_mark(&ui).is_none());
}

#[test]
fn never_cross_the_visible_window_or_cover_the_element_with_the_hint() {
    let display = Rect::new(0.0, 0.0, 1003.0, 712.0);
    let window = Rect::new(-71.0, 46.0, 881.0, 709.0);
    let visible = window.within(&display).unwrap();
    for x in [-35.0, 120.5, 721.0, 806.0] {
        for y in [12.0, 50.0, 422.0, 708.25] {
            for height in [50.0, 715.0] {
                let element = Rect::new(x, y, 101.0, height);
                let step = layout(window, element, display, 3.0).unwrap();
                assert_eq!(step.ring.within(&visible), Some(step.ring));
                let tip = step.card.unwrap();
                assert_eq!(tip.within(&visible), Some(tip));
                assert!(tip.within(&step.ring).is_none());
            }
        }
    }
    assert!(layout(window, window, display, 3.0).unwrap().card.is_none());
}

#[test]
fn invalid_or_invisible_geometry_can_be_followed_by_a_valid_step() {
    let area = Rect::new(37.0, 73.0, 400.0, 300.0);
    for bad in [Rect::default(), Rect::new(500.0, 111.0, 70.0, 35.0), Rect::new(55.0, f64::NAN, 1.0, 1.0),
                Rect::new(80.0, 127.0, f64::INFINITY, 23.0), Rect::new(50.0, 93.0, -4.0, 1.0)] {
        assert!(layout(area, bad, area, 3.0).is_none());
        assert!(layout(bad, area, area, 3.0).is_none());
        assert!(layout(area, area, bad, 3.0).is_none());
    }
    assert!(layout(area, Rect::new(80.0, 127.0, 40.0, 23.0), area, 3.0).is_some());
}

#[test]
fn the_label_cannot_start_a_second_line_or_change_the_reading_direction() {
    let escaped = hint(" \n\tΩ\u{202e} \r\n\u{2066}横\u{2069} ");
    assert_eq!(escaped, "Ω 横");
    assert!(hint("\r\n\u{202d}").is_empty());
}

#[test]
fn a_control_across_displays_only_uses_the_visible_fragment() {
    let area = Rect::new(-402.25, -117.5, 772.75, 601.25);
    let hit = Rect::new(-17.5, 55.25, 82.75, 26.75);
    let display = Rect::new(0.0, 0.0, 728.0, 513.0);
    let guide = layout(area, hit, display, 3.0).unwrap();
    let visible = area.within(&display).unwrap();
    for piece in [guide.ring, guide.card.unwrap()] {
        assert!(piece.x >= visible.x && piece.y >= visible.y);
        assert!(piece.right() <= visible.right() && piece.bottom() <= visible.bottom());
    }
    let off = Rect::new(area.right(), 102.0, 79.0, 12.0);
    assert!(layout(area, off, display, 3.0).is_none());
}
