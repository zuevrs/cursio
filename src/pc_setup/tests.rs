//! The verdicts of the four steps and the texts that they put on the clipboard: they are decided from facts and need no Windows to be tested.

use super::*;

/// A PC that is right in every step: an administrator, Cursio's launcher, sshd running and started at every boot, port 22 answering, one Private network and a rule for it, the shared key file with a key
/// in it and an access list that is closed.
fn right() -> Facts {
    Facts::parse(
        "pc=DESK-4F2K\nuser=alice\nsid=S-1-5-21-1-2-3-1001\naccount=administrator\nelevated=1\n\
         cursio=C:\\Users\\alice\\AppData\\Local\\Programs\\Cursio\\cursio.cmd\ncursio_launcher=1\n\
         sshd=4\nsshd_start=2\nport=ssh:SSH-2.0-OpenSSH_for_Windows_9.5\n\
         rule=present\nrule_enabled=1\nrule_profile=3\nnet=12|1|1|Home\nnets=done\naddr=192.168.1.20|12\n\
         key_path=C:\\ProgramData\\ssh\\administrators_authorized_keys\nkey_shared=1\nkey=readable\nkey_count=1\nacl=\n",
    )
}

fn states(facts: &Facts) -> Vec<State> {
    steps(facts).iter().map(|step| step.state).collect()
}

fn codes(step: &Step) -> Vec<String> {
    step.lines.iter().map(|line| line.say.code()).collect()
}

fn network(index: u32, kind: Kind, up: bool, name: &str) -> Network {
    Network { index, kind, up, name: name.to_string() }
}

#[test]
fn a_pc_that_is_right_in_every_step_has_four_steps_ready_and_nothing_to_paste() {
    let steps = steps(&right());
    assert_eq!(steps.iter().map(|step| step.which).collect::<Vec<_>>(), Which::ALL);
    assert!(steps.iter().all(|step| step.state == State::Ready), "{steps:?}");
    assert!(steps.iter().all(|step| step.commands.is_none()));
}

#[test]
fn the_step_of_the_mac_has_the_two_things_to_type_and_the_address_as_another_way_to_the_host() {
    let steps = steps(&right());
    let typed = &steps[3].typed;
    assert_eq!(typed.len(), 2);
    assert_eq!((typed[0].what, typed[0].text.as_str()), (Typing::Host, "alice@DESK-4F2K"));
    assert_eq!(typed[0].address.as_deref(), Some("alice@192.168.1.20"));
    assert_eq!((typed[1].what, typed[1].text.as_str()), (Typing::Command, r"command = 'C:\Users\alice\AppData\Local\Programs\Cursio\cursio.cmd'"));
}

#[test]
fn the_step_of_the_mac_waits_until_the_steps_above_it_are_ready() {
    let mut facts = right();
    facts.sshd = Sshd::Stopped;
    let steps = steps(&facts);
    assert_eq!(steps[1].state, State::Todo);
    assert_eq!(steps[3].state, State::Waits);
    assert_eq!(steps[3].typed.len(), 2, "the two things are shown while it waits, so that they can be read before they are typed");
}

#[test]
fn a_step_whose_facts_are_not_known_is_not_sure_and_never_ready() {
    let steps = steps(&Facts::default());
    assert_eq!(steps.iter().map(|step| step.state).collect::<Vec<_>>(), [State::Unsure; 4]);
    assert_eq!(codes(&steps[0]), ["cursio-unknown"]);
    assert!(steps[3].typed.is_empty(), "no name and no place are known, so nothing is offered to be typed");
}

#[test]
fn nothing_is_said_of_a_pc_before_the_first_look_is_in() {
    let looking = looking();
    assert_eq!(looking.len(), 4);
    assert!(looking.iter().all(|step| step.state == State::Looking && step.lines.is_empty() && step.commands.is_none() && step.typed.is_empty()));
}

#[test]
fn the_launcher_and_a_program_of_one_build_are_told_apart() {
    let mut facts = right();
    assert_eq!(codes(&steps(&facts)[0]), ["cursio-launcher"]);
    facts.cursio = Some(Place { path: r"C:\tools\cursio.exe".into(), launcher: false });
    assert_eq!(codes(&steps(&facts)[0]), ["cursio-program"]);
    assert_eq!(steps(&facts)[0].state, State::Ready);
}

