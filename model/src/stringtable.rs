use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The localized strings of one game PBO (`dist/stringtables/<file>.yml`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stringtable {
    /// The PBO, relative to the game folder: `Addons/language_f.pbo`.
    pub source: String,
    /// The DLC folder the PBO is in (`Enoch`, `GM`), `None` for the base game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dlc: Option<String>,
    pub keys: Vec<StringtableKey>,
}

/// One `<Key ID="STR_...">`: its text in each language the game ships.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StringtableKey {
    pub id: String,
    /// `<Package name>` / `<Container name>` it is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    /// Language (`English`, `German`, `Original`, ...) -> text.
    pub text: BTreeMap<String, String>,
}

impl StringtableKey {
    /// The English text, or the original if there is none.
    #[must_use]
    pub fn english(&self) -> Option<&str> {
        self.text
            .get("English")
            .or_else(|| self.text.get("Original"))
            .map(String::as_str)
    }
}
