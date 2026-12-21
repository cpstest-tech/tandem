//! Bundled Iconify SVGs (`lucide:` and `tabler:` brands/fills) rasterized with `resvg`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use egui::{Color32, ColorImage, Mesh, Painter, Pos2, Rect, TextureHandle, TextureOptions, pos2};
use resvg::{tiny_skia, usvg};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Icon {
    House,
    Search,
    ZoomIn,
    ZoomOut,
    Plus,
    Upload,
    Download,
    Play,
    Pause,
    Film,
    Sparkles,
    Lightbulb,
    Layers,
    WandSparkles,
    Blend,
    Smile,
    SlidersHorizontal,
    SlidersVertical,
    AudioLines,
    Captions,
    Palette,
    Settings,
    Check,
    X,
    ChevronDown,
    ChevronRight,
    ChevronLeft,
    ChevronUp,
    Scissors,
    Trash2,
    Undo2,
    Redo2,
    RotateCcw,
    Mic,
    Magnet,
    Link2,
    Maximize2,
    Scan,
    Frame,
    Smartphone,
    SignalHigh,
    Ratio,
    ExternalLink,
    Monitor,
    EllipsisVertical,
    Funnel,
    Star,
    StarFilled,
    Folder,
    Library,
    SquareSplitHorizontal,
    PanelLeftClose,
    PanelRightClose,
    Snowflake,
    FlipHorizontal2,
    AlignCenterVertical,
    Repeat,
    ScanLine,
    UnfoldHorizontal,
    MousePointer2,
    ArrowLeftToLine,
    ArrowRightToLine,
    ArrowRightFromLine,
    Brackets,
    MoveHorizontal,
    Video,
    Music,
    Type,
    Pencil,
    Eye,
    EyeOff,
    Volume2,
    VolumeX,
    Lock,
    LockOpen,
    Ban,
    TriangleAlert,
    Image,
    Info,
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignJustify,
    LoaderCircle,
    CircleDot,
    Contrast,
    SquareDashedMousePointer,
    BrandTiktok,
    BrandInstagram,
    BrandYoutube,
}

