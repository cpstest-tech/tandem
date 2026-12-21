//! Workspace layout modes: Desktop (dockable tile tree), Vertical (9:16 editing
//! with full-height Player on the right), and Tablet (touch drawers + 56px bottom bar).

use serde::{Deserialize, Serialize};

use crate::theme;
use crate::workspace::{Block, BlockRects};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode {
    #[default]
    Desktop,
    /// Full-height Player on the right; Library + Properties over Timeline on the left.
    Vertical,
    /// Touch-friendly narrow layout with slide-over drawers and a 56px bottom bar.
    Tablet,
}

#[cfg(test)]
pub(crate) const BAR_HEIGHT: f32 = 44.0;
const DRAWER_WIDTH: f32 = 360.0;
const MIN_PLAYER_WIDTH: f32 = 200.0;
const TIMELINE_SHARE: f32 = 0.34;
const TIMELINE_MIN: f32 = 150.0;
const TIMELINE_MAX: f32 = 340.0;
/// Below this width, or taller than wide, the window counts as narrow.
const NARROW_WIDTH: f32 = 900.0;
/// From this width, and wider than tall, the desktop layout fits again.
const WIDE_WIDTH: f32 = 1200.0;

#[derive(Debug, Default)]
pub(crate) struct State {
    pub library_open: bool,
    pub properties_open: bool,
    /// The layout proposed when the user answered «Non ora»: not proposed
    /// again until the window stops asking for it.
    dismissed: Option<LayoutMode>,
    /// Density applied to the egui style, `None` before the first frame.
    pub touch_applied: Option<bool>,
    /// Width of the area in the last tablet frame, for the drawer rules.
    pub last_width: f32,
}

impl State {
    pub fn toggle(&mut self, block: Block, width: f32) {
        let both_fit = fits_both(width);
        match block {
            Block::Library => {
                self.library_open = !self.library_open;
                if self.library_open && !both_fit {
                    self.properties_open = false;
                }
            }
            Block::Properties => {
                self.properties_open = !self.properties_open;
                if self.properties_open && !both_fit {
                    self.library_open = false;
                }
            }
            Block::Player | Block::Timeline => {}
        }
    }

    pub fn open(&mut self, block: Block, width: f32) {
        let open = match block {
            Block::Library => self.library_open,
            Block::Properties => self.properties_open,
            Block::Player | Block::Timeline => true,
        };
        if !open {
            self.toggle(block, width);
        }
    }

    /// The layout to propose for a window of `size` while `current` is on.
    pub fn proposal(&mut self, current: LayoutMode, size: egui::Vec2) -> Option<LayoutMode> {
        let wanted = suggested(current, size);
        if wanted.is_none() {
            self.dismissed = None;
        }
        wanted.filter(|w| self.dismissed != Some(*w))
    }

    pub fn dismiss(&mut self, proposed: LayoutMode) {
        self.dismissed = Some(proposed);
    }
}

/// Suggest Tablet mode on narrow/portrait windows and Desktop when wide again.
/// Vertical 9:16 is an explicit desktop choice and is never auto-overridden.
pub(crate) fn suggested(current: LayoutMode, size: egui::Vec2) -> Option<LayoutMode> {
    let narrow = size.x < NARROW_WIDTH || size.y > size.x;
    let wide = size.x >= WIDE_WIDTH && size.x > size.y;
    match current {
        LayoutMode::Desktop if narrow => Some(LayoutMode::Tablet),
        LayoutMode::Tablet if wide => Some(LayoutMode::Desktop),
        _ => None,
    }
}

fn drawer_width(width: f32) -> f32 {
    DRAWER_WIDTH.min(width)
}

fn fits_both(width: f32) -> bool {
    width - 2.0 * (drawer_width(width) + theme::PANEL_GAP) >= MIN_PLAYER_WIDTH
}

/// True 9:16 editing layout: full-height Player on the right, Library + Properties
/// side by side above the Timeline on the left.
pub(crate) fn vertical_916_rects(area: egui::Rect) -> BlockRects {
    let gap = theme::PANEL_GAP;
    let mut rects = BlockRects::new();
    let player_w = (area.width() * 0.30)
        .clamp(320.0, 560.0)
        .min((area.width() * 0.44).max(200.0));
    let player = egui::Rect::from_min_max(
        egui::pos2((area.right() - player_w).max(area.left()), area.top()),
        area.max,
    );
    let left = egui::Rect::from_min_max(
        area.min,
        egui::pos2((player.left() - gap).max(area.left()), area.bottom()),
    );
    let timeline_h = (left.height() * 0.38)
        .clamp(210.0, 440.0)
        .min(left.height() * 0.52);
    let timeline = left.with_min_y((left.bottom() - timeline_h).max(left.top()));
    let top = left.with_max_y((timeline.top() - gap).max(left.top()));
    let library_w = (top.width() * 0.58).max(200.0).min(top.width() * 0.72);
    let library = top.with_max_x((top.left() + library_w).min(top.right()));
    let properties = top.with_min_x((library.right() + gap).min(top.right()));

    rects.insert(Block::Player, player);
    rects.insert(Block::Timeline, timeline);
    rects.insert(Block::Library, library);
    if properties.width() >= 120.0 {
        rects.insert(Block::Properties, properties);
    }
    rects
}

