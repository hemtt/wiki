use serde::{Deserialize, Serialize};

use super::{Arg, ArraySizedElement, Call, Since, Value};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[ts(export)]
pub enum Param {
    Item(ParamItem),
    Array(Vec<Self>),
    /// Infinite number of items of the same type.
    /// - [item1, item2, ...] = Infinite(item)
    /// - [[name1, value1], [name2, value2], ...] = Infinite([name, value])
    /// - [name1, value1, name2, value2, ...] = InfiniteFlat(name, value)
    Infinite(Vec<Self>),
}

impl Param {
    /// The parameters of one side of a call, from the `p` lines.
    ///
    /// # Errors
    /// If an argument of the call has no `p` line.
    pub fn from_pool_and_call(
        call: &Call,
        is_left: bool,
        pool: &[ParamItem],
    ) -> Result<Self, String> {
        match call {
            Call::Nular => Err("Nular calls have no parameters".to_string()),
            Call::Unary(right) => {
                if is_left {
                    return Err("Unary call has no left parameter".to_string());
                }
                Self::build_from_arg(right, pool)
            }
            Call::Binary(left, right) => {
                if is_left {
                    Self::build_from_arg(left, pool)
                } else {
                    Self::build_from_arg(right, pool)
                }
            }
        }
    }

    /// Builds a Param from a list of Args and a pool of `ParamItems`.
    ///
    /// # Errors
    /// If an argument has no `p` line in the pool.
    ///
    /// # Panics
    /// If an infinite pattern is empty (the call parser never makes one).
    pub fn build_from_arg(arg: &Arg, pool: &[ParamItem]) -> Result<Self, String> {
        match arg {
            Arg::Item(name) => Ok(Self::Item(
                pool.iter()
                    .find(|param| &param.name == name)
                    .or_else(|| {
                        // "argument1, argument2, ..." documented once as "argumentN"
                        let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
                        (stem.len() < name.len())
                            .then(|| pool.iter().find(|p| p.name == format!("{stem}N")))
                            .flatten()
                    })
                    .or_else(|| {
                        // `''name''`, `(name)` (optional), or another case
                        let loose = loose_name(name);
                        pool.iter().find(|p| loose_name(&p.name) == loose)
                    })
                    .cloned()
                    .map(|mut item| {
                        if name.trim().starts_with('(') && name.trim().ends_with(')') {
                            item.optional = true;
                        }
                        item
                    })
                    .ok_or_else(|| {
                        let names = pool
                            .iter()
                            .map(|p| format!("`{}`", p.name))
                            .collect::<Vec<_>>();
                        format!(
                            "Param `{name}` from the syntax line has no p line; p lines are: {}",
                            if names.is_empty() {
                                "(none)".to_string()
                            } else {
                                names.join(", ")
                            }
                        )
                    })?,
            )),
            Arg::Array(_) if pool.iter().any(|p| p.name == arg.to_text()) => Ok(Self::Item(
                pool.iter()
                    .find(|p| p.name == arg.to_text())
                    .cloned()
                    .expect("checked above"),
            )),
            Arg::Array(arg_list) => Ok(Self::Array(
                arg_list
                    .iter()
                    .map(|arg| Self::build_from_arg(arg, pool))
                    .collect::<Result<Vec<Self>, String>>()?,
            )),
            Arg::InfiniteItem(arg_item) => {
                Ok(Self::Infinite(vec![Self::build_from_arg(arg_item, pool)?]))
            }
            Arg::InfiniteFlat(arg_list) => Ok(Self::Infinite(
                arg_list
                    .iter()
                    .map(|arg| Self::build_from_arg(arg, pool))
                    .collect::<Result<Vec<Self>, String>>()?,
            )),
        }
    }

