//! Encoding + muxing into MP4 (H.264 x264/NVENC/VideoToolbox/Vulkan + AAC). It receives already
//! composited I420 frames (BT.709 limited) and already mixed PCM; it only
//! converts the audio into the AAC encoder's native format.

use ffmpeg::codec::{self, encoder};
use ffmpeg::format::sample::{Sample, Type as SampleType};
use ffmpeg::format::{self, Pixel};
use ffmpeg::software::resampling::context::Context as Resampler;
use ffmpeg::{ChannelLayout, Dictionary};
use ffmpeg_next as ffmpeg;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Async encoders (NVENC, Vulkan) answer EAGAIN to a send while their output
/// queue is full: drain the ready packets and retry instead of failing.
macro_rules! send_retrying {
    ($octx:expr, $state:expr, $send:expr) => {{
        let mut tries = 0u32;
        loop {
            match $send {
                Err(ffmpeg::Error::Other {
                    errno: ffmpeg::ffi::EAGAIN,
                }) if tries < 5000 => {
                    tries += 1;
                    let drained = drain_packets(
                        &mut *$octx,
                        &mut $state.encoder,
                        $state.stream_index,
                        $state.time_base,
                        $state.ost_time_base,
                    )?;
                    // Draining freed room: retry at once, wait only on a busy encoder.
                    if drained == 0 {
                        std::thread::sleep(std::time::Duration::from_millis(2));
                    }
                }
                other => break other,
            }
        }
    }};
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoCodecFamily {
    H264,
    Hevc,
    Av1,
    Vp9,
    ProRes,
    Gif,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoCodec {
    X264,
    Nvenc,
    VideoToolbox,
    Vulkan,
    X265,
    HevcNvenc,
    HevcVideoToolbox,
    HevcVulkan,
    SvtAv1,
    Av1Nvenc,
    Av1Vulkan,
    Vp9,
    ProRes,
    Gif,
}

impl VideoCodec {
    pub const ALL: [Self; 14] = [
        Self::X264,
        Self::Nvenc,
        Self::VideoToolbox,
        Self::Vulkan,
        Self::X265,
        Self::HevcNvenc,
        Self::HevcVideoToolbox,
        Self::HevcVulkan,
        Self::SvtAv1,
        Self::Av1Nvenc,
        Self::Av1Vulkan,
        Self::Vp9,
        Self::ProRes,
        Self::Gif,
    ];

    pub fn family(self) -> VideoCodecFamily {
        match self {
            Self::X264 | Self::Nvenc | Self::VideoToolbox | Self::Vulkan => VideoCodecFamily::H264,
            Self::X265 | Self::HevcNvenc | Self::HevcVideoToolbox | Self::HevcVulkan => {
                VideoCodecFamily::Hevc
            }
            Self::SvtAv1 | Self::Av1Nvenc | Self::Av1Vulkan => VideoCodecFamily::Av1,
            Self::Vp9 => VideoCodecFamily::Vp9,
            Self::ProRes => VideoCodecFamily::ProRes,
            Self::Gif => VideoCodecFamily::Gif,
        }
    }

    /// The H.264 encoders that can exist on this platform.
    pub fn choices() -> &'static [Self] {
        if cfg!(target_os = "macos") {
            &[Self::X264, Self::VideoToolbox]
        } else {
            &[Self::X264, Self::Nvenc, Self::Vulkan]
        }
    }

    /// All video encoders that can exist on this platform.
    pub fn all_choices() -> &'static [Self] {
        if cfg!(target_os = "macos") {
            &[
                Self::X264,
                Self::VideoToolbox,
                Self::X265,
                Self::HevcVideoToolbox,
                Self::SvtAv1,
                Self::Vp9,
                Self::ProRes,
                Self::Gif,
            ]
        } else {
            &[
                Self::X264,
                Self::Nvenc,
                Self::Vulkan,
                Self::X265,
                Self::HevcNvenc,
                Self::HevcVulkan,
                Self::SvtAv1,
                Self::Av1Nvenc,
                Self::Av1Vulkan,
                Self::Vp9,
                Self::ProRes,
                Self::Gif,
            ]
        }
    }

    fn is_hardware(self) -> bool {
        matches!(
            self,
            Self::Nvenc
                | Self::HevcNvenc
                | Self::Av1Nvenc
                | Self::VideoToolbox
                | Self::HevcVideoToolbox
                | Self::Vulkan
                | Self::HevcVulkan
                | Self::Av1Vulkan
        )
    }

    /// True when the family has a compiled software encoder or a hardware
    /// encoder whose runtime probe succeeded.
    pub fn family_available(family: VideoCodecFamily) -> bool {
        crate::probe::ensure_init();
        Self::all_choices()
            .iter()
            .copied()
            .filter(|c| c.family() == family)
            .any(|c| {
                if c.is_hardware() {
                    c.availability() == Some(true)
                } else {
                    encoder::find_by_name(c.ffmpeg_name()).is_some()
                }
            })
    }

    pub fn best_for_family(family: VideoCodecFamily) -> Self {
        crate::probe::ensure_init();
        let gpu: &[Self] = match family {
            VideoCodecFamily::H264 => &[Self::Nvenc, Self::VideoToolbox],
            VideoCodecFamily::Hevc => &[Self::HevcNvenc, Self::HevcVideoToolbox],
            VideoCodecFamily::Av1 => &[Self::Av1Nvenc],
            VideoCodecFamily::Vp9 | VideoCodecFamily::ProRes | VideoCodecFamily::Gif => &[],
        };
        let fallback = match family {
            VideoCodecFamily::H264 => Self::X264,
            VideoCodecFamily::Hevc => Self::X265,
            VideoCodecFamily::Av1 => Self::SvtAv1,
            VideoCodecFamily::Vp9 => Self::Vp9,
            VideoCodecFamily::ProRes => Self::ProRes,
            VideoCodecFamily::Gif => Self::Gif,
        };
        if let Some(hw) = gpu
            .iter()
            .copied()
            .find(|c| Self::all_choices().contains(c) && c.availability() == Some(true))
        {
            return hw;
        }
        if encoder::find_by_name(fallback.ffmpeg_name()).is_some() {
            return fallback;
        }
        // Vulkan encoders are skipped above when a software encoder exists;
        // use one only when it is the sole working encoder in this build.
        Self::all_choices()
            .iter()
            .copied()
            .find(|c| c.family() == family && c.is_hardware() && c.availability() == Some(true))
            .unwrap_or(fallback)
    }

    fn ffmpeg_name(self) -> &'static str {
        match self {
            Self::X264 => "libx264",
            Self::Nvenc => "h264_nvenc",
            Self::VideoToolbox => "h264_videotoolbox",
            Self::Vulkan => "h264_vulkan",
            Self::X265 => "libx265",
            Self::HevcNvenc => "hevc_nvenc",
            Self::HevcVideoToolbox => "hevc_videotoolbox",
            Self::HevcVulkan => "hevc_vulkan",
            Self::SvtAv1 => "libsvtav1",
            Self::Av1Nvenc => "av1_nvenc",
            Self::Av1Vulkan => "av1_vulkan",
            Self::Vp9 => "libvpx-vp9",
            Self::ProRes => "prores_ks",
            Self::Gif => "gif",
        }
    }

    /// From fastest to slowest.
    pub fn presets(self) -> &'static [&'static str] {
        match self {
            Self::X264 | Self::X265 => &[
                "ultrafast",
                "superfast",
                "veryfast",
                "faster",
                "fast",
                "medium",
                "slow",
                "slower",
                "veryslow",
            ],
            Self::Nvenc | Self::HevcNvenc | Self::Av1Nvenc => {
                &["p1", "p2", "p3", "p4", "p5", "p6", "p7"]
            }
            Self::SvtAv1 => &["12", "10", "8", "6", "4"],
            Self::VideoToolbox
            | Self::HevcVideoToolbox
            | Self::Vulkan
            | Self::HevcVulkan
            | Self::Av1Vulkan
            | Self::Vp9
            | Self::ProRes
            | Self::Gif => &[],
        }
    }

    pub fn default_preset(self) -> &'static str {
        match self {
            // At equal CRF, quality similar to "medium", ~3× faster and
            // ~2× larger files.
            Self::X264 | Self::X265 => "superfast",
            Self::Nvenc | Self::HevcNvenc | Self::Av1Nvenc => "p5",
            Self::SvtAv1 => "8",
            Self::VideoToolbox
            | Self::HevcVideoToolbox
            | Self::Vulkan
            | Self::HevcVulkan
            | Self::Av1Vulkan
            | Self::Vp9
            | Self::ProRes
            | Self::Gif => "",
        }
    }

    /// The scale of `VideoSettings::quality`.
    pub fn quality_range(self) -> std::ops::RangeInclusive<u8> {
        match self {
            Self::X264
            | Self::X265
            | Self::Nvenc
            | Self::HevcNvenc
            | Self::Av1Nvenc
            | Self::Vulkan
            | Self::HevcVulkan
            | Self::Av1Vulkan => 0..=51,
            Self::SvtAv1 | Self::Vp9 => 0..=63,
            Self::ProRes => 0..=5,
            Self::VideoToolbox | Self::HevcVideoToolbox => 1..=100,
            Self::Gif => 1..=1,
        }
    }

    /// Whether a higher `quality` means a better picture: VideoToolbox's
    /// scale goes up, the quantizers of the others down.
    pub fn quality_rises(self) -> bool {
        matches!(
            self,
            Self::VideoToolbox | Self::HevcVideoToolbox | Self::ProRes
        )
    }

    pub fn default_quality(self) -> u8 {
        match self {
            Self::X264 | Self::Nvenc => 20,
            Self::X265 | Self::HevcNvenc | Self::Av1Nvenc => 22,
            Self::SvtAv1 => 30,
            Self::Vp9 => 32,
            Self::ProRes => 3, // ProRes 422 HQ
            Self::Gif => 1,
            // A constant QP spends more than a CRF at the same number.
            Self::Vulkan | Self::HevcVulkan | Self::Av1Vulkan => 23,
            Self::VideoToolbox | Self::HevcVideoToolbox => 65,
        }
    }

    /// Tries to actually encode a few frames (result cached): NVENC is
    /// compiled into many ffmpeg builds even where there is no NVIDIA GPU,
    /// a Vulkan driver may have no encode queue, VideoToolbox has no
    /// constant quality on Intel Macs, and the first open can cost a second.
    /// An encoder that opens but writes wrong colors is left out too: ANV's
    /// experimental encode on Gen9 drops the Cr plane.
    pub fn is_available(self) -> bool {
        *AVAILABLE[self as usize].get_or_init(|| {
            crate::probe::ensure_init();
            match self.check_colors() {
                Ok(None) => true,
                Ok(Some(got)) => {
                    eprintln!(
                        "{} encodes {CHECK_COLOR:?} as {got:?}: not offered, the export stays on the CPU",
                        self.ffmpeg_name()
                    );
                    false
                }
                Err(_) => false,
            }
        })
    }

    /// Like `is_available` without blocking: the first call starts the check
    /// on a thread, `None` until it is done.
    pub fn availability(self) -> Option<bool> {
        static STARTED: [AtomicBool; 14] = [const { AtomicBool::new(false) }; 14];
        if let Some(&available) = AVAILABLE[self as usize].get() {
            return Some(available);
        }
        if !STARTED[self as usize].swap(true, Ordering::Relaxed) {
            std::thread::spawn(move || self.is_available());
        }
        None
    }

    /// Encodes and decodes back a solid `CHECK_COLOR`: the YUV it came back
    /// as if it is not the same.
    fn check_colors(self) -> Result<Option<[u8; 3]>, crate::MediaError> {
        const SIZE: usize = 256;
        let settings = VideoSettings::for_codec(self);
        let ext = match self {
            Self::Vp9 => "webm",
            Self::ProRes => "mov",
            Self::Gif => "gif",
            _ => "mp4",
        };
        let path = std::env::temp_dir().join(format!(
            "venturi-encoder-check-{}-{self:?}.{ext}",
            std::process::id()
        ));
        let checked = (|| {
            let fps = vv_core::Rational::new(25, 1);
            let mut encoder = Encoder::new(&path, SIZE as u32, SIZE as u32, fps, &settings, None)?;
            let frame = solid_i420(SIZE, SIZE, CHECK_COLOR);
            for _ in 0..5 {
                encoder.write_video_frame(&frame)?;
            }
            encoder.finish()?;
            let mut decoder = crate::decode::Decoder::open(&path)?;
            let (_, decoded) = decoder.next_frame()?.ok_or_else(|| {
                crate::MediaError::NoStream(format!("{} wrote no frame", self.ffmpeg_name()))
            })?;
            if self == Self::Gif {
                return Ok(None);
            }
            let (u, v) = decoded.chroma_at(SIZE / 4, SIZE / 4);
            let got = [decoded.y[SIZE / 2 * SIZE + SIZE / 2], u, v];
            let same = got
                .iter()
                .zip(CHECK_COLOR)
                .all(|(&g, w)| g.abs_diff(w) <= 4);
            Ok(if same { None } else { Some(got) })
        })();
        let _ = std::fs::remove_file(&path);
        checked
    }
}

