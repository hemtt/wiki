use std::collections::HashMap;

use crate::{Call, Locality, OneOfValue, Param, ParamItem, Return, Since, Syntax, Value};

use super::{ParseError, block_type, debold};

impl Syntax {
    /// One `sN` line with its `p`, `r` and `since` blocks. `None` for a syntax
    /// that is skipped (an assignment form, or `see [[other]]`).
    /// Parameters the syntax line does not name are added to `errors`.
    ///
    /// # Errors
    /// If the call or a parameter can't be parsed.
    ///
    /// # Panics
    /// If a parameter parser reports errors alongside a result (a bug).
    pub fn parse(
        command: &str,
        source: &str,
        blocks: &mut std::iter::Peekable<std::vec::IntoIter<(&str, &str)>>,
        errors: &mut Vec<ParseError>,
    ) -> Result<Option<Self>, String> {
        let cleaned = clean_syntax_line(source);
        let (source, trailing) = split_trailing(&function_call(&cleaned).unwrap_or(cleaned));
        // `[[private]] _x = value`: the assignment forms of local/private are
        // language syntax, not command calls. Skip them, with their blocks.
        // `-` (or nothing): a function page whose syntax is not documented.
        let skip = remove_links(&source).contains(" = ")
            || see_other(&source).is_some()
            || matches!(source.trim(), "" | "-");
        let call = if skip {
            Call::Nular
        } else {
            Call::parse(&source)?
        };
        let mut params = HashMap::new();
        let mut ret = None;
        let mut since = None;
        let mut effect = None;
        let mut server_exec = None;
        while let Some((key, _)) = blocks.peek() {
            if !should_parse(block_type(key)) {
                break;
            }
            let _ = key;
            let (key, block) = blocks.next().expect("Expected block");
            if skip {
                continue;
            }
            match block_type(key) {
                // an unused placeholder left from the page template
                ("p", _, "") if matches!(block.trim(), "" | "-") => {}
                ("p", id, "") => {
                    if let Some(item) = same_type_as(block, &params) {
                        params.insert(id, item);
                        continue;
                    }
                    let block = type_table(block).unwrap_or_else(|| block.to_string());
                    let block = optional_in_name(&block).unwrap_or(block);
                    // `|p2= [[Object]] - desc`: no name; take the syntax line's
                    let block = nameless_param(&block, &call, id).unwrap_or(block);
                    let (item, parse_errs) =
                        ParamItem::parse(command, &debold(&remove_tables(&block)))?;
                    assert!(
                        parse_errs.is_empty(),
                        "Parameter parsing errors: {parse_errs:?}"
                    );
                    params.insert(id, item);
                }
                ("p", id, "since") => {
                    if let Some(param) = params.get_mut(&id) {
                        param.since_mut().set_from_psince(block)?;
                    } else {
                        return Err(format!("Found 'since' for unknown parameter p{id}"));
                    }
                }
                // a function page's undocumented return
                ("r", _, _) if matches!(block.trim(), "" | "-") => {
                    ret = Some(Return {
                        typ: crate::Value::Anything,
                        desc: None,
                    });
                }
                ("r", _, _) => {
                    ret = Some(parse_return(command, block)?);
                }
                ("s", _, "since") => {
                    if since.is_none() {
                        since = Some(Since::default());
                    }
                    since
                        .as_mut()
                        .map(|s| s.set_from_psince(block))
                        .transpose()?;
                }
                ("s", _, "effect") => {
                    effect = Some(Locality::parse(block)?);
                }
                ("s", _, "exec") => {
                    if block == "server" {
                        server_exec = Some(true);
                    }
                }
                _ => {
                    break;
                }
            }
        }
        if skip {
            return Ok(None);
        }
        if let Some(trailing) = &trailing {
            merge_trailing(&mut params, trailing)?;
        }
        // a function page whose syntax names arguments it doesn't document
        if params.is_empty() && command.contains("_fnc_") {
            for (i, name) in positional_names(&call).into_iter().enumerate() {
                params.insert(
                    i16::try_from(i + 1).unwrap_or(i16::MAX),
                    ParamItem::new(name, None, crate::Value::Anything, false, None, None),
                );
            }
        }
        // two `p` lines with the name the syntax uses: which one is meant?
        let call_names = call_names(&call);
        let mut seen: HashMap<&str, &crate::Value> = HashMap::new();
        for item in params.values() {
            if !call_names.contains(&item.name) {
                continue;
            }
            // `[unit, nil, nil, x]`: repeated placeholders of one type are fine
            if seen
                .insert(&item.name, &item.typ)
                .is_some_and(|typ| *typ != item.typ)
            {
                return Err(format!(
                    "Two p lines are named `{}`; each parameter needs its own name",
                    item.name
                ));
            }
        }
        let mut ids: Vec<&i16> = params.keys().collect();
        ids.sort();
        let param_pool = ids
            .into_iter()
            .map(|id| &params[id])
            .cloned()
            .map(literal_array_param)
            .collect::<Vec<ParamItem>>();
        let (right, left) = if call.is_nular() {
            (None, None)
        } else if call.is_unary() {
            (
                Some(Param::from_pool_and_call(&call, false, &param_pool)?),
                None,
            )
        } else {
            (
                Some(Param::from_pool_and_call(&call, false, &param_pool)?),
                Some(Param::from_pool_and_call(&call, true, &param_pool)?),
            )
        };
        errors.extend(
            unused_params(&param_pool, &[left.as_ref(), right.as_ref()])
                .map(|name| ParseError::UnusedParam(name.to_string())),
        );
        Ok(Some(Self {
            call,
            ret: match ret {
                Some(ret) => ret,
                // function pages often leave out the return line
                None if command.contains("_fnc_") => Return {
                    typ: crate::Value::Anything,
                    desc: None,
                },
                None => return Err(format!("Missing return type for command {command}")),
            },
            left,
            right,
            since,
            effect,
            server_exec,
        }))
    }
}

