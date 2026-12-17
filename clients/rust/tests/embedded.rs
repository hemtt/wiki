use arma3_wiki::{Wiki, model::EventHandlerNamespace};

#[test]
fn embedded() {
    let wiki = Wiki::load_dist();
    assert!(wiki.commands().get("setRain").is_some());
    assert!(
        wiki.event_handler("HandleDamage")
            .iter()
            .any(|(ns, _)| *ns == EventHandlerNamespace::Standard)
    );
    assert!(wiki.config().get("CfgVehicles").is_some());
}
