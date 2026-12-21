//! Browser shared by the project's media pool and the user library: a tree of
//! folders and items with selection, rename, search, sort and drag and drop.
//! What renaming, moving or opening does is up to the caller, through the
//! returned [`PoolEvent`]s.

use super::*;
use media_pool::{FolderDrag, PoolId, PoolLayout, PoolRow, PoolState, Rename, RenameTarget};

pub(crate) const DURATION_COL_W: f32 = 64.0;
const MIN_NAME_COL_W: f32 = 80.0;
/// Room kept for the proxy badge at the end of the name column.
const PROXY_BADGE_W: f32 = 24.0;

/// Free background on the sides and below the items: always somewhere to
/// right click, even with the pool full.
const SIDE_PAD: i8 = 6;
const BOTTOM_PAD: f32 = 28.0;

/// Height of the pool header bar.
pub(crate) const HEADER_HEIGHT: f32 = 22.0;

/// Horizontal step per folder level.
const FOLDER_INDENT: f32 = 14.0;

const DETAILS_THUMB: egui::Vec2 = egui::vec2(44.0, 28.0);
/// Grid tiles grow from this width to fill the row.
const MIN_GRID_TILE_W: f32 = 88.0;
/// Margin of a grid tile around its content, where the selection shows.
const GRID_TILE_MARGIN: i8 = 4;

pub(crate) enum Thumb {
    Texture(egui::TextureHandle),
    Offline,
    Timeline,
    /// Not ready yet, or none: audio gets a speaker.
    None,
}

/// Star and "+" shown over an item the pointer is on.
#[derive(Clone, Copy)]
pub(crate) struct HoverActions {
    pub favorite: bool,
}

pub(crate) struct PoolEntry<I, F> {
    pub id: I,
    pub name: String,
    pub folder: Option<F>,
    pub meta: vv_core::MediaMeta,
    pub thumb: Thumb,
    pub proxy: Option<proxy_worker::ProxyState>,
    /// A slow double click on the name starts a rename.
    pub renamable: bool,
    pub hover: Option<HoverActions>,
    /// Already used in the timeline: shows the "Added" tag on grid tiles.
    pub added: bool,
    /// The user's tags, matched by the search.
    pub tags: Vec<String>,
}

pub(crate) struct PoolFolder<F> {
    pub id: F,
    pub name: String,
    pub parent: Option<F>,
}

pub(crate) enum PoolEvent<I, F, A> {
    Rename(I, String),
    RenameFolder(F, String),
    NewFolder(Option<F>),
    DeleteFolder(F),
    MoveItems(Vec<I>, Option<F>),
    MoveFolder(F, Option<F>),
    /// Double click on an item.
    Open(I),
    /// The payload is an [`ItemsDrag`]: for the timeline the caller turns
    /// it into a `timeline_ui::MediaDragSet`.
    DragStarted(Vec<I>),
    Clicked(I),
    ToggleFavorite(I),
    /// The "+" of an item: insert it at the playhead.
    Insert(I),
    /// A URL submitted from the unified search+link field.
    DownloadLink(String),
    Action(A),
}

/// Entries of the context menus that only one pool has.
pub(crate) trait PoolMenus<I, F> {
    type Action;
    /// `selected`: how many items the menu acts on.
    fn item_menu(
        &self,
        ui: &mut egui::Ui,
        entry: &PoolEntry<I, F>,
        selected: usize,
        out: &mut Vec<MenuChoice<I, Self::Action>>,
    );
    /// Between "Rename" and "Delete folder".
    fn folder_menu(&self, _ui: &mut egui::Ui, _folder: &F, _out: &mut Vec<Self::Action>) {}
    /// After "New folder".
    fn background_menu(&self, _ui: &mut egui::Ui, _out: &mut Vec<Self::Action>) {}
}

pub(crate) enum MenuChoice<I, A> {
    Rename(I, String),
    Action(A),
}

/// The "Rename" entry of an item menu.
pub(crate) fn rename_button<I: Clone, F, A>(
    ui: &mut egui::Ui,
    entry: &PoolEntry<I, F>,
    out: &mut Vec<MenuChoice<I, A>>,
) {
    if ui.button(t!("pool.rename")).clicked() {
        out.push(MenuChoice::Rename(entry.id.clone(), entry.name.clone()));
        ui.close();
    }
}

/// Drag payload of items of a pool, in panel order.
pub(crate) struct ItemsDrag<I>(pub Vec<I>);

pub(crate) struct PoolView<'a, I, F, M> {
    pub folders: Vec<PoolFolder<F>>,
    pub entries: Vec<PoolEntry<I, F>>,
    pub menus: &'a M,
    pub kinetic_scroll: bool,
    pub layout: &'a mut PoolLayout,
    pub item_hint: std::borrow::Cow<'a, str>,
    /// Shown instead of the items when there are none.
    pub empty_hint: Option<std::borrow::Cow<'a, str>>,
    /// Enables the trailing URL download button inside the search field.
    pub download_enabled: bool,
}

