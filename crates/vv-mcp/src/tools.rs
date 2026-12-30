//! The tools and their arguments. Argument structs derive `JsonSchema`: the
//! MCP layer publishes them as the tools' input schemas.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum ToolCall {
    GetProject,
    GetTimeline(TimelineArgs),
    GetClip(ClipArgs),
    NewProject,
    OpenProject(OpenProjectArgs),
    SaveProject(SaveProjectArgs),
    ImportMedia(ImportMediaArgs),
    ImportOtio(ImportOtioArgs),
    ExportOtio(ExportOtioArgs),
    CreateTimeline(CreateTimelineArgs),
    AddTrack(AddTrackArgs),
    SetTrack(SetTrackArgs),
    InsertClip(InsertClipArgs),
    Split(SplitArgs),
    DeleteClips(DeleteClipsArgs),
    DeleteRanges(DeleteRangesArgs),
    MoveClips(MoveClipsArgs),
    TrimClip(TrimClipArgs),
    SetClipSpeed(SetClipSpeedArgs),
    FreezeClips(FreezeClipsArgs),
    SetKeyframe(SetKeyframeArgs),
    RemoveKeyframe(RemoveKeyframeArgs),
    MoveKeyframe(MoveKeyframeArgs),
    SetKeyframeInterpolation(SetKeyframeInterpolationArgs),
    MakeCompound(ClipsArgs),
    UngroupCompound(ClipArgs),
    SetClipEffects(SetClipEffectsArgs),
    SetCrossTransition(SetCrossTransitionArgs),
    ListAssets,
    RenameTimeline(RenameTimelineArgs),
    DuplicateTimeline(RenameTimelineArgs),
    SetMixer(SetMixerArgs),
    SetMixerEffects(SetMixerEffectsArgs),
    SetClipProperties(SetClipPropertiesArgs),
    AddTitle(AddTitleArgs),
    AddSolidColor(AddSolidColorArgs),
    AddAdjustmentClip(AddAdjustmentClipArgs),
    LinkClips(ClipsArgs),
    UnlinkClips(ClipsArgs),
    AddMarker(AddMarkerArgs),
    EditMarker(EditMarkerArgs),
    DeleteMarker(MarkerArgs),
    GetMarkers(TimelineArgs),
    SetClipColor(SetClipColorArgs),
    SetClipMasks(SetClipMasksArgs),
    SetTransition(SetTransitionArgs),
    RenderFrame(RenderFrameArgs),
    GetAudioLevels(AudioLevelsArgs),
    Transcribe(TranscribeArgs),
    AnalyzeReference(AnalyzeReferenceArgs),
    Export(ExportArgs),
    ExportStatus(JobArgs),
    CancelExport(JobArgs),
    Undo,
    Redo,
    GetState,
    ScreenshotUi,
    SetActiveTimeline(TimelineArgs),
    SetPlayhead(SetPlayheadArgs),
    SetPlayback(SetPlaybackArgs),
    StartAiClips(StartAiClipsArgs),
    GetAiClips,
    SelectAiClips(SelectAiClipsArgs),
    InsertAiClips(InsertAiClipsArgs),
    ListStickers(ListStickersArgs),
    InsertSticker(InsertStickerArgs),
    GenerateCaptions(GenerateCaptionsArgs),
    ApplySubtitleTemplate(ApplySubtitleTemplateArgs),
    ApplyFilter(ApplyFilterArgs),
    SetTitleStyle(SetTitleStyleArgs),
    BatchEdit(BatchEditArgs),
    ListLibrary(ListLibraryArgs),
    InsertLibraryItem(InsertLibraryItemArgs),
    GenerateInfographic(GenerateInfographicArgs),
    ListInfographics(ListInfographicsArgs),
    RenderInfographicTsx(RenderInfographicTsxArgs),
    // Wave 2: full editor surface
    SlipClips(SlipClipsArgs),
    ReplaceClipMedia(ReplaceClipMediaArgs),
    CloseAllGaps(CloseAllGapsArgs),
    SetClipsReversed(SetClipsReversedArgs),
    RemoveTrack(RemoveTrackArgs),
    SetTimelineSettings(SetTimelineSettingsArgs),
    CopyClipAttributes(CopyClipAttributesArgs),
    GetHistory,
    CreateFolder(CreateFolderArgs),
    RenameFolder(RenameFolderArgs),
    MoveFolder(MoveFolderArgs),
    DeleteFolder(FolderArgs),
    MoveMediaToFolder(MoveMediaToFolderArgs),
    RemoveMedia(MediaIdArgs),
    RelinkMedia(RelinkMediaArgs),
    SetMediaTags(SetMediaTagsArgs),
    SetColorGrade(SetColorGradeArgs),
    SetClipFilter(SetClipFilterArgs),
    SetClipCanvas(SetClipCanvasArgs),
    SetClipBlendMode(SetClipBlendModeArgs),
    SetClipCutout(SetClipCutoutArgs),
    SetClipMotion(SetClipMotionArgs),
    SetClipVoice(SetClipVoiceArgs),
    GetCaptions(TimelineArgs),
    EditCaptionLine(EditCaptionLineArgs),
    ImportSrt(ImportSrtArgs),
    ExportSrt(ExportSrtArgs),
    ListSubtitleTemplates,
    ListTextAnimPresets,
    SetBeatMarkers(SetBeatMarkersArgs),
    AddAudioEffect(AddAudioEffectArgs),
    RemoveAudioEffect(RemoveAudioEffectArgs),
    MoveAudioEffect(MoveAudioEffectArgs),
    RenderMediaFrame(RenderMediaFrameArgs),
    DetectSilences(DetectSilencesArgs),
    ReviseInfographic(ReviseInfographicArgs),
    CancelInfographic(JobArgs),
    DeleteInfographic(JobArgs),
    CheckSafeZones(CheckSafeZonesArgs),
    EnhanceVoice(EnhanceVoiceArgs),
    ListExportPresets,
    ListStylePacks,
    ApplyStylePack(ApplyStylePackArgs),
    PlanBroll(PlanBrollArgs),
    MagicEdit(MagicEditArgs),
    MeasureLoudness(MeasureLoudnessArgs),
}