/// The documented parameters that are in neither side of the call. An array
/// documented as a whole (`[a, b]`) is not one of them: its elements are.
fn unused_params<'a>(
    pool: &'a [ParamItem],
    sides: &[Option<&Param>],
) -> impl Iterator<Item = &'a str> {
    let mut used = Vec::new();
    for side in sides.iter().copied().flatten() {
        side.collect_names(&mut used);
    }
    let used: Vec<String> = used.into_iter().map(ToString::to_string).collect();
    pool.iter()
        .map(|p| p.name.as_str())
        .filter(move |name| !name.starts_with('[') && !used.iter().any(|u| u == name))
}

/// An `rN` line's return type and description.
pub(crate) fn parse_return(command: &str, block: &str) -> Result<Return, String> {
    if matches!(block.trim(), "" | "-") {
        return Ok(Return {
            typ: crate::Value::Anything,
            desc: None,
        });
    }
    let (item, parse_errs) = ParamItem::parse(command, &debold(&format!("return: {block}")))?;
    assert!(
        parse_errs.is_empty(),
        "Return parsing errors: {parse_errs:?}"
    );
    Ok(Return {
        typ: item.typ,
        desc: item.desc,
    })
}

/// The call part of a syntax line: drops everything from a `<br>` on, and
/// any templates (`{{Feature|obsolete|...}}`).
fn clean_syntax_line(source: &str) -> String {
    let source = source
        .to_ascii_lowercase()
        .find("<br")
        .map_or(source, |i| &source[..i]);
    let mut out = String::with_capacity(source.len());
    let mut depth = 0usize;
    let mut chars = source.char_indices();
    while let Some((i, c)) = chars.next() {
        if source[i..].starts_with("{{") && !out.ends_with("[[") && !inside_link(&out) {
            depth += 1;
            chars.next();
            continue;
        }
        if depth > 0 && source[i..].starts_with("}}") {
            depth -= 1;
            chars.next();
            continue;
        }
        if depth == 0 {
            out.push(c);
        }
    }
    out.trim().to_string()
}

/// `|p2= [type,class]: [[Array]]` documents a whole array argument under its
/// literal. Name it by the literal's canonical text (see [`crate::Arg::to_text`])
/// and give it the element names.
fn literal_array_param(mut item: ParamItem) -> ParamItem {
    if !item.name.starts_with('[') {
        return item;
    }
    if let Some(arg) = Call::parse_params(&item.name) {
        item.name = arg.to_text();
        if matches!(&item.typ, crate::Value::ArrayUnsized { value } if **value == crate::Value::Anything)
        {
            item.typ = super::types::value_from_names(&arg);
        }
    }
    item
}

