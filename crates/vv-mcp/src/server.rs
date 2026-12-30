//! The MCP protocol side: each tool translates its arguments into a
//! `ToolCall`, submits it to the host and waits for the result.

use base64::Engine;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ErrorData, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use vv_session::Session;

use crate::stdout_guard::ProtocolOut;
use crate::tools::*;
use crate::{McpHandle, channel};

const INSTRUCTIONS: &str = "\
Tandem is a video editor. Ids (media, timelines, clips, markers) are strings. \
Positions and lengths are integer frames of the timeline (fps in `get_timeline`); \
only `source_in`/`source_out` are frames of the media. Tracks are named V1, V2... \
and A1, A2... Every editing call is one undo step (`undo` reverts it); locked tracks \
are never touched. A typical session: import_media, create_timeline with from_media, \
insert_clip, then edit and save_project. To cut pauses or bad takes, delete_ranges \
with ripple keeps audio and video in sync. \
Every result describing a timeline carries its `revision`; pass it back as `if_revision` \
when editing, so an edit computed on a timeline that changed meanwhile (the user may be \
editing it too) is refused instead of landing in the wrong place. \
To cut by words (repeated takes, a script) call `transcribe` on the media, only on the \
ranges the timeline uses (clips' source_in/source_out, about 2 s of margin each side): \
its times are media frames, so cut with delete_ranges and media_id. For an artistic edit \
(music video, lyrics, a fan edit of a series) imitating an example, import the example \
and call `analyze_reference` on it: copy its pacing (shot lengths, cuts on the beat) \
and look, and time cuts to the beats of your own music with `analyze_reference` on the \
song too. Lyrics: `transcribe` the song and put each line up with add_title. Details \
in docs/MCP.md.";

type ToolReturn = Result<CallToolResult, ErrorData>;