pub(crate) fn show_pool<I: PoolId, F: PoolId, M: PoolMenus<I, F>>(
    ui: &mut egui::Ui,
    state: &mut PoolState<I, F>,
    view: PoolView<'_, I, F, M>,
) -> Vec<PoolEvent<I, F, M::Action>> {
    let mut events = Vec::new();
    if !egui::DragAndDrop::has_any_payload(ui.ctx()) {
        state.dragging.clear();
    }
    let PoolView {
        folders,
        mut entries,
        menus,
        kinetic_scroll,
        layout,
        item_hint,
        empty_hint,
        download_enabled,
    } = view;
    let is_url = download_enabled && crate::downloader::source::parse(&state.search).is_some();
    let search_hint = if download_enabled {
        t!("pool.search_or_link")
    } else {
        t!("pool.search")
    };
    let trailing = download_enabled.then(|| {
        (
            ui_kit::icons::download as ui_kit::IconFn,
            if is_url {
                theme::ACCENT_TEXT
            } else {
                theme::TEXT_DISABLED
            },
            if is_url {
                t!("downloader.get")
            } else {
                t!("downloader.bar_hint")
            },
        )
    });
    let trailing_borrowed = trailing.as_ref().map(|(f, c, s)| (*f, *c, s.as_ref()));
    let mut search_changed = false;
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(
            theme::SPACE_2 as i8,
            theme::SPACE_1 as i8,
        ))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = theme::SPACE_1;
            let sr = ui_kit::search_field(
                ui,
                &mut state.search,
                ("pool_search", std::any::type_name::<I>()),
                &search_hint,
                trailing_borrowed,
            );
            search_changed = sr.changed;
            if (sr.trailing_clicked || (sr.submitted && is_url)) && !state.search.trim().is_empty()
            {
                let text = state.search.trim().to_owned();
                if crate::downloader::source::parse(&text).is_some() {
                    state.search.clear();
                }
                events.push(PoolEvent::DownloadLink(text));
            }
            smart_bins_and_layout(ui, state, layout);
        });
    let layout = *layout;
    if layout == PoolLayout::List {
        pool_header(ui, state);
    }
    kinetic_pool_scroll(ui.ctx(), state, kinetic_scroll);
    let query = if is_url {
        String::new()
    } else {
        state.search.trim().to_string()
    };
    if !query.is_empty() {
        entries.retain(|e| entry_matches(e, &query));
    }
    // Hidden items must not stay selected: Del would delete them.
    if search_changed {
        state
            .selected
            .retain(|id| entries.iter().any(|e| e.id == *id));
    }
    media_pool::sort_items(
        &mut entries,
        state.sort,
        |e| e.name.as_str(),
        |e| e.meta.duration_frames as f64 / e.meta.fps.as_f64().max(1e-9),
    );
    let folder_list: Vec<(F, &str, Option<F>)> = folders
        .iter()
        .map(|f| (f.id.clone(), f.name.as_str(), f.parent.clone()))
        .collect();
    let grid = layout == PoolLayout::Grid;
    if state
        .grid_folder
        .as_ref()
        .is_some_and(|f| !folders.iter().any(|folder| folder.id == *f))
    {
        state.grid_folder = None;
    }
    if grid
        && let Some(reveal) = &state.reveal
        && let Some(entry) = entries.iter().find(|e| e.id == *reveal)
    {
        state.grid_folder = entry
            .folder
            .clone()
            .filter(|f| folders.iter().any(|folder| folder.id == *f));
    }
    // Where a drop on the background goes, and a new folder from its menu.
    let base = if grid && query.is_empty() {
        state.grid_folder.clone()
    } else {
        None
    };
    let items: Vec<(PoolEntry<I, F>, Option<F>)> = entries
        .into_iter()
        .map(|e| {
            let folder = e.folder.clone();
            (e, folder)
        })
        .collect();
    let empty = items.is_empty() && folders.is_empty();
    let rows = match (grid, query.is_empty()) {
        (true, true) => media_pool::grid_rows(&folder_list, items, base.as_ref()),
        (true, false) => media_pool::search_rows(&folder_list, items)
            .into_iter()
            .filter(|row| matches!(row, PoolRow::Item { .. }))
            .collect(),
        (false, true) => media_pool::tree_rows(&folder_list, items, &state.expanded),
        (false, false) => media_pool::search_rows(&folder_list, items),
    };
    if let Some(current) = &base {
        breadcrumb(ui, state, &folder_list, current, &mut events);
    }
    let order: Vec<I> = rows
        .iter()
        .filter_map(|row| match row {
            PoolRow::Item { item, .. } => Some(item.id.clone()),
            PoolRow::Folder { .. } => None,
        })
        .collect();
    let mut menu_choices: Vec<MenuChoice<I, M::Action>> = Vec::new();
    let mut folder_actions: Vec<M::Action> = Vec::new();
    // `auto_shrink` off: the panel must fill the assigned width,
    // otherwise its resize springs back.
    let output = egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if rows.is_empty() && !query.is_empty() {
                ui.weak(t!("pool.search_no_results"));
            } else if empty && let Some(hint) = &empty_hint {
                ui.weak(hint.as_ref());
            }
            // Interacted with before the items: in egui the last one wins, so a click
            // on an item does not start the selection rectangle. The clip rect
            // is the viewport: `available_rect_before_wrap` is viewport-sized
            // but scrolls away with the content.
            let bg = ui.interact(
                ui.clip_rect(),
                ui.id().with("media_pool_bg"),
                egui::Sense::click_and_drag(),
            );
            bg.context_menu(|ui| {
                if ui.button(t!("pool.new_folder")).clicked() {
                    events.push(PoolEvent::NewFolder(base.clone()));
                    ui.close();
                }
                menus.background_menu(ui, &mut folder_actions);
            });
            let mut item_rects: Vec<(I, egui::Rect)> = Vec::new();
            let mut file_drop_rows: Vec<(egui::Rect, Option<F>)> = Vec::new();
            // The items leave a strip of background on the sides (and
            // `BOTTOM_PAD` below): with a full pool there would be no
            // free spot left to right click on.
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(SIDE_PAD, 0))
                .show(ui, |ui| {
                    if grid {
                        let gap = ui.spacing().item_spacing.x;
                        let width = ui.available_width();
                        let columns = (((width + gap) / (MIN_GRID_TILE_W + gap)) as usize).max(1);
                        let tile_w = (width - gap * (columns - 1) as f32) / columns as f32;
                        let thumb_w = (tile_w - 2.0 * f32::from(GRID_TILE_MARGIN)).max(1.0);
                        state.grid_thumb = egui::vec2(thumb_w, thumb_w * 9.0 / 16.0);
                        for chunk in rows.chunks(columns) {
                            ui.horizontal(|ui| {
                                for row in chunk {
                                    match row {
                                        PoolRow::Folder { id, .. } => {
                                            let Some(folder) = folders.iter().find(|f| f.id == *id)
                                            else {
                                                continue;
                                            };
                                            let rect = folder_tile(
                                                ui,
                                                state,
                                                folder,
                                                &folder_list,
                                                menus,
                                                &mut folder_actions,
                                                &mut events,
                                            );
                                            file_drop_rows.push((rect, Some(id.clone())));
                                        }
                                        PoolRow::Item { item: entry, .. } => {
                                            let rect = item_row(
                                                ui,
                                                state,
                                                entry,
                                                0,
                                                layout,
                                                &order,
                                                &folder_list,
                                                &item_hint,
                                                menus,
                                                &mut menu_choices,
                                                &mut events,
                                            );
                                            file_drop_rows.push((rect, entry.folder.clone()));
                                            item_rects.push((entry.id.clone(), rect));
                                        }
                                    }
                                }
                            });
                        }
                        return;
                    }
                    for row in rows {
                        match row {
                            PoolRow::Folder { id, depth } => {
                                let folder = folders.iter().find(|f| f.id == id);
                                if let Some(folder) = folder {
                                    let rect = indented(ui, depth, |ui| {
                                        folder_row(
                                            ui,
                                            state,
                                            folder,
                                            &folder_list,
                                            menus,
                                            &mut folder_actions,
                                            &mut events,
                                        )
                                    });
                                    file_drop_rows.push((rect, Some(id)));
                                }
                            }
                            PoolRow::Item { item: entry, depth } => {
                                let rect = item_row(
                                    ui,
                                    state,
                                    &entry,
                                    depth,
                                    layout,
                                    &order,
                                    &folder_list,
                                    &item_hint,
                                    menus,
                                    &mut menu_choices,
                                    &mut events,
                                );
                                file_drop_rows.push((rect, entry.folder.clone()));
                                item_rects.push((entry.id, rect));
                            }
                        }
                    }
                });
            ui.add_space(BOTTOM_PAD);
            state.file_drop_folder = file_drop_target(ui, &file_drop_rows, grid, base.clone());
            if let Some(folder) = &state.file_drop_folder
                && let Some((rect, _)) = file_drop_rows
                    .iter()
                    .find(|(_, f)| f.as_ref() == Some(folder))
            {
                ui.painter()
                    .rect_filled(*rect, 3.0, crate::theme::ACCENT_TRANSLUCENT);
            }
            accept_drop(&bg, state, base.as_ref(), &folder_list, &mut events);
            if let Some((id, name, clicked_at)) = state.rename_pending.clone() {
                let wait = ui.ctx().options(|o| o.input_options.max_double_click_delay);
                let elapsed = ui.input(|i| i.time) - clicked_at;
                if elapsed > wait {
                    state.start_rename(RenameTarget::Item(id), name);
                } else {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs_f64(wait - elapsed));
                }
            }
            marquee(ui, &bg, state, &item_rects);
        });
    state.scroll_area = Some(media_pool::PoolScrollArea {
        id: output.id,
        viewport: output.inner_rect,
        max_offset: (output.content_size.y - output.inner_rect.height()).max(0.0),
    });
    for choice in menu_choices {
        match choice {
            MenuChoice::Rename(id, name) => state.start_rename(RenameTarget::Item(id), name),
            MenuChoice::Action(action) => events.push(PoolEvent::Action(action)),
        }
    }
    events.extend(folder_actions.into_iter().map(PoolEvent::Action));
    events
}

