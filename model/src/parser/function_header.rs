//! Parsing the documentation header of a mod's function file.
//!
//! Two styles are in use. ACE3, ACRE2 and ZEN:
//!
//! ```text
//! /*
//!  * Author: commy2
//!  * Adds a condition.
//!  *
//!  * Arguments:
//!  * 0: The condition's id <STRING>
//!  * 1: The condition <CODE> (default: {true})
//!  *
//!  * Return Value:
//!  * None
//!  *
//!  * Example:
//!  * ["id", {true}] call ace_common_fnc_addCondition
//!  *
//!  * Public: Yes
//!  */
//! ```
//!
//! CBA (`Function:` for its API, `Internal Function:` otherwise):
//!
//! ```text
//! /* ----------------------------------------------------------------------------
//! Function: CBA_fnc_addPerFrameHandler
//!
//! Description:
//!     Add a handler that will execute every frame.
//!
//! Parameters:
//!     _function - The function you wish to execute. <CODE>
//!     _delay    - Seconds between executions. (optional, default: 0) <NUMBER>
//!
//! Returns:
//!     _handle - The handle of the handler <NUMBER>
//! ---------------------------------------------------------------------------- */
//! ```
//!
//! The header numbers the arguments; their names come from the function's
//! `params [...]`.

use crate::{
    Arg, ArraySizedElement, Call, Function, OneOfValue, Param, ParamItem, Return, Syntax, Value,
};

/// What a header documents, before it becomes a [`Function`].
#[derive(Debug, Default)]
pub struct Header {
    /// `Function: CBA_fnc_x`, if the header names the function.
    pub name: Option<String>,
    pub description: String,
    /// `None` when the header has no arguments section.
    pub arguments: Option<Vec<Argument>>,
    /// `None` when the header has no return section.
    pub returns: Option<(Value, Option<String>)>,
    pub examples: Vec<String>,
    /// `Public: Yes/No`, or `Function:` / `Internal Function:`.
    pub public: Option<bool>,
    /// Types the header names that are not known.
    pub unknown_types: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Argument {
    /// `_delay` in CBA's style.
    pub name: Option<String>,
    pub desc: String,
    pub typ: Value,
    pub optional: bool,
    pub default: Option<String>,
    /// Indented `0: ...` lines under an array argument.
    pub elements: Vec<Self>,
    /// `N: ...`: any number of these (the last arguments, or an array's elements)
    pub repeated: bool,
}

/// The first comment block of a file, if it is a documentation header.
#[must_use]
pub fn header_comment(source: &str) -> Option<(&str, &str)> {
    let start = source.find("/*")?;
    let end = source[start..].find("*/")? + start;
    let comment = &source[start + 2..end];
    let is_header = [
        "Author",
        "Arguments:",
        "Function:",
        "Description:",
        "Return Value:",
    ]
    .iter()
    .any(|k| comment.contains(k));
    is_header.then(|| (comment, &source[end + 2..]))
}

/// Parse a function file: its header, and the `params [...]` that follows.
///
/// # Errors
/// If the file has no documentation header.
pub fn parse(name: &str, source: &str) -> Result<(Function, Header), String> {
    let (comment, code) = header_comment(source).ok_or("no documentation header")?;
    let header = parse_header(comment);
    let function = build(name, &header, &super::sqf::params(code));
    Ok((function, header))
}

/// The lines of a comment, without the ` * ` margin, keeping indentation
/// beyond it.
fn lines(comment: &str) -> Vec<String> {
    let stars = comment
        .lines()
        .filter(|l| !l.trim().is_empty())
        .all(|l| l.trim_start().starts_with('*') || l.trim_start().starts_with('-'));
    let lines: Vec<String> = comment
        .lines()
        .filter(|l| !l.trim_start().starts_with("---"))
        .map(|line| {
            let line = line.trim_end();
            if stars {
                let rest = line.trim_start().strip_prefix('*').unwrap_or(line);
                rest.strip_prefix(' ').unwrap_or(rest).to_string()
            } else {
                line.to_string()
            }
        })
        .collect();
    // TFAR indents the whole header: remove the indentation all lines share
    let common = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    lines
        .into_iter()
        .map(|l| {
            l.get(common..)
                .map_or_else(|| l.trim_start().to_string(), ToString::to_string)
        })
        .collect()
}

/// `Arguments:` -> `arguments`: the sections of a header, by name.
fn section(line: &str) -> Option<(&'static str, &str)> {
    let trimmed = line.trim_start();
    if trimmed.len() < line.len() && !line.starts_with('\t') {
        // indented: inside a section (CBA indents its content)
        if line.len() - trimmed.len() > 1 {
            return None;
        }
    }
    let (key, rest) = trimmed.split_once(':')?;
    let kind = match key.trim().to_ascii_lowercase().as_str() {
        "author" | "authors" => "author",
        // `Name: TFAR_fnc_x` (TFAR)
        "function" | "name" => "function",
        "internal function" => "internal",
        "description" => "description",
        "arguments" | "parameters" | "params" => "arguments",
        "return value" | "return values" | "returns" | "return" => "returns",
        "example" | "examples" => "examples",
        "public" => "public",
        "passed arguments" | "passed parameters" | "note" | "notes" | "requires"
        | "requirements" | "environment" => "ignored",
        _ => return None,
    };
    Some((kind, rest.trim()))
}

fn parse_header(comment: &str) -> Header {
    let mut header = Header::default();
    let mut sections: Vec<(&str, Vec<String>)> = Vec::new();
    for line in lines(comment) {
        if let Some((kind, rest)) = section(&line) {
            sections.push((kind, Vec::new()));
            if !rest.is_empty() {
                sections
                    .last_mut()
                    .expect("just pushed")
                    .1
                    .push(rest.to_string());
            }
            continue;
        }
        match sections.last_mut() {
            Some((_, body)) => body.push(line),
            None => sections.push(("description", vec![line])),
        }
    }
    for (kind, body) in sections {
        match kind {
            // ACE: the description follows the author line
            "author" => {
                let desc: Vec<&String> = body.iter().skip(1).collect();
                if !desc.is_empty() && header.description.is_empty() {
                    header.description = join_text(desc.into_iter().map(String::as_str));
                }
            }
            "function" | "internal" => {
                header.name = body.first().map(|n| n.trim().to_string());
                header.public = Some(kind == "function");
            }
            "description" => header.description = join_text(body.iter().map(String::as_str)),
            "arguments" => header.arguments = Some(arguments(&body, &mut header.unknown_types)),
            "returns" => header.returns = Some(returns(&body, &mut header.unknown_types)),
            "examples" => {
                let code = example(&body);
                if !code.is_empty() {
                    header.examples.push(code);
                }
            }
            "public" => {
                let value = body.join(" ").trim().to_ascii_lowercase();
                header.public = Some(value.starts_with("yes") || value.starts_with("true"));
            }
            _ => {}
        }
    }
    header
}

fn join_text<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    lines
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn example(body: &[String]) -> String {
    let lines: Vec<&str> = body
        .iter()
        .map(String::as_str)
        .filter(|l| !matches!(l.trim(), "(begin example)" | "(end)" | "(end example)"))
        .collect();
    let indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|l| l.get(indent..).unwrap_or_else(|| l.trim()))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn is_none(body: &[String]) -> bool {
    let text = body.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
    let text = text.trim().trim_end_matches('.').to_ascii_lowercase();
    text.is_empty() || matches!(text.as_str(), "none" | "nothing" | "nil" | "-" | "n/a")
}

/// How an argument line is numbered.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Index {
    /// `0:`, or a path into nested arrays: `0,1:`
    Pos(Vec<usize>),
    /// `N:` (or `n:`, `...:`): any number of these
    Repeat,
    /// `_name - ` (CBA)
    Named,
}

