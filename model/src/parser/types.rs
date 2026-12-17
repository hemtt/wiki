//! Parser for the type expressions used in parameter and return lines.
//!
//! The wiki writes types as links, combined with a small vocabulary:
//!
//! ```text
//! [[Number]]
//! [[Object]] or [[Group]]
//! [[Object]], [[Group]] or {{GVI|arma3|2.10|size= 0.75}} [[Location]]
//! [[Array]] of [[String]]s
//! [[Array]] of [[Object]]s and/or [[Position]]s
//! [[Object]] or [[Array]] of [[Object]]s
//! [[Array]] format [[Position#PositionAGL|PositionAGL]]
//! [[Array]] with [x, y]
//! [[Number]] in range 0..1
//! ```
//!
//! [`parse_prefix`] reads the longest type expression at the start of a line
//! and returns the rest, which is the free-text description.
//!
//! "[[Array]] of" takes every alternative that follows it
//! (`[[Array]] of [[Object]]s or [[Group]]s` is an array whose items are
//! objects or groups) until another `[[Array]] of`, which starts a sibling
//! alternative (`[[Array]] of [[String]]s or [[Array]] of [[Number]]s`).

use crate::{Arg, ArraySizedElement, Call, OneOfValue, Since, Value};

type Parsed<'a> = Result<Option<(Value, &'a str)>, String>;

/// Parse the type expression at the start of `source`.
///
/// Returns `Ok(None)` if `source` does not start with a type, and an error if
/// it does but names a type that isn't known.
///
/// # Errors
/// If a linked type is not a known type.
pub fn parse_prefix(source: &str) -> Parsed<'_> {
    let Some((alternatives, rest)) = parse_alternatives(source, false)? else {
        return Ok(None);
    };
    Ok(Some((combine(alternatives), rest)))
}

/// Like [`parse_prefix`], but a leading `{{GVI|...}}` is returned separately
/// instead of wrapping the type in a one-item `OneOf`.
///
/// # Errors
/// If a linked type is not a known type.
pub fn parse_prefix_with_since(source: &str) -> Result<Option<WithSince<'_>>, String> {
    let (since, rest) = parse_since(source);
    Ok(parse_prefix(rest)?.map(|(value, rest)| (value, since, rest)))
}

/// Parse a string that should be exactly one type expression.
///
/// # Errors
/// If it isn't a type, names an unknown type, or has text after the type.
pub fn parse_exact(source: &str) -> Result<Value, String> {
    let (value, rest) =
        parse_prefix(source)?.ok_or_else(|| format!("Not a type: '{}'", source.trim()))?;
    let rest = rest
        .trim()
        .trim_matches(|c: char| c == ':' || c == '.' || c == ',');
    if rest.trim().is_empty() {
        Ok(value)
    } else {
        Err(format!("Unexpected text after type: '{}'", rest.trim()))
    }
}

fn combine(mut alternatives: Vec<(Value, Option<Since>)>) -> Value {
    if alternatives.len() == 1 && alternatives[0].1.is_none() {
        return alternatives.remove(0).0;
    }
    Value::OneOf(
        alternatives
            .into_iter()
            .map(|(typ, since)| OneOfValue {
                typ,
                desc: None,
                since,
            })
            .collect(),
    )
}

const SEPARATORS: &[&str] = &[
    ", or ",
    ", and/or ",
    ",or ",
    " or ",
    " and/or ",
    ", ",
    " and ",
];

type Alternatives<'a> = Result<Option<(Vec<(Value, Option<Since>)>, &'a str)>, String>;

fn parse_alternatives(source: &str, in_array_of: bool) -> Alternatives<'_> {
    let mut alternatives = Vec::new();
    let mut rest = source;
    loop {
        let (since, after_since) = parse_since(rest);
        let Some((value, after)) = parse_term(after_since)? else {
            break;
        };
        alternatives.push((value, since));
        rest = after;

        // Look for a separator followed by another type.
        let trimmed = rest.trim_start_matches(' ');
        let Some(after_sep) = SEPARATORS.iter().find_map(|sep| {
            trimmed
                .strip_prefix(sep.trim_start())
                .filter(|_| sep.starts_with(' ') || sep.starts_with(','))
        }) else {
            break;
        };
        let (_, next) = parse_since(after_sep);
        if !starts_term(next) {
            break;
        }
        // In "[[Array]] of A or [[Array]] of B", the second "[[Array]] of"
        // is a sibling of the first array, not an item type of it.
        if in_array_of && starts_array_of(next) {
            break;
        }
        rest = after_sep;
    }
    if alternatives.is_empty() {
        return Ok(None);
    }
    Ok(Some((alternatives, rest)))
}

