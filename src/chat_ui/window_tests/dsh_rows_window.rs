//! The model list of dsh in a window (b1889, his A757): three of its rows read `DeepSeek-V4.1-Flash (official API)` and only their second text tells them apart. It stood at
//! the right of the name where the name left room and was not drawn where it did not, so in the list as the owner saw it the three rows read alike (`41_dsh_models_rows`). The
//! second text is on a line of its own under the name, in every width of the list, as far as the room of the row holds it. No agent runs: the options are the ones that dsh's
//! router worded, as `model_menu::dsh_rows_tests` copies them.

use super::effort_card::without_motion;
use super::menus_and_slash::{chip_of, close_menu, drawn_again, levels_of, models_of, open_menu};
use super::model_list_edge::in_a_window;
use super::*;

const OFFICIAL: &str = "DeepSeek-V4.1-Flash (official API)";

/// The values of the three rows that read alike, in the order of the list.
const TWINS: [&str; 3] = ["[\"deepseek-official\",\"deepseek\"]", "[\"deepseek-official\",\"deepseek-flash\"]", "[\"deepseek-official\",\"deepseek-official\"]"];

fn dsh_models() -> chat::Setting {
    models_of(
        &[
            ("DeepSeek", "[\"deepseek-official\",\"deepseek-v4-flash\"]", "deepseek-v4-flash", ""),
            ("DeepSeek", TWINS[0], OFFICIAL, "The official DeepSeek API through llm-router."),
            ("DeepSeek", TWINS[1], OFFICIAL, "Same route as `deepseek`; spelling kept for existing configs."),
            ("DeepSeek", TWINS[2], OFFICIAL, "Pinned to the official DeepSeek API through llm-router."),
            ("DeepSeek", "[\"deepseek-official\",\"glm-5.3\"]", "GLM-5.3 (z.ai)", "The larger GLM through llm-router."),
            ("DeepSeek", "[\"deepseek-official\",\"glm-5.3-flash\"]", "GLM-5.3-Flash (z.ai)", "Pinned to the z.ai Coding Plan through llm-router."),
        ],
        "[\"deepseek-official\",\"deepseek-v4-flash\"]",
    )
}

#[gpui_kit::test]
fn the_three_rows_of_one_name_have_their_second_text_on_a_line_of_its_own_under_the_name_at_every_width(cx: &mut TestAppContext) {
    let items = vec![dsh_models(), levels_of("high")];
    let (_guard, handle, terminal, view) = in_a_window(cx);
    let mut wrong = Vec::new();
    without_motion(cx, |cx| {
        for width in [860.0f32, 560.0, 410.0, 300.0] {
            let drawn = cx
                .update_window(handle, |_, window, cx| {
                    close_menu(window, cx);
                    window.resize(gpui_kit::size(px(width), px(760.0)));
                    window.bounds_changed(cx);
                    let first = open_menu(window, cx, &terminal, &view, "dsh", &items, chip_of(&items, "model"));
                    // An agent that has levels opens its rows first and the list of models stands beside the row of `Model`: it is pressed as a hand presses it.
                    if first.contains_key("chat-model-row-model") {
                        click_on(window, cx, "chat-model-row-model");
                        drawn_again(window, cx)
                    } else {
                        first
                    }
                })
                .unwrap();
            for value in TWINS {
                let slug = crate::probe::slug(value, || "value".to_string());
                let (row, title, second) = (
                    drawn.get(&format!("chat-setting-model-{slug}")).copied(),
                    drawn.get(&format!("chat-menu-model-{slug}-title")).copied(),
                    drawn.get(&format!("chat-menu-model-{slug}-id")).copied(),
                );
                let (Some(row), Some(title)) = (row, title) else {
                    wrong.push(format!("{width}: the row of {value} is not drawn: {:?}", drawn.keys().filter(|name| name.contains("model")).collect::<Vec<_>>()));
                    continue;
                };
                let Some(second) = second else {
                    wrong.push(format!("{width}: the row of {value} says no second text: row {row:?}, name {title:?}"));
                    continue;
                };
                if second.1 + 0.5 < title.1 + title.3 {
                    wrong.push(format!("{width}: the second text of {value} is not under its name: {second:?} against {title:?}"));
                }
                if (second.0 - title.0).abs() > 0.5 {
                    wrong.push(format!("{width}: the second text of {value} does not begin where its name does: {second:?} against {title:?}"));
                }
                if second.0 + second.2 > row.0 + row.2 + 0.5 || second.1 + second.3 > row.1 + row.3 + 0.5 {
                    wrong.push(format!("{width}: the second text of {value} is not inside its row: {second:?} against {row:?}"));
                }
            }
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}
