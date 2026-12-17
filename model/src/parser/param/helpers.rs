use crate::Since;

/// Strip wiki markup from text
/// Replaces [[link|text]] with text and [[text]] with text
#[must_use]
pub fn strip_wiki_markup(text: &str) -> String {
    let mut result = text.to_string();

    // Replace [[link|text]] with text and [[text]] with text
    while let Some(start) = result.find("[[") {
        if let Some(end) = result[start + 2..].find("]]") {
            let end = start + 2 + end;
            let inside = &result[start + 2..end];

            if let Some(pipe_pos) = inside.find('|') {
                // [[link|text]] -> text
                let replacement = inside[pipe_pos + 1..].to_string();
                result = format!("{}{}{}", &result[..start], replacement, &result[end + 2..]);
            } else {
                // [[text]] -> text
                result = format!("{}{}{}", &result[..start], inside, &result[end + 2..]);
            }
        } else {
            break;
        }
    }

    result
}

/// Generic enum parser helper for extracting enum values from bullet-pointed lines
/// Handles optional version info and applies a custom value extractor function
pub fn parse_enum_lines<F>(
    lines: std::str::Lines<'_>,
    value_extractor: F,
) -> Vec<(String, Option<Since>)>
where
    F: Fn(&str) -> Option<String>,
{
    let mut enum_values: Vec<(String, Option<Since>)> = Vec::new();

    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('*') && !line.starts_with("**") {
            let line_content = line.trim_start_matches('*').trim();

            // Extract version info if present (e.g., {{GVI|arma3|2.20|...}})
            let (since, content_for_value) = if line_content.starts_with("{{GVI|") {
                match super::super::extract_since(line_content) {
                    Ok((since, rest)) => (since, rest.trim()),
                    Err(_) => (None, line_content),
                }
            } else {
                (None, line_content)
            };

            // Try to extract the value using the provided extractor function
            if let Some(value) = value_extractor(content_for_value) {
                enum_values.push((value, since));
            }
        }
    }

    enum_values
}

/// Extract a quoted string value from {{hl|"VALUE"}} format or plain "VALUE" format
/// Also extracts optional description after " - "
#[must_use]
pub fn extract_string_enum_value(text: &str) -> Option<String> {
    // Try {{hl|\"VALUE\"}} format first
    if let Some(start) = text.find("{{hl|\"") {
        let after_prefix = &text[start + 6..];
        if let Some(end) = after_prefix.find('"') {
            return Some(after_prefix[..end].to_string());
        }
    }

    // Try plain \"VALUE\" format (just quoted string at start of line)
    let trimmed = text.trim_start();
    if trimmed.starts_with('\"')
        && let Some(end) = trimmed[1..].find('\"')
    {
        return Some(trimmed[1..=end].to_string());
    }

    None
}

/// Extract string enum value with optional description
/// Returns (value, description)
pub fn extract_string_enum_value_with_desc(text: &str) -> Option<(String, Option<String>)> {
    let mut value = None;
    let mut remainder = text.trim_start();

    // Try {{hl|\"VALUE\"}} format first
    if let Some(start) = remainder.find("{{hl|\"") {
        let after_prefix = &remainder[start + 6..];
        if let Some(end) = after_prefix.find('"') {
            value = Some(after_prefix[..end].to_string());
            let after_value = &after_prefix[end + 1..];
            remainder = after_value.strip_prefix("}}").unwrap_or(after_value);
        }
    }

    // If not found, try plain \"VALUE\" format
    if value.is_none()
        && remainder.starts_with('\"')
        && let Some(end) = remainder[1..].find('\"')
    {
        value = Some(remainder[1..=end].to_string());
        remainder = &remainder[end + 2..];
    }

    // The description: whatever follows, after a ` - ` or ` : ` if there is one
    let rest = remainder.trim();
    let rest = rest
        .strip_prefix('-')
        .or_else(|| rest.strip_prefix(':'))
        .unwrap_or(rest)
        .trim();
    let desc = (!rest.is_empty()).then(|| rest.to_string());

    value.map(|v| (v, desc))
}

/// The number a bullet (`* 0 - description`, `* 0 = description`) lists, and its description.
/// `None` if it isn't one, or is one the model can't hold (`12.5`).
pub fn extract_number_enum_value(text: &str) -> Option<(i32, Option<String>)> {
    let text = text.replace("&nbsp;", " ");
    let (value, desc) = text
        .split_once(" - ")
        .filter(|(value, _)| !value.contains(" = "))
        .or_else(|| text.split_once(" = "))
        .map_or((text.as_str(), None), |(value, desc)| (value, Some(desc)));
    let desc = desc.map(str::trim).filter(|d| !d.is_empty());
    Some((value.trim().parse().ok()?, desc.map(strip_wiki_markup)))
}

