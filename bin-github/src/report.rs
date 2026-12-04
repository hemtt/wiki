use arma3_wiki_model::{EventHandler, EventHandlerNamespace, ParsedEventHandler, Version};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct Report {
    passed_commands: Vec<String>,
    partial_commands: Vec<String>,
    failed_commands: IndexMap<String, Vec<String>>,
    outdated_commands: Vec<String>,
    /// Commands whose file was deleted from dist: no longer in the scripting
    /// commands category (or listed in broken.txt).
    #[serde(default)]
    removed_commands: Vec<String>,

    unknown_types_commands: Vec<(String, String)>,

    passed_event_handlers: IndexMap<EventHandlerNamespace, Vec<ParsedEventHandler>>,
    failed_event_handlers: IndexMap<EventHandlerNamespace, Vec<EventHandler>>,
    outdated_event_handlers: IndexMap<EventHandlerNamespace, Vec<ParsedEventHandler>>,
    /// `namespace/id` of handlers whose file was deleted from dist: no longer
    /// documented.
    #[serde(default)]
    removed_event_handlers: Vec<String>,

    /// Functions are `package/name`: `arma3/BIS_fnc_setTask`, `ace/ace_common_fnc_x`.
    #[serde(default)]
    passed_functions: Vec<String>,
    #[serde(default)]
    partial_functions: Vec<String>,
    #[serde(default)]
    failed_functions: IndexMap<String, Vec<String>>,
    #[serde(default)]
    outdated_functions: Vec<String>,
    #[serde(default)]
    removed_functions: Vec<String>,
    /// The commit each mod's functions were read from.
    #[serde(default)]
    mod_commits: IndexMap<String, String>,

    updated_version: Option<Version>,
}

impl Report {
    #[must_use]
    pub fn new(updated_version: Option<Version>) -> Self {
        Self {
            passed_commands: Vec::new(),
            partial_commands: Vec::new(),
            failed_commands: IndexMap::new(),
            outdated_commands: Vec::new(),
            removed_commands: Vec::new(),

            unknown_types_commands: Vec::new(),

            passed_event_handlers: IndexMap::new(),
            failed_event_handlers: IndexMap::new(),
            outdated_event_handlers: IndexMap::new(),
            removed_event_handlers: Vec::new(),
            passed_functions: Vec::new(),
            partial_functions: Vec::new(),
            failed_functions: IndexMap::new(),
            outdated_functions: Vec::new(),
            removed_functions: Vec::new(),
            mod_commits: IndexMap::new(),

            updated_version,
        }
    }

    pub fn sort(&mut self) {
        self.passed_commands.sort();
        self.partial_commands.sort();
        self.failed_commands.sort_keys();
        self.outdated_commands.sort();
        self.removed_commands.sort();
        self.removed_event_handlers.sort();
        self.passed_functions.sort();
        self.partial_functions.sort();
        self.failed_functions.sort_keys();
        self.outdated_functions.sort();
        self.removed_functions.sort();
        self.mod_commits.sort_keys();

        self.passed_event_handlers.sort_keys();
        for handlers in self.passed_event_handlers.values_mut() {
            handlers.sort();
        }
        self.failed_event_handlers.sort_keys();
        for handlers in self.failed_event_handlers.values_mut() {
            handlers.sort();
        }
        self.outdated_event_handlers.sort_keys();
        for handlers in self.outdated_event_handlers.values_mut() {
            handlers.sort();
        }
    }

    pub fn add_passed_command(&mut self, command: String) {
        self.passed_commands.push(command);
    }

    pub fn add_partial_command(&mut self, command: String) {
        self.partial_commands.push(command);
    }

    pub fn add_failed_command(&mut self, command: String, error: String) {
        self.failed_commands.entry(command).or_default().push(error);
    }

    pub fn add_outdated_command(&mut self, command: String) {
        self.outdated_commands.push(command);
    }

    #[must_use]
    pub fn removed_commands(&self) -> &[String] {
        &self.removed_commands
    }

