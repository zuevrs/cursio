//! Shared by the native voice bridge and local recognition on both platforms.
//! A question or a quotation is never an instruction to disconnect.
pub fn spoken_hang_up(words: &str) -> bool {
    let line = words.trim().trim_end_matches(['.', '!', '…', ',', ':', ';']).split_whitespace()
        .collect::<Vec<_>>().join(" ").to_lowercase();
    matches!(line.as_str(), "hang up" | "end call" | "end the call" | "end this call" | "end voice chat"
        | "stop call" | "stop the call" | "disconnect call" | "disconnect" | "sign off"
        | "конец связи" | "заверши звонок" | "закончи звонок" | "отключи звонок" | "заверши вызов"
        | "заверши разговор" | "закончи разговор" | "положи трубку" | "выключи голос" | "стоп звонок" | "прерви звонок")
}
