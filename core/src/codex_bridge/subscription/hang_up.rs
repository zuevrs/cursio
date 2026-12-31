//! Shared by the native voice bridge and local recognition on both platforms.
//! Keep question marks and quotation marks significant.
fn normalized(words: &str) -> String {
    words.trim_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '!' | '…' | ',' | ':' | ';' | '—' | '–'))
        .split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

pub(super) fn enough(words: &str) -> bool { normalized(words) == "хватит" }

pub fn spoken_hang_up(words: &str) -> bool {
    // Let the local screen ears resolve this short stop against their own lease.
    let sharing = enough(words) && crate::screen::attended_ui::with(|ui| ui.live().is_some());
    ends(words, sharing)
}

pub(super) fn ends(words: &str, sharing: bool) -> bool {
    let line = normalized(words);
    if line == "хватит" { return !sharing }
    matches!(line.as_str(), "hang up" | "end call" | "end the call" | "end this call" | "end voice chat"
        | "stop call" | "stop the call" | "disconnect call" | "disconnect" | "sign off"
        | "finish" | "finish call" | "finish the call" | "close call" | "close the call"
        | "завершай" | "заканчивай" | "отключайся" | "отключись" | "выключай" | "выключись"
        | "сбрось" | "сбрось звонок" | "отбой" | "завершай звонок" | "заканчивай звонок"
        | "конец связи" | "заверши звонок" | "закончи звонок" | "отключи звонок" | "заверши вызов"
        | "заверши разговор" | "закончи разговор" | "положи трубку" | "выключи голос" | "стоп звонок" | "прерви звонок")
}

#[test]
fn short_commands_work_in_either_language_without_matching_discussion() {
    for command in ["завершай", "заканчивай", "отключайся", "отключись", "выключай", "выключись", "сбрось",
        "сбрось звонок", "отбой", "finish", "finish call", "close call"] {
        assert!(spoken_hang_up(&format!(" … {}! ", command.to_uppercase())));
        assert!(!spoken_hang_up(&format!("{command}?")));
        assert!(!spoken_hang_up(&format!("“{command}”")));
    }
    for discussion in ["Не заверши звонок", "Заверши звонок завтра", "Hang up?", "Say “hang up”", "Стоп",
        "завершай сборку", "хватит повторять", "finish writing the test", "how do I close call"] {
        assert!(!spoken_hang_up(discussion));
    }
}

#[test]
fn enough_stops_the_share_but_explicit_goodbyes_always_end_the_call() {
    assert!(!ends("Хватит!", true));
    assert!(ends("Хватит!", false));
    assert!(!ends("«хватит»", false));
    for command in ["отбой", "заверши звонок", "hang up", "end call", "finish"] {
        assert!(ends(command, true));
    }
}