fn marquee<I: PoolId, F: PoolId>(
    ui: &egui::Ui,
    bg: &egui::Response,
    state: &mut PoolState<I, F>,
    item_rects: &[(I, egui::Rect)],
) {
    if bg.drag_started() {
        if let Some(pos) = bg.interact_pointer_pos() {
            state.marquee = Some((pos, pos));
        }
    } else if bg.dragged() {
        if let (Some((_, end)), Some(pos)) = (&mut state.marquee, bg.interact_pointer_pos()) {
            *end = pos;
        }
    } else if bg.drag_stopped() {
        if let Some((start, end)) = state.marquee.take() {
            let rect = egui::Rect::from_two_pos(start, end);
            let hits = item_rects
                .iter()
                .filter(|(_, r)| r.intersects(rect))
                .map(|(id, _)| id.clone());
            state.select_only(hits);
        }
    } else if bg.clicked() {
        state.rename_pending = None;
        state.clear();
    }
    if let Some((start, end)) = state.marquee {
        let rect = egui::Rect::from_two_pos(start, end);
        ui.painter()
            .rect_filled(rect, 0.0, crate::theme::ACCENT_TRANSLUCENT);
        ui.painter().rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, crate::theme::ACCENT),
            egui::StrokeKind::Inside,
        );
    }
}

/// Whether the payload being dragged holds items of this pool: as an
/// [`ItemsDrag`], or already turned into a `MediaDragSet`.
fn carries_own_items<I: PoolId, F>(ctx: &egui::Context, state: &PoolState<I, F>) -> bool {
    !state.dragging.is_empty()
        && (egui::DragAndDrop::has_payload_of_type::<ItemsDrag<I>>(ctx)
            || egui::DragAndDrop::has_payload_of_type::<timeline_ui::MediaDragSet>(ctx))
}

/// The folder of the row under the pointer while files are dragged in from
/// the file manager: a folder row, or an item in it. `rows` comes in panel
/// order, the folder's own row first.
fn file_drop_target<F: Clone>(
    ui: &egui::Ui,
    rows: &[(egui::Rect, Option<F>)],
    grid: bool,
    base: Option<F>,
) -> Option<F> {
    let pointer = ui.input(|i| {
        (!i.raw.hovered_files.is_empty())
            .then(|| i.pointer.latest_pos())
            .flatten()
    })?;
    if !ui.clip_rect().contains(pointer) {
        return None;
    }
    // The gaps between rows count as the row above, or the folder would
    // flicker off between its items.
    let gap = ui.spacing().item_spacing.y;
    match rows.iter().find(|(rect, _)| {
        let rect = rect.expand(gap / 2.0);
        if grid {
            rect.contains(pointer)
        } else {
            rect.y_range().contains(pointer.y)
        }
    }) {
        Some((_, folder)) => folder.clone(),
        None => base,
    }
}

/// Drops onto the pool: its own items or a folder dragged into `folder`.
/// The payload type is checked first: `dnd_release_payload` takes the
/// payload even when its type does not match.
fn accept_drop<I: PoolId, F: PoolId, A>(
    resp: &egui::Response,
    state: &mut PoolState<I, F>,
    folder: Option<&F>,
    folders: &[(F, &str, Option<F>)],
    events: &mut Vec<PoolEvent<I, F, A>>,
) {
    if !resp.contains_pointer() || !resp.ctx.input(|i| i.pointer.any_released()) {
        return;
    }
    if carries_own_items(&resp.ctx, state) {
        egui::DragAndDrop::clear_payload(&resp.ctx);
        let moved = std::mem::take(&mut state.dragging);
        // Opened and scrolled to, or the moved items would vanish into it.
        state.expanded.extend(folder.cloned());
        state.reveal = moved.first().cloned();
        events.push(PoolEvent::MoveItems(moved, folder.cloned()));
    } else if egui::DragAndDrop::has_payload_of_type::<FolderDrag<F>>(&resp.ctx)
        && let Some(dragged) = resp.dnd_release_payload::<FolderDrag<F>>()
        && media_pool::can_move_folder(folders, &dragged.0, folder)
        && folders
            .iter()
            .find(|(id, ..)| *id == dragged.0)
            .is_some_and(|(_, _, parent)| parent.as_ref() != folder)
    {
        events.push(PoolEvent::MoveFolder(dragged.0.clone(), folder.cloned()));
        state.expanded.extend(folder.cloned());
    }
}

/// Returns the rect of the row.
fn folder_row<I: PoolId, F: PoolId, M: PoolMenus<I, F>>(
    ui: &mut egui::Ui,
    state: &mut PoolState<I, F>,
    folder: &PoolFolder<F>,
    folders: &[(F, &str, Option<F>)],
    menus: &M,
    actions: &mut Vec<M::Action>,
    events: &mut Vec<PoolEvent<I, F, M::Action>>,
) -> egui::Rect {
    let id = &folder.id;
    let expanded = state.expanded.contains(id);
    let rect = ui
        .allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::hover())
        .0;
    let own_drag = carries_own_items(ui.ctx(), state);
    let target = RenameTarget::Folder(id.clone());
    let renaming = state.renaming.as_mut().filter(|r| r.target == target);
    let sense = if renaming.is_some() {
        egui::Sense::hover()
    } else {
        egui::Sense::click_and_drag()
    };
    let resp = ui.interact(rect, ui.id().with(("media_pool_folder", id)), sense);
    let drop_hover = (own_drag && resp.contains_pointer())
        || resp
            .dnd_hover_payload::<FolderDrag<F>>()
            .is_some_and(|d| d.0 != *id);
    let visuals = ui.visuals();
    if drop_hover {
        ui.painter()
            .rect_filled(rect, 3.0, crate::theme::ACCENT_TRANSLUCENT);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, 3.0, visuals.widgets.hovered.weak_bg_fill);
    }
    let color = visuals.text_color();
    let arrow = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 8.0, rect.center().y),
        egui::vec2(8.0, 8.0),
    );
    let icon = if expanded {
        crate::iconify::Icon::ChevronDown
    } else {
        crate::iconify::Icon::ChevronRight
    };
    crate::iconify::paint(
        ui.painter(),
        egui::Rect::from_center_size(arrow.center(), egui::Vec2::splat(11.0)),
        icon,
        color,
    );
    paint_folder_icon(
        ui.painter(),
        egui::Rect::from_min_size(
            egui::pos2(rect.left() + 18.0, rect.center().y - 5.0),
            egui::vec2(15.0, 11.0),
        ),
        visuals.weak_text_color(),
    );
    let text_rect = rect.with_min_x(rect.left() + 38.0);
    match renaming {
        Some(rename) => {
            let done = ui
                .scope_builder(egui::UiBuilder::new().max_rect(text_rect), |ui| {
                    rename_field(ui, rename)
                })
                .inner;
            if let Some(new_name) = done {
                state.renaming = None;
                if let Some(name) = new_name
                    && name != folder.name
                {
                    events.push(PoolEvent::RenameFolder(id.clone(), name));
                }
            }
        }
        None => {
            ui.painter()
                .with_clip_rect(text_rect.intersect(ui.clip_rect()))
                .text(
                    text_rect.left_center(),
                    egui::Align2::LEFT_CENTER,
                    &folder.name,
                    egui::FontId::proportional(14.0),
                    color,
                );
        }
    }
    if state.selected_folder.as_ref() == Some(id) {
        paint_selected(ui, rect, 3.0);
    }
    if resp.clicked() {
        // The arrow only opens and closes: what is selected stays selected.
        let on_arrow = resp
            .interact_pointer_pos()
            .is_some_and(|pos| pos.x < arrow.right() + 4.0);
        if !on_arrow {
            state.select_folder(id.clone());
        }
        state.rename_pending = None;
        if expanded {
            state.expanded.remove(id);
        } else {
            state.expanded.insert(id.clone());
        }
    }
    folder_drag_and_menu(ui, state, &resp, folder, folders, menus, actions, events);
    rect
}

