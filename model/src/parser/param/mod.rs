mod helpers;
mod parsers;

#[cfg(test)]
mod tests;

use crate::{ParamItem, Value};

// Re-export public helpers that might be useful
pub use helpers::{extract_string_enum_value, parse_enum_lines, strip_wiki_markup, try_optional};

// Re-export parsers for internal use
use parsers::{
    try_array_with, try_multiple_type_enum, try_number_enum, try_oneof_types, try_simple_line,
    try_simple_line_with_extra_description, try_string_enum, try_typed_bullets, typed_array_option,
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

/// One way of reading a `p` line.
type LineParser = fn(&str) -> Result<Option<ParamItem>, String>;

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
        let parsers: [LineParser; 8] = [
            try_simple_line,
            try_array_with,
            try_number_enum,
            try_string_enum,
            try_typed_bullets,
            try_multiple_type_enum,
            try_oneof_types,
            try_simple_line_with_extra_description,
        ];
        for parser in parsers {
            if let Some(parsed) = parser(source)? {
                // "[[Array]] - in format [a, b]:" with "* a: [[Type]]" lines
                // below it: the elements take their types from those lines
                if source.contains("\n* ")
                    && has_untyped_shape(&parsed.typ)
                    && let Some(typed) = typed_array_option(source)
                    && !typed.has_unknown_type()
                {
                    return Ok((typed, Vec::new()));
                }
                return Ok((array_from_bullet(parsed, source), Vec::new()));
            }
        }
        Err(format!(
            "Failed to parse parameter for command '{command}': '{source}'"
        ))
    }
}

/// An array shape whose elements have no types yet: `[a, b]` from prose.
fn has_untyped_shape(value: &Value) -> bool {
    match value {
        Value::ArraySized(elements) => {
            !elements.is_empty() && elements.iter().all(|e| e.typ == Value::Anything)
        }
        Value::OneOf(options) => options.iter().any(|o| has_untyped_shape(&o.typ)),
        _ => false,
    }
}

/// `[[Group]] or [[Array]] - ...` with a `* [[Array]] of [[Object]]s - ...`
/// line below it: the bullet says what the array option holds.
fn array_from_bullet(mut item: ParamItem, source: &str) -> ParamItem {
    let anything = Value::ArrayUnsized {
        value: Box::new(Value::Anything),
    };
    // each bullet with its `**` lines
    let mut bullets: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in source.lines().skip(1) {
        let line = line.trim();
        if let Some(nested) = line.strip_prefix("**") {
            if let Some((_, lines)) = bullets.last_mut() {
                lines.push(nested);
            }
        } else if let Some(bullet) = line.strip_prefix('*') {
            bullets.push((bullet.trim(), Vec::new()));
        }
    }
    let precise: Vec<Value> = bullets
        .iter()
        .filter_map(|(bullet, nested)| {
            let (value, _, _) = crate::parser::types::parse_prefix_with_since(bullet)
                .ok()
                .flatten()?;
            // "* [[Array]] with [a, b]" + "** a: [[Type]]"
            if has_untyped_shape(&value) && !nested.is_empty() {
                let lines = nested
                    .iter()
                    .map(|n| format!("*{n}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                if let Some(typed) = typed_array_option(&format!("x: {bullet}\n{lines}"))
                    && !typed.has_unknown_type()
                {
                    return Some(typed.typ);
                }
            }
            Some(value)
        })
        .filter(|value| {
            matches!(value, Value::ArrayUnsized { .. } | Value::ArraySized(_))
                && *value != anything
                && !value.is_unknown()
        })
        .collect();
    let [bullet] = precise.as_slice() else {
        return item;
    };
    // only the options of the item itself: under a plain `[[Array]]` the
    // bullets say what its elements can be
    if let Value::OneOf(options) = &mut item.typ {
        // a plain array, or the same shape without its element types
        let names = |value: &Value| match value {
            Value::ArraySized(elements) => {
                Some(elements.iter().map(|e| e.name.clone()).collect::<Vec<_>>())
            }
            _ => None,
        };
        let mut vague = options.iter_mut().filter(|o| {
            o.typ == anything || (has_untyped_shape(&o.typ) && names(&o.typ) == names(bullet))
        });
        if let (Some(option), None) = (vague.next(), vague.next()) {
            option.typ = bullet.clone();
        }
    }
    item
}