/// An argument line: indentation, its numbering and text if it is an entry, the whole line.
type Line = (usize, Option<(Index, String)>, String);

/// An argument line and the lines nested under it.
struct Node {
    index: Index,
    text: String,
    /// lines after the entry that continue its description
    more: Vec<String>,
    children: Vec<Self>,
}

/// `0: description <TYPE> (default: x)`, `_name - description <TYPE>`,
/// `N: description <TYPE>` (repeated), with element lines indented under
/// array arguments, to any depth.
fn arguments(body: &[String], unknown: &mut Vec<String>) -> Vec<Argument> {
    if is_none(body) {
        return Vec::new();
    }
    let lines: Vec<Line> = body
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let text = l.trim();
            let prefix = entry_prefix(text).map(|(index, rest)| (index, rest.to_string()));
            // `- 0: x` under `2: y <ARRAY>`: the bullet nests it
            let bullet = if prefix.is_some() && (text.starts_with("- ") || text.starts_with("* ")) {
                2
            } else {
                0
            };
            (
                l.len() - l.trim_start().len() + bullet,
                prefix,
                text.to_string(),
            )
        })
        .collect();
    // `X: description <TYPE>` that is not a known entry form: a missed argument
    for (_, prefix, text) in &lines {
        if prefix.is_none() && looks_like_entry(text) {
            unknown.push(format!("unrecognised argument line: {text}"));
        }
    }
    let top = lines
        .iter()
        .filter(|(_, p, _)| p.is_some())
        .map(|(i, _, _)| *i)
        .min()
        .unwrap_or(0);
    let mut i = 0;
    let nodes = nest_paths(level(&lines, &mut i, top));
    nodes.iter().map(|n| to_argument(n, unknown)).collect()
}

/// `Key: text <TYPE>` with a short key: written like an argument entry.
fn looks_like_entry(text: &str) -> bool {
    let Some((key, rest)) = text.split_once(':') else {
        return false;
    };
    let key = key.trim();
    !key.is_empty()
        && key.len() <= 8
        && !key.contains(' ')
        && !key.starts_with('(')
        && rest.contains('<')
        && rest.contains('>')
        && !key.eq_ignore_ascii_case("note")
        && !key.eq_ignore_ascii_case("default")
}

