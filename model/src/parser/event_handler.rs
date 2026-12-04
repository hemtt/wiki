//! Parsing the event handler pages.
//!
//! Event handlers are documented as sections of a few long pages (see
//! [`PAGES`]). Each handler is a heading followed by a description, an
//! example whose `params [...]` names the arguments, and a bullet per
//! argument in the same format as a command's `p` lines:
//!
//! ```text
//! {{ArgTitle|3|Assembled|{{GVI|arma3|2.18}}}}
//!
//! {{Icon|localArgument|32}}<br>
//! Triggers when weapon that is moved out of the world is assembled again.
//!
//! <sqf>
//! this addEventHandler ["Assembled", {
//!     params ["_entity", "_unit"];
//! }];
//! </sqf>
//!
//! * entity: [[Object]] - weapon this event is assigned to
//! * {{GVI|arma3|2.20}} unit: [[Object]] - person who assembled the weapon
//! ```

use crate::{
    EventHandler, EventHandlerNamespace as Ns, Locality, ParamItem, ParsedEventHandler, Since,
    Value,
};

/// A wiki page documenting event handlers.
pub struct Page {
    pub title: &'static str,
    /// Level-2 section title -> the namespace of the handlers in it. Other
    /// sections are skipped.
    pub sections: &'static [(&'static str, Ns)],
    /// Heading level of one handler.
    pub entry_level: u8,
}

pub const PAGES: &[Page] = &[
    Page {
        title: "Arma 3: Event Handlers",
        sections: &[
            ("Basic Event Handlers", Ns::Standard),
            ("Multiplayer Event Handlers", Ns::Multiplayer),
            // added with addEventHandler, on the curator logic
            ("Curator Event Handlers", Ns::Standard),
            ("UserAction Event Handlers", Ns::UserAction),
            ("Projectile Event Handlers", Ns::Projectile),
            ("Group Event Handlers", Ns::Group),
            ("Music Event Handlers", Ns::Music),
        ],
        entry_level: 3,
    },
    Page {
        title: "Arma 3: Mission Event Handlers",
        sections: &[("Events", Ns::Mission)],
        entry_level: 4,
    },
    Page {
        title: "User Interface Event Handlers",
        sections: &[("Reference List", Ns::UserInterface)],
        entry_level: 4,
    },
    Page {
        title: "Arma 3: Eden Editor Event Handlers",
        sections: &[
            ("Editor Event Handlers", Ns::Eden),
            // added with addEventHandler, on Eden entities
            ("Object Event Handlers", Ns::Standard),
        ],
        entry_level: 4,
    },
];

/// The page config for a title, if it documents event handlers.
#[must_use]
pub fn page(title: &str) -> Option<&'static Page> {
    let title = title.replace('_', " ");
    PAGES.iter().find(|p| p.title == title)
}

/// One handler's section of a page.
#[derive(Debug, Clone)]
pub struct Entry {
    pub namespace: Ns,
    pub heading: String,
    pub since: Option<Since>,
    pub body: String,
}

impl Page {
    /// Split the page into handler entries.
    #[must_use]
    pub fn entries(&self, content: &str) -> Vec<Entry> {
        let content = strip_comments(&content.replace("\r\n", "\n"));
        let mut entries = Vec::new();
        let mut namespace = None;
        let mut current: Option<Entry> = None;
        for line in content.lines() {
            if let Some((level, title, since)) = heading(line) {
                if level <= self.entry_level
                    && let Some(entry) = current.take()
                {
                    entries.push(entry);
                }
                if level == 2 {
                    namespace = self
                        .sections
                        .iter()
                        .find(|(name, _)| *name == title)
                        .map(|(_, ns)| *ns);
                }
                if level == self.entry_level
                    && let Some(namespace) = namespace
                {
                    current = Some(Entry {
                        namespace,
                        heading: title,
                        since,
                        body: String::new(),
                    });
                }
                continue;
            }
            if let Some(entry) = current.as_mut() {
                entry.body.push_str(line);
                entry.body.push('\n');
            }
        }
        entries.extend(current);
        entries
    }
}

