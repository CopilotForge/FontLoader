use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum FontFormat {
    Ttf,
    Otf,
    Ttc,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FontFace {
    pub family: String,
    pub family_aliases: Vec<String>,
    pub style: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FontEntry {
    pub canonical_path: String,
    pub file_name: String,
    pub format: FontFormat,
    pub faces: Vec<FontFace>,
    pub loaded_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalizedMessage {
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_zh_cn: Option<String>,
}

impl LocalizedMessage {
    pub fn new(english: impl Into<String>, chinese: impl Into<String>) -> Self {
        Self {
            message: english.into(),
            message_zh_cn: Some(chinese.into()),
        }
    }
}

impl From<String> for LocalizedMessage {
    fn from(message: String) -> Self {
        Self {
            message,
            message_zh_cn: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OperationError {
    pub path: String,
    pub code: String,
    #[serde(flatten)]
    pub details: LocalizedMessage,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppSnapshot {
    pub fonts: Vec<FontEntry>,
    pub restore_candidates: Vec<String>,
    pub exit_errors: Vec<OperationError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_warning: Option<LocalizedMessage>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BatchResult {
    pub snapshot: AppSnapshot,
    pub changed: Vec<String>,
    pub skipped: Vec<String>,
    pub errors: Vec<OperationError>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchCompletion {
    pub id: u64,
    pub operation: String,
    pub result: BatchResult,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchProgress {
    pub id: u64,
    pub operation: String,
    pub completed: usize,
    pub total: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialState {
    pub snapshot: AppSnapshot,
    pub progress: Option<BatchProgress>,
    pub completion: Option<BatchCompletion>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExitResult {
    pub exiting: bool,
    pub errors: Vec<OperationError>,
}
