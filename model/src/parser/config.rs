//! Config reference pages (`CfgVehicles Config Reference`): one heading per
//! property (or family of properties), its type on the first line or a
//! `;Type:` line, and examples in `<syntaxhighlight>` blocks.
//!
//! The pages are written in a few styles:
//!
//! ```text
//! ==== accuracy ====
//! [[TokenNameValueTypes#Floats|Float]]: Default value = 0.02.
//!
//! ==== hit ====
//! ;Type: [[TokenNameValueTypes#Floats|Float]]
//! ;Description: Damage on hit.
//!
//! ==== ffCount=1 ====
//! ; Class: ModeClass
//! ; Type: [[TokenNameValueTypes#Integers|Integer]]
//! ```

use crate::{ConfigProperty, ConfigReference, ConfigType};

/// A config reference page and the root class it documents.
pub struct Page {
    pub title: &'static str,
    pub root: &'static str,
}

pub const PAGES: &[Page] = &[
    Page {
        title: "CfgVehicles Config Reference",
        root: "CfgVehicles",
    },
    Page {
        title: "CfgWeapons Config Reference",
        root: "CfgWeapons",
    },
    Page {
        title: "CfgAmmo Config Reference",
        root: "CfgAmmo",
    },
    Page {
        title: "CfgMagazines Config Reference",
        root: "CfgMagazines",
    },
];

/// Parse a config reference page.
#[must_use]
pub fn parse(page: &Page, content: &str) -> ConfigReference {
    let body = content
        .find("== Alphabetical Order ==")
        .map_or(content, |at| &content[at..]);
    let sections = sections(body);
    let mut properties: Vec<ConfigProperty> = Vec::new();
    for (i, section) in sections.iter().enumerate() {
        // the closest heading above at a lower level, for an undocumented type
        let parent = sections[..i].iter().rev().find(|s| s.level < section.level);
        let Some(mut property) = property(section, parent) else {
            continue;
        };
        // "can..." over "canFloat", "canBeShot": only a group
        let has_children = sections.get(i + 1).is_some_and(|s| s.level > section.level);
        if property.is_pattern() && property.typ == ConfigType::Unknown && has_children {
            continue;
        }
        // the same heading twice (CfgWeapons `emptySound`)
        if let Some(same) = properties.iter_mut().find(|p| {
            p.name == property.name
                && p.typ == property.typ
                && p.class == property.class
                && p.game == property.game
        }) {
            same.desc = same.desc.take().or_else(|| property.desc.take());
            same.default = same.default.take().or_else(|| property.default.take());
            continue;
        }
        properties.push(property);
    }
    ConfigReference {
        name: page.root.to_string(),
        page: page.title.to_string(),
        properties,
    }
}

struct Section<'a> {
    level: usize,
    heading: &'a str,
    lines: Vec<&'a str>,
}

/// Headings of level 4 and deeper with the lines under them; a level 2
/// heading ends the reference.
fn sections(body: &str) -> Vec<Section<'_>> {
    let mut sections: Vec<Section<'_>> = Vec::new();
    let mut started = false;
    for line in body.lines() {
        if let Some((level, heading)) = heading(line) {
            if level <= 2 && started {
                break;
            }
            started = true;
            if level >= 4 {
                sections.push(Section {
                    level,
                    heading,
                    lines: Vec::new(),
                });
            } else if let Some(last) = sections.last_mut() {
                // a letter heading (=== A ===) closes the previous section
                last.lines.push("");
                sections.push(Section {
                    level,
                    heading,
                    lines: Vec::new(),
                });
            }
        } else if let Some(last) = sections.last_mut() {
            last.lines.push(line);
        }
    }
    sections.retain(|s| s.level >= 4);
    sections
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let line = line.trim();
    let level = line.chars().take_while(|&c| c == '=').count();
    if level < 2 || !line.ends_with(&"=".repeat(level)) || line.len() <= level * 2 {
        return None;
    }
    Some((level, line[level..line.len() - level].trim()))
}

