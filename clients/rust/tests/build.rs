#![cfg(feature = "remote")]

use arma3_wiki::{Wiki, functions::ARMA3, model::EventHandlerNamespace};

#[test]
fn build() {
    let wiki = Wiki::load_git(true).expect("Failed to load wiki");

    let set_rain = wiki
        .commands()
        .get("setRain")
        .expect("Failed to get command setRain");
    assert_eq!(set_rain.name(), "setRain");
    assert!(set_rain.syntax()[0].is_binary());

    let handlers = wiki.event_handler("HandleDamage");
    assert!(
        handlers
            .iter()
            .any(|(ns, _)| *ns == EventHandlerNamespace::Standard)
    );

    let (package, spawn_group) = wiki
        .functions()
        .find("bis_fnc_spawngroup")
        .expect("Failed to get function BIS_fnc_spawnGroup");
    assert_eq!(package, ARMA3);
    assert_eq!(spawn_group.name(), "BIS_fnc_spawnGroup");

    for (package, name) in [
        ("ace", "ace_common_fnc_isPlayer"),
        ("cba", "CBA_fnc_addPerFrameHandler"),
        ("acre", "acre_api_fnc_setRadioChannel"),
        ("zen", "zen_custom_modules_fnc_register"),
    ] {
        let function = wiki
            .functions()
            .get_in(package, name)
            .unwrap_or_else(|| panic!("Failed to get {package} function {name}"));
        assert!(function.public(), "{name} is public");
    }
}
