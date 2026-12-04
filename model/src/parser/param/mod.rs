mod helpers;
mod parsers;

#[cfg(test)]
mod tests;

use crate::ParamItem;

// Re-export public helpers that might be useful
pub use helpers::{extract_string_enum_value, parse_enum_lines, strip_wiki_markup, try_optional};

// Re-export parsers for internal use
use parsers::{
    try_array_with, try_multiple_type_enum, try_number_enum, try_oneof_types, try_simple_line,
    try_simple_line_with_extra_description, try_string_enum, try_typed_bullets,
};

/// `[[String]] or [[Number]] - can be one of:` followed by the strings: the
/// [`Value::String`] alternative is the listed values.
fn with_string_values(mut item: ParamItem) -> Result<ParamItem, String> {
    let crate::Value::OneOf(alternatives) = &mut item.typ else {
        return Ok(item);
    };
    let Some(string) = alternatives
        .iter_mut()
        .find(|a| a.typ == crate::Value::String)
    else {
        return Ok(item);
    };
    let Some(desc) = &item.desc else {
        return Ok(item);
    };
    if let Some(values) = try_string_enum(&format!("{}: [[String]] - {desc}", item.name))? {
        string.typ = values.typ;
        item.desc = values.desc;
    }
    Ok(item)
}

/// Main dispatcher for parsing parameter definitions
impl ParamItem {
    /// A `p` line (or a return line, with the name `return`).
    ///
    /// # Errors
    /// If no parser understands the line.
    pub fn parse(
        command: &str,
        source: &str,
    ) -> Result<(Self, Vec<crate::parser::ParseError>), String> {
        let (item, errors) = Self::parse_any(command, source)?;
        Ok((with_string_values(item)?, errors))
    }

    fn parse_any(
        command: &str,
        source: &str,
    ) -> Result<(Self, Vec<crate::parser::ParseError>), String> {
        if let Some(parsed) = try_simple_line(source)? {
            return Ok((parsed, Vec::new()));
        }
        if let Some(parsed) = try_array_with(source)? {
            return Ok((parsed, Vec::new()));
        }
        if let Some(parsed) = try_number_enum(source)? {
            return Ok((parsed, Vec::new()));
        }
        if let Some(parsed) = try_string_enum(source)? {
            return Ok((parsed, Vec::new()));
        }
        if let Some(parsed) = try_typed_bullets(source)? {
            return Ok((parsed, Vec::new()));
        }
        if let Some(parsed) = try_multiple_type_enum(source)? {
            return Ok((parsed, Vec::new()));
        }
        if let Some(parsed) = try_oneof_types(source)? {
            return Ok((parsed, Vec::new()));
        }
        if let Some(parsed) = try_simple_line_with_extra_description(source)? {
            return Ok((parsed, Vec::new()));
        }
        Err(format!(
            "Failed to parse parameter for command '{command}': '{source}'"
        ))
    }
}
