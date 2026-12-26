use crate::assets::IconCache;
use crate::talents::{
    area_3x3, prism_area_cells, reflect_pos, InverseImageConfig, PrismConfig, PrismRarity,
    TalentBoard, GRID_COLS, GRID_ROWS, MAX_TOTAL_TALENT_POINTS,
};
use crate::tlidb_talents::{
    class_trees_for_god, core_talents_for, find_core_talent, find_prism_area_affix,
    find_prism_base_affix, find_prism_gauge_affix, find_prism_item, god_talent_trees,
    TalentNodeKind, TalentTreeDef, INVERSE_IMAGE_ICON_URL, PRISM_CATEGORY_ICON_URL,
    TLIDB_PRISM_AREA_AFFIXES, TLIDB_PRISM_BASE_AFFIXES, TLIDB_PRISM_GAUGE_AFFIXES,
    TLIDB_PRISM_ITEMS,
};
use crate::ui_widgets::{
    scaled_font, ARCANE_BLUE, ARCANE_CYAN, BG_INNER_CARD,
    BG_PANEL_DARK, BRONZE_BORDER, EMBER_GOLD, GREEN_UP, RARITY_LEGENDARY, RARITY_RARE, RED_DOWN,
    STEEL_BORDER, STEEL_DARK, TEXT_LIGHT, TEXT_MUTED,
};
use eframe::egui;

fn paint_image_contain(
    painter: &egui::Painter,
    rect: egui::Rect,
    tex: &egui::TextureHandle,
    tint: egui::Color32,
) {
    let [tw, th] = tex.size();
    if tw == 0 || th == 0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let tex_aspect = (tw as f32) / (th as f32);
    let rect_aspect = rect.width() / rect.height();
    let fitted = if rect_aspect > tex_aspect {
        let w = rect.height() * tex_aspect;
        egui::Rect::from_center_size(rect.center(), egui::vec2(w, rect.height()))
    } else {
        let h = rect.width() / tex_aspect;
        egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), h))
    };
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter.image(tex.id(), fitted, uv, tint);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrismWorkbenchTab {
    Creator,
    Inventory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrismCreateKind {
    EtherealPrism,
    InverseImage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlacementMode {
    None,
    PlacingPrism(String),
    PlacingInverse(String),
}

pub struct TalentUiState {
    pub active_slot: usize,
    pub show_node_labels: bool,
    pub search_query: String,
    /// 若 Some((slot_idx, 12 | 24))，開啟「選擇核心天賦」彈窗
    pub core_picker: Option<(usize, u8)>,
    /// 是否開啟「稜鏡 / 逆像工作台」彈窗
    pub prism_modal_open: bool,
    pub prism_tab: PrismWorkbenchTab,
    pub create_kind: PrismCreateKind,
    pub editing_prism_id: Option<String>,
    pub draft_prism: PrismConfig,
    pub draft_inverse: InverseImageConfig,
    pub prism_item_search: String,
    pub prism_rare_search: String,
    pub prism_leg_search: String,
    pub placement_mode: PlacementMode,
    pub status_msg: Option<(String, bool)>,
}

impl Default for TalentUiState {
    fn default() -> Self {
        Self {
            active_slot: 0,
            show_node_labels: false,
            search_query: String::new(),
            core_picker: None,
            prism_modal_open: false,
            prism_tab: PrismWorkbenchTab::Creator,
            create_kind: PrismCreateKind::EtherealPrism,
            editing_prism_id: None,
            draft_prism: PrismConfig::default_new("draft".to_string()),
            draft_inverse: InverseImageConfig::default_new("draft-inv".to_string()),
            prism_item_search: String::new(),
            prism_rare_search: String::new(),
            prism_leg_search: String::new(),
            placement_mode: PlacementMode::None,
            status_msg: None,
        }
    }
}

/// 渲染 91TOB 風格完整天賦系統頁面（回傳是否有修改建置資料）
pub fn show_talent_page(
    ui: &mut egui::Ui,
    board: &mut TalentBoard,
    state: &mut TalentUiState,
    icons: &mut IconCache,
) -> bool {
    let mut changed = false;
    state.active_slot = state.active_slot.min(3);

    let screen = ui.ctx().screen_rect();
    let avail_x = (screen.right() - ui.cursor().left() - 12.0)
        .min(ui.available_width())
        .max(540.0);
    let avail_y = (ui.available_height())
        .min(screen.bottom() - ui.cursor().top() - 36.0)
        .max(360.0);
    let left_w = (avail_x * 0.20).clamp(205.0, 250.0);
    let gap = 8.0;
    let right_w = (avail_x - left_w - gap - 2.0).max(320.0);
    let panel_h = (avail_y - 2.0).max(360.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        // ── 左側邊欄：91TOB 4 列天賦總覽 + 總點數 + 搜尋 ──
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, panel_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                let inner_w = (left_w - 22.0).max(176.0);
                let inner_h = (panel_h - 22.0).max(340.0);
                egui::Frame::none()
                    .fill(BG_PANEL_DARK)
                    .stroke(egui::Stroke::new(1.2_f32, BRONZE_BORDER))
                    .rounding(egui::Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);
                        ui.set_min_height(inner_h);
                        ui.set_max_height(inner_h);
                        egui::ScrollArea::vertical()
                            .id_salt("talent_left_sidebar_scroll")
                            .max_height(inner_h)
                            .show(ui, |ui| {
                                changed |= show_left_sidebar(ui, board, state, icons);
                            });
                    });
            },
        );

        ui.add_space(gap);

        // ── 右側主工作區：六神/進階選擇器 或 7×5 天賦樹互動畫布 ──
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, panel_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                let inner_w = (right_w - 22.0).max(300.0);
                let inner_h = (panel_h - 22.0).max(340.0);
                egui::Frame::none()
                    .fill(BG_PANEL_DARK)
                    .stroke(egui::Stroke::new(1.2_f32, BRONZE_BORDER))
                    .rounding(egui::Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);
                        ui.set_min_height(inner_h);
                        ui.set_max_height(inner_h);
                        changed |= show_right_workspace(ui, board, state, icons, inner_w, inner_h);
                    });
            },
        );
    });

    // ── 核心天賦選擇彈窗 ──
    if let Some((slot_idx, slot_pts)) = state.core_picker {
        changed |= show_core_talent_modal(ui.ctx(), board, state, icons, slot_idx, slot_pts);
    }

    // ── 稜鏡 / 逆像工作台彈窗 ──
    if state.prism_modal_open {
        changed |= show_prism_workbench_modal(ui.ctx(), board, state, icons);
    }

    changed
}

fn show_left_sidebar(
    ui: &mut egui::Ui,
    board: &mut TalentBoard,
    state: &mut TalentUiState,
    icons: &mut IconCache,
) -> bool {
    let mut changed = false;
    let ctx = ui.ctx().clone();

    // 頂部標題 + 搜尋框
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("天賦總覽")
                .font(scaled_font(ui, 15.0))
                .strong()
                .color(EMBER_GOLD),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let total = board.total_points_spent();
            let color = if total >= MAX_TOTAL_TALENT_POINTS {
                EMBER_GOLD
            } else {
                TEXT_LIGHT
            };
            ui.label(
                egui::RichText::new(format!("{}/{}", total, MAX_TOTAL_TALENT_POINTS))
                    .font(scaled_font(ui, 12.5))
                    .strong()
                    .color(color),
            );
        });
    });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.search_query)
                .desired_width((ui.available_width() - 28.0).max(100.0))
                .hint_text("搜尋天賦詞條高亮..."),
        );
        if !state.search_query.is_empty() && ui.small_button("✕").clicked() {
            state.search_query.clear();
        }
    });

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);

    // 4 列 91TOB 圓形天賦總覽槽
    for slot_idx in 0..4 {
        let is_active = state.active_slot == slot_idx;
        let slot = &board.slots[slot_idx];
        let tree_def = slot.tree_def();
        let spent = slot.points_spent();
        let has_prism = board.placed_prism_in_slot(slot_idx).is_some();
        let has_inv = board.placed_inverse_in_slot(slot_idx).is_some();

        let theme_col = tree_def
            .map(|t| egui::Color32::from_rgb(t.theme_rgb.0, t.theme_rgb.1, t.theme_rgb.2))
            .unwrap_or(STEEL_BORDER);

        let bg = if is_active {
            egui::Color32::from_rgb(30, 34, 44)
        } else {
            BG_INNER_CARD
        };
        let border = if is_active { theme_col } else { STEEL_BORDER };

        egui::Frame::none()
            .fill(bg)
            .stroke(egui::Stroke::new(if is_active { 1.6 } else { 1.0_f32 }, border))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::symmetric(8.0, 6.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                // 列標題：槽位名稱 + 已投點數 + 稜鏡/逆像徽章
                ui.horizontal(|ui| {
                    let title = tree_def
                        .map(|t| t.name)
                        .unwrap_or_else(|| TalentBoard::slot_label(slot_idx));
                    let resp = ui.add(
                        egui::Label::new(
                            egui::RichText::new(title)
                                .font(scaled_font(ui, 12.0))
                                .strong()
                                .color(if is_active { EMBER_GOLD } else { TEXT_LIGHT }),
                        )
                        .sense(egui::Sense::click()),
                    );
                    if resp.clicked() {
                        state.active_slot = slot_idx;
                        state.placement_mode = PlacementMode::None;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{}點", spent))
                                .font(scaled_font(ui, 11.0))
                                .color(if spent > 0 { EMBER_GOLD } else { TEXT_MUTED }),
                        );
                        if has_prism {
                            ui.label(
                                egui::RichText::new("◆")
                                    .font(scaled_font(ui, 11.0))
                                    .color(ARCANE_CYAN),
                            );
                        } else if has_inv {
                            ui.label(
                                egui::RichText::new("[逆]")
                                    .font(scaled_font(ui, 10.5))
                                    .strong()
                                    .color(RARITY_LEGENDARY),
                            );
                        }
                    });
                });

                ui.add_space(4.0);

                // 91TOB 橫向圓槽連線：[神祇/進階圓槽] — [12點核心(僅主神)] — [24點核心]
                let row_h = 46.0;
                let row_w = ui.available_width();
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(row_w, row_h), egui::Sense::hover());
                let painter = ui.painter();
                let cy = rect.center().y;
                let r = 20.0;

                let slot_count = if slot_idx == 0 { 3 } else { 2 };
                let step_x = ((row_w - r * 2.0 - 12.0) / (slot_count as f32 - 1.0)).min(68.0);
                let c0 = egui::pos2(rect.left() + r + 6.0, cy);
                let c1 = egui::pos2(c0.x + step_x, cy);
                let c2 = egui::pos2(c0.x + step_x * 2.0, cy);

                // 連接線（對標 91TOB #3c3c3f）
                let line_end = if slot_idx == 0 { c2.x } else { c1.x };
                painter.line_segment(
                    [egui::pos2(c0.x, cy), egui::pos2(line_end, cy)],
                    egui::Stroke::new(3.0_f32, egui::Color32::from_rgb(60, 60, 63)),
                );

                // 圓槽 0：天賦盤圖示
                let tree_icon_url = tree_def.map(|t| t.icon_url);
                let clicked_tree = paint_circle_slot(
                    ui,
                    &ctx,
                    icons,
                    c0,
                    r,
                    tree_icon_url,
                    if tree_def.is_some() { theme_col } else { STEEL_BORDER },
                    if tree_def.is_some() { "" } else { "+" },
                    tree_def.map(|t| t.name).unwrap_or("點擊選擇天賦盤"),
                    egui::Id::new(("talent_left_tree", slot_idx)),
                );
                if clicked_tree {
                    state.active_slot = slot_idx;
                    state.placement_mode = PlacementMode::None;
                }

                // 核心槽繪製
                if slot_idx == 0 {
                    // 12 點核心槽
                    let unlocked12 = tree_def.is_some() && spent >= 12;
                    let core12 = slot.core_12_id.as_deref().and_then(find_core_talent);
                    let click12 = paint_circle_slot(
                        ui,
                        &ctx,
                        icons,
                        c1,
                        r,
                        core12.map(|c| c.icon_url),
                        if core12.is_some() {
                            EMBER_GOLD
                        } else if unlocked12 {
                            GREEN_UP
                        } else {
                            STEEL_BORDER
                        },
                        if unlocked12 { "+" } else { "12" },
                        core12
                            .map(|c| c.name)
                            .unwrap_or(if unlocked12 { "點擊選擇 12 點核心天賦" } else { "投入 12 點解鎖" }),
                        egui::Id::new(("talent_left_c12", slot_idx)),
                    );
                    if click12 {
                        state.active_slot = slot_idx;
                        if unlocked12 {
                            state.core_picker = Some((slot_idx, 12));
                        }
                    }

                    // 24 點核心槽
                    let unlocked24 = tree_def.is_some() && spent >= 24;
                    let core24 = slot.core_24_id.as_deref().and_then(find_core_talent);
                    let click24 = paint_circle_slot(
                        ui,
                        &ctx,
                        icons,
                        c2,
                        r,
                        core24.map(|c| c.icon_url),
                        if core24.is_some() {
                            EMBER_GOLD
                        } else if unlocked24 {
                            GREEN_UP
                        } else {
                            STEEL_BORDER
                        },
                        if unlocked24 { "+" } else { "24" },
                        core24
                            .map(|c| c.name)
                            .unwrap_or(if unlocked24 { "點擊選擇 24 點核心天賦" } else { "投入 24 點解鎖" }),
                        egui::Id::new(("talent_left_c24", slot_idx)),
                    );
                    if click24 {
                        state.active_slot = slot_idx;
                        if unlocked24 {
                            state.core_picker = Some((slot_idx, 24));
                        }
                    }
                } else {
                    // 副職 24 點核心槽
                    let unlocked24 = tree_def.is_some() && spent >= 24;
                    let core24 = slot.core_24_id.as_deref().and_then(find_core_talent);
                    let click24 = paint_circle_slot(
                        ui,
                        &ctx,
                        icons,
                        c1,
                        r,
                        core24.map(|c| c.icon_url),
                        if core24.is_some() {
                            EMBER_GOLD
                        } else if unlocked24 {
                            GREEN_UP
                        } else {
                            STEEL_BORDER
                        },
                        if unlocked24 { "+" } else { "24" },
                        core24
                            .map(|c| c.name)
                            .unwrap_or(if unlocked24 { "點擊選擇 24 點核心天賦" } else { "投入 24 點解鎖" }),
                        egui::Id::new(("talent_left_c24", slot_idx)),
                    );
                    if click24 {
                        state.active_slot = slot_idx;
                        if unlocked24 {
                            state.core_picker = Some((slot_idx, 24));
                        }
                    }
                }
            });

        ui.add_space(6.0);
    }

    // 底部總點數進度條與快捷操作
    ui.separator();
    ui.add_space(6.0);
    let ratio = (board.total_points_spent() as f32 / MAX_TOTAL_TALENT_POINTS as f32).clamp(0.0, 1.0);
    ui.add(
        egui::ProgressBar::new(ratio)
            .text(format!(
                "已投入 {} / {} 點",
                board.total_points_spent(),
                MAX_TOTAL_TALENT_POINTS
            ))
            .fill(EMBER_GOLD),
    );
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        if ui.button("◆ 稜鏡 / 逆像庫").clicked() {
            state.prism_modal_open = true;
            state.prism_tab = if board.prism_inventory.is_empty() && board.inverse_inventory.is_empty() {
                PrismWorkbenchTab::Creator
            } else {
                PrismWorkbenchTab::Inventory
            };
        }
        if ui
            .button(egui::RichText::new("清空全盤").color(RED_DOWN))
            .clicked()
        {
            for s in &mut board.slots {
                s.clear_points();
            }
            board.remove_prism();
            board.remove_inverse();
            state.placement_mode = PlacementMode::None;
            state.status_msg = Some(("已清空全部天賦點數與已安裝稜鏡/逆像".to_string(), false));
            changed = true;
        }
    });

    if let Some((ref msg, is_err)) = state.status_msg {
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(msg)
                .font(scaled_font(ui, 11.0))
                .color(if is_err { RED_DOWN } else { GREEN_UP }),
        );
    }

    changed
}