static AVAILABLE: [OnceLock<bool>; 14] = [const { OnceLock::new() }; 14];

/// Red in BT.709 limited range: Y, U and V all far from each other and from
/// the neutral 128, so a swapped or missing chroma plane shows.
const CHECK_COLOR: [u8; 3] = [63, 102, 240];

/// A dense I420 frame of one color, as `Encoder::write_video_frame` takes it.
pub(crate) fn solid_i420(width: usize, height: usize, [y, u, v]: [u8; 3]) -> Vec<u8> {
    let chroma = width.div_ceil(2) * height.div_ceil(2);
    let mut data = vec![y; width * height];
    data.extend(std::iter::repeat_n(u, chroma));
    data.extend(std::iter::repeat_n(v, chroma));
    data
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoSettings {
    pub codec: VideoCodec,
    /// One of `codec.presets()`.
    pub preset: String,
    /// CRF for x264, CQ for NVENC: lower = higher quality.
    pub quality: u8,
    /// A target bitrate instead of the constant `quality`.
    pub bitrate: Option<VideoBitrate>,
}

/// A bitrate target of the video encoder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoBitrate {
    pub kbps: u32,
    /// Constant (CBR) instead of variable (VBR).
    pub constant: bool,
}

impl VideoSettings {
    pub fn for_codec(codec: VideoCodec) -> Self {
        Self {
            codec,
            preset: codec.default_preset().into(),
            quality: codec.default_quality(),
            bitrate: None,
        }
    }
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self::for_codec(VideoCodec::X264)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioCodec {
    Aac,
    FdkAac,
    Opus,
}

impl AudioCodec {
    pub const ALL: [Self; 3] = [Self::Aac, Self::FdkAac, Self::Opus];