    pub fn add_removed_command(&mut self, command: String) {
        self.removed_commands.push(command);
    }

    #[must_use]
    pub fn removed_event_handlers(&self) -> &[String] {
        &self.removed_event_handlers
    }

    /// `namespace/id`
    pub fn add_removed_event_handler(&mut self, path_id: String) {
        self.removed_event_handlers.push(path_id);
    }

    pub fn add_unknown_type_command(&mut self, command: String, error: String) {
        self.unknown_types_commands.push((command, error));
    }

    #[must_use]
    pub const fn updated_version(&self) -> Option<&Version> {
        self.updated_version.as_ref()
    }

    #[must_use]
    pub fn passed_commands(&self) -> &[String] {
        &self.passed_commands
    }

    #[must_use]
    pub fn partial_commands(&self) -> &[String] {
        &self.partial_commands
    }

    #[must_use]
    pub const fn failed_commands(&self) -> &IndexMap<String, Vec<String>> {
        &self.failed_commands
    }

    #[must_use]
    pub fn outdated_commands(&self) -> &[String] {
        &self.outdated_commands
    }

    #[must_use]
    pub fn unknown_types_commands(&self) -> &[(String, String)] {
        &self.unknown_types_commands
    }

    #[must_use]
    pub const fn passed_event_handlers(
        &self,
    ) -> &IndexMap<EventHandlerNamespace, Vec<ParsedEventHandler>> {
        &self.passed_event_handlers
    }

    #[must_use]
    pub const fn failed_event_handlers(
        &self,
    ) -> &IndexMap<EventHandlerNamespace, Vec<EventHandler>> {
        &self.failed_event_handlers
    }

    #[must_use]
    pub const fn outdated_event_handlers(
        &self,
    ) -> &IndexMap<EventHandlerNamespace, Vec<ParsedEventHandler>> {
        &self.outdated_event_handlers
    }

    pub fn add_passed_event_handler(
        &mut self,
        ns: EventHandlerNamespace,
        handler: ParsedEventHandler,
    ) {
        self.passed_event_handlers
            .entry(ns)
            .or_default()
            .push(handler);
    }

    pub fn add_failed_event_handler(&mut self, ns: EventHandlerNamespace, handler: EventHandler) {
        self.failed_event_handlers
            .entry(ns)
            .or_default()
            .push(handler);
    }

    pub fn add_outdated_event_handler(
        &mut self,
        ns: EventHandlerNamespace,
        handler: ParsedEventHandler,
    ) {
        self.outdated_event_handlers
            .entry(ns)
            .or_default()
            .push(handler);
    }

    pub fn add_passed_function(&mut self, id: String) {
        self.passed_functions.push(id);
    }

    pub fn add_partial_function(&mut self, id: String) {
        self.partial_functions.push(id);
    }

    pub fn add_failed_function(&mut self, id: String, error: String) {
        self.failed_functions.entry(id).or_default().push(error);
    }

    pub fn add_outdated_function(&mut self, id: String) {
        self.outdated_functions.push(id);
    }

    pub fn add_removed_function(&mut self, id: String) {
        self.removed_functions.push(id);
    }

    pub fn set_mod_commit(&mut self, package: String, commit: String) {
        self.mod_commits.insert(package, commit);
    }

    #[must_use]
    pub fn passed_functions(&self) -> &[String] {
        &self.passed_functions
    }

    #[must_use]
    pub fn partial_functions(&self) -> &[String] {
        &self.partial_functions
    }

    #[must_use]
    pub const fn failed_functions(&self) -> &IndexMap<String, Vec<String>> {
        &self.failed_functions
    }

    /// `package/name` of the functions whose file changed.
    #[must_use]
    pub fn outdated_functions(&self) -> &[String] {
        &self.outdated_functions
    }

    #[must_use]
    pub fn removed_functions(&self) -> &[String] {
        &self.removed_functions
    }

    #[must_use]
    pub const fn mod_commits(&self) -> &IndexMap<String, String> {
        &self.mod_commits
    }
}