impl ToolCall {
    pub fn name(&self) -> &'static str {
        match self {
            ToolCall::GetProject => "get_project",
            ToolCall::GetTimeline(_) => "get_timeline",
            ToolCall::GetClip(_) => "get_clip",
            ToolCall::NewProject => "new_project",
            ToolCall::OpenProject(_) => "open_project",
            ToolCall::SaveProject(_) => "save_project",
            ToolCall::ImportMedia(_) => "import_media",
            ToolCall::ImportOtio(_) => "import_otio",
            ToolCall::ExportOtio(_) => "export_otio",
            ToolCall::CreateTimeline(_) => "create_timeline",
            ToolCall::AddTrack(_) => "add_track",
            ToolCall::SetTrack(_) => "set_track",
            ToolCall::InsertClip(_) => "insert_clip",
            ToolCall::Split(_) => "split",
            ToolCall::DeleteClips(_) => "delete_clips",
            ToolCall::DeleteRanges(_) => "delete_ranges",
            ToolCall::MoveClips(_) => "move_clips",
            ToolCall::TrimClip(_) => "trim_clip",
            ToolCall::SetClipSpeed(_) => "set_clip_speed",
            ToolCall::FreezeClips(_) => "freeze_clips",
            ToolCall::SetKeyframe(_) => "set_keyframe",
            ToolCall::RemoveKeyframe(_) => "remove_keyframe",
            ToolCall::MoveKeyframe(_) => "move_keyframe",
            ToolCall::SetKeyframeInterpolation(_) => "set_keyframe_interpolation",
            ToolCall::MakeCompound(_) => "make_compound",
            ToolCall::UngroupCompound(_) => "ungroup_compound",
            ToolCall::SetClipEffects(_) => "set_clip_effects",
            ToolCall::SetCrossTransition(_) => "set_cross_transition",
            ToolCall::ListAssets => "list_assets",
            ToolCall::RenameTimeline(_) => "rename_timeline",
            ToolCall::DuplicateTimeline(_) => "duplicate_timeline",
            ToolCall::SetMixer(_) => "set_mixer",
            ToolCall::SetMixerEffects(_) => "set_mixer_effects",
            ToolCall::SetClipProperties(_) => "set_clip_properties",
            ToolCall::AddTitle(_) => "add_title",
            ToolCall::AddSolidColor(_) => "add_solid_color",
            ToolCall::AddAdjustmentClip(_) => "add_adjustment_clip",
            ToolCall::LinkClips(_) => "link_clips",
            ToolCall::UnlinkClips(_) => "unlink_clips",
            ToolCall::AddMarker(_) => "add_marker",
            ToolCall::EditMarker(_) => "edit_marker",
            ToolCall::DeleteMarker(_) => "delete_marker",
            ToolCall::GetMarkers(_) => "get_markers",
            ToolCall::SetClipColor(_) => "set_clip_color",
            ToolCall::SetClipMasks(_) => "set_clip_masks",
            ToolCall::SetTransition(_) => "set_transition",
            ToolCall::RenderFrame(_) => "render_frame",
            ToolCall::GetAudioLevels(_) => "get_audio_levels",
            ToolCall::Transcribe(_) => "transcribe",
            ToolCall::AnalyzeReference(_) => "analyze_reference",
            ToolCall::Export(_) => "export",
            ToolCall::ExportStatus(_) => "export_status",
            ToolCall::CancelExport(_) => "cancel_export",
            ToolCall::Undo => "undo",
            ToolCall::Redo => "redo",
            ToolCall::GetState => "get_state",
            ToolCall::ScreenshotUi => "screenshot_ui",
            ToolCall::SetActiveTimeline(_) => "set_active_timeline",
            ToolCall::SetPlayhead(_) => "set_playhead",
            ToolCall::SetPlayback(_) => "set_playback",
            ToolCall::StartAiClips(_) => "start_ai_clips",
            ToolCall::GetAiClips => "get_ai_clips",
            ToolCall::SelectAiClips(_) => "select_ai_clips",
            ToolCall::InsertAiClips(_) => "insert_ai_clips",
            ToolCall::ListStickers(_) => "list_stickers",
            ToolCall::InsertSticker(_) => "insert_sticker",
            ToolCall::GenerateCaptions(_) => "generate_captions",
            ToolCall::ApplySubtitleTemplate(_) => "apply_subtitle_template",
            ToolCall::ApplyFilter(_) => "apply_filter",
            ToolCall::SetTitleStyle(_) => "set_title_style",
            ToolCall::BatchEdit(_) => "batch_edit",
            ToolCall::ListLibrary(_) => "list_library",
            ToolCall::InsertLibraryItem(_) => "insert_library_item",
            ToolCall::GenerateInfographic(_) => "generate_infographic",
            ToolCall::ListInfographics(_) => "list_infographics",
            ToolCall::RenderInfographicTsx(_) => "render_infographic_tsx",
            ToolCall::SlipClips(_) => "slip_clips",
            ToolCall::ReplaceClipMedia(_) => "replace_clip_media",
            ToolCall::CloseAllGaps(_) => "close_all_gaps",
            ToolCall::SetClipsReversed(_) => "set_clips_reversed",
            ToolCall::RemoveTrack(_) => "remove_track",
            ToolCall::SetTimelineSettings(_) => "set_timeline_settings",
            ToolCall::CopyClipAttributes(_) => "copy_clip_attributes",
            ToolCall::GetHistory => "get_history",
            ToolCall::CreateFolder(_) => "create_folder",
            ToolCall::RenameFolder(_) => "rename_folder",
            ToolCall::MoveFolder(_) => "move_folder",
            ToolCall::DeleteFolder(_) => "delete_folder",
            ToolCall::MoveMediaToFolder(_) => "move_media_to_folder",
            ToolCall::RemoveMedia(_) => "remove_media",
            ToolCall::RelinkMedia(_) => "relink_media",
            ToolCall::SetMediaTags(_) => "set_media_tags",
            ToolCall::SetColorGrade(_) => "set_color_grade",
            ToolCall::SetClipFilter(_) => "set_clip_filter",
            ToolCall::SetClipCanvas(_) => "set_clip_canvas",
            ToolCall::SetClipBlendMode(_) => "set_clip_blend_mode",
            ToolCall::SetClipCutout(_) => "set_clip_cutout",
            ToolCall::SetClipMotion(_) => "set_clip_motion",
            ToolCall::SetClipVoice(_) => "set_clip_voice",
            ToolCall::GetCaptions(_) => "get_captions",
            ToolCall::EditCaptionLine(_) => "edit_caption_line",
            ToolCall::ImportSrt(_) => "import_srt",
            ToolCall::ExportSrt(_) => "export_srt",
            ToolCall::ListSubtitleTemplates => "list_subtitle_templates",
            ToolCall::ListTextAnimPresets => "list_text_anim_presets",
            ToolCall::SetBeatMarkers(_) => "set_beat_markers",
            ToolCall::AddAudioEffect(_) => "add_audio_effect",
            ToolCall::RemoveAudioEffect(_) => "remove_audio_effect",
            ToolCall::MoveAudioEffect(_) => "move_audio_effect",
            ToolCall::RenderMediaFrame(_) => "render_media_frame",
            ToolCall::DetectSilences(_) => "detect_silences",
            ToolCall::ReviseInfographic(_) => "revise_infographic",
            ToolCall::CancelInfographic(_) => "cancel_infographic",
            ToolCall::DeleteInfographic(_) => "delete_infographic",
            ToolCall::CheckSafeZones(_) => "check_safe_zones",
            ToolCall::EnhanceVoice(_) => "enhance_voice",
            ToolCall::ListExportPresets => "list_export_presets",
            ToolCall::ListStylePacks => "list_style_packs",
            ToolCall::ApplyStylePack(_) => "apply_style_pack",
            ToolCall::PlanBroll(_) => "plan_broll",
            ToolCall::MagicEdit(_) => "magic_edit",
            ToolCall::MeasureLoudness(_) => "measure_loudness",
        }
    }

    /// Whether the call changes the project (or what the editor shows): an
    /// editor host holds these while the user is in the middle of a gesture.
    pub fn mutates(&self) -> bool {
        !matches!(
            self,
            ToolCall::GetProject
                | ToolCall::GetTimeline(_)
                | ToolCall::GetClip(_)
                | ToolCall::GetMarkers(_)
                | ToolCall::RenderFrame(_)
                | ToolCall::GetAudioLevels(_)
                | ToolCall::Transcribe(_)
                | ToolCall::AnalyzeReference(_)
                | ToolCall::ExportStatus(_)
                | ToolCall::CancelExport(_)
                | ToolCall::GetState
                | ToolCall::ScreenshotUi
                | ToolCall::ListAssets
                | ToolCall::GetAiClips
                | ToolCall::ListStickers(_)
                | ToolCall::ListLibrary(_)
                | ToolCall::ListInfographics(_)
                | ToolCall::GetHistory
                | ToolCall::GetCaptions(_)
                | ToolCall::ExportSrt(_)
                | ToolCall::ListSubtitleTemplates
                | ToolCall::ListTextAnimPresets
                | ToolCall::RenderMediaFrame(_)
                | ToolCall::DetectSilences(_)
                | ToolCall::CancelInfographic(_)
                | ToolCall::CheckSafeZones(_)
                | ToolCall::ListExportPresets
                | ToolCall::ListStylePacks
                | ToolCall::MeasureLoudness(_)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct TimelineArgs {
    pub timeline_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetPlayheadArgs {
    pub frame: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetPlaybackArgs {
    pub playing: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct StartAiClipsArgs {
    pub media_id: String,
    #[serde(default)]
    pub prompt: String,
    /// 0 = 15-30 s, 1 = 30-60 s, 2 = 60-90 s.
    #[serde(default)]
    pub duration: usize,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct InsertAiClipsArgs {
    #[serde(default)]
    pub replace_previous: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SelectAiClipsArgs {
    pub indices: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct InsertStickerArgs {
    pub sticker_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ListStickersArgs {
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub offset: usize,
    /// Defaults to 100, maximum 500.
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ClipArgs {
    pub timeline_id: String,
    pub clip_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ClipsArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipSpeedArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Speed from 1 to 10000 percent.
    pub percent: f64,
    #[serde(default)]
    pub pitch_correction: bool,
    /// Move following material to follow the changed length. Defaults to true.
    #[serde(default = "yes")]
    pub ripple: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct FreezeClipsArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Timeline frame to hold, or null to unfreeze.
    #[serde(default)]
    pub frame: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScalarKeyframeParam {
    ZoomX,
    ZoomY,
    PositionX,
    PositionY,
    Rotation,
    AnchorX,
    AnchorY,
    CropLeft,
    CropTop,
    CropRight,
    CropBottom,
    CropSoftness,
    Opacity,
    GainDb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KeyframeInterpolationArg {
    Hold,
    Linear,
    EaseInOut,
    EaseIn,
    EaseOut,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetKeyframeArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_id: String,
    /// Frame in the clip's source coordinates, as returned by get_clip.
    pub frame: i64,
    pub parameter: ScalarKeyframeParam,
    pub value: f32,
    #[serde(default)]
    pub interpolation: Option<KeyframeInterpolationArg>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RemoveKeyframeArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_id: String,
    pub frame: i64,
    pub parameter: ScalarKeyframeParam,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MoveKeyframeArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_id: String,
    /// Current frame of the keyframe, in source frames.
    pub frame: i64,
    pub parameter: ScalarKeyframeParam,
    /// Destination frame, in source frames.
    pub to_frame: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetKeyframeInterpolationArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_id: String,
    pub frame: i64,
    pub parameter: ScalarKeyframeParam,
    pub interpolation: KeyframeInterpolationArg,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipEffectsArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_id: String,
    /// Complete effects object from get_clip, with the desired changes.
    pub effects: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetCrossTransitionArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub left_clip_id: String,
    pub right_clip_id: String,
    /// Complete transition object; null or omitted removes it.
    #[serde(default)]
    pub transition: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RenameTimelineArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetMixerArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Track name or `master`.
    pub channel: String,
    #[serde(default)]
    pub gain_db: Option<f32>,
    #[serde(default)]
    pub pan: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetMixerEffectsArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub channel: String,
    /// Complete effects array from get_timeline, with the desired changes.
    pub effects: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ImportOtioArgs {
    /// Path of an `.otio` file.
    pub path: String,
    /// When some of its media have the same file name as media already in
    /// the pool: `true` points the clips at the existing media, `false`
    /// (default) imports them again into a new folder.
    #[serde(default)]
    pub reuse_existing_media: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ExportOtioArgs {
    pub timeline_id: String,
    /// Output .otio file, replacing it if present.
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TrackKindArg {
    Video,
    Audio,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddTrackArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub kind: TrackKindArg,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetTrackArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Track name as in `get_timeline`: "V1", "A2", ...
    pub track: String,
    #[serde(default)]
    pub muted: Option<bool>,
    #[serde(default)]
    pub solo: Option<bool>,
    /// Locked tracks are left alone by every edit tool.
    #[serde(default)]
    pub locked: Option<bool>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct InsertClipArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub media_id: String,
    /// Timeline frame where the clip starts. What is already there is
    /// overwritten (shortened, split or removed).
    pub at: i64,
    /// First media frame used (media frames, not timeline frames). Default 0.
    #[serde(default)]
    pub source_in: Option<i64>,
    /// Media frame after the last one used. Default: the end of the media
    /// (5 s for an image).
    #[serde(default)]
    pub source_out: Option<i64>,
    /// Video track name ("V1", ...). Default: the first unlocked one, created
    /// if there is none.
    #[serde(default)]
    pub video_track: Option<String>,
    /// Audio track for the first audio stream ("A1", ...); the other streams
    /// go on the following unlocked audio tracks, created as needed.
    #[serde(default)]
    pub audio_track: Option<String>,
    /// Put the media's video on the timeline. Default true.
    #[serde(default = "yes")]
    pub video: bool,
    /// Put the media's audio streams on the timeline. Default true.
    #[serde(default = "yes")]
    pub audio: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SplitArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Timeline frame of the cut: the right halves start here.
    pub frame: i64,
    /// Only these clips; default every clip of the unlocked tracks crossing
    /// `frame`. Linked clips are not added automatically.
    #[serde(default)]
    pub clip_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct DeleteClipsArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Close the gaps, shifting everything after them on every unlocked
    /// track (their linked clips are deleted too). Default false.
    #[serde(default)]
    pub ripple: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct DeleteRangesArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// `[start, end)` timeline frame ranges; clips crossing an edge are cut
    /// there. Overlapping or touching ranges are merged.
    pub ranges: Vec<[i64; 2]>,
    /// Close the gaps on every unlocked track, keeping audio and video in
    /// sync. Default false.
    #[serde(default)]
    pub ripple: bool,
    /// Without `ripple`: only these tracks ("V1", "A1", ...). Default all
    /// unlocked tracks.
    #[serde(default)]
    pub tracks: Option<Vec<String>>,
    /// The ranges are frames of this media, not of the timeline: they are
    /// removed wherever that material is on the timeline (every use of it,
    /// wherever earlier cuts moved it). Without `ripple`, only the media's
    /// own clips are cut. The result lists the timeline ranges removed.
    #[serde(default)]
    pub media_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ClipMove {
    pub clip_id: String,
    /// New timeline start frame.
    pub start: i64,
    /// Destination track, of the same kind; default the current one.
    #[serde(default)]
    pub track: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MoveClipsArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// The moved clips overwrite what is at their destination. Linked clips
    /// are not moved along: list them too.
    pub moves: Vec<ClipMove>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum EdgeArg {
    Start,
    End,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct TrimClipArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_id: String,
    pub edge: EdgeArg,
    /// New timeline frame of that edge (`end` is exclusive). Growing over
    /// a neighbour overwrites it; the media's length is the limit.
    pub frame: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipPropertiesArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Percent, 0-100.
    #[serde(default)]
    pub opacity: Option<f32>,
    /// `[x, y]` displacement in timeline pixels from the center, Y up.
    #[serde(default)]
    pub position: Option<[f32; 2]>,
    /// `[x, y]` magnification, 1 = original size.
    #[serde(default)]
    pub scale: Option<[f32; 2]>,
    /// Degrees, clockwise.
    #[serde(default)]
    pub rotation: Option<f32>,
    /// Audio gain in dB, 0 = unchanged.
    #[serde(default)]
    pub gain_db: Option<f32>,
    /// A disabled clip is neither seen nor heard.
    #[serde(default)]
    pub disabled: Option<bool>,
    /// Fade in length, in timeline frames.
    #[serde(default)]
    pub fade_in: Option<i64>,
    /// Fade out length, in timeline frames.
    #[serde(default)]
    pub fade_out: Option<i64>,
    /// `[r, g, b, a]` in 0-1: the fill of a solid color clip. Not the clip's
    /// color on the timeline: that is `set_clip_color`.
    #[serde(default)]
    pub fill_color: Option<[f32; 4]>,
    /// Makes the clips track mattes: hidden, they cut out the layer below
    /// them (e.g. a title over a video, "luma": the video shows only through
    /// the letters). "none" makes them ordinary clips again.
    #[serde(default)]
    pub matte: Option<MatteArg>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MatteArg {
    None,
    Alpha,
    AlphaInverted,
    Luma,
    LumaInverted,
}

impl MatteArg {
    pub fn mode(self) -> Option<vv_core::MatteMode> {
        use vv_core::MatteMode as M;
        match self {
            Self::None => None,
            Self::Alpha => Some(M::Alpha),
            Self::AlphaInverted => Some(M::AlphaInverted),
            Self::Luma => Some(M::Luma),
            Self::LumaInverted => Some(M::LumaInverted),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddTitleArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub text: String,
    /// Timeline start frame; what is there on the track is overwritten.
    pub at: i64,
    /// In timeline frames. Default 3 s.
    #[serde(default)]
    pub duration: Option<i64>,
    /// Video track ("V1", ...). Default: the first unlocked one.
    #[serde(default)]
    pub track: Option<String>,
    /// Font size in timeline pixels.
    #[serde(default)]
    pub size: Option<f32>,
    /// `[r, g, b, a]` in 0-1.
    #[serde(default)]
    pub color: Option<[f32; 4]>,
    /// `[x, y]` from the center of the frame in timeline pixels, Y up.
    #[serde(default)]
    pub position: Option<[f32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddSolidColorArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Timeline start frame; what is there on the track is overwritten.
    pub at: i64,
    /// In timeline frames. Default 5 s.
    #[serde(default)]
    pub duration: Option<i64>,
    /// Video track ("V1", ...). Default: the first unlocked one.
    #[serde(default)]
    pub track: Option<String>,
    /// `[r, g, b, a]` in 0-1.
    #[serde(default)]
    pub color: Option<[f32; 4]>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddAdjustmentClipArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Timeline start frame; what is there on the track is overwritten.
    pub at: i64,
    /// In timeline frames. Default 5 s.
    #[serde(default)]
    pub duration: Option<i64>,
    /// Video track ("V1", ...). Default: the first unlocked one.
    #[serde(default)]
    pub track: Option<String>,
}

/// The editor's palette for clips and markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PaletteColor {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Indigo,
    Purple,
    Magenta,
    Rose,
    Slate,
    Gray,
}

/// A clip's color on the timeline: a palette color, or `none` for the
/// default one of its kind (blue video, green audio...).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ClipColorArg {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Indigo,
    Purple,
    Magenta,
    Rose,
    Slate,
    Gray,
    None,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipColorArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// How the clips look on the timeline, to tag them (e.g. takes to
    /// review). It does not change the picture.
    pub color: ClipColorArg,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipMasksArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// A video clip. On an adjustment clip the masks limit where its
    /// filters apply; on any other clip, where the clip shows.
    pub clip_id: String,
    /// Replaces the clip's masks; empty removes them. They combine in
    /// order, each by its `mode`.
    pub masks: Vec<MaskArg>,
}

/// Coordinates are pixels of the timeline from the center of the clip as
/// it shows at zoom 1, Y up; the clip's transform moves the mask with it.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MaskArg {
    pub shape: MaskShapeArg,
    /// Show (or process) outside the shape instead of inside.
    #[serde(default)]
    pub invert: bool,
    /// How it combines with the masks before it (default `add`).
    #[serde(default)]
    pub mode: Option<MaskModeArg>,
    /// Default `[0, 0]`.
    #[serde(default)]
    pub center: Option<[f32; 2]>,
    /// Rectangle and ellipse: `[width, height]`. Default half the timeline.
    #[serde(default)]
    pub size: Option<[f32; 2]>,
    /// Degrees, clockwise.
    #[serde(default)]
    pub rotation: Option<f32>,
    /// Rectangle: corner radius in pixels.
    #[serde(default)]
    pub roundness: Option<f32>,
    /// Width in pixels of the soft edge.
    #[serde(default)]
    pub feather: Option<f32>,
    /// Pixels the shape grows (negative: shrinks).
    #[serde(default)]
    pub expansion: Option<f32>,
    /// 0-100, default 100.
    #[serde(default)]
    pub opacity: Option<f32>,
    /// Path: the vertices `[x, y]` of the closed polygon, relative to
    /// `center`. At least 3.
    #[serde(default)]
    pub points: Option<Vec<[f32; 2]>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MaskShapeArg {
    Rectangle,
    Ellipse,
    Path,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MaskModeArg {
    Add,
    Subtract,
    Intersect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKindArg {
    Push,
    CrossDissolve,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DirectionArg {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EaseArg {
    None,
    In,
    Out,
    InOut,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetTransitionArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Video clips.
    pub clip_ids: Vec<String>,
    /// `start`: the clip enters; `end`: it leaves.
    pub edge: EdgeArg,
    /// `push` (default) slides the clip in or out of the frame;
    /// `cross_dissolve` fades it against what is below; `none` removes the
    /// transition from that edge. Not given: the kind already on that edge.
    #[serde(default)]
    pub kind: Option<TransitionKindArg>,
    /// Timeline frames from the edge, at most the clip's length. Default
    /// 0.45 s, or the value already set on that edge (as for the options
    /// below).
    #[serde(default)]
    pub duration: Option<i64>,
    /// Where the picture moves on screen. Default `right`.
    #[serde(default)]
    pub direction: Option<DirectionArg>,
    /// Default `in_out`.
    #[serde(default)]
    pub ease: Option<EaseArg>,
    /// Strength of the ease, 0-1. Default 0.5.
    #[serde(default)]
    pub curve: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddMarkerArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Timeline frame.
    pub at: i64,
    /// In timeline frames; 0 (default) marks a single frame.
    #[serde(default)]
    pub duration: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
    /// Default yellow.
    #[serde(default)]
    pub color: Option<PaletteColor>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct EditMarkerArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub marker_id: String,
    #[serde(default)]
    pub at: Option<i64>,
    #[serde(default)]
    pub duration: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub color: Option<PaletteColor>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MarkerArgs {
    pub timeline_id: String,
    /// The timeline's `revision` from your last read: the call is refused
    /// if the timeline changed since (e.g. the user edited it meanwhile).
    #[serde(default)]
    pub if_revision: Option<String>,
    pub marker_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct OpenProjectArgs {
    /// Path of a `.vvproj` file.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SaveProjectArgs {
    /// Where to save; omitted, the project's current file.
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ImportMediaArgs {
    /// Video, audio or image files. Files already in the media pool are
    /// skipped.
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct CreateTimelineArgs {
    pub name: String,
    /// Takes fps and resolution from this media (its video, if any).
    #[serde(default)]
    pub from_media: Option<String>,
    /// Frames per second as `[numerator, denominator]`, e.g. `[30000, 1001]`.
    /// Default 25, or the media's with `from_media`.
    #[serde(default)]
    pub fps: Option<[i32; 2]>,
    /// `[width, height]` in pixels. Default 1920x1080, or the media's with
    /// `from_media`.
    #[serde(default)]
    pub resolution: Option<[u32; 2]>,
}

/// What a tool returns: JSON for the agent, plus an image for the visual
/// tools.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    pub value: serde_json::Value,
    pub image_png: Option<Vec<u8>>,
}

impl ToolOutput {
    pub fn json(value: serde_json::Value) -> Self {
        Self {
            value,
            image_png: None,
        }
    }
}

/// A failed call, reported to the agent as a tool error (not a protocol
/// error) with this message.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolError(pub String);

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub type ToolResult = Result<ToolOutput, ToolError>;

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RenderFrameArgs {
    pub timeline_id: String,
    /// Timeline frame.
    pub frame: i64,
    /// Width of the image in pixels, at most the timeline's; the height
    /// keeps the aspect ratio. Default 960.
    #[serde(default)]
    pub max_width: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AudioLevelsArgs {
    /// Measure a media file (its frames and fps)...
    #[serde(default)]
    pub media_id: Option<String>,
    /// ...which of its audio streams, default 0...
    #[serde(default)]
    pub stream: Option<usize>,
    /// ...or what a timeline plays, all audible tracks mixed (its frames).
    #[serde(default)]
    pub timeline_id: Option<String>,
    /// First frame measured.
    pub start: i64,
    /// Frame after the last one measured.
    pub end: i64,
    /// Frames per measurement window, default 1. At most 20000 windows per
    /// call.
    #[serde(default)]
    pub window: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct TranscribeArgs {
    pub media_id: String,
    /// Which of its audio streams, default 0.
    #[serde(default)]
    pub stream: Option<usize>,
    /// `[start, end)` media frames, at most 30 minutes; default the whole
    /// media.
    #[serde(default)]
    pub range: Option<[i64; 2]>,
    /// Spoken language: it, en, es, fr, de, pt, nl, ru, pl, tr, ja, zh.
    /// Detected when omitted.
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AnalyzeReferenceArgs {
    pub media_id: String,
    /// Audio stream measured for tempo and loudness, default 0.
    #[serde(default)]
    pub stream: Option<usize>,
    /// `[start, end)` media frames, at most 15 minutes; default the whole
    /// media.
    #[serde(default)]
    pub range: Option<[i64; 2]>,
    /// Stills in the contact sheet, one per shot (spread over the shots
    /// when there are more), default 16, at most 36.
    #[serde(default)]
    pub stills: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ExportAspectArg {
    Fit,
    Fill,
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ExportCodecArg {
    X264,
    Nvenc,
    VideoToolbox,
    Vulkan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AudioFileFormatArg {
    Mp3,
    Wav,
    Flac,
    Aac,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ExportArgs {
    pub timeline_id: String,
    /// Output file, e.g. `/home/me/out.mp4` (H.264 + AAC) or `.wav`/`.mp3`/`.flac`
    /// when `audio_only` is true.
    pub path: String,
    /// `[start, end)` timeline frames; default the whole timeline.
    #[serde(default)]
    pub range: Option<[i64; 2]>,
    /// Output size as a percentage of the timeline resolution, default 100.
    #[serde(default)]
    pub scale_percent: Option<u32>,
    /// Include the audio. Default true.
    #[serde(default = "yes")]
    pub audio: bool,
    /// Custom output width (requires `height`).
    #[serde(default)]
    pub width: Option<u32>,
    /// Custom output height (requires `width`).
    #[serde(default)]
    pub height: Option<u32>,
    /// Scaling mode when custom resolution aspect differs: fit, fill, stretch.
    #[serde(default)]
    pub aspect: Option<ExportAspectArg>,
    /// Output frame rate as `[num, den]`.
    #[serde(default)]
    pub fps: Option<[i32; 2]>,
    /// Preferred video encoder: x264, nvenc, videotoolbox, vulkan.
    #[serde(default)]
    pub codec: Option<ExportCodecArg>,
    /// Export only an audio file instead of video.
    #[serde(default)]
    pub audio_only: bool,
    /// Separate/audio-only format: mp3, wav, flac, aac.
    #[serde(default)]
    pub audio_format: Option<AudioFileFormatArg>,
    /// Audio file bitrate in kbps (default 192).
    #[serde(default)]
    pub audio_bitrate_kbps: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct JobArgs {
    pub job_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct CaptionWordArg {
    pub text: String,
    pub start_ms: u32,
    pub end_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct GenerateCaptionsArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Native template id: word_pop, word_yellow, word_build, line_classic,
    /// line_outline, line_yellow, word_slam, word_drop, line_typewriter.
    #[serde(default)]
    pub template_id: Option<String>,
    /// Target video track ("V1", "V2", ...). Defaults to the subtitle track
    /// (created if missing).
    #[serde(default)]
    pub track: Option<String>,
    /// Spoken language code (it, en, es, fr, de, pt, nl, ru, pl, tr, ja, zh).
    /// Optional when words already exist in `Project::captions` or `words`.
    #[serde(default)]
    pub language: Option<String>,
    /// Optional word-level timestamps in ms from timeline frame 0.
    #[serde(default)]
    pub words: Option<Vec<CaptionWordArg>>,
    /// Transcribe this media instead of the timeline audio mix when no words
    /// are stored yet (or when `force_transcribe` is true).
    #[serde(default)]
    pub media_id: Option<String>,
    /// Audio stream index of `media_id` (default 0).
    #[serde(default)]
    pub stream: Option<usize>,
    /// Optional `[start, end)` range in media frames when `media_id` is set.
    #[serde(default)]
    pub range: Option<[i64; 2]>,
    /// Re-run Whisper even if `Project::captions` already has words.
    #[serde(default)]
    pub force_transcribe: bool,
    /// Keep subtitle look linked across clips (default true).
    #[serde(default = "yes")]
    pub linked: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ApplySubtitleTemplateArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Native template id: word_pop, word_yellow, word_build, line_classic,
    /// line_outline, line_yellow, word_slam, word_drop, line_typewriter.
    pub template_id: String,
    /// Target video track ("V1", "V2", ...). Defaults to the subtitle track
    /// (created if missing).
    #[serde(default)]
    pub track: Option<String>,
    /// Optional language tag to store/update in `Project::captions`.
    #[serde(default)]
    pub language: Option<String>,
    /// Optional word-level timestamps in ms from timeline frame 0. If omitted,
    /// reuses `Project::captions` stored on this timeline.
    #[serde(default)]
    pub words: Option<Vec<CaptionWordArg>>,
    /// Keep subtitle look linked across clips (default true).
    #[serde(default = "yes")]
    pub linked: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ApplyFilterArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Asset filter/effect id from `list_assets`, e.g. `"filters/vivid"`.
    pub asset_id: String,
    /// Shorthand value for the primary intensity/amount parameter (index 0
    /// or the first param named intensity/amount/strength).
    #[serde(default)]
    pub intensity: Option<f32>,
    /// Explicit parameter values in manifest order.
    #[serde(default)]
    pub params: Option<Vec<f32>>,
    /// Whether the asset effect is enabled (default true).
    #[serde(default)]
    pub enabled: Option<bool>,
    /// Remove the matching `asset_id` from the clips instead of setting it.
    #[serde(default)]
    pub remove: bool,
    /// Replace the entire `effects.assets` stack instead of updating/appending.
    #[serde(default)]
    pub replace: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FontCaseArg {
    Mixed,
    Upper,
    Lower,
    Title,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TextAlignArg {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum StrokeJoinArg {
    Round,
    Miter,
    Bevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundShapeArg {
    RoundedRect,
    Pill,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct TitleStrokeArg {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub color: Option<[f32; 4]>,
    #[serde(default)]
    pub width: Option<f32>,
    #[serde(default)]
    pub join: Option<StrokeJoinArg>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct TitleShadowArg {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub color: Option<[f32; 4]>,
    #[serde(default)]
    pub offset: Option<[f32; 2]>,
    #[serde(default)]
    pub blur: Option<f32>,
    /// 0-100.
    #[serde(default)]
    pub opacity: Option<f32>,
    /// Used when `as_filter` is true (`DropShadow` filter grow in px).
    #[serde(default)]
    pub grow: Option<f32>,
    /// Apply as a clip-level `DropShadow` filter (subtitle halo) instead of
    /// `title.style.shadows`.
    #[serde(default)]
    pub as_filter: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct TitleBackgroundArg {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub color: Option<[f32; 4]>,
    /// 0-100.
    #[serde(default)]
    pub opacity: Option<f32>,
    #[serde(default)]
    pub corner_radius: Option<f32>,
    #[serde(default)]
    pub padding: Option<f32>,
    #[serde(default)]
    pub outline_color: Option<[f32; 4]>,
    #[serde(default)]
    pub outline_width: Option<f32>,
    #[serde(default)]
    pub width: Option<f32>,
    #[serde(default)]
    pub height: Option<f32>,
    #[serde(default)]
    pub shape: Option<BackgroundShapeArg>,
    #[serde(default)]
    pub rotation: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetTitleStyleArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub font_weight: Option<u16>,
    #[serde(default)]
    pub italic: Option<bool>,
    #[serde(default)]
    pub size: Option<f32>,
    /// `[r, g, b, a]` in 0-1.
    #[serde(default)]
    pub color: Option<[f32; 4]>,
    #[serde(default)]
    pub case: Option<FontCaseArg>,
    #[serde(default)]
    pub align: Option<TextAlignArg>,
    /// `[x, y]` from frame center in timeline pixels, Y up.
    #[serde(default)]
    pub position: Option<[f32; 2]>,
    #[serde(default)]
    pub tracking: Option<f32>,
    #[serde(default)]
    pub line_spacing: Option<f32>,
    #[serde(default)]
    pub stroke: Option<TitleStrokeArg>,
    #[serde(default)]
    pub shadow: Option<TitleShadowArg>,
    #[serde(default)]
    pub background: Option<TitleBackgroundArg>,
    /// Preset name (`sub_pop`, `sub_rise`, `sub_fade`, `sub_slam`, `sub_drop`,
    /// `sub_typewriter`, `pop`, `fade`, `slide`, `bounce`, etc.) or `"none"`.
    #[serde(default)]
    pub anim_enter: Option<String>,
    /// Override enter animation duration in seconds.
    #[serde(default)]
    pub anim_enter_duration: Option<f32>,
    /// Out animation preset name or `"none"`.
    #[serde(default)]
    pub anim_exit: Option<String>,
    /// Loop animation preset name or `"none"`.
    #[serde(default)]
    pub anim_loop: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct BatchOp {
    /// Tool name to run (e.g. `add_title`, `insert_clip`, `apply_filter`,
    /// `set_title_style`, `set_clip_properties`, `insert_library_item`, ...).
    pub tool: String,
    #[serde(default)]
    pub args: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct BatchEditArgs {
    /// Default timeline id inherited by ops that omit `timeline_id`.
    #[serde(default)]
    pub timeline_id: Option<String>,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub ops: Vec<BatchOp>,
    /// Stop on the first failing op (default true).
    #[serde(default = "yes")]
    pub stop_on_error: bool,
    /// Undo all ops in the batch if an op fails and `stop_on_error` is true
    /// (default true).
    #[serde(default = "yes")]
    pub atomic: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ListLibraryArgs {
    /// Case-insensitive substring match against asset name, id or folder.
    #[serde(default)]
    pub query: Option<String>,
    /// Folder id or name (e.g. `ribbon-audio-music`, `ribbon-audio-sfx`,
    /// `ribbon-sticker-catalog`, `music`, `sfx`, `sticker`).
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub offset: usize,
    /// Defaults to 100, maximum 500.
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct InsertLibraryItemArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Library asset id from `list_library`.
    #[serde(default)]
    pub item_id: Option<String>,
    /// Match asset by name/id when `item_id` is omitted.
    #[serde(default)]
    pub query: Option<String>,
    /// Optional folder/category filter when matching by `query`.
    #[serde(default)]
    pub category: Option<String>,
    /// Timeline start frame.
    pub at: i64,
    #[serde(default)]
    pub source_in: Option<i64>,
    #[serde(default)]
    pub source_out: Option<i64>,
    #[serde(default)]
    pub video_track: Option<String>,
    #[serde(default)]
    pub audio_track: Option<String>,
    #[serde(default = "yes")]
    pub video: bool,
    #[serde(default = "yes")]
    pub audio: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InfographicPlacementArg {
    Fullscreen,
    Pill,
    AboveHead,
    Side,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InfographicProviderArg {
    Codex,
    Claude,
    OpenCode,
    Antigravity,
    Gemini,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct GenerateInfographicArgs {
    pub prompt: String,
    #[serde(default)]
    pub style: Option<String>,
    #[serde(default)]
    pub placement: Option<InfographicPlacementArg>,
    /// Render with transparent alpha channel (ProRes 4444 `.mov`). Default true.
    #[serde(default = "yes")]
    pub transparent: bool,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fps: Option<f64>,
    /// Duration in seconds (default 4.0) when `frames` is omitted.
    #[serde(default)]
    pub duration_secs: Option<f64>,
    /// Exact frame count override.
    #[serde(default)]
    pub frames: Option<u32>,
    #[serde(default)]
    pub auto_duration: bool,
    #[serde(default)]
    pub light_3d: bool,
    #[serde(default)]
    pub accent_color: Option<String>,
    /// Speech context JSON array of `{start_ms, end_ms, text}` words.
    #[serde(default)]
    pub context: Option<String>,
    #[serde(default)]
    pub provider: Option<InfographicProviderArg>,
    #[serde(default)]
    pub model: Option<String>,
    /// Timeline to import/insert the rendered clip into (and inherit size/fps from).
    #[serde(default)]
    pub timeline_id: Option<String>,
    #[serde(default)]
    pub video_track: Option<String>,
    /// Start frame on the timeline (default 0).
    #[serde(default)]
    pub at: Option<i64>,
    /// Automatically import and insert onto the timeline when done (default true
    /// when `timeline_id` is set).
    #[serde(default)]
    pub insert: Option<bool>,
    /// Wait for generation and rendering to finish before returning (default true).
    #[serde(default = "yes")]
    pub wait: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ListInfographicsArgs {
    /// Optional job id to inspect in full.
    #[serde(default)]
    pub job_id: Option<String>,
    /// Include TSX source in the output (default false).
    #[serde(default)]
    pub include_source: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RenderInfographicTsxArgs {
    /// React/Remotion TSX source exporting a default component.
    pub source: String,
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fps: Option<f64>,
    /// Duration in seconds (default 3.0) when `frames` is omitted.
    #[serde(default)]
    pub duration_secs: Option<f64>,
    /// Exact frame count override.
    #[serde(default)]
    pub frames: Option<u32>,
    /// Render with transparent alpha channel (ProRes 4444 `.mov`). Default true.
    #[serde(default = "yes")]
    pub transparent: bool,
    /// Run Remotion validation pass before rendering (default true).
    #[serde(default = "yes")]
    pub validate: bool,
    /// Optional file path to copy the rendered `.mov`/`.mp4` to.
    #[serde(default)]
    pub output_path: Option<String>,
    /// Timeline to import/insert the rendered clip into (and inherit size/fps from).
    #[serde(default)]
    pub timeline_id: Option<String>,
    #[serde(default)]
    pub video_track: Option<String>,
    /// Start frame on the timeline (default 0).
    #[serde(default)]
    pub at: Option<i64>,
    /// Automatically import and insert onto the timeline (default true when
    /// `timeline_id` is set).
    #[serde(default)]
    pub insert: Option<bool>,
}

// --- Wave 2 tool argument structs ---

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SlipClipsArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Timeline frames to slide the source window (positive or negative).
    pub delta: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ReplaceClipMediaArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_id: String,
    pub media_id: String,
    #[serde(default)]
    pub source_in: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct CloseAllGapsArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Only report gaps without closing them.
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipsReversedArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    pub reversed: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RemoveTrackArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Track name: "V1", "V2", "A1", ...
    pub track: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PrecisionArg {
    Fast,
    High,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetTimelineSettingsArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    #[serde(default)]
    pub fps: Option<[i32; 2]>,
    #[serde(default)]
    pub resolution: Option<[u32; 2]>,
    #[serde(default)]
    pub precision: Option<PrecisionArg>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct CopyClipAttributesArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub source_clip_id: String,
    pub target_clip_ids: Vec<String>,
    #[serde(default = "yes")]
    pub transform: bool,
    #[serde(default = "yes")]
    pub filters: bool,
    #[serde(default = "yes")]
    pub assets: bool,
    #[serde(default)]
    pub masks: bool,
    #[serde(default)]
    pub blend_mode: bool,
    #[serde(default)]
    pub gain: bool,
    #[serde(default)]
    pub fades: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct CreateFolderArgs {
    pub name: String,
    #[serde(default)]
    pub parent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RenameFolderArgs {
    pub folder_id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MoveFolderArgs {
    pub folder_id: String,
    #[serde(default)]
    pub parent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct FolderArgs {
    pub folder_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MoveMediaToFolderArgs {
    pub media_ids: Vec<String>,
    #[serde(default)]
    pub folder_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MediaIdArgs {
    pub media_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RelinkMediaArgs {
    pub media_id: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetMediaTagsArgs {
    pub media_ids: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetColorGradeArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    /// Clear existing ColorCorrection filter instead of updating it.
    #[serde(default)]
    pub clear: bool,
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub tint: Option<f32>,
    #[serde(default)]
    pub brightness: Option<f32>,
    #[serde(default)]
    pub contrast: Option<f32>,
    #[serde(default)]
    pub saturation: Option<f32>,
    #[serde(default)]
    pub highlights: Option<f32>,
    #[serde(default)]
    pub shadows: Option<f32>,
    #[serde(default)]
    pub vignette: Option<f32>,
    #[serde(default)]
    pub offset_luma: Option<f32>,
    /// Path to a `.cube` LUT file (empty string removes it).
    #[serde(default)]
    pub lut: Option<String>,
    /// LUT blend amount (0-100).
    #[serde(default)]
    pub lut_amount: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BuiltinFilterKindArg {
    GaussianBlur,
    BoxBlur,
    Exposure,
    DropShadow,
    Colorize,
    ChromaKey,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipFilterArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    pub kind: BuiltinFilterKindArg,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub remove: bool,
    /// Blur radius / drop shadow softness / chroma key spill.
    #[serde(default)]
    pub radius: Option<f32>,
    /// Exposure stops / drop shadow opacity (0-100) / chroma key tolerance (0-100).
    #[serde(default)]
    pub amount: Option<f32>,
    /// Drop shadow grow / chroma key edge softness.
    #[serde(default)]
    pub grow: Option<f32>,
    /// Drop shadow offset `[x, y]` in timeline px, Y up.
    #[serde(default)]
    pub offset: Option<[f32; 2]>,
    /// Filter color `[r, g, b, a]` in 0-1 (drop shadow, colorize, chroma key).
    #[serde(default)]
    pub color: Option<[f32; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CanvasModeArg {
    None,
    Blur,
    Color,
    Image,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipCanvasArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    pub mode: CanvasModeArg,
    /// Blur radius in timeline pixels (default 40.0).
    #[serde(default)]
    pub radius: Option<f32>,
    /// Color `[r, g, b, a]` in 0-1 for `mode: color`.
    #[serde(default)]
    pub color: Option<[f32; 4]>,
    /// Image file path for `mode: image`.
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BlendModeArg {
    Normal,
    Add,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Subtract,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipBlendModeArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    pub blend_mode: BlendModeArg,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipCutoutArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    pub enabled: bool,
    #[serde(default)]
    pub threshold: Option<f32>,
    #[serde(default)]
    pub softness: Option<f32>,
    #[serde(default)]
    pub expand: Option<f32>,
    #[serde(default)]
    pub invert: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WigglePresetArg {
    None,
    Handheld,
    Shake,
    Earthquake,
    Drift,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipMotionArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    #[serde(default)]
    pub wiggle_preset: Option<WigglePresetArg>,
    #[serde(default)]
    pub position: Option<f32>,
    #[serde(default)]
    pub rotation: Option<f32>,
    #[serde(default)]
    pub zoom: Option<f32>,
    #[serde(default)]
    pub frequency: Option<f32>,
    #[serde(default)]
    pub seed: Option<u32>,
    #[serde(default)]
    pub cover: Option<bool>,
    /// Hold clip frames at this fps (0 clears it).
    #[serde(default)]
    pub posterize_fps: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VoiceEffectArg {
    None,
    Chipmunk,
    Deep,
    Robot,
    Echo,
    Telephone,
    Megaphone,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetClipVoiceArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub clip_ids: Vec<String>,
    pub voice: VoiceEffectArg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CaptionEditAction {
    SetText,
    Retime,
    Insert,
    SetLinked,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct EditCaptionLineArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub action: CaptionEditAction,
    /// Zero-based line index (for `set_text` and `retime`).
    #[serde(default)]
    pub line_index: Option<usize>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub start_ms: Option<u32>,
    #[serde(default)]
    pub end_ms: Option<u32>,
    #[serde(default)]
    pub linked: Option<bool>,
    /// Optional template id to rebuild clips with.
    #[serde(default)]
    pub template_id: Option<String>,
    #[serde(default)]
    pub track: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ImportSrtArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Raw SRT text content.
    #[serde(default)]
    pub srt: Option<String>,
    /// Or path to an `.srt` file on disk.
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub template_id: Option<String>,
    #[serde(default)]
    pub track: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default = "yes")]
    pub linked: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ExportSrtArgs {
    pub timeline_id: String,
    /// Optional output path to write the SRT file to.
    #[serde(default)]
    pub path: Option<String>,
    /// Export format: `srt` (default) or `txt`.
    #[serde(default)]
    pub format: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct SetBeatMarkersArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Beat frames in timeline coordinates (empty clears beat markers).
    #[serde(default)]
    pub beats: Vec<i64>,
    /// Optional note prefix (default "Beat").
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub color: Option<PaletteColor>,
    /// Replace existing beat markers (default true).
    #[serde(default = "yes")]
    pub replace: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AudioEffectKindArg {
    Mono,
    Normalize,
    Equalizer,
    Compressor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NormalizeModeArg {
    SamplePeak,
    TruePeak,
    Loudness,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct AddAudioEffectArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    /// Audio track name ("A1", ...) or `"master"`.
    pub channel: String,
    pub kind: AudioEffectKindArg,
    #[serde(default)]
    pub enabled: Option<bool>,
    /// Target dB for `normalize` (default -1.0 for peaks, -14.0 for loudness).
    #[serde(default)]
    pub target_db: Option<f32>,
    #[serde(default)]
    pub normalize_mode: Option<NormalizeModeArg>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RemoveAudioEffectArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub channel: String,
    pub index: usize,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MoveAudioEffectArgs {
    pub timeline_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
    pub channel: String,
    pub from: usize,
    pub to: usize,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct RenderMediaFrameArgs {
    pub media_id: String,
    /// Media frame index (default 0).
    #[serde(default)]
    pub frame: i64,
    #[serde(default)]
    pub max_width: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct DetectSilencesArgs {
    pub media_id: String,
    #[serde(default)]
    pub stream: Option<usize>,
    /// VAD speech probability threshold (0-1, default 0.5).
    #[serde(default)]
    pub threshold: Option<f32>,
    /// Minimum silence duration in milliseconds (default 300).
    #[serde(default)]
    pub min_silence_ms: Option<u32>,
    /// Optionally remove detected silences on this timeline with ripple delete.
    #[serde(default)]
    pub apply_timeline_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ReviseInfographicArgs {
    pub parent_job_id: String,
    pub prompt: String,
    #[serde(default)]
    pub style: Option<String>,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub timeline_id: Option<String>,
    #[serde(default)]
    pub video_track: Option<String>,
    #[serde(default)]
    pub at: Option<i64>,
    #[serde(default)]
    pub insert: Option<bool>,
    #[serde(default = "yes")]
    pub wait: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct CheckSafeZonesArgs {
    pub timeline_id: String,
    /// Optional platform filter: `tiktok`, `reels`, `shorts` (default all).
    #[serde(default)]
    pub platform: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct EnhanceVoiceArgs {
    pub timeline_id: String,
    /// Optional track name (`A1`, `V1` with embedded audio); defaults to all audio-bearing tracks.
    #[serde(default)]
    pub track: Option<String>,
    /// Preset: `podcast` (default, -16 LUFS), `youtube` (-14 LUFS), or `clear_speech` (-15 LUFS).
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub if_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct ApplyStylePackArgs {
    pub timeline_id: String,
    /// Style pack id (e.g. `builtin.podcast`, `builtin.dynamic`, `builtin.clean`, or a user pack id).
    pub pack_id: String,
    #[serde(default)]
    pub if_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct PlanBrollArgs {
    pub timeline_id: String,
    /// When true, inserts the matched B-roll clips onto a new video track.
    #[serde(default)]
    pub insert: bool,
    #[serde(default)]
    pub if_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MagicEditArgs {
    pub timeline_id: String,
    /// Style pack id (default `builtin.dynamic`).
    #[serde(default)]
    pub pack_id: Option<String>,
    /// Voice Enhance preset: `podcast`, `youtube` (default), or `clear_speech`.
    #[serde(default)]
    pub voice_preset: Option<String>,
    /// Insert semantic B-roll matches from captions (default false).
    #[serde(default)]
    pub insert_broll: bool,
    #[serde(default)]
    pub if_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
pub struct MeasureLoudnessArgs {
    pub timeline_id: String,
    /// Start frame (default 0).
    #[serde(default)]
    pub start: Option<i64>,
    /// Exclusive end frame (default timeline end).
    #[serde(default)]
    pub end: Option<i64>,
}
