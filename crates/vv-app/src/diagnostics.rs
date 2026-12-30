//! Local diagnostic report builder (no network calls, no telemetry).

use std::fmt::Write;
use std::path::PathBuf;

use vv_media::{AudioFileFormat, VideoCodec};

pub(crate) fn crash_log_path() -> Option<PathBuf> {
    crate::library::Library::default_root()
        .and_then(|root| root.parent().map(|dir| dir.join("crash.log")))
}

pub(crate) fn report(settings: &crate::settings::Settings) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Tandem v{}", env!("VV_VERSION"));
    let _ = writeln!(
        out,
        "OS: {} ({})",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let _ = writeln!(out, "UI locale: {}", &*rust_i18n::locale());
    let _ = writeln!(
        out,
        "Models dir: {}",
        crate::subtitles::models_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "(unavailable)".into())
    );
    let _ = writeln!(
        out,
        "HW decode enabled: {:?}",
        crate::hw_decode::export_choices()
    );
    let _ = writeln!(
        out,
        "GPU preview scale: {:?}, proxy enabled: {}",
        settings.preview_resolution, settings.proxy_enabled
    );

    let video_codecs: Vec<String> = VideoCodec::all_choices()
        .iter()
        .filter_map(|c| {
            let state = match c.availability() {
                Some(true) => "ok",
                Some(false) => "unavailable",
                None => "pending",
            };
            (state == "ok").then(|| format!("{c:?}"))
        })
        .collect();
    let _ = writeln!(
        out,
        "Available video encoders: {}",
        if video_codecs.is_empty() {
            "(none probed yet)".to_owned()
        } else {
            video_codecs.join(", ")
        }
    );

    let audio_formats: Vec<String> = AudioFileFormat::ALL
        .iter()
        .filter(|f| f.is_available())
        .map(|f| format!("{f:?}"))
        .collect();
    let _ = writeln!(
        out,
        "Available audio formats: {}",
        if audio_formats.is_empty() {
            "(none)".to_owned()
        } else {
            audio_formats.join(", ")
        }
    );

    if let Some(path) = crash_log_path()
        && let Ok(text) = std::fs::read_to_string(&path)
    {
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(60);
        let _ = writeln!(
            out,
            "\n--- crash.log (last {} lines) ---",
            lines.len() - start
        );
        for line in &lines[start..] {
            let _ = writeln!(out, "{line}");
        }
    } else {
        let _ = writeln!(out, "\ncrash.log: none");
    }
    out
}

#[cfg(test)]
#[path = "tests/diagnostics.rs"]
mod tests;