/// What a folder row and a folder tile share: dragging it, dropping on it,
/// its context menu.
#[allow(clippy::too_many_arguments)]
fn folder_drag_and_menu<I: PoolId, F: PoolId, M: PoolMenus<I, F>>(
    ui: &egui::Ui,
    state: &mut PoolState<I, F>,
    resp: &egui::Response,
    folder: &PoolFolder<F>,
    folders: &[(F, &str, Option<F>)],
    menus: &M,
    actions: &mut Vec<M::Action>,
    events: &mut Vec<PoolEvent<I, F, M::Action>>,
) {
    let id = &folder.id;
    let target = RenameTarget::Folder(id.clone());
    resp.dnd_set_drag_payload(FolderDrag(id.clone()));
    if resp.dragged() {
        media_pool_ui::show_drag_ghost(ui, resp.id, &folder.name);
    }
    accept_drop(resp, state, Some(id), folders, events);
    resp.context_menu(|ui| {
        if ui.button(t!("pool.new_folder")).clicked() {
            events.push(PoolEvent::NewFolder(Some(id.clone())));
            ui.close();
        }
        if ui.button(t!("pool.rename")).clicked() {
            state.start_rename(target.clone(), folder.name.clone());
            ui.close();
        }
        menus.folder_menu(ui, id, actions);
        ui.separator();
        if ui
            .button(t!("pool.delete_folder"))
            .on_hover_text(t!("pool.delete_folder_hint"))
            .clicked()
        {
            events.push(PoolEvent::DeleteFolder(id.clone()));
            ui.close();
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn folder_tile<I: PoolId, F: PoolId, M: PoolMenus<I, F>>(
    ui: &mut egui::Ui,
    state: &mut PoolState<I, F>,
    folder: &PoolFolder<F>,
    folders: &[(F, &str, Option<F>)],
    menus: &M,
    actions: &mut Vec<M::Action>,
    events: &mut Vec<PoolEvent<I, F, M::Action>>,
) -> egui::Rect {
    let id = &folder.id;
    let target = RenameTarget::Folder(id.clone());
    let renaming = state.renaming.as_mut().filter(|r| r.target == target);
    let is_renaming = renaming.is_some();
    let mut rename_done = None;
    let thumb_size = state.grid_thumb;
    let rect = egui::Frame::NONE
        .inner_margin(GRID_TILE_MARGIN)
        .show(ui, |ui| {
            ui.set_width(thumb_size.x);
            ui.vertical(|ui| {
                let (thumb, _) = ui.allocate_exact_size(thumb_size, egui::Sense::hover());
                paint_folder_icon(
                    ui.painter(),
                    egui::Rect::from_center_size(
                        thumb.center() + egui::vec2(0.0, thumb.height() * 0.05),
                        egui::vec2(0.9, 0.64) * thumb.height(),
                    ),
                    ui.visuals().weak_text_color(),
                );
                match renaming {
                    Some(rename) => rename_done = rename_field(ui, rename),
                    None => {
                        ui.add(egui::Label::new(&folder.name).truncate());
                    }
                }
            });
        })
        .response
        .rect;
    if let Some(new_name) = rename_done {
        state.renaming = None;
        if let Some(name) = new_name
            && name != folder.name
        {
            events.push(PoolEvent::RenameFolder(id.clone(), name));
        }
    }
    let sense = if is_renaming {
        egui::Sense::hover()
    } else {
        egui::Sense::click_and_drag()
    };
    let resp = ui
        .interact(rect, ui.id().with(("media_pool_folder", id)), sense)
        .on_hover_text(t!("pool.folder_open_hint"));
    let drop_hover = (carries_own_items(ui.ctx(), state) && resp.contains_pointer())
        || resp
            .dnd_hover_payload::<FolderDrag<F>>()
            .is_some_and(|d| d.0 != *id);
    if drop_hover {
        ui.painter()
            .rect_filled(rect, 4.0, crate::theme::ACCENT_TRANSLUCENT);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, 4.0, egui::Color32::from_white_alpha(8));
    }
    if state.selected_folder.as_ref() == Some(id) {
        paint_selected(ui, rect, 4.0);
    }
    if resp.double_clicked() {
        state.grid_folder = Some(id.clone());
        state.clear();
        state.rename_pending = None;
    } else if resp.clicked() {
        state.select_folder(id.clone());
        state.rename_pending = None;
    }
    folder_drag_and_menu(ui, state, &resp, folder, folders, menus, actions, events);
    rect
}

/// Path from the root to the folder the grid shows: a click goes back to a
/// level, and items or folders dropped on it move there.
fn breadcrumb<I: PoolId, F: PoolId, A>(
    ui: &mut egui::Ui,
    state: &mut PoolState<I, F>,
    folders: &[(F, &str, Option<F>)],
    current: &F,
    events: &mut Vec<PoolEvent<I, F, A>>,
) {
    let path = media_pool::folder_path(folders, current);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let levels = std::iter::once((None, t!("pool.grid_root").into_owned())).chain(
            path.iter().map(|f| {
                let name = folders
                    .iter()
                    .find(|(id, ..)| id == f)
                    .map_or_else(String::new, |(_, name, _)| name.to_string());
                (Some(f.clone()), name)
            }),
        );
        for (i, (folder, name)) in levels.enumerate() {
            if i > 0 {
                ui.weak("›");
            }
            let last = folder.as_ref() == Some(current);
            let text = if last {
                egui::RichText::new(name).strong()
            } else {
                egui::RichText::new(name)
            };
            let resp = ui.add(egui::Button::new(text).frame(false));
            if !last && resp.clicked() {
                state.grid_folder = folder.clone();
            }
            if !last
                && (carries_own_items(ui.ctx(), state)
                    || egui::DragAndDrop::has_payload_of_type::<FolderDrag<F>>(ui.ctx()))
                && resp.contains_pointer()
            {
                ui.painter()
                    .rect_filled(resp.rect, 3.0, crate::theme::ACCENT_TRANSLUCENT);
            }
            accept_drop(&resp, state, folder.as_ref(), folders, events);
        }
    });
}

fn paint_folder_icon(painter: &egui::Painter, body: egui::Rect, color: egui::Color32) {
    crate::iconify::paint(
        painter,
        egui::Rect::from_center_size(
            body.center(),
            egui::Vec2::splat(body.width().min(body.height() * 1.4)),
        ),
        crate::iconify::Icon::Folder,
        color,
    );
}

/// Small glyph of what an item is, for the list that has no thumbnails.
fn paint_kind_icon<I, F>(ui: &mut egui::Ui, entry: &PoolEntry<I, F>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 12.0), egui::Sense::hover());
    let visuals = ui.visuals();
    let color = visuals.weak_text_color();
    let painter = ui.painter();
    let meta = &entry.meta;
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(13.0));
    match entry.thumb {
        Thumb::Offline => paint_offline_thumbnail(painter, rect),
        Thumb::Timeline => paint_film_icon(painter, rect, color, visuals.panel_fill),
        _ if !meta.has_video => {
            crate::iconify::paint(painter, icon_rect, crate::iconify::Icon::AudioLines, color);
        }
        _ if meta.is_image() => {
            crate::iconify::paint(painter, icon_rect, crate::iconify::Icon::Image, color);
        }
        _ => {
            crate::iconify::paint(painter, icon_rect, crate::iconify::Icon::Video, color);
        }
    }
}

