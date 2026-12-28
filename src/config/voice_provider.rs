//! Only reference names cross the configuration boundary.
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Cloud { OpenAI, OpenRouter, ElevenLabs, Grok }

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct KeyName(String);

impl TryFrom<String> for KeyName {
    type Error = &'static str;
    fn try_from(name: String) -> Result<Self, Self::Error> {
        if name.len() <= 96 && name.starts_with(|c: char| c.is_ascii_uppercase())
            && name.ends_with("_API_KEY") && name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
            Ok(Self(name))
        } else {
            Err("Expected an environment variable name ending in _API_KEY")
        }
    }
}

impl KeyName {
    pub fn name(&self) -> &str { &self.0 }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloudInput {
    pub provider: Cloud,
    pub key_env: KeyName,
    /// OpenRouter uses the selected catalog id.
    pub model: Option<String>,
}
