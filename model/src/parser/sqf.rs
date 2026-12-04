//! Reading bits of SQF: the `params [...]` of a script or example.

/// The arguments named by the first `params [...]` in some code, without
/// the leading `_`, with their defaults:
/// `params ["_display", ["_config", configNull]]`.
#[must_use]
pub fn params(code: &str) -> Vec<(String, Option<String>)> {
    let code = strip_comments(code);
    let Some(at) = code.find("params [") else {
        return Vec::new();
    };
    let inner = &code[at + "params [".len()..];
    let Some(end) = closing_bracket(inner) else {
        return Vec::new();
    };
    split_top_level(&inner[..end])
        .into_iter()
        .filter_map(|item| {
            let item = item.trim();
            if let Some(nested) = item.strip_prefix('[') {
                let nested = nested.strip_suffix(']').unwrap_or(nested);
                let parts = split_top_level(nested);
                let name = unquote(parts.first()?)?;
                let default = parts.get(1).map(|d| d.trim().to_string());
                Some((name, default))
            } else {
                Some((unquote(item)?, None))
            }
        })
        .collect()
}

pub(crate) fn unquote(item: &str) -> Option<String> {
    let item = item.trim();
    let inner = item
        .strip_prefix('"')
        .and_then(|i| i.strip_suffix('"'))
        .or_else(|| item.strip_prefix('\'').and_then(|i| i.strip_suffix('\'')))?;
    Some(inner.trim_start_matches('_').to_string())
}

/// Index of the `]` closing an array whose `[` has already been read.
pub(crate) fn closing_bracket(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote = None;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '[') => depth += 1,
            (None, ']') if depth == 0 => return Some(i),
            (None, ']') => depth -= 1,
            _ => {}
        }
    }
    None
}

pub(crate) fn split_top_level(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut quote = None;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '[' | '(' | '{') => depth += 1,
            (None, ']' | ')' | '}') => depth = depth.saturating_sub(1),
            (None, ',') if depth == 0 => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if !text[start..].trim().is_empty() {
        parts.push(&text[start..]);
    }
    parts
}

/// SQF without its `//` and `/* */` comments (strings are kept as they are).
#[must_use]
pub fn strip_comments(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut chars = code.chars().peekable();
    let mut quote = None;
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => {
                quote = None;
                out.push(c);
            }
            (Some(_), c) => out.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                out.push(c);
            }
            (None, '/') if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            (None, '/') if chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = ' ';
                for c in chars.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
            }
            (None, c) => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn params_with_comments() {
        let code =
            "params [\n    [\"_object\", objNull],\n    [\"_size\", nil] // can't be a number\n];";
        let names: Vec<String> = super::params(code).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["object", "size"]);
    }
}
