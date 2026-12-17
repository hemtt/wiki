use super::helpers::{
    extract_number_enum_value, extract_string_enum_value_with_desc, split_optional, try_optional,
};
use crate::{Call, NumberEnumValue, OneOfValue, Param, ParamItem, StringEnumValue, Value};

/// Try parsing a simple line parameter
/// name: [[Type]] - Description
pub fn try_simple_line(source: &str) -> Result<Option<ParamItem>, String> {
    if source.contains('\n') {
        return Ok(None);
    }
    let (since, source) = if source.starts_with("{{") {
        super::super::extract_since(source)?
    } else {
        (None, source)
    };
    let Some((name_part, type_and_description)) = source.split_once(": ") else {
        return Ok(None);
    };

    let (typ, desc) = type_and_description_of(type_and_description);
    let name = name_part.trim().to_string();
    let (default, optional, desc) = desc.map_or((None, false, None), |desc| split_optional(&desc));
    Ok(Some(ParamItem {
        name,
        desc,
        typ,
        optional,
        default,
        since,
    }))
}

/// Split `[[Type]] - description` (or `[[Type]] description`) into the type
/// and the description. Unknown types become [`Value::Unknown`].
pub fn type_and_description_of(source: &str) -> (Value, Option<String>) {
    let clean = |rest: &str| {
        let rest = rest.trim().trim_start_matches(['-', ':', ',', ';']).trim();
        (!rest.is_empty()).then(|| rest.to_string())
    };
    match crate::parser::types::parse_prefix(source) {
        Ok(Some((value, rest))) => (value, clean(rest)),
        Ok(None) => (
            Value::Unknown(format!("Not a type: '{}'", source.trim())),
            None,
        ),
        Err(e) => (
            Value::Unknown(e),
            source.split_once(" - ").and_then(|(_, d)| clean(d)),
        ),
    }
}