impl Icon {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::House => "lucide:house",
            Self::Search => "lucide:search",
            Self::ZoomIn => "lucide:zoom-in",
            Self::ZoomOut => "lucide:zoom-out",
            Self::Plus => "lucide:plus",
            Self::Upload => "lucide:upload",
            Self::Download => "lucide:download",
            Self::Play => "lucide:play",
            Self::Pause => "lucide:pause",
            Self::Film => "lucide:film",
            Self::Sparkles => "lucide:sparkles",
            Self::Lightbulb => "lucide:lightbulb",
            Self::Layers => "lucide:layers",
            Self::WandSparkles => "lucide:wand-sparkles",
            Self::Blend => "lucide:blend",
            Self::Smile => "lucide:smile",
            Self::SlidersHorizontal => "lucide:sliders-horizontal",
            Self::SlidersVertical => "lucide:sliders-vertical",
            Self::AudioLines => "lucide:audio-lines",
            Self::Captions => "lucide:captions",
            Self::Palette => "lucide:palette",
            Self::Settings => "lucide:settings",
            Self::Check => "lucide:check",
            Self::X => "lucide:x",
            Self::ChevronDown => "lucide:chevron-down",
            Self::ChevronRight => "lucide:chevron-right",
            Self::ChevronLeft => "lucide:chevron-left",
            Self::ChevronUp => "lucide:chevron-up",
            Self::Scissors => "lucide:scissors",
            Self::Trash2 => "lucide:trash-2",
            Self::Undo2 => "lucide:undo-2",
            Self::Redo2 => "lucide:redo-2",
            Self::RotateCcw => "lucide:rotate-ccw",
            Self::Mic => "lucide:mic",
            Self::Magnet => "lucide:magnet",
            Self::Link2 => "lucide:link-2",
            Self::Maximize2 => "lucide:maximize-2",
            Self::Scan => "lucide:scan",
            Self::Frame => "lucide:frame",
            Self::Smartphone => "lucide:smartphone",
            Self::SignalHigh => "lucide:signal-high",
            Self::Ratio => "lucide:ratio",
            Self::ExternalLink => "lucide:external-link",
            Self::Monitor => "lucide:monitor",
            Self::EllipsisVertical => "lucide:ellipsis-vertical",
            Self::Funnel => "lucide:funnel",
            Self::Star => "lucide:star",
            Self::StarFilled => "tabler:star-filled",
            Self::Folder => "lucide:folder",
            Self::Library => "lucide:library",
            Self::SquareSplitHorizontal => "lucide:square-split-horizontal",
            Self::PanelLeftClose => "lucide:panel-left-close",
            Self::PanelRightClose => "lucide:panel-right-close",
            Self::Snowflake => "lucide:snowflake",
            Self::FlipHorizontal2 => "lucide:flip-horizontal-2",
            Self::AlignCenterVertical => "lucide:align-center-vertical",
            Self::Repeat => "lucide:repeat",
            Self::ScanLine => "lucide:scan-line",
            Self::UnfoldHorizontal => "lucide:unfold-horizontal",
            Self::MousePointer2 => "lucide:mouse-pointer-2",
            Self::ArrowLeftToLine => "lucide:arrow-left-to-line",
            Self::ArrowRightToLine => "lucide:arrow-right-to-line",
            Self::ArrowRightFromLine => "lucide:arrow-right-from-line",
            Self::Brackets => "lucide:brackets",
            Self::MoveHorizontal => "lucide:move-horizontal",
            Self::Video => "lucide:video",
            Self::Music => "lucide:music",
            Self::Type => "lucide:type",
            Self::Pencil => "lucide:pencil",
            Self::Eye => "lucide:eye",
            Self::EyeOff => "lucide:eye-off",
            Self::Volume2 => "lucide:volume-2",
            Self::VolumeX => "lucide:volume-x",
            Self::Lock => "lucide:lock",
            Self::LockOpen => "lucide:lock-open",
            Self::Ban => "lucide:ban",
            Self::TriangleAlert => "lucide:triangle-alert",
            Self::Image => "lucide:image",
            Self::Info => "lucide:info",
            Self::AlignLeft => "lucide:align-left",
            Self::AlignCenter => "lucide:align-center",
            Self::AlignRight => "lucide:align-right",
            Self::AlignJustify => "lucide:align-justify",
            Self::LoaderCircle => "lucide:loader-circle",
            Self::CircleDot => "lucide:circle-dot",
            Self::Contrast => "lucide:contrast",
            Self::SquareDashedMousePointer => "lucide:square-dashed-mouse-pointer",
            Self::BrandTiktok => "tabler:brand-tiktok",
            Self::BrandInstagram => "tabler:brand-instagram",
            Self::BrandYoutube => "tabler:brand-youtube",
        }
    }

    pub(crate) fn svg(self) -> &'static str {
        match self {
            Self::House => include_str!("../assets/icons/house.svg"),
            Self::Search => include_str!("../assets/icons/search.svg"),
            Self::ZoomIn => include_str!("../assets/icons/zoom-in.svg"),
            Self::ZoomOut => include_str!("../assets/icons/zoom-out.svg"),
            Self::Plus => include_str!("../assets/icons/plus.svg"),
            Self::Upload => include_str!("../assets/icons/upload.svg"),
            Self::Download => include_str!("../assets/icons/download.svg"),
            Self::Play => include_str!("../assets/icons/play.svg"),
            Self::Pause => include_str!("../assets/icons/pause.svg"),
            Self::Film => include_str!("../assets/icons/film.svg"),
            Self::Sparkles => include_str!("../assets/icons/sparkles.svg"),
            Self::Lightbulb => include_str!("../assets/icons/lightbulb.svg"),
            Self::Layers => include_str!("../assets/icons/layers.svg"),
            Self::WandSparkles => include_str!("../assets/icons/wand-sparkles.svg"),
            Self::Blend => include_str!("../assets/icons/blend.svg"),
            Self::Smile => include_str!("../assets/icons/smile.svg"),
            Self::SlidersHorizontal => include_str!("../assets/icons/sliders-horizontal.svg"),
            Self::SlidersVertical => include_str!("../assets/icons/sliders-vertical.svg"),
            Self::AudioLines => include_str!("../assets/icons/audio-lines.svg"),
            Self::Captions => include_str!("../assets/icons/captions.svg"),
            Self::Palette => include_str!("../assets/icons/palette.svg"),
            Self::Settings => include_str!("../assets/icons/settings.svg"),
            Self::Check => include_str!("../assets/icons/check.svg"),
            Self::X => include_str!("../assets/icons/x.svg"),
            Self::ChevronDown => include_str!("../assets/icons/chevron-down.svg"),
            Self::ChevronRight => include_str!("../assets/icons/chevron-right.svg"),
            Self::ChevronLeft => include_str!("../assets/icons/chevron-left.svg"),
            Self::ChevronUp => include_str!("../assets/icons/chevron-up.svg"),
            Self::Scissors => include_str!("../assets/icons/scissors.svg"),
            Self::Trash2 => include_str!("../assets/icons/trash-2.svg"),
            Self::Undo2 => include_str!("../assets/icons/undo-2.svg"),
            Self::Redo2 => include_str!("../assets/icons/redo-2.svg"),
            Self::RotateCcw => include_str!("../assets/icons/rotate-ccw.svg"),
            Self::Mic => include_str!("../assets/icons/mic.svg"),
            Self::Magnet => include_str!("../assets/icons/magnet.svg"),
            Self::Link2 => include_str!("../assets/icons/link-2.svg"),
            Self::Maximize2 => include_str!("../assets/icons/maximize-2.svg"),
            Self::Scan => include_str!("../assets/icons/scan.svg"),
            Self::Frame => include_str!("../assets/icons/frame.svg"),
            Self::Smartphone => include_str!("../assets/icons/smartphone.svg"),
            Self::SignalHigh => include_str!("../assets/icons/signal-high.svg"),
            Self::Ratio => include_str!("../assets/icons/ratio.svg"),
            Self::ExternalLink => include_str!("../assets/icons/external-link.svg"),
            Self::Monitor => include_str!("../assets/icons/monitor.svg"),
            Self::EllipsisVertical => include_str!("../assets/icons/ellipsis-vertical.svg"),
            Self::Funnel => include_str!("../assets/icons/funnel.svg"),
            Self::Star => include_str!("../assets/icons/star.svg"),
            Self::StarFilled => include_str!("../assets/icons/tabler-star-filled.svg"),
            Self::Folder => include_str!("../assets/icons/folder.svg"),
            Self::Library => include_str!("../assets/icons/library.svg"),
            Self::SquareSplitHorizontal => {
                include_str!("../assets/icons/square-split-horizontal.svg")
            }
            Self::PanelLeftClose => include_str!("../assets/icons/panel-left-close.svg"),
            Self::PanelRightClose => include_str!("../assets/icons/panel-right-close.svg"),
            Self::Snowflake => include_str!("../assets/icons/snowflake.svg"),
            Self::FlipHorizontal2 => include_str!("../assets/icons/flip-horizontal-2.svg"),
            Self::AlignCenterVertical => include_str!("../assets/icons/align-center-vertical.svg"),
            Self::Repeat => include_str!("../assets/icons/repeat.svg"),
            Self::ScanLine => include_str!("../assets/icons/scan-line.svg"),
            Self::UnfoldHorizontal => include_str!("../assets/icons/unfold-horizontal.svg"),
            Self::MousePointer2 => include_str!("../assets/icons/mouse-pointer-2.svg"),
            Self::ArrowLeftToLine => include_str!("../assets/icons/arrow-left-to-line.svg"),
            Self::ArrowRightToLine => include_str!("../assets/icons/arrow-right-to-line.svg"),
            Self::ArrowRightFromLine => include_str!("../assets/icons/arrow-right-from-line.svg"),
            Self::Brackets => include_str!("../assets/icons/brackets.svg"),
            Self::MoveHorizontal => include_str!("../assets/icons/move-horizontal.svg"),
            Self::Video => include_str!("../assets/icons/video.svg"),
            Self::Music => include_str!("../assets/icons/music.svg"),
            Self::Type => include_str!("../assets/icons/type.svg"),
            Self::Pencil => include_str!("../assets/icons/pencil.svg"),
            Self::Eye => include_str!("../assets/icons/eye.svg"),
            Self::EyeOff => include_str!("../assets/icons/eye-off.svg"),
            Self::Volume2 => include_str!("../assets/icons/volume-2.svg"),
            Self::VolumeX => include_str!("../assets/icons/volume-x.svg"),
            Self::Lock => include_str!("../assets/icons/lock.svg"),
            Self::LockOpen => include_str!("../assets/icons/lock-open.svg"),
            Self::Ban => include_str!("../assets/icons/ban.svg"),
            Self::TriangleAlert => include_str!("../assets/icons/triangle-alert.svg"),
            Self::Image => include_str!("../assets/icons/image.svg"),
            Self::Info => include_str!("../assets/icons/info.svg"),
            Self::AlignLeft => include_str!("../assets/icons/align-left.svg"),
            Self::AlignCenter => include_str!("../assets/icons/align-center.svg"),
            Self::AlignRight => include_str!("../assets/icons/align-right.svg"),
            Self::AlignJustify => include_str!("../assets/icons/align-justify.svg"),
            Self::LoaderCircle => include_str!("../assets/icons/loader-circle.svg"),
            Self::CircleDot => include_str!("../assets/icons/circle-dot.svg"),
            Self::Contrast => include_str!("../assets/icons/contrast.svg"),
            Self::SquareDashedMousePointer => {
                include_str!("../assets/icons/square-dashed-mouse-pointer.svg")
            }
            Self::BrandTiktok => include_str!("../assets/icons/tabler-brand-tiktok.svg"),
            Self::BrandInstagram => include_str!("../assets/icons/tabler-brand-instagram.svg"),
            Self::BrandYoutube => include_str!("../assets/icons/tabler-brand-youtube.svg"),
        }
    }
}