/// The operator pages (`a == b`, `a != b`) list the accepted types in a
/// table with an "Introduced in" row (or column) of version markers, each
/// spanning the "Possible Type" cells added in that version:
///
/// ```text
/// |p1= a:
/// {{{!}} class="wikitable"
/// ! Introduced in
/// ! colspan="5" {{!}} {{GVI|ofp|1.00}}
/// ...
/// ! Possible Type
/// {{!}} [[Number]]
/// ```
///
/// Rewrite such a block as a type list (`a: [[Number]], ... or {{GVI|..}} [[X]]`)
/// followed by whatever came after the table. Types from the first version
/// get no marker. The table itself is left alone on the wiki.
fn type_table(block: &str) -> Option<String> {
    let (name, rest) = block.split_once(':')?;
    let rest = rest.trim_start();
    let is_table_start = |l: &str| {
        let l = l.trim();
        l.starts_with("{|") || l.starts_with("{{{!}}") || l.starts_with("<table")
    };
    let is_table_end = |l: &str| {
        let l = l.trim();
        l.starts_with("|}") || l.starts_with("{{!}}}") || l.starts_with("</table")
    };
    let mut lines = rest.lines();
    if !lines.next().is_some_and(is_table_start) {
        return None;
    }
    let mut table = Vec::new();
    for line in lines.by_ref() {
        if is_table_end(line) {
            break;
        }
        table.push(line);
    }
    if !table.iter().any(|l| l.contains("Possible Type")) {
        return None;
    }
    let mut versions: Vec<(String, usize)> = Vec::new();
    let mut types: Vec<String> = Vec::new();
    for line in &table {
        if let Some(start) = line.find("{{GVI|") {
            let end = line[start..].find("}}")? + start;
            let span = ["colspan=\"", "rowspan=\""]
                .iter()
                .find_map(|attr| {
                    let at = line.find(attr)? + attr.len();
                    line[at..].split('"').next()?.parse().ok()
                })
                .unwrap_or(1);
            versions.push((line[start + 2..end].to_string(), span));
            // a `<td rowspan>` version cell can share its row with a type
            let after = strip_tags(&line[end + 2..]);
            if !after.is_empty() {
                types.push(after);
            }
            continue;
        }
        let trimmed = line.trim();
        if trimmed.starts_with('!') || trimmed.contains("<th") {
            continue;
        }
        if trimmed.contains("[[") {
            let mut rest = trimmed;
            while let Some(open) = rest.find("[[") {
                let close = rest[open..].find("]]")? + open;
                types.push(rest[open + 2..close].to_string());
                rest = &rest[close + 2..];
            }
        } else {
            let cell = strip_tags(trimmed);
            if !cell.is_empty() && !cell.starts_with("{{!}}") && !cell.starts_with('|') {
                types.push(cell);
            }
        }
    }
    if versions.iter().map(|(_, n)| n).sum::<usize>() != types.len() {
        return None;
    }
    let mut items = Vec::new();
    let mut types = types.into_iter();
    for (i, (gvi, span)) in versions.iter().enumerate() {
        for typ in types.by_ref().take(*span) {
            let typ = typ.split('|').next().unwrap_or(&typ).trim().to_string();
            items.push(if i == 0 {
                format!("[[{typ}]]")
            } else {
                format!("{{{{{gvi}|size= 0.75}}}} [[{typ}]]")
            });
        }
    }
    let final_item = items.pop()?;
    let list = if items.is_empty() {
        final_item
    } else {
        format!("{} or {final_item}", items.join(", "))
    };
    let after: Vec<&str> = lines.collect();
    Some(format!("{name}: {list}\n{}", after.join("\n")))
}

/// The text of a line of HTML table cells, without the tags.
fn strip_tags(line: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in line.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}

/// `|p2= b: identical to ''a''<nowiki/>'s type`: the same type as an earlier
/// parameter (`a != b`, `a == b`).
fn same_type_as(block: &str, params: &HashMap<i16, ParamItem>) -> Option<ParamItem> {
    let (name, rest) = block.split_once(':')?;
    let rest = rest.trim().strip_prefix("identical to ''")?;
    let (other, tail) = rest.split_once("''")?;
    if !tail.trim_end().ends_with("'s type") {
        return None;
    }
    let mut item = params.values().find(|p| p.name == other)?.clone();
    item.name = name.trim().to_string();
    item.desc = Some(format!("same type as ''{other}''"));
    item.optional = false;
    item.default = None;
    Some(item)
}