pub fn try_array_with(source: &str) -> Result<Option<ParamItem>, String> {
    if !source.contains('\n') {
        return Ok(None);
    }

    let Some((name_part, type_and_description)) = source.split_once(": ") else {
        return Ok(None);
    };

    let mut lines = type_and_description.lines();
    let first_line = lines.next().expect("first line").trim();
    // "[[Array]] of [[Array]]s of [[Array]]s with [a, b]": the shape, nested
    let mut wrap_arrays = 0usize;
    let mut first_line = first_line.to_string();
    while let Some(inner) = first_line.strip_prefix("[[Array]] of ") {
        first_line = inner
            .trim()
            .replacen("[[Array]]s of ", "[[Array]] of ", 1)
            .replacen("[[Array]]s with ", "[[Array]] with ", 1);
        wrap_arrays += 1;
    }
    if !first_line.starts_with("[[Array]] with ") {
        return Ok(None);
    }
    let (args, desc) = if first_line.contains(" - ") {
        let Some((params_part, description_part)) = first_line.split_once(" - ") else {
            return Err(format!("Invalid array with line: '{first_line}'"));
        };
        (
            params_part.trim_start_matches("[[Array]] with").trim(),
            Some(description_part.trim().to_string()),
        )
    } else {
        (first_line.trim_start_matches("[[Array]] with").trim(), None)
    };
    let Some(arg) = Call::parse_params(args) else {
        return Err(format!("Failed to parse array with parameters: '{args}'"));
    };
    let mut params = Vec::new();
    let mut in_columns = false;
    let lines_vec: Vec<&str> = lines.collect();
    let mut i = 0;

    // depth inside other templates ({{Feature|informative|...}}): their
    // bullets are notes, not elements
    let mut note_depth = 0usize;
    while i < lines_vec.len() {
        let line = lines_vec[i].trim();

        if note_depth > 0 || (line.starts_with("{{") && !line.starts_with("{{Columns|")) {
            let opens = line.matches("{{").count();
            let closes = line.matches("}}").count();
            note_depth = (note_depth + opens).saturating_sub(closes);
            i += 1;
            continue;
        }

        // Handle {{Columns|...| opening
        if line.contains("{{Columns|") {
            in_columns = true;
            i += 1;
            continue;
        }

        // Handle }} closing
        if line == "}}" {
            if !in_columns {
                return Err("Unexpected closing '}}' without matching '{{Columns|'".to_string());
            }
            in_columns = false;
            i += 1;
            continue;
        }

        // Parse parameter lines (starting with *)
        if line.starts_with('*') && !line.starts_with("**") {
            let line_stripped = line.trim_start_matches('*').trim();
            // an index before the name: "9 - name: [[Type]] - description"
            let line_stripped = line_stripped
                .split_once(" - ")
                .filter(|(index, _)| {
                    !index.trim().is_empty() && index.trim().chars().all(|c| c.is_ascii_digit())
                })
                .map_or(line_stripped, |(_, rest)| rest.trim());

            // Check if this is a nested array_with pattern
            if line_stripped.contains("[[Array]] with") {
                // "{{GVI|arma3|2.20}} name: [[Array]] with [a, b]": the version
                // belongs to the element, not its name
                let (since, line_stripped) = if line_stripped.starts_with("{{GVI|") {
                    super::super::extract_since(line_stripped)
                        .map_or((None, line_stripped), |(since, rest)| (since, rest.trim()))
                } else {
                    (None, line_stripped)
                };
                // Collect this line and all following ** lines
                let mut nested_source = line_stripped.to_string();
                let mut nested_i = i + 1;

                while nested_i < lines_vec.len() {
                    let next_line = lines_vec[nested_i].trim();
                    if next_line.starts_with("**") {
                        nested_source.push('\n');
                        // Convert ** to * for nested parsing
                        nested_source.push('*');
                        nested_source.push_str(next_line.trim_start_matches("**").trim());
                        nested_i += 1;
                    } else {
                        break;
                    }
                }

                i = nested_i;

                // Try to parse as array_with, or as a type with an array option
                // ("[[Position]] or [[Array]] with [a, b]") typed by the lines below
                if let Some(mut item) = try_array_with(&nested_source)
                    .ok()
                    .flatten()
                    .or_else(|| typed_array_option(&nested_source))
                {
                    if since.is_some() {
                        item.since = since;
                    }
                    params.push(item);
                } else {
                    return Err(format!(
                        "Failed to parse nested array with element line: '{line_stripped}'"
                    ));
                }
            } else {
                // Regular simple line
                let line_str = line_stripped.to_string();
                // its "**" lines: "** "TOP" - ..." values of an enum
                let mut values = Vec::new();
                let mut next = i + 1;
                while let Some(line) = lines_vec.get(next).map(|l| l.trim())
                    && let Some(value) = line.strip_prefix("**")
                {
                    values.push(format!("* {}", value.trim()));
                    next += 1;
                }
                let with_values = (!values.is_empty())
                    .then(|| format!("{line_str}\n{}", values.join("\n")))
                    .and_then(|source| {
                        try_string_enum(&source)
                            .ok()
                            .flatten()
                            .or_else(|| try_number_enum(&source).ok().flatten())
                    });
                if let Ok(Some(mut item)) = try_simple_line(&line_str) {
                    // the line keeps its name, version and default; the values
                    // make its type an enum
                    if let Some(values) = with_values
                        && matches!(
                            (&item.typ, &values.typ),
                            (Value::String, Value::StringEnum(_))
                                | (Value::Number, Value::NumberEnum(_))
                        )
                    {
                        item.typ = values.typ;
                    }
                    params.push(item);
                } else {
                    return Err(format!(
                        "Failed to parse array with element line: '{line_str}'"
                    ));
                }
                i = next;
            }
        } else {
            // plain prose after the element list ends it; what follows is
            // notes. (Indented ":" lines and tables continue an element.)
            if !params.is_empty() && line.starts_with(|c: char| c.is_alphanumeric()) {
                break;
            }
            i += 1;
        }
    }
    let (default, optional, desc) = desc.map_or((None, false, None), |desc| {
        if let Some((default, desc)) = try_optional(&desc) {
            (default, true, Some(desc))
        } else {
            (None, false, Some(desc))
        }
    });
    let param = Param::build_from_arg(&arg, &params);
    Ok(Some(ParamItem {
        name: name_part.trim().to_string(),
        typ: match param {
            Ok(param) => (0..wrap_arrays).fold(param.as_value(), |value, _| Value::ArrayUnsized {
                value: Box::new(value),
            }),
            Err(e) => Value::Unknown(e),
        },
        desc,
        default,
        optional,
        since: None,
    }))
}

/// Try parsing a number enum parameter
/// Format: name: [[Number]] - description (optional : at end)
/// * 0 - enum value 0
/// * 1 - enum value 1
///
/// Every bullet must be a number: a list with values missing would say that
/// valid values are not.
#[allow(
    clippy::unnecessary_wraps,
    reason = "tried in turn with the other parsers, which can fail"
)]
pub fn try_number_enum(source: &str) -> Result<Option<ParamItem>, String> {
    if !source.contains('\n') {
        return Ok(None);
    }

    let Some((name_part, type_and_description)) = source.split_once(": ") else {
        return Ok(None);
    };

    let mut lines = type_and_description.lines();
    let first_line = lines.next().unwrap_or("").trim();

    // Check if it's a number enum format: [[Number]] - description:
    if !first_line.starts_with("[[Number]]") {
        return Ok(None);
    }

    // Split on " - " to get description
    let Some((_, desc_part)) = first_line.split_once(" - ") else {
        return Ok(None);
    };

    let (default, optional, desc) = split_optional(desc_part.trim().trim_end_matches(':'));

    // Parse enum values from remaining lines (skip empty lines)
    let mut enum_values = Vec::new();
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('*') && !line.starts_with("**") {
            let line_content = line.trim_start_matches('*').trim();

            let (since, line_content) = if line_content.starts_with("{{GVI|") {
                super::super::extract_since(line_content).unwrap_or((None, line_content))
            } else {
                (None, line_content)
            };
            let Some((value, desc)) = extract_number_enum_value(line_content) else {
                return Ok(None);
            };
            enum_values.push(NumberEnumValue { value, desc, since });
        }
    }

    if enum_values.is_empty() {
        return Ok(None);
    }

    Ok(Some(ParamItem {
        name: name_part.trim().to_string(),
        typ: Value::NumberEnum(enum_values),
        desc,
        default,
        optional,
        since: None,
    }))
}

