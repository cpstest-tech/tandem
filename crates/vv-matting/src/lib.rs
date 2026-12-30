//! Automatic background removal through ONNX Runtime (`ort`), preferring a
//! GPU execution provider (WebGPU/Vulkan, CoreML on Apple Silicon) and falling
//! back to CPU. Videos go through Robust Video Matting (MobileNetV3), which
//! keeps a recurrent state from frame to frame: GPU runs sequentially to keep
//! that state warm without competing contexts, while CPU splits the clip into
//! parallel stretches. Still images go through IS-Net (`image`).

use std::borrow::Cow;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use ort::environment::Environment;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::TensorRef;
use vv_core::FrameIdx;
use vv_media::{Decoder, FrameYuv420, RgbReader, matte};

mod image;

pub use image::matte_image;

pub struct ModelFile {
    name: Cow<'static, str>,
    url: Cow<'static, str>,
    bytes: u64,
}

impl ModelFile {
    pub fn new(
        name: impl Into<Cow<'static, str>>,
        url: impl Into<Cow<'static, str>>,
        bytes: u64,
    ) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
            bytes,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn size_mb(&self) -> u32 {
        self.bytes.div_ceil(1_000_000) as u32
    }
}

pub const VIDEO_MODEL: ModelFile = ModelFile {
    name: Cow::Borrowed("rvm_mobilenetv3_fp32.onnx"),
    url: Cow::Borrowed(
        "https://github.com/PeterL1n/RobustVideoMatting/releases/download/v1.0.0/rvm_mobilenetv3_fp32.onnx",
    ),
    bytes: 14_975_696,
};

/// RVM only knows people: objects, logos and icons need a salient-object model.
pub const IMAGE_MODEL: ModelFile = ModelFile {
    name: Cow::Borrowed("isnet-general-use.onnx"),
    url: Cow::Borrowed(
        "https://github.com/danielgatis/rembg/releases/download/v0.0.0/isnet-general-use.onnx",
    ),
    bytes: 178_648_008,
};
/// Longest side the frames are matted at: the model refines the edges at
/// this size from an encoder pass at half of it.
const MATTE_SIDE: u32 = 960;
const DOWNSAMPLE: f32 = 0.5;
/// Frames run before a stretch starts, so its state has settled.
const WARMUP_FRAMES: FrameIdx = 8;
const STATE_CHANNELS: [usize; 4] = [16, 20, 40, 64];