#[test]
fn a_service_that_is_not_there_is_to_be_installed_and_started_and_one_that_is_stopped_is_to_be_started() {
    let mut facts = right();
    facts.sshd = Sshd::Absent;
    let step = &steps(&facts)[1];
    assert_eq!(step.state, State::Todo);
    assert_eq!(codes(step)[0], "sshd-absent");
    assert_eq!(
        step.commands.as_deref(),
        Some("Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0\nSet-Service -Name sshd -StartupType Automatic\nStart-Service -Name sshd")
    );
    facts.sshd = Sshd::Stopped;
    assert_eq!(steps(&facts)[1].commands.as_deref(), Some("Set-Service -Name sshd -StartupType Automatic\nStart-Service -Name sshd"));
}

#[test]
fn a_service_that_runs_but_does_not_start_at_boot_is_set_to_start_and_not_started_again() {
    for start in [Start::Manual, Start::Disabled] {
        let mut facts = right();
        facts.sshd = Sshd::Running(start);
        let step = &steps(&facts)[1];
        assert_eq!(step.state, State::Todo, "{start:?}");
        assert_eq!(step.commands.as_deref(), Some("Set-Service -Name sshd -StartupType Automatic"));
    }
}

#[test]
fn a_service_that_the_look_could_not_read_gets_commands_that_are_safe_to_run_whatever_it_was() {
    let mut facts = right();
    facts.sshd = Sshd::Unknown;
    let step = &steps(&facts)[1];
    assert_eq!(step.state, State::Unsure);
    assert_eq!(codes(step)[0], "sshd-unknown");
    assert!(step.commands.as_deref().is_some_and(|commands| commands.contains("Add-WindowsCapability") && commands.contains("Start-Service")));
}

#[test]
fn port_22_is_asked_only_of_a_service_that_runs_and_says_what_answers() {
    let mut facts = right();
    for (port, line, state) in [
        (Port::Other, "port-not-ssh", State::Todo),
        (Port::Silent, "port-silent", State::Todo),
        (Port::Unknown, "port-unknown", State::Unsure),
    ] {
        facts.port = port;
        let step = &steps(&facts)[1];
        assert_eq!((codes(step)[1].as_str(), step.state), (line, state));
        assert!(step.commands.is_none(), "no command of Windows moves the port that a person set in sshd_config");
    }
    facts.sshd = Sshd::Stopped;
    assert_eq!(codes(&steps(&facts)[1]), ["sshd-stopped", "network-private", "rule-open"], "a service that does not run answers nothing, and the line of the port is left out");
}

#[test]
fn a_pc_on_a_public_network_is_made_private_by_its_index_and_a_private_one_is_left_alone() {
    let mut facts = right();
    facts.networks = Some(vec![network(7, Kind::Public, true, "Cafe"), network(9, Kind::Public, true, "Hotel")]);
    let step = &steps(&facts)[1];
    assert_eq!(step.state, State::Todo);
    assert_eq!(codes(step).iter().filter(|code| *code == "network-public").count(), 2);
    assert_eq!(
        step.commands.as_deref(),
        Some("Set-NetConnectionProfile -InterfaceIndex 7 -NetworkCategory Private\nSet-NetConnectionProfile -InterfaceIndex 9 -NetworkCategory Private")
    );
    facts.networks = Some(vec![network(7, Kind::Public, true, "Cafe"), network(12, Kind::Private, true, "Home")]);
    let step = &steps(&facts)[1];
    assert_eq!(step.state, State::Ready, "one network that lets ssh in is enough: the other is a Public one that nobody asked to change");
    assert!(step.commands.is_none());
}

#[test]
fn a_network_that_is_not_connected_does_not_count_and_a_pc_with_none_is_to_be_connected() {
    let mut facts = right();
    facts.networks = Some(vec![network(7, Kind::Public, false, "Old cafe"), network(12, Kind::Private, true, "Home")]);
    assert_eq!(steps(&facts)[1].state, State::Ready);
    facts.networks = Some(vec![network(12, Kind::Private, false, "Home")]);
    let step = &steps(&facts)[1];
    assert_eq!((step.state, codes(step)[2].as_str()), (State::Todo, "network-none"));
    assert!(step.commands.is_none());
    facts.networks = None;
    let step = &steps(&facts)[1];
    assert_eq!((step.state, codes(step)[2].as_str()), (State::Unsure, "network-unknown"));
}