#[allow(clippy::too_many_arguments)]
fn paint_circle_slot(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    icons: &mut IconCache,
    center: egui::Pos2,
    radius: f32,
    icon_url: Option<&str>,
    border_color: egui::Color32,
    fallback_text: &str,
    tooltip: &str,
    id: egui::Id,
) -> bool {
    let rect = egui::Rect::from_center_size(center, egui::vec2(radius * 2.0, radius * 2.0));
    let resp = ui.interact(rect, id, egui::Sense::click());
    let hovered = resp.hovered();

    let painter = ui.painter();
    let fill = if hovered {
        egui::Color32::from_rgb(40, 42, 50)
    } else {
        egui::Color32::from_rgb(24, 24, 27)
    };
    painter.circle_filled(center, radius, fill);

    if let Some(url) = icon_url {
        if let Some(tex) = icons.get_or_request(ctx, url) {
            let icon_rect =
                egui::Rect::from_center_size(center, egui::vec2(radius * 1.58, radius * 1.58));
            paint_image_contain(painter, icon_rect, tex, egui::Color32::WHITE);
        }
    } else if !fallback_text.is_empty() {
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            fallback_text,
            crate::ui_widgets::scaled_font(ui, 13.0),
            if hovered { EMBER_GOLD } else { TEXT_MUTED },
        );
    }

    painter.circle_stroke(
        center,
        radius,
        egui::Stroke::new(if hovered { 2.2 } else { 1.6_f32 }, if hovered { EMBER_GOLD } else { border_color }),
    );

    if hovered && !tooltip.is_empty() {
        resp.on_hover_text(tooltip).clicked()
    } else {
        resp.clicked()
    }
}

fn show_right_workspace(
    ui: &mut egui::Ui,
    board: &mut TalentBoard,
    state: &mut TalentUiState,
    icons: &mut IconCache,
    inner_w: f32,
    inner_h: f32,
) -> bool {
    let slot_idx = state.active_slot;
    let tree_def = board.slots[slot_idx].tree_def();
    if let Some(tree) = tree_def {
        show_active_tree_editor(ui, board, state, icons, slot_idx, tree, inner_w, inner_h)
    } else {
        show_tree_picker(ui, board, state, icons, slot_idx, inner_w)
    }
}

/// 91TOB 風格：六神橫幅網格（槽位 0）與 24 進階職業選擇網格（槽位 1..=3）
fn show_tree_picker(
    ui: &mut egui::Ui,
    board: &mut TalentBoard,
    _state: &mut TalentUiState,
    icons: &mut IconCache,
    slot_idx: usize,
    inner_w: f32,
) -> bool {
    let mut changed = false;
    let ctx = ui.ctx().clone();

    ui.horizontal(|ui| {
        let heading = if slot_idx == 0 {
            "選擇主神天賦盤（六神）"
        } else {
            "選擇進階天賦盤（24 進階職業）"
        };
        ui.label(
            egui::RichText::new(heading)
                .font(scaled_font(ui, 16.0))
                .strong()
                .color(EMBER_GOLD),
        );
        ui.label(
            egui::RichText::new(format!("— {}", TalentBoard::slot_label(slot_idx)))
                .font(scaled_font(ui, 12.5))
                .color(TEXT_MUTED),
        );
    });
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(8.0);

    let gods: Vec<&'static TalentTreeDef> = god_talent_trees().collect();
    let avail_w = (inner_w - 14.0).max(320.0);
    let col_w = ((avail_w - 12.0) / 2.0).max(150.0);

    egui::ScrollArea::vertical()
        .id_salt(("talent_tree_picker_scroll", slot_idx))
        .show(ui, |ui| {
            for pair in gods.chunks(2) {
                ui.horizontal_top(|ui| {
                    for (ci, god) in pair.iter().enumerate() {
                        if ci > 0 {
                            ui.add_space(10.0);
                        }
                        ui.allocate_ui_with_layout(
                            egui::vec2(col_w, 10.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let theme = egui::Color32::from_rgb(
                                    god.theme_rgb.0,
                                    god.theme_rgb.1,
                                    god.theme_rgb.2,
                                );
                                egui::Frame::none()
                                    .fill(BG_INNER_CARD)
                                    .stroke(egui::Stroke::new(1.4_f32, theme.linear_multiply(0.75)))
                                    .rounding(egui::Rounding::same(6.0))
                                    .inner_margin(egui::Margin::same(10.0))
                                    .show(ui, |ui| {
                                        ui.set_width((col_w - 22.0).max(180.0));
                                        // 頂部神祇標題列
                                        ui.horizontal(|ui| {
                                            let (irec, _) = ui.allocate_exact_size(
                                                egui::vec2(42.0, 42.0),
                                                egui::Sense::hover(),
                                            );
                                            if let Some(tex) = icons.get_or_request(&ctx, god.icon_url) {
                                                paint_image_contain(ui.painter(), irec, tex, egui::Color32::WHITE);
                                            }
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    egui::RichText::new(god.name)
                                                        .font(scaled_font(ui, 15.0))
                                                        .strong()
                                                        .color(theme),
                                                );
                                                let sub_names: Vec<&str> = class_trees_for_god(god.slug)
                                                    .map(|c| c.name)
                                                    .collect();
                                                ui.label(
                                                    egui::RichText::new(sub_names.join(" · "))
                                                        .font(scaled_font(ui, 11.0))
                                                        .color(TEXT_MUTED),
                                                );
                                            });
                                            if slot_idx == 0 {
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if ui
                                                            .add(
                                                                egui::Button::new(
                                                                    egui::RichText::new("選擇此主神")
                                                                        .strong()
                                                                        .color(egui::Color32::BLACK),
                                                                )
                                                                .fill(theme),
                                                            )
                                                            .clicked()
                                                        {
                                                            board.select_tree(0, god.slug);
                                                            changed = true;
                                                        }
                                                    },
                                                );
                                            }
                                        });

                                        if slot_idx > 0 {
                                            ui.add_space(8.0);
                                            let classes: Vec<&'static TalentTreeDef> =
                                                class_trees_for_god(god.slug).collect();
                                            let btn_w = ((ui.available_width() - 8.0) / 2.0).max(80.0);
                                            for cpair in classes.chunks(2) {
                                                ui.horizontal(|ui| {
                                                    for ctree in cpair {
                                                        let already_used = (1..4).any(|s| {
                                                            s != slot_idx
                                                                && board.slots[s].tree_slug.as_deref()
                                                                    == Some(ctree.slug)
                                                        });
                                                        let resp = ui.add_enabled(
                                                            !already_used,
                                                            egui::Button::new(
                                                                egui::RichText::new(if already_used {
                                                                    format!("{} (已選)", ctree.name)
                                                                } else {
                                                                    ctree.name.to_string()
                                                                })
                                                                .font(scaled_font(ui, 12.0)),
                                                            )
                                                            .min_size(egui::vec2(btn_w, 30.0)),
                                                        );
                                                        if resp.clicked() {
                                                            board.select_tree(slot_idx, ctree.slug);
                                                            changed = true;
                                                        }
                                                    }
                                                });
                                                ui.add_space(4.0);
                                            }
                                        }
                                    });
                            },
                        );
                    }
                });
                ui.add_space(10.0);
            }
        });

    changed
}