fn parse_since(source: &str) -> (Option<Since>, &str) {
    let trimmed = source.trim_start();
    let Some(inner) = trimmed.strip_prefix("{{GVI|") else {
        return (None, source);
    };
    let Some(end) = inner.find("}}") else {
        return (None, source);
    };
    let mut parts = inner[..end].split('|');
    let (Some(game), Some(version)) = (parts.next(), parts.next()) else {
        return (None, source);
    };
    let mut since = Since::default();
    if since.set_from_wiki(game.trim(), version.trim()).is_err() {
        return (None, source);
    }
    (Some(since), &inner[end + 2..])
}

fn strip_bold(source: &str) -> &str {
    let trimmed = source.trim_start();
    trimmed.strip_prefix("'''").unwrap_or(trimmed)
}

fn starts_term(source: &str) -> bool {
    strip_bold(source).starts_with("[[")
}

fn starts_array_of(source: &str) -> bool {
    let s = strip_bold(source);
    s.get(..9)
        .is_some_and(|p| p.eq_ignore_ascii_case("[[array]]"))
        && s[9..]
            .trim_start_matches('s')
            .trim_start()
            .starts_with("of ")
}

/// A single linked type, with its suffixes (`s`, `of ...`, `in range ...`).
fn parse_term(source: &str) -> Parsed<'_> {
    let s = strip_bold(source);
    let Some(inner) = s.strip_prefix("[[") else {
        return Ok(None);
    };
    let Some(end) = inner.find("]]") else {
        return Ok(None);
    };
    let link = &inner[..end];
    let mut rest = &inner[end + 2..];
    // plural: [[Object]]s
    if rest.starts_with('s') && !rest[1..].starts_with(|c: char| c.is_alphanumeric()) {
        rest = &rest[1..];
    }
    rest = rest.strip_prefix("'''").unwrap_or(rest);
    let (target, text) = link.split_once('|').unwrap_or((link, link));
    let target_name = normalize(target);

    if target_name == "array" && matches!(normalize(text).as_str(), "array" | "arrays") {
        return parse_array(rest).map(Some);
    }
    if target_name == "number" {
        return Ok(Some(parse_number(rest)));
    }
    if target_name == "treeviewpath" {
        // "[[Tree View Path]] of [[Number]]s" restates what a path is
        let after = rest.trim_start();
        if let Some(of) = after.strip_prefix("of [[Number]]s") {
            return Ok(Some((Value::TreeViewPath, of)));
        }
    }
    let value = lookup(target, text)?;
    Ok(Some((value, rest)))
}