/// `[receiver, ..., argumentArray1, argumentArray2, ..., forceRadio]`
/// (`kbTell`): one more element after a repeated one. The model has no
/// place for it, so take it out of the call; [`merge_trailing`] then lets
/// the repeated element be it as well.
fn split_trailing(source: &str) -> (String, Option<String>) {
    let Some(dots) = source.find(", ...,") else {
        return (source.to_string(), None);
    };
    let after = &source[dots + ", ...,".len()..];
    let Some(close) = after.find(']') else {
        return (source.to_string(), None);
    };
    let name = after[..close].trim();
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return (source.to_string(), None);
    }
    // `[a1, a2, ..., aN]` or `[a1, a2, ..., a10]`: the end of the repetition,
    // not one more element
    let stem = |n: &str| {
        n.trim_end_matches(|c: char| c.is_ascii_digit())
            .trim_end_matches('N')
            .to_string()
    };
    let before = source[..dots]
        .rsplit([',', '['])
        .next()
        .unwrap_or_default()
        .trim();
    if !before.is_empty() && stem(before) == stem(name) {
        return (format!("{}, ...{}", &source[..dots], &after[close..]), None);
    }
    (
        format!("{}, ...{}", &source[..dots], &after[close..]),
        Some(name.to_string()),
    )
}

/// Fold the trailing parameter (see [`split_trailing`]) into the repeated
/// parameter before it: its type becomes either, and its description says
/// which one goes last.
fn merge_trailing(params: &mut HashMap<i16, ParamItem>, trailing: &str) -> Result<(), String> {
    let (&last_id, _) = params
        .iter()
        .find(|(_, p)| p.name == trailing)
        .ok_or_else(|| format!("No p line for `{trailing}`, after `...` in the syntax line"))?;
    let last = params.remove(&last_id).expect("found above");
    let repeated = params
        .values_mut()
        .filter(|p| p.name.ends_with('N'))
        .max_by_key(|p| p.name.len())
        .ok_or_else(|| format!("No repeated (`nameN`) parameter before `{trailing}`"))?;
    let flatten = |item: &ParamItem| match &item.typ {
        Value::OneOf(values) => values.clone(),
        typ => vec![OneOfValue {
            typ: typ.clone(),
            desc: item.desc.clone(),
            since: None,
        }],
    };
    let mut values = flatten(repeated);
    values.extend(flatten(&last).into_iter().map(|mut v| {
        v.desc = Some(v.desc.filter(|d| !d.is_empty()).map_or_else(
            || format!("{trailing}, as the last element"),
            |desc| format!("{trailing}, as the last element: {desc}"),
        ));
        v
    }));
    repeated.typ = Value::OneOf(values);
    repeated.optional = true;
    let note = format!("The last element can instead be {trailing}.");
    repeated.desc = Some(
        match repeated.desc.take().filter(|d| !d.trim().is_empty()) {
            Some(desc) => format!("{desc}\n{note}"),
            None => note,
        },
    );
    Ok(())
}

/// Every argument name of a call.
fn call_names(call: &Call) -> Vec<String> {
    match call {
        Call::Nular => Vec::new(),
        Call::Unary(arg) => arg.names(),
        Call::Binary(left, right) => [left.names(), right.names()].concat(),
    }
}

/// The names of the arguments of a unary call, in order: `[a, b]` -> a, b.
fn positional_names(call: &Call) -> Vec<String> {
    match call {
        Call::Unary(crate::Arg::Array(items)) => items
            .iter()
            .map(|item| match item {
                crate::Arg::Item(name) => name.clone(),
                other => other.to_text(),
            })
            .collect(),
        Call::Unary(crate::Arg::Item(name)) => vec![name.clone()],
        _ => Vec::new(),
    }
}

/// `|p2= [[Object]] - desc` with no `name:`: name it after the second argument
/// of the syntax line.
fn nameless_param(block: &str, call: &Call, id: i16) -> Option<String> {
    let trimmed = block.trim_start().trim_start_matches("'''");
    if !trimmed.starts_with("[[") {
        return None;
    }
    // `p21` is the first parameter of the second syntax
    let index = usize::try_from(id).ok()?.checked_sub(1)? % 20;
    let name = positional_names(call).into_iter().nth(index)?;
    Some(format!("{name}: {}", block.trim_start()))
}