impl Entry {
    /// The handler's id: the heading without a disambiguation suffix
    /// (`Deleted (Projectile)`) or, for UI handlers, the `on` prefix of the
    /// config attribute (`onKeyDown` is added as `KeyDown`).
    #[must_use]
    pub fn id(&self) -> String {
        let mut id = self.heading.trim();
        if let Some(open) = id.find(" (")
            && id.ends_with(')')
        {
            id = &id[..open];
        }
        if self.namespace == Ns::UserInterface
            && let Some(rest) = id.strip_prefix("on")
            && rest.starts_with(|c: char| c.is_ascii_uppercase())
        {
            id = rest;
        }
        id.to_string()
    }

    /// Parse the entry. A failure carries the handler id and the reason.
    #[must_use]
    pub fn parse(&self) -> EventHandler {
        let id = self.id();
        match self.parse_inner(&id) {
            Ok(handler) => EventHandler::Parsed(handler),
            Err(e) => EventHandler::Failed(id, e),
        }
    }

    fn parse_inner(&self, id: &str) -> Result<ParsedEventHandler, String> {
        let lines: Vec<&str> = self.body.lines().collect();
        let (argument_loc, effect_loc) = localities(&self.body)?;

        // the example: the first <sqf> or <syntaxhighlight> block
        let example_start = lines.iter().position(|l| {
            let l = l.trim_start();
            l.starts_with("<sqf>") || l.starts_with("<syntaxhighlight")
        });
        let (example, after_example) = match example_start {
            Some(start) => {
                let end = (start..lines.len())
                    .find(|&i| lines[i].contains("</sqf>") || lines[i].contains("</syntaxhighlight>"))
                    .ok_or("example is not closed")?;
                let text = lines[start..=end].join("\n");
                (Some(strip_code_tags(&text)), end + 1)
            }
            None => (None, 0),
        };

        let bullets = param_bullets(&lines[after_example..]);
        let desc_end = example_start
            .or_else(|| lines.iter().position(|l| bullet_name(l).is_some()))
            .unwrap_or(lines.len());
        let desc = description(&lines[..desc_end]);

        let mut params = Vec::new();
        for bullet in &bullets {
            params.push(parse_bullet(id, bullet)?);
        }
        let named = example.as_deref().map(params_in_example).unwrap_or_default();
        if params.is_empty() {
            // no bullets: name the arguments from the example
            params = named
                .into_iter()
                .map(|(name, default)| ParamItem {
                    name,
                    desc: None,
                    typ: Value::Anything,
                    optional: default.is_some(),
                    default,
                    since: None,
                })
                .collect();
        } else if !named.is_empty() {
            check_names(&named, &params)?;
            for (param, (_, default)) in params.iter_mut().zip(named) {
                if default.is_some() && param.default.is_none() {
                    param.optional = true;
                    param.default = default;
                }
            }
        }

        Ok(ParsedEventHandler {
            id: id.to_string(),
            desc,
            params,
            since: self.since.clone(),
            argument_loc,
            effect_loc,
            examples: example.into_iter().collect(),
        })
    }
}

/// `== Title ==` or `{{ArgTitle|3|Title|{{GVI|arma3|2.06}}}}`: level, title, since.
fn heading(line: &str) -> Option<(u8, String, Option<Since>)> {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix("{{ArgTitle|") {
        let (level, rest) = rest.split_once('|')?;
        let level = level.trim().parse().ok()?;
        let end = rest.find(['|', '}']).unwrap_or(rest.len());
        let title = rest[..end].trim().to_string();
        let since = rest.find("{{GVI|").and_then(|at| gvi(&rest[at..]).map(|(s, _)| s));
        return Some((level, title, since));
    }
    let level = line.chars().take_while(|&c| c == '=').count();
    if level < 2 || !line.ends_with(&"=".repeat(level)) || line.len() <= level * 2 {
        return None;
    }
    let title = line[level..line.len() - level].trim().to_string();
    Some((u8::try_from(level).ok()?, title, None))
}

/// A leading `{{GVI|game|version...}}`: the version and the rest of the text.
fn gvi(text: &str) -> Option<(Since, &str)> {
    let inner = text.trim_start().strip_prefix("{{GVI|")?;
    let end = inner.find("}}")?;
    let mut parts = inner[..end].split('|');
    let (game, version) = (parts.next()?, parts.next()?);
    let mut since = Since::default();
    since.set_from_wiki(game.trim(), version.trim()).ok()?;
    Some((since, &inner[end + 2..]))
}

fn strip_comments(source: &str) -> String {
    let mut out = source.to_string();
    while let Some(start) = out.find("<!--") {
        let end = out[start..].find("-->").map_or(out.len(), |i| start + i + 3);
        out.replace_range(start..end, "");
    }
    out
}

