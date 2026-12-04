use crate::Value;

impl Value {
    pub fn parse_or_unknown(source: &str, depth: u8) -> Result<Self, String> {
        Self::parse(source, depth).or_else(|e| Ok(Self::Unknown(e)))
    }

    /// Parse a string that is exactly one type expression.
    ///
    /// # Errors
    /// See [`super::types::parse_exact`].
    pub fn parse(source: &str, _depth: u8) -> Result<Self, String> {
        super::types::parse_exact(source)
    }
}
