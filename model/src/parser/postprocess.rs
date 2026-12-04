//! Richer types for single commands, read from their parsed pages (the
//! counterpart of [`super::fixups`], which is applied to the wikitext).
//!
//! The last resort, after a parser rule (for a pattern that appears on more
//! than one page) and an edit queued with `arma3-wiki-edit` (to make a page
//! follow `WIKI_STYLE.md`): only for a page where following the style would
//! change it drastically, such as values listed in a table that also serves
//! another purpose. Each command here has its own function, reading its own
//! page's layout.
//!
//! A function that finds nothing to change (the page changed, or the parser
//! learned to do it) returns an error, which fails the page: update or remove
//! it, rather than leave it to silently do nothing.

use super::ParseError;
use crate::{Command, Param, StringEnumValue, Value};

type PostProcess = fn(&mut Command) -> Result<(), String>;

/// `(command, function)`, by command name.
const POSTPROCESS: &[(&str, PostProcess)] = &[
    ("assignTeam", assign_team),
    ("getClientState", get_client_state),
];

/// Apply the post-process for `command`, if it has one.
pub fn apply(command: &mut Command) -> Vec<ParseError> {
    let Some((name, f)) = POSTPROCESS.iter().find(|(name, _)| *name == command.name()) else {
        return Vec::new();
    };
    f(command)
        .err()
        .map(|e| ParseError::Syntax(format!("post-process for {name}: {e}")))
        .into_iter()
        .collect()
}

/// The values are in the table of the description, which it shares with
/// [[getClientStateNumber]], one row per state:
///
/// ```text
/// {{!}} 0 {{!}}{{!}} "NONE" {{!}}{{!}} No client (or singleplayer)
/// ```
fn get_client_state(command: &mut Command) -> Result<(), String> {
    let values = command
        .description()
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.strip_prefix("{{!}}")?.split("{{!}}{{!}}").collect();
            let [number, value, desc] = cells.as_slice() else {
                return None;
            };
            number.trim().parse::<u32>().ok()?;
            Some(StringEnumValue {
                value: quoted(value)?,
                desc: Some(desc.trim().to_string()).filter(|d| !d.is_empty()),
                since: None,
            })
        })
        .collect::<Vec<_>>();
    set_return(command, values)
}

/// The values are in a table of the description, a row with the colour of
/// the team, then a row with its value:
///
/// ```text
/// {{!}} White
/// {{!}} "MAIN"
/// ```
fn assign_team(command: &mut Command) -> Result<(), String> {
    let mut values = Vec::new();
    let mut colour = None;
    for cell in command
        .description()
        .lines()
        .filter_map(|line| line.strip_prefix("{{!}} "))
    {
        match quoted(cell) {
            Some(value) => values.push(StringEnumValue {
                value,
                desc: colour.take(),
                since: None,
            }),
            None => colour = Some(cell.trim().to_string()),
        }
    }
    set_param(command, "team", values)
}

/// The text of a cell that is only a `"quoted"` string.
fn quoted(cell: &str) -> Option<String> {
    let cell = cell.trim();
    cell.strip_prefix('"')?
        .strip_suffix('"')
        .filter(|v| !v.contains('"'))
        .map(ToString::to_string)
}

/// Make the [`Value::String`] return value of every syntax these values.
fn set_return(command: &mut Command, values: Vec<StringEnumValue>) -> Result<(), String> {
    if values.is_empty() {
        return Err("no values found in the description".to_string());
    }
    let mut syntax = command.syntax().to_vec();
    let mut changed = false;
    for s in &mut syntax {
        if s.ret.typ == Value::String {
            s.ret.typ = Value::StringEnum(values.clone());
            changed = true;
        }
    }
    if !changed {
        return Err("no syntax returns a plain String".to_string());
    }
    command.set_syntax(syntax);
    Ok(())
}

/// Make the [`Value::String`] parameter `name` of every syntax these values.
fn set_param(
    command: &mut Command,
    name: &str,
    values: Vec<StringEnumValue>,
) -> Result<(), String> {
    if values.is_empty() {
        return Err("no values found in the description".to_string());
    }
    let mut syntax = command.syntax().to_vec();
    let mut changed = false;
    for s in &mut syntax {
        for param in [s.left.as_mut(), s.right.as_mut()].into_iter().flatten() {
            if let Param::Item(item) = param
                && item.name == name
                && item.typ == Value::String
            {
                item.typ = Value::StringEnum(values.clone());
                changed = true;
            }
        }
    }
    if !changed {
        return Err(format!("no `{name}` parameter is a plain String"));
    }
    command.set_syntax(syntax);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::command::CommandParser;

    fn values(typ: &Value) -> Vec<(&str, Option<&str>)> {
        let Value::StringEnum(values) = typ else {
            panic!("not a string enum: {typ:?}");
        };
        values
            .iter()
            .map(|v| (v.value.as_str(), v.desc.as_deref()))
            .collect()
    }

    #[test]
    fn get_client_state() {
        let page = r#"{{RV|type=command
|descr= Returns client state in network game. The following states are possible:

{{{!}} class="wikitable"
! [[getClientStateNumber]]
! [[getClientState]]
! Description
{{!}}-
{{!}} 0 {{!}}{{!}} "NONE" {{!}}{{!}} No client (or singleplayer)
{{!}}-
{{!}} 1 {{!}}{{!}} "CREATED" {{!}}{{!}} Client is created
{{!}}}

|s1= [[getClientState]]

|r1= [[String]] - client state (see table above)
}}"#;
        let (command, errors) = Command::parse("getClientState", page).expect("parses");
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(
            values(command.syntax()[0].ret().typ()),
            [
                ("NONE", Some("No client (or singleplayer)")),
                ("CREATED", Some("Client is created")),
            ]
        );
    }

    #[test]
    fn assign_team() {
        let page = r#"{{RV|type=command
|descr= {{{!}} class="wikitable float-right align-center"
! Team
! Value
{{!}}-
{{!}} White
{{!}} "MAIN"
{{!}}-
{{!}} Red
{{!}} "RED"
{{!}}}
Assigns the unit to the given team.

|s1= unit [[assignTeam]] team

|p1= unit: [[Object]]

|p2= team: [[String]]

|r1= [[Nothing]]
}}"#;
        let (command, errors) = Command::parse("assignTeam", page).expect("parses");
        assert!(errors.is_empty(), "{errors:?}");
        let Some(Param::Item(team)) = command.syntax()[0].right() else {
            panic!("no team parameter");
        };
        assert_eq!(
            values(&team.typ),
            [("MAIN", Some("White")), ("RED", Some("Red"))]
        );
    }

    #[test]
    fn stale_post_process_is_an_error() {
        let page = "{{RV|type=command
|descr= Returns client state in network game.

|s1= [[getClientState]]

|r1= [[String]] - client state
}}";
        let (_, errors) = Command::parse("getClientState", page).expect("parses");
        assert_eq!(errors.len(), 1);
    }
}