#[derive(Clone)]
pub struct VenturiServer {
    handle: McpHandle,
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl VenturiServer {
    pub fn new(handle: McpHandle) -> Self {
        Self {
            handle,
            tool_router: Self::tool_router(),
        }
    }

    async fn call(&self, call: ToolCall) -> ToolReturn {
        let result = self
            .handle
            .submit(call)
            .await
            .unwrap_or_else(|_| Err(ToolError("Tandem stopped before answering".into())));
        Ok(match result {
            Ok(output) => {
                let text = serde_json::to_string_pretty(&output.value)
                    .unwrap_or_else(|e| format!("unserializable result: {e}"));
                let mut content = vec![ContentBlock::text(text)];
                if let Some(png) = output.image_png {
                    content.push(ContentBlock::image(
                        base64::engine::general_purpose::STANDARD.encode(png),
                        "image/png",
                    ));
                }
                CallToolResult::success(content)
            }
            Err(e) => CallToolResult::error(vec![ContentBlock::text(e.0)]),
        })
    }

    #[tool(
        description = "The project: media pool (ids, kind, fps, duration in frames and seconds, resolution, audio streams, offline flag), timelines (id, fps, resolution, length), folders, file path and unsaved flag."
    )]
    async fn get_project(&self) -> ToolReturn {
        self.call(ToolCall::GetProject).await
    }

    #[tool(
        description = "Lists effect, filter, transition and animation assets with ids and parameter ranges."
    )]
    async fn list_assets(&self) -> ToolReturn {
        self.call(ToolCall::ListAssets).await
    }

    #[tool(description = "Renames a timeline and its media pool entry.")]
    async fn rename_timeline(
        &self,
        Parameters(args): Parameters<RenameTimelineArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::RenameTimeline(args)).await
    }

    #[tool(description = "Duplicates a timeline as a new media pool item with the given name.")]
    async fn duplicate_timeline(
        &self,
        Parameters(args): Parameters<RenameTimelineArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::DuplicateTimeline(args)).await
    }

    #[tool(
        description = "A timeline in full: tracks (name, kind, muted/solo/locked) with their clips (id, start, end exclusive, source media and its in/out frames, link group, fades, which effects are set) and markers."
    )]
    async fn get_timeline(&self, Parameters(args): Parameters<TimelineArgs>) -> ToolReturn {
        self.call(ToolCall::GetTimeline(args)).await
    }

    #[tool(
        description = "One clip with all its effect values (transform, opacity, gain, color, title, filters, transitions, keyframes)."
    )]
    async fn get_clip(&self, Parameters(args): Parameters<ClipArgs>) -> ToolReturn {
        self.call(ToolCall::GetClip(args)).await
    }

    #[tool(description = "Replaces the open project with an empty one. Unsaved changes are lost.")]
    async fn new_project(&self) -> ToolReturn {
        self.call(ToolCall::NewProject).await
    }

    #[tool(
        description = "Opens a .vvproj file, replacing the open project. Unsaved changes are lost."
    )]
    async fn open_project(&self, Parameters(args): Parameters<OpenProjectArgs>) -> ToolReturn {
        self.call(ToolCall::OpenProject(args)).await
    }

    #[tool(description = "Saves the project, to `path` or to its current file.")]
    async fn save_project(&self, Parameters(args): Parameters<SaveProjectArgs>) -> ToolReturn {
        self.call(ToolCall::SaveProject(args)).await
    }

    #[tool(
        description = "Adds files to the media pool and answers once they are probed, with their ids and metadata (files already in the pool included) and the files that failed."
    )]
    async fn import_media(&self, Parameters(args): Parameters<ImportMediaArgs>) -> ToolReturn {
        self.call(ToolCall::ImportMedia(args)).await
    }

    #[tool(
        description = "Imports the timelines of an OpenTimelineIO file (e.g. from DaVinci Resolve) with their media, into a folder named after the file."
    )]
    async fn import_otio(&self, Parameters(args): Parameters<ImportOtioArgs>) -> ToolReturn {
        self.call(ToolCall::ImportOtio(args)).await
    }

    #[tool(description = "Exports a timeline as an OpenTimelineIO file.")]
    async fn export_otio(&self, Parameters(args): Parameters<ExportOtioArgs>) -> ToolReturn {
        self.call(ToolCall::ExportOtio(args)).await
    }

    #[tool(
        description = "Creates a timeline with tracks V1 and A1; fps and resolution from `from_media` or given explicitly. Not an undo step."
    )]
    async fn create_timeline(
        &self,
        Parameters(args): Parameters<CreateTimelineArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::CreateTimeline(args)).await
    }

    #[tool(description = "Appends a video or audio track; returns its name.")]
    async fn add_track(&self, Parameters(args): Parameters<AddTrackArgs>) -> ToolReturn {
        self.call(ToolCall::AddTrack(args)).await
    }

    #[tool(description = "Mutes, solos or locks a track.")]
    async fn set_track(&self, Parameters(args): Parameters<SetTrackArgs>) -> ToolReturn {
        self.call(ToolCall::SetTrack(args)).await
    }

    #[tool(description = "Sets gain and/or pan of a mixer track or the master channel.")]
    async fn set_mixer(&self, Parameters(args): Parameters<SetMixerArgs>) -> ToolReturn {
        self.call(ToolCall::SetMixer(args)).await
    }

    #[tool(
        description = "Replaces the ordered audio effect chain on a mixer track or master, using the complete effects array from get_timeline."
    )]
    async fn set_mixer_effects(
        &self,
        Parameters(args): Parameters<SetMixerEffectsArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::SetMixerEffects(args)).await
    }

    #[tool(
        description = "Puts a portion of a media on the timeline at frame `at`, overwriting what is there: a video clip plus one linked audio clip per audio stream. Returns the new clips."
    )]
    async fn insert_clip(&self, Parameters(args): Parameters<InsertClipArgs>) -> ToolReturn {
        self.call(ToolCall::InsertClip(args)).await
    }

    #[tool(
        description = "Cuts clips at a timeline frame. The right halves of linked clips are linked to each other. Returns left and right ids."
    )]
    async fn split(&self, Parameters(args): Parameters<SplitArgs>) -> ToolReturn {
        self.call(ToolCall::Split(args)).await
    }

    #[tool(description = "Deletes clips, leaving gaps, or with `ripple` closing them.")]
    async fn delete_clips(&self, Parameters(args): Parameters<DeleteClipsArgs>) -> ToolReturn {
        self.call(ToolCall::DeleteClips(args)).await
    }

    #[tool(
        description = "Removes ranges [start, end) from the tracks, cutting the clips at the edges; with `ripple` the later material slides back, keeping all tracks in sync. With `media_id` the ranges are frames of that media (e.g. from its audio levels or a transcript) and Tandem finds where they are on the timeline, even after earlier cuts: prefer it whenever the ranges come from the media. The tool for removing silences or bad takes in one step."
    )]
    async fn delete_ranges(&self, Parameters(args): Parameters<DeleteRangesArgs>) -> ToolReturn {
        self.call(ToolCall::DeleteRanges(args)).await
    }

    #[tool(
        description = "Moves clips to a new start frame and/or track of the same kind, overwriting what is at the destination."
    )]
    async fn move_clips(&self, Parameters(args): Parameters<MoveClipsArgs>) -> ToolReturn {
        self.call(ToolCall::MoveClips(args)).await
    }

    #[tool(
        description = "Moves the start or end edge of a clip; the content under the other edge stays where it is."
    )]
    async fn trim_clip(&self, Parameters(args): Parameters<TrimClipArgs>) -> ToolReturn {
        self.call(ToolCall::TrimClip(args)).await
    }

    #[tool(
        description = "Changes media clip speed from 1 to 10000 percent; optionally preserves audio pitch and ripples following material."
    )]
    async fn set_clip_speed(&self, Parameters(args): Parameters<SetClipSpeedArgs>) -> ToolReturn {
        self.call(ToolCall::SetClipSpeed(args)).await
    }

    #[tool(
        description = "Freezes media clips on a timeline frame, or unfreezes them when frame is omitted."
    )]
    async fn freeze_clips(&self, Parameters(args): Parameters<FreezeClipsArgs>) -> ToolReturn {
        self.call(ToolCall::FreezeClips(args)).await
    }

    #[tool(description = "Sets a scalar transform or gain keyframe at a source frame of a clip.")]
    async fn set_keyframe(&self, Parameters(args): Parameters<SetKeyframeArgs>) -> ToolReturn {
        self.call(ToolCall::SetKeyframe(args)).await
    }

    #[tool(
        description = "Removes a scalar transform or gain keyframe at a source frame of a clip."
    )]
    async fn remove_keyframe(
        &self,
        Parameters(args): Parameters<RemoveKeyframeArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::RemoveKeyframe(args)).await
    }

    #[tool(
        description = "Moves a scalar transform or gain keyframe to another source frame of the clip."
    )]
    async fn move_keyframe(&self, Parameters(args): Parameters<MoveKeyframeArgs>) -> ToolReturn {
        self.call(ToolCall::MoveKeyframe(args)).await
    }

    #[tool(
        description = "Changes the outgoing interpolation (hold, linear, ease_in, ease_out, ease_in_out) of an existing keyframe."
    )]
    async fn set_keyframe_interpolation(
        &self,
        Parameters(args): Parameters<SetKeyframeInterpolationArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::SetKeyframeInterpolation(args)).await
    }

    #[tool(
        description = "Groups selected clips into a compound timeline and replaces them with linked compound clips."
    )]
    async fn make_compound(&self, Parameters(args): Parameters<ClipsArgs>) -> ToolReturn {
        self.call(ToolCall::MakeCompound(args)).await
    }

    #[tool(description = "Ungroups a compound clip and restores its nested clips on the timeline.")]
    async fn ungroup_compound(&self, Parameters(args): Parameters<ClipArgs>) -> ToolReturn {
        self.call(ToolCall::UngroupCompound(args)).await
    }

    #[tool(
        description = "Replaces a clip's complete effects object with an edited copy from get_clip, including filters, animations, title styling, masks, blend and asset effects. One undo step."
    )]
    async fn set_clip_effects(
        &self,
        Parameters(args): Parameters<SetClipEffectsArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::SetClipEffects(args)).await
    }

    #[tool(
        description = "Sets or removes a crossing transition between adjacent clips on one track. Transition is a complete Transition object, including optional asset effect."
    )]
    async fn set_cross_transition(
        &self,
        Parameters(args): Parameters<SetCrossTransitionArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::SetCrossTransition(args)).await
    }

    #[tool(
        description = "Sets static values on clips: opacity, position, scale, rotation, gain, fades, enabled state, fill of solid color clips, track matte. Parameters with keyframes keep following them (reported as warnings)."
    )]
    async fn set_clip_properties(
        &self,
        Parameters(args): Parameters<SetClipPropertiesArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::SetClipProperties(args)).await
    }

    #[tool(description = "Adds a text title clip on a video track.")]
    async fn add_title(&self, Parameters(args): Parameters<AddTitleArgs>) -> ToolReturn {
        self.call(ToolCall::AddTitle(args)).await
    }

    #[tool(description = "Adds a solid color clip on a video track.")]
    async fn add_solid_color(&self, Parameters(args): Parameters<AddSolidColorArgs>) -> ToolReturn {
        self.call(ToolCall::AddSolidColor(args)).await
    }

    #[tool(
        description = "Adds an adjustment clip on a video track: its effects apply to everything below it."
    )]
    async fn add_adjustment_clip(
        &self,
        Parameters(args): Parameters<AddAdjustmentClipArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::AddAdjustmentClip(args)).await
    }

    #[tool(
        description = "Links clips into one group: they are selected, moved and deleted together in the editor."
    )]
    async fn link_clips(&self, Parameters(args): Parameters<ClipsArgs>) -> ToolReturn {
        self.call(ToolCall::LinkClips(args)).await
    }

    #[tool(
        description = "Dissolves the link groups of these clips (the whole group, not only the given clips)."
    )]
    async fn unlink_clips(&self, Parameters(args): Parameters<ClipsArgs>) -> ToolReturn {
        self.call(ToolCall::UnlinkClips(args)).await
    }

    #[tool(
        description = "Adds a marker on the timeline ruler, on one frame or over a range, with an optional note and color (default yellow)."
    )]
    async fn add_marker(&self, Parameters(args): Parameters<AddMarkerArgs>) -> ToolReturn {
        self.call(ToolCall::AddMarker(args)).await
    }

    #[tool(description = "The markers of a timeline: id, start frame, duration, note, color.")]
    async fn get_markers(&self, Parameters(args): Parameters<TimelineArgs>) -> ToolReturn {
        self.call(ToolCall::GetMarkers(args)).await
    }

    #[tool(
        description = "Colors clips on the timeline with a palette color (or `none` for their default), e.g. to tag takes. It does not change the picture. `get_timeline` and `get_clip` report it as `clip_color`."
    )]
    async fn set_clip_color(&self, Parameters(args): Parameters<SetClipColorArgs>) -> ToolReturn {
        self.call(ToolCall::SetClipColor(args)).await
    }

    #[tool(
        description = "Sets the masks of a video clip: rectangles, ellipses or polygons, soft-edged with `feather`, possibly inverted. On an adjustment clip they limit where its filters apply (e.g. blur or darken only a region, or everything but it); on any other clip, where the clip shows. Replaces the clip's masks; `get_clip` reports them under `effects.masks`."
    )]
    async fn set_clip_masks(&self, Parameters(args): Parameters<SetClipMasksArgs>) -> ToolReturn {
        self.call(ToolCall::SetClipMasks(args)).await
    }

    #[tool(
        description = "Sets or removes (`kind: none`) the transition on one edge of video clips: `push` slides the clip in from, or out to, the edge of the frame over what is below; `cross_dissolve` fades it in or out against what is below. Options not given keep the value already on that edge, else the defaults. `get_clip` reports it as `transition_in`/`transition_out`."
    )]
    async fn set_transition(&self, Parameters(args): Parameters<SetTransitionArgs>) -> ToolReturn {
        self.call(ToolCall::SetTransition(args)).await
    }

    #[tool(description = "Changes a marker's position, duration, note or color.")]
    async fn edit_marker(&self, Parameters(args): Parameters<EditMarkerArgs>) -> ToolReturn {
        self.call(ToolCall::EditMarker(args)).await
    }

    #[tool(description = "Deletes a marker.")]
    async fn delete_marker(&self, Parameters(args): Parameters<MarkerArgs>) -> ToolReturn {
        self.call(ToolCall::DeleteMarker(args)).await
    }

    #[tool(
        description = "Renders one timeline frame as a PNG image, decoded exactly (not from a preview cache) and composited as the export does. Use it to check an edit visually."
    )]
    async fn render_frame(&self, Parameters(args): Parameters<RenderFrameArgs>) -> ToolReturn {
        self.call(ToolCall::RenderFrame(args)).await
    }

    #[tool(
        description = "Audio loudness per window of frames: RMS and peak in dBFS (floored at -120, digital silence), from the decoded samples. Of one stream of a media (media frames) or of the timeline mix (timeline frames). Thresholds are yours: e.g. RMS below -45 dB for 10+ consecutive frames is usually a pause."
    )]
    async fn get_audio_levels(&self, Parameters(args): Parameters<AudioLevelsArgs>) -> ToolReturn {
        self.call(ToolCall::GetAudioLevels(args)).await
    }

    #[tool(
        description = "Transcribes one audio stream of a media locally (whisper, model downloaded on first use): every word and line with start/end in media frames, ready for delete_ranges with media_id or for timing titles. Speech or sung lyrics. Results are kept, so asking again is instant. Transcribe only the ranges you need: it takes seconds on a GPU, minutes on a CPU."
    )]
    async fn transcribe(&self, Parameters(args): Parameters<TranscribeArgs>) -> ToolReturn {
        self.call(ToolCall::Transcribe(args)).await
    }

    #[tool(
        description = "Measures a finished edit to imitate its style: shot cuts and lengths, cuts per minute, tempo (BPM and beat frames), share of cuts on the beat, beats per shot, loudness 4 times a second, and a contact sheet PNG with one still per shot. All frames are media frames. On a song alone it gives the beats to cut on."
    )]
    async fn analyze_reference(
        &self,
        Parameters(args): Parameters<AnalyzeReferenceArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::AnalyzeReference(args)).await
    }

    #[tool(
        description = "Starts exporting a timeline (or a range of it) to a video file in the background; returns a job id. Edits made afterwards do not affect it. One export at a time."
    )]
    async fn export(&self, Parameters(args): Parameters<ExportArgs>) -> ToolReturn {
        self.call(ToolCall::Export(args)).await
    }

    #[tool(
        description = "Progress of an export: state running/done/failed/cancelled, frames written of the total, elapsed time, error."
    )]
    async fn export_status(&self, Parameters(args): Parameters<JobArgs>) -> ToolReturn {
        self.call(ToolCall::ExportStatus(args)).await
    }

    #[tool(description = "Stops a running export; the partial file is left as is.")]
    async fn cancel_export(&self, Parameters(args): Parameters<JobArgs>) -> ToolReturn {
        self.call(ToolCall::CancelExport(args)).await
    }

    #[tool(
        description = "Editor window only: the open timeline, the playhead, what the user selected. Lets the user point at something and say \"this\"."
    )]
    async fn get_state(&self) -> ToolReturn {
        self.call(ToolCall::GetState).await
    }

    #[tool(description = "Editor window only: a PNG screenshot of the whole Tandem window.")]
    async fn screenshot_ui(&self) -> ToolReturn {
        self.call(ToolCall::ScreenshotUi).await
    }

    #[tool(description = "Editor window only: shows this timeline in the editor.")]
    async fn set_active_timeline(&self, Parameters(args): Parameters<TimelineArgs>) -> ToolReturn {
        self.call(ToolCall::SetActiveTimeline(args)).await
    }

    #[tool(description = "Editor window only: moves the playhead to a timeline frame.")]
    async fn set_playhead(&self, Parameters(args): Parameters<SetPlayheadArgs>) -> ToolReturn {
        self.call(ToolCall::SetPlayhead(args)).await
    }

    #[tool(description = "Editor window only: starts or pauses timeline playback.")]
    async fn set_playback(&self, Parameters(args): Parameters<SetPlaybackArgs>) -> ToolReturn {
        self.call(ToolCall::SetPlayback(args)).await
    }

    #[tool(
        description = "Editor window only: starts AI Clips analysis for a source video. Use get_ai_clips to follow progress and inspect suggestions."
    )]
    async fn start_ai_clips(&self, Parameters(args): Parameters<StartAiClipsArgs>) -> ToolReturn {
        self.call(ToolCall::StartAiClips(args)).await
    }

    #[tool(
        description = "Editor window only: returns AI Clips progress, message and suggested clips."
    )]
    async fn get_ai_clips(&self) -> ToolReturn {
        self.call(ToolCall::GetAiClips).await
    }

    #[tool(
        description = "Editor window only: selects which AI Clips suggestions will be inserted, by index from get_ai_clips."
    )]
    async fn select_ai_clips(&self, Parameters(args): Parameters<SelectAiClipsArgs>) -> ToolReturn {
        self.call(ToolCall::SelectAiClips(args)).await
    }

    #[tool(
        description = "Editor window only: inserts the selected AI Clips suggestions into the active timeline."
    )]
    async fn insert_ai_clips(&self, Parameters(args): Parameters<InsertAiClipsArgs>) -> ToolReturn {
        self.call(ToolCall::InsertAiClips(args)).await
    }

    #[tool(description = "Editor window only: lists catalog stickers with ids and categories.")]
    async fn list_stickers(&self, Parameters(args): Parameters<ListStickersArgs>) -> ToolReturn {
        self.call(ToolCall::ListStickers(args)).await
    }

    #[tool(
        description = "Editor window only: downloads a catalog sticker if needed and inserts it at the playhead."
    )]
    async fn insert_sticker(&self, Parameters(args): Parameters<InsertStickerArgs>) -> ToolReturn {
        self.call(ToolCall::InsertSticker(args)).await
    }

    #[tool(
        description = "Undoes the last step: one editing call, or one action of the user in the editor."
    )]
    async fn undo(&self) -> ToolReturn {
        self.call(ToolCall::Undo).await
    }

    #[tool(description = "Redoes the last undone step.")]
    async fn redo(&self) -> ToolReturn {
        self.call(ToolCall::Redo).await
    }

    #[tool(
        description = "Generates native template subtitles on a video track (word_pop, word_yellow, word_build, line_classic, line_outline, line_yellow, word_slam, word_drop, line_typewriter). Reuses stored Whisper words in Project::captions or accepts `words`; otherwise runs Whisper on the timeline or `media_id`."
    )]
    async fn generate_captions(
        &self,
        Parameters(args): Parameters<GenerateCaptionsArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::GenerateCaptions(args)).await
    }

    #[tool(
        description = "Rebuilds subtitle clips from stored Project::captions words (or passed `words`) using a native template (word_pop, word_yellow, word_build, line_classic, line_outline, line_yellow, word_slam, word_drop, line_typewriter), preserving font, auto-fit size, case, halo DropShadow and enter animation."
    )]
    async fn apply_subtitle_template(
        &self,
        Parameters(args): Parameters<ApplySubtitleTemplateArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::ApplySubtitleTemplate(args)).await
    }

    #[tool(
        description = "Applies, updates or removes an asset filter/effect (e.g. filters/vivid with intensity) on one or more video clips without resending the full effects object."
    )]
    async fn apply_filter(&self, Parameters(args): Parameters<ApplyFilterArgs>) -> ToolReturn {
        self.call(ToolCall::ApplyFilter(args)).await
    }

    #[tool(
        description = "Updates typography, case, stroke, shadow, background and enter/exit/loop animation presets (e.g. sub_pop) on one or more title clips without resending the full effects object."
    )]
    async fn set_title_style(&self, Parameters(args): Parameters<SetTitleStyleArgs>) -> ToolReturn {
        self.call(ToolCall::SetTitleStyle(args)).await
    }

    #[tool(
        description = "Runs multiple synchronous editing tool calls in one round-trip and one undo step (atomic rollback on error by default)."
    )]
    async fn batch_edit(&self, Parameters(args): Parameters<BatchEditArgs>) -> ToolReturn {
        self.call(ToolCall::BatchEdit(args)).await
    }

    #[tool(
        description = "Lists assets in the local Tandem user library (~/.local/share/tandem/library), including ribbon-audio-music, ribbon-audio-sfx and ribbon-sticker-catalog."
    )]
    async fn list_library(&self, Parameters(args): Parameters<ListLibraryArgs>) -> ToolReturn {
        self.call(ToolCall::ListLibrary(args)).await
    }

    #[tool(
        description = "Imports (if needed) and inserts a Tandem user library item onto an audio/video track by item_id or query/category."
    )]
    async fn insert_library_item(
        &self,
        Parameters(args): Parameters<InsertLibraryItemArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::InsertLibraryItem(args)).await
    }

    #[tool(
        description = "Generates and renders a native Remotion infographic using Tandem's VISUAL_RULES queue (ProRes 4444 alpha .mov when transparent), working headlessly or in the GUI, and optionally inserts it on a video track."
    )]
    async fn generate_infographic(
        &self,
        Parameters(args): Parameters<GenerateInfographicArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::GenerateInfographic(args)).await
    }

    #[tool(
        description = "Lists Remotion infographic jobs for the current project (stage, prompt, output_path, error, optional source) and reports whether the local Remotion runtime is ready."
    )]
    async fn list_infographics(
        &self,
        Parameters(args): Parameters<ListInfographicsArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::ListInfographics(args)).await
    }

    #[tool(
        description = "Renders raw Remotion TSX source directly to ProRes 4444 alpha (.mov) or H.264 (.mp4) without a second LLM call, and optionally imports/inserts it onto a video track."
    )]
    async fn render_infographic_tsx(
        &self,
        Parameters(args): Parameters<RenderInfographicTsxArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::RenderInfographicTsx(args)).await
    }

    #[tool(
        description = "Slides the source window of media clips inside their timeline span without moving them."
    )]
    async fn slip_clips(&self, Parameters(args): Parameters<SlipClipsArgs>) -> ToolReturn {
        self.call(ToolCall::SlipClips(args)).await
    }

    #[tool(
        description = "Replaces a clip's source media keeping its position, length (clamped to media end), effects and fades."
    )]
    async fn replace_clip_media(
        &self,
        Parameters(args): Parameters<ReplaceClipMediaArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::ReplaceClipMedia(args)).await
    }

    #[tool(
        description = "Finds and optionally closes all empty gaps spanning every track of a timeline in one undo step."
    )]
    async fn close_all_gaps(&self, Parameters(args): Parameters<CloseAllGapsArgs>) -> ToolReturn {
        self.call(ToolCall::CloseAllGaps(args)).await
    }

    #[tool(description = "Reverses or un-reverses media clips.")]
    async fn set_clips_reversed(
        &self,
        Parameters(args): Parameters<SetClipsReversedArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::SetClipsReversed(args)).await
    }

    #[tool(description = "Removes an unlocked track from a timeline.")]
    async fn remove_track(&self, Parameters(args): Parameters<RemoveTrackArgs>) -> ToolReturn {
        self.call(ToolCall::RemoveTrack(args)).await
    }

    #[tool(description = "Updates a timeline's fps, resolution or project processing precision.")]
    async fn set_timeline_settings(
        &self,
        Parameters(args): Parameters<SetTimelineSettingsArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::SetTimelineSettings(args)).await
    }

    #[tool(
        description = "Selectively copies transform, filters, asset effects, masks, blend mode, gain or fades from one clip to target clips."
    )]
    async fn copy_clip_attributes(
        &self,
        Parameters(args): Parameters<CopyClipAttributesArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::CopyClipAttributes(args)).await
    }

    #[tool(description = "Returns undo/redo history position and labels.")]
    async fn get_history(&self) -> ToolReturn {
        self.call(ToolCall::GetHistory).await
    }

    #[tool(description = "Creates a folder in the media pool.")]
    async fn create_folder(&self, Parameters(args): Parameters<CreateFolderArgs>) -> ToolReturn {
        self.call(ToolCall::CreateFolder(args)).await
    }

    #[tool(description = "Renames a media pool folder.")]
    async fn rename_folder(&self, Parameters(args): Parameters<RenameFolderArgs>) -> ToolReturn {
        self.call(ToolCall::RenameFolder(args)).await
    }

    #[tool(description = "Moves a media pool folder under another parent folder (or root).")]
    async fn move_folder(&self, Parameters(args): Parameters<MoveFolderArgs>) -> ToolReturn {
        self.call(ToolCall::MoveFolder(args)).await
    }

    #[tool(description = "Deletes a media pool folder.")]
    async fn delete_folder(&self, Parameters(args): Parameters<FolderArgs>) -> ToolReturn {
        self.call(ToolCall::DeleteFolder(args)).await
    }

    #[tool(
        description = "Moves media pool items into a folder (or root when folder_id is omitted)."
    )]
    async fn move_media_to_folder(
        &self,
        Parameters(args): Parameters<MoveMediaToFolderArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::MoveMediaToFolder(args)).await
    }

    #[tool(description = "Removes a media item from the media pool.")]
    async fn remove_media(&self, Parameters(args): Parameters<MediaIdArgs>) -> ToolReturn {
        self.call(ToolCall::RemoveMedia(args)).await
    }

    #[tool(description = "Relinks a media pool item to a new file path and re-probes it.")]
    async fn relink_media(&self, Parameters(args): Parameters<RelinkMediaArgs>) -> ToolReturn {
        self.call(ToolCall::RelinkMedia(args)).await
    }

    #[tool(description = "Sets tags on one or more media pool items.")]
    async fn set_media_tags(&self, Parameters(args): Parameters<SetMediaTagsArgs>) -> ToolReturn {
        self.call(ToolCall::SetMediaTags(args)).await
    }

    #[tool(
        description = "Applies or clears ColorCorrection grade adjustments (temperature, tint, brightness, contrast, saturation, highlights, shadows, vignette, offset_luma) and optional .cube LUT."
    )]
    async fn set_color_grade(&self, Parameters(args): Parameters<SetColorGradeArgs>) -> ToolReturn {
        self.call(ToolCall::SetColorGrade(args)).await
    }

    #[tool(
        description = "Sets, updates or removes a built-in clip filter (gaussian_blur, box_blur, exposure, drop_shadow, colorize, chroma_key)."
    )]
    async fn set_clip_filter(&self, Parameters(args): Parameters<SetClipFilterArgs>) -> ToolReturn {
        self.call(ToolCall::SetClipFilter(args)).await
    }

    #[tool(
        description = "Sets background canvas fill behind a video clip (none, blur, color, image) — ideal for fitting horizontal clips in 9:16."
    )]
    async fn set_clip_canvas(&self, Parameters(args): Parameters<SetClipCanvasArgs>) -> ToolReturn {
        self.call(ToolCall::SetClipCanvas(args)).await
    }

    #[tool(description = "Sets the compositing blend mode on one or more video clips.")]
    async fn set_clip_blend_mode(
        &self,
        Parameters(args): Parameters<SetClipBlendModeArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::SetClipBlendMode(args)).await
    }

    #[tool(
        description = "Enables or configures AI background removal (cutout threshold, softness, expand, invert) on video clips."
    )]
    async fn set_clip_cutout(&self, Parameters(args): Parameters<SetClipCutoutArgs>) -> ToolReturn {
        self.call(ToolCall::SetClipCutout(args)).await
    }

    #[tool(
        description = "Sets procedural clip motion (wiggle presets: none/handheld/shake/earthquake/drift, position/rotation/zoom/frequency, posterize_fps)."
    )]
    async fn set_clip_motion(&self, Parameters(args): Parameters<SetClipMotionArgs>) -> ToolReturn {
        self.call(ToolCall::SetClipMotion(args)).await
    }

    #[tool(
        description = "Sets or clears a voice changer effect on audio clips (none, chipmunk, deep, robot, echo, telephone, megaphone)."
    )]
    async fn set_clip_voice(&self, Parameters(args): Parameters<SetClipVoiceArgs>) -> ToolReturn {
        self.call(ToolCall::SetClipVoice(args)).await
    }

    #[tool(
        description = "Returns stored captions (words, lines, template, linked) along with SRT and plain-text output."
    )]
    async fn get_captions(&self, Parameters(args): Parameters<TimelineArgs>) -> ToolReturn {
        self.call(ToolCall::GetCaptions(args)).await
    }

    #[tool(
        description = "Edits a single caption line (set_text, retime, insert, set_linked) and rebuilds the subtitle clips."
    )]
    async fn edit_caption_line(
        &self,
        Parameters(args): Parameters<EditCaptionLineArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::EditCaptionLine(args)).await
    }

    #[tool(
        description = "Imports SRT subtitles (inline text or file path), stores word timestamps and builds subtitle clips from a template."
    )]
    async fn import_srt(&self, Parameters(args): Parameters<ImportSrtArgs>) -> ToolReturn {
        self.call(ToolCall::ImportSrt(args)).await
    }

    #[tool(
        description = "Exports a timeline's captions as SRT or plain text (inline and optionally to disk)."
    )]
    async fn export_srt(&self, Parameters(args): Parameters<ExportSrtArgs>) -> ToolReturn {
        self.call(ToolCall::ExportSrt(args)).await
    }

    #[tool(description = "Lists all built-in subtitle templates with their styling defaults.")]
    async fn list_subtitle_templates(&self) -> ToolReturn {
        self.call(ToolCall::ListSubtitleTemplates).await
    }

    #[tool(
        description = "Lists all built-in text animation preset ids (enter, exit, loop, subtitle_in)."
    )]
    async fn list_text_anim_presets(&self) -> ToolReturn {
        self.call(ToolCall::ListTextAnimPresets).await
    }

    #[tool(description = "Adds, replaces or clears beat markers on a timeline ruler.")]
    async fn set_beat_markers(
        &self,
        Parameters(args): Parameters<SetBeatMarkersArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::SetBeatMarkers(args)).await
    }

    #[tool(
        description = "Appends a built-in audio effect (mono, normalize, equalizer, compressor) to a mixer track or master."
    )]
    async fn add_audio_effect(
        &self,
        Parameters(args): Parameters<AddAudioEffectArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::AddAudioEffect(args)).await
    }

    #[tool(description = "Removes an audio effect by index from a mixer track or master.")]
    async fn remove_audio_effect(
        &self,
        Parameters(args): Parameters<RemoveAudioEffectArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::RemoveAudioEffect(args)).await
    }

    #[tool(description = "Reorders an audio effect on a mixer track or master.")]
    async fn move_audio_effect(
        &self,
        Parameters(args): Parameters<MoveAudioEffectArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::MoveAudioEffect(args)).await
    }

    #[tool(description = "Decodes and returns a single frame of a media pool item as a PNG image.")]
    async fn render_media_frame(
        &self,
        Parameters(args): Parameters<RenderMediaFrameArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::RenderMediaFrame(args)).await
    }

    #[tool(
        description = "Detects non-speech/silence spans in a media file using Tandem's native VAD analyzer."
    )]
    async fn detect_silences(
        &self,
        Parameters(args): Parameters<DetectSilencesArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::DetectSilences(args)).await
    }

    #[tool(
        description = "Revises an existing completed Remotion infographic job using its parent id and source."
    )]
    async fn revise_infographic(
        &self,
        Parameters(args): Parameters<ReviseInfographicArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::ReviseInfographic(args)).await
    }

    #[tool(description = "Requests cancellation of an active Remotion infographic job.")]
    async fn cancel_infographic(&self, Parameters(args): Parameters<JobArgs>) -> ToolReturn {
        self.call(ToolCall::CancelInfographic(args)).await
    }

    #[tool(
        description = "Deletes an infographic job folder from the project's AI sequences store."
    )]
    async fn delete_infographic(&self, Parameters(args): Parameters<JobArgs>) -> ToolReturn {
        self.call(ToolCall::DeleteInfographic(args)).await
    }

    #[tool(
        description = "Checks title clips on a timeline against bundled 9:16 social safe zones (TikTok, Instagram Reels, YouTube Shorts)."
    )]
    async fn check_safe_zones(
        &self,
        Parameters(args): Parameters<CheckSafeZonesArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::CheckSafeZones(args)).await
    }

    #[tool(
        description = "Applies a one-click Voice Enhance chain (denoise, auto level, vocal EQ, multiband compression). Presets: podcast (-16 LUFS), youtube (-14 LUFS), clear_speech (-15 LUFS)."
    )]
    async fn enhance_voice(&self, Parameters(args): Parameters<EnhanceVoiceArgs>) -> ToolReturn {
        self.call(ToolCall::EnhanceVoice(args)).await
    }

    #[tool(
        description = "Lists social/platform export presets (tiktok, reels, shorts, youtube_1080p, youtube_4k, podcast_mp3) with recommended resolution, fps, bitrate, loudness target, and safe zone."
    )]
    async fn list_export_presets(&self) -> ToolReturn {
        self.call(ToolCall::ListExportPresets).await
    }

    #[tool(
        description = "Lists all built-in and user style packs (subtitle template, transitions, animations, safe zone, and intro/outro flags)."
    )]
    async fn list_style_packs(&self) -> ToolReturn {
        self.call(ToolCall::ListStylePacks).await
    }

    #[tool(
        description = "Applies a style pack's subtitles restyle, transitions across adjacent cuts, and clip/text animations to a timeline in one undo step, returning recommended safe zone and any skipped sections."
    )]
    async fn apply_style_pack(
        &self,
        Parameters(args): Parameters<ApplyStylePackArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::ApplyStylePack(args)).await
    }

    #[tool(
        description = "Matches media pool B-roll against the timeline's captions using multi-word phrases and bilingual IT/EN synonyms. Set insert=true to place matched clips on a new video track."
    )]
    async fn plan_broll(&self, Parameters(args): Parameters<PlanBrollArgs>) -> ToolReturn {
        self.call(ToolCall::PlanBroll(args)).await
    }

    #[tool(
        description = "Measures EBU R128 / ITU-R BS.1770 integrated loudness (`integrated_lufs`) and true peak (`true_peak_dbtp`) after the timeline mixer, returning the timeline `revision`."
    )]
    async fn measure_loudness(
        &self,
        Parameters(args): Parameters<MeasureLoudnessArgs>,
    ) -> ToolReturn {
        self.call(ToolCall::MeasureLoudness(args)).await
    }

    #[tool(
        description = "One-call AI-first polish macro: applies a style pack, Voice Enhance preset, optional semantic B-roll, and returns a safe zone check."
    )]
    async fn magic_edit(&self, Parameters(args): Parameters<MagicEditArgs>) -> ToolReturn {
        self.call(ToolCall::MagicEdit(args)).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for VenturiServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("tandem", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }
}

