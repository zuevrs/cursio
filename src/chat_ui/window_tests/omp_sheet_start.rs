//! The tab that the sheet of omp's settings begins on over a Thread (Model, where the settings that decide what the Thread talks with are),
//! and that the tab the person picked last is where the next sheet begins, for the rest of the run of the app.

use super::omp_sheet_kit::*;
use super::*;
use crate::agents::Form;
use crate::chat_ui::omp_settings::{forget_tabs, last_tab};

#[gpui_kit::test]
fn a_sheet_opened_from_a_thread_begins_on_the_model_tab_and_lists_the_tabs_in_omps_order(cx: &mut TestAppContext) {
    forget_tabs();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    as_omp(cx, handle, &terminal);
    let omp = StandInOmp::new();
    open_sheet(cx, handle, &view, omp.runner());
    assert!(omp.calls().contains(&vec!["config".into(), "list".into(), "--json".into()]), "the sheet asked omp for its settings: {:?}", omp.calls());

    let said = report(cx, handle, &view);
    assert!(said.contains("omp settings: ready, tab model, search \"\""), "the sheet begins on Model:\n{said}");
    assert!(
        said.contains("omp tabs: Appearance 1, Context 0, Files 0, Interaction 0, Memory 0, Model 2, Providers 0, Shell 1, Tasks 0, Tools 1"),
        "the tabs keep omp's order, with Appearance still the first of them:\n{said}"
    );
    assert!(said.contains("omp row defaultThinkingLevel: Default thinking level = \"high\", idle"), "the page is the Model tab's:\n{said}");
    assert!(!said.contains("omp row theme.dark"), "and not the Appearance tab's:\n{said}");
}

#[gpui_kit::test]
fn the_tab_picked_last_is_where_the_next_sheet_begins(cx: &mut TestAppContext) {
    forget_tabs();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    as_omp(cx, handle, &terminal);
    open_sheet(cx, handle, &view, StandInOmp::new().runner());
    assert!(report(cx, handle, &view).contains("omp settings: ready, tab model,"));

    click(cx, handle, "omp-tab-shell");
    let said = report(cx, handle, &view);
    assert!(said.contains("omp settings: ready, tab shell,"), "a click on a tab brings it to the front:\n{said}");
    assert_eq!(last_tab(Form::Chat).as_deref(), Some("shell"), "and it is the one that is kept");

    // Put away and opened again, over the same Thread: it begins where it was left.
    close_sheet(cx, handle, &view);
    open_sheet(cx, handle, &view, StandInOmp::new().runner());
    let said = report(cx, handle, &view);
    assert!(said.contains("omp settings: ready, tab shell,"), "the next sheet begins on the tab that was picked last:\n{said}");

    // The last pick is the one that counts, and Appearance is a tab like any other when it is that one.
    click(cx, handle, "omp-tab-appearance");
    assert!(drawn(cx, handle, "omp-note"), "the Appearance tab of a Thread's sheet says that its settings are for omp's own screen");
    close_sheet(cx, handle, &view);
    open_sheet(cx, handle, &view, StandInOmp::new().runner());
    assert!(report(cx, handle, &view).contains("omp settings: ready, tab appearance,"));
}

#[gpui_kit::test]
fn a_tab_picked_while_the_settings_are_read_is_the_one_the_sheet_lands_on(cx: &mut TestAppContext) {
    forget_tabs();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    as_omp(cx, handle, &terminal);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_omp_settings_with_runner(StandInOmp::new().runner(), None, None, window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    // No reply was waited for: the sheet says that it is reading, with the tab it will be on (Model) in front, and a pick is not lost.
    assert!(report(cx, handle, &view).contains("omp settings: reading"));
    assert!(drawn(cx, handle, "omp-tab-model"));
    click(cx, handle, "omp-tab-tools");
    let said = report(cx, handle, &view);
    assert!(said.contains("omp settings: ready, tab tools,"), "the pick made while reading is where the sheet is when it has read:\n{said}");
}