/// `{{Icon|globalArgument|32}}{{Icon|localEffect|32}}`
fn localities(body: &str) -> Result<(Locality, Locality), String> {
    let mut argument = Locality::Unspecified;
    let mut effect = Locality::Unspecified;
    let mut rest = body;
    while let Some(at) = rest.find("{{Icon|") {
        rest = &rest[at + "{{Icon|".len()..];
        let name = rest.split(['|', '}']).next().unwrap_or_default();
        let (scope, kind) = if let Some(scope) = name.strip_suffix("Argument") {
            (scope, &mut argument)
        } else if let Some(scope) = name.strip_suffix("Effect") {
            (scope, &mut effect)
        } else {
            continue;
        };
        *kind = Locality::parse(scope)?;
    }
    Ok((argument, effect))
}

/// The description: the text before the example, without locality icons.
fn description(lines: &[&str]) -> String {
    let mut out = Vec::new();
    for line in lines {
        let mut line = (*line).to_string();
        for scope in ["local", "global", "server"] {
            for kind in ["Argument", "Effect"] {
                line = line.replace(&format!("{{{{Icon|{scope}{kind}|32}}}}"), "");
            }
        }
        let trimmed = line.trim();
        let trimmed = trimmed.strip_suffix("<br>").unwrap_or(trimmed).trim_end();
        if trimmed.is_empty() && out.is_empty() {
            continue;
        }
        out.push(trimmed.to_string());
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out.join("\n")
}

fn strip_code_tags(text: &str) -> String {
    let text = text.trim();
    let text = text
        .strip_prefix("<sqf>")
        .or_else(|| text.find('>').map(|i| &text[i + 1..]))
        .unwrap_or(text);
    let text = text
        .strip_suffix("</sqf>")
        .or_else(|| text.strip_suffix("</syntaxhighlight>"))
        .unwrap_or(text);
    text.trim_matches('\n').to_string()
}

/// The arguments named by `params [...]` in the example, with their
/// defaults: `params ["_display", ["_config", configNull]]`.
fn params_in_example(example: &str) -> Vec<(String, Option<String>)> {
    let Some(at) = example.find("params [") else {
        return Vec::new();
    };
    let inner = &example[at + "params [".len()..];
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

fn unquote(item: &str) -> Option<String> {
    let item = item.trim();
    let inner = item
        .strip_prefix('"')
        .and_then(|i| i.strip_suffix('"'))
        .or_else(|| item.strip_prefix('\'').and_then(|i| i.strip_suffix('\'')))?;
    Some(inner.trim_start_matches('_').to_string())
}

/// Index of the `]` closing an array whose `[` has already been read.
fn closing_bracket(text: &str) -> Option<usize> {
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

fn split_top_level(text: &str) -> Vec<&str> {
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

/// The name of a `* name: ...` argument bullet (after any version marker).
fn bullet_name(line: &str) -> Option<String> {
    let rest = line.strip_prefix('*')?;
    if rest.starts_with(['*', ':']) {
        return None;
    }
    let rest = gvi(rest).map_or(rest, |(_, rest)| rest).trim_start();
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    let after = rest[end..].trim_start();
    // `name: type`, or `name [[Type]]` with the colon missing
    (end > 0 && (after.starts_with(':') || after.starts_with("[[")))
        .then(|| rest[..end].trim_start_matches('_').to_string())
}

/// The argument bullets after the example: each `* name: ...` line with the
/// `**` lines under it. The list ends at the first line that is neither.
fn param_bullets(lines: &[&str]) -> Vec<String> {
    let mut bullets: Vec<String> = Vec::new();
    for line in lines {
        let trimmed = line.trim_end();
        if bullet_name(trimmed).is_some() {
            bullets.push(trimmed.to_string());
        } else if !bullets.is_empty() && (trimmed.starts_with("**") || trimmed.starts_with("*:")) {
            let last = bullets.last_mut().expect("not empty");
            last.push('\n');
            last.push_str(trimmed);
        } else if trimmed.is_empty() && bullets.is_empty() {
        } else if !bullets.is_empty() || !trimmed.is_empty() {
            break;
        }
    }
    bullets
}

fn parse_bullet(id: &str, bullet: &str) -> Result<ParamItem, String> {
    let mut lines = bullet.lines();
    let first = lines.next().unwrap_or_default().trim_start_matches('*');
    let (since, first) = gvi(first).map_or((None, first), |(s, rest)| (Some(s), rest));
    let first = first.trim_start().trim_start_matches('_');
    // `name [[Type]]`: add the missing colon
    let first = match first.find(|c: char| !(c.is_alphanumeric() || c == '_')) {
        Some(end) if first[end..].trim_start().starts_with("[[") => {
            format!("{}:{}", &first[..end], &first[end..])
        }
        _ => first.to_string(),
    };
    let mut source = first.trim_end().trim_end_matches("<br>").trim_end().to_string();
    for line in lines {
        source.push('\n');
        source.push_str(&line[1..]);
    }
    let (mut item, _) = ParamItem::parse(id, &source)?;
    if since.is_some() {
        item.since = since;
    }
    Ok(item)
}

fn check_names(named: &[(String, Option<String>)], params: &[ParamItem]) -> Result<(), String> {
    let same = named.len() == params.len()
        && named
            .iter()
            .zip(params)
            .all(|((name, _), param)| name.eq_ignore_ascii_case(&param.name));
    if same {
        return Ok(());
    }
    Err(format!(
        "the example's params [{}] don't match the bullets [{}]",
        named.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "),
        params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"== Basic Event Handlers ==

Commands:
* [[addEventHandler]]

{{ArgTitle|3|Assembled|{{GVI|arma3|2.18}}}}

{{Icon|localArgument|32}}{{Icon|globalEffect|32}}<br>
Triggers when weapon is assembled.<br>

<sqf>
this addEventHandler ["Assembled", {
	params ["_entity", "_unit"];
}];
</sqf>

* entity: [[Object]] - weapon this event is assigned to
* {{GVI|arma3|2.20}} unit: [[Object]] or [[Group]] - person who assembled it

=== Deleted (Entity) ===

<sqf>
this addEventHandler ["Deleted", {
	params ["_entity"];
}];
</sqf>

* entity: [[Object]]

== Mission Event Handlers ==

=== Ignored ===
"#;

    fn page() -> Page {
        Page {
            title: "test",
            sections: &[("Basic Event Handlers", Ns::Standard)],
            entry_level: 3,
        }
    }

    #[test]
    fn entries() {
        let entries = page().entries(PAGE);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].id(), "Assembled");
        assert_eq!(entries[1].id(), "Deleted");
    }

    #[test]
    fn parses() {
        let entries = page().entries(PAGE);
        let EventHandler::Parsed(handler) = entries[0].parse() else {
            panic!("failed: {:?}", entries[0].parse());
        };
        assert_eq!(handler.desc, "Triggers when weapon is assembled.");
        assert_eq!(handler.argument_loc, Locality::Local);
        assert_eq!(handler.effect_loc, Locality::Global);
        assert_eq!(handler.since, Some(Since::arma3("2.18")));
        assert_eq!(handler.params.len(), 2);
        assert_eq!(handler.params[0].typ, Value::Object);
        assert_eq!(handler.params[1].name, "unit");
        assert_eq!(handler.params[1].since, Some(Since::arma3("2.20")));
        assert!(matches!(handler.params[1].typ, Value::OneOf(_)));
        assert_eq!(handler.examples.len(), 1);
    }

    #[test]
    fn mismatched_names() {
        let entry = Entry {
            namespace: Ns::Group,
            heading: "CommandChanged".into(),
            since: None,
            body: "<sqf>\nparams [\"_group\", \"_newCommand\"];\n</sqf>\n\n* group: [[Group]]\n* oldVehicle: [[Object]]\n".into(),
        };
        assert!(matches!(entry.parse(), EventHandler::Failed(_, e) if e.contains("don't match")));
    }

    #[test]
    fn ui_ids_and_untyped_params() {
        let entry = Entry {
            namespace: Ns::UserInterface,
            heading: "onLoad".into(),
            since: None,
            body: "* '''Use on:''' Display\n<sqf>params [\"_displayOrControl\", [\"_config\", configNull]];</sqf>\n".into(),
        };
        let EventHandler::Parsed(handler) = entry.parse() else {
            panic!();
        };
        assert_eq!(handler.id, "Load");
        assert_eq!(handler.params.len(), 2);
        assert_eq!(handler.params[1].name, "config");
        assert_eq!(handler.params[1].default.as_deref(), Some("configNull"));
        assert_eq!(handler.params[0].typ, Value::Anything);
    }
}