/// Returns the rect of the row.
#[allow(clippy::too_many_arguments)]
fn item_row<I: PoolId, F: PoolId, M: PoolMenus<I, F>>(
    ui: &mut egui::Ui,
    state: &mut PoolState<I, F>,
    entry: &PoolEntry<I, F>,
    depth: usize,
    layout: PoolLayout,
    order: &[I],
    folders: &[(F, &str, Option<F>)],
    hint: &str,
    menus: &M,
    menu_choices: &mut Vec<MenuChoice<I, M::Action>>,
    events: &mut Vec<PoolEvent<I, F, M::Action>>,
) -> egui::Rect {
    let id = &entry.id;
    let meta = &entry.meta;
    let name_col_right = state.name_col_right;
    let grid_thumb = state.grid_thumb;
    let target = RenameTarget::Item(id.clone());
    let mut renaming = state.renaming.as_mut().filter(|r| r.target == target);
    let is_renaming = renaming.is_some();
    let mut rename_done = None;
    let mut label_rect = egui::Rect::NOTHING;
    let mut name =
        |ui: &mut egui::Ui, renaming: &mut Option<&mut Rename<I, F>>| match renaming.as_mut() {
            Some(rename) => rename_done = rename_field(ui, rename),
            None => label_rect = ui.add(egui::Label::new(&entry.name).truncate()).rect,
        };
    let rect = match layout {
        PoolLayout::Details => indented(ui, depth, |ui| {
            let selected = state.selected.contains(id);
            let frame_resp = egui::Frame::new()
                .fill(if selected {
                    theme::ACCENT_SOFT
                } else {
                    egui::Color32::TRANSPARENT
                })
                .stroke(if selected {
                    egui::Stroke::new(1.0, theme::ACCENT_BORDER)
                } else {
                    egui::Stroke::NONE
                })
                .corner_radius(theme::control_radius())
                .inner_margin(egui::Margin::symmetric(theme::SPACE_2 as i8, 6))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_height(36.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::SPACE_2;
                        let _ = paint_thumb(ui, &entry.thumb, meta, DETAILS_THUMB);
                        let dur_w = 42.0;
                        let text_w = (ui.available_width() - dur_w - theme::SPACE_2).max(24.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.set_width(text_w);
                            match renaming {
                                Some(rename) => rename_done = rename_field(ui, rename),
                                None => {
                                    label_rect = ui
                                        .add(
                                            egui::Label::new(
                                                egui::RichText::new(&entry.name)
                                                    .size(theme::FONT_BODY)
                                                    .color(theme::TEXT_PRIMARY),
                                            )
                                            .truncate(),
                                        )
                                        .rect;
                                }
                            }
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(compact_meta_line(entry))
                                        .size(theme::FONT_SMALL)
                                        .color(theme::TEXT_DISABLED),
                                )
                                .truncate(),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.set_min_width(dur_w);
                            ui.label(
                                egui::RichText::new(duration_text(meta))
                                    .size(theme::FONT_SMALL)
                                    .color(theme::TEXT_SECONDARY),
                            );
                            proxy_badge(ui, entry.proxy);
                        });
                    });
                });
            frame_resp.response.rect
        }),
        PoolLayout::List => indented(ui, depth, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(4, 1))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        paint_kind_icon(ui, entry);
                        let name_right = name_col_right.min(ui.max_rect().right() - DURATION_COL_W);
                        let name_w = name_width(ui, entry, name_right);
                        ui.allocate_ui_with_layout(
                            egui::vec2(name_w, ui.spacing().interact_size.y),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_width(name_w);
                                name(ui, &mut renaming);
                            },
                        );
                        duration_column(ui, entry, name_right);
                    });
                })
                .response
                .rect
        }),
        PoolLayout::Grid => {
            egui::Frame::NONE
                .inner_margin(GRID_TILE_MARGIN)
                .show(ui, |ui| {
                    ui.set_width(grid_thumb.x);
                    ui.vertical(|ui| {
                        let thumb_rect = paint_thumb(ui, &entry.thumb, meta, grid_thumb);
                        paint_tile_tags(ui, thumb_rect, entry);
                        name(ui, &mut renaming);
                    });
                })
                .response
                .rect
        }
    };
    if entry.proxy == Some(proxy_worker::ProxyState::Ready) {
        let rect = rect.shrink(1.0);
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.left_top(), egui::vec2(2.0, rect.height())),
            1.0,
            timeline_ui::PROXY_COLOR,
        );
    }
    let interact_id = ui.id().with("media_pool_item").with(id);
    // While renaming, the item must not steal the clicks of the text field.
    let sense = if is_renaming {
        egui::Sense::hover()
    } else {
        egui::Sense::click_and_drag()
    };
    let resp = ui.interact(rect, interact_id, sense).on_hover_text(hint);
    if let Some(new_name) = rename_done {
        state.renaming = None;
        if let Some(name) = new_name
            && name != entry.name
        {
            events.push(PoolEvent::Rename(id.clone(), name));
        }
    }
    if state.reveal.as_ref() == Some(id) {
        state.reveal = None;
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
    }
    if state.selected.contains(id) && layout != PoolLayout::Details {
        paint_selected(ui, rect, theme::RADIUS_CONTROL);
    } else if layout == PoolLayout::Details
        && !state.selected.contains(id)
        && ui.rect_contains_pointer(rect)
        && !resp.dragged()
    {
        ui.painter().rect_filled(
            rect,
            theme::RADIUS_CONTROL,
            egui::Color32::from_white_alpha(8),
        );
    }
    if let Some(actions) = entry.hover
        && !is_renaming
        && ui.rect_contains_pointer(rect)
        && !resp.dragged()
    {
        let (star, plus) =
            crate::library_ribbon::hover_buttons(ui, interact_id, rect, actions.favorite);
        if star {
            events.push(PoolEvent::ToggleFavorite(id.clone()));
        }
        if plus {
            events.push(PoolEvent::Insert(id.clone()));
        }
    }
    if resp.clicked() {
        events.push(PoolEvent::Clicked(id.clone()));
        let modifiers = ui.input(|i| i.modifiers);
        let on_name = entry.renamable
            && modifiers.is_none()
            && state.single_selected() == Some(id)
            && resp
                .interact_pointer_pos()
                .is_some_and(|pos| label_rect.contains(pos));
        state.click(id.clone(), modifiers, order);
        state.rename_pending =
            on_name.then(|| (id.clone(), entry.name.clone(), ui.input(|i| i.time)));
    }
    // Right click or drag outside the selection replaces it (as on the
    // timeline, see `timeline_ui::drag_group_for`).
    if (resp.secondary_clicked() || resp.drag_started()) && !state.selected.contains(id) {
        state.click(id.clone(), egui::Modifiers::NONE, order);
    }
    resp.context_menu(|ui| {
        menus.item_menu(ui, entry, state.selected.len().max(1), menu_choices);
    });
    if resp.drag_started() {
        state.rename_pending = None;
        // The whole selection, in panel order: the timeline appends them
        // one after the other.
        let dragged: Vec<I> = order
            .iter()
            .filter(|i| state.selected.contains(i))
            .cloned()
            .collect();
        state.dragging = dragged.clone();
        egui::DragAndDrop::set_payload(ui.ctx(), ItemsDrag(dragged.clone()));
        events.push(PoolEvent::DragStarted(dragged));
    }
    accept_drop(&resp, state, entry.folder.as_ref(), folders, events);
    if resp.double_clicked() {
        state.rename_pending = None;
        events.push(PoolEvent::Open(id.clone()));
    }
    if resp.dragged() {
        let count = state.dragging.len();
        let ghost = if count > 1 {
            t!("pool.items", count = count).into_owned()
        } else {
            entry.name.clone()
        };
        media_pool_ui::show_drag_ghost(ui, interact_id, &ghost);
    }
    rect
}

/// Width left to the name before `name_right`, the proxy badge excluded.
fn name_width<I, F>(ui: &egui::Ui, entry: &PoolEntry<I, F>, name_right: f32) -> f32 {
    let badge = if entry.proxy.is_some() {
        PROXY_BADGE_W
    } else {
        0.0
    };
    (name_right - badge - ui.cursor().min.x - ui.spacing().item_spacing.x).max(0.0)
}

