//! Top bar (Home, menus, project name, Export) and keyboard shortcuts.

use super::*;

const DISCORD_INVITE: &str = "https://discord.gg/3v2xjXFnZv";
const TOP_BAR_PALETTE_MIN_WIDTH: f32 = 980.0;

impl VenturiApp {
    pub(crate) fn handle_shortcuts(&mut self, ui: &mut egui::Ui) {
        if self.dub.open {
            return;
        }
        // Copy/paste are handled outside `ui.input`: `ctx.copy_text` takes
        // the same lock and would deadlock inside it.
        let mut clipboard_events: Vec<egui::Event> = Vec::new();
        let mut arrow_input = (None, 0.0);
        let mut set_fullscreen = None;
        // Keys typed into a text field (e.g. the title) are not shortcuts:
        // "T" would cut the clips, Backspace would delete them.
        let typing = ui.ctx().egui_wants_keyboard_input();
        if !typing
            && ui.input(|i| {
                i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Text(t) if t == "?"))
            })
        {
            self.shortcuts_overlay.open = !self.shortcuts_overlay.open;
        }
        // An open menu owns the keyboard: its letters jump to items.
        let menu_open = egui::Popup::is_any_open(ui.ctx());
        if let Some(timeline_id) = self.timeline_id {
            self.timeline_state
                .drop_locked(&self.session.project.timelines[timeline_id]);
        }
        let blocks_shortcuts = self
            .settings_dialog
            .as_ref()
            .is_some_and(|d| d.is_capturing())
            || self
                .preset_dialog
                .as_ref()
                .is_some_and(|d| d.is_capturing())
            || self.library_ui.confirm_delete.is_some()
            || self.export_modal.is_some()
            || self.auto_cut.modal.is_some()
            || self.cover_picker.is_some()
            || self.pending_project_switch.is_some();
        let library_tab = self.library_ui.tab == library_ui::PoolTab::Library;
        // The transcript panel owns Del and Ctrl+A after a click in it.
        let transcript_keys = self.media_pool_state.focused
            && self.transcript.focused
            && self.library_ribbon.editor.is_none()
            && self.library_ribbon.tab == library_ribbon::RibbonTab::Transcript
            && self.block_shown(Block::Library);
        let keymap = self.settings.keymap.clone();
        let menu_paste = std::mem::take(&mut self.menu_paste_pending);
        let ctx = ui.ctx().clone();
        let mut open_compound = false;
        let mut make_compound = false;
        let mut ungroup_compound = false;
        let mut exit_compound = false;
        let palette_open = self.palette.open;
        let injected = match self.palette.pending.take() {
            Some(command_palette::Entry::Action(action)) => Some(action),
            Some(other) => {
                self.run_palette_entry(&ctx, other);
                None
            }
            None => None,
        };
        ui.input(|i| {
            arrow_input.1 = i.time;
            // Mouse "back" button, as in a web browser.
            exit_compound = i.pointer.button_pressed(egui::PointerButton::Extra1);
            let blocked = typing || blocks_shortcuts || menu_open || palette_open;
            if (blocks_shortcuts || menu_open || palette_open) && injected.is_none() {
                return;
            }
            // Keep plain keys available for typing, including remapped save shortcuts.
            if !typing || i.modifiers.command {
                if injected == Some(Action::SaveProject) || keymap.pressed(Action::SaveProject, i) {
                    self.save_requested = true;
                }
                if injected == Some(Action::SaveProjectAs)
                    || keymap.pressed(Action::SaveProjectAs, i)
                {
                    self.save_project_as();
                }
            }
            if blocked && injected.is_none() {
                return;
            }
            let pressed =
                |action| injected == Some(action) || (!blocked && keymap.pressed(action, i));
            arrow_input.0 = match (
                keymap.down(Action::StepBackward, i),
                keymap.down(Action::StepForward, i),
            ) {
                (true, false) => Some(-1),
                (false, true) => Some(1),
                _ => None,
            };
            if pressed(Action::Delete) {
                // The panel that got the last click decides who deletes:
                // keyframe editor, media pool or timeline.
                if self.keyframe_editor.owns_delete() {
                    self.delete_selected_keyframes();
                } else if transcript_keys {
                    self.transcript.delete_requested = true;
                } else if self.media_pool_state.focused
                    && self.library_ribbon.tab == library_ribbon::RibbonTab::Styles
                    && self.library_ribbon.editor.is_none()
                {
                    // Nothing to delete with a key there: the pool is not shown.
                } else if self.media_pool_state.focused && library_tab {
                    self.delete_selected_library_assets();
                } else if self.media_pool_state.focused {
                    self.delete_selected_media();
                } else {
                    self.delete_selected();
                }
            }
            if pressed(Action::RippleDelete) {
                self.ripple_delete_selected();
            }
            if pressed(Action::Split) {
                self.split_at_playhead();
            }
            for (action, tool) in [
                (Action::SelectTool, timeline_ui::TimelineTool::Select),
                (Action::BladeTool, timeline_ui::TimelineTool::Blade),
                (
                    Action::SelectLeftTool,
                    timeline_ui::TimelineTool::SelectLeft,
                ),
                (
                    Action::SelectRightTool,
                    timeline_ui::TimelineTool::SelectRight,
                ),
                (Action::SlipTool, timeline_ui::TimelineTool::Slip),
                (Action::RippleTool, timeline_ui::TimelineTool::Ripple),
                (Action::RangeTool, timeline_ui::TimelineTool::Range),
            ] {
                if pressed(action) {
                    self.set_timeline_tool(tool);
                }
            }
            for (action, command) in [
                (Action::DeleteLeft, timeline_ui::TimelineCommand::DeleteLeft),
                (
                    Action::DeleteRight,
                    timeline_ui::TimelineCommand::DeleteRight,
                ),
                (Action::Duplicate, timeline_ui::TimelineCommand::Duplicate),
                (
                    Action::ExtractAudio,
                    timeline_ui::TimelineCommand::ExtractAudio,
                ),
                (Action::GroupClips, timeline_ui::TimelineCommand::Group),
            ] {
                if pressed(action) {
                    self.run_timeline_command(&ctx, command);
                }
            }
            for (action, mode) in [
                (Action::InsertEdit, vv_core::edit::EditMode::Insert),
                (Action::OverwriteEdit, vv_core::edit::EditMode::Overwrite),
                (Action::AppendEdit, vv_core::edit::EditMode::Append),
            ] {
                if pressed(action) {
                    self.three_point_edit(mode);
                }
            }
            for (action, delta) in [
                (Action::NudgeLeft, -1),
                (Action::NudgeRight, 1),
                (Action::NudgeLeft10, -10),
                (Action::NudgeRight10, 10),
            ] {
                if pressed(action) {
                    self.nudge_selected(delta);
                }
            }
            if pressed(Action::MatchFrame) {
                self.match_frame();
            }
            if let Some(angle) = Action::ALL
                .into_iter()
                .filter_map(|a| a.angle().filter(|_| pressed(a)))
                .next()
            {
                self.switch_angle(angle);
            }
            if pressed(Action::LiftRange) {
                self.delete_marked_range(false);
            }
            if pressed(Action::RippleRange) {
                self.delete_marked_range(true);
            }
            if pressed(Action::ReplaceEdit) {
                self.replace_selected_clips();
            }
            if pressed(Action::CloseGaps) {
                self.close_all_gaps();
            }
            if pressed(Action::CommandPalette) {
                self.palette.open = true;
            }
            if pressed(Action::ToggleLoop) {
                self.timeline_state.loop_playback = !self.timeline_state.loop_playback;
            }
            if pressed(Action::ToggleMagnet) {
                self.timeline_state.magnet = !self.timeline_state.magnet;
            }
            if pressed(Action::ToggleSnapping) {
                self.snapping_enabled = !self.snapping_enabled;
            }
            if pressed(Action::TogglePreviewAxis) {
                self.timeline_state.preview_axis = !self.timeline_state.preview_axis;
            }
            if pressed(Action::ToggleLinkage) {
                self.timeline_state.linkage = !self.timeline_state.linkage;
            }
            if pressed(Action::FitTimeline) {
                self.timeline_state.fit_requested = true;
            }
            if pressed(Action::GoToStart) {
                self.go_to_start();
            }
            if pressed(Action::GoToEnd) {
                self.go_to_end();
            }
            if pressed(Action::PreviousEditPoint) {
                self.jump_to_edit_point(false);
            }
            if pressed(Action::NextEditPoint) {
                self.jump_to_edit_point(true);
            }
            if pressed(Action::StepBackward10) {
                self.step_playhead_by_ten(false);
            }
            if pressed(Action::StepForward10) {
                self.step_playhead_by_ten(true);
            }
            if pressed(Action::ShuttleBack) {
                self.shuttle_back();
            }
            if pressed(Action::ShuttlePause) {
                self.shuttle_pause();
            }
            if pressed(Action::ShuttleForward) {
                self.shuttle_forward();
            }
            // Enter also ends the mask being drawn in the viewer.
            open_compound = pressed(Action::OpenCompound) && !self.mask_overlay.drawing;
            exit_compound |= pressed(Action::ExitCompound);
            if pressed(Action::MakeCompound) {
                make_compound = true;
            }
            if pressed(Action::UngroupCompound) {
                ungroup_compound = true;
            }
            if pressed(Action::ToggleDisabled) {
                self.toggle_disabled_selected();
            }
            if pressed(Action::RetimeControls) {
                self.toggle_retime_controls();
            }
            if pressed(Action::Undo) {
                self.undo();
            }
            if pressed(Action::Redo) {
                self.redo();
            }
            if pressed(Action::TogglePlayback) {
                self.toggle_playback();
            }
            if pressed(Action::MarkIn) {
                self.mark_at_playhead(true);
            }
            if pressed(Action::MarkOut) {
                self.mark_at_playhead(false);
            }
            if pressed(Action::ClearIn) {
                self.clear_in_point();
            }
            if pressed(Action::ClearOut) {
                self.clear_out_point();
            }
            if pressed(Action::ClearInOut) {
                self.clear_in_and_out();
            }
            if pressed(Action::FastPlayback) {
                self.handle_fast_playback_key();
            }
            if pressed(Action::SelectAll) {
                // Same rule as Del: the panel with the last click
                // decides what Ctrl+A selects.
                if transcript_keys {
                    self.transcript.select_all_requested = true;
                } else if self.media_pool_state.focused && library_tab {
                    self.select_all_library_assets();
                } else if self.media_pool_state.focused {
                    self.select_all_media();
                } else {
                    self.select_all_clips();
                }
            }
            if pressed(Action::Rename) && self.media_pool_state.focused {
                if library_tab {
                    self.rename_selected_library_item();
                } else {
                    self.rename_selected_pool_item();
                }
            }
            if pressed(Action::SelectFromPlayhead) {
                self.select_clips_from_playhead();
            }
            if pressed(Action::ImportMedia) {
                self.import_media_dialog();
            }
            if pressed(Action::NewProject) {
                self.request_project_switch(ProjectSwitch::New);
            }
            if pressed(Action::OpenProject) {
                self.request_project_switch(ProjectSwitch::Open);
            }
            if pressed(Action::Export) {
                self.start_export();
            }
            if pressed(Action::OpenSettings) {
                self.open_settings(settings_dialog::Section::General);
            }
            // Only collected: handled outside here, see above.
            let pasted_text = i
                .events
                .iter()
                .find_map(|e| match e {
                    egui::Event::Paste(text) => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            for (action, event) in [
                (Action::Copy, egui::Event::Copy),
                (Action::Cut, egui::Event::Cut),
                (Action::Paste, egui::Event::Paste(pasted_text)),
            ] {
                let from_menu = menu_paste && matches!(event, egui::Event::Paste(_));
                if pressed(action) || from_menu {
                    clipboard_events.push(event);
                }
            }
            if pressed(Action::PasteAttributes) {
                self.open_paste_attributes_dialog();
            }
            // An action bound later to the same keys wins over the preset.
            if !Action::ALL.into_iter().any(pressed)
                && let Some(id) = self.library.preset_pressed(i)
            {
                self.apply_preset_to_selection(&id);
            }
            if pressed(Action::ZoomIn) {
                self.timeline_state.zoom_in();
            }
            if pressed(Action::ZoomOut) {
                self.timeline_state.zoom_out();
            }
            if pressed(Action::AddMarker) {
                self.add_marker_at_playhead();
            }
            if pressed(Action::ViewerZoomFit) {
                self.viewer_zoom.fit();
            }
            if pressed(Action::ViewerZoomActual)
                && let Some((area, frame_px)) = self.viewer_geometry
            {
                self.viewer_zoom
                    .set_scale(1.0, area, frame_px, i.pixels_per_point);
            }
            if pressed(Action::FullscreenViewer) {
                set_fullscreen = Some(!self.viewer_fullscreen);
            }
            if self.viewer_fullscreen && i.key_pressed(egui::Key::Escape) {
                set_fullscreen = Some(false);
            }
        });
        // Outside `ui.input`: `send_viewport_cmd` takes the same lock again.
        if let Some(on) = set_fullscreen.take() {
            self.viewer_fullscreen = on;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
        }
        // Served by the timeline panel, where the double click and the
        // breadcrumb are: there playback follows the jumping playhead. Plain
        // assignments, so a request not served this frame does not fire later.
        let pool_focused = self.media_pool_state.focused;
        if open_compound && pool_focused {
            if library_tab {
                self.add_selected_library_assets_to_project();
            } else {
                self.open_selected_pool_compound();
            }
        }
        self.timeline_state.open_selected_compound = open_compound && !pool_focused;
        if make_compound && !pool_focused {
            self.make_compound_from_selection();
        }
        if ungroup_compound && !pool_focused {
            self.ungroup_selected_compound();
        }
        self.exit_compound_requested = exit_compound;
        self.handle_clipboard_events(ui, &clipboard_events);
        if self.step_playhead_with_arrows(arrow_input.0, arrow_input.1) {
            ui.ctx().request_repaint();
        }
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        if self.drive_reverse_shuttle(dt) {
            ui.ctx().request_repaint();
        }
    }

    /// Requests a normal close of the application's root viewport via `ctx`.
    ///
    /// The window close lifecycle remains responsible for saving session state
    /// and handling any unsaved changes.
    fn request_exit(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Draws the File menu's Exit item and requests a normal viewport close.
    fn show_exit_menu_item(&self, ui: &mut egui::Ui) -> egui::Response {
        let response = ui.button(t!("menu.exit"));
        if response.clicked() {
            self.request_exit(ui.ctx());
            ui.close();
        }
        response
    }

    /// Displays the Creator Flow 48px top bar and dispatches the chosen actions.
    pub(crate) fn show_top_bar(&mut self, ui: &mut egui::Ui) {
        let keymap = self.settings.keymap.clone();
        let mut set_fullscreen = None;
        let mut go_home = false;
        let mut open_settings = false;
        let mut open_palette = false;
        let mut open_export = false;

        let panel_resp = egui::Panel::top("menu_bar")
            .exact_size(theme::TOP_BAR_HEIGHT)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_WINDOW)
                    .inner_margin(egui::Margin::symmetric(theme::SPACE_3 as i8, 0)),
            )
            .show(ui, |ui| {
                let row = ui.max_rect();
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::SPACE_2;
                    go_home = ui_kit::icon_button(
                        ui,
                        32.0,
                        false,
                        ui_kit::icons::home,
                        &t!("top_bar.home"),
                    )
                    .clicked();
                    top_bar_divider(ui);
                    self.show_menus(ui, &keymap, &mut set_fullscreen);
                });

                if row.width() >= TOP_BAR_PALETTE_MIN_WIDTH {
                    open_palette = self.show_command_palette_trigger(ui, row);
                }

                let mut right = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                right.spacing_mut().item_spacing.x = theme::SPACE_2;
                if ui_kit::primary_icon_button(
                    &mut right,
                    ui_kit::icons::upload,
                    t!("top_bar.export"),
                    true,
                    32.0,
                )
                .clicked()
                {
                    open_export = true;
                }
                let settings_hint = keymap.menu_label(&t!("menu.settings"), Action::OpenSettings);
                if ui_kit::icon_button(&mut right, 32.0, false, ui_kit::icons::gear, &settings_hint)
                    .clicked()
                {
                    open_settings = true;
                }
            })
            .response;

        ui.painter().hline(
            panel_resp.rect.x_range(),
            panel_resp.rect.bottom(),
            egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
        );

        if go_home {
            self.request_project_switch(ProjectSwitch::Home);
        }
        if open_settings {
            self.open_settings(settings_dialog::Section::General);
        }
        if open_palette {
            self.palette.open = true;
        }
        if open_export {
            self.open_export_modal();
        }
        if let Some(true) = set_fullscreen.take() {
            self.viewer_fullscreen = true;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
    }

    fn show_command_palette_trigger(&mut self, ui: &mut egui::Ui, row: egui::Rect) -> bool {
        let width = (row.width() * 0.24).clamp(220.0, 340.0);
        let height = 30.0;
        let rect = egui::Rect::from_center_size(row.center(), egui::vec2(width, height));
        let response = ui
            .interact(rect, ui.id().with("cmd_palette_pill"), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let fill = if response.hovered() {
            theme::BG_RAISED_HOVER
        } else {
            theme::BG_RAISED
        };
        let stroke = if response.hovered() {
            theme::BORDER_STRONG
        } else {
            theme::BORDER_SUBTLE
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            theme::RADIUS_CONTROL,
            fill,
            egui::Stroke::new(1.0, stroke),
            egui::StrokeKind::Inside,
        );
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 14.0, rect.center().y),
            egui::Vec2::splat(13.0),
        );
        ui_kit::icons::search(
            painter,
            icon_rect,
            if response.hovered() {
                theme::TEXT_SECONDARY
            } else {
                theme::TEXT_DISABLED
            },
        );
        let hint = t!("top_bar.search_placeholder");
        painter.text(
            egui::pos2(rect.left() + 28.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            hint,
            egui::FontId::proportional(theme::FONT_BODY),
            if response.hovered() {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
        );
        let keycap_galley = painter.layout_no_wrap(
            "Ctrl K".to_owned(),
            egui::FontId::proportional(theme::FONT_SMALL),
            theme::TEXT_DISABLED,
        );
        let keycap_size = keycap_galley.size() + egui::vec2(10.0, 4.0);
        let keycap_rect = egui::Rect::from_min_size(
            egui::pos2(
                rect.right() - keycap_size.x - 6.0,
                rect.center().y - keycap_size.y * 0.5,
            ),
            keycap_size,
        );
        painter.rect_filled(keycap_rect, theme::RADIUS_TAG, theme::BG_INSET);
        painter.galley(
            keycap_rect.center() - keycap_galley.size() * 0.5,
            keycap_galley,
            theme::TEXT_DISABLED,
        );
        response.clicked()
    }

    pub(crate) fn panel_menu_button(&mut self, ui: &mut egui::Ui, block: Block) {
        if self.workspace.is_tabbed(block) || self.managed_layout() {
            return;
        }
        let (rect, response) =
            ui.allocate_exact_size(egui::Vec2::splat(24.0), egui::Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.hovered() {
            ui.painter().rect_filled(rect, 6.0, theme::BG_RAISED_HOVER);
        }
        ui_kit::icons::more(
            ui.painter(),
            egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(14.0)),
            if response.hovered() {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
        );
        egui::Popup::menu(&response)
            .align(egui::RectAlign::BOTTOM_END)
            .show(|ui| {
                ui.set_min_width(180.0);
                if ui.button(t!("workspace.detach")).clicked() {
                    let size = egui::vec2(800.0, 500.0);
                    self.workspace.detach(block, size);
                    ui.close();
                }
                if ui.button(t!("workspace.close_panel")).clicked() {
                    self.workspace.close(block);
                    ui.close();
                }
                ui.separator();
                if ui.button(t!("workspace.reset")).clicked() {
                    self.workspace.reset();
                    ui.close();
                }
            });
    }

    fn show_project_title(&mut self, ui: &mut egui::Ui) {
        let Some(path) = self.session.path().map(Path::to_path_buf) else {
            ui.label(
                egui::RichText::new(self.project_label())
                    .size(theme::FONT_BODY)
                    .strong()
                    .color(theme::TEXT_PRIMARY),
            );
            return;
        };
        if let Some(name) = self.project_name_edit.as_mut() {
            let edit = ui.add(egui::TextEdit::singleline(name).desired_width(180.0));
            if !edit.has_focus() && !edit.lost_focus() {
                edit.request_focus();
            }
            if edit.lost_focus() {
                let cancelled = ui.input(|i| i.key_pressed(egui::Key::Escape));
                let name = self.project_name_edit.take().unwrap_or_default();
                if !cancelled {
                    self.rename_open_project(&name);
                }
            }
        } else {
            let name = projects::project_name(&path);
            let title = ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(&name)
                            .size(theme::FONT_BODY)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    )
                    .frame(false),
                )
                .on_hover_text(t!("top_bar.rename_hint"));
            if title.clicked() {
                self.project_name_edit = Some(name);
            }
        }
        let (tooltip, dot_color) = match self.save_status() {
            autosave::SaveStatus::Saved => (t!("top_bar.saved").into_owned(), theme::SUCCESS),
            autosave::SaveStatus::Saving => (t!("top_bar.saving").into_owned(), theme::WARNING),
            autosave::SaveStatus::Failed(error) => (
                format!("{}: {error}", t!("top_bar.save_failed")),
                theme::ERROR,
            ),
        };
        let (dot_rect, dot_resp) =
            ui.allocate_exact_size(egui::Vec2::splat(10.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(dot_rect.center(), 3.0, dot_color);
        dot_resp.on_hover_text(tooltip);
    }

    fn show_menus(
        &mut self,
        ui: &mut egui::Ui,
        keymap: &settings::Keymap,
        set_fullscreen: &mut Option<bool>,
    ) {
        egui::MenuBar::new().ui(ui, |ui| {
            // Flat ghost menu buttons matching Creator Flow top bar chrome.
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.bg_fill = egui::Color32::TRANSPARENT;
            w.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
            w.inactive.bg_stroke = egui::Stroke::NONE;
            w.inactive.fg_stroke = egui::Stroke::new(1.0, theme::TEXT_SECONDARY);
            w.hovered.bg_stroke = egui::Stroke::NONE;
            w.open.bg_stroke = egui::Stroke::NONE;
            ui.spacing_mut().button_padding = egui::vec2(theme::SPACE_2, theme::SPACE_1);

            let mut bar_menus = Vec::new();
            let export_disabled =
                self.timeline_id.is_none() || self.export.is_some() || self.export_modal.is_some();

            bar_menus.push(
                ui.menu_button(t!("menu.file"), |ui| {
                    if ui
                        .button(keymap.menu_label(&t!("menu.new_project"), Action::NewProject))
                        .clicked()
                    {
                        self.request_project_switch(ProjectSwitch::New);
                        ui.close();
                    }
                    if ui
                        .button(keymap.menu_label(&t!("menu.open_project"), Action::OpenProject))
                        .clicked()
                    {
                        self.request_project_switch(ProjectSwitch::Open);
                        ui.close();
                    }
                    self.recent_projects_menu(ui);
                    if ui
                        .button(keymap.menu_label(&t!("menu.save"), Action::SaveProject))
                        .clicked()
                    {
                        self.save_project();
                        ui.close();
                    }
                    if ui
                        .button(keymap.menu_label(&t!("menu.save_as"), Action::SaveProjectAs))
                        .clicked()
                    {
                        self.save_project_as();
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            self.session.path().is_some(),
                            egui::Button::new(t!("snapshot.save_now")),
                        )
                        .clicked()
                    {
                        self.create_project_snapshot("manual");
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            self.session.path().is_some(),
                            egui::Button::new(t!("snapshot.menu")),
                        )
                        .clicked()
                    {
                        self.open_snapshots_modal();
                        ui.close();
                    }
                    if ui.button(t!("bundle.menu")).clicked() {
                        self.bundle_project_dialog();
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button(keymap.menu_label(&t!("menu.import_media"), Action::ImportMedia))
                        .clicked()
                    {
                        self.import_media_dialog();
                        ui.close();
                    }
                    if ui
                        .button(t!("menu.import_otio"))
                        .on_hover_text(t!("menu.import_otio_hint"))
                        .clicked()
                    {
                        self.import_otio_dialog();
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(
                            !export_disabled,
                            egui::Button::new(
                                keymap.menu_label(&t!("menu.export"), Action::Export),
                            ),
                        )
                        .on_hover_text(t!("menu.export_hint"))
                        .clicked()
                    {
                        self.start_export();
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            self.timeline_id.is_some(),
                            egui::Button::new(t!("menu.export_otio")),
                        )
                        .on_hover_text(t!("menu.export_otio_hint"))
                        .clicked()
                    {
                        self.export_otio_dialog();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(t!("menu.project_settings")).clicked() {
                        self.project_settings_open = true;
                        ui.close();
                    }
                    if ui
                        .button(keymap.menu_label(&t!("menu.settings"), Action::OpenSettings))
                        .clicked()
                    {
                        self.open_settings(settings_dialog::Section::General);
                        ui.close();
                    }
                    ui.separator();
                    self.show_exit_menu_item(ui);
                })
                .response,
            );

            bar_menus.push(
                ui.menu_button(t!("menu.edit"), |ui| {
                    if ui
                        .button(keymap.menu_label(&t!("menu.undo"), Action::Undo))
                        .clicked()
                    {
                        self.undo();
                        ui.close();
                    }
                    if ui
                        .button(keymap.menu_label(&t!("menu.redo"), Action::Redo))
                        .clicked()
                    {
                        self.redo();
                        ui.close();
                    }
                    self.undo_history_menu(ui);
                    ui.separator();
                    if ui
                        .add_enabled(
                            !self.timeline_state.selected.is_empty(),
                            egui::Button::new(keymap.menu_label(&t!("menu.copy"), Action::Copy)),
                        )
                        .clicked()
                    {
                        self.handle_clipboard_events(ui, &[egui::Event::Copy]);
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            !self.timeline_state.selected.is_empty(),
                            egui::Button::new(keymap.menu_label(&t!("menu.cut"), Action::Cut)),
                        )
                        .clicked()
                    {
                        self.handle_clipboard_events(ui, &[egui::Event::Cut]);
                        ui.close();
                    }
                    if ui
                        .button(keymap.menu_label(&t!("menu.paste"), Action::Paste))
                        .on_hover_text(t!("menu.paste_hint"))
                        .clicked()
                    {
                        self.menu_paste_pending = true;
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                        ui.ctx().request_repaint();
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            !self.timeline_state.clipboard.is_empty()
                                && !self.timeline_state.selected.is_empty(),
                            egui::Button::new(
                                keymap.menu_label(
                                    &t!("menu.paste_attributes"),
                                    Action::PasteAttributes,
                                ),
                            ),
                        )
                        .on_hover_text(t!("menu.paste_attributes_hint"))
                        .clicked()
                    {
                        self.open_paste_attributes_dialog();
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            !self.timeline_state.selected.is_empty(),
                            egui::Button::new(t!("timeline.save_preset")),
                        )
                        .clicked()
                    {
                        let clips: Vec<_> = self.timeline_state.selected.iter().copied().collect();
                        self.open_save_preset_dialog(&clips);
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button(keymap.menu_label(&t!("menu.delete"), Action::Delete))
                        .clicked()
                    {
                        self.delete_selected();
                        ui.close();
                    }
                    if ui
                        .button(keymap.menu_label(&t!("menu.ripple_delete"), Action::RippleDelete))
                        .on_hover_text(t!("menu.ripple_delete_hint"))
                        .clicked()
                    {
                        self.ripple_delete_selected();
                        ui.close();
                    }
                    if ui
                        .button(keymap.menu_label(&t!("menu.split"), Action::Split))
                        .on_hover_text(t!("menu.split_hint"))
                        .clicked()
                    {
                        self.split_at_playhead();
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button(
                            keymap
                                .menu_label(&t!("top_bar.command_palette"), Action::CommandPalette),
                        )
                        .clicked()
                    {
                        self.palette.open = true;
                        ui.close();
                    }
                })
                .response,
            );

            bar_menus.push(
                ui.menu_button(t!("menu.timeline"), |ui| {
                    ui.checkbox(
                        &mut self.selection_follows_playhead,
                        t!("menu.selection_follows_playhead"),
                    )
                    .on_hover_text(t!("menu.selection_follows_playhead_hint"));
                    ui.checkbox(&mut self.scrub_audio, t!("menu.scrub_audio"))
                        .on_hover_text(t!("menu.scrub_audio_hint"));
                    ui.separator();
                    if ui
                        .button(keymap.menu_label(&t!("menu.zoom_in"), Action::ZoomIn))
                        .clicked()
                    {
                        self.timeline_state.zoom_in();
                        ui.close();
                    }
                    if ui
                        .button(keymap.menu_label(&t!("menu.zoom_out"), Action::ZoomOut))
                        .clicked()
                    {
                        self.timeline_state.zoom_out();
                        ui.close();
                    }
                    ui.label(t!("menu.zoom_hint"));
                    ui.separator();
                    if ui
                        .button(
                            keymap.menu_label(
                                &t!("timeline.retime_controls"),
                                Action::RetimeControls,
                            ),
                        )
                        .clicked()
                    {
                        self.toggle_retime_controls();
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            !self.timeline_state.selected.is_empty(),
                            egui::Button::new(t!("timeline.remove_silences")),
                        )
                        .clicked()
                    {
                        self.timeline_state.silence_dialog_requested =
                            Some(self.timeline_state.selected.iter().copied().collect());
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            self.timeline_id.is_some(),
                            egui::Button::new(
                                keymap.menu_label(&t!("timeline.add_marker"), Action::AddMarker),
                            ),
                        )
                        .clicked()
                    {
                        self.add_marker_at_playhead();
                        ui.close();
                    }
                    let (can_mark, marks) = self
                        .mark_target()
                        .map(|target| (target.total > 0, Some(*target.marks)))
                        .unwrap_or((false, None));
                    for (action, is_in) in [(Action::MarkIn, true), (Action::MarkOut, false)] {
                        if ui
                            .add_enabled(
                                can_mark,
                                egui::Button::new(keymap.menu_label(&action.label(), action)),
                            )
                            .clicked()
                        {
                            self.mark_at_playhead(is_in);
                            ui.close();
                        }
                    }
                    let has_in = marks.is_some_and(|m| m.mark_in.is_some());
                    let has_out = marks.is_some_and(|m| m.mark_out.is_some());
                    for (action, enabled, clear) in [
                        (
                            Action::ClearIn,
                            has_in,
                            Self::clear_in_point as fn(&mut Self),
                        ),
                        (Action::ClearOut, has_out, Self::clear_out_point),
                        (
                            Action::ClearInOut,
                            has_in || has_out,
                            Self::clear_in_and_out,
                        ),
                    ] {
                        if ui
                            .add_enabled(
                                enabled,
                                egui::Button::new(keymap.menu_label(&action.label(), action)),
                            )
                            .clicked()
                        {
                            clear(self);
                            ui.close();
                        }
                    }
                })
                .response,
            );

            bar_menus.push(
                ui.menu_button(t!("menu.view"), |ui| {
                    if ui
                        .checkbox(&mut self.settings.proxy_enabled, t!("menu.use_proxy"))
                        .on_hover_text(t!("menu.use_proxy_hint"))
                        .changed()
                    {
                        self.apply_proxy_settings();
                        self.persist_settings();
                    }
                    ui.menu_button(t!("menu.preview_resolution"), |ui| {
                        for resolution in crate::settings::PreviewResolution::ALL {
                            let label = t!(format!("menu.preview_resolution_{}", resolution.id()));
                            if ui
                                .radio(self.settings.preview_resolution == resolution, label)
                                .clicked()
                            {
                                self.settings.preview_resolution = resolution;
                                self.apply_preview_resolution();
                                self.persist_settings();
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text(t!("menu.preview_resolution_hint"));
                    if ui.button(t!("menu.playback_settings")).clicked() {
                        self.open_settings(settings_dialog::Section::Playback);
                        ui.close();
                    }
                    ui.separator();
                    ui.checkbox(&mut self.audiometer_enabled, t!("menu.audiometer"))
                        .on_hover_text(t!("menu.audiometer_hint"));
                    if ui
                        .button(
                            keymap.menu_label(
                                &t!("menu.fullscreen_player"),
                                Action::FullscreenViewer,
                            ),
                        )
                        .clicked()
                    {
                        *set_fullscreen = Some(true);
                        ui.close();
                    }
                    ui.separator();
                    ui.menu_button(t!("menu.layout"), |ui| self.layout_menu(ui));
                    ui.separator();
                    ui.menu_button(t!("menu.help"), |ui| {
                        if ui.button(t!("shortcuts_overlay.menu")).clicked() {
                            self.shortcuts_overlay.open = true;
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                self.timeline_id.is_some_and(|id| {
                                    !self.session.project.timelines[id].markers.is_empty()
                                }),
                                egui::Button::new(t!("export.copy_chapters")),
                            )
                            .clicked()
                        {
                            if let Some(id) = self.timeline_id {
                                let tl = &self.session.project.timelines[id];
                                let text =
                                    crate::timeline_ui::youtube_chapters(&tl.markers, tl.fps);
                                ui.ctx().copy_text(text);
                                self.toast = Some((
                                    t!("export.chapters_copied").into_owned(),
                                    std::time::Instant::now(),
                                ));
                            }
                            ui.close();
                        }
                        if ui.button(t!("diagnostics.copy")).clicked() {
                            let text = crate::diagnostics::report(&self.settings);
                            ui.ctx().copy_text(text);
                            self.toast = Some((
                                t!("diagnostics.copied").into_owned(),
                                std::time::Instant::now(),
                            ));
                            ui.close();
                        }
                        if let Some(log) = crate::diagnostics::crash_log_path()
                            && log.is_file()
                            && ui.button(t!("diagnostics.open_crash_log")).clicked()
                        {
                            let target = log.parent().unwrap_or(&log);
                            let cmd = if cfg!(target_os = "macos") {
                                "open"
                            } else if cfg!(target_os = "windows") {
                                "explorer"
                            } else {
                                "xdg-open"
                            };
                            let _ = std::process::Command::new(cmd).arg(target).spawn();
                            ui.close();
                        }
                        ui.separator();
                        if ui.button(t!("menu.discord")).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(DISCORD_INVITE));
                            ui.close();
                        }
                        if ui.button(t!("update.check_menu")).clicked() {
                            self.start_update_check(ui.ctx(), true);
                            ui.close();
                        }
                        ui.separator();
                        if ui.button(t!("menu.about")).clicked() {
                            self.about_open = true;
                            ui.close();
                        }
                    });
                })
                .response,
            );
            switch_bar_menu_on_hover(ui.ctx(), &bar_menus);
            ui.add_space(theme::SPACE_1);
            top_bar_divider(ui);
            ui.add_space(theme::SPACE_1);
            self.show_project_title(ui);
        });
    }

    fn layout_menu(&mut self, ui: &mut egui::Ui) {
        use crate::vertical_layout::LayoutMode;
        let current = self.settings.shorts.layout;
        for (mode, label) in [
            (LayoutMode::Desktop, t!("layout.mode_desktop")),
            (LayoutMode::Vertical, t!("layout.mode_vertical")),
            (LayoutMode::Tablet, t!("layout.mode_tablet")),
        ] {
            if ui.radio(current == mode, label).clicked() {
                self.set_layout(mode);
                ui.close();
            }
        }
        if ui
            .checkbox(
                &mut self.settings.shorts.propose_layout,
                t!("layout.propose_setting"),
            )
            .changed()
        {
            self.persist_settings();
        }
        ui.separator();
        if ui.button(t!("workspace.reset")).clicked() {
            self.workspace.reset();
            ui.close();
        }
        ui.separator();
        ui.label(egui::RichText::new(t!("workspace.closed_blocks")).weak());
        let closed = self.workspace.closed_blocks();
        if closed.is_empty() {
            ui.add_enabled(false, egui::Button::new(t!("workspace.none_closed")));
        }
        for block in closed {
            if ui
                .button(t!("workspace.reopen", block = block.title()))
                .clicked()
            {
                self.workspace.reopen(block);
                ui.close();
            }
        }
        let detached = self.workspace.detached_blocks();
        if !detached.is_empty() {
            ui.separator();
            for block in detached {
                if ui
                    .button(t!("workspace.redock_block", block = block.title()))
                    .clicked()
                {
                    self.workspace.redock(block);
                    ui.close();
                }
            }
        }
    }

    pub(crate) fn show_about_dialog(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        let icon = self.about_icon(ctx);
        let title = t!("about.title").into_owned();
        let mut open = self.about_open;
        ui_kit::modal_shell(
            ctx,
            "about_dialog",
            &title,
            egui::vec2(380.0, 270.0),
            &mut open,
            None,
            |ui| {
                ui.vertical_centered(|ui| {
                    if let Some(texture) = &icon {
                        ui.add(egui::Image::new(texture).fit_to_exact_size(egui::vec2(88.0, 88.0)));
                    }
                    ui.add_space(theme::SPACE_2);
                    ui.label(
                        egui::RichText::new("Tandem video editor")
                            .size(theme::FONT_MODAL_TITLE)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(theme::SPACE_1);
                    ui.label(
                        egui::RichText::new(t!("about.version", version = env!("VV_VERSION")))
                            .size(theme::FONT_BODY)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.add_space(theme::SPACE_2);
                    ui.label(
                        egui::RichText::new(t!(
                            "about.author",
                            author = "Moreno Razzoli a.k.a. Morrolinux"
                        ))
                        .size(theme::FONT_SMALL)
                        .color(theme::TEXT_DISABLED),
                    );
                });
            },
        );
        self.about_open = open;
    }

    /// App icon texture, loaded the first time the Home bar or about box asks for it.
    pub(crate) fn about_icon(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        if self.about_icon.is_none() {
            let icon = app_icon()?;
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            self.about_icon =
                Some(ctx.load_texture("app_icon", image, egui::TextureOptions::LINEAR));
        }
        self.about_icon.clone()
    }

    fn recent_projects_menu(&mut self, ui: &mut egui::Ui) {
        let recent = self.settings.recent_projects.clone();
        let mut chosen = None;
        ui.add_enabled_ui(!recent.is_empty(), |ui| {
            ui.menu_button(t!("menu.recent_projects"), |ui| {
                menu_list::menu_list(ui, |ui, type_ahead| {
                    for path in &recent {
                        let label = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.display().to_string());
                        let response = ui.button(&label).on_hover_text(path.display().to_string());
                        type_ahead.item(&response, &label);
                        if response.clicked() {
                            chosen = Some(path.clone());
                        }
                    }
                });
            });
        });
        if let Some(path) = chosen {
            self.request_project_switch(ProjectSwitch::OpenPath(path));
            ui.close();
        }
    }

    pub(crate) fn show_project_settings(&mut self, ctx: &egui::Context) {
        if !self.project_settings_open {
            return;
        }
        use vv_core::ProcessingPrecision::{High, Standard};
        let current = self.session.project.precision;
        let float_work = self.compositor.float_work_supported();
        let mut chosen = None;
        let title = t!("project.settings_title").into_owned();
        let mut open = self.project_settings_open;
        ui_kit::modal_shell(
            ctx,
            "project_settings_dialog",
            &title,
            egui::vec2(480.0, 260.0),
            &mut open,
            None,
            |ui| {
                ui_kit::inset_card(ui, theme::SPACE_4, |ui| {
                    ui.label(
                        egui::RichText::new(t!("project.precision"))
                            .size(theme::FONT_SECTION)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(theme::SPACE_1);
                    ui.label(
                        egui::RichText::new(t!("project.precision_hint"))
                            .size(theme::FONT_SMALL)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.add_space(theme::SPACE_2);
                    for (precision, label, hint) in [
                        (
                            High,
                            t!("project.precision_high"),
                            t!("project.precision_high_hint"),
                        ),
                        (
                            Standard,
                            t!("project.precision_standard"),
                            t!("project.precision_standard_hint"),
                        ),
                    ] {
                        if ui
                            .radio(precision == current, label)
                            .on_hover_text(hint)
                            .clicked()
                            && precision != current
                        {
                            chosen = Some(precision);
                        }
                    }
                    if !float_work {
                        ui.add_space(theme::SPACE_2);
                        ui.label(
                            egui::RichText::new(t!("project.precision_unsupported"))
                                .size(theme::FONT_SMALL)
                                .color(theme::WARNING),
                        );
                    }
                });
            },
        );
        self.project_settings_open = open;
        if let Some(precision) = chosen {
            self.session
                .apply(Box::new(vv_core::SetProcessingPrecision::new(precision)));
        }
    }

    /// As in Blender: newest first, the dot on the current state and one
    /// click to jump to any point, forwards or backwards.
    fn undo_history_menu(&mut self, ui: &mut egui::Ui) {
        let labels: Vec<vv_core::CommandLabel> = self.session.history.labels().collect();
        let current = self.session.history.position();
        let mut jump = None;
        ui.add_enabled_ui(!labels.is_empty(), |ui| {
            ui.menu_button(t!("menu.undo_history"), |ui| {
                menu_list::menu_list(ui, |ui, type_ahead| {
                    for position in (0..=labels.len()).rev() {
                        let text = match position {
                            0 => t!("history.original"),
                            _ => command_label(labels[position - 1]),
                        };
                        let response = ui.radio(position == current, text.as_ref());
                        type_ahead.item(&response, &text);
                        if response.clicked() {
                            jump = Some(position);
                        }
                    }
                });
            });
        });
        if let Some(position) = jump {
            self.go_to_history(position);
            ui.close();
        }
    }
}

fn command_label(label: vv_core::CommandLabel) -> std::borrow::Cow<'static, str> {
    use vv_core::CommandLabel as L;
    match label {
        L::AddTrack => t!("history.add_track"),
        L::RemoveTrack => t!("history.remove_track"),
        L::MuteTrack => t!("history.mute_track"),
        L::SoloTrack => t!("history.solo_track"),
        L::LockTrack => t!("history.lock_track"),
        L::ToggleClipsDisabled => t!("history.toggle_clips_disabled"),
        L::InsertClips => t!("history.insert_clips"),
        L::PasteClips => t!("history.paste_clips"),
        L::PasteMedia => t!("history.paste_media"),
        L::DuplicateClips => t!("history.duplicate_clips"),
        L::DeleteClips => t!("history.delete_clips"),
        L::RippleDelete => t!("history.ripple_delete"),
        L::MoveClips => t!("history.move_clips"),
        L::TrimClips => t!("history.trim_clips"),
        L::SlipClips => t!("history.slip_clips"),
        L::UnlinkClips => t!("history.unlink_clips"),
        L::LinkClips => t!("history.link_clips"),
        L::SplitClips => t!("history.split_clips"),
        L::Fade => t!("history.fade"),
        L::Transform => t!("history.transform"),
        L::Flip => t!("history.flip"),
        L::Gain => t!("history.gain"),
        L::ResetGain => t!("history.reset_gain"),
        L::ArmTrack => t!("history.arm_track"),
        L::RecordVoiceover => t!("history.record_voiceover"),
        L::MixerGain => t!("history.mixer_gain"),
        L::MixerPan => t!("history.mixer_pan"),
        L::AddAudioEffect => t!("history.add_audio_effect"),
        L::RemoveAudioEffect => t!("history.remove_audio_effect"),
        L::MoveAudioEffect => t!("history.move_audio_effect"),
        L::EditAudioEffect => t!("history.edit_audio_effect"),
        L::ToggleAudioEffect => t!("history.toggle_audio_effect"),
        L::Title => t!("history.title"),
        L::ResetTransform => t!("history.reset_transform"),
        L::TimelineResolution => t!("history.timeline_resolution"),
        L::TimelineFps => t!("history.timeline_fps"),
        L::SetCaptions => t!("history.set_captions"),
        L::LinkSubtitles => t!("history.link_subtitles"),
        L::SetCover => t!("history.set_cover"),
        L::ClipColor => t!("history.clip_color"),
        L::ClipDisplayColor => t!("history.clip_display_color"),
        L::SetKeyframe => t!("history.set_keyframe"),
        L::RemoveKeyframe => t!("history.remove_keyframe"),
        L::RemoveMedia => t!("history.remove_media"),
        L::RelinkMedia => t!("history.relink_media"),
        L::Filters => t!("history.filters"),
        L::Masks => t!("history.masks"),
        L::BlendMode => t!("history.blend_mode"),
        L::RemoveBackground => t!("history.remove_background"),
        L::Canvas => t!("history.canvas"),
        L::Matte => t!("history.matte"),
        L::Transition => t!("history.transition"),
        L::MakeCompoundClip => t!("history.make_compound_clip"),
        L::UngroupCompoundClip => t!("history.ungroup_compound_clip"),
        L::MoveKeyframes => t!("history.move_keyframes"),
        L::SetInterpolation => t!("history.set_interpolation"),
        L::PasteAttributes => t!("history.paste_attributes"),
        L::ApplyPreset => t!("history.apply_preset"),
        L::ClipSpeed => t!("history.clip_speed"),
        L::SpeedCurve => t!("history.speed_curve"),
        L::Stabilize => t!("history.stabilize"),
        L::FreezeFrame => t!("history.freeze_frame"),
        L::ReverseClips => t!("history.reverse_clips"),
        L::VoiceEffect => t!("props.voice_changer"),
        L::ReplaceClip => t!("action.replace_edit"),
        L::SwitchAngle => t!("history.switch_angle"),
        L::TrackMotion => t!("tracking.title"),
        L::MediaTags => t!("pool.tags"),
        L::RemoveSilences => t!("history.remove_silences"),
        L::AutoCut => t!("auto_cut.title"),
        L::TextCut => t!("transcript.history_cut"),
        L::CorrectWord => t!("transcript.history_correct"),
        L::ApplyStylePack => t!("style_pack.history_apply"),
        L::AutoZoom => t!("auto_zoom.title"),
        L::RemoveAutoZoom => t!("auto_zoom.remove"),
        L::Reframe => t!("reframe.title"),
        L::RemoveReframe => t!("reframe.remove"),
        L::Dub => t!("dub.history"),
        L::DubLanguage => t!("dub.history_language"),
        L::BeatMarkers => t!("beat.markers_step"),
        L::BeatCuts => t!("beat.cuts_title"),
        L::AddMarker => t!("history.add_marker"),
        L::EditMarker => t!("history.edit_marker"),
        L::MoveMarker => t!("history.move_marker"),
        L::DeleteMarker => t!("history.delete_marker"),
        L::ImportMedia => t!("history.import_media"),
        L::ImportOtio => t!("history.import_otio"),
        L::NewTimeline => t!("history.new_timeline"),
        L::DuplicateTimeline => t!("history.duplicate_timeline"),
        L::RenameTimeline => t!("history.rename_timeline"),
        L::NewFolder => t!("history.new_folder"),
        L::RenameFolder => t!("history.rename_folder"),
        L::MoveToFolder => t!("history.move_to_folder"),
        L::DeleteFolder => t!("history.delete_folder"),
        L::ProcessingPrecision => t!("history.processing_precision"),
        L::ClipMotion => t!("motion.history"),
        L::MusicKeyframes => t!("music_fx.history"),
    }
}

/// egui's `MenuBar` only opens menus on click; once one is open, hovering
/// another bar entry should switch to it like in native menu bars.
fn switch_bar_menu_on_hover(ctx: &egui::Context, bar_menus: &[egui::Response]) {
    let popup_id = egui::Popup::default_response_id;
    if !bar_menus
        .iter()
        .any(|r| egui::Popup::is_id_open(ctx, popup_id(r)))
    {
        return;
    }
    if let Some(hovered) = bar_menus
        .iter()
        .find(|r| r.hovered() && !egui::Popup::is_id_open(ctx, popup_id(r)))
    {
        egui::Popup::open_id(ctx, popup_id(hovered));
        ctx.request_repaint();
    }
}

fn top_bar_divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(1.0, 16.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme::BORDER_SUBTLE);
}

#[cfg(test)]
#[path = "tests/app_menu.rs"]
mod tests;
