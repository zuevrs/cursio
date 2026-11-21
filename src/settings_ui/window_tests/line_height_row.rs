//! The Line height row of the Terminal page: a stepper whose arrows move the height of a line by a twentieth of the usual one, from three quarters of it
//! to twice it, which is where Rex Beta's field stops (minus 25 to plus 100 per cent of the cell; pack_zone_s04, S4-TM05). It stopped at 0.9 and 1.6.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_line_height_arrows_walk_a_twentieth_at_a_time_from_three_quarters_to_twice_the_usual_line_and_stop_at_both(cx: &mut TestAppContext) {
    // (what the file says, the pick of the down arrow, the pick of the up arrow): at an end the arrow that would leave the range does nothing.
    for (written, down, up) in [
        ("0.75", None, Some(0.8)),
        ("0.8", Some(0.75), Some(0.85)),
        ("1.0", Some(0.95), Some(1.05)),
        ("1.95", Some(1.9), Some(2.0)),
        ("2.0", Some(1.95), None),
    ] {
        let config = Config::parse(&format!("[font]\nline_height = {written}\n")).unwrap();
        let (guard, handle, view) = settings_window(cx, Page::Terminal, &config);
        let (picked, _listening) = listen(cx, &view);
        let boxes = drawn(cx, handle);
        for name in ["font-line-height-down", "font-line-height-up"] {
            assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("line-height")).collect::<Vec<_>>());
        }
        for (name, want) in [("font-line-height-down", down), ("font-line-height-up", up)] {
            into_view(cx, handle, &view, name);
            let before = picked.borrow().len();
            click(cx, handle, name);
            let got = picked.borrow().get(before).cloned();
            assert_eq!(got, want.map(Pick::FontLineHeight), "{name} at {written}");
        }
        drop(guard);
    }
}
