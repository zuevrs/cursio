use super::*;

#[test]
fn omp_profile_stays_with_its_running_thread_after_the_active_account_changes() {
    let here = crate::testkit::scratch::Scratch::new("omp-profile-binding");
    let base = here.create();
    let _store = crate::testkit::accounts::accounts_dir_for_test(base);
    let mine = accounts::add_in(base, Product::Omp, "work", 0).unwrap();
    accounts::add_in(base, Product::Omp, "other", 0).unwrap();
    let other = accounts::use_profile_in(base, Product::Omp, "other", 0).unwrap();
    assert_eq!(local(Some("work"), false).unwrap(), Some(mine.dir));
    assert_eq!(local(None, false).unwrap(), Some(other.dir));
    assert_eq!(local(Some(""), false).unwrap(), None);
    assert_eq!(local(None, true).unwrap(), None);
    assert!(local(Some("work"), true).unwrap().is_some());
    for unknown in ["..", "../outside", "work ", &"a".repeat(64)] {
        assert!(local(Some(unknown), false).is_err());
    }
}

#[test]
fn omp_profile_over_ssh_never_falls_back_to_the_active_account() {
    let rows = serde_json::json!([
        {"product":"omp","profile":"other","active":true,"dir":"/a/omp/other"},
        {"product":"omp","profile":"work","active":false,"dir":"/t's Файлы/omp/work"},
        {"product":"pi","profile":"work","dir":"/a/pi/work"}
    ]);
    assert_eq!(remote_folder(&rows.to_string(), "work").unwrap(), "/t's Файлы/omp/work");
    assert!(remote_folder(&rows.to_string(), "missing").is_err());
    for rows in [
        serde_json::json!([rows[1], rows[1]]),
        serde_json::json!([{"product":"omp","profile":"work","dir":"/a/omp/other"}]),
        serde_json::json!([{"product":"omp","profile":"work","dir":"relative/omp/work"}]),
    ] {
        assert!(remote_folder(&rows.to_string(), "work").is_err());
    }
}

#[cfg(unix)]
#[test]
fn omp_profile_read_and_write_use_the_same_remote_folder_with_the_project_account() {
    let here = crate::testkit::scratch::Scratch::new("omp-profile-over-ssh");
    let body = r#"#!/bin/sh
set -eu
if [ "$1" = config ]; then
[ "$PI_CODING_AGENT_DIR" = "/t's Файлы/omp/work" ] || exit 98
[ -f ./inside-project ] || exit 97
printf '%s\n' "$2"
exit 0
fi
for line in "$@"; do :; done
case "$line" in
*account*list*omp*--json*)
    printf '%s\n' "[{\"product\":\"omp\",\"profile\":\"work\",\"dir\":\"/t's Файлы/omp/work\"}]"
    ;;
*config*tools.approvalMode*)
    export HOME="${0%/*}"
    export CURSIO_OMP_CONFIG_BIN="$0"
    exec /bin/sh -c "$line"
    ;;
*) exit 99 ;;
esac
"#;
    let base = here.create();
    let folder = base.join("t's Файлы $HOME");
    std::fs::create_dir(&folder).unwrap();
    std::fs::File::create(folder.join("inside-project")).unwrap();
    let script = crate::testkit::stage::executable(&base.join("mock"), body);
    let _guard = crate::testkit::remote::program_in_test(script.to_str().unwrap());
    let machine = MachineConfig { name: "test".into(), host: "test.invalid".into(), command: None, ssh_args: vec![], watch: false };
    let runner = NamedRemote::new(machine, "work", Some("~/t's Файлы $HOME"));
    for verb in ["get", "set"] {
        let got = runner.run(&["config".into(), verb.into(), "tools.approvalMode".into()]).unwrap();
        assert_eq!(got.status, 0, "{}", got.stderr);
        assert_eq!(got.stdout.trim(), verb);
    }
}

#[cfg(unix)]
#[test]
fn omp_profile_local_runner_reads_the_project_layer_only_in_the_thread_folder() {
    let here = crate::testkit::scratch::Scratch::new("omp-profile-folder");
    let base = here.create();
    let program = crate::testkit::stage::executable(&base.join("mock"), "#!/bin/sh\ntest -f ./inside-project || exit 97\n");
    let folder = base.join("Project's Файлы");
    std::fs::create_dir(&folder).unwrap();
    std::fs::File::create(folder.join("inside-project")).unwrap();
    let mut runner = crate::omp_config::Local::with_program(program, Vec::new());
    runner.folder = Some(folder);
    assert_eq!(runner.run(&[]).unwrap().status, 0);
    runner.folder = Some(base.join("gone"));
    assert!(runner.run(&[]).is_err());
}
