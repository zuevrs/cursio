//! Tab in the sheet of omp's settings: it walks the stops of the sheet and goes round, and never goes on to the Thread under it (a scrim lies
//! between them, and a stop of the Thread shows nothing of where the keyboard is).

use super::omp_sheet_kit::{StandInOmp, as_omp, open_sheet};
use super::*;

#[gpui_kit::test]
fn tab_in_the_sheet_of_omp_settings_keeps_the_keyboard_in_the_sheet(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update(crate::app::bind_keys);
    as_omp(cx, handle, &terminal);
    open_sheet(cx, handle, &view, StandInOmp::new().runner());
    for keys in ["tab", "shift-tab"] {
        for press in 1..=12 {
            let held = cx
                .update_window(handle, |_, window, cx| {
                    window.press(keys, cx);
                    window.render_frame(cx);
                    gpui_kit::base::active_focus_trap(window, cx).is_some()
                })
                .unwrap();
            assert!(held, "after {press} presses of {keys} the keyboard is not held in the sheet");
        }
    }
}