fn parse_array(rest: &str) -> Result<(Value, &str), String> {
    let after = rest.trim_start();
    if let Some(of) = after.strip_prefix("of ") {
        if let Some((alternatives, rest)) = parse_alternatives(of, true)? {
            return Ok((
                Value::ArrayUnsized {
                    value: Box::new(combine(alternatives)),
                },
                rest,
            ));
        }
        return Ok((anything_array(), rest));
    }
    // "[[Array]] format [[Position#PositionAGL|PositionAGL]]", "[[Array]] (in format [[position]])"
    for prefix in ["format ", "in format ", "(in format "] {
        if let Some(format) = after.strip_prefix(prefix)
            && starts_term(format)
            && let Some((value, rest)) = parse_term(format)?
            && is_array_type(&value)
        {
            let rest = if prefix.starts_with('(') {
                rest.strip_prefix(')').unwrap_or(rest)
            } else {
                rest
            };
            return Ok((value, rest));
        }
    }
    // "[[Array]] in [[Date]] format"
    if let Some(link) = after.strip_prefix("in ")
        && starts_term(link)
        && let Some((value, rest)) = parse_term(link)?
        && is_array_type(&value)
        && let Some(rest) = rest.strip_prefix(" format")
    {
        return Ok((value, rest));
    }
    // "[[Array]] with [a, b]", "[[Array]] format [a, b]", "[[Array]] in format [a, b]",
    // "[[Array]] to format [a, b]",
    // "[[Array]] - format [a, b]"
    for prefix in [
        "with [",
        "format [",
        "in format [",
        "to format [",
        "- format [",
        "- in format [",
    ] {
        if after.starts_with(prefix)
            && let Some((value, rest)) = sized_from_names(&after[prefix.len() - 1..])
        {
            return Ok((value, rest));
        }
    }
    // the type in the description: "[[Array]] - [[Unit Loadout Array]]",
    // "[[Array]] - in format [[Vector3D]]": an array type, linked
    if let Some(desc) = after.strip_prefix("- ") {
        let link = ["in format ", "format ", ""]
            .iter()
            .find_map(|p| desc.strip_prefix(p).filter(|d| d.starts_with("[[")));
        // "[[Position]] [[Object]] or [[Group]]": several types, not this one
        if let Some(link) = link
            && let Ok(Some((value, tail))) = parse_term(link)
            && is_array_type(&value)
            && !tail.trim_start().starts_with("[[")
            && !tail.trim_start().starts_with("or ")
            && !tail.trim_start().starts_with(',')
        {
            return Ok((value, after));
        }
    }
    // the shape in the description: "[[Array]] - [silencer, optics, bipod]",
    // "[[Array]] - position in format [x, y, z] ...": the type takes the
    // shape, the description keeps its text
    if let Some(desc) = after.strip_prefix("- ") {
        let desc = skip_optional(desc);
        let bracket = if desc.starts_with('[') {
            Some(0)
        } else {
            desc.find("format [")
                .filter(|&at| at <= 40 && !desc[..at].contains(['[', '.', ',', '(']))
                .map(|at| at + "format ".len())
        };
        // "[x,y,z] or [0,0] if ...": more than one shape, keep it loose
        if let Some(at) = bracket
            && let Some((value, tail)) = sized_from_names(&desc[at..])
            && !tail.trim_start().trim_start_matches(',').trim_start().starts_with("or [")
            // "[] if ...": an empty array says nothing about the shape
            && !matches!(&value, Value::ArraySized(elements) if elements.is_empty())
        {
            return Ok((value, after));
        }
    }
    // the element type in the description: "[[Array]] - array of [[Number]]s",
    // "[[Array]] - found mines as array of [[Object]]s", "[[Array]] - of [[Config]]s"
    if let Some(desc) = after.strip_prefix("- ") {
        let desc = skip_optional(desc);
        let lower = desc.to_ascii_lowercase();
        let at = if lower.starts_with("of [[") {
            Some(0)
        } else {
            lower
                .find("array of [[")
                .filter(|&at| at <= 40 && !desc[..at].contains(['[', '.', ',', '(', ':']))
                .map(|at| at + "array ".len())
        };
        if let Some(at) = at
            && let Ok(Some((alternatives, tail))) =
                parse_alternatives(&desc[at + "of ".len()..], true)
            && !tail.trim_start().starts_with(['[', ','])
            && !tail.trim_start().starts_with("or ")
            && !tail.trim_start().starts_with("and ")
        {
            return Ok((
                Value::ArrayUnsized {
                    value: Box::new(combine(alternatives)),
                },
                after,
            ));
        }
    }
    Ok((anything_array(), rest))
}

/// The description after a leading "(Optional, default []) " note.
fn skip_optional(desc: &str) -> &str {
    desc.strip_prefix("(Optional")
        .and_then(|d| d.split_once(") "))
        .map_or(desc, |(_, d)| d)
}

fn anything_array() -> Value {
    Value::ArrayUnsized {
        value: Box::new(Value::Anything),
    }
}

