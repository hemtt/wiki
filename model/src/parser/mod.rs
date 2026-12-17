use crate::Since;

pub mod call;
pub mod command;
pub mod config;
pub mod event_handler;
pub mod fixups;
pub mod function_header;
pub mod param;
pub mod postprocess;
pub mod sqf;
pub mod syntax;
pub mod types;
pub mod value;

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    Syntax(String),
    UnknownType(String),
    /// A `p` line whose name is not in the syntax line. The rest of the page
    /// is fine, but the parameter is missing from the output.
    UnusedParam(String),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(s) => write!(f, "Syntax Error: {s}"),
            Self::UnknownType(s) => write!(f, "Unknown Type: `{s}`"),
            Self::UnusedParam(s) => write!(f, "Param `{s}` is not in the syntax line"),
        }
    }
}

/// Determines the type of block based on its key.
///
/// - "p10" => ("p", 10, "")
/// - "p10since" => ("p", 10, "since")
fn block_type(key: &str) -> (&str, i16, &str) {
    let chars = key.chars().take_while(|c| c.is_alphabetic()).count();
    let (type_part, rest) = key.split_at(chars);
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let (number_part, suffix) = rest.split_at(digits);
    let number = if number_part.is_empty() {
        -1
    } else {
        number_part.parse().unwrap_or(-1)
    };
    (type_part, number, suffix)
}

/// Removes bold markup from a string.
fn debold(source: &str) -> String {
    source.replace("'''", "")
}

/// `{{GVI|arma3|2.18}} rest`: the version and the text after it.
///
/// # Errors
/// If the text has no `{{...}}` or it is not a known version.
pub fn extract_since(source: &str) -> Result<(Option<Since>, &str), String> {
    let start = source.find("{{").ok_or("Missing '{{' in since string")?;
    let end = source.find("}}").ok_or("Missing '}}' in since string")?;
    let since_str = &source[start + 2..end].trim();
    if since_str.starts_with("GVI|arma3|") {
        let parts: Vec<&str> = since_str.split('|').collect();
        if parts.len() >= 3 {
            let version = parts[2];
            return Ok((Some(Since::arma3(version)), source[end + 2..].trim()));
        }
    }
    if since_str.starts_with("GVI|") {
        return Err(format!("Unsupported GVI since format: '{since_str}'"));
    }
    Ok((None, source.trim()))
}