    fn ffmpeg_name(self) -> &'static str {
        match self {
            Self::Aac => "aac",
            Self::FdkAac => "libfdk_aac",
            Self::Opus => "libopus",
        }
    }

    pub fn is_available(self) -> bool {
        crate::probe::ensure_init();
        encoder::find_by_name(self.ffmpeg_name()).is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioSettings {
    pub codec: AudioCodec,
    pub bitrate_kbps: u32,
    /// Only for `AudioCodec::Aac`: "fast" coder instead of "twoloop", much
    /// quicker in stereo at slightly lower quality.
    pub fast_coder: bool,
}

pub const DEFAULT_AUDIO_BITRATE_KBPS: u32 = 320;

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            codec: AudioCodec::Aac,
            bitrate_kbps: DEFAULT_AUDIO_BITRATE_KBPS,
            fast_coder: false,
        }
    }
}

struct VideoState {
    encoder: encoder::Video,
    stream_index: usize,
    /// Encoder time base (1/fps: one pts unit = one frame), different from
    /// the output stream's (`ost_time_base`), onto which the packets must be
    /// rescaled before writing them (MP4 muxer).
    time_base: ffmpeg::Rational,
    ost_time_base: ffmpeg::Rational,
    next_pts: i64,
    /// Staging frame of the encoders that take GPU frames (Vulkan): they
    /// accept NV12, not three-plane I420.
    nv12: Option<ffmpeg::frame::Video>,
    /// Reused CPU YUV420P staging frame to avoid allocating per frame.
    staging_yuv: Option<ffmpeg::frame::Video>,
    /// Pixel format converter for encoders that do not take YUV420P (ProRes, GIF).
    scaler: Option<(ffmpeg::software::scaling::Context, ffmpeg::frame::Video)>,
}

struct AudioState {
    encoder: encoder::Audio,
    /// F32 packed -> AAC encoder format, same rate (resampling is already
    /// done upstream).
    resampler: Resampler,
    input_layout: ChannelLayout,
    stream_index: usize,
    time_base: ffmpeg::Rational,
    ost_time_base: ffmpeg::Rational,
    /// Samples per channel the AAC encoder expects in each frame
    /// (fixed for the native `aac` encoder, not variable frame size).
    frame_size: usize,
    channels: u16,
    rate: u32,
    /// Interleaved samples accumulated while waiting to reach a multiple
    /// of `frame_size * channels`.
    pending: Vec<f32>,
    next_pts: i64,
}