/// What a heading names: `ffCount=1`, `animationList[]`, `armor (integer)`,
/// `Light Class`.
struct Name {
    #[allow(clippy::struct_field_names)]
    name: String,
    default: Option<String>,
    array: bool,
    class: bool,
    /// from a note: `weaponType=WeaponHardMounted (OfpOnly)`
    game: Option<String>,
}

fn name(heading: &str) -> Option<Name> {
    let heading = strip_markup(heading);
    let (heading, default) = match heading.split_once('=') {
        Some((name, default)) => (name.trim().to_string(), Some(default.trim().to_string())),
        None => (heading.trim().to_string(), None),
    };
    // a note in parentheses: "armor (integer)", in the name or after the default
    let mut game = None;
    let mut note = |text: &str| -> String {
        match text.find(" (") {
            Some(at) if text.ends_with(')') => {
                if text[at..].to_ascii_lowercase().contains("ofp") {
                    game = Some("OFP".to_string());
                }
                text[..at].trim().to_string()
            }
            _ => text.to_string(),
        }
    };
    let heading = note(&heading);
    // `-1""`, `23;`, `"1"`, `protected`: the literal when there is one
    let default = default.map(|d| note(&d)).map(|d| {
        let d = d.trim_end_matches(';').trim();
        literal(d).unwrap_or_else(|| d.to_string())
    });
    let (heading, class) = heading
        .strip_suffix(" Class")
        .or_else(|| heading.strip_suffix(" class"))
        .map_or_else(
            || (heading.clone(), false),
            |name| (name.trim().to_string(), true),
        );
    let (heading, array) = heading
        .strip_suffix("[]")
        .map_or_else(|| (heading.clone(), false), |name| (name.to_string(), true));
    // "Classes Embedded", "Embedded ClassNames": about the page, not a property
    if heading.is_empty() || heading.contains(' ') {
        return None;
    }
    Some(Name {
        name: heading,
        default: default.filter(|d| !d.is_empty()),
        array,
        class,
        game,
    })
}

fn property(section: &Section<'_>, parent: Option<&Section<'_>>) -> Option<ConfigProperty> {
    let Name {
        name,
        default,
        array,
        class,
        game,
    } = name(section.heading)?;
    let fields = Fields::read(&section.lines);
    let examples = fields.assignments();
    let pattern = name.contains("...") || name.contains('/');

    let mut typ = fields.typ.as_deref().and_then(parse_type);
    let mut inferred = false;
    if class {
        typ = Some(ConfigType::Class);
    }
    if typ.is_none() {
        // the example's value
        let own = examples
            .iter()
            .find(|(n, _, _)| n.eq_ignore_ascii_case(&name) || (pattern && glob_match(&name, n)));
        if let Some((_, is_array, value)) = own {
            typ = Some(infer(value, *is_array));
            inferred = true;
        }
    }
    // the default in the heading: uiPicture="ivojak"
    if typ.is_none()
        && let Some(default) = &default
        && literal(default).is_some()
    {
        typ = Some(infer(default, array));
        inferred = true;
    }
    if typ.is_none()
        && let Some(parent) = parent
    {
        typ = Fields::read(&parent.lines)
            .typ
            .as_deref()
            .and_then(parse_type);
    }
    let written_as_array = array
        || examples.iter().any(|(n, is_array, _)| {
            *is_array && (n.eq_ignore_ascii_case(&name) || (pattern && glob_match(&name, n)))
        });
    let mut typ = typ.unwrap_or(ConfigType::Unknown);
    if written_as_array && !typ.is_array() {
        typ = ConfigType::Array(Box::new(match typ {
            ConfigType::Unknown => ConfigType::Anything,
            other => other,
        }));
    }

    let default = default.or_else(|| fields.default_value());
    // "Array of Integer" with a default of {"", 1, 1}: the page's type was
    // copied from another property, the values tell the truth
    if let ConfigType::Array(element) = &typ {
        let own = examples
            .iter()
            .find(|(n, a, _)| *a && n.eq_ignore_ascii_case(&name))
            .map(|(_, _, v)| v.as_str());
        let evidence = default
            .as_deref()
            .filter(|d| d.starts_with('{'))
            .into_iter()
            .chain(own)
            .find_map(array_element);
        if let Some(found) = evidence
            && !same_kind(element, &found)
            && **element != ConfigType::Anything
        {
            typ = ConfigType::Array(Box::new(found));
        }
    }
    let examples = if pattern {
        let mut names: Vec<String> = Vec::new();
        for (n, _, _) in &examples {
            if (name.contains('/') || glob_match(&name, n))
                && !names.iter().any(|e| e.eq_ignore_ascii_case(n))
            {
                names.push(n.clone());
            }
        }
        names
    } else {
        Vec::new()
    };
    let (class, class_game) = fields
        .class
        .as_deref()
        .map_or_else(Default::default, class_and_game);
    Some(ConfigProperty {
        name,
        typ,
        inferred,
        default,
        desc: fields.desc(),
        class,
        game: game.or(class_game),
        examples,
    })
}

