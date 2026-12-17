use super::ParseError;
use crate::{Branch, Command, Locality, Syntax};

pub trait CommandParser {
    /// # Errors
    /// If the page can't be parsed.
    fn parse(name: &str, source: &str) -> Result<(Command, Vec<ParseError>), String>;
}

impl CommandParser for Command {
    /// Parses a command from the wiki.
    ///
    /// # Errors
    /// Returns an error if the command is invalid.
    ///
    /// # Panics
    /// Panics if the parameters are invalid.
    fn parse(name: &str, source: &str) -> Result<(Self, Vec<ParseError>), String> {
        let mut errors = Vec::new();

        let mut source = source.to_string();
        while let Some(start) = source.find("<!--") {
            let end = source[start..]
                .find("-->")
                .map_or_else(|| source.len(), |i| i + start + 3);
            source.replace_range(start..end, "");
        }

        if source.contains("<!--") {
            Err("Found a comment that was not closed".to_string())?;
        }
        let source = unescape_nowiki(&super::fixups::apply(name, source.replace("\r\n", "\n")));

        #[allow(clippy::needless_collect)]
        // needed because I don't want to deal with args on syntax()
        let blocks = split_blocks(&source)
            .into_iter()
            .filter(|l| l.contains('='))
            .map(|l| {
                let (key, value) = l.split_once('=').expect("Invalid line without '='");
                let key = key.trim();
                let value = value.trim();
                (key, value)
            })
            // `exec` (function pages) can sit between a syntax and its parameters
            .filter(|(key, _)| *key != "exec")
            .collect::<Vec<_>>();
        let mut command = Self::default();
        command.set_name(get_cmd_name(name).to_string());
        let mut blocks = blocks.into_iter().peekable();

        let mut reading_tab: Option<(&str, String)> = None;

        while let Some((key, value)) = blocks.next() {
            if let Some((tab, waiting)) = reading_tab.as_ref() {
                if tab != waiting {
                    if key == waiting {
                        reading_tab = Some((key, waiting.clone()));
                    }
                    continue;
                } else if key.starts_with("content") {
                    reading_tab = Some((key, waiting.clone()));
                    continue;
                }
            }
            match key {
                "selected" => {
                    reading_tab = Some(("", format!("content{value}")));
                }
                "alias" => {
                    command.add_alias(value.to_string());
                }
                "arg" => {
                    command.set_argument_loc(Locality::parse(value)?);
                }
                "eff" => {
                    command.set_effect_loc(Locality::parse(value)?);
                }
                "serverExec" => command.set_server_exec(Some(
                    value.trim() == "y" || value.trim() == "true" || value.trim() == "server",
                )),
                "descr" => {
                    command.set_description(value.to_string());
                }
                "mp" => {
                    command.set_multiplayer_note(Some(value.to_string()));
                }
                "pr" => {
                    // the first bullet can be at the start of the value
                    let value = value.strip_prefix('*').unwrap_or(value);
                    value.split("\n*").for_each(|v| {
                        if !v.trim().is_empty() {
                            command.add_problem_note(v.trim().to_string());
                        }
                    });
                }
                "seealso" => {
                    for target in see_also(value) {
                        command.add_see_also(target);
                    }
                    break;
                }
                "branch" => {
                    command.branch_mut().replace(Branch::parse(value)?);
                }
                _ => {
                    if key.starts_with("game") {
                        let mut next = blocks.next().expect("Expected next line");
                        if next.0.starts_with("branch") {
                            *command.branch_mut() = Some(Branch::parse(next.1)?);
                            next = blocks.next().expect("Expected next line");
                        }
                        if !next.0.starts_with("version") {
                            Err(format!("Unknown key when expecting version: {}", next.0))?;
                        }
                        command.since_mut().set_from_wiki(value, next.1)?;
                    } else if key.starts_with("gr") {
                        command.add_group(value.to_string());
                        // if value.contains("Broken Commands") {
                        //     break;
                        // }
                    } else if key.starts_with('s') && key != "sortKey" {
                        // // ==== Special Cases ====
                        // if command.name() == "local" && syntax_counter == 2 {
                        //     // syntax 2 is not a regular command, and deprecated
                        //     println!("Skipping local syntax 2");
                        //     continue;
                        // }
                        // if command.name() == "private" && syntax_counter == 3 {
                        //     println!("Skipping private syntax 3");
                        //     // syntax 3 is not a regular command
                        //     continue;
                        // }
                        // let value = if command.name() == "addMagazine" {
                        //     if syntax_counter == 1 {
                        //         value.replace(
                        //             "<br>\n{{Icon|localArgument|32}}{{Icon|globalEffect|32}}",
                        //             "",
                        //         )
                        //     } else if syntax_counter == 2 {
                        //         value.replace("<br>\n{{GVI|arma2oa|1.62}} {{Icon|localArgument|32}}{{Icon|globalEffect|32}}<br>\n{{GVI|arma3|1.00}} {{Icon|globalArgument|32}}{{Icon|globalEffect|32}}", "")
                        //     } else {
                        //         value.to_string()
                        //     }
                        // } else {
                        //     value.to_string()
                        // };
                        // // ==== End Of Special Cases ====
                        if let Some(other) = super::syntax::see_other(value) {
                            // filled in from the other page by the caller
                            errors
                                .push(ParseError::Syntax(format!("Invalid call: see [[{other}]]")));
                        }
                        if let Some(syntax) =
                            Syntax::parse(command.name(), value, &mut blocks, &mut errors)?
                        {
                            command.add_syntax(syntax);
                        }
                    } else if key.starts_with('x') {
                        command.add_example(value.trim().trim_start_matches('\n').to_string());
                    } else if let Some(index) = key
                        .strip_prefix('r')
                        .and_then(|n| n.parse::<usize>().ok())
                        .filter(|&n| n >= 1 && n <= command.syntax().len())
                    {
                        // an `rN` line after the examples, away from its syntax
                        let mut syntax = command.syntax().to_vec();
                        syntax[index - 1]
                            .set_ret(super::syntax::parse_return(command.name(), value)?);
                        command.set_syntax(syntax);
                    } else if matches!(key, "sortKey" | "exec" | "MPeff") {
                        // sortKey: page ordering. exec: `call` or `spawn`, on
                        // function pages (read by the function pipeline).
                        // MPeff: a note shown with the effect locality.
                    } else {
                        return Err(format!("Unknown key in command '{name}': {key}"));
                    }
                }
            }
        }
        let mut command = strip_nowiki_marks(&command)?;
        errors.extend(super::postprocess::apply(&mut command));
        Ok((command, errors))
    }
}

