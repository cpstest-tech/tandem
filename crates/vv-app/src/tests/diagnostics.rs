use super::*;

#[test]
fn report_includes_version_platform_and_encoders() {
    let settings = crate::settings::Settings::default();
    let text = report(&settings);
    assert!(text.contains(&format!("Tandem v{}", env!("VV_VERSION"))));
    assert!(text.contains(std::env::consts::OS));
    assert!(text.contains("Available video encoders:"));
    assert!(text.contains("Available audio formats:"));
}