#[derive(Debug)]
pub enum Error {
    Cancelled,
    Download(String),
    Model(String),
    Media(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => f.write_str("cancelled"),
            Self::Download(e) | Self::Model(e) | Self::Media(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Stage {
    Waiting = 0,
    Download = 1,
    Matting = 2,
}

/// Shared with the UI thread, which polls it.
#[derive(Default)]
pub struct Progress {
    stage: AtomicU8,
    done: AtomicU64,
    total: AtomicU64,
}

impl Progress {
    pub fn stage(&self) -> Stage {
        match self.stage.load(Ordering::Relaxed) {
            1 => Stage::Download,
            2 => Stage::Matting,
            _ => Stage::Waiting,
        }
    }

    pub fn fraction(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return 0.0;
        }
        (self.done.load(Ordering::Relaxed) as f64 / total as f64).min(1.0) as f32
    }

    fn enter(&self, stage: Stage, total: u64) {
        self.stage.store(stage as u8, Ordering::Relaxed);
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
    }

    fn advance(&self, by: u64) {
        self.done.fetch_add(by, Ordering::Relaxed);
    }
}

pub fn model_present(dir: &Path, model: &ModelFile) -> bool {
    std::fs::metadata(dir.join(&*model.name)).is_ok_and(|m| m.len() == model.bytes)
}

/// Downloads the model into `dir` unless it is already there, under a
/// temporary name until complete.
pub fn ensure_model(
    dir: &Path,
    model: &ModelFile,
    progress: &Progress,
    cancel: &AtomicBool,
) -> Result<PathBuf, Error> {
    let path = dir.join(&*model.name);
    if model_present(dir, model) {
        return Ok(path);
    }
    progress.enter(Stage::Download, model.bytes);
    let fail = |e: &dyn std::fmt::Display| Error::Download(e.to_string());
    std::fs::create_dir_all(dir).map_err(|e| fail(&e))?;
    let part = path.with_extension("part");
    let result = (|| {
        let mut response = ureq::get(&*model.url).call().map_err(|e| fail(&e))?;
        let mut reader = response.body_mut().as_reader();
        let mut file = std::fs::File::create(&part).map_err(|e| fail(&e))?;
        let mut buffer = vec![0u8; 64 * 1024];
        let mut done = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            let read = reader.read(&mut buffer).map_err(|e| fail(&e))?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read]).map_err(|e| fail(&e))?;
            done += read as u64;
            progress.advance(read as u64);
        }
        file.sync_all().map_err(|e| fail(&e))?;
        if done != model.bytes {
            return Err(Error::Download(format!(
                "incomplete download ({done} of {} bytes)",
                model.bytes
            )));
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result?;
    std::fs::rename(&part, &path).map_err(|e| fail(&e))?;
    Ok(path)
}

/// Size the frames are decoded at: the media's within `MATTE_SIDE`, aspect kept.
pub fn matte_size(width: u32, height: u32) -> (u32, u32) {
    let scale = (MATTE_SIDE as f64 / width.max(height).max(1) as f64).min(1.0);
    (
        ((width as f64 * scale).round() as u32).max(2),
        ((height as f64 * scale).round() as u32).max(2),
    )
}

/// The model's input: `size` padded to a multiple of 32 (16 at the
/// downsampled encoder, the depth of its strides).
fn padded(size: (u32, u32)) -> (usize, usize) {
    let up = |v: u32| (v as usize).div_ceil(32) * 32;
    (up(size.0), up(size.1))
}

fn ort_env() -> Result<&'static Environment, Error> {
    static ENV: OnceLock<Result<Environment, String>> = OnceLock::new();
    ENV.get_or_init(|| {
        ort::init()
            .with_name("vv-matting")
            .build()
            .map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| Error::Model(e.clone()))
}

/// CPU session with full graph optimization.
pub(crate) fn create_cpu_session(model_path: &Path) -> Result<Session, Error> {
    let env = ort_env()?;
    let fail = |e: ort::Error| Error::Model(e.to_string());
    Session::builder(env)
        .map_err(|e| Error::Model(e.to_string()))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| Error::Model(e.to_string()))?
        .commit_from_file(model_path)
        .map_err(fail)
}

/// Returns the session and whether a GPU execution provider was enabled.
pub(crate) fn create_session(model_path: &Path) -> Result<(Session, bool), Error> {
    let env = ort_env()?;

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        if let Ok(session) = Session::builder(env)
            .and_then(|b| {
                b.with_optimization_level(GraphOptimizationLevel::Level3)
                    .map_err(|e| ort::Error::new(e.to_string()))
            })
            .and_then(|b| {
                b.with_execution_providers([ort::ep::CoreML::default().build().error_on_failure()])
                    .map_err(|e| ort::Error::new(e.to_string()))
            })
            .and_then(|mut b| b.commit_from_file(model_path))
        {
            return Ok((session, true));
        }
    }

    #[cfg(any(
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64"),
    ))]
    {
        let mut ep = ort::ep::WebGPU::default();
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            ep = ep.with_dawn_backend_type(ort::ep::webgpu::DawnBackendType::Vulkan);
        }
        match Session::builder(env)
            .and_then(|b| {
                b.with_optimization_level(GraphOptimizationLevel::Level3)
                    .map_err(|e| ort::Error::new(e.to_string()))
            })
            .and_then(|b| {
                b.with_execution_providers([ep.build().error_on_failure()])
                    .map_err(|e| ort::Error::new(e.to_string()))
            })
            .and_then(|mut b| b.commit_from_file(model_path))
        {
            Ok(session) => return Ok((session, true)),
            Err(e) => {
                eprintln!("vv-matting: WebGPU unavailable ({e}), falling back to CPU");
            }
        }
    }

    let session = Session::builder(env)
        .map_err(|e| Error::Model(e.to_string()))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| Error::Model(e.to_string()))?
        .commit_from_file(model_path)
        .map_err(|e| Error::Model(e.to_string()))?;
    Ok((session, false))
}

fn state_shapes(input: (usize, usize)) -> Vec<[usize; 4]> {
    let (w, h) = (
        (input.0 as f32 * DOWNSAMPLE) as usize,
        (input.1 as f32 * DOWNSAMPLE) as usize,
    );
    STATE_CHANNELS
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            let stride = 2usize << i;
            [1, c, h.div_ceil(stride), w.div_ceil(stride)]
        })
        .collect()
}

/// RGB in 0..1, planar, `frame` copied into the top-left of `input` and its
/// last row and column repeated over the padding.
fn fill_frame_tensor(frame: &FrameYuv420, input: (usize, usize), data: &mut Vec<f32>) {
    let (pw, ph) = input;
    let (w, h) = (frame.width as usize, frame.height as usize);
    let plane = pw * ph;
    data.resize(3 * plane, 0.0);
    let rgb = RgbReader::new(frame);
    for py in 0..ph {
        let y = py.min(h - 1);
        for px in 0..pw {
            let [r, g, b] = rgb.at(px.min(w - 1), y);
            let i = py * pw + px;
            data[i] = r;
            data[plane + i] = g;
            data[2 * plane + i] = b;
        }
    }
}