/// 91TOB 風格：天賦盤頂部操作列 + 7×5 互動天賦樹畫布
fn show_active_tree_editor(
    ui: &mut egui::Ui,
    board: &mut TalentBoard,
    state: &mut TalentUiState,
    icons: &mut IconCache,
    slot_idx: usize,
    tree: &'static TalentTreeDef,
    inner_w: f32,
    inner_h: f32,
) -> bool {
    let mut changed = false;
    let ctx = ui.ctx().clone();
    let spent = board.slots[slot_idx].points_spent();
    let theme = egui::Color32::from_rgb(tree.theme_rgb.0, tree.theme_rgb.1, tree.theme_rgb.2);

    // ── 頂部資訊與操作條 ──
    let mut did_reselect = false;
    ui.horizontal(|ui| {
        // 核心天賦快捷槽（主神 12 & 24；副職 24）
        if slot_idx == 0 {
            let unlocked12 = spent >= 12;
            let c12 = board.slots[slot_idx].core_12_id.as_deref().and_then(find_core_talent);
            let label12 = match c12 {
                Some(c) => format!("★ 12點: {}", c.name),
                None if unlocked12 => "＋ 12點核心".to_string(),
                None => format!("12點核心 ({}/12)", spent),
            };
            if ui
                .add_enabled(
                    unlocked12,
                    egui::Button::new(
                        egui::RichText::new(label12)
                            .font(scaled_font(ui, 11.5))
                            .color(if c12.is_some() { EMBER_GOLD } else { TEXT_LIGHT }),
                    ),
                )
                .clicked()
            {
                state.core_picker = Some((slot_idx, 12));
            }
        }

        let unlocked24 = spent >= 24;
        let c24 = board.slots[slot_idx].core_24_id.as_deref().and_then(find_core_talent);
        let prism_override = board.placed_prism_in_slot(slot_idx).and_then(|(_, cfg)| {
            let base = find_prism_base_affix(&cfg.base_affix_id)?;
            if base.kind != "replacement_core_talent" {
                return None;
            }
            let (cname, ceff) = PrismConfig::replacement_core_info(&cfg.base_affix_id)?;
            Some((cname, ceff, cfg.keep_original_core_penalty))
        });
        let label24 = match (c24, prism_override) {
            (_, Some((cname, _, None))) => format!("★ 24點: [稜鏡覆蓋] {}", cname),
            (Some(c), Some((cname, _, Some(_)))) => format!("★ 24點: {} [+附加 {}]", c.name, cname),
            (None, Some((cname, _, Some(_)))) => format!("★ 24點: [+附加 {}]", cname),
            (Some(c), None) => format!("★ 24點: {}", c.name),
            (None, None) if unlocked24 => "＋ 24點核心".to_string(),
            (None, None) => format!("24點核心 ({}/24)", spent),
        };
        let mut resp24 = ui.add_enabled(
            unlocked24,
            egui::Button::new(
                egui::RichText::new(label24)
                    .font(scaled_font(ui, 11.5))
                    .color(if c24.is_some() || prism_override.is_some() { EMBER_GOLD } else { TEXT_LIGHT }),
            ),
        );
        if let Some((cname, ceff, pen)) = prism_override {
            let tip = match pen {
                Some(idx) => format!(
                    "【不替換附加】{}\n效果：{}\n代價：{}",
                    cname,
                    ceff,
                    PrismConfig::keep_original_penalty_text(idx)
                ),
                None => format!("【稜鏡覆蓋】{}\n效果：{}", cname, ceff),
            };
            resp24 = resp24.on_hover_text(tip);
        }
        if resp24.clicked() {
            state.core_picker = Some((slot_idx, 24));
        }

        ui.separator();

        ui.label(
            egui::RichText::new(format!("{}（{} 點）", tree.name, spent))
                .font(scaled_font(ui, 13.5))
                .strong()
                .color(theme),
        );
        ui.add_space(10.0);

        let reselect_btn = egui::Button::new(
            egui::RichText::new("重選")
                .font(scaled_font(ui, 11.5))
                .color(TEXT_LIGHT),
        )
        .fill(egui::Color32::from_rgb(38, 44, 58))
        .stroke(egui::Stroke::new(1.0_f32, BRONZE_BORDER))
        .min_size(egui::vec2(48.0, 24.0));
        if ui.add(reselect_btn).clicked() {
            board.slots[slot_idx].reset_tree();
            if board.placed_prism.as_ref().is_some_and(|p| p.slot_idx == slot_idx) {
                board.remove_prism();
            }
            if board.placed_inverse.as_ref().is_some_and(|p| p.slot_idx == slot_idx) {
                board.remove_inverse();
            }
            state.placement_mode = PlacementMode::None;
            did_reselect = true;
        }
        ui.add_space(6.0);
        let clear_btn = egui::Button::new(
            egui::RichText::new("清空")
                .font(scaled_font(ui, 11.5))
                .color(TEXT_LIGHT),
        )
        .fill(egui::Color32::from_rgb(48, 32, 34))
        .stroke(egui::Stroke::new(1.0_f32, BRONZE_BORDER))
        .min_size(egui::vec2(48.0, 24.0));
        if ui.add(clear_btn).clicked() {
            board.slots[slot_idx].clear_points();
            changed = true;
        }
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.checkbox(
            &mut state.show_node_labels,
            egui::RichText::new("顯示詞條").color(TEXT_LIGHT),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if slot_idx == 0 {
                ui.label(
                    egui::RichText::new("首個天賦板無法安裝稜鏡")
                        .font(scaled_font(ui, 11.0))
                        .color(TEXT_MUTED),
                );
            } else {
                let has_inv_items =
                    !board.prism_inventory.is_empty() || !board.inverse_inventory.is_empty();
                let btn_txt = if has_inv_items {
                    "◆ 安裝 / 管理稜鏡逆像"
                } else {
                    "◆ 建立稜鏡 / 逆像"
                };
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(btn_txt)
                                .font(scaled_font(ui, 12.0))
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .fill(ARCANE_BLUE),
                    )
                    .clicked()
                {
                    state.prism_modal_open = true;
                    state.prism_tab = if has_inv_items {
                        PrismWorkbenchTab::Inventory
                    } else {
                        PrismWorkbenchTab::Creator
                    };
                }
            }
        });
    });

    if did_reselect {
        return true;
    }

    // 若處於安裝模式，顯示綠色引導橫條
    if state.placement_mode != PlacementMode::None {
        ui.add_space(4.0);
        egui::Frame::none()
            .fill(egui::Color32::from_rgba_unmultiplied(22, 101, 52, 190))
            .stroke(egui::Stroke::new(1.2_f32, GREEN_UP))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::symmetric(8.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let hint = match &state.placement_mode {
                        PlacementMode::PlacingPrism(id) => {
                            let name = board
                                .find_prism(id)
                                .map(|p| p.display_name())
                                .unwrap_or_else(|| "異度稜鏡".to_string());
                            format!("正在安裝「{}」：點擊畫布上任一未加點綠色光環節點完成安裝（懸停預覽範圍）", name)
                        }
                        PlacementMode::PlacingInverse(_) => {
                            "正在安裝「逆像」：點擊外圈未加點綠色光環節點完成安裝（懸停預覽鏡像區）".to_string()
                        }
                        PlacementMode::None => String::new(),
                    };
                    ui.label(
                        egui::RichText::new(hint)
                            .font(scaled_font(ui, 12.0))
                            .strong()
                            .color(egui::Color32::from_rgb(220, 252, 231)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("取消安裝").clicked() {
                            state.placement_mode = PlacementMode::None;
                        }
                    });
                });
            });
    }

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    // ── 7×5 天賦樹互動畫布（嚴格鎖定在 inner_w × 剩餘高度內，零裁切、零溢出）──
    let top_used = (ui.cursor().top() - ui.min_rect().top()).max(36.0);
    let canvas_w = (inner_w - 2.0).max(340.0);
    let canvas_h = (inner_h - top_used - 4.0).max(300.0);
    let (canvas_rect, _) = ui.allocate_exact_size(egui::vec2(canvas_w, canvas_h), egui::Sense::hover());

    // 畫布深色底板
    let painter = ui.painter_at(canvas_rect);
    painter.rect_filled(
        canvas_rect,
        egui::Rounding::same(6.0),
        egui::Color32::from_rgb(16, 17, 22),
    );
    painter.rect_stroke(
        canvas_rect,
        egui::Rounding::same(6.0),
        egui::Stroke::new(1.0_f32, STEEL_BORDER),
    );

    let node_r = ((canvas_w / 16.0).min(canvas_h / 12.0)).clamp(15.0, 23.0);
    let pad_x = (node_r + 28.0).min(canvas_w * 0.09);
    let pad_top = if state.show_node_labels {
        40.0 + node_r
    } else {
        34.0 + node_r
    };
    let pad_bottom = if state.show_node_labels {
        node_r + 44.0
    } else {
        node_r + 26.0
    };
    let step_x = ((canvas_w - pad_x * 2.0) / (GRID_COLS as f32 - 1.0)).max(36.0);
    let step_y = ((canvas_h - pad_top - pad_bottom) / (GRID_ROWS as f32 - 1.0)).max(36.0);

    let cell_pos = |x: u8, y: u8| -> egui::Pos2 {
        egui::pos2(
            canvas_rect.left() + pad_x + (x as f32) * step_x,
            canvas_rect.top() + pad_top + (y as f32) * step_y,
        )
    };

    // 1. 欄位前置點數門檻標籤（0, 3, 6, 9, 12, 15, 18）
    for col in 0..GRID_COLS {
        let req = (col as u32) * 3;
        let met = spent >= req;
        let cx = canvas_rect.left() + pad_x + (col as f32) * step_x;
        painter.text(
            egui::pos2(cx, canvas_rect.top() + 14.0),
            egui::Align2::CENTER_CENTER,
            format!("{}點", req),
            crate::ui_widgets::scaled_font(ui, 11.0),
            if met { EMBER_GOLD } else { TEXT_MUTED },
        );
        // 淡淡的垂直參考線
        painter.line_segment(
            [
                egui::pos2(cx, canvas_rect.top() + 24.0),
                egui::pos2(cx, canvas_rect.bottom() - 10.0),
            ],
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(60, 62, 72, 45)),
        );
    }

    let nodes = board.resolved_nodes_for_slot(slot_idx);

    // 2. 繪製已安裝的異度稜鏡範圍框
    if let Some((placed, cfg)) = board.placed_prism_in_slot(slot_idx) {
        let cells = prism_area_cells(placed.x, placed.y, &cfg.area_affix_id);
        paint_area_box(&painter, canvas_rect, &cells, &cell_pos, step_x, step_y, GREEN_UP, "異度稜鏡範圍");
    }

    // 3. 繪製已安裝的逆像雙矩形框（來源區 + 鏡像映射區）
    if let Some((placed, _)) = board.placed_inverse_in_slot(slot_idx) {
        let src = area_3x3(placed.x, placed.y);
        let (rx, ry) = reflect_pos(placed.x, placed.y);
        let dst = area_3x3(rx, ry);
        paint_area_box(&painter, canvas_rect, &src, &cell_pos, step_x, step_y, GREEN_UP, "逆像來源區");
        paint_area_box(
            &painter,
            canvas_rect,
            &dst,
            &cell_pos,
            step_x,
            step_y,
            RARITY_LEGENDARY,
            "逆像鏡像區（無前置）",
        );
    }

    // 3.5 預先收集每個節點的互動狀態，以便即時（零延遲）高亮前置自動補滿連線與預覽點數
    let node_resps: Vec<egui::Response> = nodes
        .iter()
        .map(|node| {
            let center = cell_pos(node.x, node.y);
            let hit_rect =
                egui::Rect::from_center_size(center, egui::vec2(node_r * 2.3, node_r * 2.3));
            ui.interact(
                hit_rect,
                egui::Id::new(("talent_node", slot_idx, node.x, node.y, node.is_reflected)),
                egui::Sense::click(),
            )
        })
        .collect();

    let dealloc_warn = egui::Color32::from_rgb(251, 146, 60);
    let mut hover_preview_pts: std::collections::BTreeMap<(u8, u8, bool), u8> = Default::default();
    let mut hover_chain_edges: std::collections::BTreeSet<((u8, u8), (u8, u8))> = Default::default();
    let mut hovered_autofill_delta: Option<u32> = None;
    let mut hovered_alloc_err: Option<&'static str> = None;
    let mut hover_dealloc_pts: std::collections::BTreeMap<(u8, u8, bool), u8> = Default::default();
    let mut hover_dealloc_edges: std::collections::BTreeSet<((u8, u8), (u8, u8))> = Default::default();
    let mut hovered_cascade_dealloc_delta: Option<u32> = None;
    let mut hovered_dealloc_err: Option<&'static str> = None;

    if state.placement_mode == PlacementMode::None {
        if let Some((h_idx, _)) = node_resps.iter().enumerate().find(|(_, r)| r.hovered()) {
            let h_node = &nodes[h_idx];
            match board.plan_allocate_with_prereqs_in(
                slot_idx,
                &nodes,
                h_node.x,
                h_node.y,
                h_node.is_reflected,
            ) {
                Ok(plan) if plan.len() > 1 => {
                    let total_delta: u32 = plan.iter().map(|s| s.delta() as u32).sum();
                    hovered_autofill_delta = Some(total_delta);
                    for step in &plan {
                        hover_preview_pts.insert((step.x, step.y, step.is_reflected), step.to_points);
                    }
                    for node in &nodes {
                        if !node.is_reflected {
                            if let Some((px, py)) = node.prereq {
                                if hover_preview_pts.contains_key(&(node.x, node.y, false))
                                    && hover_preview_pts.contains_key(&(px, py, false))
                                {
                                    hover_chain_edges.insert(((px, py), (node.x, node.y)));
                                }
                            }
                        }
                    }
                }
                Ok(_) => {}
                Err(err) => {
                    hovered_alloc_err = Some(err);
                }
            }

            // 若目前懸停節點已投入點數，同步預覽右鍵退點（含連動退回相依連線節點）
            if board.node_points(slot_idx, h_node.x, h_node.y, h_node.is_reflected) > 0 {
                match board.plan_deallocate_with_dependents_in(
                    slot_idx,
                    &nodes,
                    h_node.x,
                    h_node.y,
                    h_node.is_reflected,
                ) {
                    Ok(dplan) if dplan.len() > 1 => {
                        let total_removed: u32 = dplan.iter().map(|s| s.removed() as u32).sum();
                        hovered_cascade_dealloc_delta = Some(total_removed);
                        if hover_preview_pts.is_empty() {
                            for step in &dplan {
                                hover_dealloc_pts
                                    .insert((step.x, step.y, step.is_reflected), step.to_points);
                            }
                            for node in &nodes {
                                if !node.is_reflected {
                                    if let Some((px, py)) = node.prereq {
                                        if hover_dealloc_pts.contains_key(&(node.x, node.y, false))
                                            && hover_dealloc_pts.contains_key(&(px, py, false))
                                        {
                                            hover_dealloc_edges
                                                .insert(((px, py), (node.x, node.y)));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(err) => {
                        hovered_dealloc_err = Some(err);
                    }
                }
            }
        }
    }

    // 4. 繪製前置連線（懸停可自動補滿的前置鏈時以綠色高亮；懸停將連動退點時以橘色警示高亮）
    for node in &nodes {
        if let Some((px, py)) = node.prereq {
            let p1 = cell_pos(px, py);
            let p2 = cell_pos(node.x, node.y);
            let a_pts = board.node_points(slot_idx, px, py, false);
            let a_max = nodes
                .iter()
                .find(|n| !n.is_reflected && n.x == px && n.y == py)
                .map(|n| n.effective_max_points)
                .unwrap_or(1);
            let b_pts = board.node_points(slot_idx, node.x, node.y, false);
            if hover_chain_edges.contains(&((px, py), (node.x, node.y))) {
                painter.line_segment(
                    [p1, p2],
                    egui::Stroke::new(6.0_f32, egui::Color32::from_rgba_unmultiplied(74, 222, 128, 70)),
                );
                painter.line_segment([p1, p2], egui::Stroke::new(3.2_f32, GREEN_UP));
            } else if hover_dealloc_edges.contains(&((px, py), (node.x, node.y))) {
                painter.line_segment(
                    [p1, p2],
                    egui::Stroke::new(6.0_f32, egui::Color32::from_rgba_unmultiplied(251, 146, 60, 70)),
                );
                painter.line_segment([p1, p2], egui::Stroke::new(3.2_f32, dealloc_warn));
            } else {
                let stroke = if a_pts >= a_max && b_pts > 0 {
                    egui::Stroke::new(3.0_f32, egui::Color32::from_rgb(203, 213, 225))
                } else if a_pts >= a_max {
                    egui::Stroke::new(2.4_f32, egui::Color32::from_rgb(130, 140, 155))
                } else {
                    egui::Stroke::new(2.2_f32, egui::Color32::from_rgb(60, 60, 63))
                };
                painter.line_segment([p1, p2], stroke);
            }
        }
    }

    // 5. 繪製每個節點與處理互動
    let query_lower = state.search_query.trim().to_lowercase();
    let mut hover_preview_cells: Option<(Vec<(u8, u8)>, Option<Vec<(u8, u8)>>)> = None;
    let mut action_alloc: Option<(u8, u8, bool)> = None;
    let mut action_dealloc: Option<(u8, u8, bool)> = None;
    let mut action_place_prism: Option<(String, u8, u8)> = None;
    let mut action_place_inv: Option<(String, u8, u8)> = None;
    let mut action_remove_prism = false;
    let mut action_remove_inv = false;

    for (node_idx, node) in nodes.iter().enumerate() {
        let center = cell_pos(node.x, node.y);
        let pts = board.node_points(slot_idx, node.x, node.y, node.is_reflected);
        let is_prism_here = !node.is_reflected
            && board
                .placed_prism
                .as_ref()
                .is_some_and(|p| p.slot_idx == slot_idx && p.x == node.x && p.y == node.y);
        let is_inv_here = !node.is_reflected
            && board
                .placed_inverse
                .as_ref()
                .is_some_and(|p| p.slot_idx == slot_idx && p.x == node.x && p.y == node.y);

        let can_alloc = board
            .plan_allocate_with_prereqs_in(slot_idx, &nodes, node.x, node.y, node.is_reflected)
            .is_ok();
        let preview_pts = hover_preview_pts
            .get(&(node.x, node.y, node.is_reflected))
            .copied();
        let dealloc_preview_pts = hover_dealloc_pts
            .get(&(node.x, node.y, node.is_reflected))
            .copied();
        let search_hit = !query_lower.is_empty()
            && (node.def.affix.to_lowercase().contains(&query_lower)
                || node.def.name.to_lowercase().contains(&query_lower)
                || node
                    .prism_bonus_affix
                    .as_deref()
                    .is_some_and(|b| b.to_lowercase().contains(&query_lower)));

        let can_place_here = match &state.placement_mode {
            PlacementMode::PlacingPrism(_) => {
                !node.is_reflected && board.can_place_prism(slot_idx, node.x, node.y).is_ok()
            }
            PlacementMode::PlacingInverse(_) => {
                !node.is_reflected && board.can_place_inverse(slot_idx, node.x, node.y).is_ok()
            }
            PlacementMode::None => false,
        };

        let resp = node_resps[node_idx].clone();
        let hovered = resp.hovered();

        // 安裝模式懸停範圍預覽
        if hovered && can_place_here {
            match &state.placement_mode {
                PlacementMode::PlacingPrism(pid) => {
                    if let Some(cfg) = board.find_prism(pid) {
                        hover_preview_cells = Some((
                            prism_area_cells(node.x, node.y, &cfg.area_affix_id),
                            None,
                        ));
                    }
                }
                PlacementMode::PlacingInverse(_) => {
                    let src = area_3x3(node.x, node.y);
                    let (rx, ry) = reflect_pos(node.x, node.y);
                    let dst = area_3x3(rx, ry);
                    hover_preview_cells = Some((src, Some(dst)));
                }
                PlacementMode::None => {}
            }
        }

        // 點擊事件
        if resp.clicked() {
            match &state.placement_mode {
                PlacementMode::PlacingPrism(pid) if can_place_here => {
                    action_place_prism = Some((pid.clone(), node.x, node.y));
                }
                PlacementMode::PlacingInverse(iid) if can_place_here => {
                    action_place_inv = Some((iid.clone(), node.x, node.y));
                }
                PlacementMode::None => {
                    action_alloc = Some((node.x, node.y, node.is_reflected));
                }
                _ => {}
            }
        }
        if resp.secondary_clicked() {
            if is_prism_here {
                action_remove_prism = true;
            } else if is_inv_here {
                action_remove_inv = true;
            } else if state.placement_mode == PlacementMode::None {
                action_dealloc = Some((node.x, node.y, node.is_reflected));
            }
        }

        // 決定節點尺寸（中型/傳奇中型略大於小型）
        let draw_r = match node.def.kind {
            TalentNodeKind::Micro => node_r * 0.88,
            TalentNodeKind::Medium => node_r * 1.0,
            TalentNodeKind::Legendary => node_r * 1.12,
        };

        // 繪製底色與邊框（懸停前置自動補滿預覽時以綠色高亮）
        let (fill, stroke_col, stroke_w) = if is_prism_here {
            (egui::Color32::from_rgb(17, 37, 60), ARCANE_CYAN, 2.6)
        } else if is_inv_here {
            (egui::Color32::from_rgb(48, 26, 66), RARITY_LEGENDARY, 2.6)
        } else if preview_pts.is_some() {
            (egui::Color32::from_rgb(36, 114, 62), GREEN_UP, 2.6)
        } else if dealloc_preview_pts.is_some() {
            (egui::Color32::from_rgb(122, 54, 28), dealloc_warn, 2.6)
        } else if pts > 0 {
            (
                egui::Color32::from_rgb(235, 238, 244),
                if node.is_reflected { RARITY_LEGENDARY } else { EMBER_GOLD },
                2.5,
            )
        } else if can_place_here {
            (egui::Color32::from_rgb(22, 54, 38), GREEN_UP, 2.4)
        } else if can_alloc {
            (
                egui::Color32::from_rgb(42, 43, 49),
                if node.is_reflected {
                    RARITY_LEGENDARY
                } else {
                    egui::Color32::from_rgb(110, 114, 126)
                },
                1.8,
            )
        } else {
            (
                egui::Color32::from_rgb(28, 28, 32),
                egui::Color32::from_rgb(64, 64, 70),
                1.4_f32,
            )
        };

        // 搜尋命中／前置自動補滿預覽／連動退點警示預覽／懸停發光外環
        if search_hit {
            painter.circle_stroke(center, draw_r + 5.0, egui::Stroke::new(2.5_f32, EMBER_GOLD));
        } else if preview_pts.is_some() {
            painter.circle_stroke(
                center,
                draw_r + 4.5,
                egui::Stroke::new(4.0_f32, egui::Color32::from_rgba_unmultiplied(74, 222, 128, 85)),
            );
            painter.circle_stroke(center, draw_r + 3.0, egui::Stroke::new(2.0_f32, GREEN_UP));
        } else if dealloc_preview_pts.is_some() {
            painter.circle_stroke(
                center,
                draw_r + 4.5,
                egui::Stroke::new(4.0_f32, egui::Color32::from_rgba_unmultiplied(251, 146, 60, 85)),
            );
            painter.circle_stroke(center, draw_r + 3.0, egui::Stroke::new(2.0_f32, dealloc_warn));
        } else if hovered {
            painter.circle_stroke(center, draw_r + 4.0, egui::Stroke::new(2.0_f32, GREEN_UP));
        }

        painter.circle_filled(center, draw_r, fill);

        // 節點圖示（稜鏡 / 逆像 / 天賦真實圖示）
        let icon_url = if is_prism_here {
            board
                .placed_prism_in_slot(slot_idx)
                .map(|(_, c)| c.icon_url())
                .unwrap_or(PRISM_CATEGORY_ICON_URL)
        } else if is_inv_here {
            INVERSE_IMAGE_ICON_URL
        } else {
            node.def.icon_url
        };
        if let Some(tex) = icons.get_or_request(&ctx, icon_url) {
            let tint = if is_prism_here || is_inv_here || preview_pts.is_some() || dealloc_preview_pts.is_some() {
                egui::Color32::WHITE
            } else if pts > 0 {
                // 已點亮節點在淺白底色上以深色顯示清晰剪影
                egui::Color32::from_rgb(24, 24, 28)
            } else if can_alloc || can_place_here {
                egui::Color32::from_rgb(220, 224, 232)
            } else {
                egui::Color32::from_rgba_unmultiplied(150, 154, 166, 150)
            };
            let irec = egui::Rect::from_center_size(
                center,
                egui::vec2(draw_r * 1.48, draw_r * 1.48),
            );
            paint_image_contain(&painter, irec, tex, tint);
        }

        painter.circle_stroke(center, draw_r, egui::Stroke::new(stroke_w, stroke_col));

        // 稜鏡範圍加成小鑽石標記 / 逆像「鏡」角標
        if node.prism_bonus_affix.is_some() {
            let badge = egui::pos2(center.x + draw_r * 0.72, center.y - draw_r * 0.72);
            painter.circle_filled(badge, 6.0, ARCANE_CYAN);
        } else if node.is_reflected {
            let badge = egui::pos2(center.x + draw_r * 0.72, center.y - draw_r * 0.72);
            painter.circle_filled(badge, 7.5, RARITY_LEGENDARY);
            painter.text(
                badge,
                egui::Align2::CENTER_CENTER,
                "鏡",
                crate::ui_widgets::scaled_font(ui, 9.0),
                egui::Color32::WHITE,
            );
        }

        // 底部點數標籤藥丸框（如 0/3、3/3；自動補滿預覽以綠色高亮，連動退點預覽以橘色高亮）
        if !is_prism_here && !is_inv_here {
            let shown_pts = preview_pts.or(dealloc_preview_pts).unwrap_or(pts);
            let pill_center = egui::pos2(center.x, center.y + draw_r + 6.0);
            let pill_rect = egui::Rect::from_center_size(pill_center, egui::vec2(34.0, 15.0));
            painter.rect_filled(
                pill_rect,
                egui::Rounding::same(6.0),
                if preview_pts.is_some() {
                    egui::Color32::from_rgb(18, 42, 28)
                } else if dealloc_preview_pts.is_some() {
                    egui::Color32::from_rgb(56, 26, 16)
                } else {
                    egui::Color32::from_rgb(18, 20, 26)
                },
            );
            painter.rect_stroke(
                pill_rect,
                egui::Rounding::same(6.0),
                egui::Stroke::new(
                    if preview_pts.is_some() || dealloc_preview_pts.is_some() {
                        1.3_f32
                    } else {
                        1.0_f32
                    },
                    if preview_pts.is_some() {
                        GREEN_UP
                    } else if dealloc_preview_pts.is_some() {
                        dealloc_warn
                    } else if pts > 0 {
                        EMBER_GOLD
                    } else {
                        STEEL_BORDER
                    },
                ),
            );
            painter.text(
                pill_center,
                egui::Align2::CENTER_CENTER,
                format!("{}/{}", shown_pts, node.effective_max_points),
                crate::ui_widgets::scaled_font(ui, 10.5),
                if preview_pts.is_some() {
                    GREEN_UP
                } else if dealloc_preview_pts.is_some() {
                    dealloc_warn
                } else if pts > 0 {
                    EMBER_GOLD
                } else {
                    TEXT_LIGHT
                },
            );
        } else {
            let pill_center = egui::pos2(center.x, center.y + draw_r + 6.0);
            let tag = if is_prism_here { "稜鏡" } else { "逆像" };
            let pill_rect = egui::Rect::from_center_size(pill_center, egui::vec2(36.0, 15.0));
            painter.rect_filled(
                pill_rect,
                egui::Rounding::same(6.0),
                if is_prism_here { ARCANE_BLUE } else { RARITY_LEGENDARY },
            );
            painter.text(
                pill_center,
                egui::Align2::CENTER_CENTER,
                tag,
                crate::ui_widgets::scaled_font(ui, 10.0),
                egui::Color32::WHITE,
            );
        }

        // 可選簡短詞條文字（開啟「顯示詞條」時；逆像節點直接顯示倍率修正後數值）
        if state.show_node_labels && !is_prism_here && !is_inv_here {
            let (display_line, label_color) = if let Some(pct) = node.reflected_effect_pct {
                let mult = ((100.0 + pct as f64) / 100.0).max(0.0);
                if mult <= 1e-6 {
                    ("失效 (0%)".to_string(), egui::Color32::from_rgb(248, 113, 113))
                } else {
                    let scaled = crate::talents::scale_affix_numbers(node.def.affix, mult);
                    let first_line = scaled.lines().next().unwrap_or("");
                    let col = if pct > 0 {
                        GREEN_UP
                    } else if pct < 0 {
                        egui::Color32::from_rgb(251, 146, 60)
                    } else if pts > 0 {
                        TEXT_LIGHT
                    } else {
                        TEXT_MUTED
                    };
                    (first_line.chars().take(11).collect(), col)
                }
            } else {
                let first_line = node.def.affix.lines().next().unwrap_or("");
                (
                    first_line.chars().take(11).collect(),
                    if pts > 0 { TEXT_LIGHT } else { TEXT_MUTED },
                )
            };
            painter.text(
                egui::pos2(center.x, center.y + draw_r + 21.0),
                egui::Align2::CENTER_CENTER,
                display_line,
                crate::ui_widgets::scaled_font(ui, 9.5),
                label_color,
            );
        }

        // 懸停 Tooltip
        if hovered {
            resp.on_hover_ui(|ui| {
                ui.set_max_width(300.0);
                if is_prism_here {
                    if let Some((_, cfg)) = board.placed_prism_in_slot(slot_idx) {
                        ui.label(
                            egui::RichText::new(cfg.display_name())
                                .strong()
                                .color(ARCANE_CYAN),
                        );
                        if let Some(base) = find_prism_base_affix(&cfg.base_affix_id) {
                            ui.label(egui::RichText::new(base.text).color(TEXT_LIGHT));
                        }
                        if let Some(area) = find_prism_area_affix(&cfg.area_affix_id) {
                            ui.label(egui::RichText::new(area.text).color(GREEN_UP));
                        }
                        if let Some(rare) = find_prism_gauge_affix(&cfg.rare_gauge_affix_id) {
                            ui.label(egui::RichText::new(rare.text).color(RARITY_RARE));
                        }
                        if let Some(leg) = cfg
                            .legendary_gauge_affix_id
                            .as_deref()
                            .and_then(find_prism_gauge_affix)
                        {
                            ui.label(egui::RichText::new(leg.text).color(RARITY_LEGENDARY));
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("右鍵點擊卸載此異度稜鏡").color(TEXT_MUTED).small());
                    }
                } else if is_inv_here {
                    if let Some((_, cfg)) = board.placed_inverse_in_slot(slot_idx) {
                        ui.label(
                            egui::RichText::new("逆像（已安裝）")
                                .strong()
                                .color(RARITY_LEGENDARY),
                        );
                        ui.label("將範圍內所有天賦鏡像映射至對稱區域，映射區無前置需求");
                        ui.label(format!("小型天賦效果：{:+}%", cfg.micro_effect_pct));
                        ui.label(format!("中型天賦效果：{:+}%", cfg.medium_effect_pct));
                        ui.label(format!("傳奇中型天賦效果：{:+}%", cfg.legendary_effect_pct));
                        ui.separator();
                        ui.label(egui::RichText::new("右鍵點擊卸載此逆像").color(TEXT_MUTED).small());
                    }
                } else {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(node.def.kind.label_zh())
                                .strong()
                                .color(EMBER_GOLD),
                        );
                        if node.is_reflected {
                            ui.label(
                                egui::RichText::new("[逆像鏡像·無前置]")
                                    .color(RARITY_LEGENDARY)
                                    .strong(),
                            );
                        }
                    });
                    ui.label(
                        egui::RichText::new(format!(
                            "已分配：{} / {}（欄位需求 {} 點）",
                            pts,
                            node.effective_max_points,
                            if node.is_reflected { 0 } else { (node.x as u32) * 3 }
                        ))
                        .color(TEXT_MUTED)
                        .small(),
                    );
                    ui.separator();
                    if let Some(pct) = node.reflected_effect_pct {
                        let mult = ((100.0 + pct as f64) / 100.0).max(0.0);
                        ui.label(
                            egui::RichText::new(format!("原始每點：{}", node.def.affix))
                                .color(TEXT_MUTED)
                                .small(),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "逆像倍率修正：{:+}%（實際倍率 {:.0}%）",
                                pct,
                                mult * 100.0
                            ))
                            .color(RARITY_LEGENDARY)
                            .strong(),
                        );
                        if mult <= 1e-6 {
                            ui.label(
                                egui::RichText::new("逆像後每點效果：無效（0%）")
                                    .color(egui::Color32::from_rgb(248, 113, 113))
                                    .strong(),
                            );
                        } else {
                            let scaled_per_pt =
                                crate::talents::scale_affix_numbers(node.def.affix, mult);
                            let eff_col = if pct > 0 {
                                GREEN_UP
                            } else if pct < 0 {
                                egui::Color32::from_rgb(251, 146, 60)
                            } else {
                                TEXT_LIGHT
                            };
                            ui.label(
                                egui::RichText::new(format!("逆像後每點效果：\n{}", scaled_per_pt))
                                    .color(eff_col)
                                    .strong(),
                            );
                            if pts >= 1 {
                                let scaled_total = crate::talents::scale_affix_numbers(
                                    node.def.affix,
                                    (pts as f64) * mult,
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "目前 {} 點累計效果：\n{}",
                                        pts, scaled_total
                                    ))
                                    .color(EMBER_GOLD)
                                    .strong(),
                                );
                            }
                        }
                    } else {
                        ui.label(egui::RichText::new(node.def.affix).color(TEXT_LIGHT));
                        if pts >= 2 {
                            let scaled_total =
                                crate::talents::scale_affix_numbers(node.def.affix, pts as f64);
                            ui.label(
                                egui::RichText::new(format!(
                                    "目前 {} 點累計效果：\n{}",
                                    pts, scaled_total
                                ))
                                .color(GREEN_UP)
                                .small(),
                            );
                        }
                    }
                    if let Some(ref bonus) = node.prism_bonus_affix {
                        ui.label(
                            egui::RichText::new(format!("稜鏡範圍附加：{}", bonus))
                                .color(ARCANE_CYAN),
                        );
                    }
                    if let Some(delta) = hovered_autofill_delta {
                        ui.label(
                            egui::RichText::new(format!("左鍵將自動補滿前置連線（共投入 +{} 點）", delta))
                                .color(GREEN_UP)
                                .small()
                                .strong(),
                        );
                    } else if let Some(err_msg) = hovered_alloc_err {
                        if pts < node.effective_max_points {
                            ui.label(
                                egui::RichText::new(format!("無法加點：{}", err_msg))
                                    .color(dealloc_warn)
                                    .small(),
                            );
                        }
                    }
                    if let Some(removed) = hovered_cascade_dealloc_delta {
                        ui.label(
                            egui::RichText::new(format!("右鍵將連動退回相依連線節點（共退回 -{} 點）", removed))
                                .color(dealloc_warn)
                                .small()
                                .strong(),
                        );
                    } else if let Some(err_msg) = hovered_dealloc_err {
                        if pts > 0 {
                            ui.label(
                                egui::RichText::new(format!("無法退點：{}", err_msg))
                                    .color(TEXT_MUTED)
                                    .small(),
                            );
                        }
                    }
                    ui.separator();
                    ui.label(
                        egui::RichText::new("左鍵加點 · 右鍵退點")
                            .color(TEXT_MUTED)
                            .small(),
                    );
                }
            });
        }
    }

    // 6. 若在安裝模式有懸停預覽，補畫預覽矩形框
    if let Some((cells, second)) = hover_preview_cells {
        paint_area_box(&painter, canvas_rect, &cells, &cell_pos, step_x, step_y, GREEN_UP, "預覽範圍");
        if let Some(dst) = second {
            paint_area_box(&painter, canvas_rect, &dst, &cell_pos, step_x, step_y, RARITY_LEGENDARY, "鏡像區預覽");
        }
    }

    // 執行延遲狀態變更（左鍵支援自動補滿前置連線；右鍵支援連動退回相依連線節點）
    if let Some((x, y, is_ref)) = action_alloc {
        if board.allocate_node_with_prereqs(slot_idx, x, y, is_ref).is_ok() {
            state.status_msg = None;
            changed = true;
        }
    }
    if let Some((x, y, is_ref)) = action_dealloc {
        if board.deallocate_node_with_dependents(slot_idx, x, y, is_ref).is_ok() {
            state.status_msg = None;
            changed = true;
        }
    }
    if let Some((pid, x, y)) = action_place_prism {
        match board.place_prism(slot_idx, pid, x, y) {
            Ok(()) => {
                state.placement_mode = PlacementMode::None;
                state.status_msg = Some(("已安裝異度稜鏡（右鍵稜鏡節點可卸載）".to_string(), false));
                changed = true;
            }
            Err(e) => {
                state.status_msg = Some((e.to_string(), true));
            }
        }
    }
    if let Some((iid, x, y)) = action_place_inv {
        match board.place_inverse(slot_idx, iid, x, y) {
            Ok(()) => {
                state.placement_mode = PlacementMode::None;
                state.status_msg = Some(("已安裝逆像並生成無前置鏡像區（右鍵逆像節點可卸載）".to_string(), false));
                changed = true;
            }
            Err(e) => {
                state.status_msg = Some((e.to_string(), true));
            }
        }
    }
    if action_remove_prism {
        board.remove_prism();
        state.status_msg = Some(("異度稜鏡已卸載".to_string(), false));
        changed = true;
    }
    if action_remove_inv {
        board.remove_inverse();
        state.status_msg = Some(("逆像已卸載".to_string(), false));
        changed = true;
    }

    changed
}