#[test]
fn the_rule_of_the_firewall_is_made_turned_on_or_widened_by_what_it_is() {
    let mut facts = right();
    facts.rule = Rule::Absent;
    let step = &steps(&facts)[1];
    assert_eq!(codes(step).last().map(String::as_str), Some("rule-absent"));
    assert_eq!(
        step.commands.as_deref(),
        Some(
            "New-NetFirewallRule -Name OpenSSH-Server-In-TCP -DisplayName 'OpenSSH Server (sshd)' -Enabled True -Direction Inbound -Protocol TCP -Action Allow -LocalPort 22 -Profile Private,Domain"
        )
    );
    facts.rule = Rule::Present { enabled: false, profiles: 3 };
    assert_eq!(steps(&facts)[1].commands.as_deref(), Some("Enable-NetFirewallRule -Name OpenSSH-Server-In-TCP"));
    facts.rule = Rule::Present { enabled: true, profiles: 4 };
    let step = &steps(&facts)[1];
    assert_eq!(codes(step).last().map(String::as_str), Some("rule-not-for"));
    assert_eq!(step.commands.as_deref(), Some("Set-NetFirewallRule -Name OpenSSH-Server-In-TCP -Profile Private,Domain"));
    for profiles in [0, 2, 3, 6, 7] {
        facts.rule = Rule::Present { enabled: true, profiles };
        assert_eq!(steps(&facts)[1].state, State::Ready, "profiles {profiles} hold for a Private network");
    }
    facts.rule = Rule::Unknown;
    assert_eq!((steps(&facts)[1].state, codes(&steps(&facts)[1]).last().cloned()), (State::Unsure, Some("rule-unknown".to_string())));
}

#[test]
fn a_rule_is_asked_to_hold_for_the_kind_of_the_network_that_the_pc_is_on_and_for_a_private_one_where_it_is_on_none() {
    let mut facts = right();
    facts.networks = Some(vec![network(3, Kind::Domain, true, "corp.example")]);
    facts.rule = Rule::Present { enabled: true, profiles: 2 };
    assert_eq!(steps(&facts)[1].state, State::Todo, "a rule for Private only does not hold on a domain network");
    facts.rule = Rule::Present { enabled: true, profiles: 1 };
    assert_eq!(steps(&facts)[1].state, State::Ready);
    facts.networks = Some(vec![network(7, Kind::Public, true, "Cafe")]);
    let step = &steps(&facts)[1];
    assert!(step.commands.as_deref().is_some_and(|commands| commands.contains("Set-NetFirewallRule")), "the Private network that the Public one is made needs a rule that holds for it: {step:?}");
}

#[test]
fn the_key_file_is_to_be_made_when_it_is_not_there_and_filled_when_it_has_no_key() {
    let mut facts = right();
    facts.keys = Keys::Missing;
    let step = &steps(&facts)[2];
    assert_eq!(step.state, State::Todo);
    assert_eq!(codes(step), ["key-place-shared", "key-missing"]);
    let commands = step.commands.as_deref().expect("commands");
    let lines: Vec<&str> = commands.lines().collect();
    assert_eq!(lines.len(), 3, "{commands}");
    assert!(lines[0].starts_with("New-Item -ItemType Directory -Force -Path 'C:\\ProgramData\\ssh'"));
    assert!(lines[1].starts_with("Add-Content -Path 'C:\\ProgramData\\ssh\\administrators_authorized_keys' -Value '") && lines[1].ends_with("-Encoding ascii"));
    assert!(lines[2].starts_with("icacls.exe 'C:\\ProgramData\\ssh\\administrators_authorized_keys' /inheritance:r /grant '*S-1-5-32-544:F' /grant '*S-1-5-18:F'"));
    facts.keys = Keys::Readable { keys: 0 };
    assert_eq!(codes(&steps(&facts)[2]), ["key-place-shared", "key-empty", "access-closed"]);
    facts.keys = Keys::Closed { len: Some(0) };
    assert_eq!(codes(&steps(&facts)[2])[1], "key-empty");
}

