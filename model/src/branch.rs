use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub enum Branch {
    Stable,
    Dev,
    Diag,
    DiagProf,
}

impl Branch {
    #[must_use]
    pub const fn as_str(&self) -> &str {
        match self {
            Self::Stable => "stable",
            Self::Dev => "dev",
            Self::Diag => "diag",
            Self::DiagProf => "diag prof",
        }
    }

    /// # Errors
    /// If the branch name is unknown.
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "stable" => Ok(Self::Stable),
            "dev" => Ok(Self::Dev),
            "diag" | "diagnostic" => Ok(Self::Diag),
            "diag prof" | "diagnostic profiling" => Ok(Self::DiagProf),
            _ => Err(format!("Unknown branch: {s}")),
        }
    }
}