/// The element type of an array literal with elements.
fn array_element(value: &str) -> Option<ConfigType> {
    let inner = value.trim().strip_prefix('{')?.strip_suffix('}')?;
    if inner.trim().is_empty() {
        return None;
    }
    match infer(value, true) {
        ConfigType::Array(element) => Some(*element),
        _ => None,
    }
}

/// The `Class:` field names a game, a class, or both:
/// `ArmaModeClass` -> (`ModeClass`, `Arma`), `OFP` -> (none, `OFP`).
fn class_and_game(text: &str) -> (Option<String>, Option<String>) {
    let text = strip_markup(text);
    for (prefix, game) in [
        ("Arma3", "Arma 3"),
        ("Arma2", "Arma 2"),
        ("Arma", "Arma"),
        ("OFP", "OFP"),
    ] {
        if let Some(rest) = text.strip_prefix(prefix)
            && (rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_uppercase()))
        {
            // "ArmaClass": nothing more than the game
            let class = (!rest.is_empty() && rest != "Class").then(|| rest.to_string());
            return (class, Some(game.to_string()));
        }
    }
    ((!text.is_empty()).then_some(text), None)
}

/// The fields of a section: `;Type:`, `;Class:`, `;Description:`, or the
/// first line and the prose under it.
#[derive(Default)]
struct Fields {
    typ: Option<String>,
    class: Option<String>,
    description: Option<String>,
    /// the first line, when it gives the type ("Float: Degrees")
    first: Option<String>,
    prose: Vec<String>,
    code: Vec<String>,
}

impl Fields {
    fn read(lines: &[&str]) -> Self {
        let mut fields = Self::default();
        let mut in_code = false;
        for line in lines {
            let trimmed = line.trim();
            if trimmed.starts_with("<syntaxhighlight") {
                in_code = !trimmed.contains("</syntaxhighlight>");
                continue;
            }
            if in_code {
                if trimmed.starts_with("</syntaxhighlight") {
                    in_code = false;
                } else {
                    fields.code.push(trimmed.to_string());
                }
                continue;
            }
            if let Some(field) = trimmed.strip_prefix(';') {
                if let Some((key, value)) = field.split_once(':') {
                    let value = value.trim().to_string();
                    match key.trim().to_ascii_lowercase().as_str() {
                        "type" => fields.typ = Some(value),
                        "class" => fields.class = Some(value),
                        "description" => fields.description = Some(value),
                        _ => {}
                    }
                }
                continue;
            }
            if trimmed.is_empty() {
                if fields.first.is_some() || !fields.prose.is_empty() {
                    fields.prose.push(String::new());
                }
                continue;
            }
            if fields.first.is_none()
                && fields.typ.is_none()
                && fields.prose.is_empty()
                && fields.description.is_none()
                && let Some(typ) = type_text(trimmed)
            {
                fields.typ = Some(typ);
                fields.first = Some(trimmed.to_string());
                continue;
            }
            fields.prose.push(trimmed.to_string());
        }
        fields
    }