/// Remove every [`NOWIKI_MARK`] from the command's text.
fn strip_nowiki_marks(command: &Command) -> Result<Command, String> {
    fn walk(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::String(s) if s.contains(NOWIKI_MARK) => {
                // `''object''<nowiki/>'s`: without it, the quotes are bold markup
                *s = s
                    .replace(&format!("'{NOWIKI_MARK}'"), "'<nowiki/>'")
                    .replace(NOWIKI_MARK, "");
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(walk),
            serde_json::Value::Object(map) => map.values_mut().for_each(walk),
            _ => {}
        }
    }
    let mut json = serde_json::to_value(command).map_err(|e| e.to_string())?;
    walk(&mut json);
    serde_json::from_value(json).map_err(|e| e.to_string())
}

/// Stands for a `<nowiki>` that keeps two characters apart.
///
/// Brackets would form a link (`[<nowiki/>[`), and quotes bold
/// (`''object''<nowiki/>'s`). It is whitespace, so array parsing skips it. In the final output it is
/// removed between brackets, and `<nowiki/>` again between quotes.
pub const NOWIKI_MARK: char = '\u{205F}';

/// Remove `<nowiki>` markup while keeping what it escapes from looking like
/// wiki syntax: `[<nowiki/>[` and `[[` inside `<nowiki>...</nowiki>` get a
/// [`NOWIKI_MARK`] between the brackets, so they are not mistaken for links.
fn unescape_nowiki(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    loop {
        // ASCII lowercase keeps byte offsets identical to `rest`
        let lower = rest.to_ascii_lowercase();
        let Some(start) = lower.find("<nowiki") else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..start]);
        let tag_end = lower[start..]
            .find('>')
            .map_or(rest.len(), |i| start + i + 1);
        let self_closing = lower[start..tag_end].ends_with("/>");
        rest = &rest[tag_end..];
        if self_closing {
            // "[<nowiki/>[" -> "[ [", "]<nowiki/>]" -> "] ]", "''<nowiki/>'" -> "'' '"
            if ['[', ']', '\'']
                .iter()
                .any(|&c| out.ends_with(c) && rest.starts_with(c))
            {
                out.push(NOWIKI_MARK);
            }
            continue;
        }
        let lower = rest.to_ascii_lowercase();
        let close = lower.find("</nowiki>").unwrap_or(rest.len());
        if out.ends_with('\'') && rest[..close].starts_with('\'') {
            out.push(NOWIKI_MARK);
        }
        out.push_str(
            &rest[..close]
                .replace("[[", &format!("[{NOWIKI_MARK}["))
                .replace("]]", &format!("]{NOWIKI_MARK}]")),
        );
        rest = rest.get(close + "</nowiki>".len()..).unwrap_or("");
        if close > 0 && out.ends_with('\'') && rest.starts_with('\'') {
            out.push(NOWIKI_MARK);
        }
    }
    out
}

