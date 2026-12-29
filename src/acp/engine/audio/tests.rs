use super::*;
use crate::acp::tests::{Talk, chatty};

#[test]
fn only_a_complete_upload_for_the_live_session_reaches_one_prompt() {
    let mut talk = Talk::new(chatty());
    talk.up();
    let Some(chat::Event::Declared { said }) = &mut talk.engine.chat.declared else { panic!() };
    said.audio = true;
    let owner = chat::AudioOwner { upload: (15, 2), session: "s1".into(), run: said.run, account: said.account.clone(), agent: said.agent.clone() };
    // Three seconds of mono PCM, long enough to cross the upload chunk boundary.
    let mut wav = b"RIFF".to_vec();
    wav.extend_from_slice(&96_036u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\x3e\0\0\0\x7d\0\0\x02\0\x10\0data");
    wav.extend_from_slice(&96_000u32.to_le_bytes());
    wav.resize(96_044, 1);
    let data = crate::mcp::base64(&wav);
    let send = |owner: chat::AudioOwner| chat::Input::SayAudio { owner, length: data.len(), text: "hear this".into(), files: vec![] };
    for pass in 0..3 {
        for (index, bytes) in data.as_bytes().chunks(chat::AUDIO_PART).enumerate() {
            if pass == 0 && index == 0 { continue }
            let part = chat::Input::AudioPart { owner: owner.clone(), offset: index * chat::AUDIO_PART, data: String::from_utf8(bytes.to_vec()).unwrap() };
            assert!(!chat::too_long_to_say(&part));
            talk.says(part);
        }
        assert!(!talk.sent.iter().any(|line| line["method"] == "session/prompt"));
        let mut to = owner.clone();
        if pass == 1 { to.run += 1 }
        talk.says(send(to));
    }
    let prompts: Vec<_> = talk.sent.iter().filter(|line| line["method"] == "session/prompt").collect();
    assert_eq!(prompts.len(), 1);
    let blocks = prompts[0]["params"]["prompt"].as_array().unwrap();
    assert!(blocks.iter().any(|block| block["text"] == "hear this"));
    assert!(blocks.iter().any(|block| block["type"] == "audio" && block["data"] == data));
}