#[allow(clippy::too_many_arguments)]
fn paint_area_box(
    painter: &egui::Painter,
    canvas_rect: egui::Rect,
    cells: &[(u8, u8)],
    cell_pos: &impl Fn(u8, u8) -> egui::Pos2,
    step_x: f32,
    step_y: f32,
    color: egui::Color32,
    label: &str,
) {
    if cells.is_empty() {
        return;
    }
    let min_x = cells.iter().map(|c| c.0).min().unwrap_or(0);
    let max_x = cells.iter().map(|c| c.0).max().unwrap_or(0);
    let min_y = cells.iter().map(|c| c.1).min().unwrap_or(0);
    let max_y = cells.iter().map(|c| c.1).max().unwrap_or(0);
    let tl = cell_pos(min_x, min_y);
    let br = cell_pos(max_x, max_y);
    let pad_x = step_x * 0.42;
    let pad_y = step_y * 0.42;
    let bounds = canvas_rect.shrink(3.0);
    let rect = egui::Rect::from_min_max(
        egui::pos2((tl.x - pad_x).max(bounds.left()), (tl.y - pad_y).max(bounds.top() + 20.0)),
        egui::pos2((br.x + pad_x).min(bounds.right()), (br.y + pad_y).min(bounds.bottom())),
    );
    painter.rect_filled(
        rect,
        egui::Rounding::same(6.0),
        egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26),
    );
    painter.rect_stroke(
        rect,
        egui::Rounding::same(6.0),
        egui::Stroke::new(2.0_f32, color));
    let font_id =
        egui::FontId::proportional(10.0 * crate::ui_widgets::ctx_font_scale(painter.ctx()));
    let galley = painter.layout_no_wrap(label.to_string(), font_id.clone(), color);
    let pill_w = galley.size().x + 12.0;
    let pill_h = galley.size().y + 4.0;
    let pill_rect = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + pill_h * 0.5 + 3.0),
        egui::vec2(pill_w, pill_h),
    );
    painter.rect_filled(
        pill_rect,
        egui::Rounding::same(3.0),
        egui::Color32::from_rgba_unmultiplied(12, 14, 20, 215),
    );
    painter.text(
        pill_rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font_id,
        color,
    );
}

