//! Plain text from wikitext, for summaries in the index.

use serde_json::Value;

const SUMMARY_LENGTH: usize = 160;

/// The first sentence or so of a description, without markup.
#[must_use]
pub fn summary(wikitext: &str) -> String {
    let text = plain(wikitext);
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= SUMMARY_LENGTH {
        return text;
    }
    // cut at the end of a sentence if there is one early enough
    let cut: String = text.chars().take(SUMMARY_LENGTH).collect();
    if let Some(end) = cut.rfind(". ").filter(|&i| i > SUMMARY_LENGTH / 2) {
        return cut[..=end].to_string();
    }
    let cut = cut
        .rfind(' ')
        .map_or(cut.as_str(), |i| &cut[..i])
        .to_string();
    format!("{cut}…")
}

/// Wikitext without templates, tags, bold/italic quotes or link targets.
fn plain(source: &str) -> String {
    let mut out = String::new();
    let mut rest = source;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("{{") {
            // a template: keep the content of a few inline ones
            let end = matching(after, "{{", "}}").unwrap_or(after.len());
            let inner = &after[..end];
            let name = inner
                .split('|')
                .next()
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            if matches!(
                name.as_str(),
                "hl" | "ic" | "codeinline" | "arma3" | "arma2" | "ofp" | "tkoh"
            ) {
                let value = inner.split_once('|').map_or(name.as_str(), |(_, v)| v);
                let value = match name.as_str() {
                    "arma3" => "Arma 3",
                    "arma2" => "Arma 2",
                    "ofp" => "Operation Flashpoint",
                    "tkoh" => "Take On Helicopters",
                    _ => value,
                };
                out.push_str(&plain(value));
            }
            rest = after.get(end + 2..).unwrap_or_default();
        } else if let Some(after) = rest.strip_prefix("[[") {
            let end = matching(after, "[[", "]]").unwrap_or(after.len());
            let inner = &after[..end];
            let text = inner.rsplit('|').next().unwrap_or(inner);
            if !inner.starts_with("File:") && !inner.starts_with("Image:") {
                out.push_str(&plain(text));
            }
            rest = after.get(end + 2..).unwrap_or_default();
        } else if rest.starts_with("<sqf") || rest.starts_with("<syntaxhighlight") {
            // inline code: keep it
            let open_end = rest.find('>').map_or(rest.len(), |i| i + 1);
            let close = rest[open_end..]
                .find("</")
                .map_or(rest.len(), |i| open_end + i);
            out.push_str(&rest[open_end..close]);
            let after_close = rest[close..]
                .find('>')
                .map_or(rest.len(), |i| close + i + 1);
            rest = &rest[after_close..];
        } else if rest.starts_with('<') {
            let end = rest.find('>').map_or(rest.len(), |i| i + 1);
            if rest.starts_with("<br") {
                out.push(' ');
            }
            rest = &rest[end..];
        } else if let Some(after) = rest.strip_prefix("'''").or_else(|| rest.strip_prefix("''")) {
            rest = after;
        } else {
            let c = rest.chars().next().expect("not empty");
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// The index of the `close` that ends a nested `open`...`close`.
fn matching(text: &str, open: &str, close: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = 0;
    while i < text.len() {
        if text[i..].starts_with(open) {
            depth += 1;
            i += open.len();
        } else if text[i..].starts_with(close) {
            if depth == 0 {
                return Some(i);
            }
            depth -= 1;
            i += close.len();
        } else {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    None
}

/// `{"arma3": "2.18", "arma2": "1.00"}` -> `arma2 1.00`: the oldest game.
#[must_use]
pub fn earliest(since: &Value) -> Option<String> {
    const ORDER: &[&str] = &[
        "ofp", "ofpe", "arma1", "arma2", "arma2oa", "tkoh", "arma3", "argo",
    ];
    let object = since.as_object()?;
    ORDER.iter().find_map(|game| {
        let version = object.get(*game)?.as_str()?;
        Some(format!("{game} {version}"))
    })
}

#[cfg(test)]
mod tests {
    use super::summary;

    #[test]
    fn summaries() {
        assert_eq!(
            summary(
                "Returns the [[position]] of '''object''' {{Feature|important|ignored}}<br>in {{hl|AGL}}."
            ),
            "Returns the position of object in AGL."
        );
        assert_eq!(summary("See [[setDir|the setter]]"), "See the setter");
    }
}