/// Video encoder + optional audio + muxer, one frame at a time. One per
/// export.
pub struct Encoder {
    octx: format::context::Output,
    video: VideoState,
    audio: Option<AudioState>,
}

impl Encoder {
    /// `audio`: `Some((sample_rate, channels, settings))` if the project
    /// has an audio track to export, `None` for a video-only export.
    pub fn new(
        path: &Path,
        width: u32,
        height: u32,
        fps: vv_core::Rational,
        video: &VideoSettings,
        audio: Option<(u32, u16, &AudioSettings)>,
    ) -> Result<Self, crate::MediaError> {
        crate::probe::ensure_init();

        let mut octx = format::output(path)?;
        let global_header = octx.format().flags().contains(format::Flags::GLOBAL_HEADER);

        let (video_encoder, nv12, scaler) =
            open_video_encoder(video, width, height, fps, global_header)?;
        let video_time_base = video_encoder.time_base();
        let mut video_ost = octx.add_stream(video_encoder.codec())?;
        let video_stream_index = video_ost.index();
        video_ost.set_parameters(&video_encoder);

        let is_webm = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("webm"));
        let audio_state = match audio {
            Some((sample_rate, channels, settings)) if video.codec != VideoCodec::Gif => {
                let codec = if is_webm && settings.codec != AudioCodec::Opus {
                    AudioCodec::Opus
                } else {
                    settings.codec
                };
                Some(open_audio_stream(
                    &mut octx,
                    codec.ffmpeg_name(),
                    sample_rate,
                    channels,
                    settings.bitrate_kbps,
                    (codec == AudioCodec::Aac).then_some(settings.fast_coder),
                    global_header,
                )?)
            }
            _ => None,
        };

        octx.write_header()?;

        // The muxer may normalize the time_base declared during
        // `write_header`: the *effective* one of the output stream must be
        // read back from there, not assumed equal to the encoder's.
        let video_ost_time_base = octx.stream(video_stream_index).unwrap().time_base();
        let video = VideoState {
            encoder: video_encoder,
            stream_index: video_stream_index,
            time_base: video_time_base,
            ost_time_base: video_ost_time_base,
            next_pts: 0,
            nv12,
            staging_yuv: None,
            scaler,
        };

        let audio = audio_state.map(|mut state| {
            state.ost_time_base = octx.stream(state.stream_index).unwrap().time_base();
            state
        });

        Ok(Self { octx, video, audio })
    }

    /// `i420`: dense and consecutive Y, U, V planes, chroma `(w+1)/2 x (h+1)/2`
    /// (the format of `vv_render::Compositor::render_layers_i420`) — one
    /// video frame of output advanced.
    pub fn write_video_frame(&mut self, i420: &[u8]) -> Result<(), crate::MediaError> {
        let video = &mut self.video;
        let width = video.encoder.width() as usize;
        let height = video.encoder.height() as usize;
        let chroma_width = width.div_ceil(2);
        let (luma, chroma) = i420.split_at(width * height);
        let (u, v) = chroma.split_at(chroma.len() / 2);
        let pts = video.next_pts;
        match &mut video.nv12 {
            Some(nv12) => {
                detach_from_upload(nv12)?;
                fill_plane(nv12, 0, luma, width);
                interleave_chroma(nv12, u, v, chroma_width);
                // SAFETY: the encoder was opened with `hw_frames_ctx`
                // (`attach_vulkan_frames`).
                let mut frame = unsafe { upload((*video.encoder.as_ptr()).hw_frames_ctx, nv12)? };
                frame.set_pts(Some(pts));
                frame.set_kind(ffmpeg::picture::Type::None);
                send_retrying!(&mut self.octx, video, video.encoder.send_frame(&frame))?;
            }
            None => {
                let yuv = video.staging_yuv.get_or_insert_with(|| {
                    ffmpeg::frame::Video::new(Pixel::YUV420P, width as u32, height as u32)
                });
                detach_if_busy(yuv, Pixel::YUV420P)?;
                fill_plane(yuv, 0, luma, width);
                fill_plane(yuv, 1, u, chroma_width);
                fill_plane(yuv, 2, v, chroma_width);
                if let Some((scaler, dst)) = &mut video.scaler {
                    detach_if_busy(dst, dst.format())?;
                    scaler.run(yuv, dst)?;
                    dst.set_pts(Some(pts));
                    dst.set_kind(ffmpeg::picture::Type::None);
                    send_retrying!(&mut self.octx, video, video.encoder.send_frame(dst))?;
                } else {
                    yuv.set_pts(Some(pts));
                    yuv.set_kind(ffmpeg::picture::Type::None);
                    send_retrying!(&mut self.octx, video, video.encoder.send_frame(yuv))?;
                }
            }
        }
        video.next_pts += 1;
        drain_packets(
            &mut self.octx,
            &mut video.encoder,
            video.stream_index,
            video.time_base,
            video.ost_time_base,
        )?;
        Ok(())
    }
    /// `samples`: interleaved f32 PCM, already at the sample rate/channels declared
    /// in `new`. Buffers internally at AAC frame boundaries
    /// (`frame_size`); no-op if the project has no audio.
    pub fn write_audio_samples(&mut self, samples: &[f32]) -> Result<(), crate::MediaError> {
        let Self { octx, audio, .. } = self;
        let Some(audio) = audio else {
            return Ok(());
        };
        // Never `drain` from the head of `pending` block by block: with all
        // the export audio at once it becomes quadratic (minutes).
        let mut pending = std::mem::take(&mut audio.pending);
        pending.extend_from_slice(samples);
        let frame_len = audio.frame_size * audio.channels as usize;
        let mut chunks = pending.chunks_exact(frame_len);
        for chunk in &mut chunks {
            write_audio_chunk(octx, audio, chunk)?;
        }
        let keep = chunks.remainder().len();
        let start = pending.len() - keep;
        if keep > 0 && start > 0 {
            pending.copy_within(start.., 0);
        }
        pending.truncate(keep);
        audio.pending = pending;
        Ok(())
    }

    /// Flushes the encoders and `write_trailer`. The last audio block must be
    /// padded with silence: native AAC only accepts frames of `frame_size`.
    pub fn finish(mut self) -> Result<(), crate::MediaError> {
        let video = &mut self.video;
        send_retrying!(&mut self.octx, video, video.encoder.send_eof())?;
        drain_packets(
            &mut self.octx,
            &mut video.encoder,
            video.stream_index,
            video.time_base,
            video.ost_time_base,
        )?;

        if let Some(mut audio) = self.audio.take() {
            if !audio.pending.is_empty() {
                let frame_len = audio.frame_size * audio.channels as usize;
                audio.pending.resize(frame_len, 0.0);
                let chunk = std::mem::take(&mut audio.pending);
                write_audio_chunk(&mut self.octx, &mut audio, &chunk)?;
            }
            send_retrying!(&mut self.octx, audio, audio.encoder.send_eof())?;
            drain_packets(
                &mut self.octx,
                &mut audio.encoder,
                audio.stream_index,
                audio.time_base,
                audio.ost_time_base,
            )?;
        }

        self.octx.write_trailer()?;
        Ok(())
    }
}

