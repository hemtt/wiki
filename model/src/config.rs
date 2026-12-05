//! Config references: the properties a class in a root config class (such as
//! `CfgVehicles`) can have, with their value types, for type checks and
//! completion.
//!
//! ```cpp
//! class CfgVehicles {
//!     class MyVehicle {
//!         scope = 2;      // `scope`: Integer
//!         ambient[] = {}; // `ambient`: Array of Float
//!     };
//! };
//! ```

/// The documented properties of the classes in one root config class.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ConfigReference {
    /// The root class, e.g. `CfgVehicles`.
    pub name: String,
    /// The wiki page it is documented on.
    pub page: String,
    pub properties: Vec<ConfigProperty>,
}

impl ConfigReference {
    /// Every documented property this name can be (a name can be documented
    /// more than once, e.g. `armor` in a vehicle and in its `Hit...` classes).
    pub fn lookup<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a ConfigProperty> {
        self.properties.iter().filter(move |p| p.matches(name))
    }

    /// Names to complete from what has been typed so far, case insensitive:
    /// documented names and the names given in examples of patterns.
    #[must_use]
    pub fn complete(&self, prefix: &str) -> Vec<&str> {
        let prefix = prefix.to_ascii_lowercase();
        let mut names: Vec<&str> = self
            .properties
            .iter()
            .flat_map(|p| {
                let own = (!p.is_pattern()).then_some(p.name.as_str());
                own.into_iter().chain(p.examples.iter().map(String::as_str))
            })
            .filter(|n| n.to_ascii_lowercase().starts_with(&prefix))
            .collect();
        names.sort_unstable_by_key(|n| n.to_ascii_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        names
    }
}

/// One documented property, or a family of them (`...Action`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ConfigProperty {
    /// The name, or a pattern where `...` stands for any text
    /// (`...Action` matches `driverAction`).
    pub name: String,
    #[serde(rename = "type")]
    pub typ: ConfigType,
    /// Whether the type was read from the example rather than documented.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inferred: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desc: Option<String>,
    /// The (sub)class it is documented for, e.g. `ModeClass`, `Turret`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// The game it is documented for, when only one: `OFP`, `Arma`, `Arma 3`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<String>,
    /// Concrete names from the page's examples (for a pattern, the names it
    /// stands for).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<String>,
}

impl ConfigProperty {
    #[must_use]
    pub fn is_pattern(&self) -> bool {
        self.name.contains("...")
    }

    /// Whether a property written as `name` (or `name[]`) is this one: the same
    /// name, a name from the examples, or a match of the pattern, ignoring case.
    #[must_use]
    pub fn matches(&self, name: &str) -> bool {
        let name = name.trim_end_matches("[]");
        if self.name.eq_ignore_ascii_case(name)
            || self.examples.iter().any(|e| e.eq_ignore_ascii_case(name))
        {
            return true;
        }
        self.is_pattern() && glob(&self.name.to_ascii_lowercase(), &name.to_ascii_lowercase())
    }
}