#[test]
fn a_key_file_that_is_there_is_good_whether_it_was_read_or_only_seen_and_its_keys_are_counted_when_read() {
    let mut facts = right();
    facts.keys = Keys::Readable { keys: 3 };
    assert!(steps(&facts)[2].lines.iter().any(|line| line.say == Say::KeyHolds(3)));
    facts.keys = Keys::Closed { len: Some(400) };
    let step = &steps(&facts)[2];
    assert_eq!(step.state, State::Ready);
    assert!(step.lines.iter().any(|line| line.say == Say::KeyThere));
}

#[test]
fn the_shared_file_is_known_to_be_closed_when_the_pc_that_is_not_elevated_could_not_open_it_and_open_when_it_could() {
    let mut facts = right();
    facts.elevated = false;
    facts.acl = Acl::Unknown;
    facts.keys = Keys::Closed { len: Some(100) };
    let step = &steps(&facts)[2];
    assert_eq!(step.state, State::Ready);
    assert!(step.lines.iter().any(|line| line.say == Say::AccessClosed { inferred: true }));
    facts.keys = Keys::Readable { keys: 1 };
    let step = &steps(&facts)[2];
    assert_eq!(step.state, State::Todo, "a program that is not an administrator's reads the file, so the file is open to more than administrators");
    assert!(step.lines.iter().any(|line| matches!(line.say, Say::AccessOpen(_))));
    assert!(step.commands.as_deref().is_some_and(|commands| commands.starts_with("icacls.exe ")), "only the access list is mended, the key is there");
    assert!(!step.commands.as_deref().unwrap_or_default().contains("Add-Content"));
}

#[test]
fn an_elevated_window_trusts_the_list_it_read_and_one_that_is_not_does_not_guess_for_a_file_of_the_person() {
    let mut facts = right();
    facts.acl = Acl::Open(vec![Who::Users, Who::Other]);
    let step = &steps(&facts)[2];
    assert_eq!(step.state, State::Todo);
    assert!(step.lines.iter().any(|line| line.say == Say::AccessOpen(vec![Who::Users, Who::Other])));

    facts.acl = Acl::Unknown;
    facts.account = Account::Standard;
    facts.key_shared = false;
    facts.key_path = r"C:\Users\bob\.ssh\authorized_keys".into();
    facts.keys = Keys::Readable { keys: 1 };
    facts.elevated = false;
    let step = &steps(&facts)[2];
    assert_eq!(step.state, State::Unsure, "a person's own file is open to the person whatever its list says, so opening it tells nothing");
    assert!(step.lines.iter().any(|line| line.say == Say::AccessUnknown));
}

#[test]
fn a_file_of_the_person_is_given_the_persons_number_besides_the_administrators_and_system_in_its_list() {
    let mut facts = right();
    facts.account = Account::Standard;
    facts.key_shared = false;
    facts.key_path = r"C:\Users\bob\.ssh\authorized_keys".into();
    facts.sid = Some("S-1-5-21-9-8-7-1002".into());
    facts.keys = Keys::Missing;
    let commands = steps(&facts)[2].commands.clone().expect("commands");
    assert!(!commands.contains("icacls"), "a file in the person's folder has the right list from the folder, and is not given one: {commands}");
    assert!(commands.contains("-Path 'C:\\Users\\bob\\.ssh'"));
    facts.acl = Acl::Open(vec![Who::Everyone]);
    facts.keys = Keys::Readable { keys: 1 };
    let commands = steps(&facts)[2].commands.clone().expect("commands");
    assert!(commands.contains("/grant '*S-1-5-21-9-8-7-1002:F'"), "{commands}");
    facts.sid = None;
    let commands = steps(&facts)[2].commands.clone().expect("commands");
    assert!(commands.contains("/grant ($env:USERNAME + ':F')"), "{commands}");
}