#[derive(Clone, Default)]
struct TextureCache(Arc<Mutex<HashMap<(Icon, u32), TextureHandle>>>);

fn texture_for(ctx: &egui::Context, icon: Icon, px: u32) -> TextureHandle {
    let cache = ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<TextureCache>(egui::Id::new("iconify_texture_cache"))
            .clone()
    });
    if let Some(handle) = cache.0.lock().unwrap().get(&(icon, px)).cloned() {
        return handle;
    }
    let image = rasterize_white(icon.svg(), px);
    let handle = ctx.load_texture(
        format!("iconify:{}:{px}", icon.id()),
        image,
        TextureOptions::LINEAR,
    );
    cache.0.lock().unwrap().insert((icon, px), handle.clone());
    handle
}

fn rasterize_white(svg: &str, px: u32) -> ColorImage {
    let white_svg = svg.replace("currentColor", "#ffffff");
    let tree = usvg::Tree::from_str(&white_svg, &usvg::Options::default())
        .expect("bundled Iconify SVG must parse");
    let bounds = tree.size();
    let side = px as f32;
    let scale = side / bounds.width().max(bounds.height());
    let dx = (side - bounds.width() * scale) * 0.5;
    let dy = (side - bounds.height() * scale) * 0.5;
    let mut pixmap = tiny_skia::Pixmap::new(px, px).expect("non-zero icon size");
    resvg::render(
        &tree,
        tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, dx, dy),
        &mut pixmap.as_mut(),
    );
    ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data())
}