/// The duration under its header column, the proxy badge before it.
fn duration_column<I, F>(ui: &mut egui::Ui, entry: &PoolEntry<I, F>, name_right: f32) {
    let row = egui::vec2(
        (name_right + DURATION_COL_W - ui.cursor().min.x).max(0.0),
        ui.spacing().interact_size.y,
    );
    ui.allocate_ui_with_layout(
        row,
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            ui.add_sized(
                egui::vec2(DURATION_COL_W, ui.available_height()),
                egui::Label::new(egui::RichText::new(duration_text(&entry.meta)).monospace()),
            );
            proxy_badge(ui, entry.proxy);
        },
    );
}

fn duration_text(meta: &vv_core::MediaMeta) -> String {
    // An image has no real duration.
    if meta.is_image() {
        "—".to_string()
    } else {
        format_duration(meta.duration_frames, meta.fps.as_f64())
    }
}

fn layout_button(ui: &mut egui::Ui, current: &mut PoolLayout, layout: PoolLayout) {
    let hint = match layout {
        PoolLayout::Details => t!("pool.layout_details"),
        PoolLayout::List => t!("pool.layout_list"),
        PoolLayout::Grid => t!("pool.layout_grid"),
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::click());
    let resp = resp.on_hover_text(hint);
    if resp.clicked() {
        *current = layout;
    }
    let visuals = ui.visuals();
    let active = *current == layout;
    if active || resp.hovered() {
        let fill = if active {
            visuals.widgets.active.weak_bg_fill
        } else {
            visuals.widgets.hovered.weak_bg_fill
        };
        ui.painter().rect_filled(rect, 3.0, fill);
    }
    let color = if active {
        visuals.strong_text_color()
    } else {
        visuals.weak_text_color()
    };
    let painter = ui.painter();
    let c = rect.center();
    let bar = |x0: f32, x1: f32, y: f32, h: f32| {
        egui::Rect::from_min_max(
            egui::pos2(c.x + x0, c.y + y),
            egui::pos2(c.x + x1, c.y + y + h),
        )
    };
    match layout {
        PoolLayout::Details => {
            for y in [-6.0, 1.0] {
                painter.rect_filled(bar(-6.0, -1.0, y, 5.0), 1.0, color);
                painter.rect_filled(bar(1.0, 6.0, y + 1.5, 2.0), 0.0, color);
            }
        }
        PoolLayout::List => {
            for y in [-6.0, -2.5, 1.0, 4.5] {
                painter.rect_filled(bar(-6.0, 6.0, y, 1.5), 0.0, color);
            }
        }
        PoolLayout::Grid => {
            for (x, y) in [(-6.0, -6.0), (1.0, -6.0), (-6.0, 1.0), (1.0, 1.0)] {
                painter.rect_filled(bar(x, x + 5.0, y, 5.0), 1.0, color);
            }
        }
    }
}

fn paint_selected(ui: &egui::Ui, rect: egui::Rect, rounding: f32) {
    ui.painter().rect_filled(rect, rounding, theme::ACCENT_SOFT);
    ui.painter().rect_stroke(
        rect,
        rounding,
        egui::Stroke::new(1.0, theme::ACCENT_BORDER),
        egui::StrokeKind::Inside,
    );
}

fn paint_thumb(
    ui: &mut egui::Ui,
    thumb: &Thumb,
    meta: &vv_core::MediaMeta,
    thumb_size: egui::Vec2,
) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(thumb_size, egui::Sense::hover());
    if let Thumb::Texture(texture) = thumb {
        let tex_size = texture.size_vec2();
        let scale = (thumb_size.x / tex_size.x).min(thumb_size.y / tex_size.y);
        ui.painter()
            .rect_filled(rect, theme::RADIUS_TAG, theme::BG_INSET);
        egui::Image::new(texture)
            .fit_to_exact_size(tex_size * scale)
            .corner_radius(theme::RADIUS_TAG)
            .paint_at(
                ui,
                egui::Rect::from_center_size(rect.center(), tex_size * scale),
            );
        return rect;
    }
    ui.painter()
        .rect_filled(rect, theme::RADIUS_TAG, theme::BG_INSET);
    match thumb {
        Thumb::Offline => paint_offline_thumbnail(ui.painter(), rect),
        Thumb::Timeline => {
            paint_film_icon(ui.painter(), rect, theme::TEXT_SECONDARY, theme::BG_INSET)
        }
        _ if !meta.has_video => {
            ui_kit::icons::wave(
                ui.painter(),
                egui::Rect::from_center_size(
                    rect.center(),
                    egui::Vec2::splat((thumb_size.y * 0.56).clamp(12.0, 20.0)),
                ),
                theme::TEXT_SECONDARY,
            );
        }
        _ => {}
    }
    rect
}

fn paint_tag(ui: &egui::Ui, text: String, anchor: egui::Align2, corner: egui::Pos2) {
    let painter = ui.painter();
    let font = egui::FontId::proportional(crate::theme::FONT_SMALL);
    let galley = painter.layout_no_wrap(text, font, crate::theme::TEXT_PRIMARY);
    let size = galley.size() + egui::vec2(8.0, 2.0);
    let tag_rect = anchor.anchor_size(corner, size);
    painter.rect_filled(tag_rect, crate::theme::RADIUS_TAG, theme::BG_WINDOW);
    painter.galley(
        tag_rect.min + egui::vec2(4.0, 1.0),
        galley,
        crate::theme::TEXT_PRIMARY,
    );
}

/// A media tile styled like the pool's grid, for pickers outside the pool.
pub(crate) fn media_tile(
    ui: &mut egui::Ui,
    id: egui::Id,
    thumb: &Thumb,
    meta: &vv_core::MediaMeta,
    name: &str,
    width: f32,
    selected: bool,
) -> egui::Response {
    let thumb_size = egui::vec2(width, width * 9.0 / 16.0);
    let rect = egui::Frame::NONE
        .inner_margin(GRID_TILE_MARGIN)
        .show(ui, |ui| {
            ui.set_width(width);
            ui.vertical(|ui| {
                let thumb_rect = paint_thumb(ui, thumb, meta, thumb_size);
                if meta.duration_frames > 0 && !meta.is_image() {
                    paint_tag(
                        ui,
                        duration_text(meta),
                        egui::Align2::RIGHT_TOP,
                        thumb_rect.right_top() + egui::vec2(-4.0, 4.0),
                    );
                }
                ui.add(egui::Label::new(name).truncate());
            });
        })
        .response
        .rect;
    let response = ui.interact(rect, id, egui::Sense::click());
    if selected {
        paint_selected(ui, rect, 4.0);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, 4.0, egui::Color32::from_white_alpha(8));
    }
    response.on_hover_text(name)
}

fn paint_tile_tags<I, F>(ui: &egui::Ui, rect: egui::Rect, entry: &PoolEntry<I, F>) {
    let tag = |text: String, anchor: egui::Align2, corner: egui::Pos2| {
        paint_tag(ui, text, anchor, corner)
    };
    if entry.meta.duration_frames > 0 && !entry.meta.is_image() {
        tag(
            duration_text(&entry.meta),
            egui::Align2::RIGHT_TOP,
            rect.right_top() + egui::vec2(-4.0, 4.0),
        );
    }
    if entry.added {
        tag(
            t!("ribbon.added").into_owned(),
            egui::Align2::LEFT_BOTTOM,
            rect.left_bottom() + egui::vec2(4.0, -4.0),
        );
    }
}