#[cfg(test)]
pub(crate) fn rects(area: egui::Rect, library: bool, properties: bool) -> (egui::Rect, BlockRects) {
    let gap = theme::PANEL_GAP;
    let bar = egui::Rect::from_min_size(area.min, egui::vec2(area.width(), BAR_HEIGHT));
    let body = area.with_min_y((bar.bottom() + gap).min(area.bottom()));
    let timeline_height = (body.height() * TIMELINE_SHARE)
        .clamp(TIMELINE_MIN, TIMELINE_MAX)
        .min(body.height() * 0.5);
    let timeline = body.with_min_y(body.bottom() - timeline_height);
    let top = body.with_max_y((timeline.top() - gap).max(body.top()));
    let mut rects = BlockRects::new();
    rects.insert(Block::Timeline, timeline);
    let (library, properties) = match (library, properties) {
        (true, true) if !fits_both(top.width()) => (false, true),
        other => other,
    };
    let drawer = drawer_width(top.width());
    let mut player = top;
    if library {
        let rect = top.with_max_x(top.left() + drawer);
        rects.insert(Block::Library, rect);
        player.min.x = rect.right() + gap;
    }
    if properties {
        let rect = top.with_min_x(top.right() - drawer);
        rects.insert(Block::Properties, rect);
        player.max.x = rect.left() - gap;
    }
    if player.width() >= MIN_PLAYER_WIDTH {
        rects.insert(Block::Player, player);
    } else if library != properties {
        let block = if library {
            Block::Library
        } else {
            Block::Properties
        };
        rects.insert(block, top);
    }
    (bar, rects)
}

/// Tablet layout rects with a 56px bottom navigation bar.
fn rects_bottom_nav(area: egui::Rect, library: bool, properties: bool) -> (egui::Rect, BlockRects) {
    let gap = theme::PANEL_GAP;
    let bar_h = theme::BOTTOM_NAV_HEIGHT;
    let bar = egui::Rect::from_min_max(
        egui::pos2(area.left(), (area.bottom() - bar_h).max(area.top())),
        area.max,
    );
    let body = area.with_max_y((bar.top() - gap).max(area.top()));
    let timeline_height = (body.height() * TIMELINE_SHARE)
        .clamp(TIMELINE_MIN, TIMELINE_MAX)
        .min(body.height() * 0.5);
    let timeline = body.with_min_y(body.bottom() - timeline_height);
    let top = body.with_max_y((timeline.top() - gap).max(body.top()));
    let mut rects = BlockRects::new();
    rects.insert(Block::Timeline, timeline);
    let (library, properties) = match (library, properties) {
        (true, true) if !fits_both(top.width()) => (false, true),
        other => other,
    };
    let drawer = drawer_width(top.width());
    let mut player = top;
    if library {
        let rect = top.with_max_x(top.left() + drawer);
        rects.insert(Block::Library, rect);
        player.min.x = rect.right() + gap;
    }
    if properties {
        let rect = top.with_min_x(top.right() - drawer);
        rects.insert(Block::Properties, rect);
        player.max.x = rect.left() - gap;
    }
    if player.width() >= MIN_PLAYER_WIDTH {
        rects.insert(Block::Player, player);
    } else if library != properties {
        let block = if library {
            Block::Library
        } else {
            Block::Properties
        };
        rects.insert(block, top);
    }
    (bar, rects)
}

impl crate::VenturiApp {
    pub(crate) fn tablet_layout(&self) -> bool {
        self.settings.shorts.layout == LayoutMode::Tablet
    }

    pub(crate) fn vertical_layout(&self) -> bool {
        self.settings.shorts.layout == LayoutMode::Vertical
    }

    pub(crate) fn managed_layout(&self) -> bool {
        matches!(
            self.settings.shorts.layout,
            LayoutMode::Vertical | LayoutMode::Tablet
        )
    }

    /// Whether `block` is on screen: laid out this frame in Vertical/Tablet,
    /// docked or detached in Desktop.
    pub(crate) fn block_shown(&self, block: Block) -> bool {
        if self.managed_layout() {
            self.block_rects.contains(&block)
        } else {
            self.workspace.is_shown(block)
        }
    }