/// 核心天賦選擇彈窗（12 點 / 24 點）
fn show_core_talent_modal(
    ctx: &egui::Context,
    board: &mut TalentBoard,
    state: &mut TalentUiState,
    icons: &mut IconCache,
    slot_idx: usize,
    slot_pts: u8,
) -> bool {
    let mut changed = false;
    let Some(tree) = board.slots[slot_idx].tree_def() else {
        state.core_picker = None;
        return false;
    };

    let screen = ctx.screen_rect();
    let win_w = 620.0f32.min(screen.width() - 40.0).max(380.0);
    let win_h = 520.0f32.min(screen.height() - 60.0).max(320.0);

    let mut open = true;
    egui::Window::new(format!("選擇 {} 點核心天賦 — {}", slot_pts, tree.name))
        .id(egui::Id::new("talent_core_picker_modal"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .fixed_size(egui::vec2(win_w, win_h))
        .show(ctx, |ui| {
            let current_id = if slot_pts == 12 {
                board.slots[slot_idx].core_12_id.clone()
            } else {
                board.slots[slot_idx].core_24_id.clone()
            };

            let options: Vec<_> = core_talents_for(tree.slug, slot_pts).collect();
            ui.label(
                egui::RichText::new(format!(
                    "共 {} 項可選核心天賦（點擊右側按鈕裝備，可上下捲動瀏覽）",
                    options.len()
                ))
                .font(scaled_font(ui, 12.0))
                .color(TEXT_MUTED),
            );
            ui.add_space(6.0);

            let bottom_reserve = if current_id.is_some() { 42.0 } else { 8.0 };
            let scroll_h = (ui.available_height() - bottom_reserve).max(160.0);

            egui::ScrollArea::vertical()
                .id_salt(("talent_core_picker_scroll", slot_idx, slot_pts))
                .max_height(scroll_h)
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(ui, |ui| {
                    let card_w = (ui.available_width() - 12.0).max(240.0);
                    for core in &options {
                        let selected = current_id.as_deref() == Some(core.data_id);
                        egui::Frame::none()
                            .fill(if selected {
                                egui::Color32::from_rgb(42, 36, 22)
                            } else {
                                BG_INNER_CARD
                            })
                            .stroke(egui::Stroke::new(
                                if selected { 1.8 } else { 1.0_f32 },
                                if selected { EMBER_GOLD } else { STEEL_BORDER },
                            ))
                            .rounding(egui::Rounding::same(6.0))
                            .inner_margin(egui::Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.set_width((card_w - 20.0).max(200.0));
                                ui.horizontal_top(|ui| {
                                    let (irec, _) = ui.allocate_exact_size(
                                        egui::vec2(48.0, 48.0),
                                        egui::Sense::hover(),
                                    );
                                    if let Some(tex) = icons.get_or_request(ctx, core.icon_url) {
                                        paint_image_contain(
                                            ui.painter(),
                                            irec,
                                            tex,
                                            egui::Color32::WHITE,
                                        );
                                    }
                                    ui.add_space(8.0);
                                    let btn_w = 72.0;
                                    let text_w = (ui.available_width() - btn_w - 10.0).max(160.0);
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(text_w, 0.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_width(text_w);
                                            ui.label(
                                                egui::RichText::new(core.name)
                                                    .font(scaled_font(ui, 14.0))
                                                    .strong()
                                                    .color(EMBER_GOLD),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(core.effect)
                                                        .font(scaled_font(ui, 12.0))
                                                        .color(TEXT_LIGHT),
                                                )
                                                .wrap(),
                                            );
                                        },
                                    );
                                    ui.add_space(6.0);
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(btn_w, 32.0),
                                        egui::Layout::top_down(egui::Align::Center),
                                        |ui| {
                                            let btn_lbl = if selected { "已裝備" } else { "選擇" };
                                            let btn = egui::Button::new(
                                                egui::RichText::new(btn_lbl)
                                                    .font(scaled_font(ui, 12.0))
                                                    .strong()
                                                    .color(if selected {
                                                        egui::Color32::BLACK
                                                    } else {
                                                        TEXT_LIGHT
                                                    }),
                                            )
                                            .fill(if selected { EMBER_GOLD } else { STEEL_DARK });
                                            if ui.add_sized(egui::vec2(btn_w - 4.0, 28.0), btn).clicked()
                                            {
                                                if slot_pts == 12 {
                                                    board.slots[slot_idx].core_12_id =
                                                        Some(core.data_id.to_string());
                                                } else {
                                                    board.slots[slot_idx].core_24_id =
                                                        Some(core.data_id.to_string());
                                                }
                                                state.core_picker = None;
                                                changed = true;
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(6.0);
                    }
                });

            if current_id.is_some() {
                ui.separator();
                if ui.button("卸下目前核心天賦").clicked() {
                    if slot_pts == 12 {
                        board.slots[slot_idx].core_12_id = None;
                    } else {
                        board.slots[slot_idx].core_24_id = None;
                    }
                    state.core_picker = None;
                    changed = true;
                }
            }
        });

    if !open {
        state.core_picker = None;
    }
    changed
}

/// 91TOB 風格：稜鏡 / 逆像建立與庫存工作台彈窗
fn show_prism_workbench_modal(
    ctx: &egui::Context,
    board: &mut TalentBoard,
    state: &mut TalentUiState,
    icons: &mut IconCache,
) -> bool {
    let mut changed = false;
    let screen = ctx.screen_rect();
    let win_w = 820.0f32.min(screen.width() - 40.0).max(560.0);
    let win_h = 580.0f32.min(screen.height() - 60.0).max(400.0);

    let mut open = true;
    egui::Window::new("◆ 異度稜鏡 / 逆像工作台")
        .id(egui::Id::new("talent_prism_workbench_modal"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .fixed_size(egui::vec2(win_w, win_h))
        .show(ctx, |ui| {
            // 頂部 Tab 列
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(
                        state.prism_tab == PrismWorkbenchTab::Creator,
                        egui::RichText::new("＋ 建立 / 編輯").strong(),
                    )
                    .clicked()
                {
                    state.prism_tab = PrismWorkbenchTab::Creator;
                }
                if ui
                    .selectable_label(
                        state.prism_tab == PrismWorkbenchTab::Inventory,
                        egui::RichText::new(format!(
                            "◆ 稜鏡與逆像庫存 ({})",
                            board.prism_inventory.len() + board.inverse_inventory.len()
                        ))
                        .strong(),
                    )
                    .clicked()
                {
                    state.prism_tab = PrismWorkbenchTab::Inventory;
                }
            });
            ui.separator();
            ui.add_space(6.0);

            match state.prism_tab {
                PrismWorkbenchTab::Creator => {
                    changed |= show_prism_creator_tab(ctx, ui, board, state, icons);
                }
                PrismWorkbenchTab::Inventory => {
                    changed |= show_prism_inventory_tab(ctx, ui, board, state, icons);
                }
            }
        });

    if !open {
        state.prism_modal_open = false;
    }
    changed
}

fn show_prism_creator_tab(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    board: &mut TalentBoard,
    state: &mut TalentUiState,
    icons: &mut IconCache,
) -> bool {
    let mut changed = false;
    let avail = ui.available_size();
    let left_w = (avail.x * 0.62).max(320.0);
    let right_w = (avail.x - left_w - 12.0).max(200.0);

    ui.horizontal_top(|ui| {
        // 左側：類別切換 + 表單
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, avail.y - 8.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                // 類別切換大按鈕：異度稜鏡 vs 逆像
                ui.horizontal(|ui| {
                    let bw = ((left_w - 12.0) / 2.0).max(120.0);
                    let p_sel = state.create_kind == PrismCreateKind::EtherealPrism;
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("◆ 異度稜鏡")
                                    .strong()
                                    .color(if p_sel { ARCANE_CYAN } else { TEXT_LIGHT }),
                            )
                            .fill(if p_sel {
                                egui::Color32::from_rgb(17, 37, 60)
                            } else {
                                BG_INNER_CARD
                            })
                            .min_size(egui::vec2(bw, 34.0)),
                        )
                        .clicked()
                    {
                        state.create_kind = PrismCreateKind::EtherealPrism;
                    }
                    let i_sel = state.create_kind == PrismCreateKind::InverseImage;
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("★ 逆像 (Inverse Image)")
                                    .strong()
                                    .color(if i_sel { RARITY_LEGENDARY } else { TEXT_LIGHT }),
                            )
                            .fill(if i_sel {
                                egui::Color32::from_rgb(48, 26, 66)
                            } else {
                                BG_INNER_CARD
                            })
                            .min_size(egui::vec2(bw, 34.0)),
                        )
                        .clicked()
                    {
                        state.create_kind = PrismCreateKind::InverseImage;
                    }
                });

                ui.add_space(8.0);

                egui::ScrollArea::vertical()
                    .id_salt("prism_creator_form_scroll")
                    .max_height((avail.y - 60.0).max(260.0))
                    .show(ui, |ui| {
                        match state.create_kind {
                            PrismCreateKind::EtherealPrism => {
                                show_ethereal_prism_form(ui, state);
                            }
                            PrismCreateKind::InverseImage => {
                                show_inverse_image_form(ui, state);
                            }
                        }
                    });
            },
        );

        ui.add_space(10.0);

        // 右側：即時預覽卡 + 建立按鈕
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, avail.y - 8.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::Frame::none()
                    .fill(BG_INNER_CARD)
                    .stroke(egui::Stroke::new(
                        1.2_f32,
                        if state.create_kind == PrismCreateKind::InverseImage {
                            RARITY_LEGENDARY
                        } else {
                            ARCANE_CYAN
                        },
                    ))
                    .rounding(egui::Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_width((right_w - 24.0).max(170.0));
                        match state.create_kind {
                            PrismCreateKind::EtherealPrism => {
                                let p = &state.draft_prism;
                                ui.horizontal(|ui| {
                                    let (irec, _) = ui.allocate_exact_size(
                                        egui::vec2(44.0, 44.0),
                                        egui::Sense::hover(),
                                    );
                                    if let Some(tex) = icons.get_or_request(ctx, p.icon_url()) {
                                        paint_image_contain(ui.painter(), irec, tex, egui::Color32::WHITE);
                                    }
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new(p.display_name())
                                                .font(scaled_font(ui, 14.0))
                                                .strong()
                                                .color(if p.rarity == PrismRarity::Legendary {
                                                    RARITY_LEGENDARY
                                                } else {
                                                    ARCANE_CYAN
                                                }),
                                        );
                                        ui.label(
                                            egui::RichText::new(if p.rarity == PrismRarity::Legendary {
                                                "傳奇稜鏡"
                                            } else {
                                                "稀有稜鏡"
                                            })
                                            .small()
                                            .color(TEXT_MUTED),
                                        );
                                    });
                                });
                                ui.separator();
                                if let Some(base) = find_prism_base_affix(&p.base_affix_id) {
                                    ui.label(egui::RichText::new(base.text).color(TEXT_LIGHT));
                                    ui.add_space(4.0);
                                }
                                if let Some(area) = find_prism_area_affix(&p.area_affix_id) {
                                    ui.label(egui::RichText::new(area.text).color(GREEN_UP));
                                    // 迷你範圍點陣預覽
                                    ui.add_space(4.0);
                                    paint_mini_area_matrix(ui, area.w, area.h, area.anchor_col, area.anchor_row);
                                    ui.add_space(4.0);
                                }
                                if let Some(rare) = find_prism_gauge_affix(&p.rare_gauge_affix_id) {
                                    ui.label(egui::RichText::new(rare.text).color(RARITY_RARE));
                                    ui.add_space(4.0);
                                }
                                if p.rarity == PrismRarity::Legendary {
                                    if let Some(leg) = p
                                        .legendary_gauge_affix_id
                                        .as_deref()
                                        .and_then(find_prism_gauge_affix)
                                    {
                                        ui.label(
                                            egui::RichText::new(leg.text).color(RARITY_LEGENDARY),
                                        );
                                    }
                                }
                            }
                            PrismCreateKind::InverseImage => {
                                let inv = &state.draft_inverse;
                                ui.horizontal(|ui| {
                                    let (irec, _) = ui.allocate_exact_size(
                                        egui::vec2(44.0, 44.0),
                                        egui::Sense::hover(),
                                    );
                                    if let Some(tex) = icons.get_or_request(ctx, INVERSE_IMAGE_ICON_URL) {
                                        paint_image_contain(ui.painter(), irec, tex, egui::Color32::WHITE);
                                    }
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new("逆像")
                                                .font(scaled_font(ui, 15.0))
                                                .strong()
                                                .color(RARITY_LEGENDARY),
                                        );
                                        ui.label(
                                            egui::RichText::new("覆蓋範圍內原本的天賦效果")
                                                .small()
                                                .color(EMBER_GOLD),
                                        );
                                    });
                                });
                                ui.separator();
                                ui.label(
                                    egui::RichText::new(
                                        "將 3×3 範圍內所有天賦鏡像映射到對稱區域，映射區域內的所有天賦無前置需求。",
                                    )
                                    .color(TEXT_LIGHT),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "小型天賦效果：{:+}%",
                                        inv.micro_effect_pct
                                    ))
                                    .color(if inv.micro_effect_pct >= 0 { GREEN_UP } else { RED_DOWN }),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "中型天賦效果：{:+}%",
                                        inv.medium_effect_pct
                                    ))
                                    .color(if inv.medium_effect_pct >= 0 { GREEN_UP } else { RED_DOWN }),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "傳奇中型天賦效果：{:+}%",
                                        inv.legendary_effect_pct
                                    ))
                                    .color(if inv.legendary_effect_pct >= 0 {
                                        GREEN_UP
                                    } else {
                                        RED_DOWN
                                    }),
                                );
                            }
                        }

                        ui.add_space(12.0);
                        let save_lbl = if state.editing_prism_id.is_some() {
                            "儲存修改"
                        } else {
                            "＋ 建立並存入庫存"
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(save_lbl)
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(ARCANE_BLUE)
                                .min_size(egui::vec2(ui.available_width(), 34.0)),
                            )
                            .clicked()
                        {
                            match state.create_kind {
                                PrismCreateKind::EtherealPrism => {
                                    let mut cfg = state.draft_prism.clone();
                                    if let Some(ref edit_id) = state.editing_prism_id {
                                        cfg.id = edit_id.clone();
                                        if let Some(slot) = board
                                            .prism_inventory
                                            .iter_mut()
                                            .find(|p| p.id == *edit_id)
                                        {
                                            *slot = cfg;
                                        }
                                        state.editing_prism_id = None;
                                    } else {
                                        cfg.id = board.alloc_id("prism");
                                        board.prism_inventory.push(cfg);
                                    }
                                    state.prism_tab = PrismWorkbenchTab::Inventory;
                                    changed = true;
                                }
                                PrismCreateKind::InverseImage => {
                                    let mut inv = state.draft_inverse.clone();
                                    inv.id = board.alloc_id("inv");
                                    board.inverse_inventory.push(inv);
                                    state.prism_tab = PrismWorkbenchTab::Inventory;
                                    changed = true;
                                }
                            }
                        }
                    });
            },
        );
    });

    changed
}