/// Split a description into its `(Optional, default x)` marker and the rest:
/// the default, whether it is optional, and the description.
pub fn split_optional(desc: &str) -> (Option<String>, bool, Option<String>) {
    let desc = desc.trim();
    let (default, optional, desc) = if let Some((default, desc)) = try_optional(desc) {
        (default, true, desc)
    } else if let Some((before, (default, after))) = desc
        .to_ascii_lowercase()
        .find(" - (optional")
        .and_then(|at| Some((&desc[..at], try_optional(&desc[at + " - ".len()..])?)))
    {
        // "of these - (Optional, default 0) where to run": more of the type
        // comes before the marker
        let desc = if after.is_empty() {
            before.to_string()
        } else {
            format!("{before} - {after}")
        };
        (default, true, desc)
    } else {
        (None, false, desc.to_string())
    };
    (default, optional, (!desc.is_empty()).then_some(desc))
}

#[must_use]
/// Try to determine if the parameter is optional from description
///
/// # Examples
/// The item's class name.                      -> None
/// (Optional, default 5) The number of items.  -> Some((Some(Number(5)), "The number of items."))
/// (Optional) The name of the item.            -> Some((None, "The name of the item."))
pub fn try_optional(source: &str) -> Option<(Option<String>, String)> {
    let trimmed = source.trim();
    if !trimmed
        .get(..9)
        .is_some_and(|p| p.eq_ignore_ascii_case("(optional"))
    {
        return None;
    }
    // The marker ends at the parenthesis matching the opening one.
    let mut depth = 0usize;
    let close = trimmed.char_indices().find_map(|(i, c)| {
        match c {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        None
    });
    let (inner, desc) = close.map_or((&trimmed[1..], ""), |i| (&trimmed[1..i], &trimmed[i + 1..]));
    let lower = inner.to_lowercase();
    let default = lower
        .find("default")
        .filter(|&p| !lower[..p].trim_end().ends_with("no"))
        .map(|p| {
            inner[p + "default".len()..]
                .trim_start_matches([':', ' '])
                .trim()
                .trim_start_matches("[[")
                .trim_end_matches("]]")
                .to_string()
        })
        .filter(|d| !d.is_empty());
    Some((
        default,
        desc.trim()
            .trim_start_matches(['-', ':', ','])
            .trim()
            .to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_wiki_markup() {
        assert_eq!(strip_wiki_markup("[[link|text]]"), "text");
        assert_eq!(strip_wiki_markup("[[text]]"), "text");
        assert_eq!(
            strip_wiki_markup("before [[link|inner]] after"),
            "before inner after"
        );
        assert_eq!(
            strip_wiki_markup("multiple [[a|one]] and [[b|two]]"),
            "multiple one and two"
        );
    }

    #[test]
    fn test_try_optional() {
        let line_with_default = "(Optional, default 10) The number of items.";
        let optional_value =
            try_optional(line_with_default).expect("Failed to parse optional with default");
        assert_eq!(
            optional_value,
            (Some("10".to_string()), "The number of items.".to_string())
        );

        // "Default" after the marker belongs to the description
        assert_eq!(
            try_optional("(Optional) max search radius. Default - unlimited range."),
            Some((
                None,
                "max search radius. Default - unlimited range.".to_string()
            ))
        );
        assert_eq!(
            try_optional("(Optional, default [[objNull]]) the object"),
            Some((Some("objNull".to_string()), "the object".to_string()))
        );
        assert_eq!(
            try_optional("(Optional, Default: 0) the value"),
            Some((Some("0".to_string()), "the value".to_string()))
        );
        assert_eq!(
            try_optional("(Optional, default 5"),
            Some((Some("5".to_string()), String::new()))
        );

        let line_without_default = "(Optional) The name of the item.";
        let optional_value =
            try_optional(line_without_default).expect("Failed to parse optional without default");
        assert_eq!(optional_value, (None, "The name of the item.".to_string()));

        let non_optional_line = "The item's class name.";
        let optional_value = try_optional(non_optional_line);
        assert_eq!(optional_value, None);
    }

    #[test]
    fn test_extract_string_enum_value() {
        assert_eq!(
            extract_string_enum_value(r#"{{hl|"ICON"}}"#),
            Some("ICON".to_string())
        );
        assert_eq!(
            extract_string_enum_value(r#"{{hl|"VALUE"}}"#),
            Some("VALUE".to_string())
        );
        assert_eq!(extract_string_enum_value("no match"), None);
    }
}