/// Split the page into `|key= value` blocks of the `{{RV}}` (and
/// `{{TabView}}`) templates.
///
/// Only splits at `\n|` directly inside those templates, so tables and other
/// templates inside a value (which also start lines with `|`) stay intact.
/// Stops at the end of the first top-level template: notes after it are not
/// part of the command.
/// The pages a `seealso` field links: `[[setDir]] [[Arma 3: Event Handlers|EHs]]`
/// gives `setDir`, `Arma 3: Event Handlers`. Without links, its words.
fn see_also(value: &str) -> Vec<String> {
    // the end of the page template can follow the last field
    let value = value.trim();
    let value = if value.matches("}}").count() > value.matches("{{").count() {
        value.strip_suffix("}}").unwrap_or(value)
    } else {
        value
    };
    let mut targets = Vec::new();
    // `[[target|text]]` and `{{Link|target|text}}`
    for (open, close) in [("[[", "]]"), ("{{Link|", "}}")] {
        let mut rest = value;
        while let Some(at) = rest.find(open) {
            let Some(end) = rest[at..].find(close) else {
                break;
            };
            let inner = &rest[at + open.len()..at + end];
            let target = inner.split('|').next().unwrap_or(inner).trim();
            // `[[Category:X]]` files the page in a category; `[[:Category:X]]` links to it
            if !target.is_empty() && !target.starts_with("Category:") {
                targets.push(target.trim_start_matches(':').to_string());
            }
            rest = &rest[at + end + close.len()..];
        }
    }
    // plain names: `seealso= setDir getDir`
    if targets.is_empty() && !value.contains("[[") && !value.contains("{{") {
        targets = value
            .split_whitespace()
            .filter(|w| *w != "-")
            .map(ToString::to_string)
            .collect();
    }
    targets
}

/// Whether `text` starts with `key=` for a field of the `RV` template.
fn starts_with_rv_key(text: &str) -> bool {
    let Some((key, _)) = text.split_once('=') else {
        return false;
    };
    let key = key.trim_end();
    if key.is_empty() || !key.chars().all(char::is_alphanumeric) {
        return false;
    }
    if matches!(
        key,
        "arg"
            | "eff"
            | "mp"
            | "MPeff"
            | "serverExec"
            | "descr"
            | "seealso"
            | "pr"
            | "exec"
            | "sortKey"
            | "alias"
    ) {
        return true;
    }
    let base = ["since", "effect", "exec"]
        .iter()
        .find_map(|suffix| key.strip_suffix(suffix))
        .unwrap_or(key);
    let letters = base.trim_end_matches(|c: char| c.is_ascii_digit());
    letters.len() < base.len()
        && matches!(
            letters,
            "game" | "version" | "branch" | "gr" | "s" | "p" | "r" | "x" | "title"
        )
}

fn split_blocks(source: &str) -> Vec<&str> {
    const SPLIT_IN: &[&str] = &["RV", "TabView"];
    let bytes = source.as_bytes();
    let mut blocks = Vec::new();
    let mut templates: Vec<&str> = Vec::new();
    let mut table_depth = 0i32;
    let mut link_depth = 0usize;
    let mut start: Option<usize> = None;
    let mut i = 0;
    while i < bytes.len() {
        let at = |s: &str| bytes[i..].starts_with(s.as_bytes());
        if at("{{") {
            let name_end = source[i + 2..]
                .find(['|', '}', '\n'])
                .map_or(source.len(), |e| i + 2 + e);
            templates.push(source[i + 2..name_end].trim());
            i += 2;
            continue;
        }
        if at("}}") {
            templates.pop();
            if templates.is_empty() && start.is_some() {
                blocks.push(&source[start.unwrap_or_default()..i]);
                return blocks;
            }
            i += 2;
            continue;
        }
        let line_start = i == 0 || bytes[i - 1] == b'\n';
        if line_start && at("{|") {
            table_depth += 1;
        } else if line_start && at("|}") {
            table_depth -= 1;
        } else if line_start
            && bytes[i] == b'|'
            && table_depth == 0
            && templates.last().is_some_and(|t| SPLIT_IN.contains(t))
        {
            if let Some(s) = start {
                blocks.push(&source[s..i - 1]);
            }
            start = Some(i + 1);
        } else if !line_start
            && bytes[i] == b'|'
            && table_depth == 0
            && link_depth == 0
            && templates.last() == Some(&"RV")
            && starts_with_rv_key(&source[i + 1..])
        {
            // `|eff= global|gr1= Tasks`: two fields on one line
            if let Some(s) = start {
                blocks.push(source[s..i].trim_end());
            }
            start = Some(i + 1);
        }
        if at("[[") {
            link_depth += 1;
            i += 1;
        } else if at("]]") {
            link_depth = link_depth.saturating_sub(1);
            i += 1;
        }
        i += 1;
    }
    if let Some(s) = start {
        blocks.push(&source[s..]);
    }
    blocks
}

