use super::*;

#[test]
fn mask_api_key_hides_middle_and_short_keys() {
    assert_eq!(mask_api_key("AIzaSyAbCdEfGhIjKlMnOpQr1234"), "AIza••••1234");
    assert_eq!(mask_api_key("short"), "••••");
    assert_eq!(mask_api_key("  12345678  "), "••••");
    assert_eq!(mask_api_key("  AIza9999xyzQ  "), "AIza••••xyzQ");
}

#[test]
fn ordered_providers_includes_every_provider_once() {
    let ordered = ordered_providers();
    assert_eq!(ordered.len(), Provider::ALL.len());
    for provider in Provider::ALL {
        assert_eq!(ordered.iter().filter(|&&p| p == provider).count(), 1);
    }
    assert_eq!(ordered[0], Provider::Antigravity);
}

#[test]
fn section_all_places_ai_before_integrations() {
    let ai_idx = Section::ALL
        .iter()
        .position(|&s| s == Section::AiProviders)
        .unwrap();
    let int_idx = Section::ALL
        .iter()
        .position(|&s| s == Section::Integrations)
        .unwrap();
    assert!(ai_idx < int_idx);
}