/// Try parsing a string enum parameter: a `[[String]]` whose description
/// ends by introducing a list of the values it can be.
///
/// ```text
/// name: [[String]] - (Optional, default "ICON") the shape, can be one of:
/// {{Columns|2|
/// * {{hl|"ICON"}}
/// * {{GVI|arma3|1.60|size= 0.75}} {{hl|"POLYLINE"}} - hand drawn
/// }}
/// ```
///
/// Every bullet must be a quoted value, with nothing but `{{Columns}}`, table
/// markup and blank lines between them, and the introduction must not say the values are
/// only examples: otherwise the values may not be the whole set.
#[allow(
    clippy::unnecessary_wraps,
    reason = "tried in turn with the other parsers, which can fail"
)]
pub fn try_string_enum(source: &str) -> Result<Option<ParamItem>, String> {
    let Some((name_part, type_and_description)) = source.split_once(": ") else {
        return Ok(None);
    };
    let Some((first_line, list)) = type_and_description.split_once('\n') else {
        return Ok(None);
    };
    let Some(rest) = first_line.trim().strip_prefix("[[String]]") else {
        return Ok(None);
    };
    let rest = rest.trim();
    let intro = if rest.is_empty() {
        ""
    } else if let Some(intro) = rest.strip_prefix("- ") {
        intro.trim()
    } else {
        return Ok(None);
    };
    let lower = intro.to_lowercase();
    if !intro.is_empty()
        && !intro.ends_with(':')
        && !INTRODUCTIONS
            .iter()
            .any(|i| ends_with_ignore_case(intro, i))
    {
        return Ok(None);
    }
    if is_open(&lower) {
        return Ok(None);
    }

    let mut enum_values = Vec::new();
    let mut notes = Vec::new();
    for line in list.lines().map(str::trim) {
        // layout: columns, or a table of the values by game version
        if line.is_empty()
            || line.starts_with("{{Columns|")
            || line == "}}"
            || line.starts_with("{{{!}}")
            || line.starts_with("{{!}}")
            || line.starts_with('!')
        {
            continue;
        }
        let Some(item) = line.strip_prefix('*').filter(|i| !i.starts_with('*')) else {
            if enum_values.is_empty() {
                return Ok(None);
            }
            // a note after the list, unless it adds to it
            if adds_values(&line.to_lowercase()) {
                return Ok(None);
            }
            notes.push(line);
            continue;
        };
        if !notes.is_empty() {
            return Ok(None);
        }
        let item = item.trim();
        let (since, item) = if item.starts_with("{{GVI|") {
            // only Arma 3 versions are read: skip the marker of another game
            super::super::extract_since(item).unwrap_or_else(|_| {
                (
                    None,
                    item.split_once("}}").map_or(item, |(_, rest)| rest.trim()),
                )
            })
        } else {
            (None, item)
        };
        // `''"onEachFrame" - internal''`: in italics
        let item = item
            .strip_prefix("''")
            .filter(|i| i.starts_with('"'))
            .map_or(item, |i| i.strip_suffix("''").unwrap_or(i));
        // `{{sic|"Agresive"}}`: spelt as the game spells it
        let unwrapped;
        let item = match item.strip_prefix("{{sic|").and_then(|i| i.split_once("}}")) {
            Some((value, rest)) => {
                unwrapped = format!("{value}{rest}");
                unwrapped.as_str()
            }
            None => item,
        };
        let Some((value, desc)) = extract_string_enum_value_with_desc(item) else {
            return Ok(None);
        };
        // a value listed again (in another column of a table by game version)
        if enum_values
            .iter()
            .all(|v: &StringEnumValue| v.value != value)
        {
            enum_values.push(StringEnumValue { value, desc, since });
        }
    }
    if enum_values.is_empty() {
        return Ok(None);
    }

    let (default, optional, desc) = match try_optional(intro) {
        Some((default, desc)) => (default, true, desc),
        None => (None, false, intro.to_string()),
    };
    Ok(Some(ParamItem {
        name: name_part.trim().to_string(),
        typ: Value::StringEnum(enum_values),
        desc: enum_introduction(&desc)
            .into_iter()
            .chain(notes.into_iter().map(ToString::to_string))
            .reduce(|desc, note| format!("{desc}\n{note}")),
        default,
        optional,
        since: None,
    }))
}

/// A description without the words that introduce its list of values:
/// `the shape, can be one of:` is `the shape`.
fn enum_introduction(desc: &str) -> Option<String> {
    let mut desc = desc.trim().trim_end_matches(':').trim_end().to_string();
    while let Some(intro) = INTRODUCTIONS
        .iter()
        .find(|intro| ends_with_ignore_case(&desc, intro))
    {
        desc.truncate(desc.len() - intro.len());
        desc = desc
            .trim_end_matches([':', '.', ',', ';', '-', ' '])
            .to_string();
    }
    (!desc.is_empty()).then_some(desc)
}

