//! Engine fixtures exposed to application tests.
#![allow(unused_imports)]

pub mod accounts {
    pub use crate::accounts::{accounts_dir_for_test, active_profile_in, store_is_named_in_test};
}
pub mod acp {
    #[cfg(feature = "gui")]
    pub use crate::acp::tests::said_others::branch_lifecycle::every_told;
    pub use crate::acp::{folder_line, parse_args, stopped_events};
    #[cfg(feature = "gui")]
    pub use crate::acp::{spawn_failure_events, usage_of};
    pub mod dsh_history {
        pub use crate::acp::dsh_history::decode_bytes;
    }
    pub mod omp_rpc {
        pub use crate::acp::omp_rpc::with_test_omp_agent_dir;
    }
    pub mod capture_rows {
        pub use crate::acp::tests::capture_rows::{Rig, Step, read, recordings_of, steps_of, steps_of_corpus};
    }
}
pub mod activity {
    pub use crate::activity::fold_line;
}
pub mod adapters {
    pub mod ahead {
        pub use crate::adapters::ahead::{asked, stand_in_failed, stand_in_going};
    }
}
pub mod agent_sheet {
    pub use crate::agent_sheet::test_home;
}
pub mod agents {
    pub mod kept_programs {
        pub use crate::agents::kept_programs::stand_in;
    }
}
pub mod assistants {
    pub use crate::assistant_hand::put as leave_offer;
    pub use crate::assistants::fixtures::{empty, health, of_project, personal, place, seat, signed_in, store_at};
}
pub mod atomic_file {
    pub use crate::atomic_file::kit;
}
pub mod assistant_memory {
    pub use crate::assistant_memory::fixtures::{on, people, source, work, work_of};
}
pub mod assistant_find {
    pub use crate::assistant_find::fixtures;
}
pub mod task_find {
    pub use crate::task_find::stand_in;
}
pub mod catalogue {
    pub use crate::catalogue::known_bad_in;
    #[cfg(all(feature = "offscreen", unix))]
    pub use crate::catalogue::{programs_refused, refuse_programs};
    #[cfg(unix)]
    pub use crate::catalogue::search_in_tests;
}
pub mod chat {
    pub mod kept_notes {
        pub use crate::chat::kept_notes::use_test_dir;
    }
}
pub mod chat_kept {
    pub use crate::chat_kept::save;
}
pub mod chat_options {
    pub use crate::chat_options::fixtures;
}
pub mod checkpoint {
    pub use crate::checkpoint::{on_turn_end, on_turn_start};
}
pub mod cmdblocks {
    #[cfg(feature = "gui")]
    pub use crate::cmdblocks::long_tests::folded_output;
    pub use crate::cmdblocks::scans;
}
pub mod command_link {
    pub use crate::command_link::remove;
    pub mod world {
        pub use crate::command_link::world::choose;
    }
}
pub mod config {
    pub use crate::config::{OwnWindow, restore_state_tests, template_for};
    pub use crate::config::voice_terms::TermEdit;
    #[cfg(feature = "offscreen")]
    pub use crate::config::forget_test_marks;
}
pub mod cursor_store {
    pub use crate::cursor_store::chat_hash;
}
pub mod disk {
    pub use crate::disk::asks;
}
pub mod doctor {
    pub mod standing {
        pub use crate::doctor::standing::sample_look_at;
    }
}
pub mod escapes {
    pub use crate::escapes::corpus;
}
pub mod facts {
    pub use crate::facts::card;
}
pub mod far {
    pub mod stalled {
        pub use crate::far::stalled::quickly;
    }
}
pub mod firstrun {
    pub use crate::firstrun::install_lines;
}
pub mod git_pace {
    pub use crate::git_pace::tell;
}
pub mod gitops {
    pub use crate::gitops::{forget_gh_in_tests, hunks, use_gh_in_tests};
    #[cfg(feature = "gui")]
    pub use crate::gitops::NoLink;
}
pub mod i18n {
    pub use crate::i18n::forced;
}
pub mod import {
    #[cfg(feature = "gui")]
    pub use crate::import::rollback_tests::{MINE, T0, Stand, cut_after, settings, twice, was_met};
    #[cfg(feature = "gui")]
    pub use crate::import::keys_tests::{check_commands, everything};
    pub use crate::import::tests_folder;
    #[cfg(feature = "gui")]
    pub use crate::import::use_schemes_dir_of_test;
}
pub mod install {
    #[cfg(all(windows, feature = "gui"))]
    pub use crate::install::staged_step_tests::hold_for_reading;
    pub use crate::install::change;
}
pub mod library_skills {
    pub use crate::library_skills::install;
}
pub mod limits {
    pub use crate::limits::reset_clock;
    #[cfg(feature = "offscreen")]
    pub use crate::limits::{
        AntigravityFailure, CursorFailure, Failure, UsageWhich, answer_antigravity_in_test, answer_cursor_in_test, answer_in_test, answer_usage_in_test, antigravity_present_in_test, ask_state,
        clock_in_test, cursor_present_in_test, told_in_test, usage_present_in_test,
    };
    pub mod near {
        pub use crate::limits::near::keep_in;
    }
    pub mod own_usage {
        pub use crate::limits::own_usage::present_in_test;
    }
}
pub mod mcp_setup {
    pub use crate::mcp_setup::be_patient_for;
}
#[cfg(feature = "gui")]
pub mod memory {
    #[cfg(feature = "gui")]
    pub use crate::memory::given_back;
}
pub mod models_probe {
    pub use crate::models_probe::{allow_in_test, failed, reading, retry_after_in_test};
}
pub mod motion_flags {
    pub use crate::motion_flags::{asked_for_less_in_test, forget_the_ask_for_less_in_test};
}
#[cfg(all(windows, feature = "gui"))]
pub mod os_exec {
    pub use crate::os_exec::with_text_editor;
}
#[cfg(any(unix, windows))]
pub mod os_socket {
    pub use crate::os_socket::Listener;
}
pub mod plugin_scaffold {
    pub use crate::plugin_scaffold::scaffold_plugin;
}
pub mod plugin_scenes {
    pub use crate::plugin_scenes::{scenes_in, scenes_on};
}
pub mod osc {
    pub use crate::osc::with_ceiling;
}
#[cfg(windows)]
pub mod os_fs {
    pub use crate::os_fs::rename_refusals;
}
pub mod procinfo {
    pub use crate::procinfo::{HomePin, home_is_pinned_in_test, pin_home_in_test};
    #[cfg(windows)]
    pub use crate::procinfo::started_ticks;
}
pub mod project_folders {
    pub use crate::project_folders::fixtures::Scene;
}
pub mod projects {
    pub use crate::projects::copy_names_tests;
}
#[cfg(unix)]
pub mod remote {
    #[cfg(all(feature = "gui", unix))]
    pub use crate::remote::connector_through;
    #[cfg(unix)]
    pub use crate::remote::program_in_test;
}
pub mod screen {
    pub use crate::screen::{asked, pretend_access, pretend_build, pretend_no_list, pretend_second};
    pub mod attended {
        pub use crate::screen::attended::fake::{Element, Fake};
        pub use crate::screen::attended::rig::{ALONE, Rig};
        pub use crate::screen::attended::stand_in::{Machine, Port};
        pub use crate::screen::attended::uninstall;
    }
    pub mod attended_host {
        pub use crate::screen::attended_host::station::isolated::Isolated;
    }
    pub mod attended_ui {
        pub use crate::screen::attended_ui::reset;
    }
}
pub mod scrollsave {
    pub use crate::scrollsave::use_test_draft_dir;
}
pub mod server {
    #[cfg(feature = "gui")]
    pub use crate::server::sync_attach_tests::{Window, check_cuts, check_expiry};
    pub mod threads {
        pub use crate::server::threads::refuse;
    }
}
pub mod sessions {
    pub use crate::sessions::{WallPin, claude_folder, homes_for_test, omp_folder, opencode_fixture, pin_wall_in_test, test_noon};
    #[cfg(feature = "gui")]
    pub use crate::sessions::Known;
    #[cfg(feature = "offscreen")]
    pub use crate::sessions::by_id_off_for_test;
    pub mod cursor_live {
        pub use crate::sessions::cursor_live::bases_for_test;
    }
}
pub mod small_jobs {
    pub use crate::small_jobs::{Kept, forget, keep_for_test, keep_in};
}
#[cfg(unix)]
pub mod ssh_agent {
    #[cfg(unix)]
    pub use crate::ssh_agent::{choice_in_test, say_mac_in_test};
}
pub mod stuck_disk {
    pub use crate::stuck_disk::{ASKED_LATE_HERE, PATIENCE_QUICK, QUICK_HERE, WAITED_HERE, WAITED_LATE_HERE, held_disk, hold_out, said_of, slow_disk, until_back, until_said};
}
pub mod suggest {
    pub use crate::suggest::learned_here;
}
pub mod thread_states {
    pub use crate::thread_states::{describe, describe_with};
    pub mod ended {
        pub use crate::thread_states::ended::{end_thread, node_page_way_in, node_way_in};
    }
}
pub mod thread_usage {
    pub use crate::thread_usage::use_test_dir;
}
pub mod transfer {
    pub use crate::transfer::FAR_FACTS;
}
pub mod update_check {
    #[cfg(unix)]
    pub use crate::update_check::download_signed_tests::net::check_restart;
    pub use crate::update_check::{agents_tests, real_feeds_tests};
    pub mod agents {
        pub use crate::update_check::agents::run;
    }
    pub mod signed {
        pub use crate::update_check::signed::{fixtures, use_key_in_this_test};
    }
}
pub mod vendors {
    pub use crate::vendors::{all, real_screens_tests, send_now_tip, session_picks_fixture, with_tenth};
    pub mod session_actions {
        pub use crate::vendors::session_actions::{tells_its_reply_apart, ways::Message};
    }
    pub mod claude {
        pub use crate::vendors::claude::{RUN_CLAUDE, claude_add};
    }
    pub mod codex {
        pub use crate::vendors::codex::RUN_CODEX;
    }
    pub mod cursor {
        pub use crate::vendors::cursor::RUN_CURSOR;
        pub mod kind {
            pub use crate::vendors::cursor::kind::{forced, forced_twins};
        }
    }
    pub mod dsh {
        #[cfg(feature = "offscreen")]
        pub use crate::vendors::dsh::TestHome;
    }
    pub mod forced_effort {
        pub use crate::vendors::forced_effort::{EnvPin, pin_environment_in_test};
    }
    pub mod gemini {
        pub use crate::vendors::gemini::RUN_GEMINI;
    }
    pub mod grok {
        pub use crate::vendors::grok::RUN_GROK;
    }
    pub mod opencode {
        pub use crate::vendors::opencode::forced;
    }
}
pub mod welcome {
    pub mod plan {
        pub use crate::welcome::plan::{homebrew_in_test, node_install_line_in};
    }
}
pub mod win_install {
    #[cfg(windows)]
    pub use crate::win_install::beside::{begin_restart, check};
    pub use crate::win_install::{UNDER_LOCAL, launcher_text};
}
pub mod wire {
    pub use crate::wire::pane_info_for_test;
}
pub mod zone {
    pub use crate::zone::local_in_test;
}

pub mod launch_record {
    pub use crate::launch_record::begin_at;
}

#[cfg(feature = "gui")]
pub use crate::marks::tests::prompt_session;