#[test]
fn the_text_of_a_look_is_read_into_facts_and_a_value_that_is_not_one_is_passed_over() {
    let facts = right();
    assert_eq!(facts.pc, "DESK-4F2K");
    assert_eq!(facts.account, Account::Administrator);
    assert_eq!(facts.sshd, Sshd::Running(Start::Automatic));
    assert_eq!(facts.port, Port::Ssh("SSH-2.0-OpenSSH_for_Windows_9.5".into()));
    assert_eq!(facts.rule, Rule::Present { enabled: true, profiles: 3 });
    assert_eq!(facts.networks, Some(vec![network(12, Kind::Private, true, "Home")]));
    assert_eq!(facts.keys, Keys::Readable { keys: 1 });
    assert_eq!(facts.acl, Acl::Closed);
    assert_eq!(facts.addresses, [Address { ip: "192.168.1.20".into(), index: 12 }]);

    let odd = Facts::parse("\u{feff}sshd=banana\nsshd_start=99\nport=what\nrule=maybe\nnet=x|y|z\nnet=1|9|1|Odd\nacl=S-1-1-0,S-1-5-32-545,S-1-5-11,S-1-5-21-1\nsid=nobody\nkey=?\nno equals sign\n=\n");
    assert_eq!((odd.sshd, odd.port, odd.rule, odd.networks, odd.keys, odd.sid), (Sshd::Unknown, Port::Unknown, Rule::Unknown, None, Keys::Unknown, None));
    assert_eq!(odd.acl, Acl::Open(vec![Who::Everyone, Who::Users, Who::AuthenticatedUsers, Who::Other]));
}

#[test]
fn a_look_that_was_stopped_gives_the_facts_that_came_before_the_cut_and_a_service_state_is_read_by_its_number() {
    let facts = Facts::parse("sshd=4\nsshd_start=2\nport=silent\nrule=pre");
    assert_eq!((facts.sshd, facts.port, facts.rule, facts.networks), (Sshd::Running(Start::Automatic), Port::Silent, Rule::Unknown, None));
    for (number, expected) in [(1, Sshd::Stopped), (2, Sshd::Running(Start::Unknown)), (3, Sshd::Stopped), (4, Sshd::Running(Start::Unknown)), (5, Sshd::Running(Start::Unknown)), (6, Sshd::Stopped), (7, Sshd::Stopped)] {
        assert_eq!(Facts::parse(&format!("sshd={number}")).sshd, expected, "status {number}");
    }
    assert_eq!(Facts::parse("sshd=absent").sshd, Sshd::Absent);
    for (number, expected) in [(0, Start::Automatic), (2, Start::Automatic), (3, Start::Manual), (4, Start::Disabled), (5, Start::Unknown)] {
        assert_eq!(Facts::parse(&format!("sshd=4\nsshd_start={number}")).sshd, Sshd::Running(expected), "start {number}");
    }
}

#[test]
fn the_name_of_a_network_comes_as_base64_of_its_utf8_so_that_no_letter_of_a_language_is_lost() {
    // "Домашняя сеть" in UTF-8, as the script writes it.
    let facts = Facts::parse("net=5|1|1|b64:0JTQvtC80LDRiNC90Y/RjyDRgdC10YLRjA==\nnet=6|0|0|Plain name\nnets=done");
    let networks = facts.networks.expect("listed");
    assert_eq!(networks[0], network(5, Kind::Private, true, "Домашняя сеть"));
    assert_eq!(networks[1], network(6, Kind::Public, false, "Plain name"));
    assert!(Facts::parse("net=5|1|1|b64:!!!!\nnets=done").networks.is_some_and(|networks| networks.is_empty()), "a name that is not base64 is a network that is passed over");
}

#[test]
fn a_look_that_listed_no_network_says_so_and_one_that_never_listed_says_nothing() {
    assert_eq!(Facts::parse("nets=done").networks, Some(Vec::new()));
    assert_eq!(Facts::parse("net=5|1|1|Home").networks, None, "without the line that says the list ended it may be cut, and is not taken for the list");
}

#[test]
fn the_codes_of_the_lines_are_one_for_each_say_and_do_not_change_with_what_they_carry() {
    let mut facts = right();
    facts.networks = Some(vec![network(1, Kind::Public, true, "A")]);
    let one = codes(&steps(&facts)[1]);
    facts.networks = Some(vec![network(2, Kind::Public, true, "B")]);
    assert_eq!(codes(&steps(&facts)[1]), one);
    let all = [
        Say::CursioUnknown, Say::SshdAbsent, Say::SshdStopped, Say::SshdRuns, Say::SshdUnknown, Say::PortNotSsh, Say::PortSilent, Say::PortUnknown, Say::NoNetwork, Say::NetworkUnknown,
        Say::RuleOpen, Say::RuleUnknown, Say::RuleAbsent, Say::RuleOff, Say::KeyMissing, Say::KeyEmpty, Say::KeyThere, Say::KeyUnknown, Say::AccessUnknown,
    ];
    let mut seen: Vec<String> = all.iter().map(Say::code).collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), all.len());
}