/// The entries at one indentation, with deeper entries as their children.
fn level(lines: &[Line], i: &mut usize, indent: usize) -> Vec<Node> {
    let mut nodes: Vec<Node> = Vec::new();
    while *i < lines.len() {
        let (line_indent, prefix, text) = &lines[*i];
        match prefix {
            // not an entry: more description for the last one
            None => {
                if let Some(last) = nodes.last_mut() {
                    deepest(last).more.push(text.clone());
                }
                *i += 1;
            }
            Some(_) if *line_indent < indent => break,
            Some(_) if *line_indent > indent && !nodes.is_empty() => {
                let children = level(lines, i, *line_indent);
                nodes
                    .last_mut()
                    .expect("not empty")
                    .children
                    .extend(children);
            }
            Some((index, rest)) => {
                nodes.push(Node {
                    index: index.clone(),
                    text: rest.clone(),
                    more: Vec::new(),
                    children: Vec::new(),
                });
                *i += 1;
            }
        }
    }
    nodes
}

fn deepest(node: &mut Node) -> &mut Node {
    if node.children.is_empty() {
        node
    } else {
        deepest(node.children.last_mut().expect("not empty"))
    }
}

/// `0,0:` and `0,1:` at the top: elements of argument 0.
fn nest_paths(nodes: Vec<Node>) -> Vec<Node> {
    let mut out: Vec<Node> = Vec::new();
    for mut node in nodes {
        let Index::Pos(path) = &node.index else {
            out.push(node);
            continue;
        };
        if path.len() < 2 {
            out.push(node);
            continue;
        }
        let (first, rest) = (path[0], path[1..].to_vec());
        node.index = Index::Pos(rest);
        if let Some(parent) = out.iter_mut().find(|n| n.index == Index::Pos(vec![first])) {
            parent.children.push(node);
        } else {
            out.push(Node {
                index: Index::Pos(vec![first]),
                text: "<ARRAY>".to_string(),
                more: Vec::new(),
                children: vec![node],
            });
        }
    }
    for node in &mut out {
        let children = std::mem::take(&mut node.children);
        node.children = nest_paths(children);
    }
    out
}

