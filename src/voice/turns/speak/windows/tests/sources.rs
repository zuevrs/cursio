//! What the Windows voice may touch is read in its source, as the laws of a file are elsewhere: the voice that speaks, and nothing that listens, asks a model, goes out on a network, starts a program or writes a
//! file. A line of a comment may name what it does not do. The files are read the same way on every platform, including the one that only Windows builds.

/// The code of the files, without the lines that are comments.
fn code_of(source: &str) -> String {
    source.lines().filter(|line| !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

fn files() -> [(&'static str, &'static str); 5] {
    [
        ("speak/windows.rs", include_str!("../../windows.rs")),
        ("speak/windows/catalog.rs", include_str!("../catalog.rs")),
        ("speak/windows/engine.rs", include_str!("../engine.rs")),
        ("speak/windows/room.rs", include_str!("../room.rs")),
        ("speak/windows/sapi.rs", include_str!("../sapi.rs")),
    ]
}

#[test]
fn the_files_of_the_windows_voice_name_no_microphone_no_model_and_no_network() {
    let forbidden = [
        // Listening: no recognizer, no input, no dictation.
        "Microphone",
        "SenseMic",
        "MicEvent",
        "dictation",
        "SpInprocRecognizer",
        "SpSharedRecognizer",
        "ISpRecognizer",
        "ISpRecoContext",
        "ISpRecoGrammar",
        "eCapture",
        "SetInput",
        "SPCAT_RECOGNIZERS",
        // A model, a network, a program, a file, a window.
        "reqwest",
        "TcpStream",
        "UdpSocket",
        "WinHttp",
        "WinInet",
        "InternetOpen",
        "download",
        "Command::new",
        "std::process",
        "CreateProcess",
        "ShellExecute",
        "std::fs",
        "File::create",
        "OpenOptions",
        "DisplayUI",
        "MessageBox",
        // What the conversation and the Thread own: nothing is sent to an agent, no field is touched, and no spoken conversation is begun, joined or ended.
        ".send_line(",
        "Input::",
        "submit(",
        "say_by_voice",
        "call_begins",
        "call_ends",
        "floor::",
        "Turns::",
    ];
    for (name, source) in files() {
        let code = code_of(source);
        for word in forbidden {
            assert!(!code.contains(word), "{name} names `{word}`: the voice that reads aloud only speaks");
        }
    }
}

#[test]
fn every_text_that_sapi_is_given_goes_in_the_plain_text_way_or_is_the_silence() {
    let code = code_of(include_str!("../sapi.rs"));
    let calls: Vec<&str> = code.lines().filter(|line| line.contains(".Speak(")).collect();
    assert_eq!(calls.len(), 2, "one call says a text and one silences: {calls:?}");
    assert!(calls.iter().all(|line| line.contains("SAY") || line.contains("SILENCE")), "{calls:?}");
    for markup in ["SPF_IS_XML", "SPF_PARSE_SSML", "SPF_PARSE_SAPI", "SPF_PARSE_AUTODETECT", "SPF_DEFAULT", "SPF_NLP_SPEAK_PUNC", "SpeakStream", "SetOutput"] {
        assert!(!code.contains(markup), "sapi.rs names `{markup}`: a text is said as it is, to the default output");
    }
    assert!(code.contains("SPF_IS_NOT_XML"));
}

#[test]
fn the_question_of_where_the_pc_plays_to_reads_the_id_of_its_default_output_and_does_no_more() {
    let code = code_of(include_str!("../sapi.rs"));
    let asks: Vec<&str> = code.lines().filter(|line| line.contains("GetDefaultAudioEndpoint(")).collect();
    assert_eq!(asks.len(), 1, "the default output is asked for in one place: {asks:?}");
    assert!(asks[0].contains("eRender") && asks[0].contains("eConsole"), "the output that the PC plays to, and no other: {asks:?}");
    for more in [
        "EnumAudioEndpoints",
        "Activate(",
        "IAudioClient",
        "IAudioEndpointVolume",
        "IAudioMeterInformation",
        "OpenPropertyStore",
        "RegisterEndpointNotificationCallback",
        "IMMNotificationClient",
        "IPolicyConfig",
        "SetDefaultEndpoint",
    ] {
        assert!(!code.contains(more), "sapi.rs names `{more}`: of an output it reads which is the default, and opens, lists, changes and watches none");
    }
}