/// The formats of a separate audio file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioFileFormat {
    Mp3,
    Wav,
    Aac,
    Flac,
}

impl AudioFileFormat {
    pub const ALL: [Self; 4] = [Self::Mp3, Self::Wav, Self::Aac, Self::Flac];

    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::Aac => "aac",
            Self::Flac => "flac",
        }
    }

    fn ffmpeg_name(self) -> &'static str {
        match self {
            Self::Mp3 => "libmp3lame",
            Self::Wav => "pcm_s16le",
            Self::Aac => "aac",
            Self::Flac => "flac",
        }
    }

    /// Lossless formats ignore the bitrate.
    pub fn uses_bitrate(self) -> bool {
        matches!(self, Self::Mp3 | Self::Aac)
    }

    pub fn is_available(self) -> bool {
        crate::probe::ensure_init();
        encoder::find_by_name(self.ffmpeg_name()).is_some()
    }
}

/// Mixed PCM into an audio-only file.
pub struct AudioFileEncoder {
    octx: format::context::Output,
    audio: AudioState,
}

impl AudioFileEncoder {
    /// The container comes from the extension of `path`.
    pub fn new(
        path: &Path,
        sample_rate: u32,
        channels: u16,
        format: AudioFileFormat,
        bitrate_kbps: u32,
    ) -> Result<Self, crate::MediaError> {
        crate::probe::ensure_init();
        let mut octx = format::output(path)?;
        let global_header = octx.format().flags().contains(format::Flags::GLOBAL_HEADER);
        let audio = open_audio_stream(
            &mut octx,
            format.ffmpeg_name(),
            sample_rate,
            channels,
            bitrate_kbps,
            (format == AudioFileFormat::Aac).then_some(true),
            global_header,
        )?;
        octx.write_header()?;
        let mut audio = audio;
        audio.ost_time_base = octx.stream(audio.stream_index).unwrap().time_base();
        Ok(Self { octx, audio })
    }

    pub fn write_samples(&mut self, samples: &[f32]) -> Result<(), crate::MediaError> {
        let Self { octx, audio } = self;
        let mut pending = std::mem::take(&mut audio.pending);
        pending.extend_from_slice(samples);
        let frame_len = audio.frame_size * audio.channels as usize;
        let mut chunks = pending.chunks_exact(frame_len);
        for chunk in &mut chunks {
            write_audio_chunk(octx, audio, chunk)?;
        }
        let keep = chunks.remainder().len();
        let start = pending.len() - keep;
        if keep > 0 && start > 0 {
            pending.copy_within(start.., 0);
        }
        pending.truncate(keep);
        audio.pending = pending;
        Ok(())
    }

    pub fn finish(mut self) -> Result<(), crate::MediaError> {
        let audio = &mut self.audio;
        if !audio.pending.is_empty() {
            let frame_len = audio.frame_size * audio.channels as usize;
            audio.pending.resize(frame_len, 0.0);
            let chunk = std::mem::take(&mut audio.pending);
            write_audio_chunk(&mut self.octx, audio, &chunk)?;
        }
        send_retrying!(&mut self.octx, audio, audio.encoder.send_eof())?;
        drain_packets(
            &mut self.octx,
            &mut audio.encoder,
            audio.stream_index,
            audio.time_base,
            audio.ost_time_base,
        )?;
        self.octx.write_trailer()?;
        Ok(())
    }
}

fn write_audio_chunk(
    octx: &mut format::context::Output,
    audio: &mut AudioState,
    samples: &[f32],
) -> Result<(), crate::MediaError> {
    let channels = audio.channels as usize;
    let frame_len = samples.len() / channels.max(1);
    let mut src = ffmpeg::frame::Audio::new(
        Sample::F32(SampleType::Packed),
        frame_len,
        audio.input_layout,
    );
    src.set_rate(audio.rate);
    {
        let (chunks, _) = src.data_mut(0).as_chunks_mut::<4>();
        for (bytes, &sample) in chunks.iter_mut().zip(samples.iter()) {
            *bytes = sample.to_ne_bytes();
        }
    }

    let mut resampled = ffmpeg::frame::Audio::empty();
    audio.resampler.run(&src, &mut resampled)?;
    resampled.set_pts(Some(audio.next_pts));
    audio.next_pts += frame_len as i64;

    send_retrying!(octx, audio, audio.encoder.send_frame(&resampled))?;
    drain_packets(
        octx,
        &mut audio.encoder,
        audio.stream_index,
        audio.time_base,
        audio.ost_time_base,
    )?;
    Ok(())
}

