//! The table of the plays for a Thread that is LONGER than the rows its list is built from. A hundred and ten turns of three items are 330 items, of which the last 300 are built, with the line
//! `Show 300 earlier` over the first row (`chat_msgs::first_from`): the list is numbered from that line, and a reader in the middle of what is built has more than a screen of rows over and under
//! him that the list has not measured. What the agent says at the end of the Thread has to leave him where he stands there as it does in a Thread that is built whole. The stands are the end (the
//! list follows it), 400 points over it, the middle of what is built, its first message, and the row that the play changes where there is one. The panes are the table's and one as tall as a
//! laptop's screen, for the card that asks (b6454), whose room may come by degrees. Every cell is a line of the table as the short Thread's are, its name begun with the tag of the hall.

use super::*;

/// 110 turns: 330 items, and the last 300 are built.
const LONG: Hall = Hall { turns: 110, pane: BIG, tag: "long_" };

/// The same in a pane as tall as a laptop's screen.
const TALL: Hall = Hall { turns: 110, pane: (840.0, 900.0), tag: "tall_" };

fn check_long(cx: &mut TestAppContext, hall: Hall, play: Play) {
    let mut stands = vec![Stand::Follows, Stand::Up(400.0), Stand::Mid, Stand::Top];
    stands.extend(play.on.map(Stand::On));
    check_in(cx, hall, play, &stands);
}

macro_rules! each_long {
    ($($test:ident: $hall:ident, $play:ident;)+) => {
        $(
            #[gpui_kit::test]
            fn $test(cx: &mut TestAppContext) {
                check_long(cx, $hall, $play());
            }
        )+
    };
}

each_long! {
    a_question_over_the_field_keeps_the_place_of_a_reader_of_a_long_thread: LONG, ask_card;
    a_question_over_the_field_of_a_tall_pane_keeps_the_place_of_a_reader_of_a_long_thread: TALL, ask_card;
    an_answer_that_is_cut_into_rows_while_it_is_written_keeps_the_place_of_a_reader_of_a_long_thread: LONG, stream_blocks;
    a_run_of_calls_that_come_and_end_keeps_the_place_of_a_reader_of_a_long_thread: LONG, tools_run;
    a_call_that_ends_with_its_output_keeps_the_place_of_a_reader_of_a_long_thread: LONG, tool_card_ends;
    a_thought_that_gives_way_to_the_answer_keeps_the_place_of_a_reader_of_a_long_thread: LONG, thought_then_answer;
    the_end_of_a_turn_under_a_long_answer_keeps_the_place_of_a_reader_of_a_long_thread: LONG, turn_ends_long;
    a_picture_that_comes_late_keeps_the_place_of_a_reader_of_a_long_thread: LONG, late_picture;
    a_message_that_waited_and_is_taken_up_keeps_the_place_of_a_reader_of_a_long_thread: LONG, queue_taken;
}

/// The room that the card takes from the list comes by degrees where a card may bring it so (it does not in a window of the app today: the rows go up together in the first frame of the card,
/// b6454), and a reader who is not at the end is not asked to give it: the rows he reads stay where they are in every frame of the card's coming and of its going.
#[gpui_kit::test]
fn a_question_whose_room_comes_by_degrees_keeps_the_place_of_a_reader_of_a_long_thread(cx: &mut TestAppContext) {
    let _by_degrees = crate::chat_ui::motion::room_by_degrees_in_test();
    for hall in [LONG, TALL] {
        check_long(cx, hall, Play { name: "ask_card_by_degrees", ..ask_card() });
    }
}
