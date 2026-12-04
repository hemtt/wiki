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
    pub elements: Vec<Argument>,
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
    comment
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
        "function" => "function",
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

/// `0: description <TYPE> (default: x)`, `_name - description <TYPE>`, and
/// indented element lines under them.
fn arguments(body: &[String], unknown: &mut Vec<String>) -> Vec<Argument> {
    if is_none(body) {
        return Vec::new();
    }
    let entries: Vec<(usize, &str)> = body
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| (l.len() - l.trim_start().len(), l.trim()))
        .collect();
    let starts_entry = |text: &str| index_prefix(text).is_some() || cba_name(text).is_some();
    let top = entries
        .iter()
        .filter(|(_, t)| starts_entry(t))
        .map(|(i, _)| *i)
        .min()
        .unwrap_or(0);
    let mut args: Vec<Argument> = Vec::new();
    for (indent, text) in entries {
        if starts_entry(text) && indent == top {
            args.push(argument(text, unknown));
        } else if starts_entry(text) && indent > top && index_prefix(text).is_some() {
            if let Some(parent) = args.last_mut() {
                parent.elements.push(argument(text, unknown));
            }
        } else if let Some(last) = args.last_mut() {
            // a continuation of the description
            let target = if last.elements.is_empty() {
                last
            } else {
                last.elements.last_mut().expect("not empty")
            };
            if !target.desc.is_empty() {
                target.desc.push(' ');
            }
            target.desc.push_str(text);
        }
    }
    for arg in &mut args {
        if !arg.elements.is_empty() && is_plain_array(&arg.typ) {
            arg.typ = Value::ArraySized(
                arg.elements
                    .iter()
                    .enumerate()
                    .map(|(i, e)| ArraySizedElement {
                        name: e.name.clone().unwrap_or_else(|| format!("element{i}")),
                        typ: e.typ.clone(),
                        default: e.default.clone(),
                        desc: (!e.desc.is_empty()).then(|| e.desc.clone()),
                        since: None,
                    })
                    .collect(),
            );
        }
    }
    args
}

fn is_plain_array(value: &Value) -> bool {
    matches!(value, Value::ArrayUnsized { value } if **value == Value::Anything)
}

/// `0:` or `0 -` at the start of an argument line.
fn index_prefix(text: &str) -> Option<&str> {
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let rest = text[digits..].trim_start();
    rest.strip_prefix(':')
        .or_else(|| rest.strip_prefix(" -"))
        .or_else(|| rest.strip_prefix('-'))
        .map(str::trim_start)
}

/// `_name - description` (CBA).
fn cba_name(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('_')?;
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    let after = rest[end..].trim_start();
    let desc = after
        .strip_prefix('-')
        .or_else(|| after.strip_prefix(':'))?;
    Some((&rest[..end], desc.trim_start()))
}

fn argument(text: &str, unknown: &mut Vec<String>) -> Argument {
    let (name, rest) = match cba_name(text) {
        Some((name, rest)) => (Some(name.to_string()), rest),
        None => (None, index_prefix(text).unwrap_or(text)),
    };
    let (typ, without_type) = take_type(rest, unknown);
    let (optional, default, desc) = take_optional(&without_type);
    Argument {
        name,
        desc,
        typ,
        optional,
        default,
        elements: Vec::new(),
    }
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
        1 => values.into_iter().next().expect("one value"),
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
    let compact: String = part.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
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
        "positionasl" => Value::Position3dASL,
        "positionatl" => Value::Position3dATL,
        "positionagl" => Value::Position3dAGL,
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
    let words: Vec<String> = desc
        .split(|c: char| !c.is_alphanumeric())
        .take_while(|w| !w.is_empty())
        .take(3)
        .map(str::to_ascii_lowercase)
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
    let items: Vec<ParamItem> = match &header.arguments {
        Some(arguments) => arguments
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
            .collect(),
        None => params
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
            .collect(),
    };
    let (ret_type, ret_desc) = header.returns.clone().unwrap_or((Value::Anything, None));
    let ret = Return {
        typ: ret_type,
        desc: ret_desc,
    };
    let syntax = if items.is_empty() {
        Syntax::new(Call::Nular, ret, None, None, None, None, None)
    } else {
        let call = Call::Unary(Arg::Array(
            items.iter().map(|p| Arg::Item(p.name.clone())).collect(),
        ));
        let right = Param::Array(items.into_iter().map(Param::Item).collect());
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
        assert!(header.unknown_types.is_empty());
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
        assert!(unknown.is_empty());
    }
}
