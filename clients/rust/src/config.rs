use std::collections::HashMap;

use arma3_wiki_model::{ConfigProperty, ConfigReference};

/// The config references (`CfgVehicles`, `CfgWeapons`, ...): the properties a
/// class in each root class can have, with their types.
#[derive(Debug, Default)]
pub struct ConfigReferences {
    /// lowercase root -> reference
    references: HashMap<String, ConfigReference>,
}

impl ConfigReferences {
    pub fn insert(&mut self, reference: ConfigReference) {
        self.references
            .insert(reference.name.to_lowercase(), reference);
    }

    /// The reference of a root class, in any case: `cfgVehicles`.
    #[must_use]
    pub fn get(&self, root: &str) -> Option<&ConfigReference> {
        self.references.get(&root.to_lowercase())
    }

    /// Every documented property a name can be under a root class.
    #[must_use]
    pub fn lookup<'a>(&'a self, root: &str, name: &'a str) -> Vec<&'a ConfigProperty> {
        self.get(root).map_or_default(|r| r.lookup(name).collect())
    }

    /// Property names under a root class that start with `prefix`, in any case.
    #[must_use]
    pub fn complete(&self, root: &str, prefix: &str) -> Vec<&str> {
        self.get(root).map_or_default(|r| r.complete(prefix))
    }

    pub fn iter(&self) -> impl Iterator<Item = &ConfigReference> {
        self.references.values()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.references.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.references.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use arma3_wiki_model::ConfigReference;

    use super::ConfigReferences;

    #[test]
    fn finds_by_root_in_any_case() {
        let reference: ConfigReference = serde_yaml::from_str(
            "name: CfgVehicles\npage: CfgVehicles Config Reference\nproperties:\n- name: scope\n  type: Integer\n- name: ...Action\n  type: String\n  examples: [driverAction]\n",
        )
        .expect("a reference");
        let mut references = ConfigReferences::default();
        references.insert(reference);
        assert!(references.get("cfgvehicles").is_some());
        assert_eq!(
            references.complete("CfgVehicles", "dri"),
            vec!["driverAction"]
        );
        assert_eq!(references.lookup("CfgVehicles", "gunnerAction").len(), 1);
        assert_eq!(references.lookup("CfgWeapons", "scope"), Vec::<&_>::new());
    }
}
