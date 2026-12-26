//! Page identity for explicit controls. Composer text has no local command grammar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub assistant: String,
    pub project: String,
    pub binding: Option<String>,
    pub name: String,
}