fn to_argument(node: &Node, unknown: &mut Vec<String>) -> Argument {
    // the type is on the entry's line; CBA sometimes puts it on a later one
    let full = std::iter::once(node.text.as_str())
        .chain(node.more.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ");
    let mut arg = if node.text.contains('<') || node.more.is_empty() {
        let mut arg = argument(&node.text, unknown);
        if !node.more.is_empty() {
            let (optional, default, more) = take_optional(&node.more.join(" "));
            arg.optional |= optional;
            arg.default = arg.default.or(default);
            if !more.is_empty() {
                if !arg.desc.is_empty() {
                    arg.desc.push(' ');
                }
                arg.desc.push_str(&more);
            }
        }
        arg
    } else {
        argument(&full, unknown)
    };
    arg.repeated = node.index == Index::Repeat;
    let elements: Vec<Argument> = node
        .children
        .iter()
        .map(|c| to_argument(c, unknown))
        .collect();
    let positional: Vec<&Argument> = elements.iter().filter(|e| !e.repeated).collect();
    let repeated = elements.iter().find(|e| e.repeated);
    if !elements.is_empty() {
        let shaped = shaped_array(&positional, repeated);
        match &mut arg.typ {
            // `<ARRAY of ARRAYs>` with `- 0:` lines: the lines describe this array
            typ if matches!(typ, Value::ArrayUnsized { .. }) || *typ == Value::Anything => {
                arg.typ = shaped;
            }
            // `<STRING, ARRAY>` with elements: they describe the array
            Value::OneOf(options) => {
                if let Some(option) = options.iter_mut().find(|o| is_plain_array(&o.typ)) {
                    option.typ = shaped;
                }
            }
            _ => {}
        }
    }
    arg.elements = elements;
    arg
}

/// The array that element lines describe: sized by `0:`, `1:`... or, with
/// only an `N:` line, any number of one shape.
fn shaped_array(positional: &[&Argument], repeated: Option<&Argument>) -> Value {
    {
        if positional.is_empty() {
            // `N: <TYPE>`: every element is one of these
            Value::ArrayUnsized {
                value: Box::new(repeated.map_or(Value::Anything, |e| e.typ.clone())),
            }
        } else {
            Value::ArraySized(
                positional
                    .iter()
                    .enumerate()
                    .map(|(i, e)| ArraySizedElement {
                        name: e.name.clone().unwrap_or_else(|| {
                            name_from_description(&e.desc).unwrap_or_else(|| format!("element{i}"))
                        }),
                        typ: e.typ.clone(),
                        optional: e.optional,
                        default: e.default.clone(),
                        desc: (!e.desc.is_empty()).then(|| e.desc.clone()),
                        since: None,
                    })
                    .collect(),
            )
        }
    }
}

fn is_plain_array(value: &Value) -> bool {
    matches!(value, Value::ArrayUnsized { value } if **value == Value::Anything)
}

/// `0:`, `0 -`, `0,1:`, `N:` or `_name -` at the start of an argument line.
fn entry_prefix(text: &str) -> Option<(Index, &str)> {
    // `- 0: x <TYPE>` / `* 0: x`: a bulleted element
    let text = text
        .strip_prefix("- ")
        .or_else(|| text.strip_prefix("* "))
        .map_or(text, str::trim_start);
    if cba_name(text).is_some() {
        return Some((Index::Named, text));
    }
    for repeat in ["N:", "n:", "...:", "N -", "n -"] {
        if let Some(rest) = text.strip_prefix(repeat) {
            return Some((Index::Repeat, rest.trim_start()));
        }
    }
    let path_len = text
        .find(|c: char| !(c.is_ascii_digit() || c == ','))
        .unwrap_or(text.len());
    let path: Vec<usize> = text[..path_len]
        .split(',')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let rest = text[path_len..].trim_start();
    let rest = rest
        .strip_prefix(':')
        .or_else(|| rest.strip_prefix(" -"))
        .or_else(|| rest.strip_prefix('-'))?;
    Some((Index::Pos(path), rest.trim_start()))
}

/// `_name - description` (CBA).
fn cba_name(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('_')?;
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    let gap = &rest[end..];
    let after = gap.trim_start();
    let desc = after
        .strip_prefix('-')
        .or_else(|| after.strip_prefix(':'))
        // `_condition        <CODE, ARRAY>`: aligned columns, no separator
        .or_else(|| (gap.starts_with("  ") && !after.is_empty()).then_some(after))?;
    Some((&rest[..end], desc.trim_start()))
}

fn argument(text: &str, unknown: &mut Vec<String>) -> Argument {
    let (name, rest) = match cba_name(text) {
        Some((name, rest)) => (Some(name.to_string()), rest),
        None => (None, text),
    };
    // `[Value <ANY>, Text <STRING>] <ARRAY>`: an array described inline
    let (typ, without_type) = match inline_sized(rest, unknown) {
        Some((typ, after)) => (typ, take_type(after, unknown).1),
        None => take_type(rest, unknown),
    };
    let (optional, default, desc) = take_optional(&without_type);
    Argument {
        name,
        desc,
        typ,
        optional,
        default,
        elements: Vec::new(),
        repeated: false,
    }
}

/// `[X Position <NUMBER>, Text <STRING>] ...`: the elements, and the text after `]`.
fn inline_sized<'a>(text: &'a str, unknown: &mut Vec<String>) -> Option<(Value, &'a str)> {
    let inner = text.strip_prefix('[')?;
    let mut depth = 0usize;
    let close = inner.char_indices().find_map(|(i, c)| match c {
        '[' => {
            depth += 1;
            None
        }
        ']' if depth == 0 => Some(i),
        ']' => {
            depth -= 1;
            None
        }
        _ => None,
    })?;
    let parts = super::sqf::split_top_level(&inner[..close]);
    if parts.is_empty() || !parts.iter().all(|p| p.contains('<')) {
        return None;
    }
    let elements = parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            let (typ, desc) = take_type(part, unknown);
            let (optional, default, desc) = take_optional(&desc);
            ArraySizedElement {
                name: name_from_description(&desc).unwrap_or_else(|| format!("element{i}")),
                typ,
                optional,
                default,
                desc: (!desc.is_empty()).then_some(desc),
                since: None,
            }
        })
        .collect();
    Some((Value::ArraySized(elements), &inner[close + 1..]))
}

fn returns(body: &[String], unknown: &mut Vec<String>) -> (Value, Option<String>) {
    if is_none(body) {
        return (Value::Nothing, None);
    }
    let text = join_text(body.iter().map(String::as_str)).replace('\n', " ");
    let text = cba_name(&text).map_or(text.as_str(), |(_, rest)| rest);
    let (typ, desc) = take_type(text, unknown);
    let desc = desc.trim().to_string();
    (typ, (!desc.is_empty()).then_some(desc))
}

/// The last `<TYPE>` in the text, and the text without it.
fn take_type(text: &str, unknown: &mut Vec<String>) -> (Value, String) {
    let Some(open) = text.rfind('<') else {
        return (Value::Anything, text.trim().to_string());
    };
    let Some(close) = text[open..].find('>').map(|i| open + i) else {
        return (Value::Anything, text.trim().to_string());
    };
    let inner = &text[open + 1..close];
    let rest = format!(
        "{} {}",
        text[..open].trim_end(),
        text[close + 1..].trim_start()
    );
    (header_type(inner, unknown), rest.trim().to_string())
}

/// `(default: x)`, `(optional)`, `(Optional, default: x)` anywhere in a
/// description.
fn take_optional(text: &str) -> (bool, Option<String>, String) {
    let mut optional = false;
    let mut default = None;
    let mut desc = text.to_string();
    while let Some(open) = desc
        .to_ascii_lowercase()
        .find("(optional")
        .or_else(|| desc.to_ascii_lowercase().find("(default"))
    {
        let mut depth = 0;
        let mut close = desc.len();
        for (i, c) in desc[open..].char_indices() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = open + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        let inner = desc[open + 1..close.min(desc.len())].to_string();
        optional = true;
        if let Some(at) = inner.to_ascii_lowercase().find("default") {
            let value = inner[at + "default".len()..]
                .trim_start_matches([':', ' ', '='])
                .trim();
            if !value.is_empty() {
                default = Some(value.to_string());
            }
        }
        let end = (close + 1).min(desc.len());
        desc = format!("{} {}", desc[..open].trim_end(), desc[end..].trim_start());
    }
    (
        optional,
        default,
        desc.trim().trim_end_matches(['-', ',']).trim().to_string(),
    )
}

