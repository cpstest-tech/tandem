use super::*;

#[test]
fn inventory_detects_installed_models_and_sizes() {
    let dir = std::env::temp_dir().join(format!("vv-models-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let whisper = vv_transcribe::model_path(&dir, vv_transcribe::Model::Small);
    std::fs::write(&whisper, vec![0u8; 4096]).unwrap();

    let entries = inventory(&dir);
    assert_eq!(entries.len(), 4);
    assert_eq!(total_installed_bytes(&entries), 4096);
    assert!(entries.iter().any(|e| e.actual_bytes == Some(4096)));
    assert!(entries.iter().any(|e| e.actual_bytes.is_none()));

    let _ = std::fs::remove_dir_all(&dir);
}