#[test]
fn a_string_of_powershell_has_nothing_in_it_that_powershell_reads() {
    assert_eq!(texts::ps_literal(r"C:\a b\c"), r"'C:\a b\c'");
    assert_eq!(texts::ps_literal("it's"), "'it''s'");
    assert_eq!(texts::ps_literal("a\u{2019}b"), "'a\u{2019}\u{2019}b'", "PowerShell takes a curly quote for a single one");
    assert_eq!(texts::ps_literal("$env:X `n; (1)"), "'$env:X `n; (1)'", "between single quotes nothing is expanded");
    assert_eq!(texts::ps_literal(""), "''");
}

#[test]
fn a_path_is_written_into_the_settings_file_as_toml_would_read_it_back() {
    for path in [r"C:\Users\a b\cursio.cmd", r"C:\Users\o'neil\cursio.cmd", "C:\\Users\\tab\there\\cursio.cmd", r#"C:\Users\say "hi"\cursio.cmd"#, r"\\server\share\cursio.exe"] {
        let line = texts::command_line(path);
        let table = toml::from_str::<toml::Table>(&line).unwrap_or_else(|error| panic!("{line}: {error}"));
        assert_eq!(table["command"].as_str(), Some(path), "{line}");
    }
    assert_eq!(texts::command_line(r"C:\x\cursio.cmd"), r"command = 'C:\x\cursio.cmd'");
}

#[test]
fn what_goes_in_the_box_of_a_computer_is_the_account_and_the_pc_or_its_address() {
    assert_eq!(texts::host("alice", "DESK-4F2K"), "alice@DESK-4F2K");
    assert_eq!(texts::host("alice", "192.168.1.20"), "alice@192.168.1.20");
}

#[test]
fn the_commands_of_a_step_are_only_those_that_the_look_found_to_be_needed() {
    let all = SshNeeds { install: true, start: true, automatic: true, make_rule: true, enable_rule: true, widen_rule: true, private: vec![4] };
    let commands = texts::ssh_commands(&all);
    assert_eq!(commands.lines().count(), 7);
    assert_eq!(texts::ssh_commands(&SshNeeds { enable_rule: true, ..SshNeeds::default() }), "Enable-NetFirewallRule -Name OpenSSH-Server-In-TCP");
    assert_eq!(texts::ssh_commands(&SshNeeds::default()), "");
}

#[test]
fn no_command_that_is_offered_raises_its_own_rights_downloads_or_hides_what_it_runs() {
    let facts = Facts {
        key_path: r"C:\ProgramData\ssh\administrators_authorized_keys".into(),
        key_shared: true,
        keys: Keys::Missing,
        sshd: Sshd::Absent,
        rule: Rule::Absent,
        networks: Some(vec![network(7, Kind::Public, true, "Cafe")]),
        ..Facts::default()
    };
    for step in steps(&facts) {
        for command in step.commands.iter().flat_map(|commands| commands.lines()) {
            assert!(!command.contains("Start-Process") && !command.contains("RunAs") && !command.contains("-Verb"), "{command}");
            assert!(!command.contains("Invoke-Expression") && !command.contains("iex ") && !command.contains("DownloadString"), "{command}");
            assert!(!command.contains("-EncodedCommand"), "{command}");
        }
    }
    assert!(steps(&facts)[2].commands.as_deref().is_some_and(|commands| commands.contains(texts::KEY_PLACEHOLDER)));
}

#[test]
fn the_names_of_the_steps_and_of_how_they_stand_are_the_ones_that_a_script_reads() {
    assert_eq!(Which::ALL.map(Which::name), ["cursio", "openssh", "key", "mac"]);
    assert_eq!([State::Looking, State::Ready, State::Todo, State::Unsure, State::Waits].map(State::name), ["looking", "ready", "todo", "unsure", "waits"]);
}