/// Adds an audio stream to `octx` and opens its encoder. `aac_fast`: the
/// native AAC encoder's coder, `None` for the other encoders.
fn open_audio_stream(
    octx: &mut format::context::Output,
    codec_name: &str,
    sample_rate: u32,
    channels: u16,
    bitrate_kbps: u32,
    aac_fast: Option<bool>,
    global_header: bool,
) -> Result<AudioState, crate::MediaError> {
    let audio_codec = encoder::find_by_name(codec_name).ok_or_else(|| {
        crate::MediaError::NoStream(format!("encoder {codec_name} not available"))
    })?;
    let audio_ost = octx.add_stream(audio_codec)?;
    let audio_stream_index = audio_ost.index();

    let input_layout = if channels >= 2 {
        ChannelLayout::STEREO
    } else {
        ChannelLayout::MONO
    };

    let mut audio_ctx = codec::context::Context::new_with_codec(audio_codec)
        .encoder()
        .audio()?;
    audio_ctx.set_rate(sample_rate as i32);
    audio_ctx.set_bit_rate(bitrate_kbps as usize * 1000);
    audio_ctx.set_channel_layout(input_layout);
    audio_ctx.set_format(
        audio_codec
            .audio()?
            .formats()
            .and_then(|mut formats| formats.next())
            .ok_or_else(|| {
                crate::MediaError::NoStream(
                    "no sample format supported by the audio encoder".into(),
                )
            })?,
    );
    let audio_time_base = ffmpeg::Rational::new(1, sample_rate as i32);
    audio_ctx.set_time_base(audio_time_base);
    if global_header {
        audio_ctx.set_flags(codec::Flags::GLOBAL_HEADER);
    }
    let mut audio_opts = Dictionary::new();
    if let Some(fast) = aac_fast {
        audio_opts.set("aac_coder", if fast { "fast" } else { "twoloop" });
    }
    let audio_encoder = audio_ctx.open_as_with(audio_codec, audio_opts)?;
    let mut audio_ost = audio_ost;
    audio_ost.set_parameters(&audio_encoder);

    let out_format = audio_encoder.format();
    let out_layout = audio_encoder.channel_layout();
    let resampler = Resampler::get(
        Sample::F32(SampleType::Packed),
        input_layout,
        sample_rate,
        out_format,
        out_layout,
        sample_rate,
    )?;
    // PCM has no fixed frame size.
    let frame_size = match audio_encoder.frame_size() as usize {
        0 => 4096,
        size => size,
    };

    Ok(AudioState {
        encoder: audio_encoder,
        resampler,
        input_layout,
        stream_index: audio_stream_index,
        time_base: audio_time_base,
        // Updated after `write_header`.
        ost_time_base: audio_time_base,
        frame_size,
        channels,
        rate: sample_rate,
        pending: Vec::new(),
        next_pts: 0,
    })
}

/// The video encoder of `settings`, opened, plus optional NV12 staging frame
/// (Vulkan) or pixel format scaler (ProRes, GIF).
type OpenedVideo = (
    encoder::Video,
    Option<ffmpeg::frame::Video>,
    Option<(ffmpeg::software::scaling::Context, ffmpeg::frame::Video)>,
);