fn compact_meta_line<I, F>(entry: &PoolEntry<I, F>) -> String {
    let meta = &entry.meta;
    if meta.is_image() {
        format!("{}×{}", meta.width, meta.height)
    } else if meta.has_video {
        let fps = meta.fps.as_f64();
        let fps_str = if (fps - fps.round()).abs() < 0.05 {
            format!("{:.0} fps", fps.round())
        } else {
            format!("{fps:.2} fps")
        };
        format!("{}×{} · {fps_str}", meta.width, meta.height)
    } else if meta.sample_rate > 0 {
        format!("Audio · {:.1} kHz", meta.sample_rate as f64 / 1000.0)
    } else {
        "Audio".to_owned()
    }
}

/// Single non-wrapping row of short filter chips + overflow filter/sort menu + layout toggles.
fn smart_bins_and_layout<I: PoolId, F: PoolId>(
    ui: &mut egui::Ui,
    state: &mut PoolState<I, F>,
    layout: &mut PoolLayout,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::SPACE_1;
        let bins = [
            ("", t!("pool.bin_all")),
            ("type:video", t!("pool.bin_video")),
            ("type:audio", t!("pool.bin_audio")),
            ("is:used", t!("pool.bin_used")),
        ];
        for (query, label) in bins {
            let on = state.search.trim() == query;
            let font = egui::FontId::proportional(theme::FONT_SMALL);
            let fg = if on {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            };
            let galley = ui.painter().layout_no_wrap(label.into_owned(), font, fg);
            let size = egui::vec2(galley.size().x + 14.0, 22.0);
            let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if on {
                ui.painter().rect_filled(rect, 6.0, theme::BG_RAISED);
            } else if resp.hovered() {
                ui.painter().rect_filled(rect, 6.0, theme::BG_RAISED_HOVER);
            }
            ui.painter()
                .galley(rect.center() - galley.size() * 0.5, galley, fg);
            if resp.on_hover_text(t!("pool.bin_hint")).clicked() {
                state.search = query.to_string();
            }
        }
        let extra_active = matches!(state.search.trim(), "type:image" | "is:unused" | "is:fav");
        let (frect, fresp) = ui.allocate_exact_size(egui::Vec2::splat(22.0), egui::Sense::click());
        let fresp = fresp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if extra_active {
            ui.painter().rect_filled(frect, 6.0, theme::ACCENT_SOFT);
        } else if fresp.hovered() {
            ui.painter().rect_filled(frect, 6.0, theme::BG_RAISED_HOVER);
        }
        ui_kit::icons::filter(
            ui.painter(),
            egui::Rect::from_center_size(frect.center(), egui::Vec2::splat(12.0)),
            if extra_active {
                theme::ACCENT_TEXT
            } else {
                theme::TEXT_SECONDARY
            },
        );
        egui::Popup::menu(&fresp).show(|ui| {
            ui.set_min_width(140.0);
            for (q, lbl) in [
                ("type:image", t!("pool.bin_images")),
                ("is:unused", t!("pool.bin_unused")),
                ("is:fav", t!("pool.bin_favorites")),
            ] {
                if ui.radio(state.search.trim() == q, lbl).clicked() {
                    state.search = q.to_string();
                    ui.close();
                }
            }
            ui.separator();
            for (key, lbl) in [
                (media_pool::SortKey::Name, t!("pool.name")),
                (media_pool::SortKey::Duration, t!("pool.duration")),
            ] {
                if ui.radio(state.sort.key == key, lbl).clicked() {
                    state.toggle_sort(key);
                    ui.close();
                }
            }
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for option in [PoolLayout::Grid, PoolLayout::List, PoolLayout::Details] {
                layout_button(ui, layout, option);
            }
        });
    });
}

#[allow(dead_code)]
fn meta_line<I, F>(entry: &PoolEntry<I, F>) -> std::borrow::Cow<'static, str> {
    compact_meta_line(entry).into()
}

fn proxy_badge(ui: &mut egui::Ui, proxy: Option<proxy_worker::ProxyState>) {
    match proxy {
        Some(proxy_worker::ProxyState::Generating(f)) => {
            media_pool_ui::proxy_progress_ring(ui, Some(f)).on_hover_text(t!(
                "pool.proxy_progress",
                percent = format!("{:.0}", f * 100.0)
            ));
        }
        Some(proxy_worker::ProxyState::Queued) => {
            media_pool_ui::proxy_progress_ring(ui, None).on_hover_text(t!("pool.proxy_queued"));
        }
        Some(proxy_worker::ProxyState::Failed) => {
            ui.colored_label(egui::Color32::RED, "!")
                .on_hover_text(t!("pool.proxy_failed"));
        }
        _ => {}
    }
}

/// Column header: every cell is clickable in full (not just the text), as
/// in a file manager list.
fn pool_header<I: PoolId, F: PoolId>(ui: &mut egui::Ui, state: &mut PoolState<I, F>) {
    use media_pool::SortKey;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, HEADER_HEIGHT), egui::Sense::hover());
    let duration_w = DURATION_COL_W.min(width);
    let name_w = name_col_width(state.name_col_w, width);
    let name_rect = egui::Rect::from_min_size(rect.left_top(), egui::vec2(name_w, HEADER_HEIGHT));
    let duration_rect =
        egui::Rect::from_min_size(name_rect.right_top(), egui::vec2(duration_w, HEADER_HEIGHT));
    ui.painter().rect_filled(
        rect.with_min_x(duration_rect.right()),
        0.0,
        ui.visuals().widgets.inactive.weak_bg_fill,
    );
    state.name_col_right = name_rect.right();
    let sort = state.sort;
    for (key, label, cell) in [
        (SortKey::Name, t!("pool.name"), name_rect),
        (SortKey::Duration, t!("pool.duration"), duration_rect),
    ] {
        let resp = ui.interact(
            cell,
            ui.id().with(("media_pool_header", key as u8)),
            egui::Sense::click(),
        );
        let active = sort.key == key;
        let bg = if resp.hovered() {
            ui.visuals().widgets.hovered.weak_bg_fill
        } else if active {
            ui.visuals().widgets.active.weak_bg_fill
        } else {
            ui.visuals().widgets.inactive.weak_bg_fill
        };
        ui.painter().rect_filled(cell, 0.0, bg);
        let text_color = ui.visuals().strong_text_color();
        ui.painter().text(
            cell.left_center() + egui::vec2(6.0, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.0),
            text_color,
        );
        if active {
            let icon = if sort.ascending {
                crate::iconify::Icon::ChevronUp
            } else {
                crate::iconify::Icon::ChevronDown
            };
            crate::iconify::paint(
                ui.painter(),
                egui::Rect::from_center_size(
                    egui::pos2(cell.right() - 10.0, cell.center().y),
                    egui::Vec2::splat(11.0),
                ),
                icon,
                text_color,
            );
        }
        if resp.clicked() {
            state.toggle_sort(key);
        }
    }
    // After the cells: in egui the last one interacted with wins.
    let divider = ui
        .interact(
            egui::Rect::from_center_size(name_rect.right_center(), egui::vec2(6.0, HEADER_HEIGHT)),
            ui.id().with("media_pool_name_divider"),
            egui::Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    if divider.double_clicked() {
        state.name_col_w = None;
    } else if divider.dragged() {
        state.name_col_w = Some(name_col_width(Some(name_w + divider.drag_delta().x), width));
    }
    ui.painter().vline(
        name_rect.right(),
        name_rect.y_range().shrink(4.0),
        ui.visuals().widgets.noninteractive.bg_stroke,
    );
}

/// The name column's width out of `width`: never so wide that the duration
/// leaves the panel, nor narrower than `MIN_NAME_COL_W` while there is room.
fn name_col_width(wanted: Option<f32>, width: f32) -> f32 {
    let max = (width - DURATION_COL_W).max(0.0);
    wanted.unwrap_or(max).max(MIN_NAME_COL_W).min(max)
}