/// A header type: `OBJECT`, `ARRAY of STRINGs`, `STRING or OBJECT`,
/// `OBJECT|GROUP`, `NUMBER, BOOL`.
#[must_use]
pub fn header_type(source: &str, unknown: &mut Vec<String>) -> Value {
    let lower = source.trim().to_ascii_lowercase();
    let parts: Vec<&str> = lower
        .split(['|', ',', '/'])
        .flat_map(|p| p.split(" or "))
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    let values: Vec<Value> = parts.iter().map(|p| single_type(p, unknown)).collect();
    match values.len() {
        0 => Value::Anything,
        1 => values.into_iter().next().unwrap_or(Value::Anything),
        _ => {
            if values.contains(&Value::Anything) {
                return Value::Anything;
            }
            Value::OneOf(
                values
                    .into_iter()
                    .map(|typ| OneOfValue {
                        typ,
                        desc: None,
                        since: None,
                    })
                    .collect(),
            )
        }
    }
}

fn single_type(part: &str, unknown: &mut Vec<String>) -> Value {
    if let Some(inner) = part.strip_prefix("array of ") {
        let inner = inner.trim_end_matches('s').trim();
        let value = match inner {
            "" | "any" | "anything" | "array" | "arrays" => {
                if inner.starts_with("array") {
                    Value::ArrayUnsized {
                        value: Box::new(Value::Anything),
                    }
                } else {
                    Value::Anything
                }
            }
            other => single_type(other, unknown),
        };
        return Value::ArrayUnsized {
            value: Box::new(value),
        };
    }
    let compact: String = part.chars().filter(char::is_ascii_alphanumeric).collect();
    match compact.as_str() {
        "any" | "anything" | "type" | "mixed" | "variable" | "value" | "unused" | "optional" => {
            Value::Anything
        }
        "array" | "arrays" | "hash" | "cbahash" => Value::ArrayUnsized {
            value: Box::new(Value::Anything),
        },
        "bool" | "boolean" | "bools" => Value::Boolean,
        "number" | "numbers" | "scalar" | "integer" | "int" | "float" => Value::Number,
        "string" | "strings" | "marker" | "text" | "classname" => Value::String,
        "object" | "objects" | "unit" | "vehicle" | "logic" | "trigger" | "player" => Value::Object,
        "code" | "function" => Value::Code,
        "hashmap" => Value::HashMapUnknown,
        "nil" | "nothing" | "none" => Value::Nothing,
        "structuredtext" => Value::StructuredText,
        "pos" | "position" => Value::Position,
        "positionasl" | "posasl" => Value::Position3dASL,
        "positionatl" | "posatl" => Value::Position3dATL,
        "positionagl" | "posagl" => Value::Position3dAGL,
        "namespace" | "anynamespacetype" => Value::Namespace,
        other => super::types::simple(other).unwrap_or_else(|| {
            unknown.push(part.to_string());
            Value::Anything
        }),
    }
}