    /// Brings `block` on screen: opens its drawer in Tablet mode, or reopens in Desktop.
    pub(crate) fn reveal_block(&mut self, block: Block) {
        if self.tablet_layout() {
            self.vertical.open(block, self.vertical.last_width);
        } else if self.vertical_layout() {
            // Vertical 9:16 keeps all four blocks visible at once.
        } else if !self.workspace.is_shown(block) {
            self.workspace.reopen(block);
        }
    }

    pub(crate) fn set_layout(&mut self, mode: LayoutMode) {
        if self.settings.shorts.layout != mode {
            self.settings.shorts.layout = mode;
            self.persist_settings();
        }
    }

    pub(crate) fn sync_layout_density(&mut self, ctx: &egui::Context) {
        let touch = self.tablet_layout();
        if self.vertical.touch_applied != Some(touch) {
            theme::set_touch_density(ctx, touch);
            self.vertical.touch_applied = Some(touch);
        }
    }

    /// A strip offering Tablet/Desktop when window proportions suggest it.
    pub(crate) fn show_layout_proposal(&mut self, ui: &mut egui::Ui) {
        if !self.settings.shorts.propose_layout {
            return;
        }
        let size = ui.ctx().content_rect().size();
        let Some(proposed) = self.vertical.proposal(self.settings.shorts.layout, size) else {
            return;
        };
        let mut choice = None;
        egui::Panel::top("layout_proposal")
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_RAISED)
                    .inner_margin(egui::Margin::symmetric(theme::SPACE_3 as i8, 6)),
            )
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom(),
                    egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(match proposed {
                            LayoutMode::Tablet => t!("layout.propose_tablet"),
                            LayoutMode::Vertical => t!("layout.propose_vertical"),
                            LayoutMode::Desktop => t!("layout.propose_desktop"),
                        })
                        .size(theme::FONT_BODY)
                        .color(theme::TEXT_PRIMARY),
                    );
                    let switch_label = match proposed {
                        LayoutMode::Tablet => t!("layout.switch_tablet"),
                        LayoutMode::Vertical => t!("layout.switch_vertical"),
                        LayoutMode::Desktop => t!("layout.switch_desktop"),
                    };
                    if crate::ui_kit::primary_button(ui, switch_label, true).clicked() {
                        choice = Some(Some(proposed));
                    }
                    if crate::ui_kit::ghost_button(ui, t!("layout.not_now")).clicked() {
                        choice = Some(None);
                    }
                    if crate::ui_kit::ghost_button(ui, t!("layout.never")).clicked() {
                        self.settings.shorts.propose_layout = false;
                        self.persist_settings();
                    }
                });
            });
        match choice {
            Some(Some(mode)) => self.set_layout(mode),
            Some(None) => self.vertical.dismiss(proposed),
            None => {}
        }
    }

    pub(crate) fn vertical_916_layout_ui(&self, ui: &egui::Ui) -> BlockRects {
        vertical_916_rects(ui.max_rect())
    }

    /// Draws the Tablet 56px bottom navigation bar and returns where the blocks go.
    pub(crate) fn tablet_layout_ui(&mut self, ui: &mut egui::Ui) -> BlockRects {
        use crate::library_ribbon::RibbonTab;
        use crate::ui_kit;

        let area = ui.max_rect();
        self.vertical.last_width = area.width();
        let (bar, rects) = rects_bottom_nav(
            area,
            self.vertical.library_open,
            self.vertical.properties_open,
        );
        let mut selected_tab: Option<RibbonTab> = None;
        let mut toggle_props = false;
        let mut desktop = false;

        ui.painter()
            .rect_filled(bar, theme::panel_radius(), theme::BG_PANEL);
        ui.painter().hline(
            bar.x_range(),
            bar.top(),
            egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
        );

        let nav_rect = bar.shrink2(egui::vec2(theme::SPACE_2, 4.0));
        let desktop_w = 36.0;
        let items_area = nav_rect
            .with_max_x((nav_rect.right() - desktop_w - theme::SPACE_1).max(nav_rect.left()));
        let active_lib = rects.contains_key(&Block::Library);
        let active_props = rects.contains_key(&Block::Properties);
        let cur_tab = self.library_ribbon.tab;

        let tabs = [
            (
                t!("layout.tab_media"),
                ui_kit::icons::film as ui_kit::IconFn,
                RibbonTab::Media,
                active_lib
                    && matches!(
                        cur_tab,
                        RibbonTab::Media | RibbonTab::Audio | RibbonTab::Text
                    ),
            ),
            (
                t!("layout.tab_graphics"),
                ui_kit::icons::layers as ui_kit::IconFn,
                RibbonTab::Sticker,
                active_lib && matches!(cur_tab, RibbonTab::Sticker | RibbonTab::Styles),
            ),
            (
                t!("layout.tab_effects"),
                ui_kit::icons::wand as ui_kit::IconFn,
                RibbonTab::Effects,
                active_lib
                    && matches!(
                        cur_tab,
                        RibbonTab::Effects | RibbonTab::Filters | RibbonTab::Transitions
                    ),
            ),
            (
                t!("layout.tab_ai"),
                ui_kit::icons::spark as ui_kit::IconFn,
                RibbonTab::AiSequence,
                active_lib && matches!(cur_tab, RibbonTab::AiSequence | RibbonTab::AiClips),
            ),
        ];

        let total_items = tabs.len() + 1;
        let item_w = (items_area.width() / total_items as f32).max(48.0);
        for (idx, (label, icon, tab, active)) in tabs.iter().enumerate() {
            let r = egui::Rect::from_min_size(
                egui::pos2(items_area.left() + idx as f32 * item_w, items_area.top()),
                egui::vec2(item_w, items_area.height()),
            );
            if bottom_nav_button(ui, r, *active, *icon, label).clicked() {
                selected_tab = Some(*tab);
            }
        }
        let props_rect = egui::Rect::from_min_size(
            egui::pos2(
                items_area.left() + tabs.len() as f32 * item_w,
                items_area.top(),
            ),
            egui::vec2(item_w, items_area.height()),
        );
        if bottom_nav_button(
            ui,
            props_rect,
            active_props,
            ui_kit::icons::sliders,
            &t!("layout.properties"),
        )
        .clicked()
        {
            toggle_props = true;
        }

        let desk_rect = egui::Rect::from_center_size(
            egui::pos2(nav_rect.right() - desktop_w * 0.5, nav_rect.center().y),
            egui::Vec2::splat(34.0),
        );
        let mut desk_ui = ui.new_child(egui::UiBuilder::new().max_rect(desk_rect));
        if ui_kit::icon_button(
            &mut desk_ui,
            34.0,
            false,
            ui_kit::icons::monitor,
            &t!("layout.desktop_hint"),
        )
        .clicked()
        {
            desktop = true;
        }

        if let Some(tab) = selected_tab {
            let same_group = match tab {
                RibbonTab::Media => {
                    matches!(
                        cur_tab,
                        RibbonTab::Media | RibbonTab::Audio | RibbonTab::Text
                    )
                }
                RibbonTab::Sticker => matches!(cur_tab, RibbonTab::Sticker | RibbonTab::Styles),
                RibbonTab::Effects => matches!(
                    cur_tab,
                    RibbonTab::Effects | RibbonTab::Filters | RibbonTab::Transitions
                ),
                RibbonTab::AiSequence => {
                    matches!(cur_tab, RibbonTab::AiSequence | RibbonTab::AiClips)
                }
                _ => cur_tab == tab,
            };
            if self.vertical.library_open && same_group {
                self.vertical.toggle(Block::Library, area.width());
            } else {
                self.select_ribbon_tab(tab);
                self.vertical.open(Block::Library, area.width());
            }
            ui.ctx().request_repaint();
        }
        if toggle_props {
            self.vertical.toggle(Block::Properties, area.width());
            ui.ctx().request_repaint();
        }
        if desktop {
            self.set_layout(LayoutMode::Desktop);
            ui.ctx().request_repaint();
        }
        rects
    }
}

fn bottom_nav_button(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    active: bool,
    icon: crate::ui_kit::IconFn,
    label: &str,
) -> egui::Response {
    let hit = rect.shrink2(egui::vec2(2.0, 2.0));
    let id = ui.id().with(("vnav", label));
    let resp = ui
        .interact(hit, id, egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if active {
        theme::ACCENT_SOFT
    } else if resp.hovered() {
        theme::BG_RAISED_HOVER
    } else {
        egui::Color32::TRANSPARENT
    };
    let fg = if active {
        theme::ACCENT_TEXT
    } else if resp.hovered() {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_SECONDARY
    };
    ui.painter().rect_filled(hit, theme::RADIUS_CONTROL, fill);
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(hit.center().x, hit.top() + 16.0),
        egui::Vec2::splat(16.0),
    );
    icon(ui.painter(), icon_rect, fg);
    ui.painter().text(
        egui::pos2(hit.center().x, hit.bottom() - 10.0),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(theme::FONT_SMALL),
        fg,
    );
    resp
}

#[cfg(test)]
#[path = "tests/vertical_layout.rs"]
mod tests;