fn show_ethereal_prism_form(ui: &mut egui::Ui, state: &mut TalentUiState) {
    let p = &mut state.draft_prism;
    let cur_item = find_prism_item(&p.item_slug).unwrap_or(&TLIDB_PRISM_ITEMS[0]);

    // 1. 異度稜鏡基底（24 種，點擊搜尋框不會收起下拉）
    ui.label(egui::RichText::new("1. 異度稜鏡基底").strong().color(EMBER_GOLD));
    let item_w = (ui.available_width() - 8.0).max(160.0);
    let item_popup_id = ui.make_persistent_id("prism_item_combo_popup");
    let item_btn = ui.add(
        egui::Button::new(format!("{}  ▾", cur_item.name))
            .min_size(egui::vec2(item_w, 24.0))
            .truncate(),
    );
    if item_btn.clicked() {
        ui.memory_mut(|mem| mem.toggle_popup(item_popup_id));
    }
    egui::popup_below_widget(
        ui,
        item_popup_id,
        &item_btn,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(item_w.max(260.0));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.prism_item_search)
                        .hint_text("搜尋稜鏡名稱...")
                        .desired_width((item_w - 58.0).max(160.0)),
                );
                if !state.prism_item_search.is_empty() && ui.small_button("清除").clicked() {
                    state.prism_item_search.clear();
                }
            });
            ui.separator();
            let q = state.prism_item_search.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .id_salt("prism_item_scroll")
                .max_height(260.0)
                .show(ui, |ui| {
                    for item in TLIDB_PRISM_ITEMS {
                        if !q.is_empty() && !item.name.to_lowercase().contains(&q) {
                            continue;
                        }
                        if ui.selectable_label(p.item_slug == item.slug, item.name).clicked() {
                            p.item_slug = item.slug.to_string();
                            // 同步基底支援的稀有度與固定基礎詞條
                            if !item.supports_rare && item.supports_legendary {
                                p.rarity = PrismRarity::Legendary;
                            } else if item.supports_rare && !item.supports_legendary {
                                p.rarity = PrismRarity::Rare;
                            }
                            if let Some(fixed) = item.fixed_base_affix_id {
                                p.base_affix_id = fixed.to_string();
                            } else if let Some(first) = TLIDB_PRISM_BASE_AFFIXES
                                .iter()
                                .find(|a| a.kind == "additional_effect")
                            {
                                p.base_affix_id = first.modifier_id.to_string();
                            }
                            // 切換是否為「詭幻」時，避免殘留不相容的傳奇校尺詞綴
                            let is_ph = item.slug == "Ethereal_Prism:_Phantasmagoria";
                            if is_ph {
                                p.keep_original_core_penalty = None;
                                let invalid = p
                                    .legendary_gauge_affix_id
                                    .as_deref()
                                    .map(|id| id.starts_with("121431"))
                                    .unwrap_or(true);
                                if invalid {
                                    p.legendary_gauge_affix_id = TLIDB_PRISM_GAUGE_AFFIXES
                                        .iter()
                                        .find(|a| a.is_legendary && a.modifier_id.starts_with("122431"))
                                        .map(|a| a.modifier_id.to_string());
                                }
                            } else {
                                if item.slug == "Ethereal_Prism:_Haze" {
                                    p.keep_original_core_penalty = None;
                                }
                                let invalid = p
                                    .legendary_gauge_affix_id
                                    .as_deref()
                                    .map(|id| id.starts_with("122431"))
                                    .unwrap_or(false);
                                if invalid {
                                    p.legendary_gauge_affix_id = TLIDB_PRISM_GAUGE_AFFIXES
                                        .iter()
                                        .find(|a| a.is_legendary && !a.modifier_id.starts_with("122431"))
                                        .map(|a| a.modifier_id.to_string());
                                }
                            }
                            ui.memory_mut(|mem| mem.close_popup());
                        }
                    }
                });
        },
    );

    ui.add_space(8.0);

    // 2. 稀有度
    let item_now = find_prism_item(&p.item_slug).unwrap_or(&TLIDB_PRISM_ITEMS[0]);
    ui.label(egui::RichText::new("2. 稀有度").strong().color(EMBER_GOLD));
    ui.horizontal(|ui| {
        ui.add_enabled_ui(item_now.supports_rare, |ui| {
            ui.radio_value(&mut p.rarity, PrismRarity::Rare, "稀有稜鏡");
        });
        ui.add_enabled_ui(item_now.supports_legendary, |ui| {
            if ui
                .radio_value(&mut p.rarity, PrismRarity::Legendary, "傳奇稜鏡")
                .clicked()
                && p.legendary_gauge_affix_id.is_none()
            {
                p.legendary_gauge_affix_id = TLIDB_PRISM_GAUGE_AFFIXES
                    .iter()
                    .find(|a| a.is_legendary)
                    .map(|a| a.modifier_id.to_string());
            }
        });
    });

    ui.add_space(8.0);

    // 3. 基礎詞條
    ui.label(egui::RichText::new("3. 基礎詞條").strong().color(EMBER_GOLD));
    let cur_base_txt = find_prism_base_affix(&p.base_affix_id)
        .map(|a| a.text)
        .unwrap_or("請選擇基礎詞條");
    if let Some(fixed) = item_now.fixed_base_affix_id {
        if p.base_affix_id != fixed {
            p.base_affix_id = fixed.to_string();
        }
        ui.label(egui::RichText::new(cur_base_txt).color(TEXT_LIGHT));
        if let Some((cname, ceff)) = PrismConfig::replacement_core_info(fixed) {
            ui.label(
                egui::RichText::new(format!("核心天賦效果：【{}】{}", cname, ceff))
                    .small()
                    .color(EMBER_GOLD),
            );
            if p.rarity == PrismRarity::Legendary && p.keep_original_core_penalty.is_some() {
                if let Some(pen_idx) = p.keep_original_core_penalty {
                    ui.label(
                        egui::RichText::new(format!(
                            "已選傳奇詞綴 [不替換]：保留原核心天賦並附加 [{}]（代價：{}）",
                            cname,
                            PrismConfig::keep_original_penalty_text(pen_idx)
                        ))
                        .small()
                        .color(ARCANE_CYAN),
                    );
                }
            } else {
                ui.label(
                    egui::RichText::new("預設會替換該天賦板核心天賦；傳奇品質可在下方「傳奇詞綴」中選擇 [不替換] 以保留原核心天賦（與其他傳奇詞綴互斥）。")
                        .small()
                        .color(TEXT_MUTED),
                );
            }
        } else {
            ui.label(
                egui::RichText::new("此稜鏡（詭幻）不會替換天賦板核心天賦。")
                    .small()
                    .color(GREEN_UP),
                );
        }
    } else {
        egui::ComboBox::from_id_salt("prism_base_combo")
            .width(ui.available_width() - 8.0)
            .selected_text(cur_base_txt)
            .show_ui(ui, |ui| {
                for a in TLIDB_PRISM_BASE_AFFIXES
                    .iter()
                    .filter(|a| a.kind == "additional_effect")
                {
                    ui.selectable_value(&mut p.base_affix_id, a.modifier_id.to_string(), a.text);
                }
            });
        ui.label(
            egui::RichText::new("此稜鏡（朦朧）不會替換天賦板核心天賦。")
                .small()
                .color(GREEN_UP),
        );
    }

    ui.add_space(8.0);

    // 4. 影響範圍（7 種）
    ui.label(egui::RichText::new("4. 影響範圍（隨機詞綴 1）").strong().color(EMBER_GOLD));
    ui.horizontal_wrapped(|ui| {
        for area in TLIDB_PRISM_AREA_AFFIXES {
            let sel = p.area_affix_id == area.modifier_id;
            if ui
                .selectable_label(sel, format!(" {} ", area.label))
                .clicked()
            {
                p.area_affix_id = area.modifier_id.to_string();
            }
        }
    });

    ui.add_space(8.0);

    // 5. 範圍加成（稀有詞綴，65 條，點擊搜尋框不會收起下拉）
    ui.label(egui::RichText::new("5. 範圍加成（隨機詞綴 2 · 稀有校尺）").strong().color(EMBER_GOLD));
    let cur_rare_txt = find_prism_gauge_affix(&p.rare_gauge_affix_id)
        .map(|a| a.text)
        .unwrap_or("請選擇範圍加成詞綴");
    let rare_w = (ui.available_width() - 8.0).max(160.0);
    let rare_popup_id = ui.make_persistent_id("prism_rare_gauge_popup");
    let rare_btn = ui.add(
        egui::Button::new(format!("{}  ▾", cur_rare_txt))
            .min_size(egui::vec2(rare_w, 24.0))
            .truncate(),
    );
    if rare_btn.clicked() {
        ui.memory_mut(|mem| mem.toggle_popup(rare_popup_id));
    }
    egui::popup_below_widget(
        ui,
        rare_popup_id,
        &rare_btn,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(rare_w.max(320.0));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.prism_rare_search)
                        .hint_text("搜尋攻擊/法術/暴擊/生命/抗性...")
                        .desired_width((rare_w - 58.0).max(220.0)),
                );
                if !state.prism_rare_search.is_empty() && ui.small_button("清除").clicked() {
                    state.prism_rare_search.clear();
                }
            });
            ui.separator();
            let q = state.prism_rare_search.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .id_salt("prism_rare_gauge_scroll")
                .max_height(280.0)
                .show(ui, |ui| {
                    let mut matched = 0usize;
                    for a in TLIDB_PRISM_GAUGE_AFFIXES.iter().filter(|a| !a.is_legendary) {
                        if !q.is_empty() && !a.text.to_lowercase().contains(&q) {
                            continue;
                        }
                        matched += 1;
                        let sel = p.rare_gauge_affix_id == a.modifier_id;
                        if ui
                            .selectable_label(sel, format!("[{}] {}", a.tier, a.text))
                            .clicked()
                        {
                            p.rare_gauge_affix_id = a.modifier_id.to_string();
                            ui.memory_mut(|mem| mem.close_popup());
                        }
                    }
                    if !q.is_empty() && matched == 0 {
                        ui.colored_label(TEXT_MUTED, format!("找不到符合「{}」的詞綴", q));
                    }
                });
        },
    );

    // 6. 傳奇校尺詞綴（僅傳奇稀有度顯示；[不替換] 屬於傳奇詞綴選項，與其他傳奇詞綴嚴格互斥）
    if p.rarity != PrismRarity::Legendary {
        p.keep_original_core_penalty = None;
    } else {
        let is_phantasmagoria = p.item_slug == "Ethereal_Prism:_Phantasmagoria";
        let can_keep_core = item_now
            .fixed_base_affix_id
            .and_then(PrismConfig::replacement_core_info)
            .is_some();
        if !can_keep_core {
            p.keep_original_core_penalty = None;
        } else if p.keep_original_core_penalty.is_some() {
            // 若載入舊存檔同時存在兩者，以 [不替換] 為準並清除重複的傳奇詞綴
            p.legendary_gauge_affix_id = None;
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(if is_phantasmagoria {
                "6. 傳奇校尺詞綴（詭幻專屬強化詞綴 / 額外加點）"
            } else if can_keep_core {
                "6. 傳奇校尺詞綴（含 [不替換] / 一般傳奇詞綴 / 額外加點，單選互斥）"
            } else {
                "6. 傳奇校尺詞綴（一般傳奇稜鏡詞綴 / 額外加點）"
            })
            .strong()
            .color(RARITY_LEGENDARY),
        );
        let cur_leg_txt: String = if let Some(pen_idx) = p.keep_original_core_penalty {
            format!(
                "[不替換] 變異核心天賦不再將原天賦替換；{}",
                PrismConfig::keep_original_penalty_text(pen_idx)
            )
        } else {
            p.legendary_gauge_affix_id
                .as_deref()
                .and_then(find_prism_gauge_affix)
                .map(|a| a.text.to_string())
                .unwrap_or_else(|| "請選擇傳奇詞綴".to_string())
        };
        let leg_w = (ui.available_width() - 8.0).max(160.0);
        let leg_popup_id = ui.make_persistent_id("prism_leg_gauge_popup");
        let leg_btn = ui.add(
            egui::Button::new(format!("{}  ▾", cur_leg_txt))
                .min_size(egui::vec2(leg_w, 24.0))
                .truncate(),
        );
        if leg_btn.clicked() {
            ui.memory_mut(|mem| mem.toggle_popup(leg_popup_id));
        }
        egui::popup_below_widget(
            ui,
            leg_popup_id,
            &leg_btn,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_min_width(leg_w.max(340.0));
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.prism_leg_search)
                            .hint_text("搜尋不替換/額外加點/祝福/滲透/激進...")
                            .desired_width((leg_w - 58.0).max(220.0)),
                    );
                    if !state.prism_leg_search.is_empty() && ui.small_button("清除").clicked() {
                        state.prism_leg_search.clear();
                    }
                });
                ui.separator();
                let q = state.prism_leg_search.trim().to_lowercase();
                egui::ScrollArea::vertical()
                    .id_salt("prism_leg_gauge_scroll")
                    .max_height(280.0)
                    .show(ui, |ui| {
                        let mut matched = 0usize;
                        if can_keep_core {
                            for pen_idx in 0u8..3u8 {
                                let pen_txt = PrismConfig::keep_original_penalty_text(pen_idx);
                                let full_lbl = format!(
                                    "[傳奇 不替換] 變異核心天賦不再將原天賦替換；{}",
                                    pen_txt
                                );
                                if !q.is_empty() && !full_lbl.to_lowercase().contains(&q) {
                                    continue;
                                }
                                matched += 1;
                                let sel = p.keep_original_core_penalty == Some(pen_idx);
                                if ui.selectable_label(sel, &full_lbl).clicked() {
                                    p.keep_original_core_penalty = Some(pen_idx);
                                    p.legendary_gauge_affix_id = None;
                                    ui.memory_mut(|mem| mem.close_popup());
                                }
                            }
                        }
                        for a in TLIDB_PRISM_GAUGE_AFFIXES.iter().filter(|a| {
                            if !a.is_legendary {
                                return false;
                            }
                            if is_phantasmagoria {
                                // 詭幻僅顯示詭幻專屬升級詞綴 (122431*)、至臻 (123430*) 與額外加點 (121430*)
                                !a.modifier_id.starts_with("121431")
                            } else {
                                // 其他傳奇稜鏡不可選用詭幻專屬詞綴 (122431*)
                                !a.modifier_id.starts_with("122431")
                            }
                        }) {
                            if !q.is_empty() && !a.text.to_lowercase().contains(&q) {
                                continue;
                            }
                            matched += 1;
                            let kind_tag = if a.modifier_id.starts_with("122431") {
                                "詭幻專屬"
                            } else if a.modifier_id.starts_with("123430") {
                                "至臻"
                            } else {
                                "傳奇"
                            };
                            let sel = p.keep_original_core_penalty.is_none()
                                && p.legendary_gauge_affix_id.as_deref() == Some(a.modifier_id);
                            if ui
                                .selectable_label(sel, format!("[{} {}] {}", kind_tag, a.tier, a.text))
                                .clicked()
                            {
                                p.legendary_gauge_affix_id = Some(a.modifier_id.to_string());
                                p.keep_original_core_penalty = None;
                                ui.memory_mut(|mem| mem.close_popup());
                            }
                        }
                        if !q.is_empty() && matched == 0 {
                            ui.colored_label(TEXT_MUTED, format!("找不到符合「{}」的詞綴", q));
                        }
                    });
            },
        );
    }
}