pub(crate) fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height());
    if side <= 0.0 {
        return;
    }
    let square = Rect::from_center_size(rect.center(), egui::Vec2::splat(side));
    let ppp = painter.ctx().pixels_per_point().max(1.0);
    let px = ((side * ppp).ceil() as u32)
        .next_multiple_of(4)
        .clamp(16, 128);
    let tex = texture_for(painter.ctx(), icon, px);
    painter.image(
        tex.id(),
        square,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        color,
    );
}

pub(crate) fn paint_rotated(painter: &Painter, rect: Rect, icon: Icon, color: Color32, angle: f32) {
    let side = rect.width().min(rect.height());
    if side <= 0.0 {
        return;
    }
    let ppp = painter.ctx().pixels_per_point().max(1.0);
    let px = ((side * ppp).ceil() as u32)
        .next_multiple_of(4)
        .clamp(16, 128);
    let tex = texture_for(painter.ctx(), icon, px);
    let center = rect.center();
    let half = side * 0.5;
    let (sin, cos) = angle.sin_cos();
    let rot = |dx: f32, dy: f32| {
        Pos2::new(
            center.x + dx * cos - dy * sin,
            center.y + dx * sin + dy * cos,
        )
    };
    let mut mesh = Mesh::with_texture(tex.id());
    let uvs = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let pts = [(-half, -half), (half, -half), (half, half), (-half, half)];
    for ((dx, dy), (u, v)) in pts.into_iter().zip(uvs) {
        mesh.colored_vertex(rot(dx, dy), color);
        mesh.vertices.last_mut().unwrap().uv = pos2(u, v);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
}

#[cfg(test)]
#[path = "tests/iconify.rs"]
mod tests;