    /// `name = value;` and `name[] = {...};` lines in the examples.
    fn assignments(&self) -> Vec<(String, bool, String)> {
        let mut out = Vec::new();
        for line in &self.code {
            let line = line.split("//").next().unwrap_or_default();
            let Some((left, right)) = line.split_once('=') else {
                continue;
            };
            let left = left.trim();
            let (left, array) = left
                .strip_suffix("[]")
                .map_or((left, false), |n| (n.trim(), true));
            if left.is_empty() || !left.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let value = right.trim().trim_end_matches(';').trim().to_string();
            out.push((left.to_string(), array, value));
        }
        out
    }

    /// `Default value = 0.02`, `Default true.`, `defaults ManActCargo`
    fn default_value(&self) -> Option<String> {
        let text = self.first.as_deref().unwrap_or_default();
        let lower = text.to_ascii_lowercase();
        let at = lower.find("default")?;
        let rest = text[at + "default".len()..]
            .trim_start_matches(['s', ':'])
            .trim_start();
        let rest = rest
            .strip_prefix("value")
            .or_else(|| rest.strip_prefix("Value"))
            .unwrap_or(rest)
            .trim_start()
            .trim_start_matches([':', '='])
            .trim_start();
        literal(rest)
    }

    fn desc(&self) -> Option<String> {
        if let Some(description) = &self.description {
            return Some(strip_markup(description));
        }
        // the first line after its type, then the first paragraph
        let after_type = self
            .first
            .as_deref()
            .map(strip_markup)
            .and_then(|f| f.split_once(':').map(|(_, rest)| rest.trim().to_string()))
            .map(|rest| without_default(&rest))
            .filter(|rest| !rest.is_empty());
        let paragraph: Vec<&str> = self
            .prose
            .iter()
            .skip_while(|l| l.is_empty())
            .take_while(|l| !l.is_empty())
            .map(String::as_str)
            .collect();
        let text = after_type.or_else(|| (!paragraph.is_empty()).then(|| paragraph.join(" ")))?;
        let text = strip_markup(&text);
        (!text.is_empty()).then_some(text)
    }
}

/// A description without its leading "Default 0." sentence: "Default 0. 1
/// means ..." -> "1 means ...", "Default 20 seconds" -> "".
fn without_default(text: &str) -> String {
    if !text.to_ascii_lowercase().starts_with("default") {
        return text.to_string();
    }
    text.split_once(". ")
        .map_or_else(String::new, |(_, rest)| rest.trim().to_string())
}

/// The type part of a first line, if it starts with one:
/// "[[TokenNameValueTypes#Floats|Float]]: Degrees" -> "Float",
/// "Variable String [[TokenNameValueTypes#Arrays|Array]]: ..." -> "Variable String Array".
fn type_text(line: &str) -> Option<String> {
    let plain = strip_markup(line);
    let head = plain.split(':').next().unwrap_or_default().trim();
    let words: Vec<&str> = head.split_whitespace().collect();
    let first = words.first()?.to_ascii_lowercase();
    let is_type = |w: &str| {
        matches!(
            w.trim_end_matches(['.', ',', ';'])
                .to_ascii_lowercase()
                .as_str(),
            "integer"
                | "float"
                | "boolean"
                | "string"
                | "array"
                | "variable"
                | "complex"
                | "number"
                | "scalar"
        )
    };
    if !is_type(&first) {
        return None;
    }
    // the type words, up to the first word that is not one ("Integer Degrees")
    let mut out: Vec<&str> = Vec::new();
    let mut iter = words.iter().peekable();
    while let Some(word) = iter.next() {
        if is_type(word) {
            out.push(word.trim_end_matches(['.', ',', ';']));
        } else if word.eq_ignore_ascii_case("of")
            && iter
                .peek()
                .is_some_and(|w| is_type(w.trim_end_matches('s')))
        {
            out.push("of");
        } else {
            break;
        }
    }
    Some(out.join(" "))
}