#[cfg(unix)]
fn protocol_writer(out: ProtocolOut) -> tokio::fs::File {
    tokio::fs::File::from_std(out)
}

#[cfg(not(unix))]
fn protocol_writer(_: ProtocolOut) -> tokio::io::Stdout {
    tokio::io::stdout()
}

/// Serves MCP on stdin and the protected output until the client
/// disconnects. Blocking.
pub fn serve_stdio(handle: McpHandle, out: ProtocolOut) -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let service = VenturiServer::new(handle)
            .serve((tokio::io::stdin(), protocol_writer(out)))
            .await
            .map_err(std::io::Error::other)?;
        service.waiting().await.map_err(std::io::Error::other)?;
        Ok(())
    })
}

/// `vv-app mcp`: the session is served on this thread, the protocol on
/// another; returns when the client disconnects.
pub fn serve_headless_stdio(session: Session, out: ProtocolOut) -> std::io::Result<()> {
    #[allow(clippy::result_large_err)]
    let reject = |_: &mut Session, call: ToolCall| Err(call);
    serve_headless_stdio_with(session, out, reject)
}

pub fn serve_headless_stdio_with(
    session: Session,
    out: ProtocolOut,
    ext: impl FnMut(&mut Session, ToolCall) -> Result<crate::Dispatch, ToolCall>,
) -> std::io::Result<()> {
    let (handle, inbox) = channel(|| {});
    let transport = std::thread::spawn(move || serve_stdio(handle, out));
    crate::run_headless_with(session, inbox, ext);
    transport
        .join()
        .unwrap_or_else(|_| Err(std::io::Error::other("MCP transport panicked")))
}

#[cfg(test)]
#[path = "tests/server.rs"]
mod tests;