/// `...` matches any text (also none).
pub fn glob(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split("...");
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    for (i, part) in parts.iter().enumerate() {
        if i == parts.len() - 1 {
            return rest.len() >= part.len() && rest.ends_with(part);
        }
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    rest.is_empty()
}

/// The type of a property's value. Written as text: `Integer`, `Float`,
/// `Boolean`, `String`, `Class`, `Unknown`, `Anything`, `Array of Float`,
/// `Array` (of anything).
#[derive(Clone, Debug, PartialEq, Eq, ts_rs::TS)]
#[ts(type = "string")]
pub enum ConfigType {
    Integer,
    Float,
    /// `true`/`false`, stored as `1`/`0`
    Boolean,
    String,
    /// `name[] = {...};` with elements of this type
    Array(Box<Self>),
    /// `class name {...};`
    Class,
    /// Not documented, and no example to tell.
    Unknown,
    /// Elements of mixed types (in an array).
    Anything,
}

/// A value as written in a config, for [`ConfigType::accepts`].
#[derive(Clone, Debug, PartialEq)]
pub enum ConfigValue<'a> {
    Number(f64),
    /// A quoted string, or an unquoted word (which the engine reads as a string).
    String(&'a str),
    Array(Vec<Self>),
    Class,
}

impl ConfigType {
    /// Whether a value can be given to a property of this type. Lenient where
    /// the wiki is loose: an Integer property accepts any number (several are
    /// documented as Integer with fractional defaults), a Boolean accepts
    /// numbers and `true`/`false`, and a String accepts unquoted words.
    #[must_use]
    pub const fn accepts(&self, value: &ConfigValue<'_>) -> bool {
        match (self, value) {
            (Self::Unknown | Self::Anything, _)
            | (Self::Integer | Self::Float | Self::Boolean, ConfigValue::Number(_))
            | (Self::String, ConfigValue::String(_))
            | (Self::Class, ConfigValue::Class)
            // numbers in a string array, strings in a number array: common in
            // sound arrays (`{"file", 1, 1}`), so only the array itself is checked
            | (Self::Array(_), ConfigValue::Array(_)) => true,
            (Self::Boolean, ConfigValue::String(s)) => {
                s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("false")
            }
            _ => false,
        }
    }

    #[must_use]
    pub const fn is_array(&self) -> bool {
        matches!(self, Self::Array(_))
    }
}

impl std::fmt::Display for ConfigType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Array(inner) if **inner == Self::Anything => write!(f, "Array"),
            Self::Array(inner) => write!(f, "Array of {inner}"),
            other => write!(f, "{other:?}"),
        }
    }
}

impl std::str::FromStr for ConfigType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s.trim() {
            "Integer" => Self::Integer,
            "Float" => Self::Float,
            "Boolean" => Self::Boolean,
            "String" => Self::String,
            "Class" => Self::Class,
            "Unknown" => Self::Unknown,
            "Anything" => Self::Anything,
            "Array" => Self::Array(Box::new(Self::Anything)),
            other => match other.strip_prefix("Array of ") {
                Some(inner) => Self::Array(Box::new(inner.parse()?)),
                None => return Err(format!("unknown config type `{other}`")),
            },
        })
    }
}

impl serde::Serialize for ConfigType {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for ConfigType {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_text() {
        for text in [
            "Integer",
            "Array",
            "Array of Float",
            "Array of Array of String",
        ] {
            assert_eq!(
                text.parse::<ConfigType>().map(|t| t.to_string()),
                Ok(text.to_string())
            );
        }
    }

    fn property(name: &str, examples: &[&str]) -> ConfigProperty {
        ConfigProperty {
            name: name.to_string(),
            typ: ConfigType::String,
            inferred: false,
            default: None,
            desc: None,
            class: None,
            game: None,
            examples: examples.iter().map(ToString::to_string).collect(),
        }
    }

    #[test]
    fn patterns() {
        let action = property("...Action", &[]);
        assert!(action.matches("driverAction"));
        assert!(action.matches("cargoAction[]"));
        assert!(!action.matches("driverActions"));
        let missile = property("memoryPoint...Missile", &[]);
        assert!(missile.matches("memoryPointLMissile"));
        assert!(!missile.matches("memoryPointGun"));
        assert!(property("scope", &[]).matches("Scope"));
        assert!(property("...AngleX/Y", &["minAngleX"]).matches("minanglex"));
    }

    #[test]
    fn complete() {
        let reference = ConfigReference {
            name: "CfgVehicles".into(),
            page: "CfgVehicles Config Reference".into(),
            properties: vec![
                property("scope", &[]),
                property("...Action", &["driverAction", "gunnerAction"]),
                property("scopeCurator", &[]),
            ],
        };
        assert_eq!(reference.complete("sco"), vec!["scope", "scopeCurator"]);
        assert_eq!(reference.complete("D"), vec!["driverAction"]);
    }

    #[test]
    fn accepts() {
        assert!(ConfigType::Integer.accepts(&ConfigValue::Number(0.5)));
        assert!(ConfigType::Boolean.accepts(&ConfigValue::String("true")));
        assert!(!ConfigType::Integer.accepts(&ConfigValue::String("abc")));
        assert!(!ConfigType::Array(Box::new(ConfigType::Float)).accepts(&ConfigValue::Number(1.0)));
        assert!(!ConfigType::Float.accepts(&ConfigValue::Array(vec![])));
    }
}