/// `[a, b, [c, d]]` names the items of an array without their types.
fn sized_from_names(bracketed: &str) -> Option<(Value, &str)> {
    // find the matching close bracket
    let mut depth = 0usize;
    let mut end = None;
    for (i, c) in bracketed.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    end = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end?;
    let inner = &bracketed[..=end];
    // Only plain names: anything wiki-ish means this is prose, not a list.
    // "[area1, area2, area3... areaN]": a list, not a fixed shape ("[a, b, ...]"
    // repeats, see value_from_names)
    if inner.contains("{{")
        || inner.contains("[[")
        || inner.contains('"')
        || inner.contains(':')
        || inner.split(',').any(|name| {
            let name = name.trim_matches(|c: char| c.is_whitespace() || c == '[' || c == ']');
            (name.contains("...") || name.contains('…')) && name.chars().any(char::is_alphanumeric)
        })
    {
        return None;
    }
    let arg = Call::parse_params(inner)?;
    Some((value_from_names(&arg), &bracketed[end + 1..]))
}

pub(crate) fn value_from_names(arg: &Arg) -> Value {
    match arg {
        Arg::Item(_) => Value::Anything,
        // [item1, item2, ...]: the array itself repeats
        Arg::Array(items)
            if items.len() == 1
                && matches!(items[0], Arg::InfiniteItem(_) | Arg::InfiniteFlat(_)) =>
        {
            value_from_names(&items[0])
        }
        Arg::Array(items) => Value::ArraySized(
            items
                .iter()
                .map(|item| ArraySizedElement {
                    name: match item {
                        Arg::Item(name) => name.clone(),
                        _ => String::new(),
                    },
                    typ: value_from_names(item),
                    optional: false,
                    default: None,
                    desc: None,
                    since: None,
                })
                .collect(),
        ),
        Arg::InfiniteItem(item) => Value::ArrayUnsized {
            value: Box::new(value_from_names(item)),
        },
        Arg::InfiniteFlat(items) => Value::ArrayUnsized {
            value: Box::new(value_from_names(&Arg::Array(items.clone()))),
        },
    }
}

/// Types that are arrays of a known shape (what a bare `[[Array]]` can be).
const fn is_array_type(value: &Value) -> bool {
    matches!(
        value,
        Value::Position
            | Value::Position2d
            | Value::Position3d
            | Value::Position3dASL
            | Value::Position3dASLW
            | Value::Position3dATL
            | Value::Position3dAGL
            | Value::Position3dAGLS
            | Value::Position3dRelative
            | Value::Position3dWorld
            | Value::Vector2d
            | Value::Vector3d
            | Value::ArrayColorRgb
            | Value::ArrayColorRgba
            | Value::ArrayDate
            | Value::UnitLoadoutArray
            | Value::ParticleArray
            | Value::TurretPath
            | Value::Waypoint
    )
}

/// A type, the version it was added in, and the text after it.
pub type WithSince<'a> = (Value, Option<Since>, &'a str);

/// `[[Number]]`, optionally followed by `in range a..b` or `in a..b range`.
fn parse_number(rest: &str) -> (Value, &str) {
    let after = rest.trim_start();
    let (range, tail) = if let Some(r) = after.strip_prefix("in range ") {
        let r = r.trim_start();
        // the range ends at the first space not next to ".."
        let end = r
            .char_indices()
            .find(|&(i, c)| c == ' ' && !r[..i].ends_with("..") && !r[i + 1..].starts_with(".."))
            .map_or(r.len(), |(i, _)| i);
        (&r[..end], &r[end..])
    } else if let Some(r) = after.strip_prefix("in ")
        && let Some((range, tail)) = r.split_once(" range")
        && range.contains("..")
    {
        (range, tail)
    } else {
        return (Value::Number, rest);
    };
    let Some((start, end)) = range.split_once("..") else {
        return (Value::Number, rest);
    };
    let parse = |s: &str| -> Result<f32, String> {
        s.trim()
            .trim_start_matches('+')
            .parse::<f32>()
            .map_err(|e| format!("Invalid number range '{range}': {e}"))
    };
    let (Ok(start), Ok(end)) = (parse(start), parse(end)) else {
        // e.g. "in range 0..x": a range we can't express
        return (Value::Number, rest);
    };
    #[allow(clippy::cast_possible_truncation)]
    (
        Value::NumberRange(start.floor() as i32, end.ceil() as i32),
        tail,
    )
}

