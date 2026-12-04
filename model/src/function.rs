use serde::{Deserialize, Serialize};

use super::{Command, Locality, Since, Syntax};

/// A script function: a base game function documented on the wiki
/// (`BIS_fnc_*`), or a mod's function documented in its source.
///
/// Each syntax describes one way to call it. The call is
/// [`Call::Unary`](crate::Call::Unary) with the arguments passed to the
/// function (`[a, b] call fnc` has the right-hand argument `[a, b]`), or
/// [`Call::Nular`](crate::Call::Nular) when it takes none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Function {
    name: String,
    #[serde(default)]
    #[serde(skip_serializing_if = "String::is_empty")]
    desc: String,
    #[serde(default)]
    syntax: Vec<Syntax>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    groups: Vec<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "is_unspecified")]
    argument_loc: Locality,
    #[serde(default)]
    #[serde(skip_serializing_if = "is_unspecified")]
    effect_loc: Locality,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    since: Option<Since>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    examples: Vec<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    see_also: Vec<String>,
    /// Whether the function is meant to be called from outside its mod. Mods
    /// mark their internal functions (`Public: No`); wiki functions are public.
    #[serde(default = "yes")]
    public: bool,
    /// Must be run in the scheduled environment (`spawn`, not `call`).
    #[serde(default)]
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    scheduled: bool,
    /// Where it is documented: the wiki page, or the source file.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
}

const fn yes() -> bool {
    true
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
fn is_unspecified(locality: &Locality) -> bool {
    *locality == Locality::Unspecified
}

impl Function {
    #[must_use]
    pub fn new(name: String) -> Self {
        Self {
            name,
            public: true,
            ..Self::default()
        }
    }

    /// A function documented with the command page template.
    #[must_use]
    pub fn from_command(command: &Command) -> Self {
        let since = command.since().clone();
        Self {
            name: command.name().to_string(),
            desc: command.description().to_string(),
            syntax: command.syntax().to_vec(),
            groups: command.groups().to_vec(),
            argument_loc: *command.argument_loc(),
            effect_loc: *command.effect_loc(),
            since: (since != Since::default()).then_some(since),
            examples: command.examples().to_vec(),
            see_also: command.see_also().to_vec(),
            public: true,
            scheduled: false,
            source: None,
        }
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn description(&self) -> &str {
        &self.desc
    }

    #[must_use]
    pub fn syntax(&self) -> &[Syntax] {
        &self.syntax
    }

    #[must_use]
    pub fn groups(&self) -> &[String] {
        &self.groups
    }

    #[must_use]
    pub const fn argument_loc(&self) -> Locality {
        self.argument_loc
    }

    #[must_use]
    pub const fn effect_loc(&self) -> Locality {
        self.effect_loc
    }

    #[must_use]
    pub const fn since(&self) -> Option<&Since> {
        self.since.as_ref()
    }

    #[must_use]
    pub fn examples(&self) -> &[String] {
        &self.examples
    }

    #[must_use]
    pub fn see_also(&self) -> &[String] {
        &self.see_also
    }

    #[must_use]
    pub const fn public(&self) -> bool {
        self.public
    }

    #[must_use]
    pub const fn scheduled(&self) -> bool {
        self.scheduled
    }

    pub const fn set_scheduled(&mut self, scheduled: bool) {
        self.scheduled = scheduled;
    }

    #[must_use]
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    pub fn set_name(&mut self, name: String) {
        self.name = name;
    }

    pub fn set_description(&mut self, desc: String) {
        self.desc = desc;
    }

    pub fn set_syntax(&mut self, syntax: Vec<Syntax>) {
        self.syntax = syntax;
    }

    pub fn set_examples(&mut self, examples: Vec<String>) {
        self.examples = examples;
    }

    pub const fn set_public(&mut self, public: bool) {
        self.public = public;
    }

    pub fn set_source(&mut self, source: Option<String>) {
        self.source = source;
    }

    /// The unknown types in every syntax.
    #[must_use]
    pub fn unknown_types(&self) -> Vec<String> {
        let mut out = Vec::new();
        for syntax in &self.syntax {
            syntax.collect_unknowns(&mut out);
        }
        out
    }
}