/// `Vehicle config` -> `vehicleConfig`: a name for an argument the code
/// doesn't name (it reads `_this select 0`), from the start of its
/// description.
fn name_from_description(desc: &str) -> Option<String> {
    // stop at a connecting word: "Unit that does it" -> unit, "Vehicle to rearm" -> vehicle
    const STOP: &[&str] = &[
        "that", "which", "who", "to", "of", "or", "for", "in", "on", "with", "be", "is", "are",
        "if", "from", "by", "and", "as", "at", "when",
    ];
    let words: Vec<String> = desc
        .split(|c: char| !c.is_alphanumeric())
        .take_while(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .skip_while(|w| matches!(w.as_str(), "the" | "a" | "an"))
        .take_while(|w| !STOP.contains(&w.as_str()))
        .take(3)
        .collect();
    let first = words.first()?;
    if first.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut name = first.clone();
    for word in &words[1..] {
        let mut chars = word.chars();
        if let Some(c) = chars.next() {
            name.push(c.to_ascii_uppercase());
            name.push_str(chars.as_str());
        }
    }
    Some(name)
}

fn build(name: &str, header: &Header, params: &[(String, Option<String>)]) -> Function {
    let mut function = Function::new(header.name.clone().unwrap_or_else(|| name.to_string()));
    function.set_description(header.description.clone());
    function.set_examples(header.examples.clone());
    function.set_public(header.public.unwrap_or(false));

    // arguments: from the header, named by `params`; without a header
    // section, from `params` alone
    let repeated: Vec<bool> = header
        .arguments
        .as_ref()
        .map_or_default(|args| args.iter().map(|a| a.repeated).collect());
    let items: Vec<ParamItem> = header.arguments.as_ref().map_or_else(
        || {
            params
                .iter()
                .map(|(name, default)| {
                    ParamItem::new(
                        name.clone(),
                        None,
                        Value::Anything,
                        default.is_some(),
                        default.clone(),
                        None,
                    )
                })
                .collect()
        },
        |arguments| {
            arguments
                .iter()
                .enumerate()
                .map(|(i, arg)| {
                    let name = arg
                        .name
                        .clone()
                        .or_else(|| params.get(i).map(|(n, _)| n.clone()))
                        .or_else(|| name_from_description(&arg.desc))
                        .unwrap_or_else(|| format!("arg{i}"));
                    // the header says what is optional: a default in `params`
                    // is often only a fallback for bad input
                    let default = arg.default.clone().or_else(|| {
                        arg.optional
                            .then(|| params.get(i).and_then(|(_, d)| d.clone()))
                            .flatten()
                    });
                    ParamItem::new(
                        name,
                        (!arg.desc.is_empty()).then(|| arg.desc.clone()),
                        arg.typ.clone(),
                        arg.optional,
                        default,
                        None,
                    )
                })
                .collect()
        },
    );
    let (ret_type, ret_desc) = header.returns.clone().unwrap_or((Value::Anything, None));
    let ret = Return {
        typ: ret_type,
        desc: ret_desc,
    };
    let syntax = if items.is_empty() {
        Syntax::new(Call::Nular, ret, None, None, None, None, None)
    } else {
        // an `N:` argument repeats: `[message, arg1, arg2, ...]`
        let is_repeated = |i: usize| repeated.get(i).copied().unwrap_or(false);
        let call = Call::Unary(Arg::Array(
            items
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let arg = Arg::Item(p.name.clone());
                    if is_repeated(i) {
                        Arg::InfiniteItem(Box::new(arg))
                    } else {
                        arg
                    }
                })
                .collect(),
        ));
        let right = Param::Array(
            items
                .into_iter()
                .enumerate()
                .map(|(i, p)| {
                    if is_repeated(i) {
                        Param::Infinite(vec![Param::Item(p)])
                    } else {
                        Param::Item(p)
                    }
                })
                .collect(),
        );
        Syntax::new(call, ret, None, Some(right), None, None, None)
    };
    function.set_syntax(vec![syntax]);
    function
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACE: &str = r#"#include "..\script_component.hpp"
/*
 * Author: commy2
 * Add a condition that gets checked.
 * Second line.
 *
 * Arguments:
 * 0: The conditions id. <STRING>
 * 1: The condition to check <CODE> (default: {true})
 * 2: Position <ARRAY>
 *   0: X <NUMBER>
 *   1: Y <NUMBER>
 *
 * Return Value:
 * None
 *
 * Example:
 * ["ID", {true}] call ace_common_fnc_addCondition
 *
 * Public: Yes
 */

params ["_conditionName", ["_conditionFunc", {true}], "_pos"];
"#;

    const CBA: &str = r#"#include "script_component.hpp"
/* ----------------------------------------------------------------------------
Function: CBA_fnc_addPerFrameHandler

Description:
    Add a handler that will execute every frame.

Parameters:
    _function - The function you wish to execute. <CODE>
    _delay    - The amount of time in seconds. (optional, default: 0) <NUMBER>
    _args     - Parameters passed to the function. (optional) <ANY>

Passed Arguments:
    _this <ARRAY>
        0: _args   - Parameters passed by this function. <ANY>

Returns:
    _handle - A number representing the handle of the function. <NUMBER>

Examples:
    (begin example)
        _handle = [{}, 0] call CBA_fnc_addPerFrameHandler;
    (end)

Author:
    Nou & Jaynus
---------------------------------------------------------------------------- */