    #[must_use]
    pub fn as_value(&self) -> Value {
        match self {
            Self::Item(item) => item.typ().clone(),
            Self::Array(items) => Value::ArraySized(
                items
                    .iter()
                    .map(|item| ArraySizedElement {
                        name: match item {
                            Self::Item(param_item) => param_item.name().to_string(),
                            Self::Array(_) | Self::Infinite(_) => String::new(),
                        },
                        typ: item.as_value(),
                        desc: match item {
                            Self::Item(param_item) => param_item
                                .description()
                                .map(std::string::ToString::to_string),
                            Self::Array(_) | Self::Infinite(_) => None,
                        },
                        default: match item {
                            Self::Item(param_item) => {
                                param_item.default().map(std::string::ToString::to_string)
                            }
                            Self::Array(_) | Self::Infinite(_) => None,
                        },
                        since: match item {
                            Self::Item(param_item) => param_item.since().cloned(),
                            Self::Array(_) | Self::Infinite(_) => None,
                        },
                    })
                    .collect(),
            ),
            Self::Infinite(items) => {
                if items.len() == 1 {
                    // Single item repeating: InfiniteItem case
                    Value::ArrayUnsized {
                        value: Box::new(items[0].as_value()),
                    }
                } else {
                    // Multiple items repeating: InfiniteFlat case
                    Value::ArrayUnsized {
                        value: Box::new(Value::ArraySized(
                            items
                                .iter()
                                .map(|item| ArraySizedElement {
                                    name: match item {
                                        Self::Item(param_item) => param_item.name().to_string(),
                                        Self::Array(_) | Self::Infinite(_) => String::new(),
                                    },
                                    default: match item {
                                        Self::Item(param_item) => param_item
                                            .default()
                                            .map(std::string::ToString::to_string),
                                        Self::Array(_) | Self::Infinite(_) => None,
                                    },
                                    typ: item.as_value(),
                                    desc: match item {
                                        Self::Item(param_item) => param_item
                                            .description()
                                            .map(std::string::ToString::to_string),
                                        Self::Array(_) | Self::Infinite(_) => None,
                                    },
                                    since: match item {
                                        Self::Item(param_item) => param_item.since().cloned(),
                                        Self::Array(_) | Self::Infinite(_) => None,
                                    },
                                })
                                .collect(),
                        )),
                    }
                }
            }
        }
    }

    pub fn collect_unknowns(&self, out: &mut Vec<String>) {
        match self {
            Self::Item(item) => item.typ().collect_unknowns(out),
            Self::Array(items) | Self::Infinite(items) => {
                for item in items {
                    item.collect_unknowns(out);
                }
            }
        }
    }

    #[must_use]
    pub fn has_unknown_type(&self) -> bool {
        match &self {
            Self::Item(param_item) => param_item.typ().is_unknown(),
            Self::Array(array) => array.iter().any(Self::has_unknown_type),
            Self::Infinite(infinite) => infinite.iter().any(Self::has_unknown_type),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, ts_rs::TS)]
#[ts(export)]
pub struct ParamItem {
    pub name: String,
    #[serde(default, alias = "description")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desc: Option<String>,
    #[serde(rename = "type")]
    pub typ: Value,
    #[serde(default)]
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<Since>,
}

impl ParamItem {
    #[must_use]
    pub const fn new(
        name: String,
        desc: Option<String>,
        typ: Value,
        optional: bool,
        default: Option<String>,
        since: Option<Since>,
    ) -> Self {
        Self {
            name,
            desc,
            typ,
            optional,
            default,
            since,
        }
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.desc.as_deref()
    }

    #[must_use]
    pub const fn typ(&self) -> &Value {
        &self.typ
    }

    #[must_use]
    pub const fn optional(&self) -> bool {
        self.optional
    }

    #[must_use]
    pub fn default(&self) -> Option<&str> {
        self.default.as_deref()
    }

    #[must_use]
    pub const fn since(&self) -> Option<&Since> {
        self.since.as_ref()
    }

    pub fn since_mut(&mut self) -> &mut Since {
        self.since.get_or_insert_with(Since::default)
    }

    pub fn set_name(&mut self, name: String) {
        self.name = name;
    }

    pub fn set_description(&mut self, desc: Option<String>) {
        self.desc = desc;
    }

    pub fn set_typ(&mut self, typ: Value) {
        self.typ = typ;
    }

    pub fn set_default(&mut self, default: Option<String>) {
        self.default = default;
    }

    pub const fn set_since(&mut self, since: Option<Since>) {
        self.since = since;
    }

    #[must_use]
    pub fn has_unknown_type(&self) -> bool {
        self.typ.is_unknown()
    }
}

/// A parameter name without formatting (`''`, parentheses, a version) or case, to match
/// a syntax line's names to `p` lines written slightly differently.
fn loose_name(name: &str) -> String {
    // "{{GVI|arma3|2.22|size= 0.75}} podObject": the version is not the name
    let name = name
        .trim_start()
        .strip_prefix("{{")
        .and_then(|n| n.split_once("}}"))
        .map_or(name, |(_, n)| n);
    name.chars()
        .filter(|c| !matches!(c, '\'' | '(' | ')' | ':' | '.'))
        .collect::<String>()
        .trim()
        .to_ascii_lowercase()
}