/// `height ''(Optional)'': [[Number]] - desc` (or `(Optional, default: 1)`):
/// an optional marker in the parameter's name. Move it to the description,
/// where it is read: `height: [[Number]] - (Optional) desc`.
fn optional_in_name(block: &str) -> Option<String> {
    let (name, rest) = block.split_once(':')?;
    let open = name.find("(Optional").or_else(|| name.find("(optional"))?;
    let close = name[open..].find(')').map_or(name.len(), |i| open + i + 1);
    let marker = &name[open..close];
    let mut rest = rest;
    // `(Optional, default: 1)` splits at its own colon
    let marker = if close == name.len() && !marker.ends_with(')') {
        let end = rest.find(')')?;
        let full = format!("{marker}:{}", &rest[..=end]);
        rest = rest[end + 1..].trim_start_matches(':');
        full
    } else {
        marker.to_string()
    };
    let name = format!("{}{}", &name[..open], &name[close..])
        .replace('\'', "")
        .trim()
        .to_string();
    let rest = rest.trim_start();
    let first_line_end = rest.find('\n').unwrap_or(rest.len());
    let rest = rest[..first_line_end].find(" - ").map_or_else(
        || {
            format!(
                "{} - {marker}{}",
                &rest[..first_line_end],
                &rest[first_line_end..]
            )
        },
        |dash| format!("{} - {marker} {}", &rest[..dash], &rest[dash + 3..]),
    );
    Some(format!("{name}: {rest}"))
}

/// Remove tables (`{| ... |}` and `{{{!}} ... {{!}}}`) that come before the
/// parameter's `name:`, e.g. a version support table floated beside it.
/// Tables after the name can hold the parameter's values, so they stay.
fn remove_tables(source: &str) -> String {
    let mut depth = 0usize;
    let mut lines = source.lines().peekable();
    while let Some(line) = lines.peek() {
        let trimmed = line.trim();
        if trimmed.starts_with("{|") || trimmed.starts_with("{{{!}}") {
            depth += 1;
        } else if depth > 0 && (trimmed.starts_with("|}") || trimmed.starts_with("{{!}}}")) {
            depth -= 1;
        } else if depth == 0 && !trimmed.is_empty() {
            break;
        }
        lines.next();
    }
    lines.collect::<Vec<_>>().join("\n")
}

/// `[a, b] call [[BIS_fnc_x]]` (or `spawn`): a function page's syntax. Rewrite
/// it as `[[BIS_fnc_x]] [a, b]`, a unary call whose argument is what is passed
/// to the function (just `[[BIS_fnc_x]]` when nothing is).
fn function_call(source: &str) -> Option<String> {
    // `rainParams [[call]] [[BIS_fnc_setRain]]`
    let source = source
        .replace("[[call]]", "call")
        .replace("[[spawn]]", "spawn");
    let source = source.trim().trim_end_matches(';').trim_end();
    let (args, target) = [" call ", " spawn "]
        .iter()
        .filter_map(|op| {
            source
                .rfind(op)
                .map(|at| (&source[..at], &source[at + op.len()..]))
        })
        .chain(
            ["call ", "spawn "]
                .iter()
                .filter_map(|op| source.strip_prefix(op).map(|rest| ("", rest))),
        )
        .next()?;
    let target = target.trim();
    let name = target
        .strip_prefix("[[")
        .and_then(|t| t.strip_suffix("]]"))
        .map(|t| t.split('|').next().unwrap_or(t))
        .or_else(|| {
            target
                .strip_prefix("'''")
                .and_then(|t| t.strip_suffix("'''"))
        })
        .unwrap_or(target)
        .trim();
    if !name.contains("_fnc_") || name.contains(char::is_whitespace) {
        return None;
    }
    let args = args.trim();
    Some(if args.is_empty() {
        format!("[[{name}]]")
    } else {
        format!("[[{name}]] {args}")
    })
}

/// `see [[remoteExec]]`: the page documents its syntax on another page.
#[must_use]
pub fn see_other(source: &str) -> Option<&str> {
    let source = source.trim();
    source
        .strip_prefix("see [[")
        .or_else(|| source.strip_prefix("See [["))?
        .strip_suffix("]]")
        .map(|target| target.split('|').next().unwrap_or(target))
}

/// Whether `text` ends inside an unclosed `[[...`.
fn inside_link(text: &str) -> bool {
    text.rfind("[[")
        .is_some_and(|open| !text[open..].contains("]]"))
}

fn remove_links(source: &str) -> String {
    let mut out = String::new();
    let mut rest = source;
    while let Some(start) = rest.find("[[") {
        out.push_str(&rest[..start]);
        match rest[start..].find("]]") {
            Some(end) => rest = &rest[start + end + 2..],
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn should_parse(block_type: (&str, i16, &str)) -> bool {
    matches!(
        block_type,
        ("p", _, "" | "since") | ("r", _, _) | ("s", _, "since" | "effect" | "exec")
    )
}