params [["_function", {}, [{}]], ["_delay", 0, [0]], ["_args", []]];
"#;

    fn params(function: &Function) -> Vec<ParamItem> {
        match function.syntax()[0].right() {
            Some(Param::Array(items)) => items
                .iter()
                .map(|p| match p {
                    Param::Item(item) => item.clone(),
                    _ => panic!("not an item"),
                })
                .collect(),
            _ => panic!("no arguments"),
        }
    }

    #[test]
    fn ace_style() {
        let (function, header) = parse("ace_common_fnc_addCondition", ACE).expect("parses");
        assert_eq!(header.unknown_types, [] as [std::string::String; 0]);
        assert_eq!(function.name(), "ace_common_fnc_addCondition");
        assert_eq!(
            function.description(),
            "Add a condition that gets checked.\nSecond line."
        );
        assert!(function.public());
        assert_eq!(
            function.examples(),
            ["[\"ID\", {true}] call ace_common_fnc_addCondition"]
        );
        let items = params(&function);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].name, "conditionName");
        assert_eq!(items[0].typ, Value::String);
        assert_eq!(items[1].default.as_deref(), Some("{true}"));
        assert!(items[1].optional);
        assert!(matches!(&items[2].typ, Value::ArraySized(e) if e.len() == 2));
        assert_eq!(function.syntax()[0].ret().typ, Value::Nothing);
    }

    #[test]
    fn cba_style() {
        let (function, _) = parse("cba_common_fnc_addPerFrameHandler", CBA).expect("parses");
        assert_eq!(function.name(), "CBA_fnc_addPerFrameHandler");
        assert!(function.public());
        let items = params(&function);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].name, "function");
        assert_eq!(items[0].typ, Value::Code);
        assert_eq!(items[1].default.as_deref(), Some("0"));
        assert!(items[2].optional);
        assert_eq!(function.syntax()[0].ret().typ, Value::Number);
        assert_eq!(
            function.examples(),
            ["_handle = [{}, 0] call CBA_fnc_addPerFrameHandler;"]
        );
    }

    #[test]
    fn types() {
        let mut unknown = Vec::new();
        assert_eq!(
            header_type("ARRAY of OBJECTs", &mut unknown),
            Value::ArrayUnsized {
                value: Box::new(Value::Object)
            }
        );
        assert!(
            matches!(header_type("STRING or OBJECT", &mut unknown), Value::OneOf(v) if v.len() == 2)
        );
        assert!(
            matches!(header_type("OBJECT|GROUP|ARRAY", &mut unknown), Value::OneOf(v) if v.len() == 3)
        );
        assert_eq!(header_type("BOOL", &mut unknown), Value::Boolean);
        assert_eq!(unknown, [] as [std::string::String; 0]);
    }
    /// An ACE-style header with these argument lines.
    fn ace(arguments: &str) -> String {
        let lines: String = arguments.lines().fold(String::new(), |mut out, l| {
            use std::fmt::Write;
            let _ = writeln!(out, " * {l}");
            out
        });
        format!(
            "/*\n * Author: x\n * Does a thing.\n *\n * Arguments:\n{lines} *\n * Return Value:\n * None\n *\n * Public: Yes\n */\n"
        )
    }

    fn right(function: &Function) -> Vec<Param> {
        match function.syntax()[0].right() {
            Some(Param::Array(items)) => items.clone(),
            other => panic!("not an array: {other:?}"),
        }
    }

    fn item(param: &Param) -> &ParamItem {
        match param {
            Param::Item(item) => item,
            Param::Infinite(inner) => match &inner[0] {
                Param::Item(item) => item,
                other => panic!("not an item: {other:?}"),
            },
            Param::Array(_) => panic!("not an item: {param:?}"),
        }
    }

    #[test]
    fn repeated_after_fixed() {
        // zen_common_fnc_showMessage: a format string, then any number of values
        let (function, header) = parse(
            "x_fnc_showMessage",
            &ace("0: Message <STRING>\nN: Anything <ANY> (default: nil)"),
        )
        .expect("parses");
        assert!(
            header.unknown_types.is_empty(),
            "{:?}",
            header.unknown_types
        );
        let params = right(&function);
        assert_eq!(params.len(), 2);
        assert_eq!(item(&params[0]).name, "message");
        assert_eq!(item(&params[0]).typ, Value::String);
        assert!(matches!(&params[1], Param::Infinite(_)), "{:?}", params[1]);
        assert_eq!(item(&params[1]).typ, Value::Anything);
        assert!(
            matches!(function.syntax()[0].call(), Call::Unary(Arg::Array(args)) if matches!(args[1], Arg::InfiniteItem(_)))
        );
    }

    #[test]
    fn only_repeated() {
        // zen_context_actions_fnc_repairVehicles: [object1, object2, ...]
        let (function, _) = parse("x_fnc_repair", &ace("N: Objects <OBJECT>")).expect("parses");
        let params = right(&function);
        assert_eq!(params.len(), 1);
        assert!(matches!(&params[0], Param::Infinite(_)));
        assert_eq!(item(&params[0]).typ, Value::Object);
    }

    #[test]
    fn nested_repeated_inline_shape() {
        // zen_attributes_fnc_gui_combo / gui_checkboxes: three levels, `N:` with an inline shape
        let (function, header) = parse(
            "x_fnc_combo",
            &ace("0: Control <CONTROL>\n1: Value Info <ARRAY>\n  0: Entries <ARRAY>\n    N: [Value <ANY>, Text <STRING>] <ARRAY>\n  1: Height <NUMBER>"),
        )
        .expect("parses");
        assert!(
            header.unknown_types.is_empty(),
            "{:?}",
            header.unknown_types
        );
        let params = right(&function);
        assert_eq!(params.len(), 2);
        let Value::ArraySized(info) = &item(&params[1]).typ else {
            panic!("not sized: {:?}", item(&params[1]).typ);
        };
        assert_eq!(info.len(), 2);
        assert_eq!(info[0].name, "entries");
        assert_eq!(info[1].typ, Value::Number);
        let Value::ArrayUnsized { value } = &info[0].typ else {
            panic!("not unsized: {:?}", info[0].typ);
        };
        let Value::ArraySized(entry) = value.as_ref() else {
            panic!("not sized: {value:?}");
        };
        assert_eq!(
            entry.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            ["value", "text"]
        );
        assert_eq!(entry[1].typ, Value::String);
    }

    #[test]
    fn typed_array_with_elements() {
        // ace_arsenal_fnc_addStat: `<ARRAY of ARRAYs>` described by its elements
        let (function, _) = parse(
            "x_fnc_addStat",
            &ace("0: Tabs <ARRAY of ARRAYs>\n- 0: Left tab indexes <ARRAY of NUMBERs>\n- 1: Right tab indexes <ARRAY of NUMBERs>"),
        )
        .expect("parses");
        let params = right(&function);
        assert!(matches!(&item(&params[0]).typ, Value::ArraySized(e) if e.len() == 2));
    }

    #[test]
    fn indented_header_with_name() {
        // TFAR: no ` * ` margin, everything indented, `Name:` gives the function
        let source = "/*\n  Name: TFAR_fnc_setVolume\n\n  Author: x\n    Sets the volume.\n\n  Arguments:\n    0: Mouse button (0,1) <NUMBER>\n    1: Long-range radio <BOOL>\n\n  Return Value:\n    None\n\n  Public: Yes\n*/\nparams [\"_button\", \"_isLr\"];\n";
        let (function, header) = parse("tfar_core_fnc_setVolume", source).expect("parses");
        assert_eq!(function.name(), "TFAR_fnc_setVolume");
        assert!(function.public());
        assert_eq!(function.description(), "Sets the volume.");
        assert_eq!(header.unknown_types, Vec::<String>::new());
        let params = right(&function);
        assert_eq!(item(&params[0]).typ, Value::Number);
        assert_eq!(item(&params[1]).typ, Value::Boolean);
        assert_eq!(function.syntax()[0].ret().typ, Value::Nothing);
    }

    #[test]
    fn bulleted_elements() {
        // ace_medical_fnc_addWound: `- 0:` lines at the same indent as their array
        let (function, _) = parse(
            "x_fnc_addWound",
            &ace("0: Unit <OBJECT>\n1: Wound <ARRAY>\n- 0: Type <STRING>\n- 1: Amount <NUMBER>"),
        )
        .expect("parses");
        let params = right(&function);
        assert_eq!(params.len(), 2);
        assert!(
            matches!(&item(&params[1]).typ, Value::ArraySized(e) if e.len() == 2 && e[1].typ == Value::Number)
        );
    }

    #[test]
    fn comma_paths() {
        // acre_sys_gsa_fnc_externalAntennaPFH: `0,0:` is element 0 of argument 0
        let (function, _) = parse(
            "x_fnc_pfh",
            &ace("0,0: Antenna <OBJECT>\n0,1: Radio ID <STRING>"),
        )
        .expect("parses");
        let params = right(&function);
        assert_eq!(params.len(), 1);
        assert!(
            matches!(&item(&params[0]).typ, Value::ArraySized(e) if e.len() == 2 && e[0].typ == Value::Object)
        );
    }

    #[test]
    fn cba_aligned_names_and_late_types() {
        // CBA_fnc_addItemContextMenuOption: names without ` - `, types on a later line
        let source = "/* ---\nFunction: CBA_fnc_x\n\nParameters:\n    _item          - Item <STRING>\n    _name          Shown name. <STRING, ARRAY>\n        0: _text   - Text <STRING>\n        1: _tip    - Tooltip <STRING>\n    _color         - Text color.\n                     (default: []) <ARRAY>\n\nReturns:\n    Nothing\n--- */\n";
        let (function, header) = parse("cba_x_fnc_x", source).expect("parses");
        assert!(
            header.unknown_types.is_empty(),
            "{:?}",
            header.unknown_types
        );
        let params = right(&function);
        assert_eq!(
            params
                .iter()
                .map(|p| item(p).name.as_str())
                .collect::<Vec<_>>(),
            ["item", "name", "color"]
        );
        assert!(
            matches!(&item(&params[1]).typ, Value::OneOf(o) if matches!(&o[1].typ, Value::ArraySized(e) if e.len() == 2))
        );
        let color = item(&params[2]);
        assert!(matches!(&color.typ, Value::ArrayUnsized { .. }));
        assert!(color.optional);
        assert_eq!(color.default.as_deref(), Some("[]"));
    }

    #[test]
    fn unrecognised_entry_is_reported() {
        let (_, header) =
            parse("x_fnc_x", &ace("0: Unit <OBJECT>\nX: Mystery <STRING>")).expect("parses");
        assert!(
            header
                .unknown_types
                .iter()
                .any(|u| u.contains("unrecognised argument line")),
            "{:?}",
            header.unknown_types
        );
    }

    #[test]
    fn names_from_descriptions() {
        assert_eq!(
            name_from_description("Unit that does the repair").as_deref(),
            Some("unit")
        );
        assert_eq!(
            name_from_description("The array of radios").as_deref(),
            Some("array")
        );
        assert_eq!(
            name_from_description("Selected hitpoint or index").as_deref(),
            Some("selectedHitpoint")
        );
    }
}