/// Whether (lower case) text says the listed values are not all of them.
fn is_open(lower: &str) -> bool {
    [
        "example", "e.g", "such as", "custom", "other", "class", "invalid",
    ]
    .iter()
    .any(|open| lower.contains(open))
}

/// Whether (lower case) text after a list of values adds to it: as
/// [`is_open`], or it refers elsewhere for the values, or other values fall
/// back to one of them.
fn adds_values(lower: &str) -> bool {
    is_open(lower)
        || [
            "possible values",
            "can return",
            "see ",
            "fallback",
            "default to",
            "defaults to",
        ]
        .iter()
        .any(|more| lower.contains(more))
}

fn ends_with_ignore_case(text: &str, suffix: &str) -> bool {
    text.len() >= suffix.len()
        && text.is_char_boundary(text.len() - suffix.len())
        && text[text.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

/// The words that introduce a list of values, at the end of a description.
const INTRODUCTIONS: &[&str] = &[
    "can be one of the following",
    "can be one of",
    "one of the following",
    "may be one of",
    "one of",
    "can be return",
    "can return",
    "can be",
    "possible values are",
    "available sub-skills are",
    "with values",
];

/// Try parsing a simple line with extra description lines
pub fn try_simple_line_with_extra_description(source: &str) -> Result<Option<ParamItem>, String> {
    if !source.contains('\n') {
        return Ok(None);
    }

    let mut lines = source.lines();
    let Some(first_line_raw) = lines.next() else {
        return Ok(None);
    };

    let first_line = first_line_raw.trim();

    // Handle empty first lines
    if first_line.is_empty() {
        let first_line = match lines.next() {
            Some(line) => line.trim(),
            None => return Ok(None),
        };
        // Recursive call with non-empty first line
        let remaining = format!("{}\n{}", first_line, lines.collect::<Vec<_>>().join("\n"));
        return try_simple_line_with_extra_description(&remaining);
    }

    // Try to parse the first line as a simple parameter line
    let Some(mut param_item) = try_simple_line(first_line)? else {
        return Ok(None);
    };

    // Collect extra description lines (those starting with *)
    let mut extra_desc = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.starts_with('*') {
            extra_desc.push(trimmed.to_string());
        }
    }

    // If we found extra description lines, append them to the description
    if !extra_desc.is_empty() {
        let extra_text = extra_desc.join("\n");
        if let Some(ref mut desc) = param_item.desc {
            desc.push('\n');
            desc.push_str(&extra_text);
        } else {
            param_item.desc = Some(extra_text);
        }
    }

    Ok(Some(param_item))
}

/// Try parsing a multiple type enum parameter (`OneOf` with enums)
/// Format: name: [[Type1]] or [[Type2]] - description:
/// * value1 / value2 - description
pub fn try_multiple_type_enum(source: &str) -> Result<Option<ParamItem>, String> {
    if !source.contains('\n') {
        return Ok(None);
    }

    let Some((name_part, type_and_description)) = source.split_once(": ") else {
        return Ok(None);
    };

    let lines = type_and_description.lines().collect::<Vec<_>>();
    if lines.is_empty() {
        return Ok(None);
    }

    let first_line = lines[0].trim();

    // Check if it contains "or" for OneOf types
    if !first_line.contains(" or ") {
        return Ok(None);
    }

    // Parse types - e.g., [[Number]] or [[String]]
    let Some((types_part, desc_part)) = first_line.split_once(" - ") else {
        return Ok(None);
    };

    // Extract the description
    let (default, optional, desc) = split_optional(desc_part.trim().trim_end_matches(':'));

    // Parse types to determine what we're dealing with
    let type_strings: Vec<&str> = types_part.split(" or ").map(str::trim).collect();
    if type_strings.len() != 2 {
        return Ok(None);
    }

    let type1_str = type_strings[0];
    let type2_str = type_strings[1];

    // Parse the first type - may have version info like {{GVI|arma3|2.04|...}} [[Number]]
    let (type1_since, type1_clean) = if type1_str.starts_with("{{") {
        match super::super::extract_since(type1_str) {
            Ok((since, rest)) => (since, rest.trim()),
            Err(_) => (None, type1_str),
        }
    } else {
        (None, type1_str)
    };

    let (type2_since, type2_clean) = if type2_str.starts_with("{{") {
        match super::super::extract_since(type2_str) {
            Ok((since, rest)) => (since, rest.trim()),
            Err(_) => (None, type2_str),
        }
    } else {
        (None, type2_str)
    };

    // Try to parse the types
    let type1_val = Value::parse_or_unknown(type1_clean, 0)?;
    let type2_val = Value::parse_or_unknown(type2_clean, 0)?;

    // Collect entries from remaining lines
    let mut entries: Vec<(Option<String>, Option<String>, Option<String>)> = Vec::new(); // (val1, val2, description)
    let mut raw_line_contents: Vec<String> = Vec::new();
    let mut original_lines: Vec<String> = Vec::new(); // Keep original lines as they appear

    for line in &lines[1..] {
        let line_str = line.to_string();
        original_lines.push(line_str);

        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('*') && !line.starts_with("**") {
            let line_content = line.trim_start_matches('*').trim().replace("&nbsp;", " ");
            let line_content = line_content.trim();
            raw_line_contents.push(line_content.to_string());

            // Extract version info if present
            let (_, content_for_value) = if line_content.starts_with("{{GVI|") {
                match super::super::extract_since(line_content) {
                    Ok((since, rest)) => (since, rest.trim()),
                    Err(_) => (None, line_content),
                }
            } else {
                (None, line_content)
            };

            // Split on " - " or " = " to separate values from description
            let (values_part, desc_part) = content_for_value
                .find(" - ")
                .or_else(|| content_for_value.find(" = "))
                .map_or((content_for_value, None), |pos| {
                    (
                        &content_for_value[..pos],
                        Some(&content_for_value[pos + 3..]),
                    )
                });

            let desc = desc_part.map(|d| d.trim().to_string());

            // Try to split on "/" to get both values
            if let Some(idx) = values_part.find('/') {
                let value1 = values_part[..idx].trim().to_string();
                let value2 = values_part[idx + 1..].trim().to_string();
                entries.push((Some(value1), Some(value2), desc));
            } else {
                // No separator, just one value (could be for plain types or cases without pairs)
                entries.push((Some(values_part.trim().to_string()), None, desc));
            }
        }
    }

    if entries.is_empty() && raw_line_contents.is_empty() {
        // If both types are plain and there are no additional lines, we still need to match
        // Let this fall through or return None based on whether we want plain OneOf parsing
        // For now, if there are no entries at all, this parser doesn't apply
        return Ok(None);
    }

    // Determine how to create the OneOf based on type combinations
    let mut one_of_values: Vec<OneOfValue> = Vec::new();

    // Check if type1 is a plain type (like Boolean, String, etc.)
    // vs an enumerable type (Number can be both depending on context)
    // We treat Boolean, String, Code, Object, etc. as plain types
    let type1_is_plain = matches!(
        type1_val,
        Value::Boolean
            | Value::String
            | Value::Code
            | Value::Object
            | Value::Config
            | Value::Control
            | Value::Display
            | Value::Location
            | Value::Side
            | Value::Group
            | Value::DiaryRecord
    );

    if type1_is_plain {
        // First type is plain (e.g., Boolean, String), check if we have valid enum entries

        // The values are an enum if some are whole numbers, unless another is
        // a number the enum can't hold: it would look like an invalid value
        let numbers = || entries.iter().filter_map(|(val1, _, _)| val1.as_deref());
        let only_description = type2_val != Value::Number
            || !numbers().any(|v| v.parse::<i32>().is_ok())
            || numbers().any(|v| v.parse::<i32>().is_err() && v.parse::<f64>().is_ok());

        if only_description {
            // No numeric enum values found - all remaining lines are just additional description

            // Add plain types with no descriptions
            one_of_values.push(OneOfValue {
                typ: type1_val,
                desc: None,
                since: type1_since,
            });

            one_of_values.push(OneOfValue {
                typ: Value::parse_or_unknown(type2_clean, 0)?,
                desc: None,
                since: type2_since,
            });

            // All remaining lines are additional description - preserve original format
            if !original_lines.is_empty() {
                let extra_text = original_lines.join("\n");
                let combined_desc = match desc {
                    Some(desc) => format!("{desc}\n{extra_text}"),
                    None => extra_text,
                };
                return Ok(Some(ParamItem {
                    name: name_part.trim().to_string(),
                    typ: Value::OneOf(one_of_values),
                    desc: Some(combined_desc),
                    default,
                    optional,
                    since: None,
                }));
            }
        } else {
            // We have numeric enum values - reconstruct them as description for type1
            let enum_desc = raw_line_contents.join("\n");
            one_of_values.push(OneOfValue {
                typ: type1_val,
                desc: Some(enum_desc),
                since: type1_since,
            });

            // Parse numeric values for type2
            let mut enum_values: Vec<NumberEnumValue> = Vec::new();
            for (val1, _, desc) in &entries {
                if let Some(val_str) = val1
                    && let Ok(num) = val_str.parse::<i32>()
                {
                    enum_values.push(NumberEnumValue {
                        value: num,
                        desc: desc.clone(),
                        since: None,
                    });
                }
            }
            one_of_values.push(OneOfValue {
                typ: Value::NumberEnum(enum_values),
                desc: None,
                since: type2_since,
            });
        }
    } else if type1_val != Value::Number || type2_val != Value::String {
        // the pairs below are `number / string`
        return Ok(None);
    } else {
        // Both types can have enums - create enums for both

        // Parse first type as enum (numeric)
        let mut enum1_values: Vec<NumberEnumValue> = Vec::new();
        for (val1, _, desc) in &entries {
            if let Some(val_str) = val1
                && let Ok(num) = val_str.parse::<i32>()
            {
                enum1_values.push(NumberEnumValue {
                    value: num,
                    desc: desc.clone(),
                    since: None,
                });
            }
        }

        // every bullet must be a `number / string` pair, or the enums would
        // miss values (or the whole second type)
        if enum1_values.len() != entries.len() || entries.iter().any(|(_, val2, _)| val2.is_none())
        {
            return Ok(None);
        }

        if !enum1_values.is_empty() {
            one_of_values.push(OneOfValue {
                typ: Value::NumberEnum(enum1_values),
                desc: None,
                since: type1_since,
            });
        }

        // Parse second type as enum (string)
        let mut enum2_values: Vec<StringEnumValue> = Vec::new();
        for (_, val2, desc) in &entries {
            if let Some(val_str) = val2 {
                // Clean up quoted strings
                let cleaned = if val_str.starts_with('"') && val_str.ends_with('"') {
                    val_str[1..val_str.len() - 1].to_string()
                } else {
                    val_str.clone()
                };
                enum2_values.push(StringEnumValue {
                    value: cleaned,
                    desc: desc.clone(),
                    since: None,
                });
            }
        }

        if !enum2_values.is_empty() {
            one_of_values.push(OneOfValue {
                typ: Value::StringEnum(enum2_values),
                desc: None,
                since: type2_since,
            });
        }
    }

    if one_of_values.is_empty() {
        return Ok(None);
    }

    Ok(Some(ParamItem {
        name: name_part.trim().to_string(),
        typ: Value::OneOf(one_of_values),
        desc,
        default,
        optional,
        since: None,
    }))
}

/// Try parsing a list of type alternatives, each with its own description:
///
/// ```text
/// name: [[Number]] or [[String]]      <- optional header: a type, or prose ending in "one of:"
/// * [[Number]] - layer number
/// * {{GVI|arma3|2.10}} [[String]] - layer name
/// ** more detail about the string
/// ```
///
/// A bullet `[[Array]] with [a, b]` followed by `** a: [[Type]]` lines is
/// parsed as that array.
pub fn try_typed_bullets(source: &str) -> Result<Option<ParamItem>, String> {
    use crate::parser::types::{parse_prefix, parse_prefix_with_since};
    let Some((name_part, body)) = source.split_once(':') else {
        return Ok(None);
    };
    let mut lines = body.lines();
    let header = lines.next().unwrap_or_default().trim();
    let mut header_types: Vec<Value> = Vec::new();
    let header_desc = if header.is_empty() {
        None
    } else if let Ok(Some((header_type, rest))) = parse_prefix(header) {
        // a bare type (the bullets repeat it, with descriptions)
        if !rest.trim().trim_end_matches(':').trim().is_empty() {
            return Ok(None);
        }
        header_types = match header_type {
            Value::OneOf(values) => values.into_iter().map(|v| v.typ).collect(),
            other => vec![other],
        };
        None
    } else if header
        .to_lowercase()
        .trim_end_matches(':')
        .trim_end()
        .ends_with("one of")
    {
        Some(header.trim_end_matches(':').trim().to_string())
    } else if header.starts_with('*') {
        // the first bullet is on the header line: "|r1=* [[Array]] ..."
        return try_typed_bullets(&format!(
            "{name_part}:\n{header}\n{}",
            lines.collect::<Vec<_>>().join("\n")
        ));
    } else {
        return Ok(None);
    };

    // (bullet text, nested detail lines)
    let mut bullets: Vec<(String, Vec<String>)> = Vec::new();
    for line in lines {
        let line = line.trim();
        if line.is_empty() || line.starts_with("{{Columns") || line == "}}" {
            continue;
        }
        if let Some(nested) = line.strip_prefix("**") {
            let Some(last) = bullets.last_mut() else {
                return Ok(None);
            };
            last.1.push(nested.trim().to_string());
        } else if let Some(bullet) = line.strip_prefix('*') {
            bullets.push((bullet.trim().to_string(), Vec::new()));
        } else {
            // prose between bullets: not this format
            return Ok(None);
        }
    }
    if bullets.is_empty() {
        return Ok(None);
    }

    let mut values = Vec::new();
    for (index, (bullet, nested)) in bullets.iter().enumerate() {
        let Ok(Some((value, since, rest))) = parse_prefix_with_since(bullet) else {
            return Ok(None);
        };
        // The header can be more precise than the bullet: "[[Array]] of
        // [[Object]]s" in the header, "* [[Array]] - ..." in the bullet.
        let value = match header_types.get(index) {
            Some(header) if header_types.len() == bullets.len() && is_vaguer(&value, header) => {
                header.clone()
            }
            _ => value,
        };
        // "[[Array]] with [a, b]" + "** a: [[Type]]" lines
        let value = if matches!(value, Value::ArraySized(_)) && !nested.is_empty() {
            // the [a, b] list after "[[Array]] with/format"
            let list = bullet
                .find("]]")
                .and_then(|i| bullet[i..].find('[').map(|j| i + j))
                .and_then(|start| balanced_brackets(&bullet[start..]));
            list.and_then(|list| {
                let inner = format!(
                    "x: [[Array]] with {list}\n{}",
                    nested
                        .iter()
                        // a deeper line (`***` in the page) stays one level under its element
                        .map(|n| if n.starts_with('*') {
                            format!("*{n}")
                        } else {
                            format!("* {n}")
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                );
                try_array_with(&inner).ok().flatten()
            })
            .map_or(value, |item| item.typ)
        } else {
            value
        };
        let mut desc = rest
            .trim()
            .trim_start_matches(['-', ':'])
            .trim()
            .to_string();
        for n in nested {
            if !desc.is_empty() {
                desc.push('\n');
            }
            desc.push_str("* ");
            desc.push_str(n);
        }
        let desc = (!desc.is_empty()).then_some(desc);
        // "* [[Object]] or [[NetObject]] - ...": both share the description
        match value {
            Value::OneOf(inner) => values.extend(inner.into_iter().map(|v| OneOfValue {
                typ: v.typ,
                desc: desc.clone(),
                since: v.since.or_else(|| since.clone()),
            })),
            value => values.push(OneOfValue {
                typ: value,
                desc,
                since,
            }),
        }
    }
    let (typ, desc) = if values.len() == 1 && values[0].since.is_none() {
        let only = values.remove(0);
        (only.typ, only.desc.or(header_desc))
    } else {
        (Value::OneOf(values), header_desc)
    };
    Ok(Some(ParamItem {
        name: name_part.trim().to_string(),
        typ,
        desc,
        default: None,
        optional: false,
        since: None,
    }))
}

/// The leading `[...]` of `source`, brackets balanced.
fn balanced_brackets(source: &str) -> Option<&str> {
    let mut depth = 0usize;
    for (i, c) in source.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(&source[..=i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether `a` says less than `b` about the same kind of value.
fn is_vaguer(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::ArrayUnsized { value }, Value::ArrayUnsized { .. } | Value::ArraySized(_)) => {
            **value == Value::Anything && a != b
        }
        _ => false,
    }
}

/// Try parsing a `OneOf` type parameter with explicit type descriptions
/// Format: name: [[Type1]] or [[Type2]] or ... :
/// * [[Type1]] - description1
/// * [[Type2]] - description2
pub fn try_oneof_types(source: &str) -> Result<Option<ParamItem>, String> {
    if !source.contains('\n') {
        return Ok(None);
    }

    let Some((name_part, type_and_description)) = source.split_once(": ") else {
        return Ok(None);
    };

    let lines = type_and_description.lines().collect::<Vec<_>>();
    if lines.is_empty() {
        return Ok(None);
    }

    let first_line = lines[0].trim();

    // Check if it matches the pattern: [[Type1]] or [[Type2]] ... :
    if !first_line.contains(" or ") || !first_line.ends_with(':') {
        return Ok(None);
    }
    // "[[Array]] of [[Object]]s or [[String]]s - areas, can be:": one type,
    // and the bullets are its elements
    if !matches!(
        crate::parser::types::parse_prefix(first_line),
        Ok(Some((Value::OneOf(_), _)))
    ) {
        return Ok(None);
    }

    // Collect the type-description pairs from bullet lines
    let mut type_descs: Vec<(String, Option<String>)> = Vec::new();

    for line in &lines[1..] {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('*') && !line.starts_with("**") {
            let line_content = line.trim_start_matches('*').trim();

            // Format: [[Type]] - description or just [[Type]]
            let (type_part, desc) = line_content
                .find(" - ")
                .map_or((line_content, None), |pos| {
                    (
                        &line_content[..pos],
                        Some(line_content[pos + 3..].trim().to_string()),
                    )
                });

            // every bullet must name a type, otherwise this is a description
            if !matches!(crate::parser::types::parse_prefix(type_part), Ok(Some(_))) {
                return Ok(None);
            }
            type_descs.push((type_part.trim().to_string(), desc));
        }
    }

    if type_descs.is_empty() {
        return Ok(None);
    }

    // Build OneOf values by parsing each type with its description
    let mut one_of_values: Vec<OneOfValue> = Vec::new();

    for (type_str, desc) in &type_descs {
        let typ = Value::parse_or_unknown(type_str, 0)?;
        one_of_values.push(OneOfValue {
            typ,
            desc: desc.clone(),
            since: None,
        });
    }

    if one_of_values.is_empty() {
        return Ok(None);
    }

    // Extract overall description from the bullet points
    // For complex types (containing " of "), include the type prefix
    let (default, optional) = crate::parser::types::parse_prefix(first_line)
        .ok()
        .flatten()
        .map_or((None, false), |(_, rest)| {
            let rest = rest.trim().trim_start_matches(['-', ':', ',']);
            let (default, optional, _) = split_optional(rest);
            (default, optional)
        });
    let overall_desc = if one_of_values.is_empty() {
        None
    } else {
        let mut desc_parts = Vec::new();
        for (type_str, desc) in &type_descs {
            let line = if type_str.contains(" of ") {
                // Complex type: include type prefix
                desc.as_ref()
                    .map_or_else(|| type_str.clone(), |d| format!("{type_str} - {d}"))
            } else {
                // Simple type: description only
                desc.clone().unwrap_or_else(|| type_str.clone())
            };
            desc_parts.push(line);
        }
        if desc_parts.is_empty() {
            None
        } else {
            Some(desc_parts.join("\n"))
        }
    };

    Ok(Some(ParamItem {
        name: name_part.trim().to_string(),
        typ: Value::OneOf(one_of_values),
        desc: overall_desc,
        default,
        optional,
        since: None,
    }))
}

/// `name: [[Position]] or [[Array]] with [a, b] - desc` followed by `* a: ...`
/// lines: the element's own type, with its array option typed by those lines.
pub fn typed_array_option(source: &str) -> Option<ParamItem> {
    let (first, rest) = source.split_once('\n')?;
    let mut item = try_simple_line(first).ok().flatten()?;
    let names = |value: &Value| match value {
        Value::ArraySized(elements) => {
            Some(elements.iter().map(|e| e.name.clone()).collect::<Vec<_>>())
        }
        _ => None,
    };
    let typed = |names: &[String]| {
        let inner = format!("x: [[Array]] with [{}]\n{rest}", names.join(", "));
        try_array_with(&inner).ok().flatten().map(|i| i.typ)
    };
    match &mut item.typ {
        Value::OneOf(options) => {
            let option = options
                .iter_mut()
                .find(|o| matches!(o.typ, Value::ArraySized(_)))?;
            option.typ = typed(&names(&option.typ)?)?;
        }
        value @ Value::ArraySized(_) => *value = typed(&names(value)?)?,
        _ => return None,
    }
    Some(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_try_simple_line() {
        let line = "speed: [[Number]] - The speed of the vehicle.";
        let result = try_simple_line(line).expect("Failed to parse simple line");
        let param_item = result.expect("Expected Some");
        assert_eq!(param_item.name, "speed");
        assert_eq!(
            param_item.desc.as_deref(),
            Some("The speed of the vehicle.")
        );
    }

    #[test]
    fn test_simple_line_with_range() {
        let line = "x: [[Number]] in range -1..+1 - any other value returns [[NaN]]";
        let result = try_simple_line(line).expect("Failed to parse simple line with range");
        let param_item = result.expect("Expected Some");
        assert_eq!(param_item.name, "x");
        assert_eq!(
            param_item.desc.as_deref(),
            Some("any other value returns [[NaN]]")
        );
    }

    #[test]
    fn test_number_enum() {
        let line = "return: [[Number]] - admin state of given client:
* 0 - client is not an admin
* 1 - client is admin that is [[Arma 3: Server Config File#Voted_In_Admin|voted in]]
* 2 - client is admin that is [[Arma 3: Server Config File#Logged_In_Admin|logged in]]";
        let result = try_number_enum(line).expect("Failed to parse number enum");
        let param_item = result.expect("Expected Some");
        assert_eq!(param_item.name, "return");
        assert_eq!(
            param_item.desc.as_deref(),
            Some("admin state of given client")
        );
        assert_eq!(
            param_item.typ,
            Value::NumberEnum(vec![
                NumberEnumValue {
                    value: 0,
                    desc: Some("client is not an admin".to_string()),
                    since: None,
                },
                NumberEnumValue {
                    value: 1,
                    desc: Some("client is admin that is voted in".to_string()),
                    since: None,
                },
                NumberEnumValue {
                    value: 2,
                    desc: Some("client is admin that is logged in".to_string()),
                    since: None,
                },
            ])
        );
    }

    #[test]
    fn test_string_enum() {
        let line = r#"shape: [[String]] - the shape, can be one of:
* {{hl|"ICON"}}
* {{hl|"RECTANGLE"}}
* {{hl|"ELLIPSE"}}
* {{GVI|arma3|1.60|size= 0.75}} {{hl|"POLYLINE"}}"#;
        let result = try_string_enum(line).expect("Failed to parse string enum");
        let param_item = result.expect("Expected Some");
        assert_eq!(param_item.name, "shape");
        assert_eq!(param_item.desc, Some("the shape".to_string()));
        assert_eq!(
            param_item.typ,
            Value::StringEnum(vec![
                StringEnumValue {
                    value: "ICON".to_string(),
                    desc: None,
                    since: None,
                },
                StringEnumValue {
                    value: "RECTANGLE".to_string(),
                    desc: None,
                    since: None,
                },
                StringEnumValue {
                    value: "ELLIPSE".to_string(),
                    desc: None,
                    since: None,
                },
                StringEnumValue {
                    value: "POLYLINE".to_string(),
                    desc: None,
                    since: Some(crate::Since::arma3("1.60")),
                },
            ])
        );
    }
}
