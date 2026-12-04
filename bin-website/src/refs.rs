//! Cross-references collected from the entries' JSON: what each game version
//! introduced, and which entries accept or return each data type.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;

/// An entry, as the version and type pages list it.
#[derive(Clone, Serialize)]
pub struct Ref {
    /// index in `index.json` entries
    pub e: usize,
    /// what was added: `entry`, `syntax`, `param`, `value`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub what: Option<&'static str>,
    /// e.g. the syntax number or the parameter name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Default)]
pub struct Refs {
    /// `(game, version)` -> additions
    pub versions: BTreeMap<(String, String), Vec<Ref>>,
    /// type id -> entries that take it
    pub accepts: BTreeMap<String, BTreeSet<usize>>,
    /// type id -> entries that return it
    pub returns: BTreeMap<String, BTreeSet<usize>>,
}

impl Refs {
    fn since(
        &mut self,
        since: Option<&Value>,
        entry: usize,
        what: &'static str,
        detail: Option<&str>,
    ) {
        let Some(object) = since.and_then(Value::as_object) else {
            return;
        };
        for (game, version) in object {
            if let Some(version) = version.as_str() {
                self.versions
                    .entry((game.clone(), version.to_string()))
                    .or_default()
                    .push(Ref {
                        e: entry,
                        what: Some(what),
                        detail: detail.map(ToString::to_string),
                    });
            }
        }
    }

    /// A command or function: its own since, and every syntax's.
    pub fn add_callable(&mut self, entry: usize, detail: &Value) {
        self.since(detail.get("since"), entry, "entry", None);
        let syntaxes = detail
            .get("syntax")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (i, syntax) in syntaxes.iter().enumerate() {
            self.since(
                syntax.get("since"),
                entry,
                "syntax",
                Some(&format!("syntax {}", i + 1)),
            );
            for side in ["left", "right"] {
                if let Some(param) = syntax.get(side) {
                    self.param(entry, param);
                }
            }
            if let Some(typ) = syntax.get("ret").and_then(|r| r.get("type")) {
                let mut ids = BTreeSet::new();
                type_ids(typ, &mut ids);
                for id in ids {
                    self.returns.entry(id).or_default().insert(entry);
                }
                self.value_since(entry, typ, "return value");
            }
        }
    }

    /// An event handler: its since, and its parameters'.
    pub fn add_event(&mut self, entry: usize, detail: &Value) {
        self.since(detail.get("since"), entry, "entry", None);
        for item in detail
            .get("params")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            self.item(entry, item);
        }
    }

    fn param(&mut self, entry: usize, param: &Value) {
        if let Some(item) = param.get("Item") {
            self.item(entry, item);
        }
        for key in ["Array", "Infinite"] {
            for p in param
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                self.param(entry, p);
            }
        }
    }

    fn item(&mut self, entry: usize, item: &Value) {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        self.since(item.get("since"), entry, "param", Some(&name));
        if let Some(typ) = item.get("type") {
            let mut ids = BTreeSet::new();
            type_ids(typ, &mut ids);
            for id in ids {
                self.accepts.entry(id).or_default().insert(entry);
            }
            self.value_since(entry, typ, &name);
        }
    }

    /// Options of a type added later: `[[Object]] or {{GVI|..}} [[Group]]`.
    fn value_since(&mut self, entry: usize, typ: &Value, owner: &str) {
        let Some(object) = typ.as_object() else {
            return;
        };
        for (key, inner) in object {
            let options = match key.as_str() {
                "OneOf" | "StringEnum" | "NumberEnum" | "ArraySized" => inner.as_array(),
                _ => None,
            };
            for option in options.into_iter().flatten() {
                let label = option
                    .get("value")
                    .map(|v| v.to_string().trim_matches('"').to_string())
                    .or_else(|| {
                        option
                            .get("name")
                            .and_then(Value::as_str)
                            .map(ToString::to_string)
                    })
                    .or_else(|| option.get("type").map(type_label))
                    .unwrap_or_default();
                self.since(
                    option.get("since"),
                    entry,
                    "value",
                    Some(&format!("{owner}: {label}")),
                );
                if let Some(inner) = option.get("type") {
                    self.value_since(entry, inner, owner);
                }
            }
        }
    }
}

/// The data type pages a value belongs to: `ArraySized` -> `Array`, plus the
/// types inside it.
pub fn type_ids(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::String(name) => {
            if let Some(id) = canonical(name) {
                out.insert(id.to_string());
            }
        }
        Value::Object(object) => {
            for (key, inner) in object {
                match key.as_str() {
                    "ArraySized" => {
                        out.insert("Array".into());
                        for element in inner.as_array().into_iter().flatten() {
                            if let Some(t) = element.get("type") {
                                type_ids(t, out);
                            }
                        }
                    }
                    "ArrayUnsized" => {
                        out.insert("Array".into());
                        if let Some(t) = inner.get("value") {
                            type_ids(t, out);
                        }
                    }
                    "OneOf" => {
                        for option in inner.as_array().into_iter().flatten() {
                            if let Some(t) = option.get("type") {
                                type_ids(t, out);
                            }
                        }
                    }
                    "NumberEnum" | "NumberRange" => {
                        out.insert("Number".into());
                    }
                    "StringEnum" => {
                        out.insert("String".into());
                    }
                    "HashMapKnownKeys" => {
                        out.insert("HashMap".into());
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

/// The page of a simple type, `None` for placeholders.
fn canonical(name: &str) -> Option<&str> {
    Some(match name {
        "Unknown" => return None,
        "ArrayEmpty" => "Array",
        "HashMapUnknown" => "HashMap",
        other => other,
    })
}

fn type_label(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Object(o) => o.keys().next().cloned().unwrap_or_default(),
        _ => String::new(),
    }
}