fn get_cmd_name(name: &str) -> &str {
    match name {
        "!_a" => "!",
        "%2B" => "+",
        "a_*_b" => "*",
        "a_/_b" => "/",
        "a_:_b" => ":",
        "a_%3D%3D_b" => "==",
        "a_!%3D_b" => "!=",
        "a_%3D_b" => "=",
        "a_%5E_b" => "^",
        "a_%25_b" => "%",
        "a_%26%26_b" => "&&",
        "a_greater%3D_b" => ">=",
        "a_greater_b" => ">",
        "a_hash_b" => "#",
        "a_less%3D_b" => "<=",
        "a_less_b" => "<",
        "a_or_b" => "||",
        "config_greater_greater_name" => ">>",
        _ => name,
    }
}

#[cfg(test)]
mod see_also_tests {
    use super::see_also;

    #[test]
    fn links_templates_and_words() {
        assert_eq!(
            see_also("[[setDir]] [[getDir|the getter]]"),
            ["setDir", "getDir"]
        );
        assert_eq!(
            see_also("[[Arma 3: Event Handlers#Local|Local]] {{Link|Variables#Scopes}}"),
            ["Arma 3: Event Handlers#Local", "Variables#Scopes"]
        );
        assert_eq!(see_also("setDir getDir"), ["setDir", "getDir"]);
        assert_eq!(see_also("[[setDir]]\n}}"), ["setDir"]);
    }

    #[test]
    fn category_links() {
        // BIS_fnc_diagRadio: a link to a category is a link, not words
        assert_eq!(
            see_also("[[:Category:Function Group: Diagnostic|Diag functions]]"),
            ["Category:Function Group: Diagnostic"]
        );
        // a category the page is filed in is not a see-also link
        assert_eq!(
            see_also("[[Category:Scripting Commands]]"),
            Vec::<String>::new()
        );
    }
}

#[cfg(test)]
mod page_tests {
    use super::{super::ParseError, CommandParser};
    use crate::{Command, Param};

    fn page(fields: &str) -> (Command, Vec<ParseError>) {
        Command::parse(
            "setDamage",
            &format!("{{{{RV|type=command\n{fields}\n|r1= [[Nothing]]\n}}}}"),
        )
        .expect("parses")
    }

    #[test]
    fn nowiki_between_quotes() {
        // addAction, attachTo, insert: bold markup is removed, this isn't bold
        let (command, errors) = page(
            "|descr= a ''unit''<nowiki/>'s side
|s1= [[setDamage]] a
|p1= '''a''': [[Object]] - ''object''<nowiki/>'s memory point, '''not''' ''b''<nowiki>'</nowiki>s",
        );
        assert_eq!(errors, []);
        assert_eq!(command.description(), "a ''unit''<nowiki/>'s side");
        let Some(Param::Item(a)) = command.syntax()[0].right() else {
            panic!("no parameter");
        };
        assert_eq!(a.name, "a");
        assert_eq!(
            a.desc.as_deref(),
            Some("''object''<nowiki/>'s memory point, not ''b''<nowiki/>'s")
        );
    }

    #[test]
    fn problem_notes_are_bullets() {
        // setDir: `|pr= <nowiki/>`, then the bullets
        let (command, _) =
            page("|pr= <nowiki/>\n* one\n* two\n|s1= [[setDamage]] a\n|p1= a: [[Object]]");
        assert_eq!(command.problem_notes(), ["one", "two"]);
    }

    #[test]
    fn parameter_missing_from_the_syntax() {
        let (_, errors) = page(
            "|s1= object [[setDamage]] [damage]
|p1= object: [[Object]]
|p2= damage: [[Number]]
|p3= shot: [[Object]] - (Optional)",
        );
        assert_eq!(errors, [ParseError::UnusedParam("shot".to_string())]);
    }
}
