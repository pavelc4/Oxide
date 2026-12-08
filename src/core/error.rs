use thiserror::Error;

#[derive(Error, Debug)]
pub enum OxideError {
    #[error("{0}: {1} ({2})")]
    Detailed(&'static str, String, String),

    #[error("config: failed to load config ({0})")]
    Config(String),

    #[error("config: failed to save config ({0})")]
    ConfigSave(String),

    #[error("platform: {0}")]
    Platform(String),

    #[error("adb: {0}")]
    Adb(String),

    #[error("fastboot: {0}")]
    Fastboot(String),

    #[error("binary: {0}")]
    Binary(String),

    #[error("network: {0}")]
    Network(String),

    #[error("io: {0}")]
    Io(#[from] std::io::Error),

    #[error("serialize: {0}")]
    Serialize(#[from] serde_json::Error),
}

pub type OxideResult<T> = Result<T, OxideError>;

impl OxideError {
    pub fn new(operation: &'static str, msg: impl Into<String>) -> Self {
        Self::Detailed(operation, String::new(), msg.into())
    }

    pub fn with_detail(
        operation: &'static str,
        detail: impl Into<String>,
        msg: impl Into<String>,
    ) -> Self {
        Self::Detailed(operation, detail.into(), msg.into())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/core/error.rs"]
mod tests;