struct Matter {
    session: Session,
    input: (usize, usize),
    frame_buf: Vec<f32>,
    states: Vec<([usize; 4], Vec<f32>)>,
}

impl Matter {
    fn new(session: Session, input: (usize, usize)) -> Self {
        let mut matter = Self {
            session,
            input,
            frame_buf: vec![0.0; 3 * input.0 * input.1],
            states: Vec::new(),
        };
        matter.reset();
        matter
    }

    fn reset(&mut self) {
        self.states = state_shapes(self.input)
            .into_iter()
            .map(|s| {
                let len = s.iter().product();
                (s, vec![0.0; len])
            })
            .collect();
    }

    /// The coverage of `frame`, at its own size.
    fn matte(&mut self, frame: &FrameYuv420) -> Result<matte::Matte, Error> {
        let fail = |e: ort::Error| Error::Model(e.to_string());
        let (pw, ph) = self.input;
        fill_frame_tensor(frame, self.input, &mut self.frame_buf);
        let ds = [DOWNSAMPLE];
        let inputs = [
            ort::session::SessionInputValue::from(
                TensorRef::from_array_view(([1, 3, ph, pw], self.frame_buf.as_slice()))
                    .map_err(fail)?,
            ),
            ort::session::SessionInputValue::from(
                TensorRef::from_array_view((self.states[0].0, self.states[0].1.as_slice()))
                    .map_err(fail)?,
            ),
            ort::session::SessionInputValue::from(
                TensorRef::from_array_view((self.states[1].0, self.states[1].1.as_slice()))
                    .map_err(fail)?,
            ),
            ort::session::SessionInputValue::from(
                TensorRef::from_array_view((self.states[2].0, self.states[2].1.as_slice()))
                    .map_err(fail)?,
            ),
            ort::session::SessionInputValue::from(
                TensorRef::from_array_view((self.states[3].0, self.states[3].1.as_slice()))
                    .map_err(fail)?,
            ),
            ort::session::SessionInputValue::from(
                TensorRef::from_array_view(([1usize], ds.as_slice())).map_err(fail)?,
            ),
        ];
        let outputs = self.session.run(inputs).map_err(fail)?;
        for (i, state) in self.states.iter_mut().enumerate() {
            let (_, slice) = outputs[i + 2].try_extract_tensor::<f32>().map_err(fail)?;
            state.1.copy_from_slice(slice);
        }
        let (_, alpha) = outputs[1].try_extract_tensor::<f32>().map_err(fail)?;
        let (w, h) = (frame.width as usize, frame.height as usize);
        let mut data = Vec::with_capacity(w * h);
        for y in 0..h {
            let row = y * pw;
            for x in 0..w {
                data.push((alpha[row + x].clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
        Ok(matte::Matte {
            width: frame.width,
            height: frame.height,
            data,
        })
    }
}

/// Mattes every frame of the video at `path` (`frames` of them at `fps`)
/// into the cache of `content_hash`. Frames already there are kept: an
/// interrupted job resumes.
pub fn matte_media(
    path: &Path,
    content_hash: u64,
    frames: FrameIdx,
    fps: f64,
    models_dir: &Path,
    progress: &Progress,
    cancel: &AtomicBool,
) -> Result<(), Error> {
    matte_media_range(
        path,
        content_hash,
        (0, frames),
        frames,
        fps,
        models_dir,
        progress,
        cancel,
    )
}

/// Mattes only the frames in `range` (`start..end`, clamped to `total_frames`).
/// Marks the media complete only when `range` covers the entire video.
pub fn matte_media_range(
    path: &Path,
    content_hash: u64,
    range: (FrameIdx, FrameIdx),
    total_frames: FrameIdx,
    fps: f64,
    models_dir: &Path,
    progress: &Progress,
    cancel: &AtomicBool,
) -> Result<(), Error> {
    if matte::mattes_complete(content_hash) {
        return Ok(());
    }
    let total_frames = total_frames.max(1);
    let start = range.0.clamp(0, total_frames - 1);
    let end = range.1.clamp(start, total_frames);
    let full_media = start == 0 && end >= total_frames;
    let missing: Vec<FrameIdx> = (start..end)
        .filter(|&f| !matte::matte_frame_exists(content_hash, f))
        .collect();
    if missing.is_empty() {
        if full_media {
            matte::mark_mattes_complete(content_hash).map_err(|e| Error::Media(e.to_string()))?;
        }
        return Ok(());
    }
    let first_missing = missing[0];
    let last_missing = *missing.last().unwrap();
    let span = (first_missing, last_missing + 1);

    let model_path = ensure_model(models_dir, &VIDEO_MODEL, progress, cancel)?;
    let media = |e: vv_media::MediaError| Error::Media(e.to_string());
    let mut probe = Decoder::open(path).map_err(media)?;
    let size = matte_size(probe.width(), probe.height());
    probe.set_max_size(Some(size));
    let first = probe
        .next_frame()
        .map_err(media)?
        .ok_or_else(|| Error::Media("no video frames".into()))?;
    drop(probe);
    let input = padded(first.1.display_size());
    // ORT WebGPU EP 1.31 miscomputes RVM MobileNetV3/ConvGRU outputs (empty alpha),
    // while ORT CPU Level3 is both accurate and faster with parallel stretches.
    let frames = span.1 - span.0;
    let workers = std::thread::available_parallelism()
        .map_or(4, |n| n.get() / 2)
        .clamp(1, 8) as FrameIdx;
    let stretch = (frames + workers - 1) / workers;
    progress.enter(Stage::Matting, missing.len() as u64);
    let failure: std::sync::Mutex<Option<Error>> = std::sync::Mutex::new(None);
    let failed = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for chunk_start in (span.0..span.1).step_by(stretch.max(1) as usize) {
            let chunk_end = (chunk_start + stretch).min(span.1);
            let (model_path, failure, failed) = (&model_path, &failure, &failed);
            scope.spawn(move || {
                let stop = || cancel.load(Ordering::Relaxed) || failed.load(Ordering::Relaxed);
                let result = create_cpu_session(model_path).and_then(|s| {
                    matte_stretch(
                        path,
                        content_hash,
                        (chunk_start, chunk_end),
                        fps,
                        size,
                        Matter::new(s, input),
                        progress,
                        &stop,
                    )
                });
                if let Err(e) = result {
                    failed.store(true, Ordering::Relaxed);
                    failure.lock().unwrap().get_or_insert(e);
                }
            });
        }
    });
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    if let Some(e) = failure.into_inner().unwrap() {
        return Err(e);
    }
    if full_media {
        matte::mark_mattes_complete(content_hash).map_err(|e| Error::Media(e.to_string()))?;
    }
    Ok(())
}

/// Frames to feed through RVM: every missing frame in `start..end` plus up to
/// `WARMUP_FRAMES` immediately before each missing frame.
fn compute_needed_mask(
    content_hash: u64,
    start: FrameIdx,
    end: FrameIdx,
    warm_start: FrameIdx,
) -> Vec<bool> {
    let len = (end - warm_start).max(0) as usize;
    let mut need = vec![false; len];
    for f in start..end {
        if !matte::matte_frame_exists(content_hash, f) {
            let from = (f - WARMUP_FRAMES).max(warm_start);
            for k in from..=f {
                need[(k - warm_start) as usize] = true;
            }
        }
    }
    need
}

fn matte_stretch(
    path: &Path,
    content_hash: u64,
    (start, end): (FrameIdx, FrameIdx),
    fps: f64,
    size: (u32, u32),
    mut matter: Matter,
    progress: &Progress,
    stop: &dyn Fn() -> bool,
) -> Result<(), Error> {
    let warm_start = (start - WARMUP_FRAMES).max(0);
    let need = compute_needed_mask(content_hash, start, end, warm_start);
    if !need.iter().any(|&n| n) {
        return Ok(());
    }
    let media = |e: vv_media::MediaError| Error::Media(e.to_string());
    let mut decoder = Decoder::open(path).map_err(media)?;
    decoder.set_max_size(Some(size));
    if warm_start > 0 {
        decoder
            .seek_to_time(warm_start as f64 / fps.max(1e-9))
            .map_err(media)?;
    }
    matter.reset();
    let mut skipped = false;
    while let Some((idx, frame)) = decoder.next_frame().map_err(media)? {
        if stop() {
            return Err(Error::Cancelled);
        }
        if idx >= end {
            break;
        }
        if idx < warm_start {
            continue;
        }
        if !need[(idx - warm_start) as usize] {
            skipped = true;
            continue;
        }
        if skipped {
            matter.reset();
            skipped = false;
        }
        let oriented = frame.oriented();
        let matte = matter.matte(&oriented)?;
        if idx >= start && !matte::matte_frame_exists(content_hash, idx) {
            matte::write_matte(content_hash, idx, &matte)
                .map_err(|e| Error::Media(e.to_string()))?;
            progress.advance(1);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/lib.rs"]
mod tests;