/// "Float", "Variable String Array", "Array of Integer", "[[...|Float]]"
fn parse_type(text: &str) -> Option<ConfigType> {
    // "StringArray"
    let plain = strip_markup(text)
        .to_ascii_lowercase()
        .replace("array", " array ");
    let words: Vec<&str> = plain
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    let scalar = |w: &str| match w.trim_end_matches('s') {
        "integer" | "int" => Some(ConfigType::Integer),
        "float" | "number" | "scalar" => Some(ConfigType::Float),
        "boolean" | "bool" => Some(ConfigType::Boolean),
        "string" => Some(ConfigType::String),
        _ => None,
    };
    if let Some(at) = words.iter().position(|w| *w == "array") {
        let before = words[..at].iter().rev().find_map(|w| scalar(w));
        let after = words
            .get(at + 1)
            .filter(|w| **w == "of")
            .and_then(|_| words.get(at + 2))
            .and_then(|w| scalar(w));
        let element = if words[..at].contains(&"complex") {
            ConfigType::Anything
        } else {
            after.or(before).unwrap_or(ConfigType::Anything)
        };
        return Some(ConfigType::Array(Box::new(element)));
    }
    words.iter().find_map(|w| scalar(w))
}

/// The type of an example value: `"x"`, `1`, `0.5`, `true`, `{...}`, a word.
fn infer(value: &str, array: bool) -> ConfigType {
    let value = value.trim();
    if array || value.starts_with('{') {
        let inner = value.trim_start_matches('{').trim_end_matches('}');
        let elements: Vec<ConfigType> = split_top(inner)
            .into_iter()
            .filter(|e| !e.trim().is_empty())
            .map(|e| infer(e, false))
            .collect();
        let element = match elements.split_first() {
            Some((first, rest)) if rest.iter().all(|t| same_kind(t, first)) => {
                if elements.contains(&ConfigType::Float) {
                    ConfigType::Float
                } else {
                    first.clone()
                }
            }
            _ => ConfigType::Anything,
        };
        return ConfigType::Array(Box::new(element));
    }
    if value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("false") {
        return ConfigType::Boolean;
    }
    if value.parse::<i64>().is_ok() {
        return ConfigType::Integer;
    }
    if value.parse::<f64>().is_ok() {
        return ConfigType::Float;
    }
    ConfigType::String
}

const fn same_kind(a: &ConfigType, b: &ConfigType) -> bool {
    matches!(
        (a, b),
        (
            ConfigType::Integer | ConfigType::Float,
            ConfigType::Integer | ConfigType::Float
        ) | (ConfigType::String, ConfigType::String)
            | (ConfigType::Boolean, ConfigType::Boolean)
            | (ConfigType::Array(_), ConfigType::Array(_))
    )
}

/// Split on commas outside braces and quotes.
fn split_top(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut quoted, mut start) = (0usize, false, 0usize);
    for (i, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '{' if !quoted => depth += 1,
            '}' if !quoted => depth = depth.saturating_sub(1),
            ',' if !quoted && depth == 0 => {
                out.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&text[start..]);
    out
}

/// A config literal at the start of `text`: a number, `true`/`false`, a quoted
/// string or `{...}`.
fn literal(text: &str) -> Option<String> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix('"') {
        return rest.find('"').map(|end| format!("\"{}\"", &rest[..end]));
    }
    if text.starts_with('{') {
        return text.find('}').map(|end| text[..=end].to_string());
    }
    // "10 000 000 000.0": digits grouped by spaces
    let chars: Vec<char> = text.chars().collect();
    let mut word = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let grouped = c == ' '
            && word.ends_with(|l: char| l.is_ascii_digit())
            && chars
                .get(i + 1..i + 4)
                .is_some_and(|g| g.iter().all(char::is_ascii_digit))
            && !chars.get(i + 4).is_some_and(char::is_ascii_alphanumeric);
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '-') {
            word.push(c);
        } else if !grouped {
            break;
        }
    }
    let word = word.trim_end_matches('.');
    (word.eq_ignore_ascii_case("true")
        || word.eq_ignore_ascii_case("false")
        || word.parse::<f64>().is_ok())
    .then(|| word.to_string())
}

