//! The tests of the bridge to dsh's SDK: a stand-in server drives each of them (`stand_in`), and nothing is run, no program and no network. They say what the Thread comes to, never how it
//! looks: a message into a turn that runs, a Stop that ends the process and begins it again, the decisions that a person gives, the helpers, and the lines that a server or a program may say that
//! are not what was meant.

use super::*;

use super::stand_in::*;

mod asks;
mod handshake;
mod helper_list;
mod helper_words;
mod hostile;
mod kinds;
mod log_shapes;
mod plan_card;
mod steer;
mod stop;
mod turn;
mod words;
mod command_readers;
mod late_attribution;
mod late_state;
mod modes_and_commands;
mod own_turns;
mod permission_and_goal;
mod signals;
