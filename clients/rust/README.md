# Rust Client

Reads the parsed data from the `dist` branch of this repository: commands,
event handlers, script functions of the base game and of mods, and config
references.

## Usage

```toml
[dependencies]
arma3-wiki = "0.8"
```

```rs
use arma3_wiki::Wiki;

// The latest data from GitHub (cached for 6 hours), or the copy embedded at
// build time if that fails. `Wiki::load_dist()` uses only the embedded copy.
let wiki = Wiki::load(false);

// Commands, by name in any case
let set_rain = wiki.commands().get("setRain");

// Event handlers, by id: every namespace that has one
for (namespace, handler) in wiki.event_handler("HandleDamage") {
    println!("{namespace}: {} arguments", handler.params().len());
}

// Functions, by name in any case, from any package
let spawn_group = wiki.functions().get("BIS_fnc_spawnGroup");
// or with the package it is in: "arma3" (BIS_fnc_* / BIN_fnc_*), "ace", "cba", "acre", "zen"
if let Some((package, function)) = wiki.functions().find("ace_common_fnc_isPlayer") {
    // public: false for a mod's internal functions
    println!("{package} {} public: {}", function.name(), function.public());
}
let pfh = wiki.functions().get_in("cba", "CBA_fnc_addPerFrameHandler");

// Localized strings, by id in any case (`$STR_...` works too). Loaded on first
// use, from the git checkout only: the embedded copy does not include them.
if let Some(key) = wiki.stringtables().get("STR_A3_radio_b") {
    println!("{:?} from {:?}", key.english(), wiki.stringtables().source(&key.id));
}
// Translations are only parsed for the keys you get: search with `ids()`,
// `iter()` parses all of them
let radio = wiki.stringtables().ids().filter(|id| id.starts_with("str_a3_radio_"));

// Config references: the properties of the classes in CfgVehicles,
// CfgWeapons, CfgAmmo and CfgMagazines, for completion and type checks
let names = wiki.config().complete("CfgVehicles", "scope"); // scope, scopeCurator, ...
for property in wiki.config().lookup("CfgVehicles", "driverAction") {
    // `...Action`: String
    println!("{}: {}", property.name, property.typ);
}
use arma3_wiki::model::{ConfigType, ConfigValue};
assert!(!ConfigType::Integer.accepts(&ConfigValue::String("abc")));
```

Config references come from the BI wiki's config reference pages. Those are
old and loose about types, so `ConfigType::accepts` is lenient (an `Integer`
takes any number; an array type checks only that the value is an array).

A function's `syntax()` uses the same model as a command's: the call is
`Call::Unary` with the arguments passed to the function (`[a, b] call fnc`)
as the right-hand side, or `Call::Nular` when it takes none.

Without the default `remote` feature the client has no git dependency and
uses only the embedded copy.