fn glob_match(pattern: &str, name: &str) -> bool {
    crate::config::glob(
        &pattern.to_ascii_lowercase(),
        &name.trim_end_matches("[]").to_ascii_lowercase(),
    )
}

/// Links to their text, templates to theirs (`{{hl|x}}` -> `x`,
/// `{{sic|dammage|damage}}` -> `dammage`), no categories, bold, italics or tags.
fn strip_markup(text: &str) -> String {
    let text = tags(&templates(text));
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find("[[") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let link = &after[..end];
        if !link.starts_with("Category:") {
            let label = link.rsplit('|').next().unwrap_or(link);
            out.push_str(label.trim_start_matches('#'));
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    let out = out.replace("'''", "").replace("''", "");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Templates, innermost first, to their text.
fn templates(text: &str) -> String {
    let mut text = text.to_string();
    while let Some(start) = text.rfind("{{") {
        let Some(len) = text[start..].find("}}") else {
            break;
        };
        let inner = text[start + 2..start + len].to_string();
        let args: Vec<&str> = inner.split('|').map(str::trim).collect();
        let arg = |i: usize| args.get(i).copied().unwrap_or_default();
        let rendered = match arg(0).to_ascii_lowercase().as_str() {
            "=" => "=".to_string(),
            "hl" | "sic" | "code" | "codeinline" => {
                arg(1).trim_start_matches("c=").trim().to_string()
            }
            "link" => args.get(2).copied().unwrap_or_else(|| arg(1)).to_string(),
            "name" => match arg(1).to_ascii_lowercase().as_str() {
                "ofp" => "OFP",
                "arma" | "arma1" => "Arma",
                "arma2" => "Arma 2",
                "arma2oa" => "Arma 2: OA",
                "arma3" => "Arma 3",
                "tkoh" => "TKOH",
                _ => "",
            }
            .to_string(),
            _ => String::new(),
        };
        text.replace_range(start..start + len + 2, &rendered);
    }
    text
}

/// HTML tags out, `<br>` to a space.
fn tags(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let is_tag = after.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/');
        if let Some(end) = after.find('>').filter(|_| is_tag) {
            if after[..end].to_ascii_lowercase().starts_with("br") {
                out.push(' ');
            }
            rest = &after[end + 1..];
        } else {
            out.push('<');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: Page = Page {
        title: "Test",
        root: "CfgTest",
    };

    fn parse_one(text: &str) -> Vec<ConfigProperty> {
        parse(
            &PAGE,
            &format!("== Alphabetical Order ==\n=== A ===\n{text}"),
        )
        .properties
    }

    #[test]
    fn first_line_type() {
        let p = parse_one(
            "==== accuracy ====\n[[TokenNameValueTypes#Floats|Float]]: Default value = 0.02.\n\nHow easy it is to identify.\n<syntaxhighlight lang=\"cpp\">\naccuracy = 0.2;\n</syntaxhighlight>\n",
        );
        assert_eq!(p[0].name, "accuracy");
        assert_eq!(p[0].typ, ConfigType::Float);
        assert_eq!(p[0].default.as_deref(), Some("0.02"));
        assert_eq!(p[0].desc.as_deref(), Some("How easy it is to identify."));
    }

    #[test]
    fn field_style() {
        let p = parse_one(
            "==== ffCount=1 ====\n; Class: ModeClass\n; Type: [[TokenNameValueTypes#Integers|Integer]]\n; Description: Force feedback.\n",
        );
        assert_eq!(p[0].name, "ffCount");
        assert_eq!(p[0].typ, ConfigType::Integer);
        assert_eq!(p[0].default.as_deref(), Some("1"));
        assert_eq!(p[0].class.as_deref(), Some("ModeClass"));
        assert_eq!(p[0].desc.as_deref(), Some("Force feedback."));
    }

    #[test]
    fn arrays() {
        let p = parse_one(
            "==== cargoAction ====\nVariable String [[TokenNameValueTypes#Arrays|Array]]: default {ManActCargo}\n==== ambient ====\nFloat [[TokenNameValueTypes#Arrays|Array]]:\n==== drySound[]={\"\",1,1} ====\n; Type: [[TokenNameValueTypes#Arrays|Array]] of [[TokenNameValueTypes#Integers|Integer]]\n",
        );
        assert_eq!(p[0].typ, ConfigType::Array(Box::new(ConfigType::String)));
        assert_eq!(p[0].default.as_deref(), Some("{ManActCargo}"));
        assert_eq!(p[1].typ, ConfigType::Array(Box::new(ConfigType::Float)));
        assert_eq!(p[2].name, "drySound");
        // documented as Integers, but the default holds a string
        assert_eq!(p[2].typ, ConfigType::Array(Box::new(ConfigType::Anything)));
    }

    #[test]
    fn markup_games_and_defaults() {
        let p = parse_one(
            "==== {{sic|dammage|damage}}... ====\nVariable String [[TokenNameValueTypes#Arrays|Array]]:\n<syntaxhighlight lang=\"cpp\">\ndammageHalf[] = {};\ndammageFull[] = {};\ndammageHalf[] = {};\n</syntaxhighlight>\n==== uavHacker ====\n[[TokenNameValueTypes#Boolean|Boolean]]<br>\nAllows unit to hack UAVs.\n==== timeToLive ====\n[[TokenNameValueTypes#Floats|Float]]: Default 10 000 000 000.0; // seconds?\n==== recoilProne=\"\" ====\n; Class: ArmaModeClass\n; Type: [[TokenNameValueTypes#Strings|String]]\n==== weaponType=WeaponHardMounted (OfpOnly) ====\n[[TokenNameValueTypes#Integers|Integers]]\n==== can... ====\n===== canFloat =====\n[[TokenNameValueTypes#Boolean|Boolean]]: Default value: false\n",
        );
        assert_eq!(p[0].name, "dammage...");
        assert_eq!(p[0].examples, vec!["dammageHalf", "dammageFull"]);
        assert_eq!(p[1].typ, ConfigType::Boolean);
        assert_eq!(p[1].desc.as_deref(), Some("Allows unit to hack UAVs."));
        assert_eq!(p[2].default.as_deref(), Some("10000000000.0"));
        assert_eq!(p[2].desc, None);
        assert_eq!(p[3].class.as_deref(), Some("ModeClass"));
        assert_eq!(p[3].game.as_deref(), Some("Arma"));
        assert_eq!(p[4].name, "weaponType");
        assert_eq!(p[4].game.as_deref(), Some("OFP"));
        // the empty group heading is left out
        assert_eq!(p[5].name, "canFloat");
        assert_eq!(p.len(), 6);
    }

    #[test]
    fn patterns_and_inference() {
        let p = parse_one(
            "==== ...Action ====\n[[TokenNameValueTypes#Strings|String]] : defaults ManActCargo\n<syntaxhighlight lang=\"cpp\">\ndriverAction = \"ManActShipDriver\";\ngunnerAction = \"ManActJeepGunner\";\n</syntaxhighlight>\n==== extCameraPosition[] ====\n<syntaxhighlight lang=\"cpp\">\nextCameraPosition[] = {0, 1.5, -9};\n</syntaxhighlight>\n==== Light Class ====\nclass Light {};\n==== Embedded ClassNames ====\ntext\n",
        );
        assert_eq!(p[0].examples, vec!["driverAction", "gunnerAction"]);
        assert_eq!(p[1].typ, ConfigType::Array(Box::new(ConfigType::Float)));
        assert!(p[1].inferred);
        assert_eq!(p[2].name, "Light");
        assert_eq!(p[2].typ, ConfigType::Class);
        assert_eq!(p.len(), 3);
    }

    #[test]
    fn child_takes_parent_type() {
        let p = parse_one(
            "==== has... ====\n[[TokenNameValueTypes#Boolean|Boolean]]:\n===== hasDriver =====\nwhether it has a driver\n",
        );
        assert_eq!(p[1].name, "hasDriver");
        assert_eq!(p[1].typ, ConfigType::Boolean);
    }
}
