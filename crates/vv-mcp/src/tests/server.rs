use super::*;
use crate::run_headless;
use rmcp::ClientHandler;
use rmcp::model::{CallToolRequestParams, ClientConfig};

#[derive(Clone, Default)]
struct Client;

impl ClientHandler for Client {
    fn get_info(&self) -> ClientConfig {
        ClientConfig::default()
    }
}

fn text(result: &CallToolResult) -> &str {
    result.content[0]
        .as_text()
        .map(|t| t.text.as_str())
        .unwrap()
}

#[tokio::test]
async fn tools_are_listed_with_schemas_and_errors_are_tool_errors() {
    let (handle, inbox) = channel(|| {});
    let host = std::thread::spawn(move || {
        run_headless(Session::default(), inbox);
    });
    let (server_io, client_io) = tokio::io::duplex(64 * 1024);
    let server = tokio::spawn(async move {
        let service = VenturiServer::new(handle).serve(server_io).await?;
        service.waiting().await?;
        Ok::<(), Box<dyn std::error::Error + Send + Sync>>(())
    });
    let client = Client.serve(client_io).await.unwrap();

    let info = client.peer_info().unwrap();
    assert_eq!(info.server_info.as_ref().unwrap().name, "tandem");
    let tools = client.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), 122);
    for expected in [
        "enhance_voice",
        "list_export_presets",
        "list_style_packs",
        "apply_style_pack",
        "plan_broll",
        "magic_edit",
        "measure_loudness",
        "analyze_reference",
        "set_clip_speed",
        "generate_captions",
        "apply_subtitle_template",
        "apply_filter",
        "set_title_style",
        "batch_edit",
        "list_library",
        "insert_library_item",
        "generate_infographic",
        "list_infographics",
        "render_infographic_tsx",
        "slip_clips",
        "replace_clip_media",
        "close_all_gaps",
        "set_clips_reversed",
        "remove_track",
        "set_timeline_settings",
        "copy_clip_attributes",
        "get_history",
        "create_folder",
        "set_color_grade",
        "set_clip_filter",
        "set_clip_canvas",
        "set_clip_blend_mode",
        "set_clip_cutout",
        "set_clip_motion",
        "set_clip_voice",
        "get_captions",
        "edit_caption_line",
        "import_srt",
        "export_srt",
        "list_subtitle_templates",
        "list_text_anim_presets",
        "set_beat_markers",
        "add_audio_effect",
        "render_media_frame",
        "detect_silences",
        "revise_infographic",
        "cancel_infographic",
        "delete_infographic",
        "check_safe_zones",
    ] {
        assert!(
            tools.iter().any(|tool| tool.name == expected),
            "missing tool {expected}"
        );
    }
    let delete_ranges = tools.iter().find(|t| t.name == "delete_ranges").unwrap();
    assert!(delete_ranges.input_schema.contains_key("properties"));

    let project = client
        .call_tool(CallToolRequestParams::new("get_project"))
        .await
        .unwrap();
    assert_eq!(project.is_error, Some(false));
    assert!(text(&project).contains("\"timelines\": []"));

    let failed = client
        .call_tool(
            CallToolRequestParams::new("get_timeline").with_arguments(
                serde_json::json!({ "timeline_id": "5" })
                    .as_object()
                    .unwrap()
                    .clone(),
            ),
        )
        .await
        .unwrap();
    assert_eq!(failed.is_error, Some(true));
    assert_eq!(text(&failed), "unknown timeline id \"5\"");

    client.cancel().await.unwrap();
    let _ = server.await;
    host.join().unwrap();
}