fn open_video_encoder(
    settings: &VideoSettings,
    width: u32,
    height: u32,
    fps: vv_core::Rational,
    global_header: bool,
) -> Result<OpenedVideo, crate::MediaError> {
    let name = settings.codec.ffmpeg_name();
    let codec = encoder::find_by_name(name)
        .ok_or_else(|| crate::MediaError::NoStream(format!("encoder {name} not available")))?;
    let mut ctx = codec::context::Context::new_with_codec(codec)
        .encoder()
        .video()?;
    let target_fmt = match settings.codec {
        VideoCodec::ProRes if settings.quality >= 4 => Pixel::YUV444P10LE,
        VideoCodec::ProRes => Pixel::YUV422P10LE,
        VideoCodec::Gif => Pixel::RGB8,
        _ => Pixel::YUV420P,
    };
    ctx.set_width(width);
    ctx.set_height(height);
    ctx.set_format(target_fmt);
    ctx.set_time_base(ffmpeg::Rational::new(fps.den, fps.num));
    ctx.set_frame_rate(Some(ffmpeg::Rational::new(fps.num, fps.den)));
    ctx.set_colorspace(ffmpeg::color::Space::BT709);
    ctx.set_color_range(ffmpeg::color::Range::MPEG);
    // ffmpeg-next has no setter for primaries/trc.
    unsafe {
        let raw = ctx.as_mut_ptr();
        (*raw).color_primaries = ffmpeg::ffi::AVColorPrimaries::AVCOL_PRI_BT709;
        (*raw).color_trc = ffmpeg::ffi::AVColorTransferCharacteristic::AVCOL_TRC_BT709;
    }
    let mut flags = codec::Flags::empty();
    if global_header {
        flags |= codec::Flags::GLOBAL_HEADER;
    }
    let mut opts = Dictionary::new();
    if !settings.codec.presets().is_empty() {
        opts.set("preset", &settings.preset);
    }
    let quality = settings.quality.to_string();
    let mut nv12 = None;
    if let Some(target) = settings.bitrate
        && !matches!(settings.codec, VideoCodec::ProRes | VideoCodec::Gif)
    {
        let bits = i64::from(target.kbps) * 1000;
        ctx.set_bit_rate(bits as usize);
        // One second of buffer; a CBR stream may not exceed its rate.
        let max_rate = if target.constant { bits } else { bits * 3 / 2 };
        // SAFETY: a context not opened yet.
        unsafe {
            let raw = ctx.as_mut_ptr();
            (*raw).rc_max_rate = max_rate;
            (*raw).rc_buffer_size = max_rate.min(i64::from(i32::MAX)) as i32;
        }
    }
    if settings.codec.family() == VideoCodecFamily::Hevc {
        // hvc1 is required by Apple/QuickTime and web players for HEVC in MP4/MOV.
        unsafe {
            (*ctx.as_mut_ptr()).codec_tag = u32::from_le_bytes(*b"hvc1");
        }
    }
    match (settings.codec, settings.bitrate) {
        (VideoCodec::X264, None) => opts.set("crf", &quality),
        (VideoCodec::X264, Some(target)) => {
            if target.constant {
                opts.set("nal-hrd", "cbr");
            }
        }
        (VideoCodec::X265, None) => {
            opts.set("crf", &quality);
            opts.set("x265-params", "log-level=error");
        }
        (VideoCodec::X265, Some(target)) => {
            let max_kbps = if target.constant {
                target.kbps
            } else {
                target.kbps * 3 / 2
            };
            let params = if target.constant {
                format!("log-level=error:vbv-maxrate={max_kbps}:vbv-bufsize={max_kbps}:cbr=1")
            } else {
                format!("log-level=error:vbv-maxrate={max_kbps}:vbv-bufsize={max_kbps}")
            };
            opts.set("x265-params", &params);
        }
        (VideoCodec::SvtAv1, None) => opts.set("crf", &quality),
        (VideoCodec::SvtAv1, Some(target)) => {
            opts.set(
                "svtav1-params",
                if target.constant { "rc=2" } else { "rc=1" },
            );
        }
        (VideoCodec::Vp9, None) => {
            let threads = std::thread::available_parallelism()
                .map_or(4, |n| n.get().min(16))
                .to_string();
            ctx.set_bit_rate(0);
            opts.set("crf", &quality);
            opts.set("row-mt", "1");
            opts.set("cpu-used", "4");
            opts.set("threads", &threads);
        }
        (VideoCodec::Vp9, Some(_)) => {
            let threads = std::thread::available_parallelism()
                .map_or(4, |n| n.get().min(16))
                .to_string();
            opts.set("row-mt", "1");
            opts.set("cpu-used", "4");
            opts.set("threads", &threads);
        }
        (VideoCodec::ProRes, _) => {
            opts.set("profile", &quality);
            opts.set("threads", "auto");
            ctx.set_bit_rate(0);
        }
        (VideoCodec::Gif, _) => {
            ctx.set_bit_rate(0);
        }
        (VideoCodec::Nvenc | VideoCodec::HevcNvenc | VideoCodec::Av1Nvenc, None) => {
            // Without bit_rate at 0, NVENC ignores `cq` and stays on the
            // context's default bitrate.
            ctx.set_bit_rate(0);
            opts.set("rc", "vbr");
            opts.set("cq", &quality);
        }
        (VideoCodec::Nvenc | VideoCodec::HevcNvenc | VideoCodec::Av1Nvenc, Some(target)) => {
            opts.set("rc", if target.constant { "cbr" } else { "vbr" });
        }
        (VideoCodec::VideoToolbox | VideoCodec::HevcVideoToolbox, None) => {
            // `-q:v`: constant quality, Apple Silicon only.
            flags |= codec::Flags::QSCALE;
            ctx.set_global_quality(settings.quality as i32 * ffmpeg::ffi::FF_QP2LAMBDA);
        }
        (VideoCodec::VideoToolbox | VideoCodec::HevcVideoToolbox, Some(_)) => {}
        (VideoCodec::Vulkan | VideoCodec::HevcVulkan | VideoCodec::Av1Vulkan, bitrate) => {
            // SAFETY: a context not opened yet.
            unsafe { attach_vulkan_frames(ctx.as_mut_ptr())? };
            match bitrate {
                None => {
                    opts.set("rc_mode", "cqp");
                    opts.set("qp", &quality);
                }
                Some(target) => opts.set("rc_mode", if target.constant { "cbr" } else { "vbr" }),
            }
            nv12 = Some(ffmpeg::frame::Video::new(Pixel::NV12, width, height));
        }
    }
    let scaler = if target_fmt != Pixel::YUV420P {
        let sws = ffmpeg::software::scaling::Context::get(
            Pixel::YUV420P,
            width,
            height,
            target_fmt,
            width,
            height,
            ffmpeg::software::scaling::Flags::BILINEAR,
        )?;
        let dst = ffmpeg::frame::Video::new(target_fmt, width, height);
        Some((sws, dst))
    } else {
        None
    };
    ctx.set_flags(flags);
    Ok((ctx.open_with(opts)?, nv12, scaler))
}

/// Gives `ctx` a pool of NV12 frames on the first Vulkan device.
///
/// # Safety
/// `ctx` must be a valid encoder context not opened yet, with its size set.
unsafe fn attach_vulkan_frames(
    ctx: *mut ffmpeg::ffi::AVCodecContext,
) -> Result<(), crate::MediaError> {
    unsafe {
        let frames = vulkan_frames((*ctx).width, (*ctx).height)?;
        // Freed with the context.
        (*ctx).hw_frames_ctx = frames;
        (*ctx).pix_fmt = ffmpeg::ffi::AVPixelFormat::AV_PIX_FMT_VULKAN;
    }
    Ok(())
}

