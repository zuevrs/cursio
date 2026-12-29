//! What the engine builds only for its own tests, named by the tests that are not the engine's: each item is the engine's, and the path through here
//! (`testkit::wire::pane_info_for_test`) is the one way a test of the window reaches it. The definitions stay where they are, in the engine's own
//! modules and under the gates they have, until the engine has a package of its own; then this file is what that package says it offers to tests.
//! The imports are named by the shapes of the tests that have the window, so a shape without it leaves some unused.
#![allow(unused_imports)]

pub(crate) mod accounts {
    pub(crate) use crate::accounts::{accounts_dir_for_test, active_profile_in, store_is_named_in_test};
}
pub(crate) mod acp {
    #[cfg(feature = "gui")]
    pub(crate) use crate::acp::tests::said_others::branch_lifecycle::every_told;
    pub(crate) use crate::acp::{folder_line, parse_args, stopped_events};
    #[cfg(feature = "gui")]
    pub(crate) use crate::acp::{spawn_failure_events, usage_of};
    pub(crate) mod dsh_history {
        pub(crate) use crate::acp::dsh_history::decode_bytes;
    }
    pub(crate) mod omp_rpc {
        pub(crate) use crate::acp::omp_rpc::with_test_omp_agent_dir;
    }
    pub(crate) mod capture_rows {
        pub(crate) use crate::acp::tests::capture_rows::{Rig, Step, read, recordings_of, steps_of, steps_of_corpus};
    }
}
pub(crate) mod activity {
    pub(crate) use crate::activity::fold_line;
}
pub(crate) mod adapters {
    pub(crate) mod ahead {
        pub(crate) use crate::adapters::ahead::{asked, stand_in_failed, stand_in_going};
    }
}
pub(crate) mod agent_sheet {
    pub(crate) use crate::agent_sheet::test_home;
}
pub(crate) mod agents {
    pub(crate) mod kept_programs {
        pub(crate) use crate::agents::kept_programs::stand_in;
    }
}
pub(crate) mod assistants {
    pub(crate) use crate::assistant_hand::put as leave_offer;
    pub(crate) use crate::assistants::fixtures::{empty, health, of_project, personal, place, seat, signed_in, store_at};
}
pub(crate) mod atomic_file {
    pub(crate) use crate::atomic_file::kit;
}
pub(crate) mod assistant_memory {
    pub(crate) use crate::assistant_memory::fixtures::{on, people, source, work, work_of};
}
pub(crate) mod assistant_find {
    pub(crate) use crate::assistant_find::fixtures;
}
pub(crate) mod task_find {
    pub(crate) use crate::task_find::stand_in;
}
#[cfg(feature = "gui")]
pub(crate) mod browser {
    pub(crate) mod native {
        #[cfg(feature = "gui")]
        pub(crate) use crate::browser::native::seam;
    }
}
pub(crate) mod catalogue {
    pub(crate) use crate::catalogue::known_bad_in;
    #[cfg(all(feature = "offscreen", unix))]
    pub(crate) use crate::catalogue::{programs_refused, refuse_programs};
    #[cfg(unix)]
    pub(crate) use crate::catalogue::search_in_tests;
}
pub(crate) mod chat {
    pub(crate) mod kept_notes {
        pub(crate) use crate::chat::kept_notes::use_test_dir;
    }
}
pub(crate) mod chat_kept {
    pub(crate) use crate::chat_kept::save;
}
pub(crate) mod chat_options {
    pub(crate) use crate::chat_options::fixtures;
}
pub(crate) mod checkpoint {
    pub(crate) use crate::checkpoint::{on_turn_end, on_turn_start};
}
pub(crate) mod cmdblocks {
    #[cfg(feature = "gui")]
    pub(crate) use crate::cmdblocks::long_tests::folded_output;
    pub(crate) use crate::cmdblocks::scans;
}
pub(crate) mod command_link {
    pub(crate) use crate::command_link::remove;
    pub(crate) mod world {
        pub(crate) use crate::command_link::world::choose;
    }
}
pub(crate) mod config {
    pub(crate) use crate::config::{OwnWindow, restore_state_tests, template_for};
    pub(crate) use crate::config::voice_terms::TermEdit;
    #[cfg(feature = "offscreen")]
    pub(crate) use crate::config::forget_test_marks;
}
pub(crate) mod cursor_store {
    pub(crate) use crate::cursor_store::chat_hash;
}
pub(crate) mod disk {
    pub(crate) use crate::disk::asks;
}
pub(crate) mod doctor {
    pub(crate) mod standing {
        pub(crate) use crate::doctor::standing::sample_look_at;
    }
}
pub(crate) mod escapes {
    pub(crate) use crate::escapes::corpus;
}
pub(crate) mod facts {
    pub(crate) use crate::facts::card;
}
pub(crate) mod far {
    pub(crate) mod stalled {
        pub(crate) use crate::far::stalled::quickly;
    }
}
pub(crate) mod firstrun {
    pub(crate) use crate::firstrun::install_lines;
}
pub(crate) mod git_pace {
    pub(crate) use crate::git_pace::tell;
}
pub(crate) mod gitops {
    pub(crate) use crate::gitops::{forget_gh_in_tests, hunks, use_gh_in_tests};
    #[cfg(feature = "gui")]
    pub(crate) use crate::gitops::NoLink;
}
pub(crate) mod i18n {
    pub(crate) use crate::i18n::forced;
}
pub(crate) mod import {
    #[cfg(feature = "gui")]
    pub(crate) use crate::import::rollback_tests::{MINE, T0, Stand, cut_after, settings, twice, was_met};
    #[cfg(feature = "gui")]
    pub(crate) use crate::import::keys_tests::{check_commands, everything};
    pub(crate) use crate::import::tests_folder;
    #[cfg(feature = "gui")]
    pub(crate) use crate::import::use_schemes_dir_of_test;
}
pub(crate) mod install {
    #[cfg(all(windows, feature = "gui"))]
    pub(crate) use crate::install::staged_step_tests::hold_for_reading;
    pub(crate) use crate::install::change;
}
pub(crate) mod library_skills {
    pub(crate) use crate::library_skills::install;
}
pub(crate) mod limits {
    pub(crate) use crate::limits::reset_clock;
    #[cfg(feature = "offscreen")]
    pub(crate) use crate::limits::{
        AntigravityFailure, CursorFailure, Failure, UsageWhich, answer_antigravity_in_test, answer_cursor_in_test, answer_in_test, answer_usage_in_test, antigravity_present_in_test, ask_state,
        clock_in_test, cursor_present_in_test, told_in_test, usage_present_in_test,
    };
    pub(crate) mod near {
        pub(crate) use crate::limits::near::keep_in;
    }
    pub(crate) mod own_usage {
        pub(crate) use crate::limits::own_usage::present_in_test;
    }
}
pub(crate) mod mcp_setup {
    pub(crate) use crate::mcp_setup::be_patient_for;
}
#[cfg(feature = "gui")]
pub(crate) mod memory {
    #[cfg(feature = "gui")]
    pub(crate) use crate::memory::given_back;
}
pub(crate) mod models_probe {
    pub(crate) use crate::models_probe::{allow_in_test, failed, reading, retry_after_in_test};
}
pub(crate) mod motion_flags {
    pub(crate) use crate::motion_flags::{asked_for_less_in_test, forget_the_ask_for_less_in_test};
}
#[cfg(all(windows, feature = "gui"))]
pub(crate) mod os_exec {
    pub(crate) use crate::os_exec::with_text_editor;
}
#[cfg(any(unix, windows))]
pub(crate) mod os_socket {
    pub(crate) use crate::os_socket::Listener;
}
pub(crate) mod plugin_scaffold {
    pub(crate) use crate::plugin_scaffold::scaffold_plugin;
}
pub(crate) mod plugin_scenes {
    pub(crate) use crate::plugin_scenes::{scenes_in, scenes_on};
}
pub(crate) mod osc {
    pub(crate) use crate::osc::with_ceiling;
}
#[cfg(windows)]
pub(crate) mod os_fs {
    pub(crate) use crate::os_fs::rename_refusals;
}
pub(crate) mod procinfo {
    pub(crate) use crate::procinfo::{HomePin, home_is_pinned_in_test, pin_home_in_test};
    #[cfg(windows)]
    pub(crate) use crate::procinfo::started_ticks;
}
pub(crate) mod project_folders {
    pub(crate) use crate::project_folders::fixtures::Scene;
}
pub(crate) mod projects {
    pub(crate) use crate::projects::copy_names_tests;
}
#[cfg(unix)]
pub(crate) mod remote {
    #[cfg(all(feature = "gui", unix))]
    pub(crate) use crate::remote::connector_through;
    #[cfg(unix)]
    pub(crate) use crate::remote::program_in_test;
}
pub(crate) mod screen {
    pub(crate) use crate::screen::{asked, pretend_access, pretend_build, pretend_no_list, pretend_second};
    pub(crate) mod attended {
        pub(crate) use crate::screen::attended::fake::{Element, Fake};
        pub(crate) use crate::screen::attended::rig::{ALONE, Rig};
        pub(crate) use crate::screen::attended::stand_in::{Machine, Port};
        pub(crate) use crate::screen::attended::uninstall;
    }
    pub(crate) mod attended_host {
        pub(crate) use crate::screen::attended_host::station::isolated::Isolated;
    }
    pub(crate) mod attended_ui {
        pub(crate) use crate::screen::attended_ui::reset;
    }
}
pub(crate) mod scrollsave {
    pub(crate) use crate::scrollsave::use_test_draft_dir;
}
pub(crate) mod server {
    #[cfg(feature = "gui")]
    pub(crate) use crate::server::sync_attach_tests::{Window, check_cuts, check_expiry};
    pub(crate) mod threads {
        pub(crate) use crate::server::threads::refuse;
    }
}
pub(crate) mod sessions {
    pub(crate) use crate::sessions::{WallPin, claude_folder, homes_for_test, omp_folder, opencode_fixture, pin_wall_in_test, test_noon};
    #[cfg(feature = "gui")]
    pub(crate) use crate::sessions::Known;
    #[cfg(feature = "offscreen")]
    pub(crate) use crate::sessions::by_id_off_for_test;
    pub(crate) mod cursor_live {
        pub(crate) use crate::sessions::cursor_live::bases_for_test;
    }
}
pub(crate) mod small_jobs {
    pub(crate) use crate::small_jobs::{Kept, forget, keep_for_test, keep_in};
}
#[cfg(unix)]
pub(crate) mod ssh_agent {
    #[cfg(unix)]
    pub(crate) use crate::ssh_agent::{choice_in_test, say_mac_in_test};
}
pub(crate) mod stuck_disk {
    pub(crate) use crate::stuck_disk::{ASKED_LATE_HERE, PATIENCE_QUICK, QUICK_HERE, WAITED_HERE, WAITED_LATE_HERE, held_disk, hold_out, said_of, slow_disk, until_back, until_said};
}
pub(crate) mod suggest {
    pub(crate) use crate::suggest::learned_here;
}
pub(crate) mod thread_states {
    pub(crate) use crate::thread_states::{describe, describe_with};
    pub(crate) mod ended {
        pub(crate) use crate::thread_states::ended::{end_thread, node_page_way_in, node_way_in};
    }
}
pub(crate) mod thread_usage {
    pub(crate) use crate::thread_usage::use_test_dir;
}
pub(crate) mod transfer {
    pub(crate) use crate::transfer::FAR_FACTS;
}
pub(crate) mod update_check {
    #[cfg(unix)]
    pub(crate) use crate::update_check::download_signed_tests::net::check_restart;
    pub(crate) use crate::update_check::{agents_tests, real_feeds_tests};
    pub(crate) mod agents {
        pub(crate) use crate::update_check::agents::run;
    }
    pub(crate) mod signed {
        pub(crate) use crate::update_check::signed::{fixtures, use_key_in_this_test};
    }
}
pub(crate) mod vendors {
    pub(crate) use crate::vendors::{all, real_screens_tests, send_now_tip, session_picks_fixture, with_tenth};
    pub(crate) mod session_actions {
        pub(crate) use crate::vendors::session_actions::{tells_its_reply_apart, ways::Message};
    }
    pub(crate) mod claude {
        pub(crate) use crate::vendors::claude::{RUN_CLAUDE, claude_add};
    }
    pub(crate) mod codex {
        pub(crate) use crate::vendors::codex::RUN_CODEX;
    }
    pub(crate) mod cursor {
        pub(crate) use crate::vendors::cursor::RUN_CURSOR;
        pub(crate) mod kind {
            pub(crate) use crate::vendors::cursor::kind::{forced, forced_twins};
        }
    }
    pub(crate) mod dsh {
        #[cfg(feature = "offscreen")]
        pub(crate) use crate::vendors::dsh::TestHome;
    }
    pub(crate) mod forced_effort {
        pub(crate) use crate::vendors::forced_effort::{EnvPin, pin_environment_in_test};
    }
    pub(crate) mod gemini {
        pub(crate) use crate::vendors::gemini::RUN_GEMINI;
    }
    pub(crate) mod grok {
        pub(crate) use crate::vendors::grok::RUN_GROK;
    }
    pub(crate) mod opencode {
        pub(crate) use crate::vendors::opencode::forced;
    }
}
pub(crate) mod welcome {
    pub(crate) mod plan {
        pub(crate) use crate::welcome::plan::{homebrew_in_test, node_install_line_in};
    }
}
pub(crate) mod win_install {
    #[cfg(windows)]
    pub(crate) use crate::win_install::beside::{begin_restart, check};
    pub(crate) use crate::win_install::{UNDER_LOCAL, launcher_text};
}
pub(crate) mod wire {
    pub(crate) use crate::wire::pane_info_for_test;
}
pub(crate) mod zone {
    pub(crate) use crate::zone::local_in_test;
}

pub(crate) mod launch_record {
    pub(crate) use crate::launch_record::begin_at;
}

#[cfg(feature = "gui")]
pub(crate) use crate::marks::tests::prompt_session;