/// Lowercase and drop spaces, underscores and punctuation.
fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric() || *c == '#')
        .flat_map(char::to_lowercase)
        .collect()
}

/// Find the type a link refers to, trying its anchor, text and target.
fn lookup(target: &str, text: &str) -> Result<Value, String> {
    let target_n = normalize(target);
    let mut candidates = Vec::new();
    // [[Position#PositionAGL|...]]: the anchor names the type
    if let Some((_, anchor)) = target_n.split_once('#')
        && anchor != "introduction"
    {
        candidates.push(anchor.to_string());
    }
    candidates.push(normalize(text));
    candidates.push(target_n.split('#').next().unwrap_or_default().to_string());
    for candidate in &candidates {
        if let Some(value) = simple(candidate) {
            return Ok(value);
        }
        // plural link text: [[Object|Objects]], [[Eden Entity|Eden Entities]]
        if let Some(value) = candidate
            .strip_suffix("ies")
            .map(|s| format!("{s}y"))
            .and_then(|s| simple(&s))
            .or_else(|| candidate.strip_suffix('s').and_then(simple))
        {
            return Ok(value);
        }
    }
    Err(format!("Unknown simple type: {}", text.trim()))
}

/// The type for a normalized name (see [`normalize`]).
#[must_use]
pub fn simple(name: &str) -> Option<Value> {
    Some(match name {
        "anything" => Value::Anything,
        // the wiki's "Array of Eden Entities" page: an array, not a type of its own
        "arrayofedenentities" => Value::ArrayUnsized {
            value: Box::new(Value::EdenEntity),
        },
        "emptyarray" | "arrayemptyarray" => Value::ArrayEmpty,
        "boolean" | "bool" => Value::Boolean,
        "code" => Value::Code,
        "config" => Value::Config,
        "control" => Value::Control,
        "diaryrecord" => Value::DiaryRecord,
        "display" => Value::Display,
        "edenentity" => Value::EdenEntity,
        "edenid" => Value::EdenID,
        "exceptionhandle" | "exceptionhandling" | "exceptiontype" => Value::ExceptionHandle,
        "fortype" => Value::ForType,
        "group" => Value::Group,
        "hashmap" => Value::HashMapUnknown,
        "hashmapkey" => Value::HashMapKey,
        "iftype" => Value::IfType,
        "location" => Value::Location,
        "namespace" => Value::Namespace,
        "netobject" => Value::NetObject,
        "nothing" | "nil" => Value::Nothing,
        "number" | "scalar" | "nan" => Value::Number,
        "object" | "logic" => Value::Object,
        "scripthandle" => Value::ScriptHandle,
        "side" => Value::Side,
        // [[netId]] links the command; its result is the string id.
        // An Editor Object is a string such as "_unit_1".
        "string" | "netid" | "editorobject" => Value::String,
        "structuredtext" => Value::StructuredText,
        "switchtype" => Value::SwitchType,
        "task" => Value::Task,
        "teammember" => Value::TeamMember,
        "path" | "treeviewpath" => Value::TreeViewPath,
        "date" => Value::ArrayDate,
        "colorrgb" | "colourrgb" => Value::ArrayColorRgb,
        "colorrgba" | "colourrgba" => Value::ArrayColorRgba,
        "turretpath" => Value::TurretPath,
        "unitloadoutarray" => Value::UnitLoadoutArray,
        "position" => Value::Position,
        "position2d" => Value::Position2d,
        "position3d" => Value::Position3d,
        "positionasl" => Value::Position3dASL,
        "positionaslw" => Value::Position3dASLW,
        "positionworld" => Value::Position3dWorld,
        "positionatl" => Value::Position3dATL,
        "positionagl" => Value::Position3dAGL,
        "positionagls" => Value::Position3dAGLS,
        "positionrelative" => Value::Position3dRelative,
        "vector2d" => Value::Vector2d,
        "vector3d" => Value::Vector3d,
        "waypoint" => Value::Waypoint,
        "whiletype" => Value::WhileType,
        "withtype" => Value::WithType,
        "particlearray" => Value::ParticleArray,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_of(values: Vec<Value>) -> Value {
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

    fn array(value: Value) -> Value {
        Value::ArrayUnsized {
            value: Box::new(value),
        }
    }

    fn prefix(source: &str) -> (Value, &str) {
        parse_prefix(source).expect("parses").expect("is a type")
    }

    #[test]
    fn simple_types() {
        assert_eq!(parse_exact("[[Number]]"), Ok(Value::Number));
        assert_eq!(parse_exact("  [[String]]  "), Ok(Value::String));
        assert_eq!(parse_exact("'''[[String]]'''"), Ok(Value::String));
        assert_eq!(
            parse_exact("[[Position#PositionAGL|PositionAGL]]"),
            Ok(Value::Position3dAGL)
        );
        assert_eq!(
            parse_exact("[[Position#Introduction|Position3D]]"),
            Ok(Value::Position3d)
        );
        assert_eq!(
            parse_exact("[[Color|Color (RGBA)]]"),
            Ok(Value::ArrayColorRgba)
        );
        assert_eq!(parse_exact("[[Objects]]"), Ok(Value::Object));
        assert!(parse_exact("[[UnknownType]]").is_err());
    }

    #[test]
    fn alternatives() {
        assert_eq!(
            parse_exact("[[Number]] or [[String]]"),
            Ok(one_of(vec![Value::Number, Value::String]))
        );
        assert_eq!(
            parse_exact("[[Number]], [[Boolean]], or [[String]]"),
            Ok(one_of(vec![Value::Number, Value::Boolean, Value::String]))
        );
        assert_eq!(
            parse_exact(
                "[[Object]], [[Position#PositionAGL|PositionAGL]] or [[Position#Introduction|Position2D]]"
            ),
            Ok(one_of(vec![
                Value::Object,
                Value::Position3dAGL,
                Value::Position2d
            ]))
        );
    }

    #[test]
    fn object_or_array_of_objects() {
        // doArtilleryFire
        let (value, rest) = prefix(
            "[[Object]] or [[Array]] of [[Object]]s - if an array is given, only its first element is used",
        );
        assert_eq!(value, one_of(vec![Value::Object, array(Value::Object)]));
        assert_eq!(
            rest,
            " - if an array is given, only its first element is used"
        );
    }

    #[test]
    fn array_of() {
        assert_eq!(
            parse_exact("[[Array]] of [[Number]]s"),
            Ok(array(Value::Number))
        );
        assert_eq!(
            parse_exact("[[Array]] of [[Object]]s or [[Group]]s"),
            Ok(array(one_of(vec![Value::Object, Value::Group])))
        );
        assert_eq!(
            parse_exact("[[Array]] of [[Object]]s and/or [[Position]]s"),
            Ok(array(one_of(vec![Value::Object, Value::Position])))
        );
        assert_eq!(
            parse_exact("[[Array]] of [[Array]] of [[Number]]s"),
            Ok(array(array(Value::Number)))
        );
        assert_eq!(
            parse_exact("[[String]] or [[Array]] of [[Number]]s"),
            Ok(one_of(vec![Value::String, array(Value::Number)]))
        );
        assert_eq!(
            parse_exact("[[Array]] of [[String]]s, or [[Array]] of [[Array]] of [[String]]s"),
            Ok(one_of(vec![
                array(Value::String),
                array(array(Value::String))
            ]))
        );
        assert_eq!(parse_exact("[[Array]]"), Ok(array(Value::Anything)));
    }

    #[test]
    fn since() {
        assert_eq!(
            parse_exact("[[Object]] or {{GVI|arma3|2.12|size= 0.75}} [[Group]]"),
            Ok(Value::OneOf(vec![
                OneOfValue {
                    typ: Value::Object,
                    desc: None,
                    since: None
                },
                OneOfValue {
                    typ: Value::Group,
                    desc: None,
                    since: Some(Since::arma3("2.12"))
                },
            ]))
        );
    }

    #[test]
    fn shape_in_description() {
        let (value, rest) = prefix("[[Array]] - [silencer, optics, bipod]");
        assert!(matches!(value, Value::ArraySized(ref e) if e.len() == 3));
        assert_eq!(rest.trim_start(), "- [silencer, optics, bipod]");
        let (value, _) = prefix("[[Array]] - position in format [x, y, z] of the object");
        assert!(matches!(value, Value::ArraySized(ref e) if e.len() == 3));
        // two possible shapes: stays an array of anything
        let (value, _) = prefix("[[Array]] - position in format [x,y,z] or [0,0] if not found");
        assert!(matches!(value, Value::ArrayUnsized { .. }));
        let (value, _) = prefix("[[Array]] - [] if entity is null, otherwise [a, b]");
        assert!(matches!(value, Value::ArrayUnsized { .. }));
    }

    #[test]
    fn type_link_in_description() {
        assert_eq!(
            prefix("[[Array]] - [[Unit Loadout Array]]").0,
            Value::UnitLoadoutArray
        );
        assert_eq!(
            prefix("[[Array]] - in format [[Vector3D]]").0,
            Value::Vector3d
        );
        // not an array type: stays an array
        assert!(matches!(
            prefix("[[Array]] - [[Object]]s to check").0,
            Value::ArrayUnsized { .. }
        ));
        assert!(matches!(
            prefix("[[Array]] - [[Position]] [[Object]] or [[Group]]").0,
            Value::ArrayUnsized { .. }
        ));
    }

    #[test]
    fn element_type_in_description() {
        let of = |v: Value| Value::ArrayUnsized { value: Box::new(v) };
        assert_eq!(
            prefix("[[Array]] - found mines as array of [[Object]]s").0,
            of(Value::Object)
        );
        assert_eq!(prefix("[[Array]] - of [[Config]]s").0, of(Value::Config));
        assert_eq!(
            prefix("[[Array]] - (Optional, default []) array of [[String]]s that define").0,
            of(Value::String)
        );
        assert_eq!(prefix("[[Array]] in [[Date]] format").0, Value::ArrayDate);
        assert_eq!(
            prefix("[[Array of Eden Entities]]").0,
            of(Value::EdenEntity)
        );
        assert_eq!(
            prefix("[[Array]] (in format [[position]])").0,
            Value::Position
        );
        // a later sentence, not the element type: stays loose
        assert_eq!(
            prefix("[[Array]] - the result. Each element is an array of [[Number]]s").0,
            of(Value::Anything)
        );
    }

    #[test]
    fn ranges() {
        assert_eq!(
            parse_exact("[[Number]] in range -1..+1"),
            Ok(Value::NumberRange(-1, 1))
        );
        assert_eq!(
            parse_exact("[[Number]] in range 0..10"),
            Ok(Value::NumberRange(0, 10))
        );
        assert_eq!(
            parse_exact("[[Number]] in range 0.1 .. 120"),
            Ok(Value::NumberRange(0, 120))
        );
        let (value, rest) = prefix("[[Number]] in range 0..1 - the value");
        assert_eq!(value, Value::NumberRange(0, 1));
        assert_eq!(rest, " - the value");
    }

    #[test]
    fn array_format() {
        assert_eq!(
            parse_exact("[[Array]] format [[Position#PositionAGL|PositionAGL]]"),
            Ok(Value::Position3dAGL)
        );
        let (value, rest) = prefix("[[Array]] with [x, y] - the size");
        assert_eq!(
            value,
            Value::ArraySized(vec![
                ArraySizedElement {
                    name: "x".into(),
                    typ: Value::Anything,
                    optional: false,
                    default: None,
                    desc: None,
                    since: None
                },
                ArraySizedElement {
                    name: "y".into(),
                    typ: Value::Anything,
                    optional: false,
                    default: None,
                    desc: None,
                    since: None
                },
            ])
        );
        assert_eq!(rest, " - the size");
    }

    #[test]
    fn description_follows() {
        let (value, rest) = prefix("[[Object]] helicopter or VTOL");
        assert_eq!(value, Value::Object);
        assert_eq!(rest, " helicopter or VTOL");
        let (value, rest) = prefix("[[Number]] or [[String]] mode of operation");
        assert_eq!(value, one_of(vec![Value::Number, Value::String]));
        assert_eq!(rest, " mode of operation");
    }
}