/// A pool of NV12 frames on the first Vulkan device, owned by the caller.
fn vulkan_frames(
    width: i32,
    height: i32,
) -> Result<*mut ffmpeg::ffi::AVBufferRef, crate::MediaError> {
    use ffmpeg::ffi;
    let check = |ret: i32| {
        if ret < 0 {
            Err(crate::MediaError::from(ffmpeg::Error::from(ret)))
        } else {
            Ok(())
        }
    };
    // SAFETY: plain FFmpeg allocation calls, each result checked.
    unsafe {
        let mut device = std::ptr::null_mut();
        check(ffi::av_hwdevice_ctx_create(
            &mut device,
            ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_VULKAN,
            std::ptr::null(),
            std::ptr::null_mut(),
            0,
        ))?;
        let mut frames = ffi::av_hwframe_ctx_alloc(device);
        // The frames context holds its own reference to the device.
        ffi::av_buffer_unref(&mut device);
        if frames.is_null() {
            return Err(ffmpeg::Error::Other {
                errno: ffmpeg::error::ENOMEM,
            }
            .into());
        }
        let frames_ctx = &mut *((*frames).data as *mut ffi::AVHWFramesContext);
        frames_ctx.format = ffi::AVPixelFormat::AV_PIX_FMT_VULKAN;
        frames_ctx.sw_format = ffi::AVPixelFormat::AV_PIX_FMT_NV12;
        frames_ctx.width = width;
        frames_ctx.height = height;
        if let Err(e) = check(ffi::av_hwframe_ctx_init(frames)) {
            ffi::av_buffer_unref(&mut frames);
            return Err(e);
        }
        Ok(frames)
    }
}

/// Allocates a fresh staging frame only when the encoder still holds a
/// reference to the previous one; otherwise reuses the existing buffer.
fn detach_if_busy(
    frame: &mut ffmpeg::frame::Video,
    format: Pixel,
) -> Result<(), crate::MediaError> {
    // SAFETY: a valid frame.
    if unsafe { ffmpeg::ffi::av_frame_is_writable(frame.as_mut_ptr()) } == 0 {
        let fresh = ffmpeg::frame::Video::new(format, frame.width(), frame.height());
        if fresh.planes() == 0 {
            return Err(ffmpeg::Error::Other {
                errno: ffmpeg::error::ENOMEM,
            }
            .into());
        }
        *frame = fresh;
    }
    Ok(())
}

/// FFmpeg's Vulkan upload may map `nv12`'s memory and read it after
/// `upload` returns, holding a reference to it: then the next picture
/// goes into a frame of its own.
fn detach_from_upload(nv12: &mut ffmpeg::frame::Video) -> Result<(), crate::MediaError> {
    // SAFETY: a valid frame.
    if unsafe { ffmpeg::ffi::av_frame_is_writable(nv12.as_mut_ptr()) } == 0 {
        let fresh = ffmpeg::frame::Video::new(Pixel::NV12, nv12.width(), nv12.height());
        // `Video::new` hides a failed allocation behind a frame without planes.
        if fresh.planes() == 0 {
            return Err(ffmpeg::Error::Other {
                errno: ffmpeg::error::ENOMEM,
            }
            .into());
        }
        *nv12 = fresh;
    }
    Ok(())
}

/// `nv12` copied into a frame of the GPU pool `frames`.
///
/// # Safety
/// `frames` must be a pool of `vulkan_frames` at least as large as `nv12`.
unsafe fn upload(
    frames: *mut ffmpeg::ffi::AVBufferRef,
    nv12: &ffmpeg::frame::Video,
) -> Result<ffmpeg::frame::Video, crate::MediaError> {
    use ffmpeg::ffi;
    let mut gpu = ffmpeg::frame::Video::empty();
    // SAFETY: `gpu` is blank as both calls want it.
    unsafe {
        let ret = ffi::av_hwframe_get_buffer(frames, gpu.as_mut_ptr(), 0);
        if ret < 0 {
            return Err(ffmpeg::Error::from(ret).into());
        }
        let ret = ffi::av_hwframe_transfer_data(gpu.as_mut_ptr(), nv12.as_ptr(), 0);
        if ret < 0 {
            return Err(ffmpeg::Error::from(ret).into());
        }
    }
    Ok(gpu)
}

/// Writes the dense `u` and `v` planes (rows of `row_width` samples) as
/// NV12's interleaved chroma plane.
fn interleave_chroma(frame: &mut ffmpeg::frame::Video, u: &[u8], v: &[u8], row_width: usize) {
    let stride = frame.stride(1);
    let data = frame.data_mut(1);
    let rows = u
        .chunks_exact(row_width.max(1))
        .zip(v.chunks_exact(row_width.max(1)));
    for (y, (u_row, v_row)) in rows.enumerate() {
        let dst = &mut data[y * stride..y * stride + 2 * row_width];
        let (pairs, _) = dst.as_chunks_mut::<2>();
        for (pair, (&u, &v)) in pairs.iter_mut().zip(u_row.iter().zip(v_row)) {
            *pair = [u, v];
        }
    }
}

/// Writes the packets already ready from `encoder` into the muxer.
pub(crate) fn drain_packets(
    octx: &mut format::context::Output,
    encoder: &mut encoder::Encoder,
    stream_index: usize,
    time_base: ffmpeg::Rational,
    ost_time_base: ffmpeg::Rational,
) -> Result<usize, crate::MediaError> {
    let mut packet = ffmpeg::Packet::empty();
    let mut written = 0;
    while encoder.receive_packet(&mut packet).is_ok() {
        packet.set_stream(stream_index);
        packet.rescale_ts(time_base, ost_time_base);
        packet.write_interleaved(octx)?;
        written += 1;
    }
    Ok(written)
}

/// Copies a dense plane (rows of `row_width` bytes) into a plane of `frame`,
/// which may have a wider stride.
pub(crate) fn fill_plane(
    frame: &mut ffmpeg::frame::Video,
    plane: usize,
    src: &[u8],
    row_width: usize,
) {
    let stride = frame.stride(plane);
    let data = frame.data_mut(plane);
    if stride == row_width {
        data[..src.len()].copy_from_slice(src);
        return;
    }
    for (y, row) in src.chunks_exact(row_width.max(1)).enumerate() {
        data[y * stride..y * stride + row.len()].copy_from_slice(row);
    }
}

#[cfg(test)]
#[path = "tests/encode.rs"]
mod tests;
