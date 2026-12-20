use super::*;

fn run_frame(ctx: &egui::Context, size: Vec2, mut add: impl FnMut(&mut Ui)) {
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| add(ui));
    out.textures_delta.clear();
}

#[test]
fn all_vector_icons_paint_without_panicking() {
    let ctx = egui::Context::default();
    let list: &[IconFn] = &[
        icons::home,
        icons::search,
        icons::plus,
        icons::upload,
        icons::download,
        icons::play,
        icons::pause,
        icons::film,
        icons::spark,
        icons::lightbulb,
        icons::layers,
        icons::wand,
        icons::sliders,
        icons::wave,
        icons::subtitles,
        icons::palette,
        icons::gear,
        icons::check,
        icons::x,
        icons::chevron_down,
        icons::chevron_right,
        icons::scissors,
        icons::trash,
        icons::undo,
        icons::redo,
        icons::mic,
        icons::magnet,
        icons::link,
        icons::maximize,
        icons::fit,
        icons::guides,
        icons::safe_zone,
        icons::detach,
        icons::monitor,
        icons::more,
        icons::filter,
        icons::star,
        icons::folder,
        icons::library,
        icons::transition,
        icons::smile,
        icons::zoom,
        icons::reset,
        icons::quality,
        icons::ratio,
    ];
    run_frame(&ctx, vec2(400.0, 200.0), |ui| {
        for (i, icon) in list.iter().enumerate() {
            let rect = Rect::from_min_size(
                Pos2::new((i % 8) as f32 * 24.0, (i / 8) as f32 * 24.0),
                Vec2::splat(16.0),
            );
            icon(ui.painter(), rect, theme::TEXT_PRIMARY);
        }
    });
}

#[test]
fn modal_shell_clamps_to_small_viewport() {
    let ctx = egui::Context::default();
    let mut open = true;
    run_frame(&ctx, vec2(600.0, 400.0), |ui| {
        modal_shell(
            ui.ctx(),
            "test_modal",
            "Title",
            vec2(1200.0, 900.0),
            &mut open,
            None,
            |ui| {
                ui.label("Body");
            },
        );
    });
    assert!(open);
}

#[test]
fn segmented_control_renders_inside_narrow_width() {
    let ctx = egui::Context::default();
    let mut value = 0;
    run_frame(&ctx, vec2(120.0, 100.0), |ui| {
        ui.set_max_width(120.0);
        segmented_control(
            ui,
            "narrow_seg",
            &[(0, "Alpha"), (1, "Beta"), (2, "Gamma")],
            &mut value,
        );
    });
    assert_eq!(value, 0);
}
