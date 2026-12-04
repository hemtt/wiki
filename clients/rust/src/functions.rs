use std::collections::HashMap;

use arma3_wiki_model::Function;

/// The package of the base game functions (`BIS_fnc_*`, `BIN_fnc_*`).
pub const ARMA3: &str = "arma3";

/// Script functions, by package: `arma3` for the base game, and one per mod
/// (`ace`, `cba`, `acre`, `zen`).
#[derive(Debug, Default)]
pub struct Functions {
    /// package -> lowercase name -> function
    packages: HashMap<String, HashMap<String, Function>>,
}

impl Functions {
    #[must_use]
    pub const fn new(packages: HashMap<String, HashMap<String, Function>>) -> Self {
        Self { packages }
    }

    /// Add a function to a package, replacing one of the same name.
    pub fn insert(&mut self, package: &str, function: Function) {
        self.packages
            .entry(package.to_lowercase())
            .or_default()
            .insert(function.name().to_lowercase(), function);
    }

    /// A function by name (any case), from whichever package has it.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Function> {
        let name = name.to_lowercase();
        self.packages
            .values()
            .find_map(|functions| functions.get(&name))
    }

    /// A function by name (any case), with the package it is in.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<(&str, &Function)> {
        let name = name.to_lowercase();
        self.packages
            .iter()
            .find_map(|(package, functions)| functions.get(&name).map(|f| (package.as_str(), f)))
    }

    /// A function of one package.
    #[must_use]
    pub fn get_in(&self, package: &str, name: &str) -> Option<&Function> {
        self.packages
            .get(&package.to_lowercase())?
            .get(&name.to_lowercase())
    }

    /// The functions of one package, by lowercase name.
    #[must_use]
    pub fn package(&self, package: &str) -> Option<&HashMap<String, Function>> {
        self.packages.get(&package.to_lowercase())
    }

    /// The package names.
    pub fn packages(&self) -> impl Iterator<Item = &str> {
        self.packages.keys().map(String::as_str)
    }

    /// Every function, with its package.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Function)> {
        self.packages
            .iter()
            .flat_map(|(package, functions)| functions.values().map(move |f| (package.as_str(), f)))
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.packages.values().map(HashMap::len).sum()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