#[test]
fn states_follow_the_marks_of_the_lines_and_a_quiet_line_neither_makes_a_step_ready_nor_stops_it() {
    let line = |mark| Line { mark, say: Say::SshdRuns };
    assert_eq!(state_of(&[]), State::Unsure);
    assert_eq!(state_of(&[line(Mark::Quiet)]), State::Unsure);
    assert_eq!(state_of(&[line(Mark::Quiet), line(Mark::Good)]), State::Ready);
    assert_eq!(state_of(&[line(Mark::Good), line(Mark::Unsure)]), State::Unsure);
    assert_eq!(state_of(&[line(Mark::Good), line(Mark::Unsure), line(Mark::Care)]), State::Todo);
}

#[test]
fn a_step_of_the_pc_is_never_ready_when_one_of_its_lines_is_not_right() {
    let mut facts = right();
    assert_eq!(states(&facts), [State::Ready; 4]);
    facts.port = Port::Silent;
    assert_eq!(states(&facts), [State::Ready, State::Todo, State::Ready, State::Waits]);
    facts.port = Port::Ssh("SSH-2.0-x".into());
    facts.keys = Keys::Missing;
    assert_eq!(states(&facts), [State::Ready, State::Ready, State::Todo, State::Waits]);
}

#[test]
fn the_address_to_offer_is_one_of_a_network_that_is_up_and_lets_ssh_in_and_never_one_of_a_virtual_adapter() {
    let mut facts = right();
    facts.addresses = vec![Address { ip: "172.20.0.1".into(), index: 40 }, Address { ip: "192.168.1.20".into(), index: 12 }];
    assert_eq!(facts.address(), Some("192.168.1.20"), "the adapter of a virtual machine is on no network that was listed, so its address is passed over");
    facts.networks = Some(vec![network(12, Kind::Public, true, "Cafe"), network(13, Kind::Private, true, "Home")]);
    facts.addresses = vec![Address { ip: "10.0.0.5".into(), index: 12 }, Address { ip: "192.168.1.20".into(), index: 13 }];
    assert_eq!(facts.address(), Some("192.168.1.20"), "of two networks the one that ssh comes in on is the one that is offered");
    facts.networks = Some(vec![network(12, Kind::Public, true, "Cafe")]);
    assert_eq!(facts.address(), Some("10.0.0.5"), "where none lets ssh in, an address of a network that is up is still better than none");
    facts.networks = Some(vec![network(12, Kind::Public, false, "Cafe")]);
    assert_eq!(facts.address(), None, "a network that is down has no address worth typing");
    facts.networks = None;
    assert_eq!(facts.address(), None);
}

#[test]
fn a_domain_network_lets_ssh_in_as_a_private_one_does_and_says_so_in_its_own_line() {
    let mut facts = right();
    facts.networks = Some(vec![network(3, Kind::Domain, true, "corp.example")]);
    facts.rule = Rule::Present { enabled: true, profiles: 1 };
    let step = &steps(&facts)[1];
    assert_eq!(codes(step)[2], "network-domain", "after the line of the service and the line of the port");
    assert_eq!(step.state, State::Ready);
    assert!(step.commands.is_none());
}

#[test]
fn a_public_network_that_the_rule_is_open_on_lets_ssh_in_and_is_not_asked_to_be_made_private() {
    let mut facts = right();
    facts.networks = Some(vec![network(7, Kind::Public, true, "Cafe")]);
    for profiles in [0, 4, 5, 7] {
        facts.rule = Rule::Present { enabled: true, profiles };
        let step = &steps(&facts)[1];
        assert_eq!(step.state, State::Ready, "a rule with profiles {profiles} holds for a Public network");
        assert_eq!(codes(step)[2], "network-public-open");
        assert!(step.commands.is_none());
    }
    facts.rule = Rule::Present { enabled: false, profiles: 0 };
    let step = &steps(&facts)[1];
    assert_eq!(codes(step)[2], "network-public", "a rule that is off lets nothing in, so the Public network is still to be made Private");
    assert!(step.commands.as_deref().is_some_and(|commands| commands.contains("-NetworkCategory Private") && commands.contains("Enable-NetFirewallRule")));
    facts.rule = Rule::Present { enabled: true, profiles: 3 };
    assert_eq!(codes(&steps(&facts)[1])[2], "network-public", "a rule for Private and Domain keeps ssh out of a Public network");
}