pub(crate) struct SideTab<'a, T> {
    pub tab: T,
    pub hint: std::borrow::Cow<'a, str>,
    pub icon: fn(&egui::Painter, egui::Pos2, egui::Color32),
}

/// Vertical strip of icon tabs on the left of `area`. Returns the rest of
/// `area` and the response of each tab, for the callers that take drops on
/// them.
pub(crate) fn side_tabs<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    area: egui::Rect,
    current: &mut T,
    tabs: &[SideTab<'_, T>],
) -> (egui::Rect, Vec<egui::Response>) {
    const STRIP_WIDTH: f32 = 30.0;
    let strip = area.with_max_x(area.left() + STRIP_WIDTH);
    ui.painter()
        .rect_filled(strip, 0.0, ui.visuals().extreme_bg_color);
    ui.painter().vline(
        strip.right(),
        strip.y_range(),
        egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
    );
    let mut responses = Vec::new();
    for (i, tab) in tabs.iter().enumerate() {
        let rect = egui::Rect::from_min_size(
            strip.left_top() + egui::vec2(0.0, 2.0 + i as f32 * STRIP_WIDTH),
            egui::vec2(STRIP_WIDTH, STRIP_WIDTH),
        );
        let resp = ui
            .interact(
                rect,
                ui.id().with(("side_tab", std::any::type_name::<T>(), i)),
                egui::Sense::click(),
            )
            .on_hover_text(tab.hint.as_ref());
        if resp.clicked() {
            *current = tab.tab;
        }
        let active = *current == tab.tab;
        let color = if active {
            ui.visuals().strong_text_color()
        } else if resp.hovered() {
            ui.visuals().text_color()
        } else {
            ui.visuals().weak_text_color()
        };
        if active {
            ui.painter().rect_filled(
                rect.with_max_x(rect.left() + 2.0),
                0.0,
                crate::theme::ACCENT,
            );
        }
        (tab.icon)(ui.painter(), rect.center(), color);
        responses.push(resp);
    }
    (area.with_min_x(strip.right() + 4.0), responses)
}

/// The content next to `side_tabs`, clipped to `rect`: a background that
/// senses clicks over its clip rect must not cover the tabs.
pub(crate) fn beside_tabs<R>(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        add(ui)
    })
    .inner
}

/// Returns whether the query changed.
/// `salt` tells apart the search fields sharing a parent.
/// Whether `entry` passes every word of `query`: `#tag`, `type:video`,
/// `type:audio`, `type:image`, `is:used`, `is:unused`, `is:fav`, or text
/// found in the name or a tag.
pub(crate) fn entry_matches<I, F>(entry: &PoolEntry<I, F>, query: &str) -> bool {
    let has_tag = |t: &str| entry.tags.iter().any(|tag| tag.to_lowercase().contains(t));
    query.split_whitespace().all(|word| {
        let word = word.to_lowercase();
        if let Some(tag) = word.strip_prefix('#') {
            return has_tag(tag);
        }
        match word.as_str() {
            "type:video" => entry.meta.has_video && !entry.meta.is_image(),
            "type:audio" => !entry.meta.has_video && entry.meta.has_audio,
            "type:image" => entry.meta.is_image(),
            "is:used" => entry.added,
            "is:unused" => !entry.added,
            "is:fav" => entry.hover.as_ref().is_some_and(|h| h.favorite),
            _ => media_pool::matches_search(&entry.name, &word) || has_tag(&word),
        }
    })
}

pub(crate) fn search_field(ui: &mut egui::Ui, search: &mut String, salt: &str) -> bool {
    let before = search.clone();
    // Right to left: the text field takes what the button leaves, margins
    // included, so it never pushes the panel wider.
    let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(
        row,
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            if !search.is_empty()
                && ui
                    .small_button("×")
                    .on_hover_text(t!("pool.search_clear"))
                    .clicked()
            {
                search.clear();
            }
            // Fixed id: the button showing up must not move its focus away.
            let resp = ui.add(
                egui::TextEdit::singleline(search)
                    .id_salt(("search_field", salt))
                    .hint_text(t!("pool.search"))
                    .desired_width(f32::INFINITY),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                search.clear();
            }
        },
    );
    *search != before
}

/// Name text field of the item being renamed: `Some(Some(name))` to
/// confirm, `Some(None)` to cancel, `None` while still editing.
fn rename_field<I, F>(ui: &mut egui::Ui, rename: &mut Rename<I, F>) -> Option<Option<String>> {
    let edit_id = ui.id().with("media_pool_rename");
    let mut output = egui::TextEdit::singleline(&mut rename.text)
        .id(edit_id)
        .desired_width(ui.available_width())
        .show(ui);
    if rename.just_started {
        rename.just_started = false;
        output.response.request_focus();
        let end = egui::text::CCursor::new(rename.text.chars().count());
        output
            .state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                end,
            )));
        output.state.store(ui.ctx(), edit_id);
    }
    if !output.response.lost_focus() {
        return None;
    }
    let name = rename.text.trim();
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) || name.is_empty() {
        Some(None)
    } else {
        Some(Some(name.to_string()))
    }
}

fn indented<R>(ui: &mut egui::Ui, depth: usize, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if depth == 0 {
        return add(ui);
    }
    ui.horizontal(|ui| {
        ui.add_space(depth as f32 * FOLDER_INDENT);
        ui.vertical(add).inner
    })
    .inner
}

fn paint_film_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    color: egui::Color32,
    _hole_color: egui::Color32,
) {
    let side = rect.height().min(rect.width()).max(12.0);
    crate::iconify::paint(
        painter,
        egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(side * 0.85)),
        crate::iconify::Icon::Film,
        color,
    );
}

fn paint_offline_thumbnail(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_filled(rect, 2.0, egui::Color32::BLACK);
    let side = rect.height().min(rect.width()) * 0.72;
    crate::iconify::paint(
        painter,
        egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(side)),
        crate::iconify::Icon::TriangleAlert,
        crate::theme::ERROR,
    );
}

/// Touchpad swipe on the pool, applied before its ScrollArea's `show` like
/// the timeline's (`timeline_ui::sync_timeline_scroll`): the swipe's speed
/// becomes an inertia that keeps scrolling after release.
pub(crate) fn kinetic_pool_scroll<I, F>(
    ctx: &egui::Context,
    state: &mut PoolState<I, F>,
    enabled: bool,
) {
    if !enabled {
        state.scroll_vel = 0.0;
        return;
    }
    let Some(area) = state.scroll_area else {
        return;
    };
    let Some(mut scroll_state) = egui::containers::scroll_area::State::load(ctx, area.id) else {
        return;
    };
    let dt = ctx.input(|i| i.stable_dt).min(0.1);
    let wheel = if timeline_ui::pointer_over(ctx, area.viewport) {
        ctx.input(|i| i.smooth_scroll_delta.y)
    } else {
        0.0
    };
    if wheel != 0.0 {
        scroll_state.offset.y = (scroll_state.offset.y - wheel).clamp(0.0, area.max_offset);
        state.scroll_vel = if dt > 0.0 {
            -timeline_ui::KINETIC_VELOCITY_GAIN * wheel / dt
        } else {
            0.0
        };
        ctx.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
        scroll_state.store(ctx, area.id);
    } else if timeline_ui::apply_kinetic_scroll(
        &mut scroll_state.offset.y,
        &mut state.scroll_vel,
        area.max_offset,
        dt,
    ) {
        scroll_state.store(ctx, area.id);
        ctx.request_repaint();
    }
}

#[cfg(test)]
#[path = "tests/pool_view.rs"]
mod tests;