fn show_inverse_image_form(ui: &mut egui::Ui, state: &mut TalentUiState) {
    let inv = &mut state.draft_inverse;
    ui.label(
        egui::RichText::new("逆像詞條數值設定（可調正負倍率，預設 -100%）")
            .strong()
            .color(EMBER_GOLD),
    );
    ui.add_space(8.0);

    ui.label("映射後小型天賦效果（-100% ～ +200%）");
    ui.add(egui::Slider::new(&mut inv.micro_effect_pct, -100..=200).suffix("%"));
    ui.add_space(6.0);

    ui.label("映射後中型天賦效果（-100% ～ +100%）");
    ui.add(egui::Slider::new(&mut inv.medium_effect_pct, -100..=100).suffix("%"));
    ui.add_space(6.0);

    ui.label("映射後傳奇中型天賦效果（-100% ～ +50%）");
    ui.add(egui::Slider::new(&mut inv.legendary_effect_pct, -100..=50).suffix("%"));
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        if ui.small_button("一鍵淬亮 (+100% / +50% / +25%)").clicked() {
            inv.micro_effect_pct = 100;
            inv.medium_effect_pct = 50;
            inv.legendary_effect_pct = 25;
        }
        if ui.small_button("重置 (-100%)").clicked() {
            inv.micro_effect_pct = -100;
            inv.medium_effect_pct = -100;
            inv.legendary_effect_pct = -100;
        }
    });
}

fn paint_mini_area_matrix(ui: &mut egui::Ui, w: u8, h: u8, anchor_col: u8, anchor_row: u8) {
    let cell = 12.0;
    let gap = 3.0;
    let total_w = (w as f32) * cell + ((w.saturating_sub(1)) as f32) * gap;
    let total_h = (h as f32) * cell + ((h.saturating_sub(1)) as f32) * gap;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(total_w, total_h), egui::Sense::hover());
    let painter = ui.painter();
    for r in 0..h {
        for c in 0..w {
            let x = rect.left() + (c as f32) * (cell + gap);
            let y = rect.top() + (r as f32) * (cell + gap);
            let crect = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(cell, cell));
            let is_anchor = c == anchor_col && r == anchor_row;
            painter.rect_filled(
                crect,
                egui::Rounding::same(6.0),
                if is_anchor { ARCANE_CYAN } else { GREEN_UP },
            );
        }
    }
}

fn show_prism_inventory_tab(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    board: &mut TalentBoard,
    state: &mut TalentUiState,
    icons: &mut IconCache,
) -> bool {
    let mut changed = false;
    let can_install_here = state.active_slot > 0 && board.slots[state.active_slot].tree_def().is_some();

    if !can_install_here {
        ui.label(
            egui::RichText::new("提示：請先切換至「進階天賦 I / II / III」並選定職業天賦板，方可安裝稜鏡或逆像。")
                .color(EMBER_GOLD),
        );
        ui.add_space(6.0);
    }

    let mut delete_prism_id: Option<String> = None;
    let mut delete_inv_id: Option<String> = None;
    let mut edit_prism: Option<PrismConfig> = None;
    let mut start_place_prism: Option<String> = None;
    let mut start_place_inv: Option<String> = None;
    let mut uninstall_prism = false;
    let mut uninstall_inv = false;

    egui::ScrollArea::vertical()
        .id_salt("prism_inventory_scroll")
        .show(ui, |ui| {
            if board.prism_inventory.is_empty() && board.inverse_inventory.is_empty() {
                ui.label(
                    egui::RichText::new("目前庫存為空，請切換至「建立 / 編輯」分頁建立異度稜鏡或逆像。")
                        .color(TEXT_MUTED),
                );
                return;
            }

            // 異度稜鏡列表
            for p in &board.prism_inventory {
                let is_installed = board
                    .placed_prism
                    .as_ref()
                    .is_some_and(|pl| pl.prism_id == p.id);
                egui::Frame::none()
                    .fill(BG_INNER_CARD)
                    .stroke(egui::Stroke::new(
                        1.2_f32,
                        if is_installed { GREEN_UP } else { STEEL_BORDER },
                    ))
                    .rounding(egui::Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (irec, _) = ui.allocate_exact_size(
                                egui::vec2(38.0, 38.0),
                                egui::Sense::hover(),
                            );
                            if let Some(tex) = icons.get_or_request(ctx, p.icon_url()) {
                                paint_image_contain(ui.painter(), irec, tex, egui::Color32::WHITE);
                            }
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(p.display_name())
                                            .strong()
                                            .color(ARCANE_CYAN),
                                    );
                                    if is_installed {
                                        ui.label(egui::RichText::new("[已安裝]").color(GREEN_UP).strong());
                                    }
                                });
                                let area_lbl = find_prism_area_affix(&p.area_affix_id)
                                    .map(|a| a.label)
                                    .unwrap_or("?");
                                let rare_txt = find_prism_gauge_affix(&p.rare_gauge_affix_id)
                                    .map(|a| a.text)
                                    .unwrap_or("");
                                ui.label(
                                    egui::RichText::new(format!("範圍 {} · {}", area_lbl, rare_txt))
                                        .small()
                                        .color(TEXT_MUTED),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("刪除").clicked() {
                                    delete_prism_id = Some(p.id.clone());
                                }
                                if ui.small_button("編輯").clicked() {
                                    edit_prism = Some(p.clone());
                                }
                                if is_installed {
                                    if ui.small_button("卸載").clicked() {
                                        uninstall_prism = true;
                                    }
                                } else if ui
                                    .add_enabled(can_install_here, egui::Button::new("安裝"))
                                    .clicked()
                                {
                                    start_place_prism = Some(p.id.clone());
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }

            // 逆像列表
            for inv in &board.inverse_inventory {
                let is_installed = board
                    .placed_inverse
                    .as_ref()
                    .is_some_and(|pl| pl.inverse_id == inv.id);
                egui::Frame::none()
                    .fill(BG_INNER_CARD)
                    .stroke(egui::Stroke::new(
                        1.2_f32,
                        if is_installed { GREEN_UP } else { RARITY_LEGENDARY.linear_multiply(0.7) },
                    ))
                    .rounding(egui::Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (irec, _) = ui.allocate_exact_size(
                                egui::vec2(38.0, 38.0),
                                egui::Sense::hover(),
                            );
                            if let Some(tex) = icons.get_or_request(ctx, INVERSE_IMAGE_ICON_URL) {
                                paint_image_contain(ui.painter(), irec, tex, egui::Color32::WHITE);
                            }
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("逆像 (Inverse Image)")
                                            .strong()
                                            .color(RARITY_LEGENDARY),
                                    );
                                    if is_installed {
                                        ui.label(egui::RichText::new("[已安裝]").color(GREEN_UP).strong());
                                    }
                                });
                                ui.label(
                                    egui::RichText::new(format!(
                                        "小型 {:+}% · 中型 {:+}% · 傳奇中型 {:+}%",
                                        inv.micro_effect_pct,
                                        inv.medium_effect_pct,
                                        inv.legendary_effect_pct
                                    ))
                                    .small()
                                    .color(TEXT_MUTED),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("刪除").clicked() {
                                    delete_inv_id = Some(inv.id.clone());
                                }
                                if is_installed {
                                    if ui.small_button("卸載").clicked() {
                                        uninstall_inv = true;
                                    }
                                } else if ui
                                    .add_enabled(can_install_here, egui::Button::new("安裝"))
                                    .clicked()
                                {
                                    start_place_inv = Some(inv.id.clone());
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
        });

    if let Some(id) = delete_prism_id {
        if board.placed_prism.as_ref().is_some_and(|p| p.prism_id == id) {
            board.remove_prism();
        }
        board.prism_inventory.retain(|p| p.id != id);
        changed = true;
    }
    if let Some(id) = delete_inv_id {
        if board.placed_inverse.as_ref().is_some_and(|p| p.inverse_id == id) {
            board.remove_inverse();
        }
        board.inverse_inventory.retain(|p| p.id != id);
        changed = true;
    }
    if let Some(cfg) = edit_prism {
        state.editing_prism_id = Some(cfg.id.clone());
        state.draft_prism = cfg;
        state.create_kind = PrismCreateKind::EtherealPrism;
        state.prism_tab = PrismWorkbenchTab::Creator;
    }
    if uninstall_prism {
        board.remove_prism();
        changed = true;
    }
    if uninstall_inv {
        board.remove_inverse();
        changed = true;
    }
    if let Some(pid) = start_place_prism {
        state.placement_mode = PlacementMode::PlacingPrism(pid);
        state.prism_modal_open = false;
    }
    if let Some(iid) = start_place_inv {
        state.placement_mode = PlacementMode::PlacingInverse(iid);
        state.prism_modal_open = false;
    }

    changed
}
